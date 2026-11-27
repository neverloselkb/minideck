#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK,
};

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
