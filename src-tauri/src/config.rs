use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenshotTarget {
    Primary,
    Active,
    All,
}

impl Default for ScreenshotTarget {
    fn default() -> Self {
        Self::Primary
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandShell {
    Cmd,
    PowerShell,
}

impl Default for CommandShell {
    fn default() -> Self {
        Self::Cmd
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioDeviceKind {
    Speaker,
    Mic,
}

impl Default for AudioDeviceKind {
    fn default() -> Self {
        Self::Speaker
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemPowerAction {
    Lock,
    MonitorOff,
    Sleep,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultiActionStep {
    pub action: Box<ActionConfig>,
    #[serde(default)]
    pub delay_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ActionConfig {
    BrowserMute {
        #[serde(default)]
        browser: Option<String>,
        #[serde(default)]
        site: Option<String>,
    },
    MediaPlayPause {
        #[serde(default)]
        browser: Option<String>,
        #[serde(default)]
        site: Option<String>,
    },
    MediaNext,
    MediaPrev,
    VolumeDelta {
        delta: i8,
    },
    SetVolume {
        percent: u8,
    },
    MasterMute,
    MicMute,
    SetAudioDevice {
        #[serde(default)]
        kind: AudioDeviceKind,
        device_id: String,
        #[serde(default)]
        device_name: Option<String>,
    },
    AppMute {
        process_name: String,
    },
    SendHotkey {
        keys: String,
    },
    PasteText {
        text: String,
        #[serde(default)]
        press_enter: bool,
    },
    Launch {
        target: String,
        #[serde(default)]
        args: Option<String>,
    },
    OpenUrl {
        url: String,
        #[serde(default)]
        browser: Option<String>,
    },
    CloseApp {
        process_name: String,
        #[serde(default)]
        force: bool,
    },
    RunCommand {
        command: String,
        #[serde(default)]
        shell: CommandShell,
    },
    Screenshot {
        #[serde(default)]
        target: ScreenshotTarget,
    },
    OpenScreenshotFolder,
    SwitchWindow {
        #[serde(default)]
        process_name: Option<String>,
        #[serde(default)]
        title_contains: Option<String>,
    },
    MoveWindowNextMonitor,
    PinActiveWindow,
    SystemPower {
        action: SystemPowerAction,
    },
    MultiAction {
        #[serde(default)]
        steps: Vec<MultiActionStep>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tile {
    pub id: String,
    pub label: String,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default)]
    pub icon_image: Option<String>,
    #[serde(default = "default_icon_image_scale")]
    pub icon_image_scale: u8,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub hotkey: Option<String>,
    pub action: ActionConfig,
}

fn default_icon() -> String {
    "⚡".to_string()
}

fn default_icon_image_scale() -> u8 {
    100
}

fn default_color() -> String {
    "#232836".to_string()
}

fn default_columns() -> u8 {
    4
}

fn default_deck_toggle_hotkey() -> String {
    "Ctrl+Shift+D".to_string()
}

fn default_palette_hotkey() -> String {
    "Ctrl+Shift+Space".to_string()
}

fn default_screenshot_dir() -> String {
    if let Some(user_dirs) = directories::UserDirs::new() {
        if let Some(pic) = user_dirs.picture_dir() {
            return pic.join("MiniDeck").to_string_lossy().to_string();
        }
        return user_dirs
            .home_dir()
            .join("Pictures")
            .join("MiniDeck")
            .to_string_lossy()
            .to_string();
    }
    "Pictures\\MiniDeck".to_string()
}

fn default_true() -> bool {
    true
}

fn default_browser_processes() -> Vec<String> {
    vec![
        "chrome.exe".to_string(),
        "msedge.exe".to_string(),
        "firefox.exe".to_string(),
        "brave.exe".to_string(),
        "whale.exe".to_string(),
        "opera.exe".to_string(),
    ]
}

fn default_volume_step() -> u8 {
    5
}

fn default_bg_color() -> String {
    "#0f1117".to_string()
}

fn default_bg_dim() -> u8 {
    35
}

fn default_theme() -> String {
    "obsidian".to_string()
}

fn default_tile_style() -> String {
    "keycap".to_string()
}

fn default_press_effect() -> String {
    "ripple".to_string()
}

fn default_click_sound() -> String {
    "soft".to_string()
}

fn default_tile_radius() -> u8 {
    14
}

fn default_layout_orientation() -> String {
    "horizontal".to_string()
}

fn default_close_behavior() -> String {
    "ask".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default = "default_columns")]
    pub columns: u8,
    #[serde(default)]
    pub always_on_top: bool,
    #[serde(default = "default_deck_toggle_hotkey")]
    pub deck_toggle_hotkey: String,
    #[serde(default = "default_palette_hotkey")]
    pub palette_hotkey: String,
    #[serde(default = "default_screenshot_dir")]
    pub screenshot_dir: String,
    #[serde(default = "default_true")]
    pub screenshot_copy_clipboard: bool,
    #[serde(default = "default_browser_processes")]
    pub browser_processes: Vec<String>,
    #[serde(default = "default_volume_step")]
    pub volume_step: u8,
    #[serde(default)]
    pub window_position: Option<(i32, i32)>,
    #[serde(default)]
    pub window_size: Option<(u32, u32)>,
    #[serde(default = "default_bg_color")]
    pub background_color: String,
    #[serde(default)]
    pub background_image: Option<String>,
    #[serde(default = "default_bg_dim")]
    pub background_dim: u8,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_tile_style")]
    pub tile_style: String,
    #[serde(default = "default_press_effect")]
    pub press_effect: String,
    #[serde(default = "default_click_sound")]
    pub click_sound: String,
    #[serde(default = "default_tile_radius")]
    pub tile_radius: u8,
    #[serde(default = "default_layout_orientation")]
    pub layout_orientation: String,
    #[serde(default = "default_close_behavior")]
    pub close_behavior: String,
    #[serde(default = "default_tiles")]
    pub tiles: Vec<Tile>,
}

fn default_tiles() -> Vec<Tile> {
    vec![
        Tile {
            id: "youtube-mute".to_string(),
            label: "YouTube 음소거".to_string(),
            icon: "🔇".to_string(),
            icon_image: None,
            icon_image_scale: default_icon_image_scale(),
            color: "#3b2232".to_string(),
            hotkey: None,
            action: ActionConfig::BrowserMute {
                browser: None,
                site: Some("youtube.com".to_string()),
            },
        },
        Tile {
            id: "youtube-play-pause".to_string(),
            label: "YouTube 재생".to_string(),
            icon: "⏯️".to_string(),
            icon_image: None,
            icon_image_scale: default_icon_image_scale(),
            color: "#1e3246".to_string(),
            hotkey: None,
            action: ActionConfig::MediaPlayPause {
                browser: None,
                site: Some("youtube.com".to_string()),
            },
        },
        Tile {
            id: "vol-down".to_string(),
            label: "볼륨 -".to_string(),
            icon: "🔉".to_string(),
            icon_image: None,
            icon_image_scale: default_icon_image_scale(),
            color: "#22293a".to_string(),
            hotkey: None,
            action: ActionConfig::VolumeDelta { delta: -5 },
        },
        Tile {
            id: "vol-up".to_string(),
            label: "볼륨 +".to_string(),
            icon: "🔊".to_string(),
            icon_image: None,
            icon_image_scale: default_icon_image_scale(),
            color: "#22293a".to_string(),
            hotkey: None,
            action: ActionConfig::VolumeDelta { delta: 5 },
        },
        Tile {
            id: "screenshot".to_string(),
            label: "스크린샷".to_string(),
            icon: "📸".to_string(),
            icon_image: None,
            icon_image_scale: default_icon_image_scale(),
            color: "#20342f".to_string(),
            hotkey: None,
            action: ActionConfig::Screenshot {
                target: ScreenshotTarget::Primary,
            },
        },
        Tile {
            id: "open-screenshot-folder".to_string(),
            label: "스샷 폴더".to_string(),
            icon: "📂".to_string(),
            icon_image: None,
            icon_image_scale: default_icon_image_scale(),
            color: "#2c2b22".to_string(),
            hotkey: None,
            action: ActionConfig::OpenScreenshotFolder,
        },
    ]
}

pub fn default_config_path() -> PathBuf {
    if let Some(proj_dirs) = directories::ProjectDirs::from("com", "MiniDeck", "MiniDeck") {
        return proj_dirs.config_dir().join("config.json");
    }
    PathBuf::from("config.json")
}

pub fn default_config() -> AppConfig {
    AppConfig {
        columns: default_columns(),
        always_on_top: false,
        deck_toggle_hotkey: default_deck_toggle_hotkey(),
        palette_hotkey: default_palette_hotkey(),
        screenshot_dir: default_screenshot_dir(),
        screenshot_copy_clipboard: default_true(),
        browser_processes: default_browser_processes(),
        volume_step: default_volume_step(),
        window_position: None,
        window_size: None,
        background_color: default_bg_color(),
        background_image: None,
        background_dim: default_bg_dim(),
        theme: default_theme(),
        tile_style: default_tile_style(),
        press_effect: default_press_effect(),
        click_sound: default_click_sound(),
        tile_radius: default_tile_radius(),
        layout_orientation: default_layout_orientation(),
        close_behavior: default_close_behavior(),
        tiles: default_tiles(),
    }
}

pub fn load_config_from_path(path: &Path) -> (AppConfig, Option<String>) {
    if !path.exists() {
        let cfg = default_config();
        let _ = save_config_to_path(path, &cfg);
        return (cfg, None);
    }

    match std::fs::read_to_string(path) {
        Ok(content) => match serde_json::from_str::<AppConfig>(&content) {
            Ok(mut cfg) => {
                if cfg.palette_hotkey.trim().eq_ignore_ascii_case("Alt+Space") {
                    cfg.palette_hotkey = default_palette_hotkey();
                    let _ = save_config_to_path(path, &cfg);
                }
                (cfg, None)
            }
            Err(err) => {
                let backup = path.with_extension("json.bak");
                let _ = std::fs::copy(path, &backup);
                let cfg = default_config();
                let _ = save_config_to_path(path, &cfg);
                (
                    cfg,
                    Some(format!(
                        "설정 파일이 손상되어 기본값으로 복구했습니다 ({}). 백업: {}",
                        err,
                        backup.display()
                    )),
                )
            }
        },
        Err(err) => (
            default_config(),
            Some(format!("설정 파일을 읽지 못해 기본값을 사용합니다: {}", err)),
        ),
    }
}

pub fn save_config_to_path(path: &Path, cfg: &AppConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("설정 폴더 생성 실패: {}", e))?;
    }
    let json = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("설정 직렬화 실패: {}", e))?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, &json).map_err(|e| format!("임시 설정 저장 실패: {}", e))?;
    if std::fs::rename(&tmp_path, path).is_err() {
        std::fs::write(path, json).map_err(|e| format!("설정 저장 실패: {}", e))?;
        let _ = std::fs::remove_file(&tmp_path);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "minideck_test_{}_{}",
            std::process::id(),
            name
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.join("config.json")
    }

    #[test]
    fn test_default_config_has_starter_preset() {
        let cfg = default_config();
        assert!(cfg.tiles.len() >= 6);
        assert!(cfg
            .tiles
            .iter()
            .any(|t| matches!(t.action, ActionConfig::BrowserMute { .. })));
        assert!(cfg
            .tiles
            .iter()
            .any(|t| matches!(t.action, ActionConfig::MediaPlayPause { .. })));
        assert!(cfg
            .tiles
            .iter()
            .any(|t| matches!(t.action, ActionConfig::VolumeDelta { .. })));
        assert!(cfg
            .tiles
            .iter()
            .any(|t| matches!(t.action, ActionConfig::Screenshot { .. })));
        assert!(cfg
            .tiles
            .iter()
            .any(|t| matches!(t.action, ActionConfig::OpenScreenshotFolder)));
        assert!(cfg.browser_processes.iter().any(|p| p == "chrome.exe"));
        assert!(cfg.browser_processes.iter().any(|p| p == "msedge.exe"));
    }

    #[test]
    fn test_save_and_load_roundtrip() {
        let path = temp_path("roundtrip");
        let mut cfg = default_config();
        cfg.columns = 3;
        cfg.always_on_top = true;
        save_config_to_path(&path, &cfg).expect("save should succeed");
        let (loaded, warning) = load_config_from_path(&path);
        assert!(warning.is_none());
        assert_eq!(loaded, cfg);
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn test_corrupt_json_backs_up_and_returns_defaults() {
        let path = temp_path("corrupt");
        fs::write(&path, "{broken json").unwrap();
        let (loaded, warning) = load_config_from_path(&path);
        assert!(warning.is_some());
        let backup = path.with_extension("json.bak");
        assert!(backup.exists());
        assert_eq!(loaded, default_config());
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn test_partial_json_fills_defaults() {
        let parsed: AppConfig = serde_json::from_str(r#"{"columns": 3}"#).unwrap();
        assert_eq!(parsed.columns, 3);
        assert_eq!(parsed.volume_step, 5);
        assert_eq!(parsed.deck_toggle_hotkey, "Ctrl+Shift+D");
        assert_eq!(parsed.palette_hotkey, "Ctrl+Shift+Space");
        assert_eq!(parsed.theme, "obsidian");
        assert_eq!(parsed.tile_style, "keycap");
        assert_eq!(parsed.press_effect, "ripple");
        assert_eq!(parsed.click_sound, "soft");
        assert_eq!(parsed.tile_radius, 14);
        assert_eq!(parsed.layout_orientation, "horizontal");
        assert_eq!(parsed.close_behavior, "ask");
    }

    #[test]
    fn test_appearance_fields_roundtrip() {
        let path = temp_path("appearance_roundtrip");
        let mut cfg = default_config();
        cfg.theme = "midnight".to_string();
        cfg.tile_style = "glass".to_string();
        cfg.press_effect = "glow".to_string();
        cfg.click_sound = "mechanical".to_string();
        cfg.tile_radius = 18;
        cfg.layout_orientation = "vertical".to_string();
        cfg.close_behavior = "exit".to_string();
        save_config_to_path(&path, &cfg).expect("save should succeed");
        let (loaded, warning) = load_config_from_path(&path);
        assert!(warning.is_none());
        assert_eq!(loaded.theme, "midnight");
        assert_eq!(loaded.tile_style, "glass");
        assert_eq!(loaded.press_effect, "glow");
        assert_eq!(loaded.click_sound, "mechanical");
        assert_eq!(loaded.tile_radius, 18);
        assert_eq!(loaded.layout_orientation, "vertical");
        assert_eq!(loaded.close_behavior, "exit");
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
