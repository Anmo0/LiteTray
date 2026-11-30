//! Generates the LiteTray logo: SVG sources, a PNG preview, and multi-size ICO files
//! (`assets/litetray.ico`, and `litetray_awake.ico` with the Keep Awake dot).
//! Run from the repo root: cargo run -p litetray --example make_logo
//!
//! Meaning: "light over the tray". A half sun rises above the tray bar: Lite is said like
//! "light" (brightness, Keep Awake), and the bar is the system tray the app lives in.
//! The rays double as the app's reach: sound, light, batteries, all from one small spot.
use std::fmt::Write as _;

/// `small` = simplified drawing for 16–24 px (three thicker rays, thicker bar).
fn svg(small: bool, awake: bool) -> String {
    let (cx, cy) = (128.0f32, 172.0f32);
    let (sun, rays, r0, r1, ray_w, bar_h): (f32, &[f32], f32, f32, f32, f32) = if small {
        (60.0, &[-150.0, -90.0, -30.0], 80.0, 112.0, 26.0, 30.0)
    } else {
        (54.0, &[-162.0, -126.0, -90.0, -54.0, -18.0], 72.0, 100.0, 16.0, 22.0)
    };
    let mut s = String::new();
    write!(
        s,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256">
<defs>
 <linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#22345C"/><stop offset="1" stop-color="#0E1424"/></linearGradient>
 <linearGradient id="sun" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFD36B"/><stop offset="1" stop-color="#FF9F3A"/></linearGradient>
 <linearGradient id="bar" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#36E2C4"/><stop offset="1" stop-color="#8CF36A"/></linearGradient>
</defs>
<rect x="12" y="12" width="232" height="232" rx="58" fill="url(#bg)"/>
<rect x="12.5" y="12.5" width="231" height="231" rx="57.5" fill="none" stroke="#FFFFFF" stroke-opacity="0.10"/>
"##
    )
    .unwrap();
    for a in rays {
        let (c, si) = (a.to_radians().cos(), a.to_radians().sin());
        write!(
            s,
            r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="#FFC861" stroke-width="{ray_w}" stroke-linecap="round"/>"##,
            cx + r0 * c,
            cy + r0 * si,
            cx + r1 * c,
            cy + r1 * si
        )
        .unwrap();
    }
    // Half sun sitting on the tray bar.
    write!(s, r#"<path d="M {:.2} {cy} A {sun} {sun} 0 0 1 {:.2} {cy} Z" fill="url(#sun)"/>"#, cx - sun, cx + sun).unwrap();
    let (bx, bw) = if small { (36.0, 184.0) } else { (44.0, 168.0) };
    write!(s, r#"<rect x="{bx}" y="{}" width="{bw}" height="{bar_h}" rx="{}" fill="url(#bar)"/>"#, cy + 6.0, bar_h / 2.0).unwrap();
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

/// ICO with PNG-compressed entries (supported for every size since Vista).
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
        let entries: Vec<(u32, Vec<u8>)> = sizes.iter().map(|&n| (n, render(if n <= 24 { &small } else { &big }, n).encode_png().unwrap())).collect();
        std::fs::write(format!("assets/{name}.ico"), ico(&entries)).unwrap();
        if !awake {
            std::fs::write("assets/litetray_small.svg", &small).unwrap();
            std::fs::write("assets/litetray_512.png", render(&big, 512).encode_png().unwrap()).unwrap();
            std::fs::write("assets/litetray_64.png", render(&big, 64).encode_png().unwrap()).unwrap();
        }
    }
    // Preview: real sizes (16, 20, 24, 32, 48) on a taskbar colour, normal and awake, shown 4x.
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
    std::fs::write("assets/preview_sizes.png", big.encode_png().unwrap()).unwrap();
    println!("wrote assets/litetray.ico, assets/litetray_awake.ico, SVGs, 512 px PNG and preview_sizes.png");
}
