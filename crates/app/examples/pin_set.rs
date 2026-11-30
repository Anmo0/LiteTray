//! Test helper: pin_set <pid> [wrapped-device-id]  (no device = remove the pin). Console role + multimedia.
use litetray::policy_config::PolicyConfig;
use windows::Win32::Media::Audio::{eConsole, eMultimedia, eRender};
fn main() {
    unsafe { let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED); }
    let a: Vec<String> = std::env::args().skip(1).collect();
    let pid: u32 = a[0].parse().unwrap();
    let dev = a.get(1).cloned().unwrap_or_default();
    let pc = PolicyConfig::new().unwrap();
    for r in [eConsole, eMultimedia] {
        println!("set {:?}", pc.set(pid, eRender, r, &dev));
    }
    println!("now {:?}", pc.get(pid, eRender, eConsole));
}
