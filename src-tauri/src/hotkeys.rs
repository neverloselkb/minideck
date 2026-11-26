use crate::actions;
use crate::config::AppConfig;
use crate::win_focus;
use crate::AppState;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub fn normalize_shortcut(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_string())
}

pub fn toggle_deck_window(app: &AppHandle) {
    if let Some(deck) = app.get_webview_window("deck") {
        let visible = deck.is_visible().unwrap_or(false);
        if visible {
            let _ = deck.hide();
        } else {
            let interactive = app
                .state::<AppState>()
                .deck_interactive
                .load(std::sync::atomic::Ordering::Relaxed);
            if interactive {
                let _ = win_focus::set_no_activate(&deck, false);
                let _ = deck.show();
                let _ = deck.set_focus();
            } else {
                let _ = win_focus::show_no_activate(&deck);
            }
            let _ = deck.emit("deck-shown", ());
        }
    }
}

pub fn open_palette_window(app: &AppHandle) {
    if let Some(palette) = app.get_webview_window("palette") {
        let visible = palette.is_visible().unwrap_or(false);
        if visible {
            let _ = palette.hide();
        } else {
            let _ = palette.center();
            let _ = palette.show();
            let _ = palette.set_focus();
            let _ = palette.emit("palette-opened", ());
        }
    }
}

pub fn sync_hotkeys(app: &AppHandle, cfg: &AppConfig) -> Vec<String> {
    let mut errors = Vec::new();
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    if let Some(deck_hk) = normalize_shortcut(&cfg.deck_toggle_hotkey) {
        if let Err(err) = gs.on_shortcut(deck_hk.as_str(), |app_handle, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                toggle_deck_window(app_handle);
            }
        }) {
            errors.push(format!("덱 토글 단축키({}) 등록 실패: {}", deck_hk, err));
        }
    }

    if let Some(palette_hk) = normalize_shortcut(&cfg.palette_hotkey) {
        if let Err(err) = gs.on_shortcut(palette_hk.as_str(), |app_handle, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                open_palette_window(app_handle);
            }
        }) {
            errors.push(format!(
                "명령어 팔레트 단축키({}) 등록 실패: {}",
                palette_hk, err
            ));
        }
    }

    for tile in &cfg.tiles {
        let Some(hk) = tile.hotkey.as_deref().and_then(normalize_shortcut) else {
            continue;
        };
        let tile_id = tile.id.clone();
        let label = tile.label.clone();
        if let Err(err) = gs.on_shortcut(hk.as_str(), move |app_handle, _shortcut, event| {
            if event.state() == ShortcutState::Pressed {
                let state = app_handle.state::<AppState>();
                let cfg_snapshot = match state.config.lock() {
                    Ok(g) => g.clone(),
                    Err(_) => return,
                };
                if let Some(t) = cfg_snapshot.tiles.iter().find(|t| t.id == tile_id) {
                    let outcome = actions::execute_action(&t.action, &cfg_snapshot);
                    let _ = app_handle.emit("action-executed", &outcome);
                }
            }
        }) {
            errors.push(format!(
                "타일 '{}' 단축키({}) 등록 실패: {}",
                label, hk, err
            ));
        }
    }

    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_shortcut_handles_blank_and_valid() {
        assert_eq!(normalize_shortcut(""), None);
        assert_eq!(normalize_shortcut("   "), None);
        assert_eq!(
            normalize_shortcut(" Ctrl+Alt+M "),
            Some("Ctrl+Alt+M".to_string())
        );
    }
}
