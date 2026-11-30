//! Keeper thread: keeps TranslucentTB running, and keeps Wallpaper Engine's wallpaper as the
//! Windows wallpaper (via a `--wallpaper-snapshot` child process) so that turning Wallpaper
//! Engine off leaves the same picture instead of the black default.
//!
//! It wakes every 10 s and only looks at the process list (and Wallpaper Engine's config when
//! that runs), so its cost is a process snapshot per wake.

use litetray_core::keeper::{we_selection, RestartGuard};
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

const TTB_FAMILY: &str = "28017CharlesMilette.TranslucentTB_v826wp6bftszj";
const TICK: Duration = Duration::from_secs(10);
/// TranslucentTB starts itself at sign-in; give it time before stepping in.
const STARTUP_GRACE: Duration = Duration::from_secs(45);
/// While Wallpaper Engine runs, look more often so a new pick is caught within a couple of seconds.
const TICK_WE: Duration = Duration::from_secs(2);
/// A new wallpaper needs a moment to load before it's photographed.
const SETTLE: Duration = Duration::from_secs(5);
const RETRY: Duration = Duration::from_secs(15);

pub enum Cmd {
    /// New on/off switches (TranslucentTB, wallpaper).
    Set { ttb: bool, wallpaper: bool },
    /// Explorer restarted (TaskbarCreated): TranslucentTB gets a fresh set of restarts.
    ExplorerRestarted,
    Quit,
}

#[derive(Debug)]
pub enum Event {
    TtbRestarted,
    /// TranslucentTB keeps closing: restarting Explorer usually clears its stuck helper.
    TtbGaveUp,
    WallpaperSaved,
}

pub fn spawn(ttb: bool, wallpaper: bool, on: impl Fn(Event) + Send + 'static) -> Sender<Cmd> {
    let (tx, rx) = channel::<Cmd>();
    std::thread::Builder::new()
        .name("keeper".into())
        .spawn(move || {
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            let (mut ttb, mut wallpaper) = (ttb, wallpaper);
            let born = Instant::now();
            let mut guard = RestartGuard::default();
            let mut ttb_up_since: Option<Instant> = None;
            let mut wp = WallpaperState::default();
            let mut last_full = Instant::now();
            loop {
                match rx.recv_timeout(if wallpaper { TICK_WE } else { TICK }) {
                    Ok(Cmd::Set { ttb: t, wallpaper: w }) => {
                        ttb = t;
                        wallpaper = w;
                    }
                    Ok(Cmd::ExplorerRestarted) => guard.reset(),
                    Ok(Cmd::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {}
                }
                // The full process list every 10 s; Wallpaper Engine is spotted by its window,
                // a cheap lookup, on every 2 s wake.
                let full = last_full.elapsed() >= TICK;
                let procs = if full {
                    last_full = Instant::now();
                    processes()
                } else {
                    Vec::new()
                };
                if full && ttb && born.elapsed() > STARTUP_GRACE && ttb_installed() {
                    if procs.iter().any(|(n, _)| n == "translucenttb.exe") {
                        // Running steadily for a while: forget earlier restarts.
                        let since = *ttb_up_since.get_or_insert_with(Instant::now);
                        if since.elapsed() > Duration::from_secs(600) && !guard.gave_up() {
                            guard.reset();
                        }
                    } else {
                        ttb_up_since = None;
                        let was_given_up = guard.gave_up();
                        if guard.attempt(born.elapsed().as_secs()) {
                            match start_ttb() {
                                Ok(()) => on(Event::TtbRestarted),
                                Err(e) => crate::paths::log(&format!("keeper: TranslucentTB start failed: {e}")),
                            }
                        } else if !was_given_up {
                            on(Event::TtbGaveUp);
                        }
                    }
                }
                let we = if wallpaper { we_pid() } else { None };
                if let (true, Some(pid)) = (wallpaper, we) {
                    if wp.tick(pid) {
                        on(Event::WallpaperSaved);
                    }
                }
            }
        })
        .expect("keeper thread");
    tx
}

/// Wallpaper Engine tracking: photograph once each time it starts and each time its config
/// changes (a new pick, or a property such as colour), after the wallpaper settles.
#[derive(Default)]
struct WallpaperState {
    /// What was last photographed: "pid|config modified time|selection".
    done: Option<String>,
    pending: Option<(String, Instant)>,
    retry_at: Option<Instant>,
    tries: u32,
}

impl WallpaperState {
    /// True when a snapshot was taken and set.
    fn tick(&mut self, pid: u32) -> bool {
        let Some(cfg) = exe_dir(pid).map(|d| d.join("config.json")) else { return false };
        let modified = std::fs::metadata(&cfg).and_then(|m| m.modified()).ok();
        let Some(sel) = std::fs::read_to_string(&cfg).ok().and_then(|t| we_selection(&t, &std::env::var("USERNAME").unwrap_or_default())) else {
            return false;
        };
        let key = format!("{pid}|{modified:?}|{sel}");
        if self.done.as_deref() == Some(key.as_str()) {
            self.pending = None;
            return false;
        }
        match &self.pending {
            Some((p, _)) if *p == key => {}
            _ => {
                self.pending = Some((key, Instant::now()));
                self.retry_at = None;
                self.tries = 0;
                return false;
            }
        }
        let since = self.pending.as_ref().map(|(_, t)| *t).unwrap();
        if since.elapsed() < SETTLE || self.retry_at.is_some_and(|r| Instant::now() < r) || self.tries >= 5 {
            return false;
        }
        self.tries += 1;
        let code = std::env::current_exe().ok().and_then(|exe| {
            use std::os::windows::process::CommandExt;
            std::process::Command::new(exe).arg("--wallpaper-snapshot").creation_flags(0x0800_0000).status().ok()
        });
        if code.and_then(|c| c.code()) == Some(crate::wallpaper::OK) {
            self.done = self.pending.take().map(|(k, _)| k);
            true
        } else {
            crate::paths::log(&format!("keeper: wallpaper snapshot not taken ({code:?}), retrying soon"));
            self.retry_at = Some(Instant::now() + RETRY);
            false
        }
    }
}
/// Wallpaper Engine's process, found through its (hidden) tray window.
fn we_pid() -> Option<u32> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
    unsafe {
        let h = FindWindowW(windows::core::w!("WPETrayWindow"), windows::core::PCWSTR::null()).ok()?;
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        (pid != 0).then_some(pid)
    }
}

fn ttb_installed() -> bool {
    std::env::var("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Packages").join(TTB_FAMILY).is_dir()).unwrap_or(false)
}

fn start_ttb() -> windows::core::Result<()> {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER};
    use windows::Win32::UI::Shell::{ApplicationActivationManager, IApplicationActivationManager, AO_NONE};
    unsafe {
        let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)?;
        let aumid = windows::core::HSTRING::from(format!("{TTB_FAMILY}!TranslucentTB"));
        m.ActivateApplication(&aumid, None, AO_NONE)?;
    }
    Ok(())
}

/// Lower-case exe names and pids of running processes.
fn processes() -> Vec<(String, u32)> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let n = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len())]).to_lowercase();
            out.push((n, e.th32ProcessID));
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);
    }
    out
}

/// Folder of a process's exe (Wallpaper Engine keeps config.json beside it).
fn exe_dir(pid: u32) -> Option<PathBuf> {
    use windows::Win32::System::Threading::*;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len);
        let _ = windows::Win32::Foundation::CloseHandle(h);
        r.ok()?;
        PathBuf::from(String::from_utf16_lossy(&buf[..len as usize])).parent().map(|p| p.to_path_buf())
    }
}
