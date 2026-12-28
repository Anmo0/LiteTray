//! Sets an app's volume through LiteTray's mixer code, shows the row and every session, then
//! puts it back to 1.0. cargo run -p litetray --example app_volume_probe -- brave 0.5
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (app, v): (&str, f32) = (&a[1], a[2].parse().unwrap());
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    let mut audio = litetray::audio::Audio::new().unwrap();
    let show = |label: &str, audio: &mut litetray::audio::Audio| {
        let rows = audio.sessions().unwrap();
        let names: Vec<String> = rows.iter().map(|r| format!("{} {:.2}", r.name, r.volume)).collect();
        println!("{label}: {}", names.join(" | "));
    };
    show("before", &mut audio);
    let pid = audio.sessions().unwrap().into_iter().find(|r| r.name.eq_ignore_ascii_case(app)).expect("app not found").pid;
    audio.set_app_volume(pid, v).unwrap();
    show("after set", &mut audio);
    std::process::Command::new(std::env::current_exe().unwrap().with_file_name("session_probe.exe")).status().ok();
    audio.set_app_volume(pid, 1.0).unwrap();
    show("restored", &mut audio);
}
