export type ScreenshotTarget = "primary" | "active" | "all";
export type CommandShell = "cmd" | "power_shell";
export type SystemPowerAction = "lock" | "monitor_off" | "sleep";
export type AudioDeviceKind = "speaker" | "mic";
export type ThemeId = "obsidian" | "midnight" | "graphite" | "frosted" | "sakura" | "emerald";
export type TileStyle = "keycap" | "glass" | "neon" | "flat";
export type PressEffect = "ripple" | "glow" | "tactile" | "minimal";
export type ClickSound = "none" | "soft" | "mechanical";
export type LayoutOrientation = "horizontal" | "vertical";
export type CloseBehavior = "ask" | "minimize" | "exit";

export interface AudioDeviceInfo {
  id: string;
  name: string;
  is_default: boolean;
}

export interface MultiActionStep {
  action: ActionConfig;
  delay_ms: number;
}

export type ActionConfig =
  | { type: "browser_mute"; browser?: string | null; site?: string | null }
  | { type: "media_play_pause"; browser?: string | null; site?: string | null }
  | { type: "media_next" }
  | { type: "media_prev" }
  | { type: "volume_delta"; delta: number }
  | { type: "set_volume"; percent: number }
  | { type: "master_mute" }
  | { type: "mic_mute" }
  | {
      type: "set_audio_device";
      kind: AudioDeviceKind;
      device_id: string;
      device_name?: string | null;
    }
  | { type: "app_mute"; process_name: string }
  | { type: "send_hotkey"; keys: string }
  | { type: "paste_text"; text: string; press_enter: boolean }
  | { type: "launch"; target: string; args?: string | null }
  | { type: "open_url"; url: string; browser?: string | null }
  | { type: "close_app"; process_name: string; force: boolean }
  | { type: "run_command"; command: string; shell: CommandShell }
  | { type: "screenshot"; target: ScreenshotTarget }
  | { type: "open_screenshot_folder" }
  | {
      type: "switch_window";
      process_name?: string | null;
      title_contains?: string | null;
    }
  | { type: "move_window_next_monitor" }
  | { type: "pin_active_window" }
  | { type: "system_power"; action: SystemPowerAction }
  | { type: "multi_action"; steps: MultiActionStep[] };

export interface Tile {
  id: string;
  label: string;
  icon: string;
  icon_image?: string | null;
  icon_image_scale?: number;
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
  window_size?: [number, number] | null;
  background_color: string;
  background_image?: string | null;
  background_dim: number;
  theme: ThemeId;
  tile_style: TileStyle;
  press_effect: PressEffect;
  click_sound: ClickSound;
  tile_radius: number;
  layout_orientation: LayoutOrientation;
  close_behavior: CloseBehavior;
  tiles: Tile[];
}

export interface AudioStatus {
  master_volume_percent: number;
  master_muted: boolean;
  browser_muted: boolean | null;
  active_browser_sessions: number;
  mic_muted: boolean | null;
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
