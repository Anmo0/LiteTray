//! Settings → General → "Measure how much LiteTray uses": samples LiteTray's own counters once a
//! minute for ten minutes while the PC is used as usual, then writes usage.txt (see
//! `litetray_core::usage`). Reads only this process; nothing leaves the PC.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use litetray_core::usage::{report, Sample};
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, GetGuiResources, GetProcessHandleCount, GetProcessTimes, GR_GDIOBJECTS, GR_USEROBJECTS};

pub const MINUTES: u64 = 10;
static RUNNING: AtomicBool = AtomicBool::new(false);

/// LiteTray's counters right now.
pub fn sample(start: Instant) -> Sample {
    let p = unsafe { GetCurrentProcess() };
    let mut s = Sample { at_ms: start.elapsed().as_millis() as u64, ..Sample::default() };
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
    s.threads = threads();
    s
}

fn threads() -> u32 {
    let pid = unsafe { GetCurrentProcessId() };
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
