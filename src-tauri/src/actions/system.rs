use crate::actions::launcher;
use crate::actions::window_switch;
use crate::browser_bridge;
use crate::config::{CommandShell, SystemPowerAction};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
use std::process::Command;
#[cfg(windows)]
use windows::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, WPARAM},
    System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE},
    UI::WindowsAndMessaging::{
        GetWindowThreadProcessId, PostMessageW, SendMessageW, HWND_BROADCAST, WM_CLOSE,
        WM_SYSCOMMAND,
    },
};

pub fn resolve_browser_executable(browser: Option<&str>) -> Option<&'static str> {
    let raw = browser.map(str::trim).filter(|s| !s.is_empty())?;
    match browser_bridge::normalize_browser_name(raw).as_str() {
        "chrome" => Some("chrome.exe"),
        "edge" => Some("msedge.exe"),
        "whale" => Some("whale.exe"),
        "brave" => Some("brave.exe"),
        "opera" => Some("opera.exe"),
        "firefox" => Some("firefox.exe"),
        _ => None,
    }
}

pub fn normalize_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("열 URL이 비어 있습니다.".to_string());
    }
    if trimmed.contains("://") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("https://{}", trimmed))
    }
}

#[cfg(windows)]
pub fn open_url(url: &str, browser: Option<&str>) -> Result<String, String> {
    let full = normalize_url(url)?;
    if let Some(exe) = resolve_browser_executable(browser) {
        launcher::launch_target(exe, Some(&full))?;
    } else {
        launcher::launch_target(&full, None)?;
    }
    Ok(full)
}

#[cfg(windows)]
pub fn close_app(process_name: &str, force: bool) -> Result<usize, String> {
    let target = process_name.trim().to_ascii_lowercase();
    if target.is_empty() {
        return Err("종료할 프로세스 이름이 비어 있습니다.".to_string());
    }

    let windows = window_switch::list_running_windows();
    let matched: Vec<_> = windows
        .into_iter()
        .filter(|w| w.process_name.to_ascii_lowercase() == target)
        .collect();

    if matched.is_empty() {
        if force {
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            let status = Command::new("taskkill")
                .args(["/F", "/IM", process_name.trim()])
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| format!("프로세스 강제 종료 실패: {}", e))?;
            if status.success() {
                return Ok(1);
            }
        }
        return Err(format!("실행 중인 '{}' 창을 찾지 못했습니다.", process_name.trim()));
    }

    let mut closed = 0usize;
    for win in matched {
        let hwnd = HWND(win.hwnd as *mut _);
        if force {
            unsafe {
                let mut pid: u32 = 0;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                if pid != 0 {
                    if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                        if TerminateProcess(handle, 1).is_ok() {
                            closed += 1;
                        }
                        let _ = CloseHandle(handle);
                    }
                }
            }
        } else {
            unsafe {
                if PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok() {
                    closed += 1;
                }
            }
        }
    }
    Ok(closed)
}

#[cfg(windows)]
pub fn run_command(command: &str, shell: CommandShell) -> Result<(), String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return Err("실행할 명령어가 비어 있습니다.".to_string());
    }
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let mut cmd = match shell {
        CommandShell::Cmd => {
            let mut c = Command::new("cmd");
            c.args(["/C", trimmed]);
            c
        }
        CommandShell::PowerShell => {
            let mut c = Command::new("powershell");
            c.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", trimmed]);
            c
        }
    };
    cmd.creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("명령어 실행 실패: {}", e))?;
    Ok(())
}

#[cfg(windows)]
pub fn execute_system_power(action: SystemPowerAction) -> Result<String, String> {
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    match action {
        SystemPowerAction::Lock => {
            Command::new("rundll32.exe")
                .args(["user32.dll,LockWorkStation"])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("PC 잠금 실패: {}", e))?;
            Ok("PC 잠금".to_string())
        }
        SystemPowerAction::MonitorOff => {
            const SC_MONITORPOWER: usize = 0xF170;
            unsafe {
                let _ = SendMessageW(
                    HWND_BROADCAST,
                    WM_SYSCOMMAND,
                    WPARAM(SC_MONITORPOWER),
                    LPARAM(2),
                );
            }
            Ok("모니터 절전 모드".to_string())
        }
        SystemPowerAction::Sleep => {
            Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Application]::SetSuspendState('Suspend', $false, $false)",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
                .map_err(|e| format!("절전 모드 전환 실패: {}", e))?;
            Ok("PC 절전 모드".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_url_adds_https_when_missing() {
        assert_eq!(normalize_url("chzzk.naver.com").unwrap(), "https://chzzk.naver.com");
        assert_eq!(normalize_url("https://youtube.com").unwrap(), "https://youtube.com");
        assert!(normalize_url("   ").is_err());
    }

    #[test]
    fn test_resolve_browser_executable_maps_aliases() {
        assert_eq!(resolve_browser_executable(Some("chrome")), Some("chrome.exe"));
        assert_eq!(resolve_browser_executable(Some("edge")), Some("msedge.exe"));
        assert_eq!(resolve_browser_executable(Some("whale")), Some("whale.exe"));
        assert_eq!(resolve_browser_executable(None), None);
    }
}
