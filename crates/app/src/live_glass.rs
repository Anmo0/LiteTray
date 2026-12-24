//! A pane of live glass: Windows itself blurs whatever lies behind it, frame by frame, so it
//! changes with what is behind it, costs LiteTray nothing while it stands, and shows in
//! screenshots and recordings. It is a window of its own right under the one with the text
//! (Windows.UI.Composition's host backdrop brush, cut to rounded corners). It never takes the
//! focus or the mouse.
//!
//! A whole window (Settings, the menu) gets its glass with `behind_window` instead: it then moves,
//! resizes and minimizes with the window, corners included.

use std::cell::RefCell;
use windows::core::{s, w, Interface, Result, BOOL, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionRoundedRectangleGeometry, Compositor, SpriteVisual};
use windows_numerics::Vector2;

thread_local! {
    /// Made with the first pane and kept: under a megabyte, and a thread has only one queue.
    static MAKER: RefCell<Option<(Compositor, Option<DispatcherQueueController>)>> = const { RefCell::new(None) };
}

fn maker() -> Result<Compositor> {
    MAKER.with_borrow_mut(|m| {
        if let Some((c, _)) = m {
            return Ok(c.clone());
        }
        // Fails when the thread has a queue already, which is as good.
        let queue = unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE }) }.ok();
        let c = Compositor::new()?;
        *m = Some((c.clone(), queue));
        Ok(c)
    })
}

/// Has Windows blur what lies behind `hwnd` wherever its picture is see-through, or stops it. False
/// when it doesn't: not wanted, transparency effects are off, or this Windows can't.
///
/// The call isn't documented (nor is ADR 0002's); TranslucentTB and others rely on it. The
/// documented system backdrop turns flat grey whenever the window isn't in front.
pub fn behind_window(hwnd: HWND, on: bool) -> bool {
    #[repr(C)]
    struct Policy {
        state: u32,
        flags: u32,
        colour: u32,
        animation: u32,
    }
    #[repr(C)]
    struct Data {
        what: u32,
        policy: *mut Policy,
        size: usize,
    }
    type Set = unsafe extern "system" fn(HWND, *mut Data) -> BOOL;
    const ACCENT_POLICY: u32 = 19;
    const BLUR_BEHIND: u32 = 3;
    let on = on && crate::sys::transparency();
    unsafe {
        let Some(set) = GetModuleHandleW(w!("user32.dll")).ok().and_then(|m| GetProcAddress(m, s!("SetWindowCompositionAttribute"))) else { return false };
        let set: Set = std::mem::transmute(set);
        let mut policy = Policy { state: if on { BLUR_BEHIND } else { 0 }, flags: 0, colour: 0, animation: 0 };
        let mut data = Data { what: ACCENT_POLICY, policy: &mut policy, size: std::mem::size_of::<Policy>() };
        set(hwnd, &mut data).as_bool() && on
    }
}

pub struct Pane {
    hwnd: HWND,
    _target: DesktopWindowTarget,
    glass: SpriteVisual,
    shape: CompositionRoundedRectangleGeometry,
    size: (i32, i32),
}

impl Pane {
    /// An invisible pane; `place` shows it. An error where Windows has no live glass to give, also
    /// while "Transparency effects" are off.
    pub fn new() -> Result<Pane> {
        if !crate::sys::transparency() {
            return Err(E_NOTIMPL.into());
        }
        let c = maker()?;
        unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None)?.into();
            let wc = WNDCLASSW { lpfnWndProc: Some(plain), hInstance: hinst, lpszClassName: w!("LiteTrayGlass"), ..Default::default() };
            RegisterClassW(&wc);
            let style = WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
            let hwnd = CreateWindowExW(style, w!("LiteTrayGlass"), PCWSTR::null(), WS_POPUP, 0, 0, 10, 10, None, None, Some(hinst), None)?;
            let made = (|| {
                let on = BOOL(1);
                DwmSetWindowAttribute(hwnd, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const BOOL as _, 4)?;
                let target = c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, false)?;
                let glass = c.CreateSpriteVisual()?;
                glass.SetBrush(&c.CreateHostBackdropBrush()?)?;
                let shape = c.CreateRoundedRectangleGeometry()?;
                glass.SetClip(&c.CreateGeometricClipWithGeometry(&shape)?)?;
                target.SetRoot(&glass)?;
                Ok((target, glass, shape))
            })();
            match made {
                Ok((target, glass, shape)) => Ok(Pane { hwnd, _target: target, glass, shape, size: (0, 0) }),
                Err(e) => {
                    let _ = DestroyWindow(hwnd);
                    Err(e)
                }
            }
        }
    }

    /// Puts it right under `above`, on these screen pixels, `there` (0 to 1) of it.
    pub fn place(&mut self, above: HWND, x: i32, y: i32, size: (i32, i32), radius: f32, there: f32) -> Result<()> {
        if self.size != size {
            let v = Vector2 { X: size.0 as f32, Y: size.1 as f32 };
            self.glass.SetSize(v)?;
            self.shape.SetSize(v)?;
            self.shape.SetCornerRadius(Vector2 { X: radius, Y: radius })?;
            self.size = size;
        }
        self.glass.SetOpacity(there)?;
        unsafe { SetWindowPos(self.hwnd, Some(above), x, y, size.0, size.1, SWP_NOACTIVATE | SWP_SHOWWINDOW) }
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

unsafe extern "system" fn plain(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wp, lp)
}
