//! Wallpaper snapshot: photographs what Wallpaper Engine shows on each monitor and sets it as
//! that monitor's Windows wallpaper, so the desktop keeps the picture when Wallpaper Engine is off.
//!
//! Runs in a short-lived child process (`litetray.exe --wallpaper-snapshot`), so the Direct3D
//! and capture DLLs never load into the resident tray process.

use crate::capture;
use std::path::PathBuf;
use std::time::Duration;
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper, DWPOS_FILL};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, FindWindowW, GetWindowRect, IsWindowVisible, ShowWindow, SW_HIDE, SW_SHOWNA};

/// Exit codes of the child process.
pub const OK: i32 = 0;
pub const NOTHING_RENDERED: i32 = 2;
pub const FAILED: i32 = 3;

pub fn dir() -> PathBuf {
    crate::paths::dir().join("wallpaper")
}

/// Hides the desktop icons while alive, so the photo is the wallpaper alone.
struct IconsHidden(Option<HWND>);

impl IconsHidden {
    fn new(progman: HWND) -> Self {
        unsafe {
            match FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), PCWSTR::null()) {
                Ok(v) if IsWindowVisible(v).as_bool() => {
                    let _ = ShowWindow(v, SW_HIDE);
                    Self(Some(v))
                }
                _ => Self(None),
            }
        }
    }
}

impl Drop for IconsHidden {
    fn drop(&mut self) {
        if let Some(v) = self.0 {
            unsafe {
                let _ = ShowWindow(v, SW_SHOWNA);
            }
        }
    }
}

/// The child process body. Returns an exit code.
pub fn snapshot() -> i32 {
    match run() {
        Ok(true) => OK,
        Ok(false) => NOTHING_RENDERED,
        Err(e) => {
            crate::paths::log(&format!("wallpaper snapshot: {e}"));
            FAILED
        }
    }
}

/// Takes and sets the snapshot; Ok(false) when nothing was rendered.
pub fn run() -> windows::core::Result<bool> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        // Wallpaper Engine draws into a child of Progman; only top-level windows can be captured.
        let progman = FindWindowW(w!("Progman"), PCWSTR::null())?;
        let mut origin = RECT::default();
        GetWindowRect(progman, &mut origin)?;
        let frame = {
            let _hidden = IconsHidden::new(progman);
            std::thread::sleep(Duration::from_millis(300)); // let the compositor drop the icons
            capture::window(progman)?
        };
        let wp: IDesktopWallpaper = CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL)?;
        let _ = std::fs::create_dir_all(dir());
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let mut set = 0;
        let mut keep = Vec::new();
        for i in 0..wp.GetMonitorDevicePathCount()? {
            let id = wp.GetMonitorDevicePathAt(i)?;
            // The list also holds monitors seen before but not attached now; they have no rect.
            let Ok(r) = wp.GetMonitorRECT(PCWSTR(id.0)) else { continue };
            let part = frame.crop(r.left - origin.left, r.top - origin.top, (r.right - r.left) as u32, (r.bottom - r.top) as u32);
            if part.width == 0 || part.height == 0 || part.is_blank() {
                continue; // that monitor's wallpaper isn't drawn (paused or covered by a game)
            }
            // A new name each time: Windows caches wallpapers by path.
            let file = dir().join(format!("monitor{i}-{stamp}.bmp"));
            if part.save_bmp(&file).is_err() {
                continue;
            }
            if let Err(e) = wp.SetWallpaper(PCWSTR(id.0), &HSTRING::from(file.as_os_str())) {
                crate::paths::log(&format!("wallpaper snapshot: monitor {i}: {e}"));
                let _ = std::fs::remove_file(&file);
                continue;
            }
            keep.push(file);
            set += 1;
        }
        if set > 0 {
            let _ = wp.SetPosition(DWPOS_FILL);
            // Older photos of monitors that got a new one are no longer referenced.
            if let Ok(rd) = std::fs::read_dir(dir()) {
                for e in rd.flatten() {
                    let p = e.path();
                    let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    let mon = n.split('-').next().unwrap_or("");
                    let replaced = keep.iter().any(|k| k.file_name().and_then(|n| n.to_str()).is_some_and(|kn| kn.split('-').next() == Some(mon)));
                    if n.ends_with(".bmp") && replaced && !keep.contains(&p) {
                        let _ = std::fs::remove_file(p);
                    }
                }
            }
        }
        Ok(set > 0)
    }
}
