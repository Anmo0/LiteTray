//! Where LiteTray keeps its files: %APPDATA%\LiteTray.
use std::path::{Path, PathBuf};

pub fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("LiteTray")
}

pub fn settings_file() -> PathBuf {
    dir().join("settings.ini")
}

/// Extra battery devices the user (or their AI) describes (`litetray_core::custom_battery`).
pub fn batteries_file() -> PathBuf {
    dir().join(litetray_core::custom_battery::FILE_NAME)
}

/// App Pin snapshot saved by a Pin Release.
pub fn pins_file() -> PathBuf {
    dir().join("pins.txt")
}

/// Writes via a temp file and rename, so a crash never leaves a half-written file.
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

/// Debug log, written only when the LITETRAY_LOG environment variable is set.
pub fn log(msg: &str) {
    use std::io::Write;
    if std::env::var_os("LITETRAY_LOG").is_none() {
        return;
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir().join("log.txt")) {
        let _ = writeln!(f, "{msg}");
    }
}

/// Appends an entry to crash.txt (see `litetray_core::crash`). Best effort: a crash log that
/// can't be written must not turn into a second failure.
pub fn crash(what: &str) {
    use litetray_core::crash::{append_capped, entry, MAX_BYTES};
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
    let e = entry(secs, env!("CARGO_PKG_VERSION"), &thread, what);
    let file = crash_file();
    let old = std::fs::read_to_string(&file).unwrap_or_default();
    let _ = write_atomic(&file, &append_capped(&old, &e, MAX_BYTES));
    log(&format!("CRASH {what}"));
}

/// %APPDATA%\LiteTray\crash.txt: one entry per panic or unhandled exception, newest last.
pub fn crash_file() -> PathBuf {
    dir().join("crash.txt")
}

/// Always: a panic or an unhandled Windows exception leaves an entry in crash.txt (the release
/// build aborts on panic, so nothing else would). With LITETRAY_LOG set, also logs a backtrace
/// for the first access violation, even one that is handled later (debugging aid).
pub fn install_crash_logger() {
    use windows::Win32::System::Diagnostics::Debug::{AddVectoredExceptionHandler, SetUnhandledExceptionFilter, EXCEPTION_POINTERS};
    // panicked at <file>:<line>:<col>: <message>. Kept to the message and place: the release
    // build is stripped, so a backtrace would be addresses only.
    std::panic::set_hook(Box::new(|info| crash(&info.to_string())));
    unsafe extern "system" fn unhandled(info: *const EXCEPTION_POINTERS) -> i32 {
        let rec = unsafe { &*(*info).ExceptionRecord };
        let addr = rec.ExceptionAddress as usize;
        // As an offset into litetray.exe when it's ours, so it can be matched to a build.
        let base = unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(None) }.map(|h| h.0 as usize).unwrap_or(0);
        let place = if base != 0 && addr >= base && addr - base < 64 << 20 { format!("litetray.exe+0x{:x}", addr - base) } else { format!("0x{addr:x}") };
        crash(&format!("Windows exception 0x{:08X} at {place}", rec.ExceptionCode.0 as u32));
        0 // EXCEPTION_CONTINUE_SEARCH: Windows Error Reporting still sees it.
    }
    unsafe {
        SetUnhandledExceptionFilter(Some(unhandled));
    }
    unsafe extern "system" fn handler(info: *mut EXCEPTION_POINTERS) -> i32 {
        static ONCE: std::sync::Once = std::sync::Once::new();
        let code = (*(*info).ExceptionRecord).ExceptionCode.0 as u32;
        if code == 0xC0000005 {
            ONCE.call_once(|| {
                let addr = (*(*info).ExceptionRecord).ExceptionAddress;
                log(&format!("ACCESS VIOLATION at {addr:?}\n{}", std::backtrace::Backtrace::force_capture()));
            });
        }
        0 // EXCEPTION_CONTINUE_SEARCH
    }
    if std::env::var_os("LITETRAY_LOG").is_some() {
        unsafe {
            AddVectoredExceptionHandler(1, Some(handler));
        }
    }
}
