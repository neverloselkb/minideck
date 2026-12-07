use crate::browser_bridge;

#[cfg(windows)]
use windows::{
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus,
    },
    Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
        VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtcSessionCandidate {
    pub app_id: String,
    pub title: String,
    pub artist: String,
    pub is_playing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmtcToggleOutcome {
    pub label: String,
    pub now_playing: bool,
}

pub fn matches_smtc_browser(app_id: &str, browser_filter: &str) -> bool {
    let app = app_id.trim().to_ascii_lowercase();
    let norm = browser_bridge::normalize_browser_name(browser_filter);
    if norm.is_empty() {
        return true;
    }
    match norm.as_str() {
        "edge" => app.contains("msedge") || app.contains("edge"),
        "chrome" => app.contains("chrome"),
        "whale" => app.contains("whale"),
        "brave" => app.contains("brave"),
        "opera" => app.contains("opera"),
        "firefox" => app.contains("firefox"),
        other => app.contains(other),
    }
}

pub fn is_browser_smtc_app(app_id: &str, browser_processes: &[String]) -> bool {
    let app = app_id.trim().to_ascii_lowercase();
    if app.contains("chrome")
        || app.contains("msedge")
        || app.contains("edge")
        || app.contains("whale")
        || app.contains("brave")
        || app.contains("opera")
        || app.contains("firefox")
    {
        return true;
    }
    browser_processes.iter().any(|p| {
        let stem = p
            .trim()
            .to_ascii_lowercase()
            .strip_suffix(".exe")
            .unwrap_or(p.trim())
            .to_string();
        !stem.is_empty() && app.contains(&stem)
    })
}

fn site_keywords(site: &str) -> Vec<String> {
    let lower = site.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return Vec::new();
    }
    let mut keys = vec![lower.clone()];
    if lower.contains("youtube") || lower.contains("유튜브") {
        keys.push("youtube".to_string());
        keys.push("유튜브".to_string());
    } else if lower.contains("chzzk") || lower.contains("치지직") {
        keys.push("chzzk".to_string());
        keys.push("치지직".to_string());
    } else if lower.contains("twitch") || lower.contains("트위치") {
        keys.push("twitch".to_string());
        keys.push("트위치".to_string());
    }
    if let Some(stem) = lower.split('.').next() {
        if stem.len() >= 2 && !keys.iter().any(|k| k == stem) {
            keys.push(stem.to_string());
        }
    }
    keys
}

pub fn select_smtc_session_index(
    candidates: &[SmtcSessionCandidate],
    browser_filter: Option<&str>,
    site_filter: Option<&str>,
    browser_processes: &[String],
) -> Option<usize> {
    if candidates.is_empty() {
        return None;
    }

    let browser_opt = browser_filter.map(str::trim).filter(|s| !s.is_empty());
    let site_opt = site_filter.map(str::trim).filter(|s| !s.is_empty());
    let keywords = site_opt.map(site_keywords).unwrap_or_default();

    let mut best: Option<(usize, i32)> = None;

    for (idx, cand) in candidates.iter().enumerate() {
        if let Some(browser) = browser_opt {
            if !matches_smtc_browser(&cand.app_id, browser) {
                continue;
            }
        }

        let is_browser = is_browser_smtc_app(&cand.app_id, browser_processes);
        // When a site filter is set without an explicit browser, prefer browser sessions
        // rather than hijacking a desktop music player like Spotify.
        if site_opt.is_some() && browser_opt.is_none() && !is_browser {
            continue;
        }

        let mut score = 0i32;
        if cand.is_playing {
            score += 40;
        }
        if is_browser {
            score += 10;
        }

        if !keywords.is_empty() {
            let haystack = format!(
                "{} {} {}",
                cand.title.to_ascii_lowercase(),
                cand.artist.to_ascii_lowercase(),
                cand.app_id.to_ascii_lowercase()
            );
            if keywords.iter().any(|k| haystack.contains(k)) {
                score += 100;
            }
        }

        if best.map_or(true, |(_, best_score)| score > best_score) {
            best = Some((idx, score));
        }
    }

    best.map(|(idx, _)| idx)
}

#[cfg(windows)]
pub fn toggle_smtc_play_pause(
    browser_filter: Option<&str>,
    site_filter: Option<&str>,
    browser_processes: &[String],
) -> Result<Option<SmtcToggleOutcome>, String> {
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| format!("Windows 미디어 세션 매니저 요청 실패: {}", e))?
        .get()
        .map_err(|e| format!("Windows 미디어 세션 매니저 획득 실패: {}", e))?;

    let sessions = manager
        .GetSessions()
        .map_err(|e| format!("Windows 미디어 세션 목록 조회 실패: {}", e))?;
    let count = sessions.Size().unwrap_or(0);
    if count == 0 {
        return Ok(None);
    }

    let mut raw_sessions = Vec::with_capacity(count as usize);
    let mut candidates = Vec::with_capacity(count as usize);

    for i in 0..count {
        let Ok(session) = sessions.GetAt(i) else {
            continue;
        };
        let app_id = session
            .SourceAppUserModelId()
            .map(|s| s.to_string_lossy())
            .unwrap_or_default();
        let is_playing = session
            .GetPlaybackInfo()
            .and_then(|info| info.PlaybackStatus())
            .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
            .unwrap_or(false);
        let (title, artist) = session
            .TryGetMediaPropertiesAsync()
            .ok()
            .and_then(|op| op.get().ok())
            .map(|props| {
                let t = props.Title().map(|s| s.to_string_lossy()).unwrap_or_default();
                let a = props
                    .Artist()
                    .map(|s| s.to_string_lossy())
                    .unwrap_or_default();
                (t, a)
            })
            .unwrap_or_default();

        candidates.push(SmtcSessionCandidate {
            app_id,
            title,
            artist,
            is_playing,
        });
        raw_sessions.push(session);
    }

    let Some(idx) =
        select_smtc_session_index(&candidates, browser_filter, site_filter, browser_processes)
    else {
        return Ok(None);
    };

    let target = &raw_sessions[idx];
    let cand = &candidates[idx];

    let toggled = target
        .TryTogglePlayPauseAsync()
        .map_err(|e| format!("Windows 미디어 재생/일시정지 요청 실패: {}", e))?
        .get()
        .map_err(|e| format!("Windows 미디어 재생/일시정지 실행 실패: {}", e))?;

    if !toggled {
        return Ok(None);
    }

    let label = if !cand.title.trim().is_empty() {
        cand.title.trim().to_string()
    } else if !cand.app_id.trim().is_empty() {
        cand.app_id.trim().to_string()
    } else {
        "미디어".to_string()
    };

    Ok(Some(SmtcToggleOutcome {
        label,
        now_playing: !cand.is_playing,
    }))
}

#[cfg(windows)]
fn send_media_vk(vk: VIRTUAL_KEY, label: &str) -> Result<(), String> {
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: Default::default(),
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
    ];

    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent != inputs.len() as u32 {
        return Err(format!("{} 키 전송에 실패했습니다.", label));
    }
    Ok(())
}

#[cfg(windows)]
pub fn toggle_media_play_pause() -> Result<(), String> {
    send_media_vk(VK_MEDIA_PLAY_PAUSE, "미디어 재생/일시정지")
}

#[cfg(windows)]
pub fn media_next_track() -> Result<(), String> {
    send_media_vk(VK_MEDIA_NEXT_TRACK, "다음 트랙")
}

#[cfg(windows)]
pub fn media_prev_track() -> Result<(), String> {
    send_media_vk(VK_MEDIA_PREV_TRACK, "이전 트랙")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_browsers() -> Vec<String> {
        vec!["chrome.exe".to_string(), "msedge.exe".to_string()]
    }

    #[test]
    fn test_matches_smtc_browser_handles_aliases() {
        assert!(matches_smtc_browser("msedge.exe", "edge"));
        assert!(matches_smtc_browser("MSEdge", "edge"));
        assert!(matches_smtc_browser("chrome.exe", "Chrome"));
        assert!(!matches_smtc_browser("Spotify.exe", "chrome"));
    }

    #[test]
    fn test_select_smtc_prefers_browser_and_playing_for_site_filter() {
        let candidates = vec![
            SmtcSessionCandidate {
                app_id: "Spotify.exe".to_string(),
                title: "Some Song".to_string(),
                artist: "Artist".to_string(),
                is_playing: true,
            },
            SmtcSessionCandidate {
                app_id: "chrome.exe".to_string(),
                title: "Lo-fi Beats".to_string(),
                artist: "ChilledCow".to_string(),
                is_playing: false,
            },
            SmtcSessionCandidate {
                app_id: "msedge.exe".to_string(),
                title: "Live Stream".to_string(),
                artist: "Streamer".to_string(),
                is_playing: true,
            },
        ];

        // Site filter ignores Spotify and picks the currently playing browser session (index 2)
        assert_eq!(
            select_smtc_session_index(
                &candidates,
                None,
                Some("youtube.com"),
                &default_browsers()
            ),
            Some(2)
        );

        // Explicit browser filter picks chrome (index 1)
        assert_eq!(
            select_smtc_session_index(
                &candidates,
                Some("chrome"),
                Some("youtube.com"),
                &default_browsers()
            ),
            Some(1)
        );
    }

    #[test]
    fn test_select_smtc_prefers_keyword_match_over_other_browser_tabs() {
        let candidates = vec![
            SmtcSessionCandidate {
                app_id: "chrome.exe".to_string(),
                title: "Random Podcast".to_string(),
                artist: "Host".to_string(),
                is_playing: true,
            },
            SmtcSessionCandidate {
                app_id: "msedge.exe".to_string(),
                title: "치지직 생방송".to_string(),
                artist: "스트리머".to_string(),
                is_playing: false,
            },
        ];

        assert_eq!(
            select_smtc_session_index(
                &candidates,
                None,
                Some("chzzk.naver.com"),
                &default_browsers()
            ),
            Some(1)
        );
    }
}
