//! Settings → General → "Measure how much LiteTray uses": samples LiteTray's own counters once a
//! minute for ten minutes while the PC is used as usual, then writes usage.txt (see
//! `litetray_core::usage`). Reads only this process; nothing leaves the PC.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use litetray_core::usage::{report, Sample};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, GetGuiResources, GetProcessHandleCount, GetProcessTimes, OpenProcess, GR_GDIOBJECTS, GR_USEROBJECTS, PROCESS_QUERY_LIMITED_INFORMATION};

pub const MINUTES: u64 = 10;
static RUNNING: AtomicBool = AtomicBool::new(false);

/// The process with LiteTray's windows while one is open (0: none), and the CPU time of those that
/// are gone.
static WINDOWS: AtomicU32 = AtomicU32::new(0);
static GONE: AtomicU64 = AtomicU64::new(0);

/// Counts the process with the windows in from now on.
pub fn with(pid: u32) {
    WINDOWS.store(pid, Ordering::Relaxed);
}

/// That process (still held by this handle) is gone.
pub fn without(p: HANDLE) {
    WINDOWS.store(0, Ordering::Relaxed);
    GONE.fetch_add(of(p, 0).cpu_100ns, Ordering::Relaxed);
}

/// LiteTray's counters right now, its windows included.
pub fn sample(start: Instant) -> Sample {
    let mut s = of(unsafe { GetCurrentProcess() }, unsafe { GetCurrentProcessId() });
    s.at_ms = start.elapsed().as_millis() as u64;
    s.cpu_100ns += GONE.load(Ordering::Relaxed);
    let other = WINDOWS.load(Ordering::Relaxed);
    if let Some(p) = Some(other).filter(|o| *o != 0).and_then(|o| unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, o) }.ok()) {
        let w = of(p, other);
        let _ = unsafe { CloseHandle(p) };
        s.cpu_100ns += w.cpu_100ns;
        s.working_set += w.working_set;
        s.private += w.private;
        s.handles += w.handles;
        s.gdi += w.gdi;
        s.user += w.user;
        s.threads += w.threads;
    }
    s
}

fn of(p: HANDLE, pid: u32) -> Sample {
    let mut s = Sample::default();
    let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    if unsafe { GetProcessTimes(p, &mut c, &mut e, &mut k, &mut u) }.is_ok() {
        let t = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
        s.cpu_100ns = t(k) + t(u);
    }
    let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
    if unsafe { GetProcessMemoryInfo(p, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, m.cb) }.is_ok() {
        s.working_set = m.WorkingSetSize as u64;
        s.private = m.PrivateUsage as u64;
    }
    let _ = unsafe { GetProcessHandleCount(p, &mut s.handles) };
    s.gdi = unsafe { GetGuiResources(p, GR_GDIOBJECTS) };
    s.user = unsafe { GetGuiResources(p, GR_USEROBJECTS) };
    s.threads = threads(pid);
    s
}

fn threads(pid: u32) -> u32 {
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) }) else { return 0 };
    let mut e = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
    let mut n = 0;
    let mut ok = unsafe { Thread32First(snap, &mut e) }.is_ok();
    while ok {
        if e.th32OwnerProcessID == pid {
            n += 1;
        }
        ok = unsafe { Thread32Next(snap, &mut e) }.is_ok();
    }
    let _ = unsafe { CloseHandle(snap) };
    n
}

/// A measurement is running.
pub fn running() -> bool {
    RUNNING.load(Ordering::Relaxed)
}

/// Starts a ten-minute measurement on its own thread, unless one is already running (then
/// false). `done` gets the report when it's over.
pub fn start(done: impl FnOnce(String) + Send + 'static) -> bool {
    if RUNNING.swap(true, Ordering::AcqRel) {
        return false;
    }
    let spawned = std::thread::Builder::new().name("usage".into()).spawn(move || {
        let start = Instant::now();
        let mut samples = vec![sample(start)];
        for _ in 0..MINUTES {
            std::thread::sleep(Duration::from_secs(60));
            samples.push(sample(start));
        }
        let cores = std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1);
        RUNNING.store(false, Ordering::Release);
        done(report(env!("LT_VERSION"), cores, &samples));
    });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::Release);
        return false;
    }
    true
}
