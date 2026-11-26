import "./styles.css";
import { mountDeckView } from "./deck/deckView";
import { mountPaletteView } from "./palette/paletteView";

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
