//! Read-only probe: lists every running process that has an App Pin. Changes nothing.
use litetray::policy_config::PolicyConfig;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::{eCommunications, eConsole, eMultimedia, eRender};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

fn main() -> windows::core::Result<()> {
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let pc = match PolicyConfig::new() {
        Ok(p) => p,
        Err(e) => {
            println!("AudioPolicyConfig unavailable on this build: {e}");
            return Ok(());
        }
    };
    println!("AudioPolicyConfig factory: OK");
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)? };
    let mut pe = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let (mut total, mut pinned, mut errors) = (0, 0, 0);
    let mut ok = unsafe { Process32FirstW(snap, &mut pe) }.is_ok();
    while ok {
        total += 1;
        let name = String::from_utf16_lossy(&pe.szExeFile[..pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(0)]);
        let mut parts = vec![];
        for (label, role) in [("console", eConsole), ("multimedia", eMultimedia), ("comms", eCommunications)] {
            match pc.get(pe.th32ProcessID, eRender, role) {
                Ok(Some(id)) => parts.push(format!("{label}={id}")),
                Ok(None) => {}
                Err(_) => errors += 1,
            }
        }
        if !parts.is_empty() {
            pinned += 1;
            println!("{:>6} {name}: {}", pe.th32ProcessID, parts.join("  "));
        }
        ok = unsafe { Process32NextW(snap, &mut pe) }.is_ok();
    }
    unsafe { CloseHandle(snap)? };
    println!("processes={total} pinned={pinned} get_errors={errors}");
    Ok(())
}
