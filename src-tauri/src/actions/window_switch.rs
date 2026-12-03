use serde::{Deserialize, Serialize};
use std::path::Path;

#[cfg(windows)]
use windows::{
    core::PWSTR,
    Win32::{
        Foundation::{BOOL, CloseHandle, HWND, LPARAM, RECT},
        Graphics::Gdi::{
            EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO,
            MONITOR_DEFAULTTONEAREST,
        },
        System::Threading::{
            AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
            PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{
            BringWindowToTop, EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW,
            GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
            IsIconic, IsWindowVisible, IsZoomed, SetForegroundWindow, SetWindowPos, ShowWindow,
            GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
            SWP_NOZORDER, SW_MAXIMIZE, SW_RESTORE, SW_SHOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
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
    if title.trim().is_empty() {
        return BOOL(1);
    }

    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid == std::process::id() {
        return BOOL(1);
    }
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZOrderCandidate {
    pub hwnd: isize,
    pub is_topmost: bool,
    pub is_own_process: bool,
    pub is_shell: bool,
}

pub fn pick_last_focused_window(candidates: &[ZOrderCandidate]) -> Option<isize> {
    let valid = |c: &&ZOrderCandidate| !c.is_own_process && !c.is_shell;
    candidates
        .iter()
        .find(|c| valid(c) && !c.is_topmost)
        .or_else(|| candidates.iter().find(|c| valid(c)))
        .map(|c| c.hwnd)
}

#[cfg(windows)]
fn is_shell_class(class_name: &str) -> bool {
    matches!(
        class_name,
        "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Progman"
            | "WorkerW"
            | "Windows.UI.Core.CoreWindow"
            | "NotifyIconOverflowWindow"
    )
}

#[cfg(windows)]
fn window_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

#[cfg(windows)]
fn is_own_process_window(hwnd: HWND) -> bool {
    let mut pid: u32 = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
    }
    pid == std::process::id()
}

#[cfg(windows)]
unsafe extern "system" fn enum_zorder_candidates_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return BOOL(1);
    }
    if GetWindowTextLengthW(hwnd) <= 0 {
        return BOOL(1);
    }
    let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
    if (ex_style & (WS_EX_TOOLWINDOW.0 as isize)) != 0 {
        return BOOL(1);
    }
    let class_name = window_class_name(hwnd);
    let is_topmost = (ex_style & (WS_EX_TOPMOST.0 as isize)) != 0;
    let list = &mut *(lparam.0 as *mut Vec<ZOrderCandidate>);
    list.push(ZOrderCandidate {
        hwnd: hwnd.0 as isize,
        is_topmost,
        is_own_process: is_own_process_window(hwnd),
        is_shell: is_shell_class(&class_name),
    });
    BOOL(1)
}

#[cfg(windows)]
fn resolve_last_focused_external_window() -> Result<HWND, String> {
    unsafe {
        let fg = GetForegroundWindow();
        if !fg.0.is_null()
            && IsWindowVisible(fg).as_bool()
            && !IsIconic(fg).as_bool()
            && !is_own_process_window(fg)
            && !is_shell_class(&window_class_name(fg))
            && GetWindowTextLengthW(fg) > 0
        {
            return Ok(fg);
        }

        let mut candidates: Vec<ZOrderCandidate> = Vec::new();
        let _ = EnumWindows(
            Some(enum_zorder_candidates_proc),
            LPARAM(&mut candidates as *mut Vec<ZOrderCandidate> as isize),
        );
        pick_last_focused_window(&candidates)
            .map(|raw| HWND(raw as *mut _))
            .ok_or_else(|| "이동하거나 제어할 수 있는 최근 창을 찾지 못했습니다.".to_string())
    }
}

#[cfg(windows)]
pub fn toggle_pin_active_window() -> Result<bool, String> {
    unsafe {
        let hwnd = resolve_last_focused_external_window()?;
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let is_topmost = (ex_style & (WS_EX_TOPMOST.0 as isize)) != 0;
        let next_topmost = !is_topmost;
        let insert_after = if next_topmost {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        SetWindowPos(
            hwnd,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )
        .map_err(|e| format!("창 고정 토글 실패: {}", e))?;
        Ok(next_topmost)
    }
}

#[cfg(windows)]
unsafe extern "system" fn enum_monitors_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<(HMONITOR, RECT)>);
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(hmon, &mut info).as_bool() {
        list.push((hmon, info.rcWork));
    }
    BOOL(1)
}

#[cfg(windows)]
pub fn move_active_window_next_monitor() -> Result<(), String> {
    unsafe {
        let hwnd = resolve_last_focused_external_window()?;
        let mut monitors: Vec<(HMONITOR, RECT)> = Vec::new();
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enum_monitors_proc),
            LPARAM(&mut monitors as *mut Vec<(HMONITOR, RECT)> as isize),
        );
        if monitors.len() < 2 {
            return Err("연결된 모니터가 1대뿐입니다.".to_string());
        }

        let current_mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let cur_idx = monitors
            .iter()
            .position(|(m, _)| *m == current_mon)
            .unwrap_or(0);
        let (_, cur_work) = monitors[cur_idx];
        let (_, next_work) = monitors[(cur_idx + 1) % monitors.len()];

        let was_maximized = IsZoomed(hwnd).as_bool();
        if was_maximized {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }

        let mut win_rect = RECT::default();
        GetWindowRect(hwnd, &mut win_rect)
            .map_err(|e| format!("창 위치 조회 실패: {}", e))?;
        let win_w = (win_rect.right - win_rect.left).max(200);
        let win_h = (win_rect.bottom - win_rect.top).max(150);
        let rel_x = (win_rect.left - cur_work.left).max(0);
        let rel_y = (win_rect.top - cur_work.top).max(0);

        let next_w = (next_work.right - next_work.left).max(200);
        let next_h = (next_work.bottom - next_work.top).max(150);
        let target_w = win_w.min(next_w);
        let target_h = win_h.min(next_h);
        let target_x = next_work.left + rel_x.min((next_w - target_w).max(0));
        let target_y = next_work.top + rel_y.min((next_h - target_h).max(0));

        SetWindowPos(
            hwnd,
            None,
            target_x,
            target_y,
            target_w,
            target_h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .map_err(|e| format!("창 이동 실패: {}", e))?;

        if was_maximized {
            let _ = ShowWindow(hwnd, SW_MAXIMIZE);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pick_last_focused_window_prefers_non_topmost_and_skips_self_and_shell() {
        let candidates = vec![
            ZOrderCandidate {
                hwnd: 1,
                is_topmost: true,
                is_own_process: true,
                is_shell: false,
            },
            ZOrderCandidate {
                hwnd: 2,
                is_topmost: true,
                is_own_process: false,
                is_shell: true,
            },
            ZOrderCandidate {
                hwnd: 3,
                is_topmost: true,
                is_own_process: false,
                is_shell: false,
            },
            ZOrderCandidate {
                hwnd: 4,
                is_topmost: false,
                is_own_process: false,
                is_shell: false,
            },
        ];
        assert_eq!(pick_last_focused_window(&candidates), Some(4));
        assert_eq!(pick_last_focused_window(&candidates[..3]), Some(3));
        assert_eq!(pick_last_focused_window(&candidates[..2]), None);
    }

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
