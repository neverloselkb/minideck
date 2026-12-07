pub mod actions;
pub mod browser_bridge;
pub mod config;
pub mod hotkeys;
pub mod palette_search;
pub mod win_focus;

use crate::actions::audio::{AudioDeviceInfo, AudioStatus};
use crate::actions::window_switch::RunningWindow;
use crate::actions::ActionOutcome;
use crate::config::{
    default_config_path, load_config_from_path, save_config_to_path, AppConfig, AudioDeviceKind,
};
use crate::palette_search::{PaletteItem, PaletteItemKind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WindowEvent,
};

pub struct AppState {
    pub config: Mutex<AppConfig>,
    pub config_path: PathBuf,
    pub startup_warnings: Mutex<Vec<String>>,
    pub deck_interactive: AtomicBool,
}

#[tauri::command]
fn get_config(state: State<AppState>) -> Result<AppConfig, String> {
    state
        .config
        .lock()
        .map(|g| g.clone())
        .map_err(|_| "설정 잠금 오류".to_string())
}

#[tauri::command]
fn save_config(
    app: AppHandle,
    state: State<AppState>,
    mut new_config: AppConfig,
) -> Result<Vec<String>, String> {
    let (hotkeys_changed, always_on_top_changed) = if let Ok(mut guard) = state.config.lock() {
        let hk_changed = guard.deck_toggle_hotkey != new_config.deck_toggle_hotkey
            || guard.palette_hotkey != new_config.palette_hotkey;
        let top_changed = guard.always_on_top != new_config.always_on_top;
        new_config.window_position = guard.window_position;
        new_config.window_size = guard.window_size;
        save_config_to_path(&state.config_path, &new_config)?;
        *guard = new_config.clone();
        (hk_changed, top_changed)
    } else {
        save_config_to_path(&state.config_path, &new_config)?;
        (true, true)
    };
    if always_on_top_changed {
        if let Some(deck) = app.get_webview_window("deck") {
            let _ = deck.set_always_on_top(new_config.always_on_top);
        }
    }
    let hotkey_warnings = if hotkeys_changed {
        hotkeys::sync_hotkeys(&app, &new_config)
    } else {
        Vec::new()
    };
    let _ = app.emit("config-updated", &new_config);
    Ok(hotkey_warnings)
}

#[tauri::command]
fn get_startup_warnings(state: State<AppState>) -> Vec<String> {
    state
        .startup_warnings
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

#[tauri::command]
async fn execute_tile(
    app: AppHandle,
    state: State<'_, AppState>,
    tile_id: String,
) -> Result<ActionOutcome, String> {
    let cfg = state
        .config
        .lock()
        .map(|g| g.clone())
        .map_err(|_| "설정 잠금 오류".to_string())?;
    let tile = cfg
        .tiles
        .iter()
        .find(|t| t.id == tile_id)
        .cloned()
        .ok_or_else(|| format!("타일을 찾을 수 없습니다: {}", tile_id))?;
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        actions::execute_action(&tile.action, &cfg)
    })
    .await
    .map_err(|e| format!("실행 스레드 오류: {}", e))?;
    let _ = app.emit("action-executed", &outcome);
    Ok(outcome)
}

#[tauri::command]
fn execute_palette_item(
    app: AppHandle,
    state: State<AppState>,
    item: PaletteItem,
) -> Result<ActionOutcome, String> {
    if let Some(palette) = app.get_webview_window("palette") {
        let _ = palette.hide();
    }
    let cfg = state
        .config
        .lock()
        .map(|g| g.clone())
        .map_err(|_| "설정 잠금 오류".to_string())?;

    let outcome = match item.item_kind {
        PaletteItemKind::Tile { tile_id } => {
            if let Some(tile) = cfg.tiles.iter().find(|t| t.id == tile_id) {
                actions::execute_action(&tile.action, &cfg)
            } else {
                ActionOutcome {
                    ok: false,
                    message: "타일을 찾을 수 없습니다.".to_string(),
                    audio_status: None,
                }
            }
        }
        PaletteItemKind::BuiltIn { action } => actions::execute_action(&action, &cfg),
        PaletteItemKind::SetVolume { percent } => match actions::audio::set_master_volume(percent) {
            Ok(vol) => ActionOutcome {
                ok: true,
                message: format!("볼륨 {}% 설정", vol),
                audio_status: actions::audio::get_audio_status(&cfg.browser_processes).ok(),
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
        PaletteItemKind::FocusWindow { hwnd } => match actions::window_switch::focus_hwnd(hwnd) {
            Ok(()) => ActionOutcome {
                ok: true,
                message: format!("창 전환: {}", item.title),
                audio_status: None,
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
    };
    let _ = app.emit("action-executed", &outcome);
    Ok(outcome)
}

#[tauri::command]
fn get_audio_status(state: State<AppState>) -> Result<AudioStatus, String> {
    let browsers = state
        .config
        .lock()
        .map(|g| g.browser_processes.clone())
        .map_err(|_| "설정 잠금 오류".to_string())?;
    actions::audio::get_audio_status(&browsers)
}

#[tauri::command]
fn set_master_volume(state: State<AppState>, percent: u8) -> Result<AudioStatus, String> {
    actions::audio::set_master_volume(percent)?;
    let browsers = state
        .config
        .lock()
        .map(|g| g.browser_processes.clone())
        .map_err(|_| "설정 잠금 오류".to_string())?;
    actions::audio::get_audio_status(&browsers)
}

#[tauri::command]
fn set_deck_interactive(
    app: AppHandle,
    state: State<AppState>,
    interactive: bool,
) -> Result<(), String> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;

    state.deck_interactive.store(interactive, Ordering::Relaxed);
    if interactive {
        let _ = app.global_shortcut().unregister_all();
    } else if let Ok(cfg) = state.config.lock() {
        let _ = hotkeys::sync_hotkeys(&app, &cfg);
    }

    if let Some(deck) = app.get_webview_window("deck") {
        win_focus::set_no_activate(&deck, !interactive)?;
        if interactive {
            if let Ok(raw) = deck.hwnd() {
                let _ = actions::window_switch::focus_hwnd(raw.0 as isize);
            }
            let _ = deck.set_focus();
        } else {
            let _ = win_focus::bring_to_front_no_activate(&deck);
        }
    }
    Ok(())
}

#[tauri::command]
fn search_palette_items(state: State<AppState>, query: String) -> Result<Vec<PaletteItem>, String> {
    let cfg = state
        .config
        .lock()
        .map(|g| g.clone())
        .map_err(|_| "설정 잠금 오류".to_string())?;
    let windows = actions::window_switch::list_running_windows();
    Ok(palette_search::search_palette(&query, &cfg, &windows))
}

#[tauri::command]
fn list_running_windows() -> Vec<RunningWindow> {
    actions::window_switch::list_running_windows()
}

#[tauri::command]
fn hide_palette(app: AppHandle) {
    if let Some(palette) = app.get_webview_window("palette") {
        let _ = palette.hide();
    }
}

#[tauri::command]
fn hide_deck(app: AppHandle, state: State<AppState>) {
    let was_interactive = state.deck_interactive.swap(false, Ordering::Relaxed);
    if was_interactive {
        if let Ok(cfg) = state.config.lock() {
            let _ = hotkeys::sync_hotkeys(&app, &cfg);
        }
    }
    if let Some(deck) = app.get_webview_window("deck") {
        let _ = deck.hide();
        if was_interactive {
            let _ = win_focus::set_no_activate(&deck, true);
        }
    }
}

#[tauri::command]
fn quit_app(app: AppHandle, state: State<AppState>) {
    if let Ok(guard) = state.config.lock() {
        let _ = save_config_to_path(&state.config_path, &guard);
    }
    app.exit(0);
}

#[tauri::command]
fn set_always_on_top(
    app: AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<(), String> {
    if let Some(deck) = app.get_webview_window("deck") {
        deck.set_always_on_top(enabled)
            .map_err(|e| format!("항상 위 설정 실패: {}", e))?;
    }
    let cfg_clone = {
        let mut guard = state
            .config
            .lock()
            .map_err(|_| "설정 잠금 오류".to_string())?;
        guard.always_on_top = enabled;
        guard.clone()
    };
    save_config_to_path(&state.config_path, &cfg_clone)?;
    Ok(())
}

#[tauri::command]
fn open_config_folder(state: State<AppState>) -> Result<(), String> {
    if let Some(parent) = state.config_path.parent() {
        actions::screenshot::open_folder(&parent.to_string_lossy())
    } else {
        Err("설정 폴더 경로를 확인할 수 없습니다.".to_string())
    }
}

#[tauri::command]
fn get_connected_browsers() -> Vec<String> {
    browser_bridge::connected_browsers()
}

#[tauri::command]
fn list_audio_devices(kind: AudioDeviceKind) -> Result<Vec<AudioDeviceInfo>, String> {
    actions::audio::list_audio_devices(kind)
}

const EXT_MANIFEST: &str = include_str!("../../browser-extension/manifest.json");
const EXT_BACKGROUND: &str = include_str!("../../browser-extension/background.js");
const EXT_README: &str = include_str!("../../browser-extension/설치방법.txt");

#[cfg(windows)]
fn acquire_single_instance_mutex() -> Option<windows::Win32::Foundation::HANDLE> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::{
        core::PCWSTR,
        Win32::{
            Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS},
            System::Threading::CreateMutexW,
            UI::WindowsAndMessaging::{FindWindowW, ShowWindow, SW_SHOWNA},
        },
    };

    let name: Vec<u16> = OsStr::new("Local\\MiniDeck_SingleInstance_Mutex")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let handle = CreateMutexW(None, false, PCWSTR(name.as_ptr())).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(handle);
            // Ask the running Tauri instance to show the deck properly (waking WebView2)
            let woke_via_ipc = std::net::TcpStream::connect_timeout(
                &std::net::SocketAddr::from(([127, 0, 0, 1], browser_bridge::BRIDGE_PORT)),
                Duration::from_millis(500),
            )
            .and_then(|mut s| {
                use std::io::Write;
                let _ = s.set_write_timeout(Some(Duration::from_millis(500)));
                s.write_all(b"GET /show HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
            })
            .is_ok();
            if !woke_via_ipc {
                let title: Vec<u16> = OsStr::new("MiniDeck")
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                if let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) {
                    if !hwnd.0.is_null() {
                        let _ = ShowWindow(hwnd, SW_SHOWNA);
                    }
                }
            }
            return None;
        }
        Some(handle)
    }
}

#[tauri::command]
fn open_extension_folder(state: State<AppState>) -> Result<(), String> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("browser-extension");
            if sibling.join("manifest.json").exists() {
                return actions::screenshot::open_folder(&sibling.to_string_lossy());
            }
        }
    }

    let base_dir = state
        .config_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let ext_dir = base_dir.join("browser-extension");
    std::fs::create_dir_all(&ext_dir)
        .map_err(|e| format!("확장프로그램 폴더 생성 실패: {}", e))?;
    std::fs::write(ext_dir.join("manifest.json"), EXT_MANIFEST)
        .map_err(|e| format!("manifest.json 추출 실패: {}", e))?;
    std::fs::write(ext_dir.join("background.js"), EXT_BACKGROUND)
        .map_err(|e| format!("background.js 추출 실패: {}", e))?;
    std::fs::write(ext_dir.join("설치방법.txt"), EXT_README)
        .map_err(|e| format!("설치방법.txt 추출 실패: {}", e))?;

    actions::screenshot::open_folder(&ext_dir.to_string_lossy())
}

pub fn run() {
    #[cfg(windows)]
    let _single_instance = match acquire_single_instance_mutex() {
        Some(h) => h,
        None => return,
    };

    let config_path = default_config_path();
    let (initial_cfg, load_warning) = load_config_from_path(&config_path);
    let mut warnings = Vec::new();
    if let Some(w) = load_warning {
        warnings.push(w);
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .manage(AppState {
            config: Mutex::new(initial_cfg.clone()),
            config_path,
            startup_warnings: Mutex::new(warnings),
            deck_interactive: AtomicBool::new(false),
        })
        .setup(move |app| {
            let handle = app.handle();
            browser_bridge::start_server(handle.clone());

            // System tray
            let show_deck = MenuItem::with_id(handle, "toggle_deck", "덱 보이기 / 숨기기", true, None::<&str>)?;
            let open_palette = MenuItem::with_id(handle, "open_palette", "퀵 명령어 열기", true, None::<&str>)?;
            let open_cfg = MenuItem::with_id(handle, "open_cfg", "설정 폴더 열기", true, None::<&str>)?;
            let quit = MenuItem::with_id(handle, "quit", "종료", true, None::<&str>)?;
            let menu = Menu::with_items(handle, &[&show_deck, &open_palette, &open_cfg, &quit])?;

            let icon = Image::from_bytes(include_bytes!("../icons/icon.png"))?;
            let _tray = TrayIconBuilder::new()
                .icon(icon)
                .tooltip("MiniDeck")
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "toggle_deck" => hotkeys::toggle_deck_window(app),
                    "open_palette" => hotkeys::open_palette_window(app),
                    "open_cfg" => {
                        let state = app.state::<AppState>();
                        if let Some(parent) = state.config_path.parent() {
                            let _ = actions::screenshot::open_folder(&parent.to_string_lossy());
                        }
                    }
                    "quit" => {
                        let state = app.state::<AppState>();
                        if let Ok(guard) = state.config.lock() {
                            let _ = save_config_to_path(&state.config_path, &guard);
                        };
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                    | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => {
                        hotkeys::show_deck_window(tray.app_handle());
                    }
                    _ => {}
                })
                .build(app)?;

            // Configure deck window
            if let Some(deck) = app.get_webview_window("deck") {
                let monitors: Vec<(i32, i32, u32, u32)> = deck
                    .available_monitors()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|m| {
                        let p = m.position();
                        let s = m.size();
                        (p.x, p.y, s.width, s.height)
                    })
                    .collect();

                if let Some((w, h)) = initial_cfg.window_size {
                    let max_w = monitors.iter().map(|m| m.2).max().unwrap_or(1920).saturating_sub(40).max(260);
                    let max_h = monitors.iter().map(|m| m.3).max().unwrap_or(1080).saturating_sub(40).max(200);
                    let safe_w = w.clamp(260, max_w);
                    let safe_h = h.clamp(200, max_h);
                    let _ = deck.set_size(PhysicalSize::new(safe_w, safe_h));
                }
                if let Some((x, y)) = initial_cfg.window_position {
                    if win_focus::is_position_on_any_monitor(x, y, &monitors) {
                        let _ = deck.set_position(PhysicalPosition::new(x, y));
                    }
                }
                let _ = deck.set_always_on_top(initial_cfg.always_on_top);
                let _ = win_focus::set_no_activate(&deck, true);

                let deck_handle = handle.clone();
                let deck_win = deck.clone();
                let last_pos_save = Mutex::new(Instant::now() - Duration::from_secs(10));
                deck.on_window_event(move |event| match event {
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let state = deck_handle.state::<AppState>();
                        if let Ok(guard) = state.config.lock() {
                            let _ = save_config_to_path(&state.config_path, &guard);
                        };
                        let _ = deck_win.hide();
                    }
                    WindowEvent::Moved(pos) => {
                        if deck_win.is_minimized().unwrap_or(false)
                            || !win_focus::is_valid_saved_position(pos.x, pos.y)
                        {
                            return;
                        }
                        let state = deck_handle.state::<AppState>();
                        if let Ok(mut guard) = state.config.lock() {
                            guard.window_position = Some((pos.x, pos.y));
                            if let Ok(mut last) = last_pos_save.lock() {
                                if last.elapsed() >= Duration::from_millis(500) {
                                    let _ = save_config_to_path(&state.config_path, &guard);
                                    *last = Instant::now();
                                }
                            }
                        };
                    }
                    WindowEvent::Resized(size) => {
                        if deck_win.is_minimized().unwrap_or(false)
                            || size.width < 260
                            || size.height < 200
                        {
                            return;
                        }
                        let state = deck_handle.state::<AppState>();
                        if let Ok(mut guard) = state.config.lock() {
                            guard.window_size = Some((size.width, size.height));
                            if let Ok(mut last) = last_pos_save.lock() {
                                if last.elapsed() >= Duration::from_millis(500) {
                                    let _ = save_config_to_path(&state.config_path, &guard);
                                    *last = Instant::now();
                                }
                            }
                        };
                    }
                    _ => {}
                });
            }

            // Configure palette window (hide on blur)
            if let Some(palette) = app.get_webview_window("palette") {
                let pal_win = palette.clone();
                palette.on_window_event(move |event| match event {
                    WindowEvent::Focused(false) => {
                        let _ = pal_win.hide();
                    }
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let _ = pal_win.hide();
                    }
                    _ => {}
                });
            }

            // Register global hotkeys
            let hk_warnings = hotkeys::sync_hotkeys(handle, &initial_cfg);
            if !hk_warnings.is_empty() {
                let state = handle.state::<AppState>();
                if let Ok(mut guard) = state.startup_warnings.lock() {
                    guard.extend(hk_warnings);
                };
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            get_startup_warnings,
            execute_tile,
            execute_palette_item,
            get_audio_status,
            set_master_volume,
            set_deck_interactive,
            search_palette_items,
            list_running_windows,
            hide_palette,
            hide_deck,
            quit_app,
            set_always_on_top,
            open_config_folder,
            get_connected_browsers,
            list_audio_devices,
            open_extension_folder,
        ])
        .run(tauri::generate_context!())
        .expect("MiniDeck 실행 중 오류가 발생했습니다.");
}
