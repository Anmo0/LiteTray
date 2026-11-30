//! Renders the tray icons (main, main + Keep Awake dot, battery numbers) side by side
//! onto a dark taskbar-like background, at 4x, and saves a BMP. Usage: icon_preview <out.bmp>
use litetray::icon::{make, Glyph};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{DrawIconEx, DI_NORMAL};

fn main() {
    let out = std::env::args().nth(1).expect("out path");
    let size = 32;
    let icons = [
        make(size, Glyph::Symbol('\u{E767}'), 0xFFFFFF, None),
        make(size, Glyph::Symbol('\u{E767}'), 0xFFFFFF, Some(0x3DDC84)),
        make(size, Glyph::Text("100"), 0xFFFFFF, None),
        make(size, Glyph::Text("58"), 0xFFFFFF, None),
        make(size, Glyph::Text("9"), 0xFF6B6B, None),
        make(size, Glyph::Text("—"), 0xFFFFFF, None),
    ];
    let (w, h) = (size * icons.len() as i32 + 8 * (icons.len() as i32 + 1), size + 16);
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        SelectObject(dc, bmp.into());
        let bg = CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x00202020));
        FillRect(dc, &windows::Win32::Foundation::RECT { left: 0, top: 0, right: w, bottom: h }, bg);
        for (i, ic) in icons.iter().enumerate() {
            let _ = DrawIconEx(dc, 8 + i as i32 * (size + 8), 8, ic.unwrap(), size, size, 0, None, DI_NORMAL);
        }
        // Read pixels and write a 24-bit BMP scaled 4x.
        let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut px = vec![0u32; (w * h) as usize];
        GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        let s = 4;
        let (ow, oh) = (w * s, h * s);
        let row = ((ow * 3 + 3) / 4) * 4;
        let mut f = Vec::new();
        f.extend_from_slice(b"BM");
        f.extend_from_slice(&((54 + row * oh) as u32).to_le_bytes());
        f.extend_from_slice(&[0; 4]);
        f.extend_from_slice(&54u32.to_le_bytes());
        f.extend_from_slice(&40u32.to_le_bytes());
        f.extend_from_slice(&ow.to_le_bytes());
        f.extend_from_slice(&oh.to_le_bytes());
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&24u16.to_le_bytes());
        f.extend_from_slice(&[0; 24]);
        for y in (0..oh).rev() {
            let mut line = Vec::with_capacity(row as usize);
            for x in 0..ow {
                let p = px[((y / s) * w + x / s) as usize];
                line.extend_from_slice(&[(p & 0xFF) as u8, ((p >> 8) & 0xFF) as u8, ((p >> 16) & 0xFF) as u8]);
            }
            line.resize(row as usize, 0);
            f.extend_from_slice(&line);
        }
        std::fs::write(&out, f).unwrap();
    }
    println!("saved {out}");
}
