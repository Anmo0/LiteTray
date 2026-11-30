//! Undocumented per-app default endpoint API (App Pins), as EarTrumpet uses it (ADR 0002).
#![allow(non_snake_case)]
//! Interface layout re-derived from EarTrumpet's IAudioPolicyConfigFactoryVariantFor21H2:
//! 19 placeholder methods after IInspectable, then Set/Get/ClearAll.

use std::ffi::c_void;
use windows::core::{h, IUnknown, IUnknown_Vtbl, Interface, HRESULT, HSTRING};
use windows::Win32::Media::Audio::{EDataFlow, ERole};
use windows::Win32::System::WinRT::RoGetActivationFactory;

#[windows_core::interface("ab3d4648-e242-459f-b02f-541c70306324")]
pub unsafe trait IAudioPolicyConfigFactory: IUnknown {
    // IInspectable slots (GetIids, GetRuntimeClassName, GetTrustLevel), unused.
    fn i0(&self) -> HRESULT;
    fn i1(&self) -> HRESULT;
    fn i2(&self) -> HRESULT;
    fn p00(&self) -> HRESULT;
    fn p01(&self) -> HRESULT;
    fn p02(&self) -> HRESULT;
    fn p03(&self) -> HRESULT;
    fn p04(&self) -> HRESULT;
    fn p05(&self) -> HRESULT;
    fn p06(&self) -> HRESULT;
    fn p07(&self) -> HRESULT;
    fn p08(&self) -> HRESULT;
    fn p09(&self) -> HRESULT;
    fn p10(&self) -> HRESULT;
    fn p11(&self) -> HRESULT;
    fn p12(&self) -> HRESULT;
    fn p13(&self) -> HRESULT;
    fn p14(&self) -> HRESULT;
    fn p15(&self) -> HRESULT;
    fn p16(&self) -> HRESULT;
    fn p17(&self) -> HRESULT;
    fn p18(&self) -> HRESULT;
    fn SetPersistedDefaultAudioEndpoint(&self, pid: u32, flow: EDataFlow, role: ERole, device: *mut c_void) -> HRESULT;
    fn GetPersistedDefaultAudioEndpoint(&self, pid: u32, flow: EDataFlow, role: ERole, device: *mut HSTRING) -> HRESULT;
    fn ClearAllPersistedApplicationDefaultEndpoints(&self) -> HRESULT;
}

/// Device IDs are passed wrapped in the MMDEVAPI interface path.
pub const RENDER_SUFFIX: &str = "#{e6327cad-dcec-4949-ae8a-991e976a79d2}";
pub const MMDEVAPI_PREFIX: &str = r"\\?\SWD#MMDEVAPI#";

pub struct PolicyConfig(IAudioPolicyConfigFactory);

impl PolicyConfig {
    /// Fails on a Windows build whose interface ID differs; callers must say so (ADR 0002).
    pub fn new() -> windows::core::Result<Self> {
        let f: IAudioPolicyConfigFactory =
            unsafe { RoGetActivationFactory(h!("Windows.Media.Internal.AudioPolicyConfig")) }?;
        Ok(Self(f))
    }

    /// The pinned device for a process, as the raw wrapped ID, or None if it follows the default.
    pub fn get(&self, pid: u32, flow: EDataFlow, role: ERole) -> windows::core::Result<Option<String>> {
        let mut s = HSTRING::new();
        unsafe { self.0.GetPersistedDefaultAudioEndpoint(pid, flow, role, &mut s) }.ok()?;
        let s = s.to_string_lossy();
        Ok(if s.is_empty() { None } else { Some(s) })
    }

    /// Pins a process to a wrapped device ID; an empty ID removes the pin.
    pub fn set(&self, pid: u32, flow: EDataFlow, role: ERole, wrapped_id: &str) -> windows::core::Result<()> {
        let hs = HSTRING::from(wrapped_id);
        // The ABI takes the HSTRING handle itself (null for an empty string).
        let raw: *mut c_void = unsafe { std::mem::transmute_copy(&hs) };
        unsafe { self.0.SetPersistedDefaultAudioEndpoint(pid, flow, role, raw) }.ok()
    }

    pub fn clear_all(&self) -> windows::core::Result<()> {
        unsafe { self.0.ClearAllPersistedApplicationDefaultEndpoints() }.ok()
    }
}

#[allow(dead_code)]
fn _assert_interface() {
    let _ = IAudioPolicyConfigFactory::IID;
}
