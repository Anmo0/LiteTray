//! Microphone mute for the mic hotkey. Mutes the default recording devices (the
//! communications one Discord and Teams use, and the default one games use) together.

use windows::core::Result;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED};

fn defaults(en: &IMMDeviceEnumerator) -> Vec<IAudioEndpointVolume> {
    let mut ids: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for role in [eCommunications, eConsole] {
        let Ok(dev) = (unsafe { en.GetDefaultAudioEndpoint(eCapture, role) }) else { continue };
        let id = unsafe { dev.GetId() }.ok().map(|p| unsafe { p.to_string().unwrap_or_default() }).unwrap_or_default();
        if ids.contains(&id) {
            continue;
        }
        ids.push(id);
        if let Ok(v) = unsafe { dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) } {
            out.push(v);
        }
    }
    out
}

fn with_com<T>(f: impl FnOnce(&IMMDeviceEnumerator) -> Result<T>) -> Result<T> {
    unsafe {
        let init = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let r = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).and_then(|en: IMMDeviceEnumerator| f(&en));
        if init {
            CoUninitialize();
        }
        r
    }
}

/// Flips the mute of the default microphones; Ok(now muted). Err when there is no microphone.
/// Call on a worker thread (it sets up COM for itself).
pub fn toggle() -> std::result::Result<bool, String> {
    with_com(|en| {
        let vols = defaults(en);
        let Some(first) = vols.first() else { return Ok(None) };
        let mute = !unsafe { first.GetMute()? }.as_bool();
        for v in &vols {
            unsafe { v.SetMute(mute, std::ptr::null())? };
        }
        Ok(Some(mute))
    })
    .map_err(|e| e.message())?
    .ok_or_else(|| litetray_core::lang::tr("No microphone").to_string())
}

/// Is the default communications microphone muted? (For the tray mark at start.)
pub fn muted() -> bool {
    with_com(|en| Ok(defaults(en).first().map(|v| unsafe { v.GetMute() }.map(|b| b.as_bool()).unwrap_or(false)).unwrap_or(false))).unwrap_or(false)
}
