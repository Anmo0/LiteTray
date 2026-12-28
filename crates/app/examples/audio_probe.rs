//! Read-only: lists outputs, defaults, master volume and app sessions. Changes nothing.
use litetray::audio::Audio;
use windows::Win32::Media::Audio::{eCommunications, eConsole};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

fn main() -> windows::core::Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let mut a = Audio::new()?;
    for d in a.outputs()? {
        println!("output: {} = {}", d.name, d.id);
    }
    println!("default: {}", a.default_output(eConsole)?);
    println!("comms:   {}", a.default_output(eCommunications)?);
    println!("master:  {:?}", a.master()?);
    for s in a.sessions()? {
        println!("session: {:>6} {:<20} vol={:.2} muted={}", s.pid, s.name, s.volume, s.muted);
    }
    Ok(())
}
