// TEMPORARY: what Windows' compositor can do live with what is behind a window.
use std::cell::Cell;
use windows::core::*;
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::*;
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::Graphics::Direct2D::*;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows::UI::Color;
use windows_numerics::*;

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Fx { name: &'static str, id: GUID, v: Vec<IPropertyValue>, src: Vec<IGraphicsEffectSource> }
impl IGraphicsEffectSource_Impl for Fx_Impl {}
impl IGraphicsEffect_Impl for Fx_Impl {
    fn Name(&self) -> Result<HSTRING> { Ok(self.name.into()) }
    fn SetName(&self, _: &HSTRING) -> Result<()> { Ok(()) }
}
impl IGraphicsEffectD2D1Interop_Impl for Fx_Impl {
    fn GetEffectId(&self) -> Result<GUID> { Ok(self.id) }
    fn GetNamedPropertyMapping(&self, _: &PCWSTR, _: *mut u32, _: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING) -> Result<()> { Err(E_INVALIDARG.into()) }
    fn GetPropertyCount(&self) -> Result<u32> { Ok(self.v.len() as u32) }
    fn GetProperty(&self, i: u32) -> Result<IPropertyValue> { self.v.get(i as usize).cloned().ok_or(E_INVALIDARG.into()) }
    fn GetSource(&self, i: u32) -> Result<IGraphicsEffectSource> { self.src.get(i as usize).cloned().ok_or(E_INVALIDARG.into()) }
    fn GetSourceCount(&self) -> Result<u32> { Ok(self.src.len() as u32) }
}
fn f(v: f32) -> IPropertyValue { PropertyValue::CreateSingle(v).unwrap().cast().unwrap() }
fn n(v: u32) -> IPropertyValue { PropertyValue::CreateUInt32(v).unwrap().cast().unwrap() }
fn b(v: bool) -> IPropertyValue { PropertyValue::CreateBoolean(v).unwrap().cast().unwrap() }
fn fs(v: &[f32]) -> IPropertyValue { PropertyValue::CreateSingleArray(v).unwrap().cast().unwrap() }
fn behind(s: &str) -> IGraphicsEffectSource { CompositionEffectSourceParameter::Create(&HSTRING::from(s)).unwrap().cast().unwrap() }
fn affine(src: IGraphicsEffectSource, m: [f32; 6]) -> IGraphicsEffectSource { let e: IGraphicsEffect = Fx { name: "T", id: GUID::from_u128(0x6AA97485_6354_4CFC_908C_E4A74F62C96C), v: vec![n(1), n(0), fs(&m), f(0.0)], src: vec![src] }.into(); e.cast().unwrap() }
fn blur(src: IGraphicsEffectSource, r: f32) -> IGraphicsEffectSource { let e: IGraphicsEffect = Fx { name: "B", id: GUID::from_u128(0x1FEB6D69_2FE6_4AC9_8C58_1D7F93E7A6A5), v: vec![f(r), n(0), n(1)], src: vec![src] }.into(); e.cast().unwrap() }
/// Saturation `s`, then times `k` plus `p`.
fn colour(src: IGraphicsEffectSource, s: f32, k: f32, p: f32) -> IGraphicsEffectSource {
    let g = [0.2126, 0.7152, 0.0722].map(|v| v * (1.0 - s)); let mut m = [0f32; 20];
    for to in 0..3 { for from in 0..3 { m[from * 4 + to] = k * (g[from] + if from == to { s } else { 0.0 }); } m[16 + to] = p; }
    m[15] = 1.0;
    let e: IGraphicsEffect = Fx { name: "C", id: GUID::from_u128(0x921F03D6_641C_47DF_852D_B4BB6153AE11), v: vec![fs(&m), n(1), b(true)], src: vec![src] }.into(); e.cast().unwrap()
}
fn displace(src: IGraphicsEffectSource, map: IGraphicsEffectSource, by: f32) -> IGraphicsEffectSource { let e: IGraphicsEffect = Fx { name: "D", id: GUID::from_u128(0xEDC48364_0417_4111_9450_43845FA9F890), v: vec![f(by), n(0), n(1)], src: vec![src, map] }.into(); e.cast().unwrap() }

thread_local!(static C: Cell<i32> = const { Cell::new(0) });
struct Lab { c: Compositor, hinst: HINSTANCE, keep: Vec<(HWND, DesktopWindowTarget, ContainerVisual)> }
const W: f32 = 340.0;
const H: f32 = 200.0;
impl Lab {
    fn host(&self) -> Result<CompositionBrush> { self.c.CreateHostBackdropBrush()?.cast() }
    fn own(&self) -> Result<CompositionBrush> { self.c.CreateBackdropBrush()?.cast() }
    fn fx(&self, e: IGraphicsEffectSource, of: &[(&str, CompositionBrush)]) -> Result<CompositionBrush> {
        let b = self.c.CreateEffectFactory(&e.cast::<IGraphicsEffect>()?)?.CreateBrush()?;
        for (k, v) in of { b.SetSourceParameter(&HSTRING::from(*k), v)?; }
        b.cast()
    }
    /// A part of the pane, `inset` from its edge, rounded.
    fn part(&self, brush: &CompositionBrush, inset: f32, r: f32) -> Result<SpriteVisual> {
        let s = self.c.CreateSpriteVisual()?; s.SetSize(Vector2 { X: W, Y: H })?; s.SetBrush(brush)?;
        let g = self.c.CreateRoundedRectangleGeometry()?; g.SetOffset(Vector2 { X: inset, Y: inset })?; g.SetSize(Vector2 { X: W - 2.0 * inset, Y: H - 2.0 * inset })?; g.SetCornerRadius(Vector2 { X: r - inset, Y: r - inset })?;
        s.SetClip(&self.c.CreateGeometricClipWithGeometry(&g)?)?; Ok(s)
    }
    fn pane(&mut self, name: &str, make: impl FnOnce(&Lab, &ContainerVisual) -> Result<()>) {
        let i = C.get(); C.set(i + 1);
        let (x, y) = (30 + (i % 5) * 372, 30 + (i / 5) * 232);
        let r = (|| unsafe {
            let style = WS_EX_NOREDIRECTIONBITMAP | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE;
            let h = CreateWindowExW(style, w!("Probe"), PCWSTR::null(), WS_POPUP, x, y, W as i32, H as i32, None, None, Some(self.hinst), None)?;
            let on = BOOL(1); DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const BOOL as _, 4)?;
            let t = self.c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
            let root = self.c.CreateContainerVisual()?; root.SetSize(Vector2 { X: W, Y: H })?; t.SetRoot(&root)?;
            let e = make(self, &root);
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            self.keep.push((h, t, root)); e
        })();
        println!("{i} {name}: {}", match r { Ok(()) => "ok".to_string(), Err(e) => format!("{e}") });
    }
}
unsafe extern "system" fn pr(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, m, w, l) }
fn main() -> Result<()> {
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _q: DispatcherQueueController = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_ASTA })?;
        let hinst: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(pr), hInstance: hinst, lpszClassName: w!("Probe"), ..Default::default() });
        let mut l = Lab { c: Compositor::new()?, hinst, keep: vec![] };
        let add = |l: &Lab, r: &ContainerVisual, b: CompositionBrush, inset: f32| -> Result<()> { r.Children()?.InsertAtTop(&l.part(&b, inset, 24.0)?) };
        l.pane("plain host", |l, r| add(l, r, l.host()?, 0.0));
        l.pane("host, saturation 1.8 and 0.45 as bright", |l, r| add(l, r, l.fx(colour(behind("a"), 1.8, 0.45, 0.02), &[("a", l.host()?)])?, 0.0));
        l.pane("host moved 60 px", |l, r| add(l, r, l.fx(affine(behind("a"), [1.0, 0.0, 0.0, 1.0, 60.0, 0.0]), &[("a", l.host()?)])?, 0.0));
        l.pane("host shrunk to half about the middle", |l, r| add(l, r, l.fx(affine(behind("a"), [0.5, 0.0, 0.0, 0.5, W / 4.0, H / 4.0]), &[("a", l.host()?)])?, 0.0));
        l.pane("host mirrored", |l, r| add(l, r, l.fx(affine(behind("a"), [-1.0, 0.0, 0.0, 1.0, W, 0.0]), &[("a", l.host()?)])?, 0.0));
        l.pane("host, then own backdrop moved 60 px inside", |l, r| { add(l, r, l.host()?, 0.0)?; add(l, r, l.fx(affine(behind("a"), [1.0, 0.0, 0.0, 1.0, 60.0, 0.0]), &[("a", l.own()?)])?, 40.0) });
        l.pane("host, then own backdrop blurred", |l, r| { add(l, r, l.host()?, 0.0)?; add(l, r, l.fx(blur(behind("a"), 20.0), &[("a", l.own()?)])?, 40.0) });
        l.pane("own backdrop only", |l, r| add(l, r, l.own()?, 0.0));
        l.pane("host blurred more", |l, r| add(l, r, l.fx(blur(behind("a"), 30.0), &[("a", l.host()?)])?, 0.0));
        l.pane("host displaced by itself", |l, r| add(l, r, l.fx(displace(behind("a"), behind("b"), 60.0), &[("a", l.host()?), ("b", l.host()?)])?, 0.0));
        l.pane("rings: brighter rim 2 px, 10 steps of glow, body", |l, r| {
            add(l, r, l.fx(colour(behind("a"), 2.0, 1.6, 0.12), &[("a", l.host()?)])?, 0.0)?;
            for k in 0..10 { let t = k as f32 / 10.0; add(l, r, l.fx(colour(behind("a"), 1.8, 0.95 - 0.5 * t, 0.02), &[("a", l.host()?)])?, 2.0 + k as f32 * 1.5)?; }
            Ok(())
        });
        l.pane("host at 0.6 over the sharp screen", |l, r| { add(l, r, l.host()?, 0.0)?; r.SetOpacity(0.6) });
        l.pane("gradient as mask over host", |l, r| {
            let g = l.c.CreateLinearGradientBrush()?; g.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?; g.SetEndPoint(Vector2 { X: 1.0, Y: 0.0 })?;
            g.ColorStops()?.Append(&l.c.CreateColorGradientStopWithOffsetAndColor(0.0, Color { A: 255, R: 255, G: 255, B: 255 })?)?; g.ColorStops()?.Append(&l.c.CreateColorGradientStopWithOffsetAndColor(1.0, Color { A: 0, R: 255, G: 255, B: 255 })?)?;
            let m = l.c.CreateMaskBrush()?; m.SetSource(&l.host()?)?; m.SetMask(&g)?; add(l, r, m.cast()?, 0.0)
        });
        l.pane("light gradient drawn over host", |l, r| {
            add(l, r, l.host()?, 0.0)?;
            let g = l.c.CreateLinearGradientBrush()?; g.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?; g.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
            g.ColorStops()?.Append(&l.c.CreateColorGradientStopWithOffsetAndColor(0.0, Color { A: 150, R: 255, G: 255, B: 255 })?)?; g.ColorStops()?.Append(&l.c.CreateColorGradientStopWithOffsetAndColor(1.0, Color { A: 0, R: 255, G: 255, B: 255 })?)?;
            add(l, r, g.cast()?, 0.0)
        });
        l.pane("edge strips mirrored outwards", |l, r| {
            add(l, r, l.fx(colour(behind("a"), 1.8, 0.6, 0.02), &[("a", l.host()?)])?, 0.0)?;
            let s = l.c.CreateSpriteVisual()?; s.SetSize(Vector2 { X: 40.0, Y: H })?; s.SetBrush(&l.fx(affine(behind("a"), [-1.0, 0.0, 0.0, 1.0, 40.0, 0.0]), &[("a", l.host()?)])?)?; r.Children()?.InsertAtTop(&s)
        });
        l.pane("host scaled visual", |l, r| { let s = l.part(&l.host()?, 0.0, 24.0)?; s.SetScale(Vector3 { X: 0.5, Y: 0.5, Z: 1.0 })?; r.Children()?.InsertAtTop(&s) });
        l.pane("colour then own backdrop blurred and coloured", |l, r| { add(l, r, l.fx(colour(behind("a"), 2.4, 0.8, 0.0), &[("a", l.host()?)])?, 0.0)?; add(l, r, l.fx(affine(behind("a"), [0.7, 0.0, 0.0, 0.7, W * 0.15, H * 0.15]), &[("a", l.own()?)])?, 14.0) });
        l.pane("drop shadow by a shape", |l, r| { add(l, r, l.host()?, 0.0) });
        println!("ready");
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); }
    }
    Ok(())
}
