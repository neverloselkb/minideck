import { api } from "../api";
import type { ActionConfig, AppConfig, ScreenshotTarget, Tile } from "../types";

const ACTION_LABELS: Record<ActionConfig["type"], string> = {
  browser_mute: "치지직/유튜브 음소거 토글 (브라우저)",
  media_play_pause: "미디어 재생 / 일시정지",
  volume_delta: "볼륨 조절 (+/-)",
  master_mute: "시스템 전체 음소거",
  launch: "게임 / 프로그램 실행",
  screenshot: "스크린샷 촬영",
  open_screenshot_folder: "스크린샷 폴더 열기",
  switch_window: "특정 프로그램으로 화면 전환",
};

let modalOpen = false;

const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "ShiftLeft",
  "ShiftRight",
  "AltLeft",
  "AltRight",
  "MetaLeft",
  "MetaRight",
]);

function codeToShortcutKey(code: string): string | null {
  if (!code || MODIFIER_CODES.has(code)) return null;
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit[0-9]$/.test(code)) return code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(code)) return code;
  const direct = new Set([
    "Space",
    "Equal",
    "Minus",
    "BracketLeft",
    "BracketRight",
    "Backslash",
    "Semicolon",
    "Quote",
    "Comma",
    "Period",
    "Slash",
    "Backquote",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Insert",
    "Tab",
  ]);
  return direct.has(code) ? code : null;
}

function formatRecordedKey(e: KeyboardEvent): string | null {
  const mainKey = codeToShortcutKey(e.code);
  if (!mainKey) return null;
  const parts: string[] = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Super");
  parts.push(mainKey);
  return parts.join("+");
}

function defaultActionForType(type: ActionConfig["type"]): ActionConfig {
  switch (type) {
    case "browser_mute":
      return { type: "browser_mute", browser: null, site: null };
    case "media_play_pause":
      return { type: "media_play_pause", browser: null, site: null };
    case "volume_delta":
      return { type: "volume_delta", delta: 5 };
    case "master_mute":
      return { type: "master_mute" };
    case "launch":
      return { type: "launch", target: "", args: null };
    case "screenshot":
      return { type: "screenshot", target: "primary" };
    case "open_screenshot_folder":
      return { type: "open_screenshot_folder" };
    case "switch_window":
      return { type: "switch_window", process_name: "", title_contains: "" };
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

  const isEdit = tileIndex !== null;
  const existing = isEdit ? config.tiles[tileIndex] : null;
  const draft: Tile = existing
    ? structuredClone(existing)
    : {
        id: `tile-${Date.now()}`,
        label: "새 버튼",
        icon: "⚡",
        color: "#232836",
        hotkey: null,
        action: { type: "launch", target: "", args: null },
      };

  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";

  const close = async () => {
    backdrop.remove();
    modalOpen = false;
    await api.setDeckInteractive(false);
  };

  const render = () => {
    const actionFieldsHtml = (() => {
      switch (draft.action.type) {
        case "browser_mute":
        case "media_play_pause": {
          const curBrowser = draft.action.browser ?? "";
          const curSite = draft.action.site ?? "";
          return `
            <div class="field">
              <label>대상 브라우저 (선택 — 비우면 연결된 브라우저 전체)</label>
              <select id="f-browser">
                <option value="" ${curBrowser === "" ? "selected" : ""}>전체 (자동)</option>
                <option value="chrome" ${curBrowser === "chrome" ? "selected" : ""}>Chrome</option>
                <option value="edge" ${curBrowser === "edge" ? "selected" : ""}>Edge</option>
                <option value="whale" ${curBrowser === "whale" ? "selected" : ""}>Whale</option>
                <option value="brave" ${curBrowser === "brave" ? "selected" : ""}>Brave</option>
                <option value="opera" ${curBrowser === "opera" ? "selected" : ""}>Opera</option>
              </select>
            </div>
            <div class="field">
              <label>대상 사이트 (선택 — 비활성 탭도 개별 제어)</label>
              <input id="f-site" type="text" list="site-presets" value="${escapeAttr(curSite)}" placeholder="예: youtube.com, chzzk.naver.com (비우면 활성 미디어 탭)" />
              <datalist id="site-presets">
                <option value="youtube.com">YouTube</option>
                <option value="chzzk.naver.com">치지직 (Chzzk)</option>
                <option value="twitch.tv">Twitch</option>
              </datalist>
            </div>`;
        }
        case "volume_delta":
          return `
            <div class="field">
              <label>볼륨 변화량 (예: -5 또는 5)</label>
              <input id="f-delta" type="number" min="-50" max="50" value="${draft.action.delta}" />
            </div>`;
        case "launch":
          return `
            <div class="field">
              <label>실행 경로 또는 URI (예: notepad.exe, steam://rungameid/...)</label>
              <input id="f-target" type="text" value="${escapeAttr(draft.action.target)}" placeholder="C:\\Program Files\\...\\game.exe" />
            </div>
            <div class="field">
              <label>실행 인자 (선택)</label>
              <input id="f-args" type="text" value="${escapeAttr(draft.action.args ?? "")}" placeholder="옵션 인자" />
            </div>`;
        case "screenshot":
          return `
            <div class="field">
              <label>캡처 대상 모니터</label>
              <select id="f-ss-target">
                <option value="primary" ${draft.action.target === "primary" ? "selected" : ""}>주 모니터</option>
                <option value="active" ${draft.action.target === "active" ? "selected" : ""}>현재 활성 모니터</option>
                <option value="all" ${draft.action.target === "all" ? "selected" : ""}>전체 모니터</option>
              </select>
            </div>`;
        case "switch_window":
          return `
            <div class="field">
              <label>프로세스명 (예: Discord.exe, chrome.exe)</label>
              <input id="f-proc" type="text" value="${escapeAttr(draft.action.process_name ?? "")}" placeholder="Discord.exe" />
            </div>
            <div class="field">
              <label>창 제목 포함 단어 (선택, 예: 치지직)</label>
              <input id="f-title" type="text" value="${escapeAttr(draft.action.title_contains ?? "")}" placeholder="치지직" />
            </div>`;
        default:
          return "";
      }
    })();

    const actionOptions = (Object.keys(ACTION_LABELS) as ActionConfig["type"][])
      .map(
        (key) =>
          `<option value="${key}" ${draft.action.type === key ? "selected" : ""}>${ACTION_LABELS[key]}</option>`
      )
      .join("");

    backdrop.innerHTML = `
      <div class="modal-card">
        <div class="modal-header">
          <h3 class="modal-title">${isEdit ? "타일 편집" : "새 타일 추가"}</h3>
          <button class="icon-btn" id="m-close" title="닫기">✕</button>
        </div>
        <div class="form-grid">
          <div class="form-row">
            <div class="field" style="flex: 2">
              <label>버튼 이름</label>
              <input id="f-label" type="text" value="${escapeAttr(draft.label)}" />
            </div>
            <div class="field" style="flex: 0.7">
              <label>아이콘</label>
              <input id="f-icon" type="text" value="${escapeAttr(draft.icon)}" />
            </div>
            <div class="field" style="flex: 0.6">
              <label>색상</label>
              <input id="f-color" type="color" value="${escapeAttr(draft.color)}" style="height: 31px; padding: 2px;" />
            </div>
          </div>

          <div class="field">
            <label>동작 종류</label>
            <select id="f-action-type">${actionOptions}</select>
          </div>

          ${actionFieldsHtml}

          <div class="field">
            <label>글로벌 단축키 (직접 입력하거나 '키 녹화' 클릭, 예: Ctrl+M)</label>
            <div class="form-row">
              <input id="f-hotkey" type="text" value="${escapeAttr(draft.hotkey ?? "")}" placeholder="예: Ctrl+M, Ctrl+Alt+M" />
              <button type="button" class="btn" id="m-record-hk" style="white-space: nowrap;">🎹 키 녹화</button>
            </div>
          </div>
        </div>

        <div class="modal-footer">
          <div class="btn-group">
            ${
              isEdit
                ? `<button class="btn btn-danger" id="m-delete">삭제</button>
                   <button class="btn" id="m-left" title="앞으로 이동">◀</button>
                   <button class="btn" id="m-right" title="뒤로 이동">▶</button>`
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

    const syncCommonFields = () => {
      draft.label =
        (backdrop.querySelector("#f-label") as HTMLInputElement).value.trim() ||
        "버튼";
      draft.icon =
        (backdrop.querySelector("#f-icon") as HTMLInputElement).value.trim() ||
        "⚡";
      draft.color =
        (backdrop.querySelector("#f-color") as HTMLInputElement).value ||
        "#232836";
      const hk = (
        backdrop.querySelector("#f-hotkey") as HTMLInputElement
      ).value.trim();
      draft.hotkey = hk.length > 0 ? hk : null;

      if (draft.action.type === "browser_mute" || draft.action.type === "media_play_pause") {
        const b = (backdrop.querySelector("#f-browser") as HTMLSelectElement).value.trim();
        const s = (backdrop.querySelector("#f-site") as HTMLInputElement).value.trim();
        draft.action.browser = b || null;
        draft.action.site = s || null;
      } else if (draft.action.type === "volume_delta") {
        const val = parseInt(
          (backdrop.querySelector("#f-delta") as HTMLInputElement).value,
          10
        );
        draft.action.delta = Number.isNaN(val) ? 5 : Math.max(-50, Math.min(50, val));
      } else if (draft.action.type === "launch") {
        draft.action.target = (
          backdrop.querySelector("#f-target") as HTMLInputElement
        ).value.trim();
        const args = (
          backdrop.querySelector("#f-args") as HTMLInputElement
        ).value.trim();
        draft.action.args = args || null;
      } else if (draft.action.type === "screenshot") {
        draft.action.target = (
          backdrop.querySelector("#f-ss-target") as HTMLSelectElement
        ).value as ScreenshotTarget;
      } else if (draft.action.type === "switch_window") {
        const proc = (
          backdrop.querySelector("#f-proc") as HTMLInputElement
        ).value.trim();
        const title = (
          backdrop.querySelector("#f-title") as HTMLInputElement
        ).value.trim();
        draft.action.process_name = proc || null;
        draft.action.title_contains = title || null;
      }
    };

    backdrop.querySelector("#f-action-type")?.addEventListener("change", (e) => {
      syncCommonFields();
      const nextType = (e.target as HTMLSelectElement).value as ActionConfig["type"];
      draft.action = defaultActionForType(nextType);
      render();
    });

    const hkInput = backdrop.querySelector("#f-hotkey") as HTMLInputElement;
    const recordBtn = backdrop.querySelector("#m-record-hk") as HTMLButtonElement;
    let recordingHotkey = false;

    const setRecording = (on: boolean) => {
      recordingHotkey = on;
      recordBtn.textContent = on ? "⏹ 입력 대기..." : "🎹 키 녹화";
      recordBtn.classList.toggle("btn-primary", on);
      if (on) {
        hkInput.focus();
      }
    };

    recordBtn?.addEventListener("click", () => {
      setRecording(!recordingHotkey);
    });

    hkInput?.addEventListener("keydown", (e) => {
      if (!recordingHotkey) return;
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        setRecording(false);
        return;
      }
      if (e.key === "Backspace" || e.key === "Delete") {
        hkInput.value = "";
        draft.hotkey = null;
        setRecording(false);
        return;
      }
      const combo = formatRecordedKey(e);
      if (combo) {
        hkInput.value = combo;
        draft.hotkey = combo;
        setRecording(false);
      }
    });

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
  onSaved: (updated: AppConfig, warnings: string[]) => void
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
    <div class="modal-card">
      <div class="modal-header">
        <h3 class="modal-title">MiniDeck 설정</h3>
        <button class="icon-btn" id="s-close" title="닫기">✕</button>
      </div>
      <div class="form-grid">
        <div class="form-row">
          <div class="field">
            <label>그리드 열 수 (2~6)</label>
            <input id="s-cols" type="number" min="2" max="6" value="${config.columns}" />
          </div>
          <div class="field">
            <label>기본 볼륨 단위 (%)</label>
            <input id="s-vol-step" type="number" min="1" max="25" value="${config.volume_step}" />
          </div>
        </div>
        <div class="field">
          <label>덱 보이기/숨기기 단축키</label>
          <input id="s-deck-hk" type="text" value="${escapeAttr(config.deck_toggle_hotkey)}" />
        </div>
        <div class="field">
          <label>퀵 명령어 팔레트 단축키</label>
          <input id="s-pal-hk" type="text" value="${escapeAttr(config.palette_hotkey)}" />
        </div>
        <div class="field">
          <label>스크린샷 저장 폴더</label>
          <input id="s-ss-dir" type="text" value="${escapeAttr(config.screenshot_dir)}" />
        </div>
        <label class="checkbox-row">
          <input id="s-ss-clip" type="checkbox" ${config.screenshot_copy_clipboard ? "checked" : ""} />
          스크린샷 촬영 시 클립보드에도 복사
        </label>
        <div class="field">
          <label>음소거 대상 브라우저 프로세스 (쉼표 구분)</label>
          <input id="s-browsers" type="text" value="${escapeAttr(config.browser_processes.join(", "))}" />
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

  backdrop.querySelector("#s-close")?.addEventListener("click", () => void close());
  backdrop.querySelector("#s-cancel")?.addEventListener("click", () => void close());
  backdrop.querySelector("#s-open-cfg")?.addEventListener("click", () => {
    void api.openConfigFolder();
  });

  backdrop.querySelector("#s-save")?.addEventListener("click", async () => {
    const next = structuredClone(config);
    const cols = parseInt((backdrop.querySelector("#s-cols") as HTMLInputElement).value, 10);
    const volStep = parseInt((backdrop.querySelector("#s-vol-step") as HTMLInputElement).value, 10);
    next.columns = Number.isNaN(cols) ? 4 : Math.max(2, Math.min(6, cols));
    next.volume_step = Number.isNaN(volStep) ? 5 : Math.max(1, Math.min(25, volStep));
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
      await close();
    } catch (err) {
      onSaved(config, [`설정 저장 실패: ${String(err)}`]);
    }
  });

  document.body.appendChild(backdrop);
}

function escapeAttr(val: string): string {
  return val
    .replaceAll("&", "&amp;")
    .replaceAll('"', "&quot;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}
