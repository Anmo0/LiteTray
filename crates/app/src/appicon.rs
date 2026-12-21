//! App icons for the volume rows: the icon Explorer shows for an exe, as straight-alpha RGBA.
//! Uses the Shell's image factory, so packaged (Store) apps get their real icons too.
//! Call on a COM STA thread (the UI thread).

use windows::core::{Interface, HSTRING};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY};

/// (width, height, RGBA bytes) of `path`'s icon at `size` pixels.
pub fn exe_icon(path: &str, size: i32) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let bmp = factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let out = read_bitmap(bmp);
        let _ = DeleteObject(bmp.into());
        let _ = factory.cast::<windows::core::IUnknown>();
        out
    }
}

/// The desktop wallpaper as a small picture (the Shell's thumbnail of it), or None for a plain
/// colour. Call on a thread of its own: it sets up COM.
pub fn wallpaper() -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    use windows::Win32::UI::Shell::SIIGBF_THUMBNAILONLY;
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    unsafe {
        let mut path = [0u16; 520];
        SystemParametersInfoW(SPI_GETDESKWALLPAPER, path.len() as u32, Some(path.as_mut_ptr() as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).ok()?;
        let len = path.iter().position(|c| *c == 0).unwrap_or(0);
        if len == 0 || CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return None;
        }
        let read = || {
            let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from_wide(&path[..len]), None).ok()?;
            let bmp = factory.GetImage(SIZE { cx: 256, cy: 256 }, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK).ok()?;
            let out = read_bitmap(bmp);
            let _ = DeleteObject(bmp.into());
            out
        };
        let out = read();
        CoUninitialize();
        out
    }
}

/// 32-bit top-down pixels of a DIB section, un-premultiplied into RGBA.
unsafe fn read_bitmap(bmp: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    let mut info = BITMAP::default();
    if GetObjectW(bmp.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as *mut _)) == 0 {
        return None;
    }
    let (w, h) = (info.bmWidth.max(0) as u32, info.bmHeight.unsigned_abs());
    if w == 0 || h == 0 {
        return None;
    }
    let mut bi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32), // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut px = vec![0u8; (w * h * 4) as usize];
    let dc = GetDC(None);
    let lines = GetDIBits(dc, bmp, 0, h, Some(px.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if lines == 0 {
        return None;
    }
    // Some icons come without any alpha (old 24-bit ones): treat them as opaque.
    let has_alpha = px.chunks_exact(4).any(|p| p[3] != 0);
    for p in px.chunks_exact_mut(4) {
        let (b, g, r, a) = (p[0], p[1], p[2], if has_alpha { p[3] } else { 255 });
        let un = |c: u8| if a == 0 || a == 255 { c } else { ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8 };
        p[0] = un(r);
        p[1] = un(g);
        p[2] = un(b);
        p[3] = a;
    }
    Some((w, h, px))
}
