use serde::{Deserialize, Serialize};
use std::path::Path;

#[cfg(windows)]
use windows::{
    core::PWSTR,
    Win32::{
        Foundation::{BOOL, CloseHandle, HWND, LPARAM},
        System::Threading::{
            AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
            PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{
            BringWindowToTop, EnumWindows, GetForegroundWindow, GetWindowTextLengthW,
            GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
            SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
        },
    },
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningWindow {
    pub hwnd: isize,
    pub title: String,
    pub process_name: String,
}

pub fn find_matching_window<'a>(
    windows: &'a [RunningWindow],
    process_name: Option<&str>,
    title_contains: Option<&str>,
) -> Option<&'a RunningWindow> {
    let proc_filter = process_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase());
    let title_filter = title_contains
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase());

    if proc_filter.is_none() && title_filter.is_none() {
        return None;
    }

    windows.iter().find(|w| {
        let proc_ok = match &proc_filter {
            Some(p) => w.process_name.to_ascii_lowercase() == *p,
            None => true,
        };
        let title_ok = match &title_filter {
            Some(t) => w.title.to_lowercase().contains(t),
            None => true,
        };
        proc_ok && title_ok
    })
}

#[cfg(windows)]
fn process_name_for_pid(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || size == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        Path::new(&full)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
    }
}

#[cfg(windows)]
unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !IsWindowVisible(hwnd).as_bool() {
        return BOOL(1);
    }
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return BOOL(1);
    }
    let mut title_buf = vec![0u16; (len as usize) + 1];
    let copied = GetWindowTextW(hwnd, &mut title_buf);
    if copied <= 0 {
        return BOOL(1);
    }
    let title = String::from_utf16_lossy(&title_buf[..copied as usize]);
    if title.trim().is_empty() || title == "MiniDeck" || title == "MiniDeck Command Palette" {
        return BOOL(1);
    }

    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    let process_name = process_name_for_pid(pid).unwrap_or_default();
    if process_name.is_empty() {
        return BOOL(1);
    }

    let list = &mut *(lparam.0 as *mut Vec<RunningWindow>);
    list.push(RunningWindow {
        hwnd: hwnd.0 as isize,
        title,
        process_name,
    });
    BOOL(1)
}

#[cfg(windows)]
pub fn list_running_windows() -> Vec<RunningWindow> {
    let mut results: Vec<RunningWindow> = Vec::new();
    unsafe {
        let _ = EnumWindows(
            Some(enum_windows_proc),
            LPARAM(&mut results as *mut Vec<RunningWindow> as isize),
        );
    }
    results
}

#[cfg(windows)]
pub fn focus_hwnd(hwnd_raw: isize) -> Result<(), String> {
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }

        let fg = GetForegroundWindow();
        let fg_thread = if !fg.0.is_null() {
            GetWindowThreadProcessId(fg, None)
        } else {
            0
        };
        let cur_thread = GetCurrentThreadId();
        let attached = if fg_thread != 0 && fg_thread != cur_thread {
            AttachThreadInput(cur_thread, fg_thread, true).as_bool()
        } else {
            false
        };

        let _ = BringWindowToTop(hwnd);
        let ok = SetForegroundWindow(hwnd).as_bool();

        if attached {
            let _ = AttachThreadInput(cur_thread, fg_thread, false);
        }

        if ok {
            Ok(())
        } else {
            Err("대상 창을 전면으로 전환하지 못했습니다.".to_string())
        }
    }
}

#[cfg(windows)]
pub fn switch_to_window(
    process_name: Option<&str>,
    title_contains: Option<&str>,
) -> Result<String, String> {
    let windows = list_running_windows();
    let Some(found) = find_matching_window(&windows, process_name, title_contains) else {
        return Err("일치하는 실행 중인 창을 찾지 못했습니다.".to_string());
    };
    focus_hwnd(found.hwnd)?;
    Ok(found.title.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_match_window_by_process_and_title_case_insensitive() {
        let windows = vec![
            RunningWindow {
                hwnd: 101,
                title: "Discord - 일반".to_string(),
                process_name: "Discord.exe".to_string(),
            },
            RunningWindow {
                hwnd: 202,
                title: "치지직 - 생방송 - Chrome".to_string(),
                process_name: "chrome.exe".to_string(),
            },
        ];

        let by_proc = find_matching_window(&windows, Some("discord.exe"), None);
        assert_eq!(by_proc.map(|w| w.hwnd), Some(101));

        let by_title = find_matching_window(&windows, None, Some("치지직"));
        assert_eq!(by_title.map(|w| w.hwnd), Some(202));

        let by_both = find_matching_window(&windows, Some("CHROME.EXE"), Some("생방송"));
        assert_eq!(by_both.map(|w| w.hwnd), Some(202));

        let missing = find_matching_window(&windows, Some("steam.exe"), None);
        assert!(missing.is_none());
    }
}
