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

/// The desktop wallpaper as a small RGBA picture, or None for a plain colour or one that can't be
/// read. Call on a thread of its own: it sets up COM.
pub fn wallpaper() -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
    unsafe {
        if CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_err() {
            return None;
        }
        let files = wallpaper_files();
        let out = files.iter().find_map(|f| small_picture(f).ok());
        crate::paths::log(&format!("settings glass: {} from {files:?}", if out.is_some() { "wallpaper" } else { "accent colour" }));
        CoUninitialize();
        out
    }
}

/// Where the wallpaper may be, best first. Windows' old single-path setting comes last: it is
/// empty or stale when each monitor has its own picture, which LiteTray itself sets up when it
/// keeps Wallpaper Engine's picture.
unsafe fn wallpaper_files() -> Vec<HSTRING> {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};
    use windows::Win32::UI::Shell::{DesktopWallpaper, IDesktopWallpaper};
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETDESKWALLPAPER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    let take = |s: PWSTR| {
        let h = HSTRING::from_wide(s.as_wide());
        CoTaskMemFree(Some(s.0 as _));
        h
    };
    let mut files = Vec::new();
    if let Ok(wp) = CoCreateInstance::<_, IDesktopWallpaper>(&DesktopWallpaper, None, CLSCTX_ALL) {
        for i in 0..wp.GetMonitorDevicePathCount().unwrap_or(0) {
            let Ok(id) = wp.GetMonitorDevicePathAt(i).map(&take) else { continue };
            // Monitors seen before but not attached now have no rectangle.
            let Ok(r) = wp.GetMonitorRECT(PCWSTR(id.as_ptr())) else { continue };
            let Ok(file) = wp.GetWallpaper(PCWSTR(id.as_ptr())).map(&take) else { continue };
            // The main monitor's picture first.
            files.insert(if r.left == 0 && r.top == 0 { 0 } else { files.len() }, file);
        }
    }
    // Windows' own copy of what it shows; it has no file extension.
    if let Some(d) = std::env::var_os("APPDATA") {
        files.push(HSTRING::from(std::path::Path::new(&d).join("Microsoft/Windows/Themes/TranscodedWallpaper").as_os_str()));
    }
    let mut path = [0u16; 520];
    if SystemParametersInfoW(SPI_GETDESKWALLPAPER, path.len() as u32, Some(path.as_mut_ptr() as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_ok() {
        files.push(HSTRING::from_wide(&path[..path.iter().position(|c| *c == 0).unwrap_or(0)]));
    }
    files.retain(|f| !f.is_empty());
    files
}

/// Reads a picture file of any kind Windows can, whatever its name, shrunk to 240 x 168 RGBA.
unsafe fn small_picture(file: &HSTRING) -> windows::core::Result<(u32, u32, Vec<u8>)> {
    use windows::Win32::Foundation::GENERIC_READ;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    const W: u32 = 240;
    const H: u32 = 168;
    let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
    let frame = wic.CreateDecoderFromFilename(file, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
    let small = wic.CreateBitmapScaler()?;
    small.Initialize(&frame, W, H, WICBitmapInterpolationModeFant)?;
    let rgba = wic.CreateFormatConverter()?;
    rgba.Initialize(&small, &GUID_WICPixelFormat32bppRGBA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
    let mut px = vec![0u8; (W * H * 4) as usize];
    rgba.CopyPixels(std::ptr::null(), W * 4, &mut px)?;
    Ok((W, H, px))
}

/// Windows' accent colour as 0xRRGGBB (its own blue when it can't be read).
pub fn accent() -> u32 {
    let (mut c, mut opaque) = (0u32, windows::core::BOOL(0));
    match unsafe { windows::Win32::Graphics::Dwm::DwmGetColorizationColor(&mut c, &mut opaque) } {
        Ok(()) if c & 0xFFFFFF != 0 => c & 0xFFFFFF,
        _ => 0x0078D4,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wallpaper_without_a_file_extension_is_read() {
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
        // A 2 x 2 orange BMP, named like Windows' own copy of the wallpaper.
        let mut bmp = b"BM".to_vec();
        for v in [70u32, 0, 54, 40, 2, 2, 1 | 24 << 16, 0, 16, 0, 0, 0, 0] {
            bmp.extend(v.to_le_bytes());
        }
        for _ in 0..2 {
            bmp.extend([0, 128, 255, 0, 128, 255, 0, 0]);
        }
        let file = std::env::temp_dir().join(format!("litetray-test-{}", std::process::id()));
        std::fs::write(&file, bmp).unwrap();
        let got = unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            small_picture(&HSTRING::from(file.as_os_str()))
        };
        let _ = std::fs::remove_file(&file);
        let (w, h, px) = got.unwrap();
        assert_eq!(px.len(), (w * h * 4) as usize);
        assert_eq!(px[..4], [255, 128, 0, 255]);
    }
}
