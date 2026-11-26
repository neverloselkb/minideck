use crate::config::ScreenshotTarget;
use std::path::{Path, PathBuf};

#[cfg(windows)]
use std::ffi::OsStr;
#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
#[cfg(windows)]
use windows::{
    core::PCWSTR,
    Win32::{
        Foundation::{HANDLE, HGLOBAL},
        Graphics::Gdi::{
            BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
            GetDIBits, GetMonitorInfoW, MonitorFromWindow, ReleaseDC, SelectObject, BITMAPINFO,
            BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
            SRCCOPY,
        },
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
            Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
        },
        UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                GetForegroundWindow, GetSystemMetrics, SM_CXSCREEN, SM_CXVIRTUALSCREEN,
                SM_CYSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
                SW_SHOWNORMAL,
            },
        },
    },
};

pub fn ensure_dir(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("스크린샷 폴더 생성 실패 ({}): {}", dir.display(), e))
}

pub fn format_screenshot_filename(now: chrono::DateTime<chrono::Local>) -> String {
    format!("MiniDeck_{}.png", now.format("%Y%m%d_%H%M%S"))
}

#[cfg(windows)]
fn capture_rect(target: ScreenshotTarget) -> (i32, i32, i32, i32) {
    unsafe {
        match target {
            ScreenshotTarget::Primary => (
                0,
                0,
                GetSystemMetrics(SM_CXSCREEN),
                GetSystemMetrics(SM_CYSCREEN),
            ),
            ScreenshotTarget::All => (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            ),
            ScreenshotTarget::Active => {
                let fg = GetForegroundWindow();
                let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTOPRIMARY);
                let mut info = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(monitor, &mut info).as_bool() {
                    let r = info.rcMonitor;
                    (r.left, r.top, r.right - r.left, r.bottom - r.top)
                } else {
                    (
                        0,
                        0,
                        GetSystemMetrics(SM_CXSCREEN),
                        GetSystemMetrics(SM_CYSCREEN),
                    )
                }
            }
        }
    }
}

#[cfg(windows)]
fn copy_bgra_to_clipboard(bgra_bottom_up: &[u8], width: i32, height: i32) {
    const CF_DIB: u32 = 8;
    let header = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        biHeight: height,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: bgra_bottom_up.len() as u32,
        ..Default::default()
    };

    let header_size = std::mem::size_of::<BITMAPINFOHEADER>();
    let total_size = header_size + bgra_bottom_up.len();

    unsafe {
        if OpenClipboard(None).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, total_size) {
            let ptr = GlobalLock(hmem) as *mut u8;
            if !ptr.is_null() {
                std::ptr::copy_nonoverlapping(
                    (&header as *const BITMAPINFOHEADER) as *const u8,
                    ptr,
                    header_size,
                );
                std::ptr::copy_nonoverlapping(
                    bgra_bottom_up.as_ptr(),
                    ptr.add(header_size),
                    bgra_bottom_up.len(),
                );
                let _ = GlobalUnlock(hmem);
                let _ = SetClipboardData(CF_DIB, HANDLE(hmem.0));
            } else {
                let _ = HGLOBAL(hmem.0);
            }
        }
        let _ = CloseClipboard();
    }
}

#[cfg(windows)]
pub fn capture_screenshot(
    dir: &str,
    target: ScreenshotTarget,
    copy_clipboard: bool,
) -> Result<PathBuf, String> {
    let dir_path = Path::new(dir.trim());
    if dir.trim().is_empty() {
        return Err("스크린샷 저장 경로가 비어 있습니다.".to_string());
    }
    ensure_dir(dir_path)?;

    let (x, y, width, height) = capture_rect(target);
    if width <= 0 || height <= 0 {
        return Err("캡처할 화면 영역 크기가 올바르지 않습니다.".to_string());
    }

    let mut bgra = vec![0u8; (width as usize) * (height as usize) * 4];
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.is_invalid() {
            return Err("화면 DC 획득 실패".to_string());
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bitmap = CreateCompatibleBitmap(screen_dc, width, height);
        let old_obj = SelectObject(mem_dc, bitmap);

        let blt_res = BitBlt(mem_dc, 0, 0, width, height, screen_dc, x, y, SRCCOPY);
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top-down DIB for PNG
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let lines = if blt_res.is_ok() {
            GetDIBits(
                mem_dc,
                bitmap,
                0,
                height as u32,
                Some(bgra.as_mut_ptr() as *mut _),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(bitmap);
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);

        if blt_res.is_err() || lines == 0 {
            return Err("화면 픽셀 캡처에 실패했습니다.".to_string());
        }
    }

    if copy_clipboard {
        let row_bytes = (width as usize) * 4;
        let mut bottom_up = vec![0u8; bgra.len()];
        for row in 0..(height as usize) {
            let src = &bgra[row * row_bytes..(row + 1) * row_bytes];
            let dst_row = (height as usize) - 1 - row;
            bottom_up[dst_row * row_bytes..(dst_row + 1) * row_bytes].copy_from_slice(src);
        }
        copy_bgra_to_clipboard(&bottom_up, width, height);
    }

    let mut rgba = Vec::with_capacity(bgra.len());
    for chunk in bgra.chunks_exact(4) {
        rgba.push(chunk[2]); // R
        rgba.push(chunk[1]); // G
        rgba.push(chunk[0]); // B
        rgba.push(255); // A
    }

    let img = image::RgbaImage::from_raw(width as u32, height as u32, rgba)
        .ok_or_else(|| "이미지 버퍼 변환 실패".to_string())?;
    let file_path = dir_path.join(format_screenshot_filename(chrono::Local::now()));
    img.save(&file_path)
        .map_err(|e| format!("스크린샷 저장 실패: {}", e))?;

    Ok(file_path)
}

#[cfg(windows)]
pub fn open_folder(dir: &str) -> Result<(), String> {
    let trimmed = dir.trim();
    if trimmed.is_empty() {
        return Err("열 폴더 경로가 비어 있습니다.".to_string());
    }
    ensure_dir(Path::new(trimmed))?;

    let verb: Vec<u16> = OsStr::new("open")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let path_w: Vec<u16> = OsStr::new(trimmed)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let res = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        return Err(format!("폴더 열기 실패: {}", trimmed));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::fs;

    #[test]
    fn test_ensure_screenshot_dir_creates_missing_folders() {
        let base = std::env::temp_dir().join(format!(
            "minideck_ss_test_{}",
            std::process::id()
        ));
        let nested = base.join("a").join("b");
        let _ = fs::remove_dir_all(&base);
        assert!(!nested.exists());
        ensure_dir(&nested).expect("ensure_dir should create missing directories");
        assert!(nested.is_dir());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn test_format_screenshot_filename() {
        let dt = chrono::Local
            .with_ymd_and_hms(2026, 11, 26, 21, 5, 9)
            .single()
            .unwrap();
        assert_eq!(format_screenshot_filename(dt), "MiniDeck_20261126_210509.png");
    }
}
