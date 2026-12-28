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
    /// Full path of the app's host executable (resolved on the audio thread so the UI thread
    /// never calls OpenProcess/Toolhelp or races PID reuse).
    pub exe_path: Option<String>,
    /// FileDescription from the executable's version info (resolved off the UI thread).
    pub description: Option<String>,
}

/// Outcome of querying an executable path by PID. Distinguishes a dead/exited PID from an
/// inaccessible/protected live process so callers never run Toolhelp snapshots for exited PIDs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExeLookup {
    Path(String),
    /// `OpenProcess` returned `ERROR_INVALID_PARAMETER`: the process has already exited.
    NotFound,
    /// Live process whose path couldn't be read (`ERROR_ACCESS_DENIED` or query error).
    Unknown,
}

unsafe fn take_pwstr(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as *const c_void));
    s
}

/// Full exe path of a process, distinguishing exited PIDs from protected/unreadable ones.
pub fn exe_path_checked(pid: u32) -> ExeLookup {
    use windows::Win32::Foundation::ERROR_INVALID_PARAMETER;
    unsafe {
        let h = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(h) => h,
            Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => return ExeLookup::NotFound,
            Err(_) => return ExeLookup::Unknown,
        };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = CloseHandle(h);
        match r {
            Ok(()) => ExeLookup::Path(String::from_utf16_lossy(&buf[..len as usize])),
            Err(_) => ExeLookup::Unknown,
        }
    }
}

/// Full exe path of a process, or None if it can't be opened.
pub fn exe_path(pid: u32) -> Option<String> {
    match exe_path_checked(pid) {
        ExeLookup::Path(p) => Some(p),
        _ => None,
    }
}

/// One Toolhelp process snapshot: `pid -> (parent_pid, exe_file_name)`.
fn process_table() -> Option<std::collections::HashMap<u32, (u32, String)>> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut map = std::collections::HashMap::with_capacity(256);
        let mut pe = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut pe).is_ok();
        while ok {
            let n = &pe.szExeFile[..pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(0)];
            map.insert(pe.th32ProcessID, (pe.th32ParentProcessID, String::from_utf16_lossy(n)));
            ok = Process32NextW(snap, &mut pe).is_ok();
        }
        let _ = CloseHandle(snap);
        Some(map)
    }
}

/// Exe file name from the process list; works for protected processes that refuse OpenProcess.
pub fn process_name(pid: u32) -> Option<String> {
    process_table()?.remove(&pid).map(|(_, n)| n)
}

/// Cached FileDescription lookup by full exe path (bounded, runs on the audio thread).
fn cached_description(path: &str) -> Option<String> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static DESCS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let map = DESCS.get_or_init(Default::default);
    if let Some(d) = map.lock().unwrap().get(path).cloned() {
        return (!d.is_empty()).then_some(d);
    }
    let desc = crate::appicon::exe_description(path).unwrap_or_default();
    let mut g = map.lock().unwrap();
    if g.len() > 256 {
        g.clear();
    }
    g.insert(path.to_string(), desc.clone());
    (!desc.is_empty()).then_some(desc)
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

fn app_process_with(pid: u32, pid_path: Option<&str>, table: &mut Option<std::collections::HashMap<u32, (u32, String)>>) -> u32 {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    let is_webview = |p: &str| p.to_ascii_lowercase().ends_with(r"\msedgewebview2.exe");
    let first_view = match pid_path {
        Some(p) => is_webview(p),
        None => exe_path(pid).is_some_and(|p| is_webview(&p)),
    };
    if !first_view {
        return pid;
    }
    let Some(t0) = started(pid) else { return pid };
    static SEEN: OnceLock<Mutex<HashMap<(u32, u64), (u32, u64)>>> = OnceLock::new();
    let key = (pid, t0);
    let seen = SEEN.get_or_init(Default::default);
    if let Some(&(host, host_t)) = seen.lock().unwrap().get(&key) {
        if started(host) == Some(host_t) {
            return host;
        }
    }
    if table.is_none() {
        *table = process_table();
    }
    let Some(parents) = table.as_ref() else { return pid };
    let mut at = pid;
    let mut host = pid;
    let mut host_t = t0;
    for _ in 0..5 {
        let Some(&(up, _)) = parents.get(&at).filter(|(p, _)| *p != 0) else { break };
        let (Some(a), Some(b)) = (started(up), started(at)) else { break };
        if a > b {
            break;
        }
        at = up;
        if !exe_path(at).is_some_and(|p| is_webview(&p)) {
            host = at;
            host_t = a;
            break;
        }
    }
    let mut g = seen.lock().unwrap();
    if g.len() > 256 {
        g.clear();
    }
    g.insert(key, (host, host_t));
    host
}

/// The process an audio session's process works for: an app that shows web pages through Edge's
/// WebView2 plays from a "msedgewebview2" of its own, a few processes below it. Any other process
/// stands for itself. Looked up once per process.
pub fn app_process(pid: u32) -> u32 {
    let mut table = None;
    app_process_with(pid, None, &mut table)
}

/// Which part of Discord a process is. Some(true): the call process of Discord 1.x (it loads
/// the voice engine); Some(false): its app process (sounds). None: Discord 2.0, which plays
/// the call and its sounds from one process through one audio session, so they can't be
/// told apart and get one row. Cached per (pid, start time): safe against PID reuse.
fn discord_part(pid: u32) -> Option<bool> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    static SEEN: OnceLock<Mutex<HashMap<(u32, u64), Option<bool>>>> = OnceLock::new();
    let t0 = started(pid);
    let seen = SEEN.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(t) = t0 {
        if let Some(&v) = seen.lock().unwrap().get(&(pid, t)) {
            return v;
        }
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
        if let Some(t) = t0 {
            let mut g = seen.lock().unwrap();
            if g.len() > 128 {
                g.clear();
            }
            g.insert((pid, t), part);
        }
    }
    part
}

/// Cached active session controls for fast O(1) slider drags, bounded to a short TTL so newly
/// created sessions are always picked up even in `--windows` (which has no session-created hook).
const SESSION_CACHE_TTL: std::time::Duration = std::time::Duration::from_millis(1200);

struct CachedSession {
    pid: u32,
    name: String,
    vol: ISimpleAudioVolume,
}

pub struct Audio {
    enumerator: IMMDeviceEnumerator,
    master_vol: Option<IAudioEndpointVolume>,
    cached_sessions: Option<(std::time::Instant, Vec<CachedSession>, Vec<RawSession>)>,
}

impl Audio {
    /// The calling thread must have COM initialised as MTA.
    pub fn new() -> Result<Self> {
        Ok(Self {
            enumerator: unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? },
            master_vol: None,
            cached_sessions: None,
        })
    }

    pub fn enumerator(&self) -> &IMMDeviceEnumerator {
        &self.enumerator
    }

    /// Invalidates cached master endpoint and session handles (on device/default/session changes).
    pub fn invalidate_cache(&mut self) {
        self.master_vol = None;
        self.cached_sessions = None;
    }

    pub fn invalidate_sessions(&mut self) {
        self.cached_sessions = None;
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

    fn master_endpoint(&mut self) -> Result<IAudioEndpointVolume> {
        if let Some(ev) = &self.master_vol {
            return Ok(ev.clone());
        }
        let ev: IAudioEndpointVolume = unsafe { self.default_device()?.Activate(CLSCTX_ALL, None)? };
        self.master_vol = Some(ev.clone());
        Ok(ev)
    }

    /// Master volume (0..1) and mute of the current default output.
    pub fn master(&mut self) -> Result<(f32, bool)> {
        let ev = self.master_endpoint()?;
        let read = |e: &IAudioEndpointVolume| unsafe { Ok((e.GetMasterVolumeLevelScalar()?, e.GetMute()?.as_bool())) };
        match read(&ev) {
            Ok(v) => Ok(v),
            Err(_) => {
                self.master_vol = None;
                let ev = self.master_endpoint()?;
                read(&ev)
            }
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

    pub fn set_master(&mut self, volume: f32) -> Result<()> {
        let v = volume.clamp(0.0, 1.0);
        let ev = self.master_endpoint()?;
        if unsafe { ev.SetMasterVolumeLevelScalar(v, std::ptr::null()) }.is_ok() {
            return Ok(());
        }
        self.master_vol = None;
        let ev = self.master_endpoint()?;
        unsafe { ev.SetMasterVolumeLevelScalar(v, std::ptr::null()) }
    }

    /// Sets the mute state of the current default render output.
    pub fn set_master_mute(&mut self, muted: bool) -> Result<()> {
        let ev = self.master_endpoint()?;
        if unsafe { ev.SetMute(muted, std::ptr::null()) }.is_ok() {
            return Ok(());
        }
        self.master_vol = None;
        let ev = self.master_endpoint()?;
        unsafe { ev.SetMute(muted, std::ptr::null()) }
    }

    /// Flips the mute state of the current default render output and returns `(volume, new_muted)`.
    pub fn toggle_master_mute(&mut self) -> Result<(f32, bool)> {
        let (vol, muted) = self.master()?;
        let next = !muted;
        self.set_master_mute(next)?;
        Ok((vol, next))
    }

    /// Live sessions on every active output, with their app name and resolved host executable path.
    /// Memoizes PID lookups within this snapshot and builds at most one Toolhelp map lazily.
    fn all_sessions(&self) -> Result<(Vec<CachedSession>, Vec<RawSession>, std::collections::HashMap<u32, Option<String>>)> {
        use std::collections::HashMap;
        let mut handles = Vec::new();
        let mut raws = Vec::new();
        let mut pid_resolved: HashMap<u32, Option<(String, Option<String>)>> = HashMap::new();
        let mut pid_paths: HashMap<u32, Option<String>> = HashMap::new();
        let mut toolhelp: Option<HashMap<u32, (u32, String)>> = None;
        let sys_vol = std::env::var("SystemRoot").ok().map(|r| format!(r"{r}\System32\SndVol.exe"));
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
                    let (name, path) = if c.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK {
                        ("System sounds".to_string(), sys_vol.clone())
                    } else {
                        let resolved = if let Some(cached) = pid_resolved.get(&pid) {
                            cached.clone()
                        } else {
                            let r = match exe_path_checked(pid) {
                                ExeLookup::NotFound => None,
                                ExeLookup::Path(p) => {
                                    let host = app_process_with(pid, Some(&p), &mut toolhelp);
                                    let host_path = if host == pid { Some(p) } else { exe_path(host) };
                                    host_path.and_then(|hp| {
                                        let stem = std::path::Path::new(&hp).file_stem()?.to_string_lossy().into_owned();
                                        let name = if !stem.to_ascii_lowercase().starts_with("discord") {
                                            stem
                                        } else {
                                            match discord_part(pid) {
                                                Some(call) => mixer::app_name(&stem, call),
                                                None => stem,
                                            }
                                        };
                                        Some((name, Some(hp)))
                                    })
                                }
                                ExeLookup::Unknown => {
                                    if toolhelp.is_none() {
                                        toolhelp = process_table();
                                    }
                                    toolhelp.as_ref().and_then(|t| t.get(&pid)).and_then(|(_, fname)| {
                                        let stem = std::path::Path::new(fname).file_stem()?.to_string_lossy().into_owned();
                                        let name = if !stem.to_ascii_lowercase().starts_with("discord") {
                                            stem
                                        } else {
                                            match discord_part(pid) {
                                                Some(call) => mixer::app_name(&stem, call),
                                                None => stem,
                                            }
                                        };
                                        Some((name, None))
                                    })
                                }
                            };
                            pid_resolved.insert(pid, r.clone());
                            r
                        };
                        let Some((n, hp)) = resolved else { continue };
                        (n, hp)
                    };
                    pid_paths.entry(pid).or_insert(path);
                    let raw = RawSession {
                        pid,
                        name: name.clone(),
                        active: state == AudioSessionStateActive,
                        volume: v.GetMasterVolume().unwrap_or(1.0),
                        muted: v.GetMute().map(|b: BOOL| b.as_bool()).unwrap_or(false),
                    };
                    handles.push(CachedSession { pid, name, vol: v });
                    raws.push(raw);
                }
            }
        }
        Ok((handles, raws, pid_paths))
    }

    /// One row per app, gathered from every output: with Sonar each app plays on its own Sonar
    /// channel, not on the default output. Also warms the short-TTL session cache for slider drags.
    pub fn sessions(&mut self) -> Result<Vec<AppSession>> {
        let (handles, raw, pid_paths) = self.all_sessions()?;
        let rows = mixer::rows(&raw);
        self.cached_sessions = Some((std::time::Instant::now(), handles, raw));
        Ok(rows
            .into_iter()
            .map(|r| {
                let exe_path = pid_paths.get(&r.pid).cloned().flatten();
                let description = exe_path.as_deref().and_then(cached_description);
                AppSession { pid: r.pid, name: r.name, volume: r.volume, muted: r.muted, playing: r.playing, exe_path, description }
            })
            .collect())
    }

    fn apply_cached_sessions(&mut self, pid: u32, mut f: impl FnMut(&ISimpleAudioVolume) -> Result<()>) -> Result<()> {
        for attempt in 0..2 {
            let fresh = self.cached_sessions.as_ref().is_some_and(|(at, _, _)| at.elapsed() < SESSION_CACHE_TTL);
            if !fresh || attempt == 1 {
                let (handles, raw, _) = self.all_sessions()?;
                self.cached_sessions = Some((std::time::Instant::now(), handles, raw));
            }
            let Some((_, handles, raw)) = &self.cached_sessions else { return Ok(()) };
            let pids = mixer::pids_for(raw, pid);
            let name = raw.iter().find(|r| r.pid == pid).map(|r| r.name.as_str());
            let mut failed = false;
            let mut matched = false;
            for s in handles {
                if pids.contains(&s.pid) && name.is_none_or(|n| s.name.eq_ignore_ascii_case(n)) && !mixer::is_internal(&s.name) {
                    matched = true;
                    if f(&s.vol).is_err() {
                        failed = true;
                    }
                }
            }
            if matched && !failed {
                return Ok(());
            }
            // Retry once with a fresh enumeration if the cache missed the pid or a handle went stale.
            self.cached_sessions = None;
        }
        Ok(())
    }

    /// Sets the volume of every session of the app that `pid` belongs to, on every output.
    pub fn set_app_volume(&mut self, pid: u32, volume: f32) -> Result<()> {
        let v = volume.clamp(0.0, 1.0);
        self.apply_cached_sessions(pid, |vol| unsafe { vol.SetMasterVolume(v, std::ptr::null()) })
    }

    /// Mutes or unmutes every session of the app that `pid` belongs to, on every output.
    pub fn set_app_mute(&mut self, pid: u32, muted: bool) -> Result<()> {
        self.apply_cached_sessions(pid, |vol| unsafe { vol.SetMute(muted, std::ptr::null()) })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_ordinary_process_stands_for_itself() {
        let me = std::process::id();
        assert_eq!(super::app_process(me), me);
        assert!(super::started(me).is_some());
        assert!(matches!(super::exe_path_checked(me), super::ExeLookup::Path(_)));
        // Impossible PID must classify as NotFound rather than triggering a Toolhelp snapshot.
        assert_eq!(super::exe_path_checked(u32::MAX - 3), super::ExeLookup::NotFound);
    }
}
