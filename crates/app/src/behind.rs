//! What lies on the screen behind one window, without hiding that window from anyone: screenshots,
//! recordings and OBS keep seeing it. Uses Windows' Magnification API, which can leave a window
//! out of the picture it makes for its caller alone. Loaded only when used, on the thread that
//! keeps the `Lens`; its windows live only for the moment of a picture.

use std::cell::RefCell;
use windows::core::{s, w, BOOL, PCSTR, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::HRGN;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::Magnification::{MagImageScalingCallback, MAGIMAGEHEADER, MW_FILTERMODE_EXCLUDE};
use windows::Win32::UI::WindowsAndMessaging::*;

type OnOff = unsafe extern "system" fn() -> BOOL;
type SetSource = unsafe extern "system" fn(HWND, RECT) -> BOOL;
type SetFilter = unsafe extern "system" fn(HWND, u32, i32, *mut HWND) -> BOOL;
type SetCallback = unsafe extern "system" fn(HWND, MagImageScalingCallback) -> BOOL;

pub struct Lens {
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
    pub fn new() -> Option<Lens> {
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
    /// (0x00RRGGBB, top row first).
    pub fn look(&self, r: RECT, cell: i32, hide: HWND) -> Option<Vec<u32>> {
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        if w < cell || h < cell {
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
