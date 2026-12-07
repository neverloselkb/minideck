import { api } from "../api";
import type {
  ActionConfig,
  AppConfig,
  AudioDeviceInfo,
  AudioDeviceKind,
  ClickSound,
  CloseBehavior,
  CommandShell,
  LayoutOrientation,
  PressEffect,
  ScreenshotTarget,
  SystemPowerAction,
  ThemeId,
  Tile,
  TileStyle,
} from "../types";
import { triggerTilePressEffect } from "../ui/effects";
import { icons } from "../ui/icons";
import { playClickSound } from "../ui/sound";
import {
  CLICK_SOUND_OPTIONS,
  CLOSE_BEHAVIOR_OPTIONS,
  LAYOUT_ORIENTATION_OPTIONS,
  PRESS_EFFECT_OPTIONS,
  THEME_PRESETS,
  TILE_COLOR_SWATCHES,
  TILE_STYLE_OPTIONS,
  clampImageScale,
  clampTileRadius,
  getThemePreset,
  normalizeClickSound,
  normalizeCloseBehavior,
  normalizeLayoutOrientation,
  normalizePressEffect,
  normalizeTheme,
  normalizeTileStyle,
} from "../ui/themes";

interface ActionOptionGroup {
  group: string;
  items: { type: ActionConfig["type"]; label: string }[];
}

const ACTION_GROUPS: ActionOptionGroup[] = [
  {
    group: "🎵 오디오 · 미디어",
    items: [
      { type: "browser_mute", label: "브라우저 음소거 토글" },
      { type: "media_play_pause", label: "미디어 재생 / 일시정지" },
      { type: "media_next", label: "다음 곡 (Next Track)" },
      { type: "media_prev", label: "이전 곡 (Prev Track)" },
      { type: "mic_mute", label: "마이크 음소거 토글" },
      { type: "set_audio_device", label: "스피커 / 마이크 장치 선택 (기본 장치 전환)" },
      { type: "volume_delta", label: "볼륨 조절 (+/-)" },
      { type: "set_volume", label: "볼륨 프리셋 (지정 %로 설정)" },
      { type: "master_mute", label: "시스템 전체 음소거" },
    ],
  },
  {
    group: "⌨️ 키보드 · 텍스트",
    items: [
      { type: "send_hotkey", label: "단축키 전송 (활성 창에 키 입력)" },
      { type: "paste_text", label: "텍스트 자동 입력 (스니펫 붙여넣기)" },
    ],
  },
  {
    group: "🚀 앱 · 웹 · 스크립트",
    items: [
      { type: "launch", label: "게임 / 프로그램 실행" },
      { type: "open_url", label: "웹사이트 열기 (URL)" },
      { type: "close_app", label: "특정 프로그램 닫기" },
      { type: "run_command", label: "명령어 / 스크립트 실행 (CMD/PS)" },
    ],
  },
  {
    group: "🪟 창 · 듀얼 모니터",
    items: [
      { type: "switch_window", label: "특정 프로그램으로 화면 전환" },
      { type: "move_window_next_monitor", label: "현재 창 다음 모니터로 이동" },
      { type: "pin_active_window", label: "현재 창 항상 위 고정 토글" },
    ],
  },
  {
    group: "📸 스크린샷 · 시스템",
    items: [
      { type: "screenshot", label: "스크린샷 촬영" },
      { type: "open_screenshot_folder", label: "스크린샷 폴더 열기" },
      { type: "system_power", label: "시스템 제어 (잠금 / 모니터 끄기 / 절전)" },
    ],
  },
  {
    group: "⚡ 매크로",
    items: [{ type: "multi_action", label: "멀티 액션 (여러 동작 연속 실행)" }],
  },
];

let modalOpen = false;

const EMOJI_PRESETS = [
  "🔇", "🔊", "🔉", "⏯️", "⏭️", "⏮️", "🎙️", "🎧", "🎵", "📺",
  "🎮", "🕹️", "💬", "🌐", "🚀", "📝", "📂", "⚙️", "⚡", "🔥",
  "📸", "🖥️", "📌", "🔒", "🌙", "⌨️", "✂️", "📋", "🔔", "⏱️",
  "⭐", "❤️", "✅", "❌", "💡", "🎯", "🛠️", "📦", "🎬", "📡",
];

function resizeImageFileToDataUrl(file: File, maxSide = 160): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onerror = () => reject(new Error("이미지 파일 읽기 실패"));
    reader.onload = () => {
      const img = new Image();
      img.onerror = () => reject(new Error("지원하지 않는 이미지 형식입니다"));
      img.onload = () => {
        const scale = Math.min(1, maxSide / Math.max(img.width, img.height));
        const w = Math.max(1, Math.round(img.width * scale));
        const h = Math.max(1, Math.round(img.height * scale));
        const canvas = document.createElement("canvas");
        canvas.width = w;
        canvas.height = h;
        const ctx = canvas.getContext("2d");
        if (!ctx) {
          reject(new Error("캔버스 초기화 실패"));
          return;
        }
        ctx.drawImage(img, 0, 0, w, h);
        const webp = canvas.toDataURL("image/webp", 0.85);
        resolve(webp.startsWith("data:image/webp") ? webp : canvas.toDataURL("image/png"));
      };
      img.src = String(reader.result);
    };
    reader.readAsDataURL(file);
  });
}

function defaultActionForType(type: ActionConfig["type"]): ActionConfig {
  switch (type) {
    case "browser_mute":
      return { type: "browser_mute", browser: null, site: null };
    case "media_play_pause":
      return { type: "media_play_pause", browser: null, site: null };
    case "media_next":
      return { type: "media_next" };
    case "media_prev":
      return { type: "media_prev" };
    case "volume_delta":
      return { type: "volume_delta", delta: 5 };
    case "set_volume":
      return { type: "set_volume", percent: 50 };
    case "master_mute":
      return { type: "master_mute" };
    case "mic_mute":
      return { type: "mic_mute" };
    case "set_audio_device":
      return { type: "set_audio_device", kind: "speaker", device_id: "", device_name: null };
    case "app_mute":
      return { type: "app_mute", process_name: "Discord.exe" };
    case "send_hotkey":
      return { type: "send_hotkey", keys: "Ctrl+Shift+M" };
    case "paste_text":
      return { type: "paste_text", text: "", press_enter: false };
    case "launch":
      return { type: "launch", target: "", args: null };
    case "open_url":
      return { type: "open_url", url: "https://chzzk.naver.com", browser: null };
    case "close_app":
      return { type: "close_app", process_name: "", force: false };
    case "run_command":
      return { type: "run_command", command: "", shell: "cmd" };
    case "screenshot":
      return { type: "screenshot", target: "primary" };
    case "open_screenshot_folder":
      return { type: "open_screenshot_folder" };
    case "switch_window":
      return { type: "switch_window", process_name: "", title_contains: "" };
    case "move_window_next_monitor":
      return { type: "move_window_next_monitor" };
    case "pin_active_window":
      return { type: "pin_active_window" };
    case "system_power":
      return { type: "system_power", action: "lock" };
    case "multi_action":
      return {
        type: "multi_action",
        steps: [
          { action: { type: "browser_mute", browser: null, site: null }, delay_ms: 0 },
        ],
      };
  }
}

function buildActionOptionsHtml(
  selected: ActionConfig["type"],
  excludeMulti = false
): string {
  return ACTION_GROUPS.filter((g) => !(excludeMulti && g.group.includes("매크로")))
    .map((g) => {
      const opts = g.items
        .map(
          (item) =>
            `<option value="${item.type}" ${selected === item.type ? "selected" : ""}>${item.label}</option>`
        )
        .join("");
      return `<optgroup label="${g.group}">${opts}</optgroup>`;
    })
    .join("");
}

interface DeviceLists {
  speaker: AudioDeviceInfo[];
  mic: AudioDeviceInfo[];
}

function renderActionFieldsHtml(
  action: ActionConfig,
  prefix: string,
  devices: DeviceLists
): string {
  const browserSelect = (id: string, cur: string) => `
    <select id="${id}">
      <option value="" ${cur === "" ? "selected" : ""}>전체 / 기본 브라우저</option>
      <option value="chrome" ${cur === "chrome" ? "selected" : ""}>Chrome</option>
      <option value="edge" ${cur === "edge" ? "selected" : ""}>Edge</option>
      <option value="whale" ${cur === "whale" ? "selected" : ""}>Whale</option>
      <option value="brave" ${cur === "brave" ? "selected" : ""}>Brave</option>
      <option value="opera" ${cur === "opera" ? "selected" : ""}>Opera</option>
      <option value="firefox" ${cur === "firefox" ? "selected" : ""}>Firefox</option>
    </select>`;

  switch (action.type) {
    case "browser_mute":
      return `
        <div class="field">
          <label>대상 브라우저 (선택)</label>
          ${browserSelect(`${prefix}browser`, action.browser ?? "")}
        </div>`;
    case "media_play_pause":
      return `
        <div class="form-row">
          <div class="field">
            <label>대상 브라우저 (선택)</label>
            ${browserSelect(`${prefix}browser`, action.browser ?? "")}
          </div>
          <div class="field">
            <label>대상 사이트 (선택)</label>
            <input id="${prefix}site" type="text" list="site-presets" value="${escapeAttr(action.site ?? "")}" placeholder="youtube.com / chzzk.naver.com" />
            <datalist id="site-presets">
              <option value="youtube.com">YouTube</option>
              <option value="chzzk.naver.com">치지직 (Chzzk)</option>
              <option value="twitch.tv">Twitch</option>
            </datalist>
          </div>
        </div>`;
    case "volume_delta":
      return `
        <div class="field">
          <label>볼륨 변화량 (예: -5 또는 5)</label>
          <input id="${prefix}delta" type="number" min="-50" max="50" value="${action.delta}" />
        </div>`;
    case "set_volume":
      return `
        <div class="field">
          <label>목표 볼륨 (0 ~ 100%)</label>
          <input id="${prefix}percent" type="number" min="0" max="100" value="${action.percent}" />
        </div>`;
    case "set_audio_device": {
      const list = action.kind === "mic" ? devices.mic : devices.speaker;
      const curId = action.device_id || (list[0]?.id ?? "");
      const opts =
        list.length > 0
          ? list
              .map(
                (d) =>
                  `<option value="${escapeAttr(d.id)}" data-name="${escapeAttr(d.name)}" ${
                    d.id === curId ? "selected" : ""
                  }>${escapeHtml(d.name)}${d.is_default ? " ★(현재 기본)" : ""}</option>`
              )
              .join("")
          : `<option value="">연결된 장치가 없습니다</option>`;
      return `
        <div class="field">
          <label>장치 종류</label>
          <select id="${prefix}dev-kind" class="audio-kind-select" data-prefix="${prefix}">
            <option value="speaker" ${action.kind === "speaker" ? "selected" : ""}>🔊 스피커 (출력 장치)</option>
            <option value="mic" ${action.kind === "mic" ? "selected" : ""}>🎙️ 마이크 (입력 장치)</option>
          </select>
        </div>
        <div class="field">
          <label>활성화할 장치 선택</label>
          <select id="${prefix}dev-id">${opts}</select>
        </div>`;
    }
    case "app_mute":
      return `
        <div class="field">
          <label>음소거할 프로그램 프로세스명</label>
          <input id="${prefix}app-proc" type="text" value="${escapeAttr(action.process_name)}" placeholder="예: Discord.exe, Spotify.exe, game.exe" />
        </div>`;
    case "send_hotkey":
      return `
        <div class="field">
          <label>전송할 단축키 조합 (현재 활성 창에 입력됨)</label>
          <input id="${prefix}keys" type="text" value="${escapeAttr(action.keys)}" placeholder="예: Ctrl+Shift+M, Alt+F9, Win+D, F13" />
        </div>`;
    case "paste_text":
      return `
        <div class="field">
          <label>자동 입력할 텍스트</label>
          <textarea id="${prefix}text" rows="2" placeholder="자주 쓰는 문구, 인사말, 명령어 등">${escapeHtml(action.text)}</textarea>
        </div>
        <label class="checkbox-row">
          <input id="${prefix}enter" type="checkbox" ${action.press_enter ? "checked" : ""} />
          입력 후 Enter 키 자동 누르기
        </label>`;
    case "launch":
      return `
        <div class="field">
          <label>실행 경로 또는 URI (예: notepad.exe, steam://rungameid/...)</label>
          <input id="${prefix}target" type="text" value="${escapeAttr(action.target)}" placeholder="C:\\Program Files\\...\\game.exe" />
        </div>
        <div class="field">
          <label>실행 인자 (선택)</label>
          <input id="${prefix}args" type="text" value="${escapeAttr(action.args ?? "")}" placeholder="옵션 인자" />
        </div>`;
    case "open_url":
      return `
        <div class="field">
          <label>열 웹사이트 주소 (URL)</label>
          <input id="${prefix}url" type="text" value="${escapeAttr(action.url)}" placeholder="https://chzzk.naver.com" />
        </div>
        <div class="field">
          <label>열 브라우저 (선택)</label>
          ${browserSelect(`${prefix}url-browser`, action.browser ?? "")}
        </div>`;
    case "close_app":
      return `
        <div class="field">
          <label>종료할 프로그램 프로세스명</label>
          <input id="${prefix}close-proc" type="text" value="${escapeAttr(action.process_name)}" placeholder="예: notepad.exe, Discord.exe" />
        </div>
        <label class="checkbox-row">
          <input id="${prefix}force" type="checkbox" ${action.force ? "checked" : ""} />
          응답 없을 때 강제 종료 (Terminate)
        </label>`;
    case "run_command":
      return `
        <div class="field">
          <label>실행 쉘</label>
          <select id="${prefix}shell">
            <option value="cmd" ${action.shell === "cmd" ? "selected" : ""}>CMD (명령 프롬프트)</option>
            <option value="power_shell" ${action.shell === "power_shell" ? "selected" : ""}>PowerShell</option>
          </select>
        </div>
        <div class="field">
          <label>명령어 또는 스크립트 경로</label>
          <input id="${prefix}cmd" type="text" value="${escapeAttr(action.command)}" placeholder="예: C:\\scripts\\clean.bat" />
        </div>`;
    case "screenshot":
      return `
        <div class="field">
          <label>캡처 대상 모니터</label>
          <select id="${prefix}ss-target">
            <option value="primary" ${action.target === "primary" ? "selected" : ""}>주 모니터</option>
            <option value="active" ${action.target === "active" ? "selected" : ""}>현재 활성 모니터</option>
            <option value="all" ${action.target === "all" ? "selected" : ""}>전체 모니터</option>
          </select>
        </div>`;
    case "switch_window":
      return `
        <div class="form-row">
          <div class="field">
            <label>프로세스명 (선택)</label>
            <input id="${prefix}proc" type="text" value="${escapeAttr(action.process_name ?? "")}" placeholder="Discord.exe" />
          </div>
          <div class="field">
            <label>창 제목 포함 단어 (선택)</label>
            <input id="${prefix}title" type="text" value="${escapeAttr(action.title_contains ?? "")}" placeholder="치지직" />
          </div>
        </div>`;
    case "system_power":
      return `
        <div class="field">
          <label>시스템 동작</label>
          <select id="${prefix}power">
            <option value="lock" ${action.action === "lock" ? "selected" : ""}>🔒 PC 잠금 (Win+L)</option>
            <option value="monitor_off" ${action.action === "monitor_off" ? "selected" : ""}>🖥️ 모니터 끄기</option>
            <option value="sleep" ${action.action === "sleep" ? "selected" : ""}>🌙 PC 절전 모드</option>
          </select>
        </div>`;
    default:
      return "";
  }
}

function readActionFieldsFromDom(
  root: HTMLElement,
  action: ActionConfig,
  prefix: string
): void {
  const val = (id: string) =>
    (root.querySelector(`#${prefix}${id}`) as HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement | null)
      ?.value ?? "";
  const checked = (id: string) =>
    Boolean((root.querySelector(`#${prefix}${id}`) as HTMLInputElement | null)?.checked);

  switch (action.type) {
    case "browser_mute":
      action.browser = val("browser").trim() || null;
      action.site = null;
      break;
    case "media_play_pause":
      action.browser = val("browser").trim() || null;
      action.site = val("site").trim() || null;
      break;
    case "volume_delta": {
      const n = parseInt(val("delta"), 10);
      action.delta = Number.isNaN(n) ? 5 : Math.max(-50, Math.min(50, n));
      break;
    }
    case "set_volume": {
      const n = parseInt(val("percent"), 10);
      action.percent = Number.isNaN(n) ? 50 : Math.max(0, Math.min(100, n));
      break;
    }
    case "set_audio_device": {
      action.kind = (val("dev-kind") as AudioDeviceKind) || "speaker";
      const sel = root.querySelector(`#${prefix}dev-id`) as HTMLSelectElement | null;
      action.device_id = sel?.value ?? "";
      const selectedOpt = sel?.selectedOptions?.[0];
      action.device_name = selectedOpt?.dataset.name || null;
      break;
    }
    case "app_mute":
      action.process_name = val("app-proc").trim();
      break;
    case "send_hotkey":
      action.keys = val("keys").trim();
      break;
    case "paste_text":
      action.text = val("text");
      action.press_enter = checked("enter");
      break;
    case "launch":
      action.target = val("target").trim();
      action.args = val("args").trim() || null;
      break;
    case "open_url":
      action.url = val("url").trim();
      action.browser = val("url-browser").trim() || null;
      break;
    case "close_app":
      action.process_name = val("close-proc").trim();
      action.force = checked("force");
      break;
    case "run_command":
      action.command = val("cmd").trim();
      action.shell = (val("shell") as CommandShell) || "cmd";
      break;
    case "screenshot":
      action.target = (val("ss-target") as ScreenshotTarget) || "primary";
      break;
    case "switch_window":
      action.process_name = val("proc").trim() || null;
      action.title_contains = val("title").trim() || null;
      break;
    case "system_power":
      action.action = (val("power") as SystemPowerAction) || "lock";
      break;
    default:
      break;
  }
}

export async function openTileEditorModal(
  config: AppConfig,
  tileIndex: number | null,
  onSaved: (updated: AppConfig, warnings: string[]) => void
): Promise<void> {
  if (modalOpen) return;
  modalOpen = true;
  await api.setDeckInteractive(true);

  const [speakers, mics] = await Promise.all([
    api.listAudioDevices("speaker").catch(() => []),
    api.listAudioDevices("mic").catch(() => []),
  ]);
  const devices: DeviceLists = { speaker: speakers, mic: mics };

  const isEdit = tileIndex !== null;
  const existing = isEdit ? config.tiles[tileIndex] : null;
  const draft: Tile = existing
    ? {
        ...structuredClone(existing),
        icon_image_scale: clampImageScale(existing.icon_image_scale),
      }
    : {
        id: `tile-${Date.now()}`,
        label: "새 버튼",
        icon: "⚡",
        icon_image: null,
        icon_image_scale: 100,
        color: "#232836",
        hotkey: null,
        action: { type: "launch", target: "", args: null },
      };

  let showEmojiPicker = false;

  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";

  const close = async () => {
    backdrop.remove();
    modalOpen = false;
    await api.setDeckInteractive(false);
  };

  const render = () => {
    const multiStepsHtml =
      draft.action.type === "multi_action"
        ? `
        <div class="field">
          <div style="display:flex;align-items:center;justify-content:space-between;">
            <label>연속 실행 단계 (${draft.action.steps.length}개)</label>
            <button type="button" class="btn" id="m-add-step" style="padding:3px 8px;font-size:11px;">+ 단계 추가</button>
          </div>
          <div class="multi-steps">
            ${draft.action.steps
              .map(
                (step, idx) => `
              <div class="multi-step-card">
                <div class="multi-step-head">
                  <span class="multi-step-idx">#${idx + 1}</span>
                  <select class="step-type" data-step="${idx}" style="flex:1;padding:4px 6px;font-size:11.5px;">
                    ${buildActionOptionsHtml(step.action.type, true)}
                  </select>
                  ${
                    idx > 0
                      ? `<input class="step-delay" data-step="${idx}" type="number" min="0" max="10000" step="100" value="${step.delay_ms}" title="이전 단계 후 대기(ms)" style="width:66px;padding:4px 6px;font-size:11px;" />`
                      : ""
                  }
                  <button type="button" class="icon-btn step-del" data-step="${idx}" title="단계 삭제">✕</button>
                </div>
                ${renderActionFieldsHtml(step.action, `s${idx}-`, devices)}
              </div>`
              )
              .join("")}
          </div>
        </div>`
        : renderActionFieldsHtml(draft.action, "f-", devices);

    backdrop.innerHTML = `
      <div class="modal-card">
        <div class="modal-header">
          <h3 class="modal-title">${isEdit ? "타일 편집" : "새 타일 추가"}</h3>
          <button class="icon-btn" id="m-close" aria-label="닫기" title="닫기">${icons.close}</button>
        </div>
        <div class="form-grid">
          <div class="tile-preview-stage">
            <button type="button" class="tile" id="m-preview-tile"></button>
            <span class="tile-preview-hint">미리보기 버튼을 눌러 효과를 테스트해 보세요</span>
          </div>

          <div class="form-row">
            <div class="field" style="flex: 2">
              <label>버튼 이름</label>
              <input id="f-label" type="text" value="${escapeAttr(draft.label)}" />
            </div>
            <div class="field" style="flex: 1">
              <label>이모지 아이콘</label>
              <div class="form-row" style="gap: 4px;">
                <input id="f-icon" type="text" value="${escapeAttr(draft.icon)}" style="text-align:center;" />
                <button type="button" class="btn" id="m-emoji-toggle" title="이모지 선택" style="padding: 4px 8px;">😀</button>
              </div>
            </div>
            <div class="field" style="flex: 0.65">
              <label>색상</label>
              <input id="f-color" type="color" value="${escapeAttr(draft.color)}" style="height: 32px; padding: 2px;" />
            </div>
          </div>

          <div class="field">
            <label>추천 색상 팔레트</label>
            <div class="swatch-grid">
              ${TILE_COLOR_SWATCHES.map(
                (sw) =>
                  `<button type="button" class="color-swatch${
                    draft.color.toLowerCase() === sw.color.toLowerCase() ? " active" : ""
                  }" data-color="${sw.color}" title="${sw.name}" aria-label="${sw.name}" style="background:${sw.color};"></button>`
              ).join("")}
            </div>
          </div>

          ${
            showEmojiPicker
              ? `<div class="emoji-picker">
                  ${EMOJI_PRESETS.map(
                    (em) => `<button type="button" class="emoji-opt" data-emoji="${em}">${em}</button>`
                  ).join("")}
                </div>`
              : ""
          }

          <div class="field">
            <label>버튼 배경 이미지 (선택 — 설정 시 이미지가 버튼에 표시됨)</label>
            <div class="img-preview-row">
              ${
                draft.icon_image
                  ? `<img class="img-preview" src="${escapeAttr(draft.icon_image)}" alt="preview" />`
                  : ""
              }
              <input id="f-img-file" type="file" accept="image/*" style="display:none;" />
              <button type="button" class="btn btn-with-icon" id="m-pick-img">${icons.image}<span>이미지 선택</span></button>
              ${
                draft.icon_image
                  ? `<button type="button" class="btn btn-danger" id="m-clear-img">제거</button>`
                  : ""
              }
            </div>
            ${
              draft.icon_image
                ? `
              <div class="field" style="margin-top: 6px;">
                <label>이미지 크기 (<span class="field-val" id="f-img-scale-val">${clampImageScale(draft.icon_image_scale)}</span>%)</label>
                <div class="form-row" style="align-items: center; gap: 8px;">
                  <input class="volume-slider" id="f-img-scale" type="range" min="30" max="150" step="1" value="${clampImageScale(draft.icon_image_scale)}" />
                  <button type="button" class="btn" id="m-reset-img-scale" style="padding: 4px 8px; font-size: 11px;">100%</button>
                </div>
              </div>`
                : ""
            }
          </div>

          <div class="field">
            <label>동작 종류</label>
            <select id="f-action-type">${buildActionOptionsHtml(draft.action.type)}</select>
          </div>

          ${multiStepsHtml}
        </div>

        <div class="modal-footer">
          <div class="btn-group">
            ${
              isEdit
                ? `<button class="btn btn-danger" id="m-delete">삭제</button>
                   <button class="btn" id="m-left" aria-label="앞으로 이동" title="앞으로 이동">${icons.chevronLeft}</button>
                   <button class="btn" id="m-right" aria-label="뒤로 이동" title="뒤로 이동">${icons.chevronRight}</button>`
                : ""
            }
          </div>
          <div class="btn-group">
            <button class="btn" id="m-cancel">취소</button>
            <button class="btn btn-primary" id="m-save">저장</button>
          </div>
        </div>
      </div>
    `;

    const previewTile = backdrop.querySelector("#m-preview-tile") as HTMLButtonElement;
    const labelInput = backdrop.querySelector("#f-label") as HTMLInputElement;
    const iconInput = backdrop.querySelector("#f-icon") as HTMLInputElement;
    const colorInput = backdrop.querySelector("#f-color") as HTMLInputElement;

    const syncPreviewTile = () => {
      const label = labelInput.value.trim();
      const icon = iconInput.value.trim() || "⚡";
      const color = colorInput.value || "#1e2433";
      const hasImg = Boolean(draft.icon_image);
      const imgScale = clampImageScale(draft.icon_image_scale);
      const isCoverImg = hasImg && imgScale >= 100;

      previewTile.className = [
        "tile",
        hasImg ? "has-image" : "",
        isCoverImg ? "has-image-cover" : "",
        !label ? "no-label" : "",
      ]
        .filter(Boolean)
        .join(" ");
      previewTile.style.setProperty("--tile-bg", color);
      const imgHtml =
        hasImg && draft.icon_image
          ? isCoverImg
            ? `<img class="tile-img is-cover" src="${escapeAttr(draft.icon_image)}" alt=""${
                imgScale > 100 ? ` style="transform:scale(${(imgScale / 100).toFixed(2)});"` : ""
              } />`
            : `<img class="tile-img is-contained" src="${escapeAttr(draft.icon_image)}" alt="" style="width:${imgScale}%;height:${imgScale}%;" />`
          : "";
      previewTile.innerHTML = `
        ${imgHtml}
        ${hasImg ? "" : `<span class="tile-icon">${escapeHtml(icon)}</span>`}
        ${label ? `<span class="tile-label">${escapeHtml(label)}</span>` : ""}
      `;

      backdrop.querySelectorAll<HTMLButtonElement>(".color-swatch").forEach((sw) => {
        sw.classList.toggle(
          "active",
          (sw.dataset.color ?? "").toLowerCase() === color.toLowerCase()
        );
      });
    };

    syncPreviewTile();

    const imgScaleInput = backdrop.querySelector("#f-img-scale") as HTMLInputElement | null;
    const imgScaleVal = backdrop.querySelector("#f-img-scale-val") as HTMLSpanElement | null;
    imgScaleInput?.addEventListener("input", () => {
      draft.icon_image_scale = clampImageScale(parseInt(imgScaleInput.value, 10));
      if (imgScaleVal) imgScaleVal.textContent = String(draft.icon_image_scale);
      syncPreviewTile();
    });
    backdrop.querySelector("#m-reset-img-scale")?.addEventListener("click", () => {
      draft.icon_image_scale = 100;
      if (imgScaleInput) imgScaleInput.value = "100";
      if (imgScaleVal) imgScaleVal.textContent = "100";
      syncPreviewTile();
    });

    previewTile.addEventListener("click", (e) => {
      triggerTilePressEffect(previewTile, normalizePressEffect(config.press_effect), e);
      playClickSound(normalizeClickSound(config.click_sound));
    });

    labelInput.addEventListener("input", syncPreviewTile);
    iconInput.addEventListener("input", syncPreviewTile);
    colorInput.addEventListener("input", syncPreviewTile);

    backdrop.querySelectorAll<HTMLButtonElement>(".color-swatch").forEach((sw) => {
      sw.addEventListener("click", () => {
        const picked = sw.dataset.color;
        if (!picked) return;
        colorInput.value = picked;
        draft.color = picked;
        syncPreviewTile();
      });
    });

    const syncCommonFields = () => {
      draft.label = (
        backdrop.querySelector("#f-label") as HTMLInputElement
      ).value.trim();
      draft.icon =
        (backdrop.querySelector("#f-icon") as HTMLInputElement).value.trim() ||
        "⚡";
      draft.color =
        (backdrop.querySelector("#f-color") as HTMLInputElement).value ||
        "#232836";
      const scaleEl = backdrop.querySelector("#f-img-scale") as HTMLInputElement | null;
      if (scaleEl) {
        draft.icon_image_scale = clampImageScale(parseInt(scaleEl.value, 10));
      }
      draft.hotkey = null;

      if (draft.action.type === "multi_action") {
        draft.action.steps.forEach((step, idx) => {
          readActionFieldsFromDom(backdrop, step.action, `s${idx}-`);
          const delayEl = backdrop.querySelector(
            `.step-delay[data-step="${idx}"]`
          ) as HTMLInputElement | null;
          if (delayEl) {
            const d = parseInt(delayEl.value, 10);
            step.delay_ms = Number.isNaN(d) ? 0 : Math.max(0, Math.min(10000, d));
          }
        });
      } else {
        readActionFieldsFromDom(backdrop, draft.action, "f-");
      }
    };

    backdrop.querySelector("#m-emoji-toggle")?.addEventListener("click", () => {
      syncCommonFields();
      showEmojiPicker = !showEmojiPicker;
      render();
    });

    backdrop.querySelectorAll<HTMLButtonElement>(".emoji-opt").forEach((btn) => {
      btn.addEventListener("click", () => {
        syncCommonFields();
        draft.icon = btn.dataset.emoji || "⚡";
        showEmojiPicker = false;
        render();
      });
    });

    const imgInput = backdrop.querySelector("#f-img-file") as HTMLInputElement | null;
    backdrop.querySelector("#m-pick-img")?.addEventListener("click", () => {
      imgInput?.click();
    });

    imgInput?.addEventListener("change", async () => {
      const file = imgInput.files?.[0];
      if (!file) return;
      syncCommonFields();
      try {
        draft.icon_image = await resizeImageFileToDataUrl(file);
        render();
      } catch (err) {
        onSaved(config, [String(err)]);
      }
    });

    backdrop.querySelector("#m-clear-img")?.addEventListener("click", () => {
      syncCommonFields();
      draft.icon_image = null;
      render();
    });

    backdrop.querySelector("#f-action-type")?.addEventListener("change", (e) => {
      syncCommonFields();
      const nextType = (e.target as HTMLSelectElement).value as ActionConfig["type"];
      draft.action = defaultActionForType(nextType);
      render();
    });

    backdrop.querySelectorAll<HTMLSelectElement>(".audio-kind-select").forEach((sel) => {
      sel.addEventListener("change", () => {
        syncCommonFields();
        const prefix = sel.dataset.prefix ?? "";
        const nextKind = sel.value as AudioDeviceKind;
        const list = nextKind === "mic" ? devices.mic : devices.speaker;
        const first = list[0];
        if (prefix === "f-" && draft.action.type === "set_audio_device") {
          draft.action.kind = nextKind;
          draft.action.device_id = first?.id ?? "";
          draft.action.device_name = first?.name ?? null;
        } else if (prefix.startsWith("s") && draft.action.type === "multi_action") {
          const idx = parseInt(prefix.slice(1), 10);
          const step = draft.action.steps[idx];
          if (step && step.action.type === "set_audio_device") {
            step.action.kind = nextKind;
            step.action.device_id = first?.id ?? "";
            step.action.device_name = first?.name ?? null;
          }
        }
        render();
      });
    });

    if (draft.action.type === "multi_action") {
      backdrop.querySelector("#m-add-step")?.addEventListener("click", () => {
        syncCommonFields();
        if (draft.action.type === "multi_action") {
          draft.action.steps.push({
            action: { type: "set_volume", percent: 50 },
            delay_ms: 200,
          });
          render();
        }
      });

      backdrop.querySelectorAll<HTMLSelectElement>(".step-type").forEach((sel) => {
        sel.addEventListener("change", () => {
          syncCommonFields();
          const idx = parseInt(sel.dataset.step ?? "0", 10);
          if (draft.action.type === "multi_action" && draft.action.steps[idx]) {
            draft.action.steps[idx].action = defaultActionForType(
              sel.value as ActionConfig["type"]
            );
            render();
          }
        });
      });

      backdrop.querySelectorAll<HTMLButtonElement>(".step-del").forEach((btn) => {
        btn.addEventListener("click", () => {
          syncCommonFields();
          const idx = parseInt(btn.dataset.step ?? "0", 10);
          if (draft.action.type === "multi_action") {
            draft.action.steps.splice(idx, 1);
            render();
          }
        });
      });
    }

    backdrop.querySelector("#m-close")?.addEventListener("click", () => void close());
    backdrop.querySelector("#m-cancel")?.addEventListener("click", () => void close());

    backdrop.querySelector("#m-delete")?.addEventListener("click", async () => {
      if (tileIndex === null) return;
      const next = structuredClone(config);
      next.tiles.splice(tileIndex, 1);
      try {
        const warnings = await api.saveConfig(next);
        onSaved(next, warnings);
        await close();
      } catch (err) {
        onSaved(config, [`저장 실패: ${String(err)}`]);
      }
    });

    const moveTile = async (dir: -1 | 1) => {
      if (tileIndex === null) return;
      const targetIdx = tileIndex + dir;
      if (targetIdx < 0 || targetIdx >= config.tiles.length) return;
      syncCommonFields();
      const next = structuredClone(config);
      next.tiles[tileIndex] = draft;
      const [moved] = next.tiles.splice(tileIndex, 1);
      next.tiles.splice(targetIdx, 0, moved);
      try {
        const warnings = await api.saveConfig(next);
        onSaved(next, warnings);
        await close();
      } catch (err) {
        onSaved(config, [`저장 실패: ${String(err)}`]);
      }
    };

    backdrop.querySelector("#m-left")?.addEventListener("click", () => void moveTile(-1));
    backdrop.querySelector("#m-right")?.addEventListener("click", () => void moveTile(1));

    backdrop.querySelector("#m-save")?.addEventListener("click", async () => {
      syncCommonFields();
      const next = structuredClone(config);
      if (tileIndex !== null) {
        next.tiles[tileIndex] = draft;
      } else {
        next.tiles.push(draft);
      }
      try {
        const warnings = await api.saveConfig(next);
        onSaved(next, warnings);
        await close();
      } catch (err) {
        onSaved(config, [`저장 실패: ${String(err)}`]);
      }
    });
  };

  render();
  document.body.appendChild(backdrop);
}

export async function openSettingsModal(
  config: AppConfig,
  onSaved: (updated: AppConfig, warnings: string[]) => void,
  onPreview?: (preview: AppConfig) => void
): Promise<void> {
  if (modalOpen) return;
  modalOpen = true;
  await api.setDeckInteractive(true);

  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";

  let draftTheme: ThemeId = normalizeTheme(config.theme);
  let draftTileStyle: TileStyle = normalizeTileStyle(config.tile_style);
  let draftPressEffect: PressEffect = normalizePressEffect(config.press_effect);
  let draftClickSound: ClickSound = normalizeClickSound(config.click_sound);
  let draftTileRadius: number = clampTileRadius(config.tile_radius);
  let draftLayoutOrientation: LayoutOrientation = normalizeLayoutOrientation(
    config.layout_orientation
  );
  let draftCloseBehavior: CloseBehavior = normalizeCloseBehavior(config.close_behavior);
  let draftBgColor: string = config.background_color || getThemePreset(draftTheme).bg;
  let draftBgDim: number = config.background_dim ?? 35;
  let draftBgImage: string | null = config.background_image ?? null;

  const emitPreview = () => {
    if (!onPreview) return;
    onPreview({
      ...config,
      theme: draftTheme,
      tile_style: draftTileStyle,
      press_effect: draftPressEffect,
      click_sound: draftClickSound,
      tile_radius: draftTileRadius,
      layout_orientation: draftLayoutOrientation,
      background_color: draftBgColor,
      background_dim: draftBgDim,
      background_image: draftBgImage,
    });
  };

  const close = async (revert = true) => {
    if (revert) {
      onPreview?.(config);
    }
    backdrop.remove();
    modalOpen = false;
    await api.setDeckInteractive(false);
  };

  const renderSettings = () => {
    const curCols =
      (backdrop.querySelector("#s-cols") as HTMLInputElement | null)?.value ??
      String(config.columns);
    const curVolStep =
      (backdrop.querySelector("#s-vol-step") as HTMLInputElement | null)?.value ??
      String(config.volume_step);
    const curDeckHk =
      (backdrop.querySelector("#s-deck-hk") as HTMLInputElement | null)?.value ??
      config.deck_toggle_hotkey;
    const curPalHk =
      (backdrop.querySelector("#s-pal-hk") as HTMLInputElement | null)?.value ??
      config.palette_hotkey;
    const curSsDir =
      (backdrop.querySelector("#s-ss-dir") as HTMLInputElement | null)?.value ??
      config.screenshot_dir;
    const curSsClip =
      (backdrop.querySelector("#s-ss-clip") as HTMLInputElement | null)?.checked ??
      config.screenshot_copy_clipboard;
    const curBrowsers =
      (backdrop.querySelector("#s-browsers") as HTMLInputElement | null)?.value ??
      config.browser_processes.join(", ");

    backdrop.innerHTML = `
      <div class="modal-card">
        <div class="modal-header">
          <h3 class="modal-title">MiniDeck 설정</h3>
          <button class="icon-btn" id="s-close" aria-label="닫기" title="닫기">${icons.close}</button>
        </div>
        <div class="form-grid">
          <div class="settings-section">
            <div class="settings-section-title">${icons.sparkles}<span>외형 &amp; 효과 꾸미기</span></div>

            <div class="field">
              <label>테마 프리셋</label>
              <div class="theme-grid">
                ${THEME_PRESETS.map(
                  (t) => `
                  <button type="button" class="theme-chip${draftTheme === t.id ? " active" : ""}" data-theme-id="${t.id}">
                    <span class="theme-swatch" style="background:${t.bg};">
                      <span class="theme-swatch-accent" style="background:${t.accent};"></span>
                    </span>
                    <span>${t.name}</span>
                  </button>`
                ).join("")}
              </div>
            </div>

            <div class="field">
              <label>배치 방향 (볼륨 · 버튼 기준)</label>
              <div class="segment-group">
                ${LAYOUT_ORIENTATION_OPTIONS.map(
                  (opt) =>
                    `<button type="button" class="segment-btn${
                      draftLayoutOrientation === opt.id ? " active" : ""
                    }" data-layout-orientation="${opt.id}">${opt.label}</button>`
                ).join("")}
              </div>
            </div>

            <div class="field">
              <label>타일 질감 스타일</label>
              <div class="segment-group">
                ${TILE_STYLE_OPTIONS.map(
                  (opt) =>
                    `<button type="button" class="segment-btn${
                      draftTileStyle === opt.id ? " active" : ""
                    }" data-tile-style="${opt.id}" title="${opt.desc}">${opt.label}</button>`
                ).join("")}
              </div>
            </div>

            <div class="field">
              <label>버튼 눌림 효과</label>
              <div class="segment-group">
                ${PRESS_EFFECT_OPTIONS.map(
                  (opt) =>
                    `<button type="button" class="segment-btn${
                      draftPressEffect === opt.id ? " active" : ""
                    }" data-press-effect="${opt.id}">${opt.label}</button>`
                ).join("")}
              </div>
            </div>

            <div class="field">
              <label>클릭 효과음</label>
              <div class="segment-group">
                ${CLICK_SOUND_OPTIONS.map(
                  (opt) =>
                    `<button type="button" class="segment-btn${
                      draftClickSound === opt.id ? " active" : ""
                    }" data-click-sound="${opt.id}">${opt.label}</button>`
                ).join("")}
              </div>
            </div>

            <div class="field">
              <label>타일 모서리 둥글기 (<span class="field-val" id="s-radius-val">${draftTileRadius}</span>px)</label>
              <input class="volume-slider" id="s-tile-radius" type="range" min="8" max="20" value="${draftTileRadius}" />
            </div>

            <div class="form-row">
              <div class="field">
                <label>덱 배경 색상</label>
                <div class="form-row" style="gap: 6px; align-items: center;">
                  <input id="s-bg-color" type="color" value="${escapeAttr(draftBgColor)}" style="height: 32px; padding: 2px; flex: 1;" />
                  <button type="button" class="btn" id="s-bg-color-reset" style="padding: 5px 8px; font-size: 11px;">테마 기본</button>
                </div>
              </div>
              <div class="field">
                <label>배경 이미지 어둡기 (<span class="field-val" id="s-bg-dim-val">${draftBgDim}</span>%)</label>
                <input class="volume-slider" id="s-bg-dim" type="range" min="0" max="85" value="${draftBgDim}" style="margin-top: 10px;" />
              </div>
            </div>

            <div class="field">
              <label>덱 배경 이미지</label>
              <div class="img-preview-row">
                ${
                  draftBgImage
                    ? `<img class="img-preview" src="${escapeAttr(draftBgImage)}" alt="bg-preview" />`
                    : ""
                }
                <input id="s-bg-file" type="file" accept="image/*" style="display:none;" />
                <button type="button" class="btn btn-with-icon" id="s-pick-bg">${icons.image}<span>배경 이미지 선택</span></button>
                ${
                  draftBgImage
                    ? `<button type="button" class="btn btn-danger" id="s-clear-bg">제거</button>`
                    : ""
                }
              </div>
            </div>
          </div>

          <div class="settings-section">
            <div class="settings-section-title">${icons.settings}<span>기본 동작 &amp; 단축키</span></div>

            <div class="form-row">
              <div class="field">
                <label>${
                  draftLayoutOrientation === "vertical"
                    ? "세로 한 줄 버튼 수 (2~6)"
                    : "가로 한 줄 버튼 수 (2~6)"
                }</label>
                <input id="s-cols" type="number" min="2" max="6" value="${escapeAttr(curCols)}" />
              </div>
              <div class="field">
                <label>기본 볼륨 단위 (%)</label>
                <input id="s-vol-step" type="number" min="1" max="25" value="${escapeAttr(curVolStep)}" />
              </div>
            </div>

            <div class="field">
              <label>닫기(✕) 버튼 동작</label>
              <div class="segment-group">
                ${CLOSE_BEHAVIOR_OPTIONS.map(
                  (opt) =>
                    `<button type="button" class="segment-btn${
                      draftCloseBehavior === opt.id ? " active" : ""
                    }" data-close-behavior="${opt.id}">${opt.label}</button>`
                ).join("")}
              </div>
            </div>

            <div class="field">
              <label>덱 보이기/숨기기 단축키 (비우면 미사용)</label>
              <input id="s-deck-hk" type="text" value="${escapeAttr(curDeckHk)}" />
            </div>
            <div class="field">
              <label>퀵 명령어 팔레트 단축키 (비우면 미사용)</label>
              <input id="s-pal-hk" type="text" value="${escapeAttr(curPalHk)}" />
            </div>
            <div class="field">
              <label>스크린샷 저장 폴더</label>
              <input id="s-ss-dir" type="text" value="${escapeAttr(curSsDir)}" />
            </div>
            <label class="checkbox-row">
              <input id="s-ss-clip" type="checkbox" ${curSsClip ? "checked" : ""} />
              스크린샷 촬영 시 클립보드에도 복사
            </label>
            <div class="field">
              <label>음소거 대상 브라우저 프로세스 (쉼표 구분)</label>
              <input id="s-browsers" type="text" value="${escapeAttr(curBrowsers)}" />
            </div>
          </div>
        </div>
        <div class="modal-footer">
          <button class="btn" id="s-open-cfg">설정 폴더 열기</button>
          <div class="btn-group">
            <button class="btn" id="s-cancel">취소</button>
            <button class="btn btn-primary" id="s-save">저장</button>
          </div>
        </div>
      </div>
    `;

    backdrop.querySelector("#s-close")?.addEventListener("click", () => void close(true));
    backdrop.querySelector("#s-cancel")?.addEventListener("click", () => void close(true));
    backdrop.querySelector("#s-open-cfg")?.addEventListener("click", () => {
      void api.openConfigFolder();
    });

    backdrop.querySelectorAll<HTMLButtonElement>(".theme-chip").forEach((chip) => {
      chip.addEventListener("click", () => {
        draftTheme = normalizeTheme(chip.dataset.themeId);
        draftBgColor = getThemePreset(draftTheme).bg;
        emitPreview();
        renderSettings();
      });
    });

    backdrop.querySelectorAll<HTMLButtonElement>("[data-layout-orientation]").forEach((btn) => {
      btn.addEventListener("click", () => {
        draftLayoutOrientation = normalizeLayoutOrientation(btn.dataset.layoutOrientation);
        emitPreview();
        renderSettings();
      });
    });

    backdrop.querySelectorAll<HTMLButtonElement>("[data-close-behavior]").forEach((btn) => {
      btn.addEventListener("click", () => {
        draftCloseBehavior = normalizeCloseBehavior(btn.dataset.closeBehavior);
        renderSettings();
      });
    });

    backdrop.querySelectorAll<HTMLButtonElement>("[data-tile-style]").forEach((btn) => {
      btn.addEventListener("click", () => {
        draftTileStyle = normalizeTileStyle(btn.dataset.tileStyle);
        emitPreview();
        renderSettings();
      });
    });

    backdrop.querySelectorAll<HTMLButtonElement>("[data-press-effect]").forEach((btn) => {
      btn.addEventListener("click", () => {
        draftPressEffect = normalizePressEffect(btn.dataset.pressEffect);
        emitPreview();
        renderSettings();
      });
    });

    backdrop.querySelectorAll<HTMLButtonElement>("[data-click-sound]").forEach((btn) => {
      btn.addEventListener("click", () => {
        draftClickSound = normalizeClickSound(btn.dataset.clickSound);
        playClickSound(draftClickSound);
        emitPreview();
        renderSettings();
      });
    });

    const radiusInput = backdrop.querySelector("#s-tile-radius") as HTMLInputElement;
    const radiusVal = backdrop.querySelector("#s-radius-val") as HTMLSpanElement;
    radiusInput?.addEventListener("input", () => {
      draftTileRadius = clampTileRadius(parseInt(radiusInput.value, 10));
      radiusVal.textContent = String(draftTileRadius);
      emitPreview();
    });

    const bgColorInput = backdrop.querySelector("#s-bg-color") as HTMLInputElement;
    bgColorInput?.addEventListener("input", () => {
      draftBgColor = bgColorInput.value || getThemePreset(draftTheme).bg;
      emitPreview();
    });
    backdrop.querySelector("#s-bg-color-reset")?.addEventListener("click", () => {
      draftBgColor = getThemePreset(draftTheme).bg;
      bgColorInput.value = draftBgColor;
      emitPreview();
    });

    const dimInput = backdrop.querySelector("#s-bg-dim") as HTMLInputElement;
    const dimVal = backdrop.querySelector("#s-bg-dim-val") as HTMLSpanElement;
    dimInput?.addEventListener("input", () => {
      draftBgDim = Math.max(0, Math.min(85, parseInt(dimInput.value, 10) || 0));
      dimVal.textContent = String(draftBgDim);
      emitPreview();
    });

    const bgFileInput = backdrop.querySelector("#s-bg-file") as HTMLInputElement | null;
    backdrop.querySelector("#s-pick-bg")?.addEventListener("click", () => {
      bgFileInput?.click();
    });
    bgFileInput?.addEventListener("change", async () => {
      const file = bgFileInput.files?.[0];
      if (!file) return;
      try {
        draftBgImage = await resizeImageFileToDataUrl(file, 1280);
        emitPreview();
        renderSettings();
      } catch (err) {
        onSaved(config, [String(err)]);
      }
    });
    backdrop.querySelector("#s-clear-bg")?.addEventListener("click", () => {
      draftBgImage = null;
      emitPreview();
      renderSettings();
    });

    backdrop.querySelector("#s-save")?.addEventListener("click", async () => {
      const next = structuredClone(config);
      const cols = parseInt((backdrop.querySelector("#s-cols") as HTMLInputElement).value, 10);
      const volStep = parseInt((backdrop.querySelector("#s-vol-step") as HTMLInputElement).value, 10);
      next.columns = Number.isNaN(cols) ? 4 : Math.max(2, Math.min(6, cols));
      next.volume_step = Number.isNaN(volStep) ? 5 : Math.max(1, Math.min(25, volStep));
      next.theme = draftTheme;
      next.tile_style = draftTileStyle;
      next.press_effect = draftPressEffect;
      next.click_sound = draftClickSound;
      next.tile_radius = draftTileRadius;
      next.layout_orientation = draftLayoutOrientation;
      next.close_behavior = draftCloseBehavior;
      next.background_color = draftBgColor || getThemePreset(draftTheme).bg;
      next.background_image = draftBgImage;
      next.background_dim = draftBgDim;
      next.deck_toggle_hotkey = (backdrop.querySelector("#s-deck-hk") as HTMLInputElement).value.trim();
      next.palette_hotkey = (backdrop.querySelector("#s-pal-hk") as HTMLInputElement).value.trim();
      next.screenshot_dir = (backdrop.querySelector("#s-ss-dir") as HTMLInputElement).value.trim();
      next.screenshot_copy_clipboard = (backdrop.querySelector("#s-ss-clip") as HTMLInputElement).checked;
      next.browser_processes = (backdrop.querySelector("#s-browsers") as HTMLInputElement).value
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean);

      try {
        const warnings = await api.saveConfig(next);
        onSaved(next, warnings);
        await close(false);
      } catch (err) {
        onSaved(config, [`설정 저장 실패: ${String(err)}`]);
      }
    });
  };

  renderSettings();
  document.body.appendChild(backdrop);
}

export async function openCloseConfirmModal(
  config: AppConfig,
  onSaved: (updated: AppConfig) => void
): Promise<void> {
  if (modalOpen) return;
  modalOpen = true;
  await api.setDeckInteractive(true);

  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";

  const close = async () => {
    backdrop.remove();
    modalOpen = false;
    await api.setDeckInteractive(false);
  };

  backdrop.innerHTML = `
    <div class="modal-card" style="max-width: 340px;">
      <div class="modal-header">
        <h3 class="modal-title">MiniDeck 닫기</h3>
        <button class="icon-btn" id="c-close" aria-label="닫기" title="닫기">${icons.close}</button>
      </div>
      <div class="form-grid">
        <p class="confirm-desc">닫기(✕) 버튼을 눌렀을 때 프로그램을 트레이로 숨길지, 완전히 종료할지 선택해 주세요.</p>
        <label class="checkbox-row">
          <input id="c-remember" type="checkbox" checked />
          이 선택을 기억하기 (설정에서 언제든 변경 가능)
        </label>
      </div>
      <div class="modal-footer">
        <button class="btn" id="c-cancel">취소</button>
        <div class="btn-group">
          <button class="btn" id="c-minimize">트레이 숨기기</button>
          <button class="btn btn-danger" id="c-exit">완전 종료</button>
        </div>
      </div>
    </div>
  `;

  const applyChoice = async (choice: "minimize" | "exit") => {
    const remember = (backdrop.querySelector("#c-remember") as HTMLInputElement | null)?.checked;
    if (remember) {
      const next = structuredClone(config);
      next.close_behavior = choice;
      try {
        await api.saveConfig(next);
        onSaved(next);
      } catch {
        // Proceed with requested action even if saving preference fails
      }
    }
    backdrop.remove();
    modalOpen = false;
    if (choice === "minimize") {
      await api.hideDeck();
    } else {
      await api.quitApp();
    }
  };

  backdrop.querySelector("#c-close")?.addEventListener("click", () => void close());
  backdrop.querySelector("#c-cancel")?.addEventListener("click", () => void close());
  backdrop.querySelector("#c-minimize")?.addEventListener("click", () => void applyChoice("minimize"));
  backdrop.querySelector("#c-exit")?.addEventListener("click", () => void applyChoice("exit"));

  document.body.appendChild(backdrop);
}

function escapeAttr(val: string): string {
  return val
    .replaceAll("&", "&amp;")
    .replaceAll('"', "&quot;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}

function escapeHtml(val: string): string {
  return val
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}
