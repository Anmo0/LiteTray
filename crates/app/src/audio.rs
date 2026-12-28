//! Core Audio seam: output devices, default devices, app sessions and volumes.
//! Everything here must run on the audio thread (COM MTA), never on the UI thread (R3).
//! Microphones are never touched: only eRender endpoints are used.
#![allow(non_snake_case)]

use std::ffi::c_void;
use windows::core::{Interface, Result, GUID, HRESULT, PCWSTR, PWSTR};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::core::BOOL;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL, STGM_READ};
use litetray_core::mixer::{self, RawSession};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

/// Undocumented IPolicyConfig (Windows 10+), used by every default-device switcher.
#[windows_core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: windows::core::IUnknown {
    fn GetMixFormat(&self) -> HRESULT;
    fn GetDeviceFormat(&self) -> HRESULT;
    fn ResetDeviceFormat(&self) -> HRESULT;
    fn SetDeviceFormat(&self) -> HRESULT;
    fn GetProcessingPeriod(&self) -> HRESULT;
    fn SetProcessingPeriod(&self) -> HRESULT;
    fn GetShareMode(&self) -> HRESULT;
    fn SetShareMode(&self) -> HRESULT;
    fn GetPropertyValue(&self) -> HRESULT;
    fn SetPropertyValue(&self) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
    fn SetEndpointVisibility(&self) -> HRESULT;
}
const CLSID_POLICY_CONFIG_CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppSession {
    pub pid: u32,
    /// Exe file name without extension, or "System sounds".
    pub name: String,
    pub volume: f32,
    pub muted: bool,
    /// Sound comes from it right now.
    pub playing: bool,
}

unsafe fn take_pwstr(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as *const c_void));
    s
}

/// Full exe path of a process, or None if it can't be opened.
pub fn exe_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

/// Exe file name from the process list; works for protected processes that refuse OpenProcess.
pub fn process_name(pid: u32) -> Option<String> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut pe = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut pe).is_ok();
        let mut found = None;
        while ok {
            if pe.th32ProcessID == pid {
                let n = &pe.szExeFile[..pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(0)];
                found = Some(String::from_utf16_lossy(n));
                break;
            }
            ok = Process32NextW(snap, &mut pe).is_ok();
        }
        let _ = CloseHandle(snap);
        found
    }
}

/// When a process started, or None if it can't be opened.
fn started(pid: u32) -> Option<u64> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::GetProcessTimes;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut t, mut a, mut b, mut c) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let r = GetProcessTimes(h, &mut t, &mut a, &mut b, &mut c);
        let _ = CloseHandle(h);
        r.ok()?;
        Some((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64)
    }
}

/// The process an audio session's process works for: an app that shows web pages through Edge's
/// WebView2 plays from a "msedgewebview2" of its own, a few processes below it. Any other process
/// stands for itself. Looked up once per process.
pub fn app_process(pid: u32) -> u32 {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let view = |pid: u32| exe_path(pid).is_some_and(|p| p.to_ascii_lowercase().ends_with(r"\msedgewebview2.exe"));
    if !view(pid) {
        return pid;
    }
    static SEEN: OnceLock<Mutex<HashMap<(u32, u64), u32>>> = OnceLock::new();
    let key = (pid, started(pid).unwrap_or(0));
    let seen = SEEN.get_or_init(Default::default);
    if let Some(&host) = seen.lock().unwrap().get(&key) {
        return host;
    }
    let mut parents = HashMap::new();
    unsafe {
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut pe = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut ok = Process32FirstW(snap, &mut pe).is_ok();
            while ok {
                parents.insert(pe.th32ProcessID, pe.th32ParentProcessID);
                ok = Process32NextW(snap, &mut pe).is_ok();
            }
            let _ = CloseHandle(snap);
        }
    }
    let mut at = pid;
    let mut host = pid;
    for _ in 0..5 {
        let Some(&up) = parents.get(&at).filter(|p| **p != 0) else { break };
        // A parent that is gone leaves its number to someone else, who started later.
        if !matches!((started(up), started(at)), (Some(a), Some(b)) if a <= b) {
            break;
        }
        at = up;
        if !view(at) {
            host = at;
            break;
        }
    }
    seen.lock().unwrap().insert(key, host);
    host
}

/// Which part of Discord a process is. Some(true): the call process of Discord 1.x (it loads
/// the voice engine); Some(false): its app process (sounds). None: Discord 2.0, which plays
/// the call and its sounds from one process through one audio session, so they can't be
/// told apart and get one row. Cached per pid: the module list is only read once.
fn discord_part(pid: u32) -> Option<bool> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    static SEEN: OnceLock<Mutex<HashMap<u32, Option<bool>>>> = OnceLock::new();
    let seen = SEEN.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(&v) = seen.lock().unwrap().get(&pid) {
        return v;
    }
    let mut found = false;
    let mut single = false;
    let mut readable = false;
    unsafe {
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid) {
            readable = true;
            let mut me = MODULEENTRY32W { dwSize: std::mem::size_of::<MODULEENTRY32W>() as u32, ..Default::default() };
            let mut ok = Module32FirstW(snap, &mut me).is_ok();
            while ok {
                let n = String::from_utf16_lossy(&me.szModule[..me.szModule.iter().position(|&c| c == 0).unwrap_or(0)]);
                if n.eq_ignore_ascii_case("discord_voice.node") {
                    found = true;
                    break;
                }
                if n.eq_ignore_ascii_case("discord_media_core.dll") {
                    single = true;
                }
                ok = Module32NextW(snap, &mut me).is_ok();
            }
            let _ = CloseHandle(snap);
        }
    }
    // The voice engine loads when Discord starts its voice process; only cache a "yes" or a
    // readable "no" so a process caught mid-start is looked at again.
    let part = if single && !found { None } else { Some(found) };
    if readable {
        seen.lock().unwrap().insert(pid, part);
    }
    part
}

pub struct Audio {
    enumerator: IMMDeviceEnumerator,
}

impl Audio {
    /// The calling thread must have COM initialised as MTA.
    pub fn new() -> Result<Self> {
        Ok(Self { enumerator: unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? } })
    }

    pub fn enumerator(&self) -> &IMMDeviceEnumerator {
        &self.enumerator
    }

    fn describe(dev: &IMMDevice) -> Result<Device> {
        unsafe {
            let id = take_pwstr(dev.GetId()?);
            let store = dev.OpenPropertyStore(STGM_READ)?;
            let pv = store.GetValue(&PKEY_Device_FriendlyName)?;
            let name = PropVariantToStringAlloc(&pv).map(|p| take_pwstr(p)).unwrap_or_default();
            Ok(Device { id, name })
        }
    }

    /// Active output devices.
    pub fn outputs(&self) -> Result<Vec<Device>> {
        unsafe {
            let col = self.enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            (0..col.GetCount()?).map(|i| Self::describe(&col.Item(i)?)).collect()
        }
    }

    /// Default output for a role (eConsole for "default", eCommunications for calls).
    pub fn default_output(&self, role: ERole) -> Result<String> {
        unsafe { Ok(take_pwstr(self.enumerator.GetDefaultAudioEndpoint(eRender, role)?.GetId()?)) }
    }

    /// Sets the default output for the given roles.
    pub fn set_default_output(&self, id: &str, roles: &[ERole]) -> Result<()> {
        let pc: IPolicyConfig = unsafe { CoCreateInstance(&CLSID_POLICY_CONFIG_CLIENT, None, CLSCTX_ALL)? };
        let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
        for &r in roles {
            unsafe { pc.SetDefaultEndpoint(PCWSTR(wide.as_ptr()), r).ok()? };
        }
        Ok(())
    }

    fn default_device(&self) -> Result<IMMDevice> {
        unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
    }

    /// Master volume (0..1) and mute of the current default output.
    pub fn master(&self) -> Result<(f32, bool)> {
        unsafe {
            let ev: IAudioEndpointVolume = self.default_device()?.Activate(CLSCTX_ALL, None)?;
            Ok((ev.GetMasterVolumeLevelScalar()?, ev.GetMute()?.as_bool()))
        }
    }

    /// Unmutes an output in Windows. Sending sound to a muted device (Sonar's output picker, a
    /// Sound Setup) otherwise plays nothing (2026-12-04: the monitor speaker was muted).
    pub fn unmute(&self, id: &str) -> Result<()> {
        unsafe {
            let wide: Vec<u16> = id.encode_utf16().chain(Some(0)).collect();
            let dev = self.enumerator.GetDevice(PCWSTR(wide.as_ptr()))?;
            let ev: IAudioEndpointVolume = dev.Activate(CLSCTX_ALL, None)?;
            if ev.GetMute()?.as_bool() {
                ev.SetMute(false, std::ptr::null())?;
            }
            Ok(())
        }
    }

    pub fn set_master(&self, volume: f32) -> Result<()> {
        unsafe {
            let ev: IAudioEndpointVolume = self.default_device()?.Activate(CLSCTX_ALL, None)?;
            ev.SetMasterVolumeLevelScalar(volume.clamp(0.0, 1.0), std::ptr::null())
        }
    }

    /// Live sessions on every active output, with their app name.
    fn all_sessions(&self) -> Result<Vec<(IAudioSessionControl2, RawSession)>> {
        let mut out = Vec::new();
        unsafe {
            let col = self.enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for d in 0..col.GetCount()? {
                let Ok(mgr) = col.Item(d).and_then(|dev| dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)) else { continue };
                let Ok(en) = mgr.GetSessionEnumerator() else { continue };
                for i in 0..en.GetCount().unwrap_or(0) {
                    let Ok(c) = en.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
                    let state = c.GetState().unwrap_or(AudioSessionStateExpired);
                    if state == AudioSessionStateExpired {
                        continue;
                    }
                    let Ok(v) = c.cast::<ISimpleAudioVolume>() else { continue };
                    let pid = c.GetProcessId().unwrap_or(0);
                    let name = if c.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK {
                        "System sounds".to_string()
                    } else {
                        // A session can outlive its process; skip it once the process is gone.
                        // A web view's sound is that of the app it is part of.
                        let of = app_process(pid);
                        let Some(n) = exe_path(of)
                            .or_else(|| process_name(of))
                            .and_then(|p| std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned()))
                        else {
                            continue;
                        };
                        if !n.to_ascii_lowercase().starts_with("discord") {
                            n
                        } else {
                            match discord_part(pid) {
                                Some(call) => mixer::app_name(&n, call),
                                None => n,
                            }
                        }
                    };
                    let raw = RawSession {
                        pid,
                        name,
                        active: state == AudioSessionStateActive,
                        volume: v.GetMasterVolume().unwrap_or(1.0),
                        muted: v.GetMute().map(|b: BOOL| b.as_bool()).unwrap_or(false),
                    };
                    out.push((c, raw));
                }
            }
        }
        Ok(out)
    }

    /// One row per app, gathered from every output: with Sonar each app plays on its own Sonar
    /// channel, not on the default output.
    pub fn sessions(&self) -> Result<Vec<AppSession>> {
        let raw: Vec<RawSession> = self.all_sessions()?.into_iter().map(|(_, r)| r).collect();
        Ok(mixer::rows(&raw).into_iter().map(|r| AppSession { pid: r.pid, name: r.name, volume: r.volume, muted: r.muted, playing: r.playing }).collect())
    }

    /// Sets the volume of every session of the app that `pid` belongs to, on every output.
    pub fn set_app_volume(&self, pid: u32, volume: f32) -> Result<()> {
        let all = self.all_sessions()?;
        let raw: Vec<RawSession> = all.iter().map(|(_, r)| r.clone()).collect();
        let pids = mixer::pids_for(&raw, pid);
        let name = raw.iter().find(|r| r.pid == pid).map(|r| r.name.clone());
        for (c, r) in &all {
            if pids.contains(&r.pid) && name.as_deref().is_none_or(|n| r.name.eq_ignore_ascii_case(n)) && !mixer::is_internal(&r.name) {
                unsafe {
                    let _ = c.cast::<ISimpleAudioVolume>()?.SetMasterVolume(volume.clamp(0.0, 1.0), std::ptr::null());
                }
            }
        }
        Ok(())
    }

    /// Mutes or unmutes every session of the app that `pid` belongs to, on every output.
    pub fn set_app_mute(&self, pid: u32, muted: bool) -> Result<()> {
        let all = self.all_sessions()?;
        let raw: Vec<RawSession> = all.iter().map(|(_, r)| r.clone()).collect();
        let pids = mixer::pids_for(&raw, pid);
        let name = raw.iter().find(|r| r.pid == pid).map(|r| r.name.clone());
        for (c, r) in &all {
            if pids.contains(&r.pid) && name.as_deref().is_none_or(|n| r.name.eq_ignore_ascii_case(n)) && !mixer::is_internal(&r.name) {
                unsafe {
                    let _ = c.cast::<ISimpleAudioVolume>()?.SetMute(muted, std::ptr::null());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_ordinary_process_stands_for_itself() {
        let me = std::process::id();
        assert_eq!(super::app_process(me), me);
        assert!(super::started(me).is_some());
    }
}
