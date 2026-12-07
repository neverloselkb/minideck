pub mod audio;
pub mod input;
pub mod launcher;
pub mod media;
pub mod screenshot;
pub mod system;
pub mod window_switch;

use crate::browser_bridge::{self, BrowserCommandKind};
use crate::config::{ActionConfig, AppConfig};
use serde::{Deserialize, Serialize};
use std::thread;
use std::time::Duration;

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
    execute_action_with_depth(action, cfg, 0)
}

fn execute_action_with_depth(action: &ActionConfig, cfg: &AppConfig, depth: u8) -> ActionOutcome {
    if depth > 4 {
        return ActionOutcome {
            ok: false,
            message: "멀티 액션 중첩 깊이가 너무 깊습니다.".to_string(),
            audio_status: None,
        };
    }

    match action {
        ActionConfig::BrowserMute { browser, site } => {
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
                    if let Ok(Some(outcome)) = media::toggle_smtc_play_pause(
                        browser.as_deref(),
                        site.as_deref(),
                        &cfg.browser_processes,
                    ) {
                        let short_label: String = outcome.label.chars().take(28).collect();
                        let suffix = if outcome.label.chars().count() > 28 {
                            "…"
                        } else {
                            ""
                        };
                        let state = if outcome.now_playing {
                            "재생"
                        } else {
                            "일시정지"
                        };
                        return ActionOutcome {
                            ok: true,
                            message: format!("{}{} {}", short_label, suffix, state),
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
        ActionConfig::MediaNext => match media::media_next_track() {
            Ok(()) => ActionOutcome {
                ok: true,
                message: "다음 곡".to_string(),
                audio_status: None,
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
        ActionConfig::MediaPrev => match media::media_prev_track() {
            Ok(()) => ActionOutcome {
                ok: true,
                message: "이전 곡".to_string(),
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
        ActionConfig::SetVolume { percent } => match audio::set_master_volume(*percent) {
            Ok(vol) => ActionOutcome {
                ok: true,
                message: format!("볼륨 {}% 설정", vol),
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
        ActionConfig::MicMute => match audio::toggle_mic_mute() {
            Ok(muted) => ActionOutcome {
                ok: true,
                message: if muted {
                    "마이크 음소거".to_string()
                } else {
                    "마이크 음소거 해제".to_string()
                },
                audio_status: audio::get_audio_status(&cfg.browser_processes).ok(),
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
        ActionConfig::SetAudioDevice {
            kind,
            device_id,
            device_name,
        } => match audio::set_default_audio_device(
            kind.clone(),
            device_id,
            device_name.as_deref(),
        ) {
            Ok(name) => ActionOutcome {
                ok: true,
                message: format!(
                    "{} 전환: {}",
                    match kind {
                        crate::config::AudioDeviceKind::Speaker => "스피커",
                        crate::config::AudioDeviceKind::Mic => "마이크",
                    },
                    name
                ),
                audio_status: audio::get_audio_status(&cfg.browser_processes).ok(),
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
        ActionConfig::AppMute { process_name } => {
            let trimmed = process_name.trim();
            if trimmed.is_empty() {
                return ActionOutcome {
                    ok: false,
                    message: "대상 프로세스 이름이 비어 있습니다.".to_string(),
                    audio_status: None,
                };
            }
            let list = vec![trimmed.to_string()];
            match audio::toggle_browser_mute(&list) {
                Ok(outcome) => {
                    let status = audio::get_audio_status(&cfg.browser_processes).ok();
                    if outcome.affected_sessions == 0 {
                        ActionOutcome {
                            ok: false,
                            message: format!("'{}' 오디오 세션이 없습니다.", trimmed),
                            audio_status: status,
                        }
                    } else if outcome.muted {
                        ActionOutcome {
                            ok: true,
                            message: format!("{} 음소거", trimmed),
                            audio_status: status,
                        }
                    } else {
                        ActionOutcome {
                            ok: true,
                            message: format!("{} 음소거 해제", trimmed),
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
        ActionConfig::SendHotkey { keys } => match input::send_hotkey(keys) {
            Ok(()) => ActionOutcome {
                ok: true,
                message: format!("단축키 전송: {}", keys),
                audio_status: None,
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
        ActionConfig::PasteText { text, press_enter } => match input::paste_text(text, *press_enter) {
            Ok(()) => ActionOutcome {
                ok: true,
                message: "텍스트 입력 완료".to_string(),
                audio_status: None,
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
        ActionConfig::OpenUrl { url, browser } => {
            match system::open_url(url, browser.as_deref()) {
                Ok(full) => ActionOutcome {
                    ok: true,
                    message: format!("웹 열기: {}", full),
                    audio_status: None,
                },
                Err(e) => ActionOutcome {
                    ok: false,
                    message: e,
                    audio_status: None,
                },
            }
        }
        ActionConfig::CloseApp {
            process_name,
            force,
        } => match system::close_app(process_name, *force) {
            Ok(n) => ActionOutcome {
                ok: true,
                message: format!("{} 종료 ({}개)", process_name, n),
                audio_status: None,
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
        ActionConfig::RunCommand { command, shell } => {
            match system::run_command(command, shell.clone()) {
                Ok(()) => ActionOutcome {
                    ok: true,
                    message: "명령어 실행됨".to_string(),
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
        ActionConfig::MoveWindowNextMonitor => {
            match window_switch::move_active_window_next_monitor() {
                Ok(()) => ActionOutcome {
                    ok: true,
                    message: "활성 창을 다음 모니터로 이동했습니다.".to_string(),
                    audio_status: None,
                },
                Err(e) => ActionOutcome {
                    ok: false,
                    message: e,
                    audio_status: None,
                },
            }
        }
        ActionConfig::PinActiveWindow => match window_switch::toggle_pin_active_window() {
            Ok(pinned) => ActionOutcome {
                ok: true,
                message: if pinned {
                    "활성 창 항상 위 고정됨".to_string()
                } else {
                    "활성 창 항상 위 해제됨".to_string()
                },
                audio_status: None,
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
        ActionConfig::SystemPower { action } => match system::execute_system_power(action.clone()) {
            Ok(msg) => ActionOutcome {
                ok: true,
                message: msg,
                audio_status: None,
            },
            Err(e) => ActionOutcome {
                ok: false,
                message: e,
                audio_status: None,
            },
        },
        ActionConfig::MultiAction { steps } => {
            if steps.is_empty() {
                return ActionOutcome {
                    ok: false,
                    message: "멀티 액션에 등록된 단계가 없습니다.".to_string(),
                    audio_status: None,
                };
            }
            let mut ok_count = 0usize;
            let mut fail_msg: Option<String> = None;
            let mut last_audio: Option<audio::AudioStatus> = None;
            for (i, step) in steps.iter().enumerate() {
                if i > 0 && step.delay_ms > 0 {
                    thread::sleep(Duration::from_millis(step.delay_ms.min(10_000) as u64));
                }
                let res = execute_action_with_depth(&step.action, cfg, depth + 1);
                if res.audio_status.is_some() {
                    last_audio = res.audio_status;
                }
                if res.ok {
                    ok_count += 1;
                } else if fail_msg.is_none() {
                    fail_msg = Some(res.message);
                }
            }
            if let Some(err) = fail_msg {
                ActionOutcome {
                    ok: false,
                    message: format!("멀티 액션 {}/{} 성공 (오류: {})", ok_count, steps.len(), err),
                    audio_status: last_audio,
                }
            } else {
                ActionOutcome {
                    ok: true,
                    message: format!("멀티 액션 {}단계 완료", ok_count),
                    audio_status: last_audio,
                }
            }
        }
    }
}
