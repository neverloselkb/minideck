pub mod audio;
pub mod launcher;
pub mod media;
pub mod screenshot;
pub mod window_switch;

use crate::config::{ActionConfig, AppConfig};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionOutcome {
    pub ok: bool,
    pub message: String,
    pub audio_status: Option<audio::AudioStatus>,
}

pub fn execute_action(action: &ActionConfig, cfg: &AppConfig) -> ActionOutcome {
    match action {
        ActionConfig::BrowserMute => match audio::toggle_browser_mute(&cfg.browser_processes) {
            Ok(outcome) => {
                let status = audio::get_audio_status(&cfg.browser_processes).ok();
                if outcome.affected_sessions == 0 {
                    ActionOutcome {
                        ok: true,
                        message: "소리 재생 중인 브라우저 세션이 없습니다.".to_string(),
                        audio_status: status,
                    }
                } else if outcome.muted {
                    ActionOutcome {
                        ok: true,
                        message: format!("브라우저 음소거 ({}개 세션)", outcome.affected_sessions),
                        audio_status: status,
                    }
                } else {
                    ActionOutcome {
                        ok: true,
                        message: format!(
                            "브라우저 음소거 해제 ({}개 세션)",
                            outcome.affected_sessions
                        ),
                        audio_status: status,
                    }
                }
            }
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
        ActionConfig::MediaPlayPause => match media::toggle_media_play_pause() {
            Ok(()) => ActionOutcome {
                ok: true,
                message: "재생 / 일시정지 토글".to_string(),
                audio_status: None,
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
        ActionConfig::VolumeDelta { delta } => match audio::adjust_master_volume(*delta) {
            Ok(vol) => ActionOutcome {
                ok: true,
                message: format!("볼륨 {}%", vol),
                audio_status: audio::get_audio_status(&cfg.browser_processes).ok(),
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
        ActionConfig::MasterMute => match audio::toggle_master_mute() {
            Ok(muted) => ActionOutcome {
                ok: true,
                message: if muted {
                    "시스템 음소거".to_string()
                } else {
                    "시스템 음소거 해제".to_string()
                },
                audio_status: audio::get_audio_status(&cfg.browser_processes).ok(),
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
        ActionConfig::Launch { target, args } => {
            match launcher::launch_target(target, args.as_deref()) {
                Ok(()) => ActionOutcome {
                    ok: true,
                    message: format!("실행됨: {}", target),
                    audio_status: None,
                },
                Err(e) => ActionOutcome {
                    ok: false,
                    message: e,
                    audio_status: None,
                },
            }
        }
        ActionConfig::Screenshot { target } => {
            match screenshot::capture_screenshot(
                &cfg.screenshot_dir,
                target.clone(),
                cfg.screenshot_copy_clipboard,
            ) {
                Ok(path) => ActionOutcome {
                    ok: true,
                    message: format!(
                        "스크린샷 저장됨: {}",
                        path.file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_else(|| path.display().to_string())
                    ),
                    audio_status: None,
                },
                Err(e) => ActionOutcome {
                    ok: false,
                    message: e,
                    audio_status: None,
                },
            }
        }
        ActionConfig::OpenScreenshotFolder => match screenshot::open_folder(&cfg.screenshot_dir) {
            Ok(()) => ActionOutcome {
                ok: true,
                message: "스크린샷 폴더를 열었습니다.".to_string(),
                audio_status: None,
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
        ActionConfig::SwitchWindow {
            process_name,
            title_contains,
        } => match window_switch::switch_to_window(
            process_name.as_deref(),
            title_contains.as_deref(),
        ) {
            Ok(title) => ActionOutcome {
                ok: true,
                message: format!("창 전환: {}", title),
                audio_status: None,
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
    }
}
