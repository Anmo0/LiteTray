//! A pane of live glass: Windows itself blurs whatever lies behind it, frame by frame, so it
//! changes with what is behind it, costs LiteTray nothing while it stands, and shows in
//! screenshots and recordings. It is a window of its own right under the one with the text
//! (Windows.UI.Composition's host backdrop brush, cut to rounded corners). It never takes the
//! focus or the mouse.
//!
//! A whole window (Settings) gets its glass with `behind_window` instead: it then moves,
//! resizes and minimizes with the window, corners included.

use std::cell::RefCell;
use windows::core::{implement, s, w, Interface, Result, BOOL, GUID, HSTRING, PCWSTR};
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_HOSTBACKDROPBRUSH};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::Graphics::Direct2D::{IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl, GRAPHICS_EFFECT_PROPERTY_MAPPING};
use windows::Win32::System::WinRT::{CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionBrush, CompositionEffectFactory, CompositionEffectSourceParameter, CompositionRoundedRectangleGeometry, Compositor, SpriteVisual};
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

/// How the blur is strengthened (`litetray_core::glass::Clear::lens`). None: as it is.
pub type Lens = Option<(f32, f32)>;

thread_local! {
    /// The last lens, kept because Windows builds a shader for it and the menu has to open at once.
    static GROUND: RefCell<Option<((f32, f32), CompositionEffectFactory)>> = const { RefCell::new(None) };
}

/// Direct2D's gamma transfer, one of the effects Windows' compositor takes: every colour becomes
/// strength x colour + offset, held between black and white.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Transfer {
    strength: f32,
    offset: f32,
    behind: IGraphicsEffectSource,
}

impl IGraphicsEffectSource_Impl for Transfer_Impl {}

impl IGraphicsEffect_Impl for Transfer_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::from("Lens"))
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for Transfer_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        // CLSID_D2D1GammaTransfer
        Ok(GUID::from_u128(0x409444C4_C419_41A0_B0C1_8CD0C0A18E42))
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_INVALIDARG.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(17)
    }
    /// Amplitude, exponent, offset and "leave it alone" for red, green, blue and alpha, then
    /// whether to hold the result between 0 and 1.
    fn GetProperty(&self, i: u32) -> Result<IPropertyValue> {
        let v = match i {
            0 | 4 | 8 => PropertyValue::CreateSingle(self.strength),
            1 | 5 | 9 | 12 | 13 => PropertyValue::CreateSingle(1.0),
            2 | 6 | 10 => PropertyValue::CreateSingle(self.offset),
            14 => PropertyValue::CreateSingle(0.0),
            3 | 7 | 11 => PropertyValue::CreateBoolean(false),
            15 | 16 => PropertyValue::CreateBoolean(true),
            _ => return Err(E_INVALIDARG.into()),
        };
        v?.cast()
    }
    fn GetSource(&self, i: u32) -> Result<IGraphicsEffectSource> {
        if i == 0 { Ok(self.behind.clone()) } else { Err(E_INVALIDARG.into()) }
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

/// The live blur, through the lens.
fn blur(c: &Compositor, lens: Lens) -> Result<CompositionBrush> {
    let plain = c.CreateHostBackdropBrush()?;
    let Some((strength, offset)) = lens else {
        GROUND.take();
        return plain.cast();
    };
    let name = HSTRING::from("behind");
    let factory = GROUND.with_borrow_mut(|g| match g {
        Some((l, f)) if *l == (strength, offset) => Ok(f.clone()),
        _ => {
            let effect: IGraphicsEffect = Transfer { strength, offset, behind: CompositionEffectSourceParameter::Create(&name)?.cast()? }.into();
            let f = c.CreateEffectFactory(&effect)?;
            *g = Some(((strength, offset), f.clone()));
            Ok::<_, windows::core::Error>(f)
        }
    })?;
    let brush = factory.CreateBrush()?;
    brush.SetSourceParameter(&name, &plain)?;
    brush.cast()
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
    /// Its size, and the size and place of the whole pane when this is only the part to be seen.
    size: (i32, i32),
    whole: (f32, f32, f32, f32),
    lens: Lens,
}

impl Pane {
    /// An invisible pane; `place` shows it. An error where Windows has no live glass to give, also
    /// while "Transparency effects" are off.
    pub fn new(lens: Lens) -> Result<Pane> {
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
                Ok((target, glass, shape)) => {
                    let mut p = Pane { hwnd, _target: target, glass, shape, size: (0, 0), whole: (0.0, 0.0, 0.0, 0.0), lens: None };
                    p.look_through(lens);
                    Ok(p)
                }
                Err(e) => {
                    let _ = DestroyWindow(hwnd);
                    Err(e)
                }
            }
        }
    }

    /// Changes how the blur shows, at once. It stays as it was where Windows can't.
    pub fn look_through(&mut self, lens: Lens) {
        if self.lens == lens {
            return;
        }
        self.lens = lens;
        if let Err(e) = maker().and_then(|c| self.glass.SetBrush(&blur(&c, lens)?)) {
            crate::paths::log(&format!("glass: no lens: {e}"));
        }
    }

    /// Puts it right under `above`, on these screen pixels, `there` (0 to 1) of it.
    pub fn place(&mut self, above: HWND, x: i32, y: i32, size: (i32, i32), radius: f32, there: f32) -> Result<()> {
        self.place_part(above, x, y, size, (0.0, 0.0, size.0 as f32, size.1 as f32), radius, there)
    }

    /// The same for the part of a pane that is inside its window: `whole` is the pane (x, y, width,
    /// height from that part's corner), so only its real corners are round.
    #[allow(clippy::too_many_arguments)]
    fn place_part(&mut self, above: HWND, x: i32, y: i32, size: (i32, i32), whole: (f32, f32, f32, f32), radius: f32, there: f32) -> Result<()> {
        if self.size != size || self.whole != whole {
            self.glass.SetSize(Vector2 { X: size.0 as f32, Y: size.1 as f32 })?;
            self.shape.SetOffset(Vector2 { X: whole.0, Y: whole.1 })?;
            self.shape.SetSize(Vector2 { X: whole.2, Y: whole.3 })?;
            self.shape.SetCornerRadius(Vector2 { X: radius, Y: radius })?;
            (self.size, self.whole) = (size, whole);
        }
        self.glass.SetOpacity(there)?;
        unsafe { SetWindowPos(self.hwnd, Some(above), x, y, size.0, size.1, SWP_NOACTIVATE | SWP_SHOWWINDOW) }
    }
}

/// The live glass under a window whose panes stand alone (the menu, the battery card): one `Pane`
/// each, so there is no blurred window to see around them.
#[derive(Default)]
pub struct Panes(Vec<Pane>, Lens);

impl Panes {
    /// Makes `n` of them, not shown yet. False where Windows has no live glass to give.
    pub fn ready(&mut self, n: usize) -> bool {
        self.0.truncate(n);
        while self.0.len() < n {
            match Pane::new(self.1) {
                Ok(p) => self.0.push(p),
                Err(_) => {
                    self.0.clear();
                    return false;
                }
            }
        }
        true
    }

    /// How the blur shows in all of them, and in those still to be made.
    pub fn look_through(&mut self, lens: Lens) {
        self.1 = lens;
        self.0.iter_mut().for_each(|p| p.look_through(lens));
    }

    /// Puts them right under `above`, at these places in it (x, y, width, height, radius).
    pub fn lay(&mut self, above: HWND, shapes: &[(f32, f32, f32, f32, f32)]) {
        let mut r = RECT::default();
        if unsafe { GetWindowRect(above, &mut r) }.is_err() || !self.ready(shapes.len()) {
            return;
        }
        let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
        for (pane, s) in self.0.iter_mut().zip(shapes) {
            // Only what is inside the window: a menu taller than the screen scrolls.
            let (l, t, e, b) = (s.0.max(0.0).round(), s.1.max(0.0).round(), (s.0 + s.2).min(w).round(), (s.1 + s.3).min(h).round());
            let size = ((e - l).max(1.0) as i32, (b - t).max(1.0) as i32);
            let whole = (s.0.round() - l, s.1.round() - t, s.2.round(), s.3.round());
            let _ = pane.place_part(above, r.left + l as i32, r.top + t as i32, size, whole, s.4, if e > l && b > t { 1.0 } else { 0.0 });
        }
    }

    pub fn clear(&mut self) {
        self.0.clear();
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
