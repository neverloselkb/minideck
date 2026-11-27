#[cfg(windows)]
use std::thread;
#[cfg(windows)]
use std::time::Duration;
#[cfg(windows)]
use windows::Win32::{
    Foundation::{GlobalFree, HANDLE},
    System::{
        DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
        Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
    },
    UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    },
};

pub fn parse_vk_token(token: &str) -> Option<u16> {
    let t = token.trim().to_ascii_uppercase();
    if t.len() == 1 {
        let b = t.as_bytes()[0];
        if b.is_ascii_uppercase() || b.is_ascii_digit() {
            return Some(b as u16);
        }
    }
    match t.as_str() {
        "CTRL" | "CONTROL" => Some(0x11),  // VK_CONTROL
        "SHIFT" => Some(0x10),             // VK_SHIFT
        "ALT" | "MENU" => Some(0x12),      // VK_MENU
        "WIN" | "SUPER" | "LWIN" => Some(0x5B), // VK_LWIN
        "SPACE" => Some(0x20),
        "ENTER" | "RETURN" => Some(0x0D),
        "TAB" => Some(0x09),
        "ESC" | "ESCAPE" => Some(0x1B),
        "BACKSPACE" | "BS" => Some(0x08),
        "DELETE" | "DEL" => Some(0x2E),
        "INSERT" | "INS" => Some(0x2D),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" | "PGUP" => Some(0x21),
        "PAGEDOWN" | "PGDN" => Some(0x22),
        "UP" | "ARROWUP" => Some(0x26),
        "DOWN" | "ARROWDOWN" => Some(0x28),
        "LEFT" | "ARROWLEFT" => Some(0x25),
        "RIGHT" | "ARROWRIGHT" => Some(0x27),
        "PRINTSCREEN" | "PRTSC" => Some(0x2C),
        "F1" => Some(0x70),
        "F2" => Some(0x71),
        "F3" => Some(0x72),
        "F4" => Some(0x73),
        "F5" => Some(0x74),
        "F6" => Some(0x75),
        "F7" => Some(0x76),
        "F8" => Some(0x77),
        "F9" => Some(0x78),
        "F10" => Some(0x79),
        "F11" => Some(0x7A),
        "F12" => Some(0x7B),
        "F13" => Some(0x7C),
        "F14" => Some(0x7D),
        "F15" => Some(0x7E),
        "F16" => Some(0x7F),
        "F17" => Some(0x80),
        "F18" => Some(0x81),
        "F19" => Some(0x82),
        "F20" => Some(0x83),
        "F21" => Some(0x84),
        "F22" => Some(0x85),
        "F23" => Some(0x86),
        "F24" => Some(0x87),
        "MINUS" | "-" => Some(0xBD),
        "EQUAL" | "=" => Some(0xBB),
        "COMMA" | "," => Some(0xBC),
        "PERIOD" | "." => Some(0xBE),
        "SLASH" | "/" => Some(0xBF),
        "SEMICOLON" | ";" => Some(0xBA),
        "BACKQUOTE" | "`" => Some(0xC0),
        "BRACKETLEFT" | "[" => Some(0xDB),
        "BACKSLASH" | "\\" => Some(0xDC),
        "BRACKETRIGHT" | "]" => Some(0xDD),
        "QUOTE" | "'" => Some(0xDE),
        _ => None,
    }
}

pub fn parse_hotkey_combo(combo: &str) -> Result<Vec<u16>, String> {
    let trimmed = combo.trim();
    if trimmed.is_empty() {
        return Err("전송할 단축키가 비어 있습니다.".to_string());
    }
    let mut vks = Vec::new();
    for part in trimmed.split('+') {
        let vk = parse_vk_token(part)
            .ok_or_else(|| format!("지원하지 않는 키 이름입니다: '{}'", part.trim()))?;
        vks.push(vk);
    }
    if vks.is_empty() {
        return Err("전송할 단축키가 비어 있습니다.".to_string());
    }
    Ok(vks)
}

#[cfg(windows)]
fn make_key_input(vk: u16, key_up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: 0,
                dwFlags: if key_up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

#[cfg(windows)]
pub fn send_hotkey(combo: &str) -> Result<(), String> {
    let vks = parse_hotkey_combo(combo)?;
    let mut inputs = Vec::with_capacity(vks.len() * 2);
    for &vk in &vks {
        inputs.push(make_key_input(vk, false));
    }
    for &vk in vks.iter().rev() {
        inputs.push(make_key_input(vk, true));
    }
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent != inputs.len() as u32 {
        return Err(format!("단축키 전송 실패: {}", combo));
    }
    Ok(())
}

#[cfg(windows)]
fn set_clipboard_text(text: &str) -> Result<(), String> {
    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * std::mem::size_of::<u16>();

    unsafe {
        OpenClipboard(None).map_err(|e| format!("클립보드 열기 실패: {}", e))?;
        let _ = EmptyClipboard();
        let hmem = match GlobalAlloc(GMEM_MOVEABLE, byte_len) {
            Ok(h) => h,
            Err(e) => {
                let _ = CloseClipboard();
                return Err(format!("클립보드 메모리 할당 실패: {}", e));
            }
        };
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = GlobalFree(hmem);
            let _ = CloseClipboard();
            return Err("클립보드 메모리 잠금 실패".to_string());
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);
        if SetClipboardData(CF_UNICODETEXT, HANDLE(hmem.0)).is_err() {
            let _ = GlobalFree(hmem);
            let _ = CloseClipboard();
            return Err("클립보드 데이터 설정 실패".to_string());
        }
        let _ = CloseClipboard();
    }
    Ok(())
}

#[cfg(windows)]
pub fn paste_text(text: &str, press_enter: bool) -> Result<(), String> {
    if text.is_empty() {
        return Err("입력할 텍스트가 비어 있습니다.".to_string());
    }
    set_clipboard_text(text)?;
    thread::sleep(Duration::from_millis(25));
    send_hotkey("Ctrl+V")?;
    if press_enter {
        thread::sleep(Duration::from_millis(25));
        send_hotkey("Enter")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_hotkey_combo_parses_modifiers_and_keys() {
        assert_eq!(parse_hotkey_combo("Ctrl+Shift+M").unwrap(), vec![0x11, 0x10, 0x4D]);
        assert_eq!(parse_hotkey_combo("Win+D").unwrap(), vec![0x5B, 0x44]);
        assert_eq!(parse_hotkey_combo("Alt+F9").unwrap(), vec![0x12, 0x78]);
        assert!(parse_hotkey_combo("").is_err());
        assert!(parse_hotkey_combo("Ctrl+UnknownKey").is_err());
    }
}
