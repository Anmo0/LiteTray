//! Generates the LiteTray logo: SVG sources, a PNG preview, and multi-size ICO files
//! (`assets/litetray.ico`, and `litetray_awake.ico` with the Keep Awake dot).
//! Run from the repo root: cargo run -p litetray --example make_logo
//!
//! Meaning: "Halo" (chosen by the owner, 2026-11-30). A dial arc around a warm glow: volume
//! and brightness are both a turn of a knob, and the glow is the light in LiteTray's name.
//! Calm colours: rose to peach on deep navy.
use std::fmt::Write as _;

/// `small` = simplified drawing for 16–24 px (thicker arc, bigger glow, no faint track).
fn svg(small: bool, awake: bool) -> String {
    let (r, arc_w, glow) = if small { (72.0f32, 40.0f32, 36.0f32) } else { (70.0, 24.0, 28.0) };
    // The arc leaves a 90° gap at the bottom (from 135° to 45°, clockwise through the top).
    let a0 = 135f32.to_radians();
    let a1 = 45f32.to_radians();
    let (x0, y0) = (128.0 + r * a0.cos(), 128.0 + r * a0.sin());
    let (x1, y1) = (128.0 + r * a1.cos(), 128.0 + r * a1.sin());
    let mut s = String::new();
    write!(
        s,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">
<defs>
 <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#2A3358"/><stop offset="1" stop-color="#1A1F38"/></linearGradient>
 <linearGradient id="arc" x1="0" y1="1" x2="1" y2="0"><stop offset="0" stop-color="#F79AB0"/><stop offset="1" stop-color="#FFC48A"/></linearGradient>
 <radialGradient id="glow" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="#FFE7C8"/><stop offset="1" stop-color="#FFC48A"/></radialGradient>
</defs>
<rect x="12" y="12" width="232" height="232" rx="64" fill="url(#bg)"/>
<rect x="12.5" y="12.5" width="231" height="231" rx="63.5" fill="none" stroke="#FFFFFF" stroke-opacity="0.14"/>
"##
    )
    .unwrap();
    if !small {
        write!(s, r##"<circle cx="128" cy="128" r="{r}" fill="none" stroke="#FFFFFF" stroke-opacity="0.10" stroke-width="{arc_w}"/>"##).unwrap();
    }
    write!(s, r#"<path d="M {x0:.2} {y0:.2} A {r} {r} 0 1 1 {x1:.2} {y1:.2}" fill="none" stroke="url(#arc)" stroke-width="{arc_w}" stroke-linecap="round"/>"#).unwrap();
    write!(s, r#"<circle cx="128" cy="128" r="{glow}" fill="url(#glow)"/>"#).unwrap();
    if awake {
        // Keep Awake: a green dot top-right with a dark ring so it reads on any taskbar.
        let (r, ring) = if small { (40.0, 14.0) } else { (34.0, 10.0) };
        let c = 256.0 - r - 6.0;
        write!(s, r##"<circle cx="{c}" cy="{c}" r="{}" fill="#0E1424"/><circle cx="{c}" cy="{c}" r="{}" fill="#3DDC84"/>"##, r + ring / 2.0, r - ring / 2.0).unwrap();
    }
    s.push_str("</svg>\n");
    s
}

fn render(svg: &str, size: u32) -> resvg::tiny_skia::Pixmap {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).expect("svg");
    let mut pm = resvg::tiny_skia::Pixmap::new(size, size).unwrap();
    let s = size as f32 / 256.0;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(s, s), &mut pm.as_mut());
    pm
}

/// One entry as a bitmap: drawing the tray icon from a PNG one would bring Windows' picture library
/// into the process, for good. The largest stays a PNG, being the only one worth compressing.
fn bitmap(pm: &resvg::tiny_skia::Pixmap) -> Vec<u8> {
    let n = pm.width();
    let mut out = Vec::new();
    for v in [40, n, 2 * n, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let row = |y: u32| (0..n).map(move |x| pm.pixel(x, y).unwrap().demultiply());
    for y in (0..n).rev() {
        for c in row(y) {
            out.extend_from_slice(&[c.blue(), c.green(), c.red(), c.alpha()]);
        }
    }
    // The mask from before icons had an alpha channel: set where nothing is.
    for y in (0..n).rev() {
        let mut bits = vec![0u8; n.div_ceil(32) as usize * 4];
        for (x, _) in row(y).enumerate().filter(|(_, c)| c.alpha() == 0) {
            bits[x / 8] |= 0x80 >> (x % 8);
        }
        out.extend_from_slice(&bits);
    }
    out
}

/// ICO from entries that are bitmaps or PNGs.
fn ico(entries: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0, 0, 1, 0];
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * entries.len() as u32;
    for (size, png) in entries {
        let b = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[b, b, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in entries {
        out.extend_from_slice(png);
    }
    out
}

fn main() {
    use resvg::tiny_skia::{Color, Pixmap, PixmapPaint, Transform};
    std::fs::create_dir_all("assets").unwrap();
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 256];
    for awake in [false, true] {
        let name = if awake { "litetray_awake" } else { "litetray" };
        let (big, small) = (svg(false, awake), svg(true, awake));
        std::fs::write(format!("assets/{name}.svg"), &big).unwrap();
        let entries: Vec<(u32, Vec<u8>)> = sizes
            .iter()
            .map(|&n| {
                let pm = render(if n <= 24 { &small } else { &big }, n);
                (n, if n < 256 { bitmap(&pm) } else { pm.encode_png().unwrap() })
            })
            .collect();
        std::fs::write(format!("assets/{name}.ico"), ico(&entries)).unwrap();
        if !awake {
            std::fs::write("assets/litetray_small.svg", &small).unwrap();
            std::fs::write("assets/litetray_512.png", render(&big, 512).encode_png().unwrap()).unwrap();
            std::fs::write("assets/litetray_64.png", render(&big, 64).encode_png().unwrap()).unwrap();
        }
    }
    // Preview (not kept in the repo): real sizes (16, 20, 24, 32, 48) on a taskbar colour, normal and awake, shown 4x.
    let shown = [16u32, 20, 24, 32, 48];
    let (w, h) = (shown.iter().map(|s| s + 12).sum::<u32>() + 12, 2 * (48 + 12) + 12);
    let mut strip = Pixmap::new(w, h).unwrap();
    strip.fill(Color::from_rgba8(32, 32, 32, 255));
    for (row, awake) in [false, true].iter().enumerate() {
        let mut x = 12;
        for &n in &shown {
            let p = render(&svg(n <= 24, *awake), n);
            strip.draw_pixmap(x as i32, (12 + row as u32 * 60) as i32, p.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            x += n + 12;
        }
    }
    let mut big = Pixmap::new(w * 4, h * 4).unwrap();
    let paint = PixmapPaint { quality: resvg::tiny_skia::FilterQuality::Nearest, ..Default::default() };
    big.draw_pixmap(0, 0, strip.as_ref(), &paint, Transform::from_scale(4.0, 4.0), None);
    std::fs::write("target/preview_sizes.png", big.encode_png().unwrap()).unwrap();
    println!("wrote assets/litetray.ico, assets/litetray_awake.ico, SVGs, 512 px PNG and target/preview_sizes.png");
}
