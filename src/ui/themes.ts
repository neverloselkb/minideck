import type {
  AppConfig,
  ClickSound,
  CloseBehavior,
  LayoutOrientation,
  PressEffect,
  ThemeId,
  TileStyle,
} from "../types";

export interface ThemePreset {
  id: ThemeId;
  name: string;
  bg: string;
  surface: string;
  accent: string;
  isLight?: boolean;
}

export const THEME_PRESETS: ThemePreset[] = [
  {
    id: "obsidian",
    name: "옵시디언",
    bg: "#0b0d12",
    surface: "#151923",
    accent: "#7c7ff5",
  },
  {
    id: "midnight",
    name: "미드나잇",
    bg: "#090d1a",
    surface: "#131b30",
    accent: "#60a5fa",
  },
  {
    id: "graphite",
    name: "그래파이트",
    bg: "#121213",
    surface: "#1e1e21",
    accent: "#f59e0b",
  },
  {
    id: "emerald",
    name: "에메랄드",
    bg: "#081210",
    surface: "#10221e",
    accent: "#34d399",
  },
  {
    id: "sakura",
    name: "로즈 느와르",
    bg: "#130d13",
    surface: "#211622",
    accent: "#f472b6",
  },
  {
    id: "frosted",
    name: "프로스트",
    bg: "#eceff4",
    surface: "#ffffff",
    accent: "#4f46e5",
    isLight: true,
  },
];

export const TILE_STYLE_OPTIONS: { id: TileStyle; label: string; desc: string }[] = [
  { id: "keycap", label: "키캡", desc: "입체 물리 버튼" },
  { id: "glass", label: "글래스", desc: "반투명 유리" },
  { id: "neon", label: "네온", desc: "컬러 발광 테두리" },
  { id: "flat", label: "플랫", desc: "미니멀 평면" },
];

export const PRESS_EFFECT_OPTIONS: { id: PressEffect; label: string }[] = [
  { id: "ripple", label: "파동" },
  { id: "glow", label: "글로우" },
  { id: "tactile", label: "키캡 딥" },
  { id: "minimal", label: "미니멀" },
];

export const CLICK_SOUND_OPTIONS: { id: ClickSound; label: string }[] = [
  { id: "none", label: "무음" },
  { id: "soft", label: "소프트" },
  { id: "mechanical", label: "기계식" },
];

export const LAYOUT_ORIENTATION_OPTIONS: { id: LayoutOrientation; label: string }[] = [
  { id: "horizontal", label: "가로 기준" },
  { id: "vertical", label: "세로 기준" },
];

export const CLOSE_BEHAVIOR_OPTIONS: { id: CloseBehavior; label: string }[] = [
  { id: "ask", label: "매번 묻기" },
  { id: "minimize", label: "트레이 숨기기" },
  { id: "exit", label: "완전 종료" },
];

export const TILE_COLOR_SWATCHES: { color: string; name: string }[] = [
  { color: "#1e2433", name: "슬레이트" },
  { color: "#27233a", name: "인디고" },
  { color: "#3b2232", name: "버건디" },
  { color: "#1d3142", name: "딥 블루" },
  { color: "#1c332d", name: "포레스트" },
  { color: "#33291d", name: "앰버" },
  { color: "#2d2236", name: "플럼" },
  { color: "#262629", name: "카본" },
  { color: "#4338ca", name: "로열 인디고" },
  { color: "#0f766e", name: "틸" },
  { color: "#be123c", name: "크림슨" },
  { color: "#b45309", name: "골드" },
];

const VALID_THEMES = new Set<string>(THEME_PRESETS.map((t) => t.id));
const VALID_TILE_STYLES = new Set<string>(TILE_STYLE_OPTIONS.map((t) => t.id));
const VALID_PRESS_EFFECTS = new Set<string>(PRESS_EFFECT_OPTIONS.map((t) => t.id));
const VALID_SOUNDS = new Set<string>(CLICK_SOUND_OPTIONS.map((t) => t.id));

export function normalizeTheme(value?: string | null): ThemeId {
  return value && VALID_THEMES.has(value) ? (value as ThemeId) : "obsidian";
}

export function normalizeTileStyle(value?: string | null): TileStyle {
  return value && VALID_TILE_STYLES.has(value) ? (value as TileStyle) : "keycap";
}

export function normalizePressEffect(value?: string | null): PressEffect {
  return value && VALID_PRESS_EFFECTS.has(value) ? (value as PressEffect) : "ripple";
}

export function normalizeClickSound(value?: string | null): ClickSound {
  return value && VALID_SOUNDS.has(value) ? (value as ClickSound) : "soft";
}

export function normalizeLayoutOrientation(value?: string | null): LayoutOrientation {
  return value === "vertical" ? "vertical" : "horizontal";
}

export function normalizeCloseBehavior(value?: string | null): CloseBehavior {
  if (value === "minimize" || value === "exit") return value;
  return "ask";
}

export function clampTileRadius(value?: number | null): number {
  if (typeof value !== "number" || Number.isNaN(value)) return 14;
  return Math.max(8, Math.min(20, Math.round(value)));
}

export function clampImageScale(value?: number | null): number {
  if (typeof value !== "number" || Number.isNaN(value)) return 100;
  return Math.max(30, Math.min(150, Math.round(value)));
}

export function getThemePreset(id?: string | null): ThemePreset {
  const norm = normalizeTheme(id);
  return THEME_PRESETS.find((t) => t.id === norm) ?? THEME_PRESETS[0];
}

export function applyAppearanceToDocument(
  cfg: Pick<
    AppConfig,
    "theme" | "tile_style" | "press_effect" | "tile_radius" | "layout_orientation"
  >
): void {
  const root = document.documentElement;
  const theme = normalizeTheme(cfg.theme);
  const tileStyle = normalizeTileStyle(cfg.tile_style);
  const pressEffect = normalizePressEffect(cfg.press_effect);
  const orientation = normalizeLayoutOrientation(cfg.layout_orientation);
  const radius = clampTileRadius(cfg.tile_radius);

  root.dataset.theme = theme;
  root.dataset.tileStyle = tileStyle;
  root.dataset.pressEffect = pressEffect;
  root.dataset.layoutOrientation = orientation;
  root.style.setProperty("--tile-radius", `${radius}px`);
  root.style.setProperty("--tile-inner-radius", `${Math.max(4, radius - 4)}px`);
}
