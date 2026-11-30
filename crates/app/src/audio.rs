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

    pub fn set_master(&self, volume: f32) -> Result<()> {
        unsafe {
            let ev: IAudioEndpointVolume = self.default_device()?.Activate(CLSCTX_ALL, None)?;
            ev.SetMasterVolumeLevelScalar(volume.clamp(0.0, 1.0), std::ptr::null())
        }
    }

    fn session_controls(&self) -> Result<Vec<IAudioSessionControl2>> {
        unsafe {
            let mgr: IAudioSessionManager2 = self.default_device()?.Activate(CLSCTX_ALL, None)?;
            let en = mgr.GetSessionEnumerator()?;
            let mut out = Vec::new();
            for i in 0..en.GetCount()? {
                if let Ok(c) = en.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) {
                    if c.GetState().map(|s| s != AudioSessionStateExpired).unwrap_or(false) {
                        out.push(c);
                    }
                }
            }
            Ok(out)
        }
    }

    /// App sessions on the default output, one per process (system sounds included).
    pub fn sessions(&self) -> Result<Vec<AppSession>> {
        let mut out: Vec<AppSession> = Vec::new();
        for c in self.session_controls()? {
            unsafe {
                let pid = c.GetProcessId().unwrap_or(0);
                if out.iter().any(|s| s.pid == pid) {
                    continue;
                }
                let Ok(v) = c.cast::<ISimpleAudioVolume>() else { continue };
                let name = if c.IsSystemSoundsSession() == windows::Win32::Foundation::S_OK {
                    "System sounds".to_string()
                } else {
                    // A session can outlive its process; skip it once the process is gone.
                    let Some(n) = exe_path(pid)
                        .or_else(|| process_name(pid))
                        .and_then(|p| std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned()))
                    else {
                        continue;
                    };
                    n
                };
                out.push(AppSession {
                    pid,
                    name,
                    volume: v.GetMasterVolume().unwrap_or(1.0),
                    muted: v.GetMute().map(|b: BOOL| b.as_bool()).unwrap_or(false),
                });
            }
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        Ok(out)
    }

    /// Sets the volume of every session of a process on the default output.
    pub fn set_app_volume(&self, pid: u32, volume: f32) -> Result<()> {
        for c in self.session_controls()? {
            unsafe {
                if c.GetProcessId().unwrap_or(u32::MAX) == pid {
                    c.cast::<ISimpleAudioVolume>()?.SetMasterVolume(volume.clamp(0.0, 1.0), std::ptr::null())?;
                }
            }
        }
        Ok(())
    }
}
