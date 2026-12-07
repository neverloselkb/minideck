import type { PressEffect } from "../types";

const prefersReducedMotion = (): boolean =>
  typeof window !== "undefined" &&
  window.matchMedia?.("(prefers-reduced-motion: reduce)").matches === true;

export function triggerTilePressEffect(
  btn: HTMLElement,
  effect: PressEffect,
  event?: PointerEvent | MouseEvent
): void {
  btn.classList.remove("pressed");
  // Force reflow so rapid repeated presses cleanly retrigger
  void btn.offsetWidth;
  btn.classList.add("pressed");
  window.setTimeout(() => btn.classList.remove("pressed"), 140);

  if (prefersReducedMotion() || effect === "minimal") {
    return;
  }

  if (effect === "ripple") {
    const rect = btn.getBoundingClientRect();
    const x = event ? event.clientX - rect.left : rect.width / 2;
    const y = event ? event.clientY - rect.top : rect.height / 2;
    const diameter = Math.hypot(rect.width, rect.height) * 1.45;

    // Cap concurrent ripples to avoid DOM bloat on rapid clicking
    const existing = btn.querySelectorAll(".tile-ripple");
    if (existing.length >= 3) {
      existing[0].remove();
    }

    const wave = document.createElement("span");
    wave.className = "tile-ripple";
    wave.style.width = `${diameter}px`;
    wave.style.height = `${diameter}px`;
    wave.style.left = `${x - diameter / 2}px`;
    wave.style.top = `${y - diameter / 2}px`;
    btn.appendChild(wave);

    const cleanup = () => wave.remove();
    wave.addEventListener("animationend", cleanup, { once: true });
    window.setTimeout(cleanup, 520);
    return;
  }

  if (effect === "glow") {
    btn.classList.remove("fx-glow-pulse");
    void btn.offsetWidth;
    btn.classList.add("fx-glow-pulse");
    window.setTimeout(() => btn.classList.remove("fx-glow-pulse"), 420);
    return;
  }

  if (effect === "tactile") {
    const sheen = document.createElement("span");
    sheen.className = "tile-tactile-sheen";
    btn.appendChild(sheen);
    const cleanup = () => sheen.remove();
    sheen.addEventListener("animationend", cleanup, { once: true });
    window.setTimeout(cleanup, 360);
  }
}
