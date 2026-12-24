//! Updater thread: asks GitHub for the latest release, and on request downloads it, checks
//! its SHA-256 against the release's checksum file, swaps the exe and starts the new one.
//!
//! The swap: Windows lets a running exe be renamed, so litetray.exe becomes litetray.old.exe,
//! the download becomes litetray.exe, and the new process (started with `--after-update <pid>`)
//! waits for this one to exit and deletes the old file.

use litetray_core::lang::{fill, tr};
use litetray_core::update::{is_newer, parse_latest, parse_newest, parse_sha256_file, Release};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};

const LATEST_URL: &str = "https://api.github.com/repos/Anmo0/LiteTray/releases/latest";
/// Recent releases, pre-releases included (for test versions).
const RELEASES_URL: &str = "https://api.github.com/repos/Anmo0/LiteTray/releases?per_page=10";

pub enum Cmd {
    /// Ask GitHub now (the caller decides whether a check is due). `beta`: test versions too.
    Check { beta: bool },
    Install(Release),
    Quit,
}

#[derive(Debug)]
pub enum Event {
    /// The check ran (whatever its result): remember when.
    Checked { at: u64 },
    Available(Release),
    UpToDate,
    CheckFailed(String),
    Downloading(String),
    /// The new exe is in place and started: this process should exit now.
    Restarting(String),
    InstallFailed(String),
}

pub fn spawn(on: impl Fn(Event) + Send + 'static) -> Sender<Cmd> {
    let (tx, rx) = channel::<Cmd>();
    std::thread::Builder::new()
        .name("updater".into())
        .spawn(move || {
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    Cmd::Check { beta } => {
                        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                        match check(beta) {
                            Ok(Some(r)) => on(Event::Available(r)),
                            Ok(None) => on(Event::UpToDate),
                            Err(e) => on(Event::CheckFailed(e)),
                        }
                        on(Event::Checked { at: now });
                    }
                    Cmd::Install(r) => {
                        on(Event::Downloading(r.version.clone()));
                        match install(&r) {
                            Ok(()) => on(Event::Restarting(r.version.clone())),
                            Err(e) => on(Event::InstallFailed(e)),
                        }
                    }
                    Cmd::Quit => break,
                }
            }
        })
        .expect("updater thread");
    tx
}

/// Some(release) when GitHub's latest release (with `beta`, the newest one, test versions
/// included) is newer than this build.
fn check(beta: bool) -> Result<Option<Release>, String> {
    let url = if beta { RELEASES_URL } else { LATEST_URL };
    let body = crate::net::get(url, "application/vnd.github+json", 15_000)?;
    let text = String::from_utf8_lossy(&body);
    let r = if beta { parse_newest(&text) } else { parse_latest(&text) }.ok_or(tr("no usable release on GitHub"))?;
    Ok(is_newer(&r.version, env!("LT_VERSION")).then_some(r))
}

fn install(r: &Release) -> Result<(), String> {
    let sums = crate::net::get(&r.sha_url, "application/octet-stream", 15_000)?;
    let want = parse_sha256_file(&String::from_utf8_lossy(&sums)).ok_or(tr("the release's checksum file is unreadable"))?;
    let exe_bytes = crate::net::get(&r.exe_url, "application/octet-stream", 60_000)?;
    let got: String = Sha256::digest(&exe_bytes).iter().map(|b| format!("{b:02x}")).collect();
    if got != want {
        return Err(tr("the download doesn't match the release's checksum, so it wasn't installed").into());
    }
    if exe_bytes.len() < 1024 * 1024 || &exe_bytes[..2] != b"MZ" {
        return Err(tr("the download isn't a Windows program").into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (new, old) = sidecars(&exe);
    std::fs::write(&new, &exe_bytes).map_err(|e| fill("can't write next to LiteTray ({}); download it from the release page instead", &[&e]))?;
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(|e| {
        let _ = std::fs::remove_file(&new);
        fill("can't replace LiteTray ({})", &[&e])
    })?;
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe);
        return Err(fill("can't put the new version in place ({})", &[&e]));
    }
    std::process::Command::new(&exe)
        .args(["--after-update", &std::process::id().to_string()])
        .spawn()
        .map_err(|e| {
            let _ = std::fs::rename(&exe, &new);
            let _ = std::fs::rename(&old, &exe);
            fill("can't start the new version ({})", &[&e])
        })?;
    Ok(())
}

/// litetray.new.exe and litetray.old.exe next to the running exe.
fn sidecars(exe: &std::path::Path) -> (PathBuf, PathBuf) {
    let dir = exe.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    (dir.join("litetray.new.exe"), dir.join("litetray.old.exe"))
}

/// At startup: after an update, wait for the old process to exit; then remove the old exe.
pub fn finish_update(args: &[String]) {
    if let Some(pid) = args.iter().position(|a| a == "--after-update").and_then(|i| args.get(i + 1)).and_then(|p| p.parse::<u32>().ok()) {
        use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                let _ = WaitForSingleObject(h, 15_000);
                let _ = windows::Win32::Foundation::CloseHandle(h);
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        let (new, old) = sidecars(&exe);
        for _ in 0..10 {
            if !old.exists() || std::fs::remove_file(&old).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        let _ = std::fs::remove_file(new);
    }
}
