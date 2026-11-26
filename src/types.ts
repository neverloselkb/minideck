export type ScreenshotTarget = "primary" | "active" | "all";

export type ActionConfig =
  | { type: "browser_mute"; browser?: string | null; site?: string | null }
  | { type: "media_play_pause"; browser?: string | null; site?: string | null }
  | { type: "volume_delta"; delta: number }
  | { type: "master_mute" }
  | { type: "launch"; target: string; args?: string | null }
  | { type: "screenshot"; target: ScreenshotTarget }
  | { type: "open_screenshot_folder" }
  | {
      type: "switch_window";
      process_name?: string | null;
      title_contains?: string | null;
    };

export interface Tile {
  id: string;
  label: string;
  icon: string;
  color: string;
  hotkey?: string | null;
  action: ActionConfig;
}

export interface AppConfig {
  columns: number;
  always_on_top: boolean;
  deck_toggle_hotkey: string;
  palette_hotkey: string;
  screenshot_dir: string;
  screenshot_copy_clipboard: boolean;
  browser_processes: string[];
  volume_step: number;
  window_position?: [number, number] | null;
  tiles: Tile[];
}

export interface AudioStatus {
  master_volume_percent: number;
  master_muted: boolean;
  browser_muted: boolean | null;
  active_browser_sessions: number;
}

export interface ActionOutcome {
  ok: boolean;
  message: string;
  audio_status?: AudioStatus | null;
}

export interface RunningWindow {
  hwnd: number;
  title: string;
  process_name: string;
}

export type PaletteItemKind =
  | { kind: "tile"; tile_id: string }
  | { kind: "built_in"; action: ActionConfig }
  | { kind: "set_volume"; percent: number }
  | { kind: "focus_window"; hwnd: number };

export interface PaletteItem {
  id: string;
  title: string;
  subtitle: string;
  icon: string;
  item_kind: PaletteItemKind;
}
