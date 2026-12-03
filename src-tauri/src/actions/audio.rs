use crate::config::AudioDeviceKind;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[cfg(windows)]
use std::ffi::OsStr;
#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
#[cfg(windows)]
use windows::{
    core::{Interface, GUID, HRESULT, PCWSTR, PWSTR},
    Win32::{
        Devices::FunctionDiscovery::PKEY_Device_FriendlyName,
        Foundation::{CloseHandle, RPC_E_CHANGED_MODE},
        Media::Audio::{
            eCapture, eCommunications, eConsole, eMultimedia, eRender, AudioSessionStateExpired,
            Endpoints::IAudioEndpointVolume, IAudioSessionControl2, IAudioSessionManager2,
            IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
            DEVICE_STATE_ACTIVE, ERole,
        },
        System::{
            Com::{
                CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
                StructuredStorage::PropVariantToStringAlloc, CLSCTX_ALL, COINIT_MULTITHREADED,
                STGM_READ,
            },
            Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
                PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
    },
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioStatus {
    pub master_volume_percent: u8,
    pub master_muted: bool,
    pub browser_muted: Option<bool>,
    pub active_browser_sessions: usize,
    pub mic_muted: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserMuteOutcome {
    pub muted: bool,
    pub affected_sessions: usize,
}

pub fn decide_next_mute_state(session_mutes: &[bool]) -> Option<bool> {
    if session_mutes.is_empty() {
        return None;
    }
    let any_unmuted = session_mutes.iter().any(|&muted| !muted);
    Some(any_unmuted)
}

pub fn clamp_volume_percent(current: u8, delta: i8) -> u8 {
    let next = (current as i16) + (delta as i16);
    next.clamp(0, 100) as u8
}

pub fn extract_exe_from_session_id(session_id: &str) -> Option<String> {
    let lower = session_id.to_ascii_lowercase();
    let exe_end = lower.find(".exe")? + 4;
    let prefix = &session_id[..exe_end];
    let start = prefix.rfind(['\\', '/', '|']).map(|i| i + 1).unwrap_or(0);
    let name = prefix[start..].trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

pub fn matches_browser_process(process_name: &str, browser_processes: &[String]) -> bool {
    let target = process_name.trim().to_ascii_lowercase();
    let target_stem = target.strip_suffix(".exe").unwrap_or(&target);
    browser_processes.iter().any(|p| {
        let cand = p.trim().to_ascii_lowercase();
        let cand_stem = cand.strip_suffix(".exe").unwrap_or(&cand);
        cand == target || (!cand_stem.is_empty() && cand_stem == target_stem)
    })
}

#[cfg(windows)]
struct ComGuard {
    should_uninit: bool,
}

#[cfg(windows)]
impl ComGuard {
    fn init() -> Result<Self, String> {
        unsafe {
            let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            if hr.is_ok() {
                Ok(Self {
                    should_uninit: true,
                })
            } else if hr == RPC_E_CHANGED_MODE {
                Ok(Self {
                    should_uninit: false,
                })
            } else {
                Err(format!("COM 초기화 실패: {:?}", hr))
            }
        }
    }
}

#[cfg(windows)]
impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe {
                CoUninitialize();
            }
        }
    }
}

#[cfg(windows)]
fn default_render_device() -> Result<IMMDevice, String> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("오디오 장치 열거기 생성 실패: {}", e))?;
        enumerator
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .map_err(|e| format!("기본 출력 오디오 장치를 찾을 수 없습니다: {}", e))
    }
}

#[cfg(windows)]
fn active_audio_devices(
    data_flow: windows::Win32::Media::Audio::EDataFlow,
) -> Result<Vec<IMMDevice>, String> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("오디오 장치 열거기 생성 실패: {}", e))?;
        let collection = enumerator
            .EnumAudioEndpoints(data_flow, DEVICE_STATE_ACTIVE)
            .map_err(|e| format!("활성 오디오 장치 목록 조회 실패: {}", e))?;
        let count = collection
            .GetCount()
            .map_err(|e| format!("오디오 장치 개수 조회 실패: {}", e))?;
        let mut devices = Vec::with_capacity(count as usize);
        for i in 0..count {
            if let Ok(dev) = collection.Item(i) {
                devices.push(dev);
            }
        }
        Ok(devices)
    }
}

#[cfg(windows)]
pub fn toggle_mic_mute() -> Result<bool, String> {
    let _com = ComGuard::init()?;
    let devices = active_audio_devices(eCapture)?;
    if devices.is_empty() {
        return Err("활성화된 마이크 장치를 찾을 수 없습니다.".to_string());
    }

    let mut endpoints = Vec::new();
    let mut current_states = Vec::new();
    for dev in &devices {
        unsafe {
            if let Ok(ep) = dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) {
                let muted = ep.GetMute().map(|b| b.as_bool()).unwrap_or(false);
                endpoints.push(ep);
                current_states.push(muted);
            }
        }
    }

    let Some(next_muted) = decide_next_mute_state(&current_states) else {
        return Err("제어 가능한 마이크 장치를 찾을 수 없습니다.".to_string());
    };

    let mut updated = 0usize;
    for ep in &endpoints {
        unsafe {
            if ep.SetMute(next_muted, &GUID::zeroed()).is_ok() {
                updated += 1;
            }
        }
    }
    if updated == 0 {
        return Err("마이크 음소거 변경에 실패했습니다.".to_string());
    }
    Ok(next_muted)
}

#[cfg(windows)]
fn process_basename(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 512];
        let mut size = buf.len() as u32;
        let res = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        if res.is_err() || size == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        Path::new(&full)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
    }
}

#[cfg(windows)]
fn find_browser_audio_volumes(
    device: &IMMDevice,
    browser_processes: &[String],
) -> Result<Vec<ISimpleAudioVolume>, String> {
    unsafe {
        let manager: IAudioSessionManager2 = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("오디오 세션 매니저 활성화 실패: {}", e))?;
        let enumerator = manager
            .GetSessionEnumerator()
            .map_err(|e| format!("오디오 세션 열거 실패: {}", e))?;
        let count = enumerator
            .GetCount()
            .map_err(|e| format!("오디오 세션 개수 조회 실패: {}", e))?;

        let mut matches = Vec::new();
        for i in 0..count {
            let Ok(control) = enumerator.GetSession(i) else {
                continue;
            };
            if let Ok(state) = control.GetState() {
                if state == AudioSessionStateExpired {
                    continue;
                }
            }
            let Ok(control2) = control.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let name = control2
                .GetProcessId()
                .ok()
                .and_then(process_basename)
                .or_else(|| {
                    control2
                        .GetSessionIdentifier()
                        .ok()
                        .and_then(|pw| pw.to_string().ok())
                        .and_then(|s| extract_exe_from_session_id(&s))
                });
            let Some(name) = name else {
                continue;
            };
            if matches_browser_process(&name, browser_processes) {
                if let Ok(vol) = control.cast::<ISimpleAudioVolume>() {
                    matches.push(vol);
                }
            }
        }
        Ok(matches)
    }
}

#[cfg(windows)]
fn find_audio_volumes_all_render_devices(
    browser_processes: &[String],
) -> Result<Vec<ISimpleAudioVolume>, String> {
    let devices = active_audio_devices(eRender)?;
    let mut all_matches = Vec::new();
    for dev in &devices {
        if let Ok(mut vols) = find_browser_audio_volumes(dev, browser_processes) {
            all_matches.append(&mut vols);
        }
    }
    Ok(all_matches)
}

#[cfg(windows)]
pub fn toggle_browser_mute(browser_processes: &[String]) -> Result<BrowserMuteOutcome, String> {
    let _com = ComGuard::init()?;
    let volumes = find_audio_volumes_all_render_devices(browser_processes)?;

    let mut current_states = Vec::with_capacity(volumes.len());
    for vol in &volumes {
        let muted = unsafe { vol.GetMute().map(|b| b.as_bool()).unwrap_or(false) };
        current_states.push(muted);
    }

    let Some(next_muted) = decide_next_mute_state(&current_states) else {
        return Ok(BrowserMuteOutcome {
            muted: false,
            affected_sessions: 0,
        });
    };

    let mut affected = 0usize;
    let mut last_err: Option<String> = None;
    for vol in &volumes {
        unsafe {
            match vol.SetMute(next_muted, &GUID::zeroed()) {
                Ok(()) => affected += 1,
                Err(e) => last_err = Some(format!("음소거 변경 실패: {}", e)),
            }
        }
    }

    if affected == 0 {
        if let Some(err) = last_err {
            return Err(err);
        }
    }

    Ok(BrowserMuteOutcome {
        muted: next_muted,
        affected_sessions: affected,
    })
}

#[cfg(windows)]
pub fn adjust_master_volume(delta: i8) -> Result<u8, String> {
    let _com = ComGuard::init()?;
    let device = default_render_device()?;
    unsafe {
        let endpoint: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("마스터 볼륨 인터페이스 획득 실패: {}", e))?;
        let current = (endpoint
            .GetMasterVolumeLevelScalar()
            .map_err(|e| format!("현재 볼륨 조회 실패: {}", e))?
            * 100.0)
            .round() as u8;
        let next = clamp_volume_percent(current, delta);
        endpoint
            .SetMasterVolumeLevelScalar((next as f32) / 100.0, &GUID::zeroed())
            .map_err(|e| format!("볼륨 설정 실패: {}", e))?;
        Ok(next)
    }
}

#[cfg(windows)]
pub fn set_master_volume(percent: u8) -> Result<u8, String> {
    let clamped = percent.min(100);
    let _com = ComGuard::init()?;
    let device = default_render_device()?;
    unsafe {
        let endpoint: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("마스터 볼륨 인터페이스 획득 실패: {}", e))?;
        endpoint
            .SetMasterVolumeLevelScalar((clamped as f32) / 100.0, &GUID::zeroed())
            .map_err(|e| format!("볼륨 설정 실패: {}", e))?;
        Ok(clamped)
    }
}

#[cfg(windows)]
pub fn toggle_master_mute() -> Result<bool, String> {
    let _com = ComGuard::init()?;
    let device = default_render_device()?;
    unsafe {
        let endpoint: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("마스터 볼륨 인터페이스 획득 실패: {}", e))?;
        let current = endpoint
            .GetMute()
            .map_err(|e| format!("음소거 상태 조회 실패: {}", e))?
            .as_bool();
        let next = !current;
        endpoint
            .SetMute(next, &GUID::zeroed())
            .map_err(|e| format!("마스터 음소거 변경 실패: {}", e))?;
        Ok(next)
    }
}

#[cfg(windows)]
pub fn get_audio_status(browser_processes: &[String]) -> Result<AudioStatus, String> {
    let _com = ComGuard::init()?;
    let device = default_render_device()?;
    unsafe {
        let endpoint: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("마스터 볼륨 인터페이스 획득 실패: {}", e))?;
        let master_volume_percent = (endpoint
            .GetMasterVolumeLevelScalar()
            .map_err(|e| format!("현재 볼륨 조회 실패: {}", e))?
            * 100.0)
            .round() as u8;
        let master_muted = endpoint
            .GetMute()
            .map_err(|e| format!("음소거 상태 조회 실패: {}", e))?
            .as_bool();

        let volumes = find_audio_volumes_all_render_devices(browser_processes)?;
        let active_browser_sessions = volumes.len();
        let browser_muted = if volumes.is_empty() {
            None
        } else {
            let all_muted = volumes
                .iter()
                .all(|v| v.GetMute().map(|b| b.as_bool()).unwrap_or(false));
            Some(all_muted)
        };

        let mic_devices = active_audio_devices(eCapture).unwrap_or_default();
        let mic_states: Vec<bool> = mic_devices
            .iter()
            .filter_map(|dev| {
                dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                    .ok()
                    .and_then(|ep| ep.GetMute().ok())
                    .map(|b| b.as_bool())
            })
            .collect();
        let mic_muted = if mic_states.is_empty() {
            None
        } else {
            Some(mic_states.iter().all(|&m| m))
        };

        Ok(AudioStatus {
            master_volume_percent,
            master_muted,
            browser_muted,
            active_browser_sessions,
            mic_muted,
        })
    }
}

pub fn resolve_target_device_id<'a>(
    devices: &'a [AudioDeviceInfo],
    requested_id: &str,
    requested_name: Option<&str>,
) -> Option<&'a AudioDeviceInfo> {
    let trimmed_id = requested_id.trim();
    if !trimmed_id.is_empty() {
        if let Some(found) = devices.iter().find(|d| d.id == trimmed_id) {
            return Some(found);
        }
    }
    let trimmed_name = requested_name.map(str::trim).filter(|s| !s.is_empty())?;
    let lower = trimmed_name.to_lowercase();
    devices
        .iter()
        .find(|d| d.name.to_lowercase() == lower)
        .or_else(|| devices.iter().find(|d| d.name.to_lowercase().contains(&lower)))
}

#[cfg(windows)]
const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
#[cfg(windows)]
const IID_POLICY_CONFIG: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);

#[cfg(windows)]
fn call_policy_config_set_default(wide_id: &[u16]) -> Result<(), String> {
    use std::ffi::c_void;
    use windows::core::IUnknown;

    type SetDefaultEndpointFn =
        unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT;
    type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;

    unsafe {
        let unk: IUnknown = CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)
            .map_err(|e| format!("오디오 정책 인터페이스 생성 실패: {}", e))?;

        let mut raw_policy: *mut c_void = std::ptr::null_mut();
        let qi_hr = unk.query(&IID_POLICY_CONFIG, &mut raw_policy);
        if qi_hr.is_err() || raw_policy.is_null() {
            return Err(format!("IPolicyConfig 조회 실패: {}", qi_hr));
        }

        let vtable = *(raw_policy as *const *const *const c_void);
        let release_fn: ReleaseFn = std::mem::transmute(*vtable.add(2));
        let set_default_fn: SetDefaultEndpointFn = std::mem::transmute(*vtable.add(13));

        let mut err_out: Option<String> = None;
        for role in [eConsole, eMultimedia, eCommunications] {
            let hr = set_default_fn(raw_policy, PCWSTR(wide_id.as_ptr()), role);
            if hr.is_err() {
                err_out = Some(format!("기본 오디오 장치 변경 실패 ({:?}): {}", role, hr));
                break;
            }
        }

        release_fn(raw_policy);
        if let Some(err) = err_out {
            return Err(err);
        }
    }
    Ok(())
}

#[cfg(windows)]
fn device_id_string(dev: &IMMDevice) -> Option<String> {
    unsafe {
        let pw = dev.GetId().ok()?;
        let s = pw.to_string().ok();
        CoTaskMemFree(Some(pw.0 as *const _));
        s
    }
}

#[cfg(windows)]
fn device_friendly_name(dev: &IMMDevice) -> Option<String> {
    unsafe {
        let store = dev.OpenPropertyStore(STGM_READ).ok()?;
        let prop = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
        let pw = PropVariantToStringAlloc(&prop).ok()?;
        let s = pw.to_string().ok();
        CoTaskMemFree(Some(pw.0 as *const _));
        s
    }
}

#[cfg(windows)]
pub fn list_audio_devices(kind: AudioDeviceKind) -> Result<Vec<AudioDeviceInfo>, String> {
    let _com = ComGuard::init()?;
    let flow = match kind {
        AudioDeviceKind::Speaker => eRender,
        AudioDeviceKind::Mic => eCapture,
    };

    let default_id = unsafe {
        CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .ok()
            .and_then(|e| e.GetDefaultAudioEndpoint(flow, eConsole).ok())
            .and_then(|d| device_id_string(&d))
    };

    let devices = active_audio_devices(flow)?;
    let mut out = Vec::new();
    for dev in &devices {
        let Some(id) = device_id_string(dev) else {
            continue;
        };
        let name = device_friendly_name(dev).unwrap_or_else(|| id.clone());
        let is_default = default_id.as_deref() == Some(id.as_str());
        out.push(AudioDeviceInfo {
            id,
            name,
            is_default,
        });
    }
    out.sort_by(|a, b| b.is_default.cmp(&a.is_default).then_with(|| a.name.cmp(&b.name)));
    Ok(out)
}

#[cfg(windows)]
pub fn set_default_audio_device(
    kind: AudioDeviceKind,
    device_id: &str,
    device_name: Option<&str>,
) -> Result<String, String> {
    let devices = list_audio_devices(kind)?;
    let Some(target) = resolve_target_device_id(&devices, device_id, device_name) else {
        return Err("선택한 오디오 장치를 찾을 수 없습니다. (연결 상태를 확인해 주세요)".to_string());
    };

    let _com = ComGuard::init()?;
    let wide_id: Vec<u16> = OsStr::new(&target.id)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    call_policy_config_set_default(&wide_id)?;
    Ok(target.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decide_next_mute_state_empty_returns_none() {
        assert_eq!(decide_next_mute_state(&[]), None);
    }

    #[test]
    fn test_decide_next_mute_state_mixed_mutes_all() {
        assert_eq!(decide_next_mute_state(&[true, false]), Some(true));
        assert_eq!(decide_next_mute_state(&[false]), Some(true));
    }

    #[test]
    fn test_decide_next_mute_state_all_muted_unmutes_all() {
        assert_eq!(decide_next_mute_state(&[true, true]), Some(false));
        assert_eq!(decide_next_mute_state(&[true]), Some(false));
    }

    #[test]
    fn test_clamp_volume_percent_bounds() {
        assert_eq!(clamp_volume_percent(2, -5), 0);
        assert_eq!(clamp_volume_percent(98, 5), 100);
        assert_eq!(clamp_volume_percent(50, -10), 40);
        assert_eq!(clamp_volume_percent(50, 10), 60);
    }

    #[test]
    fn test_resolve_target_device_id_falls_back_to_name() {
        let devices = vec![
            AudioDeviceInfo {
                id: "{id-1}".to_string(),
                name: "Speakers (Realtek Audio)".to_string(),
                is_default: true,
            },
            AudioDeviceInfo {
                id: "{id-2}".to_string(),
                name: "Headset Earphone (Logitech)".to_string(),
                is_default: false,
            },
        ];
        assert_eq!(
            resolve_target_device_id(&devices, "{id-2}", None).map(|d| d.id.as_str()),
            Some("{id-2}")
        );
        assert_eq!(
            resolve_target_device_id(&devices, "{old-id}", Some("Logitech")).map(|d| d.id.as_str()),
            Some("{id-2}")
        );
        assert!(resolve_target_device_id(&devices, "{missing}", Some("None")).is_none());
    }

    #[test]
    fn test_extract_exe_from_session_id() {
        let sid = r"{0.0.0.00000000}.{abc}|\Device\HarddiskVolume3\Users\Me\AppData\Local\Discord\app-1.0\Discord.exe%b{0000}";
        assert_eq!(
            extract_exe_from_session_id(sid),
            Some("Discord.exe".to_string())
        );
        assert_eq!(extract_exe_from_session_id("no-exe-here"), None);
    }

    #[test]
    fn test_process_name_matching_is_case_insensitive() {
        let browsers = vec!["chrome.exe".to_string(), "msedge.exe".to_string()];
        assert!(matches_browser_process("Chrome.EXE", &browsers));
        assert!(matches_browser_process("msedge.exe", &browsers));
        assert!(matches_browser_process("Discord.exe", &["discord".to_string()]));
        assert!(!matches_browser_process("game.exe", &browsers));
    }
}
