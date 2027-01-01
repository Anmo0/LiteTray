//! The frame of the Settings window: its title bar is part of the glass.
//!
//! Windows paints a title bar in one colour, a seam over the glass. So the window's inside reaches up
//! to its top edge and LiteTray draws the three buttons there itself (ui/settings_window.slint);
//! Windows is told what lies where, so moving, snapping, the layouts at the maximize button and the
//! menu of the title bar work as in every window.
//!
//! It also keeps a pane of live glass (`live_glass::Pane`) right under the window. The blur Windows
//! gives the window itself takes no effects, and colours die under the tone that text needs; the pane
//! gives what is behind in stronger ones. The window's own blur is off while the pane is there: the
//! two together took the compositor a third more work than one, and the pane alone takes less than
//! half of what the window's own does. Where the pane is away for a moment (Windows is moving the
//! window by itself: maximizing, minimizing), the window's own blur is back.

use crate::*;
use litetray::live_glass::{behind_window, Pane};
use litetray_core::glass::Lens;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT};

/// As tall and wide as Windows' own, at 100% scaling.
const BAR: i32 = 32;
const BUTTON: i32 = 46;
/// Windows' rounding of a window's corners.
const ROUND: f32 = 8.0;
const TIMER: usize = 0x4C54;
const FADED: usize = 0x4C55;
/// What the taskbar sends a window to show its title bar's menu (not in the headers).
const POPUP_SYSTEM_MENU: u32 = 0x313;
/// How long Windows takes to move a window by itself.
const SETTLE_MS: u32 = 280;
/// Over how long the pane takes the place of the window's own blur then.
const FADE_MS: u32 = 180;

struct Frame {
    hwnd: isize,
    /// Tells when the window goes to another virtual desktop's, where its pane would stay behind.
    hook: HWINEVENTHOOK,
    under: Option<Pane>,
    lens: Option<Lens>,
    /// The window has been seen; until then its pane stays away too.
    opened: bool,
    /// The pane lies under the window now.
    there: bool,
    /// The user is moving or sizing it.
    held: bool,
    /// The title bar's button under the mouse, and the one pressed.
    over: i32,
    down: i32,
}

thread_local! {
    static FRAME: std::cell::RefCell<Option<Frame>> = const { std::cell::RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Frame) -> R) -> Option<R> {
    FRAME.with(|x| x.try_borrow_mut().ok().and_then(|mut x| x.as_mut().map(f)))
}

/// Takes over the frame of a new Settings window.
pub(super) fn start(hwnd: isize) {
    let hook = unsafe { SetWinEventHook(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, None, Some(cloaked), std::process::id(), 0, WINEVENT_OUTOFCONTEXT) };
    FRAME.with(|f| *f.borrow_mut() = Some(Frame { hwnd, hook, under: None, lens: None, opened: false, there: false, held: false, over: 0, down: 0 }));
    let h = HWND(hwnd as _);
    unsafe {
        let _ = SetWindowSubclass(h, Some(frame_proc), TIMER, 0);
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

pub(super) fn end() {
    if let Some(f) = FRAME.with(|f| f.borrow_mut().take()) {
        let _ = unsafe { UnhookWinEvent(f.hook) };
    }
}

/// The colours of the glass under the window. None: nothing shows through it.
pub(super) fn look_through(lens: Option<Lens>) {
    with(|f| {
        f.lens = lens;
        match (&mut f.under, lens) {
            (Some(p), Some(_)) => p.look_through(lens),
            (Some(_), None) => {
                f.away();
                f.under = None;
            }
            (None, Some(_)) => f.make(),
            (None, None) => {}
        }
    });
}

/// The window is about to be seen for the first time: its pane with it.
pub(super) fn open() {
    with(|f| {
        f.opened = true;
        if f.lay() {
            f.there = true;
            behind_window(HWND(f.hwnd as _), false);
        }
    });
}

/// Has the pane come (back) when Windows is done moving the window.
fn soon(hwnd: isize) {
    unsafe {
        SetTimer(Some(HWND(hwnd as _)), TIMER, SETTLE_MS, None);
    }
}

/// How tall the title bar is, in screen pixels.
pub(super) fn bar(hwnd: isize) -> i32 {
    scaled(HWND(hwnd as _), BAR)
}

fn scaled(h: HWND, v: i32) -> i32 {
    unsafe { v * GetDpiForWindow(h).max(96) as i32 / 96 }
}

/// What one of the title bar's buttons does: 1 minimize, 2 maximize or back, 3 close.
pub(crate) fn press(button: i32) {
    let Some(h) = with(|f| HWND(f.hwnd as _)) else { return };
    unsafe {
        let what = match button {
            1 => SC_MINIMIZE,
            2 if IsZoomed(h).as_bool() => SC_RESTORE,
            2 => SC_MAXIMIZE,
            _ => SC_CLOSE,
        };
        let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(what as usize), LPARAM(0));
    }
}

/// The window's inside, on the screen.
fn inside(h: HWND) -> Option<RECT> {
    let (mut r, mut p) = (RECT::default(), POINT::default());
    unsafe {
        GetClientRect(h, &mut r).ok()?;
        let ok = ClientToScreen(h, &mut p).as_bool() && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && r.right >= 8 && r.bottom >= 8;
        ok.then_some(RECT { left: p.x, top: p.y, right: p.x + r.right, bottom: p.y + r.bottom })
    }
}

impl Frame {
    fn make(&mut self) {
        self.under = Pane::below(self.lens).map_err(|e| paths::log(&format!("no glass under Settings: {e}"))).ok();
        if self.under.is_some() && self.opened {
            soon(self.hwnd);
        }
    }

    /// Puts the pane right under the window.
    fn lay(&mut self) -> bool {
        let h = HWND(self.hwnd as _);
        let (Some(p), Some(r)) = (&mut self.under, inside(h)) else { return false };
        let size = (r.right - r.left, r.bottom - r.top);
        let round = if unsafe { IsZoomed(h) }.as_bool() { 0.0 } else { scaled(h, 100) as f32 / 100.0 * ROUND };
        p.place_part(h, r.left, r.top, size, (0.0, 0.0, size.0 as f32, size.1 as f32), round, 1.0).is_ok()
    }

    fn away(&mut self) {
        if std::mem::take(&mut self.there) {
            behind_window(HWND(self.hwnd as _), true);
            if let Some(p) = &self.under {
                p.hide();
            }
        }
    }

    fn point_at(&mut self, button: i32) {
        if self.over != button {
            self.over = button;
            post(move |a| {
                if let Some(w) = &a.settings_win {
                    w.global::<Prefs>().set_bar_over(button);
                }
            });
        }
    }
}

fn button_of(hit: usize) -> i32 {
    match hit as u32 {
        HTMINBUTTON => 1,
        HTMAXBUTTON => 2,
        HTCLOSE => 3,
        _ => 0,
    }
}

/// Windows hides a window by cloaking it when its virtual desktop goes; it knows nothing of the pane.
unsafe extern "system" fn cloaked(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
    with(|f| {
        if h.0 as isize != f.hwnd || object != OBJID_WINDOW.0 || !f.opened {
            return;
        }
        let mut gone = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut gone as *mut u32 as _, 4);
        if gone != 0 {
            f.away();
        } else if !f.there {
            soon(f.hwnd);
        }
    });
}

unsafe extern "system" fn frame_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _: usize, _: usize) -> LRESULT {
    match msg {
        WM_NCCALCSIZE if wp.0 != 0 => {
            let r = &mut *(lp.0 as *mut RECT);
            let top = r.top;
            let done = DefSubclassProc(h, msg, wp, lp);
            // A maximized window stands out over the screen by its frame.
            let out = if IsZoomed(h).as_bool() {
                let dpi = GetDpiForWindow(h);
                GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
            } else {
                0
            };
            r.top = top + out;
            return done;
        }
        WM_NCHITTEST => {
            let hit = DefSubclassProc(h, msg, wp, lp);
            if hit.0 as u32 != HTCLIENT {
                return hit;
            }
            let mut p = POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: (lp.0 >> 16 & 0xFFFF) as i16 as i32 };
            let mut r = RECT::default();
            let _ = ScreenToClient(h, &mut p);
            let _ = GetClientRect(h, &mut r);
            if p.y >= scaled(h, BAR) {
                return hit;
            }
            let hit = match (r.right - 1 - p.x) / scaled(h, BUTTON).max(1) {
                _ if p.y < scaled(h, 5) && !IsZoomed(h).as_bool() => HTTOP,
                0 => HTCLOSE,
                1 => HTMAXBUTTON,
                2 => HTMINBUTTON,
                _ => HTCAPTION,
            };
            return LRESULT(hit as isize);
        }
        WM_NCMOUSEMOVE => {
            with(|f| f.point_at(button_of(wp.0)));
            let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE | TME_NONCLIENT, hwndTrack: h, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut t);
        }
        WM_NCMOUSELEAVE | WM_MOUSELEAVE | WM_MOUSEMOVE => {
            with(|f| {
                f.point_at(0);
                f.down = 0;
            });
        }
        // Windows would draw buttons of its own.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if button_of(wp.0) > 0 => {
            with(|f| f.down = button_of(wp.0));
            return LRESULT(0);
        }
        WM_NCLBUTTONUP if button_of(wp.0) > 0 => {
            if with(|f| std::mem::take(&mut f.down)) == Some(button_of(wp.0)) {
                press(button_of(wp.0));
            }
            return LRESULT(0);
        }
        // Windows looks for a title bar of its own before it shows that one's menu.
        WM_NCRBUTTONUP if wp.0 as u32 == HTCAPTION => {
            let _ = PostMessageW(Some(h), POPUP_SYSTEM_MENU, WPARAM(0), lp);
            return LRESULT(0);
        }
        WM_ENTERSIZEMOVE | WM_EXITSIZEMOVE => {
            with(|f| f.held = msg == WM_ENTERSIZEMOVE);
        }
        WM_WINDOWPOSCHANGED if lp.0 != 0 => {
            let flags = (*(lp.0 as *const WINDOWPOS)).flags;
            let done = DefSubclassProc(h, msg, wp, lp);
            with(|f| {
                if flags.contains(SWP_HIDEWINDOW) || IsIconic(h).as_bool() {
                    f.away();
                } else if !flags.contains(SWP_NOSIZE) && !f.held {
                    f.away();
                    soon(f.hwnd);
                } else if f.there {
                    f.lay();
                }
            });
            return done;
        }
        WM_TIMER if wp.0 == TIMER => {
            let _ = KillTimer(Some(h), TIMER);
            with(|f| {
                if f.opened && !f.there && f.lay() {
                    f.there = true;
                    if let Some(p) = &f.under {
                        let _ = p.appear(FADE_MS as u64);
                    }
                    SetTimer(Some(h), FADED, FADE_MS + 40, None);
                }
            });
            return LRESULT(0);
        }
        WM_TIMER if wp.0 == FADED => {
            let _ = KillTimer(Some(h), FADED);
            with(|f| f.there.then(|| behind_window(h, false)));
            return LRESULT(0);
        }
        WM_NCDESTROY => end(),
        _ => {}
    }
    DefSubclassProc(h, msg, wp, lp)
}
