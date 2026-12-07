#[cfg(windows)]
use windows::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_TOP,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
        SW_SHOWNA, WS_EX_NOACTIVATE,
    },
};

pub fn is_valid_saved_position(x: i32, y: i32) -> bool {
    x > -30000 && y > -30000
}

pub fn is_position_on_any_monitor(x: i32, y: i32, monitors: &[(i32, i32, u32, u32)]) -> bool {
    if !is_valid_saved_position(x, y) {
        return false;
    }
    monitors.iter().any(|&(mx, my, mw, mh)| {
        let right = mx.saturating_add(mw as i32);
        let bottom = my.saturating_add(mh as i32);
        x >= mx && x < right && y >= my && y < bottom
    })
}

#[cfg(windows)]
pub fn set_no_activate(window: &tauri::WebviewWindow, enable: bool) -> Result<(), String> {
    // Keep tao's internal WindowFlags::FOCUSABLE synchronized so set_always_on_top/hide
    // do not overwrite GWL_EXSTYLE and strip WS_EX_NOACTIVATE.
    let _ = window.set_focusable(!enable);

    let raw = window
        .hwnd()
        .map_err(|e| format!("창 핸들 조회 실패: {}", e))?;
    let hwnd = HWND(raw.0);

    unsafe {
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let flag = WS_EX_NOACTIVATE.0 as isize;
        let next_style = if enable {
            ex_style | flag
        } else {
            ex_style & !flag
        };
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next_style);
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
    Ok(())
}

#[cfg(windows)]
pub fn bring_to_front_no_activate(window: &tauri::WebviewWindow) -> Result<(), String> {
    let raw = window
        .hwnd()
        .map_err(|e| format!("창 핸들 조회 실패: {}", e))?;
    let hwnd = HWND(raw.0);
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNA);
        let _ = SetWindowPos(
            hwnd,
            HWND_TOP,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
    Ok(())
}

#[cfg(windows)]
pub fn show_no_activate(window: &tauri::WebviewWindow) -> Result<(), String> {
    set_no_activate(window, true)?;
    if window.is_minimized().unwrap_or(false) {
        let _ = window.unminimize();
    }
    let _ = window.show();
    bring_to_front_no_activate(window)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_saved_position_rejects_minimized_sentinel() {
        assert!(!is_valid_saved_position(-32000, -32000));
        assert!(!is_valid_saved_position(-30001, 100));
        assert!(is_valid_saved_position(100, 200));
        assert!(is_valid_saved_position(-1920, 100)); // left secondary monitor
    }

    #[test]
    fn test_is_position_on_any_monitor_checks_bounds() {
        let monitors = vec![(0, 0, 1920, 1080), (1920, 0, 1920, 1080)];
        assert!(is_position_on_any_monitor(100, 100, &monitors));
        assert!(is_position_on_any_monitor(2100, 300, &monitors));
        assert!(!is_position_on_any_monitor(4000, 100, &monitors));
        assert!(!is_position_on_any_monitor(-32000, -32000, &monitors));
    }
}
