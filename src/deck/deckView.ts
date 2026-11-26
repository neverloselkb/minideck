import { api } from "../api";
import type { AppConfig, AudioStatus } from "../types";
import { openSettingsModal, openTileEditorModal } from "./tileEditorModal";

export async function mountDeckView(root: HTMLElement): Promise<void> {
  let config: AppConfig = await api.getConfig();
  let audioStatus: AudioStatus | null = await api.getAudioStatus().catch(() => null);
  let toastTimer: number | null = null;

  root.innerHTML = `
    <div class="deck-shell">
      <div class="topbar">
        <div class="topbar-drag" data-tauri-drag-region>
          <span class="brand-dot" data-tauri-drag-region></span>
          <span data-tauri-drag-region>MiniDeck</span>
        </div>
        <div class="topbar-actions">
          <button class="icon-btn" id="btn-pin" title="항상 위 고정">📌</button>
          <button class="icon-btn" id="btn-settings" title="설정">⚙️</button>
          <button class="icon-btn" id="btn-hide" title="트레이로 숨기기">─</button>
        </div>
      </div>

      <div class="volume-bar">
        <span id="vol-icon">🔊</span>
        <input id="vol-slider" type="range" min="0" max="100" value="${audioStatus?.master_volume_percent ?? 50}" />
        <span class="volume-val" id="vol-val">${audioStatus?.master_volume_percent ?? "--"}%</span>
      </div>

      <div class="deck-grid" id="deck-grid"></div>
    </div>
    <div class="toast" id="toast"></div>
  `;

  const gridEl = root.querySelector("#deck-grid") as HTMLDivElement;
  const pinBtn = root.querySelector("#btn-pin") as HTMLButtonElement;
  const settingsBtn = root.querySelector("#btn-settings") as HTMLButtonElement;
  const hideBtn = root.querySelector("#btn-hide") as HTMLButtonElement;
  const volSlider = root.querySelector("#vol-slider") as HTMLInputElement;
  const volVal = root.querySelector("#vol-val") as HTMLSpanElement;
  const volIcon = root.querySelector("#vol-icon") as HTMLSpanElement;
  const toastEl = root.querySelector("#toast") as HTMLDivElement;

  const showToast = (msg: string, isError = false) => {
    toastEl.textContent = msg;
    toastEl.classList.toggle("error", isError);
    toastEl.classList.add("show");
    if (toastTimer !== null) window.clearTimeout(toastTimer);
    toastTimer = window.setTimeout(() => {
      toastEl.classList.remove("show");
    }, 2000);
  };

  const syncVolumeUI = () => {
    if (!audioStatus) return;
    volSlider.value = String(audioStatus.master_volume_percent);
    volVal.textContent = `${audioStatus.master_volume_percent}%`;
    volIcon.textContent = audioStatus.master_muted || audioStatus.master_volume_percent === 0 ? "🔇" : "🔊";
  };

  const renderGrid = () => {
    pinBtn.classList.toggle("active", config.always_on_top);
    gridEl.style.gridTemplateColumns = `repeat(${Math.max(2, Math.min(6, config.columns))}, minmax(0, 1fr))`;
    gridEl.innerHTML = "";

    config.tiles.forEach((tile, idx) => {
      const btn = document.createElement("button");
      btn.className = "tile";
      btn.style.background = tile.color || "#232836";
      btn.title = `${tile.label}${tile.hotkey ? ` (${tile.hotkey})` : ""} · 우클릭으로 편집`;

      let badgeHtml = "";
      if (tile.action.type === "browser_mute") {
        if (audioStatus?.browser_muted === true) {
          badgeHtml = `<span class="tile-badge muted">MUTE</span>`;
        } else if (audioStatus?.browser_muted === false) {
          badgeHtml = `<span class="tile-badge">ON</span>`;
        } else {
          badgeHtml = `<span class="tile-badge idle">대기</span>`;
        }
      }

      btn.innerHTML = `
        ${badgeHtml}
        <span class="tile-icon">${escapeHtml(tile.icon)}</span>
        <span class="tile-label">${escapeHtml(tile.label)}</span>
        ${tile.hotkey ? `<span class="tile-hotkey">${escapeHtml(tile.hotkey)}</span>` : ""}
      `;

      btn.addEventListener("click", async () => {
        btn.classList.add("pressed");
        window.setTimeout(() => btn.classList.remove("pressed"), 110);
        try {
          const outcome = await api.executeTile(tile.id);
          if (outcome.audio_status) {
            audioStatus = outcome.audio_status;
            syncVolumeUI();
            renderGrid();
          }
          showToast(outcome.message, !outcome.ok);
        } catch (err) {
          showToast(String(err), true);
        }
      });

      btn.addEventListener("contextmenu", (e) => {
        e.preventDefault();
        void openTileEditorModal(config, idx, (updated, warnings) => {
          config = updated;
          renderGrid();
          if (warnings.length > 0) {
            showToast(warnings[0], true);
          } else {
            showToast("타일 저장됨");
          }
        });
      });

      gridEl.appendChild(btn);
    });

    const addBtn = document.createElement("button");
    addBtn.className = "tile add-tile";
    addBtn.innerHTML = `
      <span class="tile-icon">＋</span>
      <span class="tile-label">타일 추가</span>
    `;
    addBtn.addEventListener("click", () => {
      void openTileEditorModal(config, null, (updated, warnings) => {
        config = updated;
        renderGrid();
        if (warnings.length > 0) {
          showToast(warnings[0], true);
        } else {
          showToast("새 타일 추가됨");
        }
      });
    });
    gridEl.appendChild(addBtn);
  };

  pinBtn.addEventListener("click", async () => {
    const next = !config.always_on_top;
    try {
      await api.setAlwaysOnTop(next);
      config.always_on_top = next;
      pinBtn.classList.toggle("active", next);
      showToast(next ? "항상 위 고정 켜짐" : "항상 위 고정 꺼짐");
    } catch (err) {
      showToast(String(err), true);
    }
  });

  settingsBtn.addEventListener("click", () => {
    void openSettingsModal(config, (updated, warnings) => {
      config = updated;
      renderGrid();
      if (warnings.length > 0) {
        showToast(warnings[0], true);
      } else {
        showToast("설정 저장됨");
      }
    });
  });

  hideBtn.addEventListener("click", () => {
    void api.hideDeck();
  });

  volSlider.addEventListener("input", () => {
    volVal.textContent = `${volSlider.value}%`;
  });

  volSlider.addEventListener("change", async () => {
    const percent = parseInt(volSlider.value, 10);
    try {
      audioStatus = await api.setMasterVolume(percent);
      syncVolumeUI();
    } catch (err) {
      showToast(String(err), true);
    }
  });

  await api.onActionExecuted((outcome) => {
    if (outcome.audio_status) {
      audioStatus = outcome.audio_status;
      syncVolumeUI();
      renderGrid();
    }
    showToast(outcome.message, !outcome.ok);
  });

  await api.onConfigUpdated((updated) => {
    config = updated;
    renderGrid();
  });

  await api.onDeckShown(async () => {
    audioStatus = await api.getAudioStatus().catch(() => audioStatus);
    syncVolumeUI();
    renderGrid();
  });

  syncVolumeUI();
  renderGrid();

  const warnings = await api.getStartupWarnings();
  if (warnings.length > 0) {
    showToast(warnings[0], true);
  }
}

function escapeHtml(text: string): string {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}
