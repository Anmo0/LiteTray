//! App icons for the volume rows: the icon Explorer shows for an exe, as premultiplied RGBA
//! downsampled smoothly to the exact physical pixel size needed on screen (Slint's software
//! renderer uses nearest-neighbor scaling when an image's size differs from its display size).
//! Uses the Shell's image factory, so packaged (Store) apps get their real icons too.
//! Call on a COM STA thread (the UI thread).

use windows::core::{Interface, HSTRING};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY};

/// (width, height, premultiplied RGBA bytes) of `path`'s icon at `size` physical pixels.
pub fn exe_icon(path: &str, size: i32) -> Option<(u32, u32, Vec<u8>)> {
    let target = size.max(1) as u32;
    // Ask Windows for a higher-resolution source icon so our area filter has rich detail to
    // downsample from, avoiding jagged edges at 100%-200% scaling.
    let ask = target.saturating_mul(4).clamp(64, 128) as i32;
    unsafe {
        let factory: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let bmp = factory.GetImage(SIZE { cx: ask, cy: ask }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK).ok()?;
        let out = read_bitmap(bmp);
        let _ = DeleteObject(bmp.into());
        let _ = factory.cast::<windows::core::IUnknown>();
        let (w, h, px) = out?;
        if w == target && h == target {
            Some((w, h, px))
        } else {
            Some((target, target, resize_premul(&px, w, h, target, target)))
        }
    }
}

/// A picture file's pixels (PNG, ICO, JPEG, ...: what Windows reads), at `size` physical pixels:
/// premultiplied RGBA, the picture in the middle when it isn't square. Of the several sizes an ICO
/// holds the one that fits best is taken.
pub fn picture(data: &[u8], size: i32) -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    let target = size.max(1) as u32;
    let sound = |f: &IWICBitmapFrameDecode| unsafe {
        let (mut w, mut h) = (0, 0);
        f.GetSize(&mut w, &mut h).ok()?;
        ((1..=2048).contains(&w) && (1..=2048).contains(&h)).then_some((w, h))
    };
    unsafe {
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let stream = wic.CreateStream().ok()?;
        stream.InitializeFromMemory(data).ok()?;
        let decoder = wic.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        let frames = (0..decoder.GetFrameCount().ok()?.min(32)).filter_map(|i| decoder.GetFrame(i).ok()).filter_map(|f| Some((sound(&f)?, f)));
        // The smallest that is large enough, or else the largest.
        let ((w, h), frame) = frames.min_by_key(|((w, _), _)| if *w >= target { *w } else { 1 << 20 | (4096 - *w) })?;
        let plain = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPRGBA, &frame).ok()?;
        let mut px = vec![0u8; (w * h * 4) as usize];
        plain.CopyPixels(std::ptr::null(), w * 4, &mut px).ok()?;
        let side = w.max(h);
        if w != h {
            let mut square = vec![0u8; (side * side * 4) as usize];
            let (x, y) = ((side - w) / 2, (side - h) / 2);
            for row in 0..h {
                let (from, to) = ((row * w * 4) as usize, (((y + row) * side + x) * 4) as usize);
                square[to..to + (w * 4) as usize].copy_from_slice(&px[from..from + (w * 4) as usize]);
            }
            px = square;
        }
        Some((target, target, if side == target { px } else { resize_premul(&px, side, side, target, target) }))
    }
}

/// An icon in black or in white alone, made for a page of the other colour, gets that page's colour
/// behind it, or it couldn't be seen on dark or on light glass. Others stay as they are.
pub fn on_a_plate(px: Vec<u8>, side: u32) -> Vec<u8> {
    let (mut solid, mut dark, mut light) = (0u32, 0u32, 0u32);
    for p in px.as_chunks::<4>().0.iter().filter(|p| p[3] > 127) {
        let (most, least) = (p[0].max(p[1]).max(p[2]) as u32 * 255 / p[3] as u32, p[0].min(p[1]).min(p[2]) as u32 * 255 / p[3] as u32);
        solid += 1;
        dark += (most < 70) as u32;
        light += (least > 210) as u32;
    }
    let all = side * side;
    // A full square brings its own colour to stand on.
    if solid == 0 || solid > all * 19 / 20 || (dark.max(light) < solid * 9 / 10) {
        return px;
    }
    let back: [u32; 3] = if dark > light { [244, 245, 247] } else { [44, 46, 52] };
    let inner = (side * 3 / 4).max(1);
    let small = resize_premul(&px, side, side, inner, inner);
    let (from, s, r) = ((side - inner) / 2, side as f32, side as f32 * 0.24);
    let mut out = vec![0u8; px.len()];
    for y in 0..side {
        for x in 0..side {
            // How much of this pixel the rounded square covers.
            let out_by = |v: u32| ((v as f32 + 0.5 - s / 2.0).abs() - (s / 2.0 - r)).max(0.0);
            let cover = (r + 0.5 - (out_by(x).powi(2) + out_by(y).powi(2)).sqrt()).clamp(0.0, 1.0);
            let plate = (cover * 255.0).round() as u32;
            let over = if (from..from + inner).contains(&x) && (from..from + inner).contains(&y) {
                let i = (((y - from) * inner + x - from) * 4) as usize;
                [small[i], small[i + 1], small[i + 2], small[i + 3]]
            } else {
                [0; 4]
            };
            let i = ((y * side + x) * 4) as usize;
            let rest = 255 - over[3] as u32;
            for c in 0..3 {
                out[i + c] = (over[c] as u32 + back[c] * plate / 255 * rest / 255).min(255) as u8;
            }
            out[i + 3] = (over[3] as u32 + plate * rest / 255).min(255) as u8;
        }
    }
    out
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

/// 32-bit top-down pixels of a DIB section, converted into premultiplied RGBA.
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
    let has_alpha = px.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
    // IShellItemImageFactory(SIIGBF_ICONONLY) returns straight-alpha BGRA for classic Win32 icons
    // (channels exceed alpha on anti-aliased edges), whereas Store/UWP assets can be premultiplied.
    let straight = !has_alpha || px.as_chunks::<4>().0.iter().any(|p| p[0] > p[3] || p[1] > p[3] || p[2] > p[3]);
    for p in px.as_chunks_mut::<4>().0 {
        let (b, g, r, a) = (p[0], p[1], p[2], if has_alpha { p[3] } else { 255 });
        if straight {
            let pm = |c: u8| ((c as u32 * a as u32 + 127) / 255) as u8;
            p[0] = pm(r);
            p[1] = pm(g);
            p[2] = pm(b);
            p[3] = a;
        } else {
            p[0] = r.min(a);
            p[1] = g.min(a);
            p[2] = b.min(a);
            p[3] = a;
        }
    }
    Some((w, h, px))
}

/// Smoothly resizes premultiplied RGBA pixels: exact fractional box/area averaging when
/// downscaling (no pixel skipping or alpha fringes), bilinear when upscaling.
fn resize_premul(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
        return out;
    }
    if sw < dw || sh < dh {
        // Bilinear upscale for tiny legacy icons.
        for dy in 0..dh {
            let fy = ((dy as f32 + 0.5) * sh as f32 / dh as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
            let y0 = fy.floor() as u32;
            let y1 = (y0 + 1).min(sh - 1);
            let ty = fy - y0 as f32;
            for dx in 0..dw {
                let fx = ((dx as f32 + 0.5) * sw as f32 / dw as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
                let x0 = fx.floor() as u32;
                let x1 = (x0 + 1).min(sw - 1);
                let tx = fx - x0 as f32;
                let at = |x: u32, y: u32| &src[((y * sw + x) * 4) as usize..((y * sw + x) * 4 + 4) as usize];
                let (p00, p10, p01, p11) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
                let blend = |c: usize| {
                    let top = p00[c] as f32 * (1.0 - tx) + p10[c] as f32 * tx;
                    let bot = p01[c] as f32 * (1.0 - tx) + p11[c] as f32 * tx;
                    (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8
                };
                let a = blend(3);
                let dst = ((dy * dw + dx) * 4) as usize;
                out[dst] = blend(0).min(a);
                out[dst + 1] = blend(1).min(a);
                out[dst + 2] = blend(2).min(a);
                out[dst + 3] = a;
            }
        }
        return out;
    }
    let scale_x = sw as f32 / dw as f32;
    let scale_y = sh as f32 / dh as f32;
    for dy in 0..dh {
        let y0 = dy as f32 * scale_y;
        let y1 = (dy + 1) as f32 * scale_y;
        let sy_start = y0.floor() as u32;
        let sy_end = (y1.ceil() as u32).min(sh);
        for dx in 0..dw {
            let x0 = dx as f32 * scale_x;
            let x1 = (dx + 1) as f32 * scale_x;
            let sx_start = x0.floor() as u32;
            let sx_end = (x1.ceil() as u32).min(sw);
            let (mut sr, mut sg, mut sb, mut sa, mut tw) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for sy in sy_start..sy_end {
                let wy = ((sy + 1) as f32).min(y1) - (sy as f32).max(y0);
                if wy <= 0.0 {
                    continue;
                }
                let row = (sy * sw) as usize;
                for sx in sx_start..sx_end {
                    let wx = ((sx + 1) as f32).min(x1) - (sx as f32).max(x0);
                    if wx <= 0.0 {
                        continue;
                    }
                    let w = wx * wy;
                    let i = (row + sx as usize) * 4;
                    sr += src[i] as f32 * w;
                    sg += src[i + 1] as f32 * w;
                    sb += src[i + 2] as f32 * w;
                    sa += src[i + 3] as f32 * w;
                    tw += w;
                }
            }
            if tw > 0.0 {
                let a = (sa / tw).round().clamp(0.0, 255.0) as u8;
                let dst = ((dy * dw + dx) * 4) as usize;
                out[dst] = (sr / tw).round().clamp(0.0, a as f32) as u8;
                out[dst + 1] = (sg / tw).round().clamp(0.0, a as f32) as u8;
                out[dst + 2] = (sb / tw).round().clamp(0.0, a as f32) as u8;
                out[dst + 3] = a;
            }
        }
    }
    out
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

    #[test]
    fn a_picture_file_is_read_at_any_size() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        }
        let logo = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/litetray_64.png")).unwrap();
        for target in [20, 64, 90] {
            let (w, h, px) = super::picture(&logo, target).unwrap();
            assert_eq!((w, h, px.len()), (target as u32, target as u32, (target * target * 4) as usize));
            assert!(px.as_chunks::<4>().0.iter().all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
            assert!(px.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
        }
        assert!(super::picture(b"<html>not found</html>", 32).is_none());
        assert!(super::picture(&logo[..40], 32).is_none());
    }

    #[test]
    fn a_black_icon_gets_a_white_plate() {
        let side = 24u32;
        // A disc of one colour.
        let disc = |c: [u8; 3]| -> Vec<u8> {
            (0..side * side).flat_map(|i| if (i % side).abs_diff(12).pow(2) + (i / side).abs_diff(12).pow(2) < 100 { [c[0], c[1], c[2], 255] } else { [0; 4] }).collect()
        };
        let at = |px: &[u8], x: u32, y: u32| -> [u8; 4] { px[((y * side + x) * 4) as usize..][..4].try_into().unwrap() };
        let black = super::on_a_plate(disc([20, 22, 24]), side);
        assert_eq!(at(&black, 12, 12), [20, 22, 24, 255]);
        assert_eq!(at(&black, 1, 12), [244, 245, 247, 255]);
        assert_eq!(at(&black, 0, 0)[3], 0);
        assert!(black.as_chunks::<4>().0.iter().all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
        let white = super::on_a_plate(disc([255, 255, 255]), side);
        assert_eq!(at(&white, 1, 12), [44, 46, 52, 255]);
        let red = disc([230, 30, 30]);
        assert_eq!(super::on_a_plate(red.clone(), side), red);
        let square = vec![255u8; (side * side * 4) as usize];
        assert_eq!(super::on_a_plate(square.clone(), side), square);
    }

    #[test]
    fn area_downsample_preserves_solid_and_averages_edges() {
        let mut src = vec![0u8; 4 * 4 * 4];
        for y in 0..4 {
            for x in 0..2 {
                let i = (y * 4 + x) * 4;
                src[i..i + 4].copy_from_slice(&[200, 100, 50, 255]);
            }
        }
        let half = super::resize_premul(&src, 4, 4, 2, 2);
        assert_eq!(&half[0..4], &[200, 100, 50, 255]);
        assert_eq!(&half[4..8], &[0, 0, 0, 0]);
        let third = super::resize_premul(&src, 4, 4, 3, 3);
        let mid = &third[4..8];
        assert!(mid[3] > 100 && mid[3] < 160, "expected ~50% alpha, got {:?}", mid);
        for p in third.as_chunks::<4>().0 {
            assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3], "premultiplied invariant broken: {p:?}");
        }
    }

    #[test]
    fn exe_icon_returns_exact_requested_size_and_valid_premul() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        }
        let root = std::env::var("SystemRoot").unwrap();
        let path = format!(r"{root}\explorer.exe");
        for target in [18, 23, 27] {
            let (w, h, px) = super::exe_icon(&path, target).expect("explorer icon");
            assert_eq!((w, h), (target as u32, target as u32));
            assert_eq!(px.len(), (w * h * 4) as usize);
            assert!(px.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
            for p in px.as_chunks::<4>().0 {
                assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3], "invalid premul pixel {p:?}");
            }
        }
    }
}
