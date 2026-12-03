import "./styles.css";
import { mountDeckView } from "./deck/deckView";
import { mountPaletteView } from "./palette/paletteView";

// Disable all right-click menus and right-button events across the app
window.addEventListener(
  "contextmenu",
  (e) => {
    e.preventDefault();
    e.stopPropagation();
  },
  true
);

for (const evt of ["mousedown", "mouseup", "auxclick"] as const) {
  window.addEventListener(
    evt,
    (e) => {
      if (e.button === 2) {
        e.preventDefault();
        e.stopPropagation();
      }
    },
    true
  );
}

// Block default WebView2 browser shortcuts (reload, print, devtools, navigation)
window.addEventListener(
  "keydown",
  (e) => {
    const k = e.key.toLowerCase();
    if (
      e.key === "F5" ||
      e.key === "F12" ||
      (e.ctrlKey && (k === "r" || k === "p" || k === "u")) ||
      (e.ctrlKey && e.shiftKey && (k === "i" || k === "j" || k === "c")) ||
      (e.altKey && (e.key === "ArrowLeft" || e.key === "ArrowRight"))
    ) {
      e.preventDefault();
      e.stopPropagation();
    }
  },
  true
);

const root = document.querySelector<HTMLElement>("#app");
if (root) {
  const params = new URLSearchParams(window.location.search);
  const view = params.get("view") ?? "deck";
  if (view === "palette") {
    void mountPaletteView(root);
  } else {
    void mountDeckView(root);
  }
}
