//! Manual Pin Release test (ADR 0002). Each step runs only when asked:
//!   pin_test status          list running processes with App Pins (read-only)
//!   pin_test release         save every pin to %APPDATA%\LiteTray\pins.txt, then release them
//!   pin_test watch <secs>    every 5 s, print pins that appear (does Sonar re-pin?)
//!   pin_test restore         put saved pins back on running processes
use litetray::pin_release::PinRelease;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

fn main() {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut pr = match PinRelease::new() {
        Ok(p) => p,
        Err(e) => return println!("AudioPolicyConfig unavailable: {e}"),
    };
    match args.first().map(String::as_str) {
        Some("status") => {
            let mut tmp = litetray_core::pins::PinSnapshot::default();
            std::mem::swap(&mut tmp, &mut pr.snapshot);
            println!("saved snapshot entries: {}", tmp.entries.len());
            for e in &tmp.entries {
                println!("  saved   {:?} {} -> {}", e.role, e.exe, e.device);
            }
        }
        Some("release") => match pr.release_all() {
            Ok(n) => println!("released {n} pins; snapshot has {} entries", pr.snapshot.entries.len()),
            Err(e) => println!("failed, nothing released: {e}"),
        },
        Some("watch") => {
            let secs: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(60);
            let start = std::time::Instant::now();
            while start.elapsed().as_secs() < secs {
                // release_pid on everything would change routing; here we only look.
                for pid in sysinfo_pids() {
                    if let Ok(pc) = litetray::policy_config::PolicyConfig::new() {
                        if let Ok(Some(d)) = pc.get(pid, windows::Win32::Media::Audio::eRender, windows::Win32::Media::Audio::eConsole) {
                            println!("{:>4}s pid {pid} {} -> {d}", start.elapsed().as_secs(), litetray::audio::exe_path(pid).unwrap_or_default());
                        }
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(5));
            }
        }
        Some("restore") => match pr.restore_all() {
            Ok(n) => println!("restored {n} pins; {} still pending", pr.snapshot.entries.len()),
            Err(e) => println!("failed: {e}"),
        },
        _ => println!("usage: pin_test status | release | watch <secs> | restore"),
    }
}

fn sysinfo_pids() -> Vec<u32> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut pe = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut pe).is_ok();
        while ok {
            out.push(pe.th32ProcessID);
            ok = Process32NextW(snap, &mut pe).is_ok();
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);
    }
    out
}
