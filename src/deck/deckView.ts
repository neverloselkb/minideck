import { api } from "../api";
import type { AppConfig, AudioStatus } from "../types";
import { triggerTilePressEffect } from "../ui/effects";
import { icons, renderCrossfadeIcon } from "../ui/icons";
import { playClickSound } from "../ui/sound";
import {
  applyAppearanceToDocument,
  clampImageScale,
  getThemePreset,
  normalizeClickSound,
  normalizeCloseBehavior,
  normalizeLayoutOrientation,
  normalizePressEffect,
} from "../ui/themes";
import {
  openCloseConfirmModal,
  openSettingsModal,
  openTileEditorModal,
} from "./tileEditorModal";

export async function mountDeckView(root: HTMLElement): Promise<void> {
  let config: AppConfig = await api.getConfig();
  let audioStatus: AudioStatus | null = await api.getAudioStatus().catch(() => null);
  let toastTimer: number | null = null;
  let editMode = false;
  let suppressNextClick = false;

  applyAppearanceToDocument(config);

  const initialMuted =
    audioStatus?.master_muted || audioStatus?.master_volume_percent === 0;

  root.innerHTML = `
    <div class="deck-shell">
      <div class="topbar">
        <div class="topbar-drag" data-tauri-drag-region>
          <span class="brand-dot" data-tauri-drag-region></span>
          <span data-tauri-drag-region>MiniDeck</span>
        </div>
        <div class="topbar-actions">
          <button class="icon-btn" id="btn-add-tile" aria-label="타일 추가" title="새 타일 추가">
            ${icons.plus}
          </button>
          <button class="icon-btn" id="btn-edit" aria-label="타일 편집 모드" title="타일 편집 모드 (켜고 타일 클릭 시 편집)">
            ${renderCrossfadeIcon(icons.edit, icons.editActive, false)}
          </button>
          <button class="icon-btn" id="btn-pin" aria-label="항상 위 고정" title="항상 위 고정">
            ${renderCrossfadeIcon(icons.pin, icons.pinActive, config.always_on_top)}
          </button>
          <button class="icon-btn" id="btn-settings" aria-label="설정" title="설정 및 꾸미기">
            ${icons.settings}
          </button>
          <button class="icon-btn" id="btn-hide" aria-label="트레이로 숨기기" title="트레이로 숨기기">
            ${icons.minimize}
          </button>
          <button class="icon-btn icon-btn-close" id="btn-close" aria-label="닫기" title="닫기">
            ${icons.close}
          </button>
        </div>
      </div>

      <div class="deck-body">
        <div class="volume-bar">
          <span class="volume-icon-wrap" id="vol-icon" aria-hidden="true">
            ${renderCrossfadeIcon(icons.volumeOn, icons.volumeMuted, Boolean(initialMuted))}
          </span>
          <input
            class="volume-slider"
            id="vol-slider"
            type="range"
            min="0"
            max="100"
            aria-label="마스터 볼륨"
            value="${audioStatus?.master_volume_percent ?? 50}"
          />
          <span class="volume-val" id="vol-val">${audioStatus?.master_volume_percent ?? "--"}%</span>
        </div>

        <div class="deck-grid" id="deck-grid"></div>
      </div>
    </div>
    <div class="toast" id="toast"></div>
  `;

  const gridEl = root.querySelector("#deck-grid") as HTMLDivElement;
  const addTileBtn = root.querySelector("#btn-add-tile") as HTMLButtonElement;
  const editBtn = root.querySelector("#btn-edit") as HTMLButtonElement;
  const pinBtn = root.querySelector("#btn-pin") as HTMLButtonElement;
  const settingsBtn = root.querySelector("#btn-settings") as HTMLButtonElement;
  const hideBtn = root.querySelector("#btn-hide") as HTMLButtonElement;
  const closeBtn = root.querySelector("#btn-close") as HTMLButtonElement;
  const volSlider = root.querySelector("#vol-slider") as HTMLInputElement;
  const volVal = root.querySelector("#vol-val") as HTMLSpanElement;
  const volIcon = root.querySelector("#vol-icon") as HTMLSpanElement;
  const toastEl = root.querySelector("#toast") as HTMLDivElement;

  const setSwapState = (container: HTMLElement, active: boolean) => {
    const swap = container.querySelector(".icon-swap");
    if (swap) {
      swap.classList.toggle("is-active", active);
    }
  };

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
    const isMuted = audioStatus.master_muted || audioStatus.master_volume_percent === 0;
    setSwapState(volIcon, isMuted);
  };

  const applyDeckBackground = (targetCfg: AppConfig = config) => {
    const preset = getThemePreset(targetCfg.theme);
    const rawBg = (targetCfg.background_color || "").trim().toLowerCase();
    const isDefaultBg =
      !rawBg || rawBg === "#0f1117" || rawBg === preset.bg.toLowerCase();

    if (isSafeImageDataUrl(targetCfg.background_image)) {
      const dim = Math.max(0, Math.min(85, targetCfg.background_dim ?? 35)) / 100;
      gridEl.style.backgroundColor = isDefaultBg ? "" : targetCfg.background_color;
      gridEl.style.backgroundImage = `linear-gradient(rgba(0, 0, 0, ${dim}), rgba(0, 0, 0, ${dim})), url("${targetCfg.background_image}")`;
      gridEl.classList.add("has-bg-image");
    } else {
      gridEl.style.backgroundColor = isDefaultBg ? "" : targetCfg.background_color;
      gridEl.style.backgroundImage = "";
      gridEl.classList.remove("has-bg-image");
    }
  };

  const applyGridLayout = (targetCfg: AppConfig = config) => {
    const count = Math.max(2, Math.min(6, targetCfg.columns));
    const orientation = normalizeLayoutOrientation(targetCfg.layout_orientation);
    if (orientation === "vertical") {
      gridEl.style.gridTemplateColumns = "";
      gridEl.style.gridTemplateRows = `repeat(${count}, minmax(62px, 1fr))`;
    } else {
      gridEl.style.gridTemplateRows = "";
      gridEl.style.gridTemplateColumns = `repeat(${count}, minmax(0, 1fr))`;
    }
  };

  const renderGrid = () => {
    applyAppearanceToDocument(config);
    applyDeckBackground(config);
    applyGridLayout(config);
    pinBtn.classList.toggle("active", config.always_on_top);
    setSwapState(pinBtn, config.always_on_top);
    editBtn.classList.toggle("active", editMode);
    setSwapState(editBtn, editMode);
    gridEl.innerHTML = "";

    config.tiles.forEach((tile, idx) => {
      const btn = document.createElement("button");
      const safeIconImg = isSafeImageDataUrl(tile.icon_image) ? tile.icon_image : null;
      const imgScale = clampImageScale(tile.icon_image_scale);
      const isCoverImg = Boolean(safeIconImg && imgScale >= 100);
      const classes = ["tile"];
      if (editMode) classes.push("editing");
      if (safeIconImg) classes.push("has-image");
      if (isCoverImg) classes.push("has-image-cover");
      if (!tile.label.trim()) classes.push("no-label");
      btn.className = classes.join(" ");

      const tileColor = tile.color || "#1e2433";
      btn.style.setProperty("--tile-bg", tileColor);

      btn.dataset.tileIdx = String(idx);
      btn.title = editMode ? `${tile.label} (클릭: 편집 · 드래그: 위치 이동)` : tile.label;

      if (editMode) {
        btn.addEventListener("pointerdown", (e) => {
          if (e.button !== 0) return;
          const startX = e.clientX;
          const startY = e.clientY;
          const rect = btn.getBoundingClientRect();
          const offsetX = startX - rect.left;
          const offsetY = startY - rect.top;
          let dragging = false;
          let ghost: HTMLElement | null = null;
          let overIdx: number | null = null;

          const clearOver = () => {
            gridEl.querySelectorAll(".drag-over").forEach((el) => el.classList.remove("drag-over"));
          };

          const onMove = (ev: PointerEvent) => {
            const dx = ev.clientX - startX;
            const dy = ev.clientY - startY;
            if (!dragging && Math.hypot(dx, dy) >= 6) {
              dragging = true;
              suppressNextClick = true;
              btn.classList.add("dragging");
              ghost = btn.cloneNode(true) as HTMLElement;
              ghost.className = `${btn.className.replace("dragging", "")} drag-ghost`;
              ghost.style.width = `${rect.width}px`;
              ghost.style.height = `${rect.height}px`;
              document.body.appendChild(ghost);
            }
            if (!dragging || !ghost) return;
            ghost.style.left = `${ev.clientX - offsetX}px`;
            ghost.style.top = `${ev.clientY - offsetY}px`;

            clearOver();
            const hit = document.elementFromPoint(ev.clientX, ev.clientY)?.closest(".tile[data-tile-idx]") as HTMLElement | null;
            const hitIdx = hit ? parseInt(hit.dataset.tileIdx ?? "", 10) : NaN;
            if (!Number.isNaN(hitIdx) && hitIdx !== idx && hit) {
              overIdx = hitIdx;
              hit.classList.add("drag-over");
            } else {
              overIdx = null;
            }
          };

          const onUp = async () => {
            window.removeEventListener("pointermove", onMove, true);
            window.removeEventListener("pointerup", onUp, true);
            window.removeEventListener("pointercancel", onUp, true);
            clearOver();
            btn.classList.remove("dragging");
            ghost?.remove();
            ghost = null;

            if (dragging && overIdx !== null && overIdx !== idx) {
              const targetIdx = overIdx;
              const next = structuredClone(config);
              const [moved] = next.tiles.splice(idx, 1);
              next.tiles.splice(targetIdx, 0, moved);
              config = next;
              renderGrid();
              try {
                await api.saveConfig(next);
                showToast("버튼 위치 저장됨");
              } catch (err) {
                showToast(`위치 저장 실패: ${String(err)}`, true);
              }
            }
            if (dragging) {
              window.setTimeout(() => {
                suppressNextClick = false;
              }, 50);
            }
          };

          window.addEventListener("pointermove", onMove, true);
          window.addEventListener("pointerup", onUp, true);
          window.addEventListener("pointercancel", onUp, true);
        });
      }

      let badgeHtml = "";
      if (tile.action.type === "browser_mute") {
        if (audioStatus?.browser_muted === true) {
          badgeHtml = `<span class="tile-badge muted">MUTE</span>`;
        } else if (audioStatus?.browser_muted === false) {
          badgeHtml = `<span class="tile-badge">ON</span>`;
        } else {
          badgeHtml = `<span class="tile-badge idle">대기</span>`;
        }
      } else if (tile.action.type === "mic_mute") {
        if (audioStatus?.mic_muted === true) {
          badgeHtml = `<span class="tile-badge muted">MUTE</span>`;
        } else if (audioStatus?.mic_muted === false) {
          badgeHtml = `<span class="tile-badge">ON</span>`;
        }
      }

      const labelHtml = tile.label.trim()
        ? `<span class="tile-label">${escapeHtml(tile.label)}</span>`
        : "";
      const imgHtml = safeIconImg
        ? isCoverImg
          ? `<img class="tile-img is-cover" src="${safeIconImg}" alt=""${
              imgScale > 100 ? ` style="transform:scale(${(imgScale / 100).toFixed(2)});"` : ""
            } />`
          : `<img class="tile-img is-contained" src="${safeIconImg}" alt="" style="width:${imgScale}%;height:${imgScale}%;" />`
        : "";
      btn.innerHTML = `
        ${imgHtml}
        ${badgeHtml}
        ${safeIconImg ? "" : `<span class="tile-icon">${escapeHtml(tile.icon)}</span>`}
        ${labelHtml}
      `;

      btn.addEventListener("click", async (e) => {
        if (suppressNextClick) {
          suppressNextClick = false;
          return;
        }
        if (editMode) {
          void openTileEditorModal(config, idx, (updated, warnings) => {
            config = updated;
            renderGrid();
            if (warnings.length > 0) {
              showToast(warnings[0], true);
            } else {
              showToast("타일 저장됨");
            }
          });
          return;
        }

        triggerTilePressEffect(btn, normalizePressEffect(config.press_effect), e);
        playClickSound(normalizeClickSound(config.click_sound));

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

      gridEl.appendChild(btn);
    });
  };

  addTileBtn.addEventListener("click", () => {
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

  editBtn.addEventListener("click", () => {
    editMode = !editMode;
    renderGrid();
    showToast(editMode ? "편집 모드 켜짐 (클릭: 수정 · 드래그: 이동)" : "편집 모드 꺼짐");
  });

  pinBtn.addEventListener("click", async () => {
    const next = !config.always_on_top;
    try {
      await api.setAlwaysOnTop(next);
      config.always_on_top = next;
      pinBtn.classList.toggle("active", next);
      setSwapState(pinBtn, next);
      showToast(next ? "항상 위 고정 켜짐" : "항상 위 고정 꺼짐");
    } catch (err) {
      showToast(String(err), true);
    }
  });

  settingsBtn.addEventListener("click", () => {
    void openSettingsModal(
      config,
      (updated, warnings) => {
        config = updated;
        renderGrid();
        if (warnings.length > 0) {
          showToast(warnings[0], true);
        } else {
          showToast("설정 저장됨");
        }
      },
      (previewCfg) => {
        applyAppearanceToDocument(previewCfg);
        applyDeckBackground(previewCfg);
        applyGridLayout(previewCfg);
      }
    );
  });

  hideBtn.addEventListener("click", () => {
    void api.hideDeck();
  });

  closeBtn.addEventListener("click", () => {
    const behavior = normalizeCloseBehavior(config.close_behavior);
    if (behavior === "minimize") {
      void api.hideDeck();
      return;
    }
    if (behavior === "exit") {
      void api.quitApp();
      return;
    }
    void openCloseConfirmModal(config, (updated) => {
      config = updated;
    });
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

function isSafeImageDataUrl(val?: string | null): val is string {
  return (
    typeof val === "string" &&
    /^data:image\/(png|jpeg|webp|gif);base64,[A-Za-z0-9+/=]+$/.test(val)
  );
}

function escapeHtml(text: string): string {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}
