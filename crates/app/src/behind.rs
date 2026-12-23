//! What lies on the screen behind one window, without hiding that window from anyone: screenshots,
//! recordings and OBS keep seeing it. Uses Windows' Magnification API, which can leave a window
//! out of the picture it makes for its caller alone.
//!
//! LiteTray itself never loads it: magnification.dll keeps the memory of every picture (14 MB for
//! a maximized window) until its process ends, and has crashed. So each look is a short-lived
//! child process, `litetray.exe --look-behind`, which writes the shrunk pictures to its output.

use std::cell::RefCell;
use windows::core::{s, w, BOOL, PCSTR, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromRect, HRGN, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::Magnification::{MagImageScalingCallback, MAGIMAGEHEADER, MW_FILTERMODE_EXCLUDE};
use windows::Win32::UI::WindowsAndMessaging::*;

type OnOff = unsafe extern "system" fn() -> BOOL;
type SetSource = unsafe extern "system" fn(HWND, RECT) -> BOOL;
type SetFilter = unsafe extern "system" fn(HWND, u32, i32, *mut HWND) -> BOOL;
type SetCallback = unsafe extern "system" fn(HWND, MagImageScalingCallback) -> BOOL;

/// The child process's first argument.
pub const ARG: &str = "--look-behind";

/// The parts of the screen as if `hide` weren't there, shrunk by `cell` each way (0x00RRGGBB, top
/// row first), taken by a child process. Every part has to lie on one monitor. None for a part
/// that couldn't be seen; empty when nothing could.
pub fn look(hide: HWND, cell: i32, parts: &[RECT]) -> Vec<Option<Vec<u32>>> {
    use std::os::windows::process::CommandExt;
    if parts.is_empty() {
        return Vec::new();
    }
    let Ok(exe) = std::env::current_exe() else { return Vec::new() };
    let numbers = [hide.0 as i64, cell as i64].into_iter().chain(parts.iter().flat_map(|r| [r.left, r.top, r.right, r.bottom].map(i64::from)));
    let out = std::process::Command::new(exe).arg(ARG).args(numbers.map(|n| n.to_string())).creation_flags(0x0800_0000).output(); // no console
    out.ok().filter(|o| o.status.success()).and_then(|o| unpack(&o.stdout)).filter(|v| v.len() == parts.len()).unwrap_or_default()
}

/// The child process body: `args` follow `ARG`. Returns an exit code.
pub fn child(args: &[String]) -> i32 {
    use std::io::Write;
    let n: Vec<i64> = args.iter().filter_map(|a| a.parse().ok()).collect();
    if n.len() != args.len() || n.len() < 6 || (n.len() - 2) % 4 != 0 || n[1] < 1 {
        return 2;
    }
    let Some(lens) = Lens::new() else { return 1 };
    let looks: Vec<_> = n[2..].chunks(4).map(|r| lens.look(RECT { left: r[0] as i32, top: r[1] as i32, right: r[2] as i32, bottom: r[3] as i32 }, n[1] as i32, HWND(n[0] as isize as _))).collect();
    match std::io::stdout().write_all(&pack(&looks)) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// Each picture as its number of pixels (0: none) and the pixels.
fn pack(looks: &[Option<Vec<u32>>]) -> Vec<u8> {
    looks.iter().flat_map(|l| { let px = l.as_deref().unwrap_or_default(); std::iter::once(px.len() as u32).chain(px.iter().copied()) }).flat_map(u32::to_le_bytes).collect()
}

/// None when it was cut off.
fn unpack(bytes: &[u8]) -> Option<Vec<Option<Vec<u32>>>> {
    let mut words = bytes.chunks(4).map(|b| b.try_into().ok().map(u32::from_le_bytes));
    let mut looks = Vec::new();
    while let Some(n) = words.next() {
        let n = n? as usize;
        let px: Vec<u32> = words.by_ref().take(n).collect::<Option<_>>()?;
        if px.len() != n {
            return None;
        }
        looks.push((n > 0).then_some(px));
    }
    Some(looks)
}

struct Lens {
    dll: HMODULE,
    off: OnOff,
    source: SetSource,
    filter: SetFilter,
    callback: SetCallback,
}

thread_local! {
    /// The cell size asked for, and the picture that came.
    static GOT: RefCell<(i32, Option<(i32, i32, Vec<u32>)>)> = const { RefCell::new((1, None)) };
}

impl Lens {
    /// None when this PC can't do it.
    fn new() -> Option<Lens> {
        unsafe {
            let dll = LoadLibraryExW(w!("magnification.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let find = |n: PCSTR| GetProcAddress(dll, n);
            let all = (find(s!("MagInitialize")), find(s!("MagUninitialize")), find(s!("MagSetWindowSource")), find(s!("MagSetWindowFilterList")), find(s!("MagSetImageScalingCallback")));
            if let (Some(on), Some(off), Some(source), Some(filter), Some(callback)) = all {
                // The signatures are those of the Windows SDK's magnification.h.
                let on: OnOff = std::mem::transmute(on);
                if on().as_bool() {
                    return Some(Lens { dll, off: std::mem::transmute(off), source: std::mem::transmute(source), filter: std::mem::transmute(filter), callback: std::mem::transmute(callback) });
                }
            }
            let _ = FreeLibrary(dll);
            None
        }
    }

    /// The part `r` of the screen as if `hide` weren't there, shrunk by `cell` each way
    /// (0x00RRGGBB, top row first). None when `r` isn't wholly on one monitor: magnification.dll
    /// reads outside its memory for some of those, and that ends the process.
    fn look(&self, r: RECT, cell: i32, hide: HWND) -> Option<Vec<u32>> {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w < cell || h < cell || !on_one_monitor(r) {
            return None;
        }
        GOT.with(|g| *g.borrow_mut() = (cell, None));
        unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None).ok()?.into();
            let class = WNDCLASSW { lpfnWndProc: Some(plain), hInstance: hinst, lpszClassName: w!("LiteTrayLens"), ..Default::default() };
            RegisterClassW(&class);
            // Never shown.
            let host = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("LiteTrayLens"), PCWSTR::null(), WS_POPUP, 0, 0, w, h, None, None, Some(hinst), None).ok()?;
            if let Ok(glass) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("Magnifier"), PCWSTR::null(), WS_CHILD | WS_VISIBLE, 0, 0, w, h, Some(host), None, Some(hinst), None) {
                let mut hidden = [hide];
                if (self.callback)(glass, Some(take)).as_bool() && (self.filter)(glass, MW_FILTERMODE_EXCLUDE.0, 1, hidden.as_mut_ptr()).as_bool() {
                    // Calls `take` before it returns.
                    let _ = (self.source)(glass, r);
                }
            }
            let _ = DestroyWindow(host);
        }
        let (gw, gh, px) = GOT.with(|g| g.borrow_mut().1.take())?;
        ((gw, gh) == (w / cell, h / cell) && px.iter().any(|p| *p != 0)).then_some(px)
    }
}

fn on_one_monitor(r: RECT) -> bool {
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let known = unsafe { GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut mi) }.as_bool();
    let m = mi.rcMonitor;
    known && r.left >= m.left && r.top >= m.top && r.right <= m.right && r.bottom <= m.bottom
}

impl Drop for Lens {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.off)();
            let _ = FreeLibrary(self.dll);
        }
    }
}

unsafe extern "system" fn plain(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wp, lp)
}

/// Gets the picture (32-bit BGRA rows) and keeps it shrunk.
unsafe extern "system" fn take(_: HWND, src: *mut core::ffi::c_void, head: MAGIMAGEHEADER, _: *mut core::ffi::c_void, _: MAGIMAGEHEADER, _: RECT, _: RECT, _: HRGN) -> BOOL {
    let (w, h, stride) = (head.width as usize, head.height as usize, head.stride as usize);
    if src.is_null() || w == 0 || h == 0 || stride < w * 4 || head.offset as usize + stride * h > head.cbSize.max(stride * h + head.offset as usize) {
        return BOOL(0);
    }
    let bytes = std::slice::from_raw_parts((src as *const u8).add(head.offset as usize), stride * (h - 1) + w * 4);
    GOT.with(|g| {
        let mut g = g.borrow_mut();
        let c = g.0.max(1) as usize;
        let (cw, ch) = (w / c, h / c);
        let mut px = Vec::with_capacity(cw * ch);
        for y in 0..ch {
            for x in 0..cw {
                let mut sum = [0u32; 3];
                for yy in y * c..(y + 1) * c {
                    for p in bytes[yy * stride + x * c * 4..][..c * 4].chunks_exact(4) {
                        (0..3).for_each(|i| sum[i] += p[i] as u32);
                    }
                }
                let n = (c * c) as u32;
                px.push(sum[2] / n << 16 | sum[1] / n << 8 | sum[0] / n);
            }
        }
        g.1 = Some((cw as i32, ch as i32, px));
    });
    BOOL(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_survive_the_way_from_the_child() {
        let looks = vec![Some(vec![1, 0xFFFFFF, 3]), None, Some(vec![7])];
        let bytes = pack(&looks);
        assert_eq!(unpack(&bytes), Some(looks));
        assert_eq!(unpack(&[]), Some(vec![]));
        assert_eq!(unpack(&bytes[..bytes.len() - 1]), None, "half a pixel");
        assert_eq!(unpack(&bytes[..bytes.len() - 4]), None, "a pixel short");
    }

    #[test]
    fn a_child_refuses_what_it_cannot_read() {
        let args = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        for s in ["", "1 4", "1 4 0 0 9", "1 0 0 0 9 9", "1 4 0 0 x 9"] {
            assert_eq!(child(&args(s)), 2, "{s:?}");
        }
    }
}
