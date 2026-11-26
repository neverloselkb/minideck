pub mod audio;
pub mod launcher;
pub mod media;
pub mod screenshot;
pub mod window_switch;

use crate::browser_bridge::{self, BrowserCommandKind};
use crate::config::{ActionConfig, AppConfig};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionOutcome {
    pub ok: bool,
    pub message: String,
    pub audio_status: Option<audio::AudioStatus>,
}

fn browser_filter_to_processes(browser: Option<&str>, fallback: &[String]) -> Vec<String> {
    let Some(raw) = browser.map(str::trim).filter(|s| !s.is_empty()) else {
        return fallback.to_vec();
    };
    match browser_bridge::normalize_browser_name(raw).as_str() {
        "chrome" => vec!["chrome.exe".to_string()],
        "edge" => vec!["msedge.exe".to_string()],
        "whale" => vec!["whale.exe".to_string()],
        "brave" => vec!["brave.exe".to_string()],
        "opera" => vec!["opera.exe".to_string()],
        "firefox" => vec!["firefox.exe".to_string()],
        other => {
            if other.ends_with(".exe") {
                vec![other.to_string()]
            } else {
                vec![format!("{}.exe", other)]
            }
        }
    }
}

pub fn execute_action(action: &ActionConfig, cfg: &AppConfig) -> ActionOutcome {
    match action {
        ActionConfig::BrowserMute { browser, site } => {
            let has_site = site.as_deref().map(str::trim).is_some_and(|s| !s.is_empty());
            match browser_bridge::send_command(
                browser.as_deref(),
                site.as_deref(),
                BrowserCommandKind::ToggleMute,
            ) {
                Ok(Some(res)) => ActionOutcome {
                    ok: res.ok,
                    message: res.message,
                    audio_status: audio::get_audio_status(&cfg.browser_processes).ok(),
                },
                Err(e) => ActionOutcome {
                    ok: false,
                    message: e,
                    audio_status: None,
                },
                Ok(None) => {
                    if has_site {
                        return ActionOutcome {
                            ok: false,
                            message: "브라우저 확장프로그램이 연결되지 않았습니다. (browser-extension 로드 필요)".to_string(),
                            audio_status: None,
                        };
                    }
                    let target_procs =
                        browser_filter_to_processes(browser.as_deref(), &cfg.browser_processes);
                    match audio::toggle_browser_mute(&target_procs) {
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
                                    message: format!(
                                        "브라우저 음소거 ({}개 세션)",
                                        outcome.affected_sessions
                                    ),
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
                    }
                }
            }
        }
        ActionConfig::MediaPlayPause { browser, site } => {
            let has_filter = site.as_deref().map(str::trim).is_some_and(|s| !s.is_empty())
                || browser
                    .as_deref()
                    .map(str::trim)
                    .is_some_and(|s| !s.is_empty());
            match browser_bridge::send_command(
                browser.as_deref(),
                site.as_deref(),
                BrowserCommandKind::TogglePlayPause,
            ) {
                Ok(Some(res)) => ActionOutcome {
                    ok: res.ok,
                    message: res.message,
                    audio_status: None,
                },
                Err(e) => ActionOutcome {
                    ok: false,
                    message: e,
                    audio_status: None,
                },
                Ok(None) => {
                    if has_filter {
                        return ActionOutcome {
                            ok: false,
                            message: "브라우저 확장프로그램이 연결되지 않았습니다. (browser-extension 로드 필요)".to_string(),
                            audio_status: None,
                        };
                    }
                    match media::toggle_media_play_pause() {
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
                    }
                }
            }
        }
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
