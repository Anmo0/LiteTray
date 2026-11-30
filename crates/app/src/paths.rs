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
