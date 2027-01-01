//! A pane of live glass: Windows itself blurs whatever lies behind it, frame by frame, so it
//! changes with what is behind it, costs LiteTray nothing while it stands, and shows in
//! screenshots and recordings. It is a window of its own right under the one with the text
//! (Windows.UI.Composition's host backdrop brush, cut to rounded corners). It never takes the
//! focus or the mouse.
//!
//! A whole window (Settings) gets its glass with `behind_window`: it then moves, resizes and
//! minimizes with the window, corners included. That blur takes no effects, so a pane lies under
//! it for the colours (app/settings_frame.rs).

use litetray_core::glass::Lens;
use std::cell::RefCell;
use windows::core::{h, implement, s, w, Interface, Result, BOOL, GUID, HSTRING, PCWSTR};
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

thread_local! {
    /// The last lens, kept because Windows builds a shader for it and the menu has to open at once.
    static GROUND: RefCell<Option<(Lens, CompositionEffectFactory)>> = const { RefCell::new(None) };
}

/// One of Direct2D's effects that Windows' compositor takes, with the values of its properties in
/// Direct2D's order.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect {
    name: &'static str,
    id: GUID,
    values: Vec<IPropertyValue>,
    behind: IGraphicsEffectSource,
}

impl IGraphicsEffectSource_Impl for Effect_Impl {}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(HSTRING::from(self.name))
    }
    fn SetName(&self, _: &HSTRING) -> Result<()> {
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> {
        Err(E_INVALIDARG.into())
    }
    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.values.len() as u32)
    }
    fn GetProperty(&self, i: u32) -> Result<IPropertyValue> {
        self.values.get(i as usize).cloned().ok_or_else(|| E_INVALIDARG.into())
    }
    fn GetSource(&self, i: u32) -> Result<IGraphicsEffectSource> {
        if i == 0 { Ok(self.behind.clone()) } else { Err(E_INVALIDARG.into()) }
    }
    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

/// The lens over what `behind` gives: a colour matrix, then a gamma transfer, which on light glass
/// also turns the colours back from being counted from white.
fn through(lens: Lens, behind: IGraphicsEffectSource) -> Result<IGraphicsEffect> {
    let one = |v: f32| PropertyValue::CreateSingle(v)?.cast::<IPropertyValue>();
    let yes = |v: bool| PropertyValue::CreateBoolean(v)?.cast::<IPropertyValue>();
    // A row each for what comes in as red, green, blue and alpha and one for what is added; a
    // column for each that goes out.
    let mut m = [0.0f32; 20];
    for (to, from) in lens.colours().into_iter().enumerate() {
        for (k, v) in from.into_iter().enumerate() {
            m[if k == 3 { 16 } else { k * 4 } + to] = v;
        }
    }
    m[15] = 1.0;
    let colours = Effect {
        name: "Colours",
        // CLSID_D2D1ColorMatrix: the matrix, the kind of alpha (1: premultiplied), hold between 0 and 1.
        id: GUID::from_u128(0x921F03D6_641C_47DF_852D_B4BB6153AE11),
        values: vec![PropertyValue::CreateSingleArray(&m)?.cast()?, PropertyValue::CreateUInt32(1)?.cast()?, yes(true)?],
        behind,
    };
    let (strength, plus) = if lens.dark { (1.0, 0.0) } else { (-1.0, 1.0) };
    // Amplitude, exponent, offset and "leave it alone" for each of red, green, blue and alpha.
    let mut values = Vec::with_capacity(17);
    for _ in 0..3 {
        values.extend([one(strength)?, one(lens.curve)?, one(plus)?, yes(false)?]);
    }
    values.extend([one(1.0)?, one(1.0)?, one(0.0)?, yes(true)?, yes(true)?]);
    // CLSID_D2D1GammaTransfer
    Ok(Effect { name: "Curve", id: GUID::from_u128(0x409444C4_C419_41A0_B0C1_8CD0C0A18E42), values, behind: colours.into() }.into())
}

/// The live blur, through the lens.
fn blur(c: &Compositor, lens: Option<Lens>) -> Result<CompositionBrush> {
    let plain = c.CreateHostBackdropBrush()?;
    let Some(lens) = lens else {
        GROUND.take();
        return plain.cast();
    };
    let name = HSTRING::from("behind");
    let factory = GROUND.with_borrow_mut(|g| match g {
        Some((l, f)) if *l == lens => Ok(f.clone()),
        _ => {
            let f = c.CreateEffectFactory(&through(lens, CompositionEffectSourceParameter::Create(&name)?.cast()?)?)?;
            *g = Some((lens, f.clone()));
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
    const BLUR_BEHIND: u32 = 3;
    let on = on && crate::sys::transparency();
    accent(hwnd, if on { BLUR_BEHIND } else { 0 }, 0) && on
}

/// Has Windows show what lies behind `hwnd` as it is wherever its picture is see-through, for a
/// window that has a `Pane` right under it: a second blur over the pane's would only cost.
pub fn clear_window(hwnd: HWND) -> bool {
    const SEE_THROUGH: u32 = 2;
    accent(hwnd, SEE_THROUGH, 2)
}

fn accent(hwnd: HWND, state: u32, flags: u32) -> bool {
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
    unsafe {
        let Some(set) = GetModuleHandleW(w!("user32.dll")).ok().and_then(|m| GetProcAddress(m, s!("SetWindowCompositionAttribute"))) else { return false };
        let set: Set = std::mem::transmute(set);
        let mut policy = Policy { state, flags, colour: 0, animation: 0 };
        let mut data = Data { what: ACCENT_POLICY, policy: &mut policy, size: std::mem::size_of::<Policy>() };
        set(hwnd, &mut data).as_bool()
    }
}

pub struct Pane {
    hwnd: HWND,
    _target: DesktopWindowTarget,
    glass: SpriteVisual,
    shape: CompositionRoundedRectangleGeometry,
    /// Its size, the whole pane when clipped, and its corner radius.
    size: (i32, i32),
    whole: (f32, f32, f32, f32),
    radius: f32,
    lens: Option<Lens>,
    /// The lens whose last `SetBrush` failed, so a slider drag doesn't flood the log.
    failed_lens: Option<Option<Lens>>,
}

impl Pane {
    /// An invisible pane; `place` shows it. An error where Windows has no live glass to give, also
    /// while "Transparency effects" are off.
    pub fn new(lens: Option<Lens>) -> Result<Pane> {
        Pane::make(lens, WS_EX_TOPMOST)
    }

    /// One for a window that isn't always on top.
    pub fn below(lens: Option<Lens>) -> Result<Pane> {
        Pane::make(lens, WINDOW_EX_STYLE(0))
    }

    fn make(lens: Option<Lens>, more: WINDOW_EX_STYLE) -> Result<Pane> {
        if !crate::sys::transparency() {
            return Err(E_NOTIMPL.into());
        }
        let c = maker()?;
        unsafe {
            let hinst: HINSTANCE = GetModuleHandleW(None)?.into();
            let wc = WNDCLASSW { lpfnWndProc: Some(plain), hInstance: hinst, lpszClassName: w!("LiteTrayGlass"), ..Default::default() };
            RegisterClassW(&wc);
            let style = WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | more;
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
                    let mut p = Pane { hwnd, _target: target, glass, shape, size: (0, 0), whole: (0.0, 0.0, 0.0, 0.0), radius: -1.0, lens: None, failed_lens: None };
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
    pub fn look_through(&mut self, lens: Option<Lens>) {
        if self.lens == lens {
            return;
        }
        match maker().and_then(|c| self.glass.SetBrush(&blur(&c, lens)?)) {
            Ok(()) => {
                self.lens = lens;
                self.failed_lens = None;
            }
            Err(e) => {
                if self.failed_lens != Some(lens) {
                    self.failed_lens = Some(lens);
                    crate::paths::log(&format!("glass: no lens: {e}"));
                }
            }
        }
    }

    /// Puts it right under `above`, on these screen pixels, `there` (0 to 1) of it.
    pub fn place(&mut self, above: HWND, x: i32, y: i32, size: (i32, i32), radius: f32, there: f32) -> Result<()> {
        self.place_part(above, x, y, size, (0.0, 0.0, size.0 as f32, size.1 as f32), radius, there)
    }

    /// Lets it appear over `ms`. Windows runs this by itself.
    pub fn appear(&self, ms: u64) -> Result<()> {
        let c = maker()?;
        let way = c.CreateScalarKeyFrameAnimation()?;
        way.InsertKeyFrame(0.0, 0.0)?;
        way.InsertKeyFrame(1.0, 1.0)?;
        way.SetDuration(std::time::Duration::from_millis(ms).into())?;
        self.glass.StartAnimation(h!("Opacity"), &way)
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    /// The same for the part of a pane that is inside its window: `whole` is the pane (x, y, width,
    /// height from that part's corner), so only its real corners are round.
    #[allow(clippy::too_many_arguments)]
    pub fn place_part(&mut self, above: HWND, x: i32, y: i32, size: (i32, i32), whole: (f32, f32, f32, f32), radius: f32, there: f32) -> Result<()> {
        if self.size != size || self.whole != whole || (self.radius - radius).abs() > 0.001 {
            self.glass.SetSize(Vector2 { X: size.0 as f32, Y: size.1 as f32 })?;
            self.shape.SetOffset(Vector2 { X: whole.0, Y: whole.1 })?;
            self.shape.SetSize(Vector2 { X: whole.2, Y: whole.3 })?;
            self.shape.SetCornerRadius(Vector2 { X: radius, Y: radius })?;
            (self.size, self.whole, self.radius) = (size, whole, radius);
        }
        self.glass.SetOpacity(there)?;
        unsafe { SetWindowPos(self.hwnd, Some(above), x, y, size.0, size.1, SWP_NOACTIVATE | SWP_SHOWWINDOW) }
    }
}

/// The live glass under a window whose panes stand alone (the menu, the battery card): one `Pane`
/// each, so there is no blurred window to see around them.
#[derive(Default)]
pub struct Panes(Vec<Pane>, Option<Lens>);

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
    pub fn look_through(&mut self, lens: Option<Lens>) {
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
