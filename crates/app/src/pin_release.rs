//! Pin Release executor (ADR 0002): glue between PolicyConfig and the snapshot logic in core.
//! The snapshot is written to disk before any pin is released, so a crash never loses a pin.

use crate::audio::exe_path;
use crate::paths;
use crate::policy_config::PolicyConfig;
use litetray_core::pins::{PinRole, PinSnapshot, Running, RunningPin};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::{eCommunications, eConsole, eMultimedia, eRender, ERole};
use windows::Win32::System::Diagnostics::ToolHelp::*;

fn erole(r: PinRole) -> ERole {
    match r {
        PinRole::Console => eConsole,
        PinRole::Multimedia => eMultimedia,
        PinRole::Communications => eCommunications,
    }
}

/// Every running process's PID.
fn pids() -> Vec<u32> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut pe = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut pe).is_ok();
        while ok {
            if pe.th32ProcessID != 0 {
                out.push(pe.th32ProcessID);
            }
            ok = Process32NextW(snap, &mut pe).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

pub struct PinRelease {
    pc: PolicyConfig,
    pub snapshot: PinSnapshot,
}

impl PinRelease {
    /// Fails on a Windows build whose AudioPolicyConfig interface differs.
    pub fn new() -> windows::core::Result<Self> {
        let snapshot = std::fs::read_to_string(paths::pins_file()).map(|t| PinSnapshot::from_text(&t)).unwrap_or_default();
        Ok(Self { pc: PolicyConfig::new()?, snapshot })
    }

    fn save(&self) -> std::io::Result<()> {
        paths::write_atomic(&paths::pins_file(), &self.snapshot.to_text())
    }

    fn pins_of(&self, pid: u32) -> Vec<RunningPin> {
        let mut out = Vec::new();
        for role in PinRole::ALL {
            if let Ok(Some(device)) = self.pc.get(pid, eRender, erole(role)) {
                if let Some(exe) = exe_path(pid) {
                    out.push(RunningPin { pid, exe, role, device });
                }
            }
        }
        out
    }

    fn release_list(&mut self, found: Vec<RunningPin>) -> std::io::Result<usize> {
        if found.is_empty() {
            return Ok(0);
        }
        let targets = self.snapshot.record_release(&found);
        self.save()?; // before touching any pin
        for (pid, role) in &targets {
            let _ = self.pc.set(*pid, eRender, erole(*role), "");
        }
        Ok(targets.len())
    }

    /// Saves and releases every running process's App Pins. Returns how many were released.
    pub fn release_all(&mut self) -> std::io::Result<usize> {
        let found: Vec<RunningPin> = pids().into_iter().flat_map(|p| self.pins_of(p)).collect();
        self.release_list(found)
    }

    /// While a release is active: release a newly started process's pins (also catches re-pins).
    pub fn release_pid(&mut self, pid: u32) -> std::io::Result<usize> {
        let found = self.pins_of(pid);
        self.release_list(found)
    }

    fn restore_for(&mut self, running: Vec<Running>) -> std::io::Result<usize> {
        let back = self.snapshot.take_for_running(&running);
        for (pid, role, device) in &back {
            let _ = self.pc.set(*pid, eRender, erole(*role), device);
        }
        if !back.is_empty() {
            self.save()?;
        }
        Ok(back.len())
    }

    /// Puts saved pins back on running processes; the rest stay pending.
    pub fn restore_all(&mut self) -> std::io::Result<usize> {
        let running = pids().into_iter().filter_map(|pid| exe_path(pid).map(|exe| Running { pid, exe })).collect();
        self.restore_for(running)
    }

    /// After a release has ended: re-pin a newly started process if its pins are pending.
    pub fn restore_pid(&mut self, pid: u32) -> std::io::Result<usize> {
        if self.snapshot.is_empty() {
            return Ok(0);
        }
        let running = exe_path(pid).map(|exe| vec![Running { pid, exe }]).unwrap_or_default();
        self.restore_for(running)
    }
}
