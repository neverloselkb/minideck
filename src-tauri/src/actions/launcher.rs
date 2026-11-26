#[cfg(windows)]
use std::ffi::OsStr;
#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
#[cfg(windows)]
use windows::{
    core::PCWSTR,
    Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
pub fn launch_target(target: &str, args: Option<&str>) -> Result<(), String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("실행할 경로 또는 URL이 비어 있습니다.".to_string());
    }

    let verb = to_wide("open");
    let file = to_wide(trimmed);
    let params = args
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(to_wide);
    let params_ptr = params
        .as_ref()
        .map(|v| PCWSTR(v.as_ptr()))
        .unwrap_or(PCWSTR::null());

    let res = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            params_ptr,
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };

    if (res.0 as isize) <= 32 {
        return Err(format!(
            "프로그램 실행 실패 (코드 {}): {}",
            res.0 as isize, trimmed
        ));
    }
    Ok(())
}
