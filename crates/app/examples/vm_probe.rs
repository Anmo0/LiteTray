//! Starts Voicemeeter the way the Voicemeeter Sound Setup does (minimised, in the background),
//! without changing any audio routing. cargo run -p litetray --example vm_probe
fn main() {
    litetray::sys::ensure_voicemeeter();
    std::thread::sleep(std::time::Duration::from_secs(3));
}
