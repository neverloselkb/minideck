use crate::actions::window_switch::RunningWindow;
use crate::config::{ActionConfig, AppConfig, ScreenshotTarget};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PaletteItemKind {
    Tile { tile_id: String },
    BuiltIn { action: ActionConfig },
    SetVolume { percent: u8 },
    FocusWindow { hwnd: isize },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteItem {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub icon: String,
    pub item_kind: PaletteItemKind,
}

fn parse_volume_query(query: &str) -> Option<u8> {
    let lower = query.trim().to_lowercase();
    let rest = lower
        .strip_prefix("vol ")
        .or_else(|| lower.strip_prefix("volume "))
        .or_else(|| lower.strip_prefix("볼륨 "))?;
    let num = rest.trim().trim_end_matches('%').parse::<u16>().ok()?;
    Some(num.min(100) as u8)
}

fn match_score(query: &str, haystack: &str) -> Option<i32> {
    if query.is_empty() {
        return Some(1);
    }
    let q = query.to_lowercase();
    let h = haystack.to_lowercase();
    if h == q {
        return Some(100);
    }
    if h.starts_with(&q) {
        return Some(80);
    }
    if h.contains(&q) {
        return Some(60);
    }
    // Simple subsequence fuzzy match
    let mut chars = q.chars();
    let mut current = chars.next();
    for ch in h.chars() {
        if let Some(target) = current {
            if ch == target {
                current = chars.next();
            }
        } else {
            break;
        }
    }
    if current.is_none() {
        Some(30)
    } else {
        None
    }
}

pub fn search_palette(
    query: &str,
    cfg: &AppConfig,
    windows: &[RunningWindow],
) -> Vec<PaletteItem> {
    let trimmed = query.trim();
    let mut scored: Vec<(i32, PaletteItem)> = Vec::new();

    if let Some(percent) = parse_volume_query(trimmed) {
        scored.push((
            200,
            PaletteItem {
                id: format!("builtin-vol-{}", percent),
                title: format!("볼륨 {}%로 설정", percent),
                subtitle: "시스템 마스터 볼륨 즉시 변경".to_string(),
                icon: "🔊".to_string(),
                item_kind: PaletteItemKind::SetVolume { percent },
            },
        ));
    }

    for tile in &cfg.tiles {
        let search_text = format!(
            "{} {}",
            tile.label,
            tile.hotkey.as_deref().unwrap_or_default()
        );
        if let Some(score) = match_score(trimmed, &search_text) {
            scored.push((
                score + 10,
                PaletteItem {
                    id: format!("tile-{}", tile.id),
                    title: tile.label.clone(),
                    subtitle: tile
                        .hotkey
                        .as_ref()
                        .map(|hk| format!("덱 타일 · {}", hk))
                        .unwrap_or_else(|| "덱 타일".to_string()),
                    icon: tile.icon.clone(),
                    item_kind: PaletteItemKind::Tile {
                        tile_id: tile.id.clone(),
                    },
                },
            ));
        }
    }

    let builtins: &[(&str, &str, &str, &str, &str, ActionConfig)] = &[
        (
            "builtin-browser-mute",
            "방송 음소거 토글 (브라우저)",
            "mute chzzk youtube 치지직 유튜브 음소거",
            "브라우저 오디오만 음소거/해제",
            "🔇",
            ActionConfig::BrowserMute {
                browser: None,
                site: None,
            },
        ),
        (
            "builtin-play-pause",
            "미디어 재생 / 일시정지",
            "play pause media 재생 정지 일시정지",
            "포커스 유지하며 재생 토글",
            "⏯️",
            ActionConfig::MediaPlayPause {
                browser: None,
                site: None,
            },
        ),
        (
            "builtin-screenshot",
            "스크린샷 촬영",
            "ss screenshot capture 스크린샷 캡처",
            "주 모니터 캡처 후 저장",
            "📸",
            ActionConfig::Screenshot {
                target: ScreenshotTarget::Primary,
            },
        ),
        (
            "builtin-open-ss",
            "스크린샷 폴더 열기",
            "open ss folder screenshots 스샷 폴더 열기",
            "스크린샷 저장 폴더 탐색기 열기",
            "📂",
            ActionConfig::OpenScreenshotFolder,
        ),
        (
            "builtin-master-mute",
            "시스템 전체 음소거 토글",
            "master mute system 시스템 음소거",
            "PC 전체 소리 음소거/해제",
            "🔈",
            ActionConfig::MasterMute,
        ),
        (
            "builtin-mic-mute",
            "마이크 음소거 토글",
            "mic mute 마이크 음소거",
            "기본 마이크 입력 음소거/해제",
            "🎙️",
            ActionConfig::MicMute,
        ),
        (
            "builtin-move-monitor",
            "현재 창 다음 모니터로 이동",
            "monitor move swap 모니터 이동",
            "활성 창을 다른 모니터로 이동",
            "🖥️",
            ActionConfig::MoveWindowNextMonitor,
        ),
        (
            "builtin-pin-window",
            "현재 창 항상 위 고정 토글",
            "pin topmost always on top 항상 위 고정",
            "활성 창을 맨 위에 고정/해제",
            "📌",
            ActionConfig::PinActiveWindow,
        ),
    ];

    for (id, title, keywords, subtitle, icon, action) in builtins {
        let search_text = format!("{} {}", title, keywords);
        if let Some(score) = match_score(trimmed, &search_text) {
            scored.push((
                score + 5,
                PaletteItem {
                    id: (*id).to_string(),
                    title: (*title).to_string(),
                    subtitle: (*subtitle).to_string(),
                    icon: (*icon).to_string(),
                    item_kind: PaletteItemKind::BuiltIn {
                        action: action.clone(),
                    },
                },
            ));
        }
    }

    for win in windows {
        let search_text = format!("{} {}", win.title, win.process_name);
        if let Some(score) = match_score(trimmed, &search_text) {
            scored.push((
                score,
                PaletteItem {
                    id: format!("win-{}", win.hwnd),
                    title: win.title.clone(),
                    subtitle: format!("창 전환 · {}", win.process_name),
                    icon: "🪟".to_string(),
                    item_kind: PaletteItemKind::FocusWindow { hwnd: win.hwnd },
                },
            ));
        }
    }

    scored.sort_by(|a, b| b.0.cmp(&a.0));
    scored.into_iter().take(20).map(|(_, item)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{default_config, ScreenshotTarget, Tile};

    #[test]
    fn test_vol_command_parses_numeric_argument() {
        let cfg = default_config();
        let results = search_palette("vol 35", &cfg, &[]);
        assert!(!results.is_empty());
        assert_eq!(
            results[0].item_kind,
            PaletteItemKind::SetVolume { percent: 35 }
        );
    }

    #[test]
    fn test_builtin_shortcuts_match_queries() {
        let cfg = default_config();
        let mute = search_palette("mute", &cfg, &[]);
        assert!(mute.iter().any(|i| matches!(
            i.item_kind,
            PaletteItemKind::BuiltIn {
                action: ActionConfig::BrowserMute { .. }
            }
        )));

        let play = search_palette("play", &cfg, &[]);
        assert!(play.iter().any(|i| matches!(
            i.item_kind,
            PaletteItemKind::BuiltIn {
                action: ActionConfig::MediaPlayPause { .. }
            }
        )));

        let ss = search_palette("ss", &cfg, &[]);
        assert!(ss.iter().any(|i| matches!(
            i.item_kind,
            PaletteItemKind::BuiltIn {
                action: ActionConfig::Screenshot {
                    target: ScreenshotTarget::Primary
                }
            }
        )));

        let open_ss = search_palette("open ss", &cfg, &[]);
        assert!(open_ss.iter().any(|i| matches!(
            i.item_kind,
            PaletteItemKind::BuiltIn {
                action: ActionConfig::OpenScreenshotFolder
            }
        )));
    }

    #[test]
    fn test_fuzzy_search_ranks_tiles_and_running_windows() {
        let mut cfg = default_config();
        cfg.tiles.push(Tile {
            id: "tile-discord".to_string(),
            label: "Discord 열기".to_string(),
            icon: "💬".to_string(),
            icon_image: None,
            icon_image_scale: 100,
            color: "#222".to_string(),
            hotkey: None,
            action: ActionConfig::SwitchWindow {
                process_name: Some("Discord.exe".to_string()),
                title_contains: None,
            },
        });
        let windows = vec![RunningWindow {
            hwnd: 777,
            title: "Discord - 일반".to_string(),
            process_name: "Discord.exe".to_string(),
        }];

        let results = search_palette("disc", &cfg, &windows);
        assert!(results.iter().any(|i| i.item_kind
            == PaletteItemKind::Tile {
                tile_id: "tile-discord".to_string()
            }));
        assert!(results
            .iter()
            .any(|i| i.item_kind == PaletteItemKind::FocusWindow { hwnd: 777 }));
    }
}
