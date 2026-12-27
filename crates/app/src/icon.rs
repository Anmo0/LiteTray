//! Tray icons drawn at runtime: the main icon (with a Keep Awake dot) and Battery Icons
//! (percentage drawn on them). GDI renders white text onto black; luminance becomes alpha.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO, SM_CXSMICON};

/// What to draw.
pub enum Glyph<'a> {
    /// A Segoe Fluent Icons code point.
    Symbol(char),
    /// Short text such as "87" or "—".
    Text(&'a str),
}

/// The sizes the logo is drawn in for the tray (assets/litetray.ico).
pub const LOGO_SIZES: [i32; 7] = [16, 20, 24, 32, 40, 48, 64];

/// Tray icon size in pixels for a DPI.
pub fn tray_size(dpi: u32) -> i32 {
    unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) }.max(16)
}

/// Draws a glyph, optionally with a coloured dot in the bottom-right corner.
/// `tint` colours the glyph (0xRRGGBB); `dot` is the dot colour.
pub fn make(size: i32, glyph: Glyph, tint: u32, dot: Option<u32>) -> Option<HICON> {
    unsafe {
        let hdc = CreateCompatibleDC(None);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let dib = CreateDIBSection(Some(hdc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let old = SelectObject(hdc, dib.into());
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
        px.fill(0);

        let (face, text, height): (PCWSTR, Vec<u16>, i32) = match glyph {
            Glyph::Symbol(c) => (w!("Segoe Fluent Icons"), c.to_string().encode_utf16().collect(), size),
            Glyph::Text(t) => {
                let h = if t.chars().count() >= 3 { size * 11 / 16 } else { size * 15 / 16 };
                (w!("Segoe UI Variable Display Semibold"), t.encode_utf16().collect(), h)
            }
        };
        let font = CreateFontW(-height, 0, 0, 0, FW_SEMIBOLD.0 as i32, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, face);
        let oldf = SelectObject(hdc, font.into());
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(0x00FFFFFF));
        let mut rc = RECT { left: 0, top: 0, right: size, bottom: size };
        let mut text = text;
        DrawTextW(hdc, &mut text, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        let _ = GdiFlush();

        // Luminance → alpha, colour from tint (premultiplied BGRA).
        let (tr, tg, tb) = ((tint >> 16) & 0xFF, (tint >> 8) & 0xFF, tint & 0xFF);
        for p in px.iter_mut() {
            let a = ((*p >> 16) & 0xFF).max((*p >> 8) & 0xFF).max(*p & 0xFF);
            *p = (a << 24) | ((tr * a / 255) << 16) | ((tg * a / 255) << 8) | (tb * a / 255);
        }
        if let Some(c) = dot {
            let r = (size as f32 * 0.19).max(3.0);
            let (cx, cy) = (size as f32 - r - 0.5, size as f32 - r - 0.5);
            let (dr, dg, db) = ((c >> 16) & 0xFF, (c >> 8) & 0xFF, c & 0xFF);
            for y in 0..size {
                for x in 0..size {
                    let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                    let cover = (r + 0.5 - d).clamp(0.0, 1.0);
                    if cover > 0.0 {
                        let a = (cover * 255.0) as u32;
                        let i = (y * size + x) as usize;
                        let under = px[i];
                        let inv = 255 - a;
                        let mix = |s: u32, sh: u32| (s * a / 255) + (((under >> sh) & 0xFF) * inv / 255);
                        px[i] = (mix(255, 24) << 24) | (mix(dr, 16) << 16) | (mix(dg, 8) << 8) | mix(db, 0);
                    }
                }
            }
        }

        SelectObject(hdc, oldf);
        let _ = DeleteObject(font.into());
        SelectObject(hdc, old);
        let mask = CreateBitmap(size, size, 1, 1, None);
        let ii = ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: dib };
        let icon = CreateIconIndirect(&ii).ok();
        let _ = DeleteObject(mask.into());
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(hdc);
        icon
    }
}
