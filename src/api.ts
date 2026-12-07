import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  ActionOutcome,
  AppConfig,
  AudioDeviceInfo,
  AudioDeviceKind,
  AudioStatus,
  PaletteItem,
  RunningWindow,
} from "./types";

export const api = {
  getConfig: () => invoke<AppConfig>("get_config"),
  saveConfig: (newConfig: AppConfig) =>
    invoke<string[]>("save_config", { newConfig }),
  getStartupWarnings: () => invoke<string[]>("get_startup_warnings"),
  executeTile: (tileId: string) =>
    invoke<ActionOutcome>("execute_tile", { tileId }),
  executePaletteItem: (item: PaletteItem) =>
    invoke<ActionOutcome>("execute_palette_item", { item }),
  getAudioStatus: () => invoke<AudioStatus>("get_audio_status"),
  setMasterVolume: (percent: number) =>
    invoke<AudioStatus>("set_master_volume", { percent }),
  setDeckInteractive: (interactive: boolean) =>
    invoke<void>("set_deck_interactive", { interactive }),
  searchPaletteItems: (query: string) =>
    invoke<PaletteItem[]>("search_palette_items", { query }),
  listRunningWindows: () => invoke<RunningWindow[]>("list_running_windows"),
  hidePalette: () => invoke<void>("hide_palette"),
  hideDeck: () => invoke<void>("hide_deck"),
  quitApp: () => invoke<void>("quit_app"),
  setAlwaysOnTop: (enabled: boolean) =>
    invoke<void>("set_always_on_top", { enabled }),
  openConfigFolder: () => invoke<void>("open_config_folder"),
  getConnectedBrowsers: () => invoke<string[]>("get_connected_browsers"),
  listAudioDevices: (kind: AudioDeviceKind) =>
    invoke<AudioDeviceInfo[]>("list_audio_devices", { kind }),
  openExtensionFolder: () => invoke<void>("open_extension_folder"),

  onActionExecuted: (cb: (outcome: ActionOutcome) => void): Promise<UnlistenFn> =>
    listen<ActionOutcome>("action-executed", (e) => cb(e.payload)),
  onConfigUpdated: (cb: (cfg: AppConfig) => void): Promise<UnlistenFn> =>
    listen<AppConfig>("config-updated", (e) => cb(e.payload)),
  onDeckShown: (cb: () => void): Promise<UnlistenFn> =>
    listen("deck-shown", () => cb()),
  onPaletteOpened: (cb: () => void): Promise<UnlistenFn> =>
    listen("palette-opened", () => cb()),
};
