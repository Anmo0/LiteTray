//! Unmutes an output by id through LiteTray's audio code. cargo run -p litetray --example unmute_probe -- <id>
fn main() {
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let id = std::env::args().nth(1).unwrap();
    println!("{:?}", litetray::audio::Audio::new().unwrap().unmute(&id));
}
