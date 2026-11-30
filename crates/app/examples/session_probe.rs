//! Read-only: every app session on every active output (device, process, state, volume).
//! cargo run -p litetray --example session_probe
use windows::core::Interface;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

fn main() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
        let col = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE).unwrap();
        let audio = litetray::audio::Audio::new().unwrap();
        let names: Vec<(String, String)> = audio.outputs().unwrap().into_iter().map(|d| (d.id, d.name)).collect();
        for i in 0..col.GetCount().unwrap() {
            let d = col.Item(i).unwrap();
            let id = d.GetId().unwrap().to_string().unwrap();
            let name = names.iter().find(|(k, _)| *k == id).map(|(_, n)| n.clone()).unwrap_or(id);
            let Ok(m) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
            let e = m.GetSessionEnumerator().unwrap();
            let mut lines = Vec::new();
            for j in 0..e.GetCount().unwrap() {
                let Ok(c) = e.GetSession(j).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
                let pid = c.GetProcessId().unwrap_or(0);
                let st = match c.GetState() { Ok(s) if s == AudioSessionStateActive => "ACTIVE", Ok(s) if s == AudioSessionStateInactive => "idle", _ => "expired" };
                let v = c.cast::<ISimpleAudioVolume>().and_then(|v| v.GetMasterVolume()).unwrap_or(-1.0);
                let exe = litetray::audio::exe_path(pid).or_else(|| litetray::audio::process_name(pid)).and_then(|p| std::path::Path::new(&p).file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_else(|| "?".into());
                lines.push(format!("    {exe:<22} pid {pid:<6} {st:<7} vol {v:.2}"));
            }
            if !lines.is_empty() {
                println!("{name}");
                lines.iter().for_each(|l| println!("{l}"));
            }
        }
    }
}
