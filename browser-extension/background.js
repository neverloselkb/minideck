const BRIDGE_BASE = "http://127.0.0.1:47821";
let connecting = false;
let connected = false;

async function detectBrowser() {
  const ua = navigator.userAgent || "";
  if (ua.includes("Edg/")) return "edge";
  if (ua.includes("Whale/")) return "whale";
  if (ua.includes("OPR/")) return "opera";
  try {
    if (navigator.brave && (await navigator.brave.isBrave())) return "brave";
  } catch {}
  return "chrome";
}

function normalizeSiteKeyword(site) {
  if (!site) return "";
  const s = site.trim().toLowerCase();
  if (s === "유튜브" || s === "youtube") return "youtube.com";
  if (s === "치지직" || s === "chzzk") return "chzzk.naver.com";
  if (s === "트위치" || s === "twitch") return "twitch.tv";
  return s;
}

async function findTargetTabs(site) {
  const allTabs = await chrome.tabs.query({});
  const webTabs = allTabs.filter(
    (t) => t.id != null && typeof t.url === "string" && /^https?:\/\//i.test(t.url)
  );

  const keyword = normalizeSiteKeyword(site);
  if (keyword) {
    return webTabs.filter(
      (t) =>
        t.url.toLowerCase().includes(keyword) ||
        (t.title && t.title.toLowerCase().includes(keyword))
    );
  }

  // No site filter: prefer audible or muted tabs, then known streaming sites
  const activeMedia = webTabs.filter((t) => t.audible || t.mutedInfo?.muted);
  if (activeMedia.length > 0) return activeMedia;
  return webTabs.filter((t) => {
    const u = t.url.toLowerCase();
    return u.includes("youtube.com") || u.includes("chzzk.naver.com") || u.includes("twitch.tv");
  });
}

function inspectMediaInPage() {
  const elements = Array.from(document.querySelectorAll("video, audio"));
  if (elements.length === 0) {
    return { hasMedia: false, mediaMuted: false };
  }
  const target =
    elements.find((el) => !el.paused && !el.ended) ||
    elements.find((el) => el.tagName === "VIDEO" && el.readyState > 0) ||
    elements[0];
  return {
    hasMedia: true,
    mediaMuted: Boolean(target.muted || target.volume === 0),
  };
}

function unmuteMediaInPage() {
  const elements = Array.from(document.querySelectorAll("video, audio"));
  for (const el of elements) {
    if (el.muted) el.muted = false;
    if (el.volume === 0) el.volume = 0.5;
  }
}

async function handleToggleMute(site, browserName) {
  const tabs = await findTargetTabs(site);
  if (tabs.length === 0) {
    return {
      ok: false,
      message: site
        ? `[${browserName}] '${site}' 탭을 찾지 못했습니다.`
        : `[${browserName}] 제어할 미디어 탭이 없습니다.`,
      muted: null,
      paused: null,
    };
  }

  // Inspect both browser tab mute and in-page <video> mute (Chzzk often auto-mutes <video>)
  const inspected = await Promise.all(
    tabs.map(async (tab) => {
      const tabMuted = Boolean(tab.mutedInfo?.muted);
      let hasMedia = false;
      let mediaMuted = false;
      try {
        const res = await chrome.scripting.executeScript({
          target: { tabId: tab.id },
          func: inspectMediaInPage,
        });
        const info = res?.[0]?.result;
        if (info) {
          hasMedia = Boolean(info.hasMedia);
          mediaMuted = Boolean(info.mediaMuted);
        }
      } catch {}
      return { tab, tabMuted, hasMedia, mediaMuted };
    })
  );

  // If some matching tabs have <video> (e.g. live stream) and others don't (e.g. Chzzk home),
  // target the media/audible/muted tabs so browse tabs don't invert the toggle state.
  const mediaTargets = inspected.filter(
    (x) => x.hasMedia || x.tab.audible || x.tabMuted
  );
  const targets = mediaTargets.length > 0 ? mediaTargets : inspected;

  const anyEffectivelyUnmuted = targets.some((x) => !(x.tabMuted || x.mediaMuted));
  const nextMuted = anyEffectivelyUnmuted;

  for (const item of targets) {
    await chrome.tabs.update(item.tab.id, { muted: nextMuted });
    if (!nextMuted && item.mediaMuted) {
      try {
        await chrome.scripting.executeScript({
          target: { tabId: item.tab.id },
          func: unmuteMediaInPage,
        });
      } catch {}
    }
  }

  const label = site ? `${site}` : "브라우저 탭";
  return {
    ok: true,
    message: nextMuted
      ? `[${browserName}] ${label} 음소거 (${targets.length}개 탭)`
      : `[${browserName}] ${label} 음소거 해제 (${targets.length}개 탭)`,
    muted: nextMuted,
    paused: null,
  };
}

function toggleMediaInPage() {
  const elements = Array.from(document.querySelectorAll("video, audio"));
  if (elements.length === 0) {
    return { found: false, paused: null };
  }
  // Prefer playing element, otherwise largest video with loaded metadata
  let target =
    elements.find((el) => !el.paused && !el.ended) ||
    elements.find((el) => el.tagName === "VIDEO" && el.readyState > 0) ||
    elements[0];

  if (target.paused) {
    const p = target.play();
    if (p && typeof p.catch === "function") p.catch(() => {});
    return { found: true, paused: false };
  } else {
    target.pause();
    return { found: true, paused: true };
  }
}

async function handleTogglePlayPause(site, browserName) {
  const tabs = await findTargetTabs(site);
  if (tabs.length === 0) {
    return {
      ok: false,
      message: site
        ? `[${browserName}] '${site}' 탭을 찾지 못했습니다.`
        : `[${browserName}] 재생/정지할 미디어 탭이 없습니다.`,
      muted: null,
      paused: null,
    };
  }

  // Sort audible tabs first so currently playing tab is toggled first
  tabs.sort((a, b) => Number(Boolean(b.audible)) - Number(Boolean(a.audible)));

  for (const tab of tabs) {
    try {
      const results = await chrome.scripting.executeScript({
        target: { tabId: tab.id },
        func: toggleMediaInPage,
      });
      const res = results?.[0]?.result;
      if (res && res.found) {
        const label = site ? site : tab.title || "미디어";
        return {
          ok: true,
          message: res.paused
            ? `[${browserName}] ${label} 일시정지`
            : `[${browserName}] ${label} 재생`,
          muted: null,
          paused: res.paused,
        };
      }
    } catch {
      // Try next matching tab
    }
  }

  return {
    ok: false,
    message: `[${browserName}] 탭 안에서 재생 가능한 영상 요소를 찾지 못했습니다.`,
    muted: null,
    paused: null,
  };
}

async function postResult(result) {
  try {
    await fetch(`${BRIDGE_BASE}/result`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(result),
    });
  } catch {}
}

async function dispatchCommand(payload, browserName) {
  let res;
  if (payload.command === "toggle_mute") {
    res = await handleToggleMute(payload.site, browserName);
  } else if (payload.command === "toggle_play_pause") {
    res = await handleTogglePlayPause(payload.site, browserName);
  } else {
    res = { ok: false, message: "알 수 없는 명령", muted: null, paused: null };
  }
  await postResult({ id: payload.id, ...res });
}

async function connectLoop() {
  if (connecting || connected) return;
  connecting = true;
  const browserName = await detectBrowser();

  try {
    const resp = await fetch(
      `${BRIDGE_BASE}/events?browser=${encodeURIComponent(browserName)}`,
      { cache: "no-store" }
    );
    if (!resp.ok || !resp.body) {
      throw new Error("SSE connection failed");
    }
    connected = true;
    connecting = false;

    const reader = resp.body.getReader();
    const decoder = new TextDecoder();
    let buffer = "";

    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      buffer += decoder.decode(value, { stream: true });
      const lines = buffer.split("\n");
      buffer = lines.pop() ?? "";
      for (const line of lines) {
        if (line.startsWith("data:")) {
          const jsonStr = line.slice(5).trim();
          if (jsonStr) {
            try {
              const payload = JSON.parse(jsonStr);
              void dispatchCommand(payload, browserName);
            } catch {}
          }
        }
      }
    }
  } catch {
    // MiniDeck not running yet or disconnected; retry shortly
  } finally {
    connected = false;
    connecting = false;
    setTimeout(() => void connectLoop(), 3000);
  }
}

chrome.runtime.onInstalled.addListener(() => {
  chrome.alarms.create("minideck-keepalive", { periodInMinutes: 0.5 });
  void connectLoop();
});

chrome.runtime.onStartup.addListener(() => {
  chrome.alarms.create("minideck-keepalive", { periodInMinutes: 0.5 });
  void connectLoop();
});

chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === "minideck-keepalive") {
    void connectLoop();
  }
});

void connectLoop();
