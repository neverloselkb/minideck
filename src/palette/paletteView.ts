import { api } from "../api";
import type { PaletteItem } from "../types";
import { icons } from "../ui/icons";
import { applyAppearanceToDocument } from "../ui/themes";

export async function mountPaletteView(root: HTMLElement): Promise<void> {
  const initialCfg = await api.getConfig().catch(() => null);
  if (initialCfg) {
    applyAppearanceToDocument(initialCfg);
  }

  root.innerHTML = `
    <div class="palette-shell">
      <div class="palette-input-wrap">
        <span class="palette-search-icon" aria-hidden="true">${icons.search}</span>
        <input
          id="palette-input"
          class="palette-input"
          type="text"
          autocomplete="off"
          spellcheck="false"
          placeholder="명령어, 앱, 창 이름 검색... (예: mute, play, vol 40, ss)"
        />
        <span class="palette-hint">ESC</span>
      </div>
      <div class="palette-list" id="palette-list"></div>
    </div>
  `;

  const input = root.querySelector("#palette-input") as HTMLInputElement;
  const listEl = root.querySelector("#palette-list") as HTMLDivElement;

  let items: PaletteItem[] = [];
  let selectedIdx = 0;

  const renderList = () => {
    if (items.length === 0) {
      listEl.innerHTML = `<div class="palette-empty">일치하는 명령어나 실행 중인 창이 없습니다.</div>`;
      return;
    }

    listEl.innerHTML = "";
    items.forEach((item, idx) => {
      const row = document.createElement("div");
      row.className = `palette-item${idx === selectedIdx ? " selected" : ""}`;
      row.innerHTML = `
        <span class="palette-item-icon">${escapeHtml(item.icon)}</span>
        <div class="palette-item-body">
          <div class="palette-item-title">${escapeHtml(item.title)}</div>
          <div class="palette-item-sub">${escapeHtml(item.subtitle)}</div>
        </div>
      `;
      row.addEventListener("mouseenter", () => {
        selectedIdx = idx;
        updateSelectionClasses();
      });
      row.addEventListener("click", () => {
        void runSelected(idx);
      });
      listEl.appendChild(row);
    });
  };

  const updateSelectionClasses = () => {
    const rows = listEl.querySelectorAll(".palette-item");
    rows.forEach((el, idx) => {
      el.classList.toggle("selected", idx === selectedIdx);
      if (idx === selectedIdx) {
        el.scrollIntoView({ block: "nearest" });
      }
    });
  };

  const refresh = async () => {
    try {
      items = await api.searchPaletteItems(input.value);
      selectedIdx = 0;
      renderList();
    } catch {
      items = [];
      renderList();
    }
  };

  const runSelected = async (idx: number) => {
    const chosen = items[idx];
    if (!chosen) return;
    await api.executePaletteItem(chosen);
    input.value = "";
  };

  input.addEventListener("input", () => {
    void refresh();
  });

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      input.value = "";
      void api.hidePalette();
      return;
    }
    if (e.key === "ArrowDown") {
      e.preventDefault();
      if (items.length > 0) {
        selectedIdx = (selectedIdx + 1) % items.length;
        updateSelectionClasses();
      }
      return;
    }
    if (e.key === "ArrowUp") {
      e.preventDefault();
      if (items.length > 0) {
        selectedIdx = (selectedIdx - 1 + items.length) % items.length;
        updateSelectionClasses();
      }
      return;
    }
    if (e.key === "Enter") {
      e.preventDefault();
      void runSelected(selectedIdx);
    }
  });

  await api.onConfigUpdated((updated) => {
    applyAppearanceToDocument(updated);
  });

  await api.onPaletteOpened(() => {
    input.value = "";
    input.focus();
    void refresh();
  });

  window.addEventListener("focus", () => {
    input.focus();
  });

  input.focus();
  await refresh();
}

function escapeHtml(text: string): string {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;");
}
