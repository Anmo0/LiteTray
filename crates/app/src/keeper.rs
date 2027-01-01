//! Keeper thread: keeps TranslucentTB running, and keeps Wallpaper Engine's wallpaper as the
//! Windows wallpaper (via a `--wallpaper-snapshot` child process) so that turning Wallpaper
//! Engine off leaves the same picture instead of the black default.
//!
//! It holds a handle to each process it watches. Windows tells it the moment TranslucentTB
//! exits (a thread-pool wait), so it can restart it at once without polling, and when a file in
//! Wallpaper Engine's folder changed, as its config does with each new wallpaper. The process list
//! is read only while it is still looking for a program (and then only the names of processes that
//! are new since the last look), and Wallpaper Engine's config only when the file changed. With
//! all found and watched, it wakes by itself every ten minutes; with one of them not in use, once a
//! minute.

use litetray_core::keeper::{we_selection, RestartGuard};
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_LAST_WRITE};
use windows::Win32::System::Threading::{OpenProcess, RegisterWaitForSingleObject, UnregisterWaitEx, WaitForSingleObject, INFINITE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WT_EXECUTEONLYONCE};

const TTB_FAMILY: &str = "28017CharlesMilette.TranslucentTB_v826wp6bftszj";
/// While looking for a program (or waiting for a new wallpaper to settle).
const TICK: Duration = Duration::from_secs(10);
/// When every program it cares about is found and watched, and Windows tells of all that matters.
const QUIET_TICK: Duration = Duration::from_secs(600);
/// When it is all found, but something of it has to be looked at.
const SLOW_TICK: Duration = Duration::from_secs(60);
/// Wallpaper Engine is looked for on every `TICK` this long, then on every `SLOW_TICK`.
const LOOK_LONG: Duration = Duration::from_secs(600);
/// TranslucentTB starts itself at sign-in; give it time before stepping in.
const STARTUP_GRACE: Duration = Duration::from_secs(45);
/// A new wallpaper needs a moment to load before it's photographed.
const SETTLE: Duration = Duration::from_secs(10);
const RETRY: Duration = Duration::from_secs(60);

pub enum Cmd {
    /// New on/off switches (TranslucentTB, wallpaper).
    Set { ttb: bool, wallpaper: bool },
    /// Explorer restarted (TaskbarCreated): TranslucentTB gets a fresh set of restarts.
    ExplorerRestarted,
    /// A watched process exited, or a watched folder changed (sent from the thread pool).
    Exited,
    Quit,
}

#[derive(Debug)]
pub enum Event {
    TtbRestarted,
    /// TranslucentTB keeps closing: restarting Explorer usually clears its stuck helper.
    TtbGaveUp,
    WallpaperSaved,
}

/// Monotonic generation so a superseded keeper (e.g. one that was blocked inside a snapshot child
/// when the user toggled the integration off and back on) exits immediately instead of racing.
static KEEPER_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn spawn(ttb: bool, wallpaper: bool, born: Instant, on: impl Fn(Event) + Send + 'static) -> Sender<Cmd> {
    let gen = KEEPER_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    let (tx, rx) = channel::<Cmd>();
    // For exit waits. The app always sends `Cmd::Quit` on the way out, so this copy doesn't keep
    // the thread alive.
    let own_tx = tx.clone();
    std::thread::Builder::new()
        .name("keeper".into())
        .spawn(move || {
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            let (mut ttb, mut wallpaper) = (ttb, wallpaper);
            let mut guard = RestartGuard::default();
            let mut ttb_up_since: Option<Instant> = None;
            let mut wp = WallpaperState::load();
            // Both with an exit wait (it sends `Cmd::Exited`).
            let mut ttb_proc: Option<Watched> = None;
            let mut we_proc: Option<Watched> = None;
            let mut we_folder = Folder::default();
            let mut finder = Finder::default();
            // Since when it looks for a program without finding it.
            let mut looking: Option<Instant> = None;
            let mut wait = TICK;
            loop {
                if KEEPER_GEN.load(std::sync::atomic::Ordering::SeqCst) != gen {
                    break;
                }
                match rx.recv_timeout(wait) {
                    Ok(Cmd::Set { ttb: t, wallpaper: w }) => {
                        ttb = t;
                        wallpaper = w;
                    }
                    Ok(Cmd::ExplorerRestarted) => guard.reset(),
                    Ok(Cmd::Exited) | Err(RecvTimeoutError::Timeout) => {}
                    Ok(Cmd::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                }
                if KEEPER_GEN.load(std::sync::atomic::Ordering::SeqCst) != gen {
                    break;
                }
                ttb_proc = ttb_proc.filter(|p| ttb && p.alive());
                we_proc = we_proc.filter(|p| wallpaper && p.alive());
                if we_proc.is_none() {
                    // A folder someone listens to can't be deleted, say when it's uninstalled.
                    we_folder = Folder::default();
                }
                let want_ttb = ttb && born.elapsed() > STARTUP_GRACE && ttb_installed();
                let look_ttb = want_ttb && ttb_proc.is_none();
                let look_we = wallpaper && we_proc.is_none();
                let procs = if look_ttb || look_we { finder.look() } else { Vec::new() };
                // Found running but the handle couldn't be opened: fall back to the process list.
                let mut ttb_unwatched = false;
                if want_ttb {
                    if ttb_proc.is_none() {
                        if let Some(&(_, pid)) = procs.iter().find(|(n, _)| n == "translucenttb.exe") {
                            ttb_proc = Watched::open(pid, Some(own_tx.clone()));
                            ttb_unwatched = ttb_proc.is_none();
                        }
                    }
                    if ttb_proc.is_some() || ttb_unwatched {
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
                                // The next wake (10 s) finds the new process in the list and watches
                                // it; the id ActivateApplication returns may be a short-lived launcher.
                                Ok(()) => on(Event::TtbRestarted),
                                Err(e) => crate::paths::log(&format!("keeper: TranslucentTB start failed: {e}")),
                            }
                        } else if !was_given_up {
                            on(Event::TtbGaveUp);
                        }
                    }
                }
                if wallpaper {
                    if we_proc.is_none() {
                        we_proc = procs.iter().find(|(n, _)| n == "wallpaper64.exe" || n == "wallpaper32.exe").and_then(|&(_, pid)| Watched::open(pid, Some(own_tx.clone())));
                    }
                    if let Some(p) = &we_proc {
                        if let Some(dir) = exe_dir(p.pid) {
                            we_folder.watch(&dir, &own_tx);
                            let seen = wp.seen.as_ref().map(|s| s.0);
                            if wp.tick(&dir.join("config.json")) {
                                on(Event::WallpaperSaved);
                            }
                            we_folder.told(seen != wp.seen.as_ref().map(|s| s.0));
                        }
                    }
                }
                // Poll quickly only while something is still being looked for or waited on.
                let ttb_settled = !want_ttb || ttb_proc.is_some() || guard.gave_up();
                let we_settled = !wallpaper || (we_proc.is_some() && !wp.busy());
                let starting = born.elapsed() <= STARTUP_GRACE && ttb;
                let settled = ttb_settled && we_settled && !starting && !ttb_unwatched;
                // A program that isn't used at the moment is looked for once a minute as well.
                let we_missing = wallpaper && we_proc.is_none();
                looking = looking.filter(|_| we_missing).or(we_missing.then(Instant::now));
                let missing_long = ttb_settled && !starting && !ttb_unwatched && looking.is_some_and(|t| t.elapsed() > LOOK_LONG);
                // Nothing is left to look at: every monitored process has an exit wait, and
                // Wallpaper Engine's folder is watched too.
                let ttb_notified = ttb_proc.as_ref().is_some_and(Watched::notified);
                let we_notified = we_proc.as_ref().is_some_and(Watched::notified);
                let told = (!ttb || ttb_notified) && (!wallpaper || (we_notified && we_folder.watched()));
                wait = if settled && told { QUIET_TICK } else if settled || missing_long { SLOW_TICK } else { TICK };
            }
        })
        .expect("keeper thread");
    tx
}

/// Has Windows send `Cmd::Exited` from its thread pool, once, when a handle is signalled.
struct Signal {
    wait: HANDLE,
    /// The boxed sender (freed after the wait is unregistered).
    ctx: *mut Sender<Cmd>,
}

unsafe extern "system" fn on_signal(ctx: *mut core::ffi::c_void, _timed_out: bool) {
    let tx = unsafe { &*(ctx as *const Sender<Cmd>) };
    let _ = tx.send(Cmd::Exited);
}

impl Signal {
    fn of(handle: HANDLE, tx: Sender<Cmd>) -> Option<Self> {
        let ctx = Box::into_raw(Box::new(tx));
        let mut wait = HANDLE::default();
        match unsafe { RegisterWaitForSingleObject(&mut wait, handle, Some(on_signal), Some(ctx as *const _), INFINITE, WT_EXECUTEONLYONCE) } {
            Ok(()) => Some(Signal { wait, ctx }),
            Err(_) => {
                drop(unsafe { Box::from_raw(ctx) });
                None
            }
        }
    }
}

impl Drop for Signal {
    fn drop(&mut self) {
        unsafe {
            // INVALID_HANDLE_VALUE: return only once a running callback has finished, so the
            // sender it uses can be freed.
            let _ = UnregisterWaitEx(self.wait, Some(INVALID_HANDLE_VALUE));
            drop(Box::from_raw(self.ctx));
        }
    }
}

fn signalled(handle: HANDLE) -> bool {
    unsafe { WaitForSingleObject(handle, 0) == WAIT_OBJECT_0 }
}

/// A process the keeper holds a handle to.
struct Watched {
    pid: u32,
    /// Tells when it ends, if that matters. Goes before the handle it waits on.
    exit: Option<Signal>,
    handle: HANDLE,
}

impl Watched {
    fn open(pid: u32, on_exit_tx: Option<Sender<Cmd>>) -> Option<Self> {
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        Some(Watched { pid, exit: on_exit_tx.and_then(|tx| Signal::of(handle, tx)), handle })
    }

    fn alive(&self) -> bool {
        !signalled(self.handle)
    }

    fn notified(&self) -> bool {
        self.exit.is_some()
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        self.exit = None;
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

/// How often in a row the folder may change without a new wallpaper before it isn't worth hearing.
const IDLE_NEWS: u32 = 20;

/// Wallpaper Engine's folder: Windows tells when a file in it was written.
#[derive(Default)]
struct Folder {
    dir: PathBuf,
    change: Option<HANDLE>,
    signal: Option<Signal>,
    /// It told of something at this wake; how often that was for nothing.
    news: bool,
    idle: u32,
}

impl Folder {
    /// Watches `dir` from now on; whatever changed until now is to be read after this.
    fn watch(&mut self, dir: &std::path::Path, tx: &Sender<Cmd>) {
        if self.dir != dir {
            self.close();
            (self.dir, self.idle) = (dir.to_path_buf(), 0);
            self.change = unsafe { FindFirstChangeNotificationW(&HSTRING::from(dir.as_os_str()), false, FILE_NOTIFY_CHANGE_LAST_WRITE) }.ok();
        }
        let Some(change) = self.change else { return };
        self.news = signalled(change);
        if self.news {
            self.signal = None;
            if unsafe { FindNextChangeNotification(change) }.is_err() || self.idle >= IDLE_NEWS {
                return self.close();
            }
        }
        if self.signal.is_none() {
            self.signal = Signal::of(change, tx.clone());
        }
    }

    /// Whether what it told of was a changed config.
    fn told(&mut self, useful: bool) {
        self.idle = if useful { 0 } else { self.idle + self.news as u32 };
    }

    fn watched(&self) -> bool {
        self.signal.is_some()
    }

    fn close(&mut self) {
        self.signal = None;
        if let Some(c) = self.change.take() {
            let _ = unsafe { FindCloseChangeNotification(c) };
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        self.close();
    }
}

/// Wallpaper Engine selection tracking: photograph a selection once, after it settles.
struct WallpaperState {
    /// The selection last photographed (kept on disk so a restart doesn't redo it).
    done: Option<String>,
    pending: Option<(String, Instant)>,
    retry_at: Option<Instant>,
    tries: u32,
    /// config.json's last-modified time and the selection read from it then, so an unchanged
    /// file isn't read and parsed again on every wake.
    seen: Option<(std::time::SystemTime, Option<String>)>,
}

impl WallpaperState {
    fn state_file() -> PathBuf {
        crate::wallpaper::dir().join("selection.txt")
    }

    fn load() -> Self {
        let done = std::fs::read_to_string(Self::state_file()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        Self { done, pending: None, retry_at: None, tries: 0, seen: None }
    }

    /// A new selection is waiting to settle or to be retried.
    fn busy(&self) -> bool {
        self.pending.is_some() && self.tries < 5
    }

    fn selection(&mut self, cfg: &std::path::Path) -> Option<String> {
        let modified = std::fs::metadata(cfg).and_then(|m| m.modified()).ok();
        if let (Some(m), Some((seen_m, sel))) = (modified, &self.seen) {
            if m == *seen_m {
                return sel.clone();
            }
        }
        let sel = std::fs::read_to_string(cfg).ok().and_then(|t| we_selection(&t, &std::env::var("USERNAME").unwrap_or_default()));
        self.seen = modified.map(|m| (m, sel.clone()));
        sel
    }

    /// True when a snapshot was taken and set.
    fn tick(&mut self, cfg: &std::path::Path) -> bool {
        let Some(sel) = self.selection(cfg) else {
            return false;
        };
        if self.done.as_deref() == Some(sel.as_str()) {
            self.pending = None;
            return false;
        }
        match &self.pending {
            Some((p, _)) if *p == sel => {}
            _ => {
                self.pending = Some((sel, Instant::now()));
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
            let _ = crate::paths::write_atomic(&Self::state_file(), &sel);
            self.done = Some(sel);
            self.pending = None;
            true
        } else {
            crate::paths::log(&format!("keeper: wallpaper snapshot not taken ({code:?}), retrying later"));
            self.retry_at = Some(Instant::now() + RETRY);
            false
        }
    }
}

pub fn ttb_installed() -> bool {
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

/// The programs the keeper looks for (lower case).
const WANTED: [&str; 3] = ["translucenttb.exe", "wallpaper64.exe", "wallpaper32.exe"];
/// Everything is read afresh this often, in case a number went to another program between looks.
const FULL_LOOK: Duration = Duration::from_secs(300);

/// Finds the wanted programs among the running ones. The list with names takes Windows about
/// 15 ms with several hundred processes; the list of numbers next to nothing, so names are asked
/// for only when a number is new.
#[derive(Default)]
struct Finder {
    /// Sorted.
    known: Vec<u32>,
    found: Vec<(String, u32)>,
    full: Option<Instant>,
}

impl Finder {
    /// The wanted programs that run now: lower-case exe name and process id.
    fn look(&mut self) -> Vec<(String, u32)> {
        let now = pids();
        if !now.is_empty() && self.full.is_some_and(|t| t.elapsed() < FULL_LOOK) {
            let mut incremental = Vec::new();
            let mut dead = Vec::new();
            let mut need_full = false;
            for &p in &now {
                if self.known.binary_search(&p).is_ok() {
                    continue;
                }
                match crate::audio::exe_path_checked(p) {
                    crate::audio::ExeLookup::Path(path) => {
                        if let Some(name) = path.rsplit('\\').next() {
                            incremental.push((name.to_lowercase(), p));
                        } else {
                            need_full = true;
                            break;
                        }
                    }
                    // Process exited between EnumProcesses and OpenProcess: do not fall back to
                    // Toolhelp, and do not record the dead PID in `known` so a quick reuse is seen.
                    crate::audio::ExeLookup::NotFound => dead.push(p),
                    crate::audio::ExeLookup::Unknown => {
                        need_full = true;
                        break;
                    }
                }
            }
            if !need_full {
                self.found.retain(|(_, p)| now.binary_search(p).is_ok());
                self.found.extend(incremental);
                self.known = now;
                if !dead.is_empty() {
                    self.known.retain(|p| !dead.contains(p));
                }
                self.found.retain(|(n, _)| WANTED.contains(&n.as_str()));
                return self.found.clone();
            }
        }
        self.found = processes();
        self.known = self.found.iter().map(|(_, p)| *p).collect();
        self.known.sort_unstable();
        self.full = Some(Instant::now());
        self.found.retain(|(n, _)| WANTED.contains(&n.as_str()));
        self.found.clone()
    }
}

/// The process ids of everything that runs, sorted. Empty if Windows doesn't say.
pub(crate) fn pids() -> Vec<u32> {
    let mut v = vec![0u32; 2048];
    loop {
        let size = (v.len() * 4) as u32;
        let mut got = 0;
        if unsafe { windows::Win32::System::ProcessStatus::EnumProcesses(v.as_mut_ptr(), size, &mut got) }.is_err() {
            return Vec::new();
        }
        if got < size {
            v.truncate(got as usize / 4);
            v.sort_unstable();
            return v;
        }
        v.resize(v.len() * 2, 0);
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_lists_name_the_same_processes() {
        let me = std::process::id();
        assert!(pids().binary_search(&me).is_ok());
        let (name, _) = processes().into_iter().find(|(_, p)| *p == me).unwrap();
        assert!(crate::audio::exe_path(me).unwrap().to_lowercase().ends_with(&format!("\\{name}")));
    }

    #[test]
    fn a_new_config_is_told_and_endless_news_is_not() {
        let dir = std::env::temp_dir().join(format!("litetray-folder-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, rx) = channel();
        let mut f = Folder::default();
        f.watch(&dir, &tx);
        assert!(f.watched() && rx.recv_timeout(Duration::from_millis(300)).is_err());
        for _ in 0..2 {
            std::fs::write(dir.join("config.json"), "{}").unwrap();
            assert!(matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(Cmd::Exited)));
            f.watch(&dir, &tx);
            f.told(true);
            assert!(f.watched() && f.idle == 0);
        }
        for i in 0..60 {
            std::fs::write(dir.join("log.txt"), i.to_string()).unwrap();
            std::thread::sleep(Duration::from_millis(30));
            f.watch(&dir, &tx);
            f.told(false);
        }
        assert!(!f.watched());
        drop(f);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_program_is_found_when_it_starts_and_gone_when_it_ends() {
        // A stand-in that only waits, under a wanted name.
        let dir = std::env::temp_dir().join(format!("litetray-finder-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("wallpaper32.exe");
        let windows = std::env::var("SystemRoot").unwrap();
        std::fs::copy(PathBuf::from(windows).join(r"System32\PING.EXE"), &exe).unwrap();
        let mut f = Finder::default();
        f.look();
        let mut child = std::process::Command::new(&exe).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let mine = |v: Vec<(String, u32)>, id: u32| v.contains(&("wallpaper32.exe".to_string(), id));
        let started = mine(f.look(), child.id());
        let kept = mine(f.look(), child.id());
        let _ = child.kill();
        let _ = child.wait();
        // Windows may list a process for a moment after it has ended.
        let ended = (0..100).any(|_| {
            let gone = !mine(f.look(), child.id());
            if !gone {
                std::thread::sleep(Duration::from_millis(30));
            }
            gone
        });
        let _ = std::fs::remove_dir_all(&dir);
        assert!(started && kept && ended, "started {started}, kept {kept}, ended {ended}");
    }
}
