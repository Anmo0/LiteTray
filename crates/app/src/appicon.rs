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

/// The name an exe gives itself (its FileDescription, what Task Manager shows).
pub fn exe_description(path: &str) -> Option<String> {
    use windows::core::w;
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    unsafe {
        let file = HSTRING::from(path);
        let size = GetFileVersionInfoSizeW(&file, None);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(&file, None, size, data.as_mut_ptr() as _).ok()?;
        let find = |what: &HSTRING| {
            let (mut p, mut n) = (std::ptr::null_mut::<core::ffi::c_void>(), 0u32);
            (VerQueryValueW(data.as_ptr() as _, what, &mut p, &mut n).as_bool() && !p.is_null() && n > 0).then_some((p, n as usize))
        };
        // The language and code page the exe says it has, then the usual ones.
        let mut tables = Vec::new();
        if let Some((p, n)) = find(&HSTRING::from_wide(w!("\\VarFileInfo\\Translation").as_wide())).filter(|x| x.1 >= 4) {
            let t = std::slice::from_raw_parts(p as *const [u16; 2], n / 4);
            tables.extend(t.iter().map(|t| std::ptr::read_unaligned(t)).map(|t| format!("{:04x}{:04x}", t[0], t[1])));
        }
        tables.extend(["040904b0".to_string(), "040904e4".to_string()]);
        tables.iter().find_map(|t| {
            let (p, n) = find(&HSTRING::from(format!(r"\StringFileInfo\{t}\FileDescription")))?;
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, n));
            let s = s.trim_end_matches('\0').trim().to_string();
            (!s.is_empty()).then_some(s)
        })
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

/// Windows' accent colour as 0xRRGGBB (its own blue when it can't be read).
pub fn accent() -> u32 {
    let (mut c, mut opaque) = (0u32, windows::core::BOOL(0));
    match unsafe { windows::Win32::Graphics::Dwm::DwmGetColorizationColor(&mut c, &mut opaque) } {
        Ok(()) if c & 0xFFFFFF != 0 => c & 0xFFFFFF,
        _ => 0x0078D4,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_exe_says_its_name() {
        let root = std::env::var("SystemRoot").unwrap();
        assert_eq!(super::exe_description(&format!(r"{root}\explorer.exe")).as_deref(), Some("Windows Explorer"));
        assert_eq!(super::exe_description(r"C:\not\there.exe"), None);
    }
}
