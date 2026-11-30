//! Where LiteTray keeps its files: %APPDATA%\LiteTray.
use std::path::{Path, PathBuf};

pub fn dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("LiteTray")
}

pub fn settings_file() -> PathBuf {
    dir().join("settings.ini")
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

/// With LITETRAY_LOG set, logs a backtrace for the first access violation (debugging aid).
pub fn install_crash_logger() {
    use windows::Win32::System::Diagnostics::Debug::{AddVectoredExceptionHandler, EXCEPTION_POINTERS};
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
