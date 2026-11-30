//! Renders logo concepts for the owner to choose from: `assets/concepts/<name>.svg` and one
//! sheet (`assets/concepts/sheet.png`) showing each at 256 px and at real taskbar sizes on a
//! dark and a light taskbar. Run from the repo root:
//! cargo run -p litetray --example logo_concepts
use resvg::tiny_skia::{Color, Pixmap, PixmapPaint, Transform};

const TILE: &str = r##"<rect x="12" y="12" width="232" height="232" rx="64" fill="url(#bg)"/><rect x="12.5" y="12.5" width="231" height="231" rx="63.5" fill="none" stroke="#FFFFFF" stroke-opacity="0.14"/>"##;

/// (name, svg)
fn concepts() -> Vec<(&'static str, String)> {
    vec![
        // 1. Wave: one flowing line that is both a sound wave and a light swell, in mint and soft blue.
        ("wave", format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><defs>
<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#7FD8C8"/><stop offset="1" stop-color="#5B7FE8"/></linearGradient></defs>{TILE}
<path d="M 50 150 C 84 92, 114 92, 128 128 S 172 166, 206 104" fill="none" stroke="#FFFFFF" stroke-opacity="0.45" stroke-width="18" stroke-linecap="round" transform="translate(0 22)"/>
<path d="M 50 140 C 84 82, 114 82, 128 118 S 172 156, 206 94" fill="none" stroke="#FFFFFF" stroke-width="24" stroke-linecap="round"/>
</svg>"##)),
        // 2. Halo: a soft dial (volume and brightness are both a turn of a knob) around a warm glow.
        ("halo", format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><defs>
<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#2A3358"/><stop offset="1" stop-color="#1A1F38"/></linearGradient>
<linearGradient id="arc" x1="0" y1="1" x2="1" y2="0"><stop offset="0" stop-color="#F79AB0"/><stop offset="1" stop-color="#FFC48A"/></linearGradient>
<radialGradient id="glow" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="#FFE7C8"/><stop offset="1" stop-color="#FFC48A"/></radialGradient></defs>{TILE}
<circle cx="128" cy="128" r="70" fill="none" stroke="#FFFFFF" stroke-opacity="0.10" stroke-width="24"/>
<path d="M 78.5 177.5 A 70 70 0 1 1 177.5 177.5" fill="none" stroke="url(#arc)" stroke-width="24" stroke-linecap="round"/>
<circle cx="128" cy="128" r="28" fill="url(#glow)"/>
</svg>"##)),
        // 3. Dawn: a smooth half sun rising over water, with its reflection (Lite = light, the tray
        // as the horizon), today's idea redrawn without rays, in peach and rose.
        ("dawn", format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256"><defs>
<linearGradient id="bg" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#FFB99A"/><stop offset="1" stop-color="#E8789A"/></linearGradient></defs>{TILE}
<path d="M 80 140 A 48 48 0 0 1 176 140 Z" fill="#FFFFFF"/>
<path d="M 58 166 L 198 166" fill="none" stroke="#FFFFFF" stroke-opacity="0.92" stroke-width="16" stroke-linecap="round"/>
<path d="M 92 194 L 164 194" fill="none" stroke="#FFFFFF" stroke-opacity="0.6" stroke-width="16" stroke-linecap="round"/>
</svg>"##)),    ]
}

fn render(svg: &str, size: u32) -> Pixmap {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).expect("svg");
    let mut pm = Pixmap::new(size, size).unwrap();
    let s = size as f32 / 256.0;
    resvg::render(&tree, Transform::from_scale(s, s), &mut pm.as_mut());
    pm
}

fn main() {
    std::fs::create_dir_all("assets/concepts").unwrap();
    let list = concepts();
    // Per concept: a 256 px tile, then 16/24/32 px on a dark and a light taskbar strip, shown 3x.
    let small = [16u32, 24, 32];
    let col_w = 300u32;
    let (w, h) = (col_w * list.len() as u32, 256 + 40 + 2 * (32 * 3 + 24) + 20);
    let mut sheet = Pixmap::new(w, h).unwrap();
    sheet.fill(Color::from_rgba8(40, 42, 48, 255));
    for (c, (name, svg)) in list.iter().enumerate() {
        std::fs::write(format!("assets/concepts/{name}.svg"), svg).unwrap();
        let x0 = c as u32 * col_w + (col_w - 256) / 2;
        sheet.draw_pixmap(x0 as i32, 20, render(svg, 256).as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        for (row, bg) in [(32u8, 32u8, 32u8), (243, 243, 243)].iter().enumerate() {
            let mut strip = Pixmap::new(100, 40).unwrap();
            strip.fill(Color::from_rgba8(bg.0, bg.1, bg.2, 255));
            let mut x = 4;
            for &n in &small {
                strip.draw_pixmap(x, ((40 - n) / 2) as i32, render(svg, n).as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                x += n as i32 + 8;
            }
            let y = 256 + 40 + row as u32 * (32 * 3 + 24);
            let paint = PixmapPaint { quality: resvg::tiny_skia::FilterQuality::Nearest, ..Default::default() };
            let mut big = Pixmap::new(300, 120).unwrap();
            big.draw_pixmap(0, 0, strip.as_ref(), &paint, Transform::from_scale(3.0, 3.0), None);
            sheet.draw_pixmap((c as u32 * col_w) as i32, y as i32, big.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
    }
    sheet.save_png("assets/concepts/sheet.png").unwrap();
    println!("wrote assets/concepts/*.svg and sheet.png");
}
