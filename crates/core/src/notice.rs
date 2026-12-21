//! On-screen notices in the looks picked in Settings: what a notice says (`Notice`), where its
//! parts go (`layout`) and its pixels (`paint`). All plain arithmetic: the app supplies the text
//! as coverage masks and a small picture of the screen behind it, and shows the result.
//!
//! The glass is painted here, not by Windows' acrylic: that turns into a flat colour in a window
//! that never gets the focus, has fixed corners, and keeps the GPU busy while it shows. One
//! small blurred picture per notice gives the same look on every PC and costs nothing after it.

/// The looks, as stored in settings.ini (owner, 2026-12-22: all of them, picked in Settings).
/// "classic" is the pill from before, drawn by the app itself.
pub const STYLES: [&str; 5] = ["classic", "clear", "fill", "ring", "capsule"];

pub const BLUE: u32 = 0x60CDFF;
pub const RED: u32 = 0xFF6B6B;
pub const AMBER: u32 = 0xFFC95C;
pub const GREEN: u32 = 0x6CCB5F;

/// Segoe Fluent Icons.
pub mod glyph {
    pub const INFO: char = '\u{E946}';
    pub const WARNING: char = '\u{E7BA}';
    pub const SPEAKER: char = '\u{E767}';
    pub const MIC: char = '\u{E720}';
    pub const MIC_OFF: char = '\u{EC54}';
    pub const BRIGHTNESS: char = '\u{E706}';
    pub const UPDATE: char = '\u{E895}';
    pub const FOCUS: char = '\u{E916}';
    pub const BREAK: char = '\u{EC32}';
    pub const KEYBOARD: char = '\u{E765}';
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub glyph: char,
    /// The colour of the event, 0xRRGGBB.
    pub tint: u32,
    /// The whole message on one line, for the classic pill.
    pub text: String,
    pub title: String,
    pub sub: String,
    /// A number to show large ("60%").
    pub value: String,
    /// The level it stands for, 0..=100.
    pub level: Option<u8>,
}

impl Notice {
    /// A notice from one line of text. "Sonar → Nova 7" names the new thing first and what
    /// changed under it; "OBS: no answer" and "It stopped. Try this" split into two lines.
    pub fn new(glyph: char, tint: u32, text: &str) -> Notice {
        let (title, sub) = split(text);
        Notice { glyph, tint, text: text.to_string(), title, sub, value: String::new(), level: None }
    }

    /// A number shown large, taken off the end of the title.
    pub fn value(mut self, value: &str, level: Option<u8>) -> Notice {
        if let Some(t) = self.title.strip_suffix(value) {
            self.title = t.trim_end().to_string();
        }
        self.value = value.to_string();
        self.level = level.map(|l| l.min(100));
        self
    }

    /// The small line under the title (not in the classic pill).
    pub fn detail(mut self, sub: &str) -> Notice {
        self.sub = sub.to_string();
        self
    }

    /// Arabic text: the notice is laid out from the right.
    pub fn rtl(&self) -> bool {
        is_rtl(&self.title)
    }
}

/// The text starts in Arabic.
pub fn is_rtl(text: &str) -> bool {
    text.chars().find(|c| c.is_alphabetic()).is_some_and(is_arabic)
}

fn is_arabic(c: char) -> bool {
    matches!(c, '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
}

fn split(text: &str) -> (String, String) {
    let text = text.trim();
    if let Some((a, b)) = text.split_once(" \u{2192} ") {
        return (b.trim().to_string(), a.trim().to_string());
    }
    match [": ", ". "].iter().filter_map(|s| text.find(s)).min() {
        Some(i) => (text[..i].to_string(), text[i + 2..].trim().to_string()),
        None => (text.trim_end_matches('.').to_string(), String::new()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    Icon,
    Regular,
    Semibold,
    Bold,
}

/// How much of each pixel a text covers. `h` may run past `line_h` (the height it takes in the
/// layout), so low letters aren't cut off.
#[derive(Clone, Debug, Default)]
pub struct Mask {
    pub w: i32,
    pub h: i32,
    pub line_h: i32,
    pub a: Vec<u8>,
}

/// Asks the app for a text: face, pixel height, text, widest it may be, and most lines.
pub type TextFn<'a> = dyn FnMut(Face, i32, &str, i32, i32) -> Mask + 'a;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

enum Piece {
    /// A rounded box; `fade` is the alpha at its far end (from the near one, across).
    Fill { r: Rect, radius: f32, color: u32, alpha: f32, fade: f32, flip: bool },
    Ring { cx: f32, cy: f32, radius: f32, width: f32, share: f32, color: u32, alpha: f32 },
    Text { x: i32, y: i32, mask: Mask, color: u32, alpha: f32 },
}

pub struct Laid {
    pub w: i32,
    pub h: i32,
    radius: f32,
    glass: bool,
    scale: f32,
    pieces: Vec<Piece>,
}

/// The space around the panel for its shadow, at 100% scaling.
const MARGIN: f32 = 24.0;

pub fn margin(scale: f32) -> i32 {
    (MARGIN * scale).round() as i32
}

const WHITE: u32 = 0xFFFFFF;
const DIM: f32 = 0.70;

/// Places a notice's parts. `style` is an index into STYLES (1..=4); `max_w` the widest panel.
pub fn layout(style: u32, n: &Notice, scale: f32, max_w: i32, text: &mut TextFn) -> Laid {
    let mut l = match style {
        3 => ring(n, scale, text),
        _ => bar(style, n, scale, max_w, text),
    };
    if n.rtl() && style != 3 {
        for p in &mut l.pieces {
            match p {
                Piece::Fill { r, flip, .. } => {
                    r.x = l.w - r.x - r.w;
                    *flip = true;
                }
                Piece::Ring { cx, .. } => *cx = l.w as f32 - *cx,
                Piece::Text { x, mask, .. } => *x = l.w - *x - mask.w,
            }
        }
    }
    l
}

fn bar(style: u32, n: &Notice, scale: f32, max_w: i32, text: &mut TextFn) -> Laid {
    let s = |v: f32| (v * scale).round() as i32;
    let (clear, fill, capsule) = (style == 1, style == 2, style == 4);
    let h = s(if capsule { 88.0 } else { 104.0 });
    let low = n.level.is_some_and(|l| l <= 10);
    // Where the text starts and ends, and the sizes of title, line under it, and value.
    let icon_box = s(if capsule { 64.0 } else { 44.0 });
    let left = s(if capsule {
        12.0
    } else if fill && low {
        // A nearly empty level stays clear of the icon.
        52.0
    } else {
        28.0
    });
    let text_x = left + icon_box + s(if capsule { 18.0 } else { 24.0 });
    let right = s(if capsule { 36.0 } else { 32.0 });
    let (title_px, sub_px, value_px) = if capsule { (26.0, 16.0, 30.0) } else if fill { (30.0, 17.0, 38.0) } else { (30.0, 17.0, 30.0) };

    let value = (!n.value.is_empty()).then(|| text(if clear { Face::Semibold } else { Face::Bold }, s(value_px), &n.value, max_w / 2, 1));
    let value_w = value.as_ref().map_or(0, |v| v.w + s(26.0));
    let room = (max_w - text_x - right - value_w).max(s(120.0));
    let mut title = text(Face::Semibold, s(title_px), &n.title, room, 1);
    // Long text goes on two lines in a smaller font, as in the classic pill.
    if title.w > s(560.0).min(room - 1) {
        title = text(Face::Semibold, s(title_px * 0.74), &n.title, s(560.0).min(room), 2);
    }
    let sub = (!n.sub.is_empty()).then(|| text(Face::Regular, s(sub_px), &n.sub, room, 1));
    let text_w = title.w.max(sub.as_ref().map_or(0, |m| m.w));
    let w = (text_x + text_w + value_w + right).clamp(s(if capsule { 300.0 } else if fill { 380.0 } else { 330.0 }), max_w.max(s(380.0)));

    let mut p = Vec::new();
    // A shade under the event's colour, so white text reads on it over a white page too.
    let deep = [16, 8, 0].iter().fold(0, |c, sh| c | (((n.tint >> sh & 255) * 18 / 25) << sh));
    let all = Rect { x: 0, y: 0, w, h };
    if fill {
        match n.level {
            Some(l) => {
                if low {
                    p.push(Piece::Fill { r: all, radius: 0.0, color: deep, alpha: 0.22, fade: 0.22, flip: false });
                }
                let a = if low { 0.95 } else { 0.66 };
                p.push(Piece::Fill { r: Rect { w: w * l as i32 / 100, ..all }, radius: 0.0, color: deep, alpha: a, fade: a, flip: false });
            }
            None => p.push(Piece::Fill { r: all, radius: 0.0, color: deep, alpha: 0.70, fade: 0.15, flip: false }),
        }
    }
    let icon = text(Face::Icon, s(if capsule { 34.0 } else { 40.0 }), &n.glyph.to_string(), icon_box * 2, 1);
    if capsule {
        let r = Rect { x: left, y: (h - icon_box) / 2, w: icon_box, h: icon_box };
        p.push(Piece::Fill { r, radius: icon_box as f32 / 2.0, color: n.tint, alpha: 1.0, fade: 1.0, flip: false });
    }
    p.push(Piece::Text { x: left + (icon_box - icon.w) / 2, y: (h - icon.line_h) / 2, mask: icon, color: if capsule { 0x14161A } else { WHITE }, alpha: 1.0 });

    // The clear look draws the level as a thin line under the text.
    let line = if clear && n.level.is_some() { s(4.0) + s(7.0) } else { 0 };
    let block = title.line_h + sub.as_ref().map_or(0, |m| m.line_h);
    let top = (h - block - line) / 2;
    if let Some(v) = value {
        p.push(Piece::Text { x: w - right - v.w, y: (h - line - v.line_h) / 2, mask: v, color: if capsule { n.tint } else { WHITE }, alpha: 1.0 });
    }
    let sub_y = top + title.line_h;
    p.push(Piece::Text { x: text_x, y: top, mask: title, color: WHITE, alpha: 1.0 });
    if let Some(m) = sub {
        p.push(Piece::Text { x: text_x, y: sub_y, mask: m, color: WHITE, alpha: if fill { 0.82 } else { DIM } });
    }
    if let (true, Some(l)) = (line > 0, n.level) {
        let t = s(4.0);
        let r = Rect { x: text_x, y: top + block + s(7.0), w: w - text_x - right, h: t };
        p.push(Piece::Fill { r, radius: t as f32 / 2.0, color: WHITE, alpha: 0.2, fade: 0.2, flip: false });
        p.push(Piece::Fill { r: Rect { w: (r.w * l as i32 / 100).max(t), ..r }, radius: t as f32 / 2.0, color: if low { RED } else { WHITE }, alpha: 1.0, fade: 1.0, flip: false });
    }
    Laid { w, h, radius: if capsule { h as f32 / 2.0 } else { 18.0 * scale }, glass: !capsule, scale, pieces: p }
}

fn ring(n: &Notice, scale: f32, text: &mut TextFn) -> Laid {
    let s = |v: f32| (v * scale).round() as i32;
    let w = s(212.0);
    let room = w - s(28.0);
    let title = text(Face::Semibold, s(17.0), &n.title, room, 3);
    let sub = (!n.sub.is_empty()).then(|| text(Face::Regular, s(14.0), &n.sub, room, 3));
    let block = title.line_h + sub.as_ref().map_or(0, |m| m.line_h);
    // A square for short text; it grows down for a long one.
    let text_top = s(138.0);
    let h = (text_top + block + s(16.0)).max(w);
    let (cx, cy, r) = (w as f32 / 2.0, 72.0 * scale, 48.0 * scale);
    let mut p = Vec::new();
    let thick = 6.5 * scale;
    match n.level {
        Some(l) => {
            p.push(Piece::Ring { cx, cy, radius: r, width: thick, share: 1.0, color: WHITE, alpha: 0.19 });
            p.push(Piece::Ring { cx, cy, radius: r, width: thick, share: l as f32 / 100.0, color: n.tint, alpha: 1.0 });
        }
        None => p.push(Piece::Ring { cx, cy, radius: r, width: thick, share: 1.0, color: n.tint, alpha: 1.0 }),
    }
    // A value that fits goes inside the ring, under a smaller icon ("60%", not "60% · 40%").
    let value = (!n.value.is_empty()).then(|| text(Face::Bold, s(if n.value.chars().count() > 4 { 17.0 } else { 27.0 }), &n.value, s(84.0), 1));
    let icon = text(Face::Icon, s(if value.is_some() { 24.0 } else { 46.0 }), &n.glyph.to_string(), w, 1);
    let (ix, iw) = ((w - icon.w) / 2, icon.line_h);
    p.push(Piece::Text { x: ix, y: cy as i32 - if value.is_some() { s(32.0) } else { iw / 2 }, mask: icon, color: WHITE, alpha: 1.0 });
    if let Some(v) = value {
        p.push(Piece::Text { x: (w - v.w) / 2, y: cy as i32 - s(8.0), mask: v, color: WHITE, alpha: 1.0 });
    }
    let top = text_top + (h - s(16.0) - text_top - block) / 2;
    let sub_y = top + title.line_h;
    p.push(Piece::Text { x: (w - title.w) / 2, y: top, mask: title, color: WHITE, alpha: 1.0 });
    if let Some(m) = sub {
        p.push(Piece::Text { x: (w - m.w) / 2, y: sub_y, mask: m, color: WHITE, alpha: DIM });
    }
    Laid { w, h, radius: 22.0 * scale, glass: true, scale, pieces: p }
}

/// The screen behind the notice, shrunk by CELL each way and blurred (0xRRGGBB pixels).
pub struct Backdrop {
    w: i32,
    h: i32,
    px: Vec<[f32; 3]>,
}

/// One backdrop pixel stands for this many screen pixels each way.
pub const CELL: i32 = 8;

impl Backdrop {
    /// From the shrunk picture. Returns None for an all-black one: what Windows gives for a game
    /// that owns the screen or protected video.
    pub fn new(w: i32, h: i32, px: &[u32]) -> Option<Backdrop> {
        if w <= 0 || h <= 0 || px.len() != (w * h) as usize || px.iter().all(|p| p & 0xFFFFFF == 0) {
            return None;
        }
        let mut v: Vec<[f32; 3]> = px.iter().map(|p| [(p >> 16 & 255) as f32, (p >> 8 & 255) as f32, (p & 255) as f32]).collect();
        // Three box blurs each way come close to a Gaussian of about 20 screen pixels: soft, but
        // what lies behind the pane still shows as shapes.
        for _ in 0..3 {
            blur(&mut v, w, h, 1, w, 2);
            blur(&mut v, h, w, w, 1, 2);
        }
        Some(Backdrop { w, h, px: v })
    }

    /// The colour at a point given in screen pixels from the picture's corner.
    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let c = CELL as f32;
        let (fx, fy) = ((x / c - 0.5).clamp(0.0, (self.w - 1) as f32), (y / c - 0.5).clamp(0.0, (self.h - 1) as f32));
        let (x0, y0) = (fx as i32, fy as i32);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let p = |x: i32, y: i32| self.px[(y * self.w + x) as usize];
        let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
        std::array::from_fn(|i| (a[i] * (1.0 - tx) + b[i] * tx) * (1.0 - ty) + (c[i] * (1.0 - tx) + d[i] * tx) * ty)
    }
}

/// The glass behind the Settings window, as RGB bytes with their width and height: the wallpaper
/// (RGBA bytes) blurred into soft colour and brought to a brightness the text reads on, dark or
/// light. A missing, black or grey wallpaper has no colour to give, so the glass takes `accent`
/// (Windows' accent colour) instead: it always looks like glass.
pub fn wash(wallpaper: Option<(u32, u32, Vec<u8>)>, accent: u32, dark: bool) -> (u32, u32, Vec<u8>) {
    const W: i32 = 60;
    const H: i32 = 42;
    let grey = |c: &[f32; 3]| c[0] * 0.30 + c[1] * 0.59 + c[2] * 0.11;
    let mut v = wallpaper.and_then(|(w, h, px)| shrink(w, h, &px, W, H)).unwrap_or_else(|| vec![[0.0; 3]; (W * H) as usize]);
    for _ in 0..3 {
        blur(&mut v, W, H, 1, W, 4);
        blur(&mut v, H, W, W, 1, 4);
    }
    let colour = v.iter().map(|c| c.iter().fold(0f32, |m, x| m.max(*x)) - c.iter().fold(255f32, |m, x| m.min(*x))).sum::<f32>() / v.len() as f32;
    let own = ((24.0 - colour) / 16.0).clamp(0.0, 1.0);
    if own > 0.0 {
        for (i, c) in v.iter_mut().enumerate() {
            let a = aurora((i as i32 % W) as f32 / W as f32, (i as i32 / W) as f32 / H as f32, accent);
            *c = std::array::from_fn(|k| c[k] + (a[k] - c[k]) * own);
        }
    }
    let (lo, hi) = v.iter().map(grey).fold((255f32, 0f32), |(l, h), g| (l.min(g), h.max(g)));
    let (from, to) = if dark { (34.0, 74.0) } else { (212.0, 244.0) };
    for c in v.iter_mut() {
        let g = grey(c);
        let base = from + (to - from) * (g - lo) / (hi - lo).max(30.0);
        // How much of the colour stays: in full on dark glass, a tint on light glass.
        let keep = if dark { 0.75 * (base / g.max(40.0)).min(1.0) + 0.12 } else { 0.30 };
        *c = std::array::from_fn(|k| (base + (c[k] - g) * keep).clamp(0.0, 255.0));
    }
    let b = Backdrop { w: W, h: H, px: v };
    let (ow, oh) = (W * CELL, H * CELL);
    let mut out = Vec::with_capacity((ow * oh * 3) as usize);
    for y in 0..oh {
        for x in 0..ow {
            // Noise of under one step: without it the soft gradients show bands.
            let n = ((x.wrapping_mul(7919) ^ y.wrapping_mul(104_729)) & 3) as f32 * 0.25 - 0.375;
            out.extend(b.at(x as f32 + 0.5, y as f32 + 0.5).map(|c| (c + n).round().clamp(0.0, 255.0) as u8));
        }
    }
    (ow as u32, oh as u32, out)
}

/// A picture averaged into `cw` x `ch` cells. None when it's empty or all black.
fn shrink(w: u32, h: u32, rgba: &[u8], cw: i32, ch: i32) -> Option<Vec<[f32; 3]>> {
    let (w, h) = (w as i64, h as i64);
    if w < 1 || h < 1 || rgba.len() as i64 != w * h * 4 {
        return None;
    }
    let mut small = Vec::with_capacity((cw * ch) as usize);
    for y in 0..ch as i64 {
        for x in 0..cw as i64 {
            let span = |i: i64, n: i64, full: i64| (i * full / n, ((i + 1) * full / n).max(i * full / n + 1));
            let ((x0, x1), (y0, y1)) = (span(x, cw as i64, w), span(y, ch as i64, h));
            let mut sum = [0u64; 3];
            for py in y0..y1 {
                for px in x0..x1 {
                    let i = ((py * w + px) * 4) as usize;
                    for c in 0..3 {
                        sum[c] += rgba[i + c] as u64;
                    }
                }
            }
            let n = ((x1 - x0) * (y1 - y0)) as f32;
            small.push(sum.map(|s| s as f32 / n));
        }
    }
    small.iter().any(|c| c.iter().any(|v| *v >= 1.0)).then_some(small)
}

/// Soft lights in the accent colour and its two neighbours; `x` and `y` run from 0 to 1.
fn aurora(x: f32, y: f32, accent: u32) -> [f32; 3] {
    let a: [f32; 3] = [16, 8, 0].map(|sh| (accent >> sh & 255) as f32);
    let (warm, cool) = ([a[0] * 0.55 + 105.0, a[1] * 0.45 + 10.0, a[2] * 0.60 + 60.0], [a[0] * 0.30, a[1] * 0.55 + 85.0, a[2] * 0.55 + 95.0]);
    let near = |cx: f32, cy: f32, r: f32| (1.0 - ((x - cx).hypot(y - cy) / r).min(1.0)).powi(2);
    let (l0, l1, l2) = (near(0.15, 0.05, 0.95), near(0.95, 0.30, 0.80), near(0.45, 1.05, 0.80));
    std::array::from_fn(|k| (a[k] * 0.22 + a[k] * l0 + warm[k] * l1 + cool[k] * l2).min(255.0))
}

/// Box blur, `r` pixels each way, of `rows` lines of `len` pixels; `step` between pixels, `next`
/// between lines.
fn blur(v: &mut [[f32; 3]], len: i32, rows: i32, step: i32, next: i32, r: i32) {
    let mut line = vec![[0f32; 3]; len as usize];
    for row in 0..rows {
        for (i, o) in line.iter_mut().enumerate() {
            let mut sum = [0f32; 3];
            for k in -r..=r {
                let j = (i as i32 + k).clamp(0, len - 1);
                let p = v[(row * next + j * step) as usize];
                for c in 0..3 {
                    sum[c] += p[c];
                }
            }
            *o = sum.map(|c| c / (2 * r + 1) as f32);
        }
        for (i, o) in line.iter().enumerate() {
            v[(row * next + i as i32 * step) as usize] = *o;
        }
    }
}

/// The finished picture: premultiplied 0xAARRGGBB, the panel plus `margin` on every side.
pub struct Picture {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

/// Paints a notice. `behind` is the backdrop and where the picture's top-left corner lies in it
/// (screen pixels); without one the panel is a solid dark.
pub fn paint(l: &Laid, behind: Option<(&Backdrop, i32, i32)>) -> Picture {
    let m = margin(l.scale);
    let (w, h) = (l.w + 2 * m, l.h + 2 * m);
    let (pw, ph) = (l.w as f32, l.h as f32);
    let mut out = vec![0u32; (w * h) as usize];
    let drop = 6.0 * l.scale;
    // The panel's own pixels, not premultiplied, with the panel's edge as their alpha.
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (x as f32 + 0.5 - m as f32, y as f32 + 0.5 - m as f32);
            let d = distance(px, py, pw, ph, l.radius);
            let cover = (0.5 - d).clamp(0.0, 1.0);
            // The shadow fades to nothing inside the margin.
            let sd = distance(px, py - drop, pw, ph, l.radius);
            let t = (1.0 - (sd.max(0.0) / (m as f32 - drop)).min(1.0)).powi(2);
            let shadow = 0.36 * t * (1.0 - cover);
            if cover <= 0.0 {
                out[(y * w + x) as usize] = ((shadow * 255.0).round() as u32) << 24;
                continue;
            }
            // Close to its edge a thick pane bends what's behind it, pulling it in from outside.
            let bend = if l.glass { (1.0 + d / (16.0 * l.scale)).clamp(0.0, 1.0).powi(2) * 26.0 * l.scale } else { 0.0 };
            let (ux, uy) = ((px / pw * 2.0 - 1.0).powi(3), (py / ph * 2.0 - 1.0).powi(3));
            let mut c = match (l.glass, behind) {
                (true, Some((b, bx, by))) => glass(b.at((bx + x) as f32 + 0.5 + ux * bend, (by + y) as f32 + 0.5 + uy * bend)),
                (true, None) => glass([38.0, 38.0, 42.0]),
                _ => [27.0, 28.0, 32.0],
            };
            if l.glass {
                // Light falls on the top of the pane and lies across its corner in a slanted band.
                mix(&mut c, WHITE, 0.07 * (1.0 - py / (ph * 0.55)).clamp(0.0, 1.0));
                let across = (px + py * 0.7) / ph.max(1.0);
                mix(&mut c, WHITE, 0.05 * ((1.05 - across) * 6.0).clamp(0.0, 1.0));
            }
            for p in &l.pieces {
                match p {
                    Piece::Fill { r, radius, color, alpha, fade, flip } => {
                        let (qx, qy) = (px - r.x as f32, py - r.y as f32);
                        let a = (0.5 - distance(qx, qy, r.w as f32, r.h as f32, *radius)).clamp(0.0, 1.0);
                        if a > 0.0 {
                            let t = (qx / r.w.max(1) as f32).clamp(0.0, 1.0);
                            let t = if *flip { 1.0 - t } else { t };
                            mix(&mut c, *color, a * (alpha + (fade - alpha) * t));
                        }
                    }
                    Piece::Ring { cx, cy, radius, width, share, color, alpha } => {
                        mix(&mut c, *color, alpha * arc(px - cx, py - cy, *radius, *width, *share));
                    }
                    Piece::Text { .. } => {}
                }
            }
            // The rim: one pixel, lighter than the pane. On glass it catches the light at the top
            // left and again, weaker, at the bottom right.
            let shine = if l.glass {
                let t = (px / pw + py / ph) - 1.0;
                0.22 + if t < 0.0 { 0.42 * t * t } else { 0.24 * t * t }
            } else {
                0.11
            };
            mix(&mut c, WHITE, shine * (1.0 + d + l.scale.max(1.0) - 0.5).clamp(0.0, 1.0));
            // A touch of noise keeps the soft gradients from showing bands.
            let n = if l.glass { ((x.wrapping_mul(7919) ^ y.wrapping_mul(104_729)) & 3) as f32 * 0.5 - 0.75 } else { 0.0 };
            let a = cover + shadow;
            let ch = |v: f32| (((v + n).clamp(0.0, 255.0) * cover).round() as u32).min(255);
            out[(y * w + x) as usize] = ((a * 255.0).round() as u32) << 24 | ch(c[0]) << 16 | ch(c[1]) << 8 | ch(c[2]);
        }
    }
    for p in &l.pieces {
        let Piece::Text { x, y, mask, color, alpha } = p else { continue };
        for my in 0..mask.h {
            for mx in 0..mask.w {
                let (ox, oy) = (x + mx + m, y + my + m);
                let a = mask.a[(my * mask.w + mx) as usize] as f32 / 255.0 * alpha;
                if a > 0.0 && ox >= m && oy >= m && ox < m + l.w && oy < m + l.h {
                    let i = (oy * w + ox) as usize;
                    let under = out[i];
                    let ch = |sh: u32| {
                        let (u, c) = ((under >> sh & 255) as f32, (color >> sh & 255) as f32);
                        ((u + (c - u) * a).round() as u32) << sh
                    };
                    out[i] = under & 0xFF00_0000 | ch(16) | ch(8) | ch(0);
                }
            }
        }
    }
    Picture { w, h, px: out }
}

/// The blurred screen seen through the pane. Its colours stay; its brightness moves into a
/// middle band, so the pane stands out as lighter over a dark window and still carries white
/// text over a white page.
fn glass(c: [f32; 3]) -> [f32; 3] {
    let grey = c[0] * 0.30 + c[1] * 0.59 + c[2] * 0.11;
    let base = 45.0 + grey * 0.23;
    let out: [f32; 3] = std::array::from_fn(|i| (base + (c[i] - grey) * 0.75).clamp(0.0, 255.0));
    // Strong green and yellow look far brighter than their grey: hold them down for the text.
    let bright = (out[0] * out[0] * 0.2126 + out[1] * out[1] * 0.7152 + out[2] * out[2] * 0.0722).sqrt();
    out.map(|v| v * (114.0 / bright.max(114.0)))
}

fn mix(c: &mut [f32; 3], color: u32, a: f32) {
    for (i, sh) in [16, 8, 0].into_iter().enumerate() {
        c[i] += ((color >> sh & 255) as f32 - c[i]) * a.clamp(0.0, 1.0);
    }
}

/// Signed distance from a point to a rounded box at the origin (negative inside).
fn distance(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let r = r.min(w / 2.0).min(h / 2.0);
    let (qx, qy) = ((x - w / 2.0).abs() - w / 2.0 + r, (y - h / 2.0).abs() - h / 2.0 + r);
    qx.max(qy).min(0.0) + qx.max(0.0).hypot(qy.max(0.0)) - r
}

/// Coverage of a ring drawn clockwise from the top for `share` of the way round.
fn arc(x: f32, y: f32, radius: f32, width: f32, share: f32) -> f32 {
    let band = (width / 2.0 + 0.5 - (x.hypot(y) - radius).abs()).clamp(0.0, 1.0);
    if band <= 0.0 || share >= 1.0 {
        return band;
    }
    let turn = std::f32::consts::TAU;
    let a = x.atan2(-y).rem_euclid(turn);
    // Pixels inside the drawn part, counted along the ring from its nearer end.
    let inside = if a <= share * turn { a.min(share * turn - a) } else { -(a - share * turn).min(turn - a) };
    band * (inside * radius + 0.5).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Solid blocks half as wide as high per letter.
    fn blocks(_: Face, px: i32, t: &str, max: i32, lines: i32) -> Mask {
        let full = (t.chars().count() as i32 * px / 2).max(1);
        let n = ((full + max - 1) / max).clamp(1, lines);
        let (w, h) = (full.min(max), px * n);
        Mask { w, h, line_h: h, a: vec![255; (w * h) as usize] }
    }

    fn sample() -> Notice {
        Notice::new(glyph::BRIGHTNESS, AMBER, "Brightness 60%").value("60%", Some(60))
    }

    #[test]
    fn text_splits_into_title_and_line() {
        let t = |s: &str| {
            let n = Notice::new(glyph::INFO, BLUE, s);
            (n.title, n.sub)
        };
        let p = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(t("Sonar \u{2192} Arctis Nova 7"), p("Arctis Nova 7", "Sonar"));
        assert_eq!(t("New in Sonar: Realtek"), p("New in Sonar", "Realtek"));
        assert_eq!(t("TranslucentTB keeps closing. Tray menu: Restart Explorer"), p("TranslucentTB keeps closing", "Tray menu: Restart Explorer"));
        assert_eq!(t("Layout fix can't type into an app run as administrator."), p("Layout fix can't type into an app run as administrator", ""));
        assert_eq!(t("Version 1.5.8"), p("Version 1.5.8", ""));
    }

    #[test]
    fn the_value_moves_out_of_the_title_and_the_pill_keeps_the_whole_text() {
        let n = sample();
        assert_eq!((n.title.as_str(), n.value.as_str(), n.text.as_str()), ("Brightness", "60%", "Brightness 60%"));
        assert_eq!(Notice::new(glyph::INFO, BLUE, "OBS \u{2192} Game").text, "OBS \u{2192} Game");
    }

    #[test]
    fn arabic_is_laid_out_from_the_right() {
        assert!(Notice::new(glyph::BREAK, GREEN, "انتهى وقت التركيز").rtl());
        assert!(!sample().rtl());
        // The icon, first from the left in English, is on the right.
        let x = |t: &str| match &layout(1, &Notice::new(glyph::BREAK, GREEN, t), 1.0, 1440, &mut blocks).pieces[0] {
            Piece::Text { x, .. } => *x,
            _ => panic!("icon first"),
        };
        assert!(x("Focus is over") < 60);
        assert!(x("انتهى وقت التركيز") > 200);
    }

    #[test]
    fn every_look_keeps_its_parts_inside_and_within_the_width() {
        let long = Notice::new(glyph::KEYBOARD, AMBER, &format!("{} is used by another app. Close it and LiteTray's layout fix takes over.", "Ctrl+Alt+A, ".repeat(8)));
        let low = Notice::new('m', RED, "Charge your mouse: Viper V3 Pro").value("8%", Some(8));
        for style in 1..STYLES.len() as u32 {
            for n in [&long, &low, &sample()] {
                for scale in [1.0, 1.5, 2.0] {
                    let max = (1440.0 * scale) as i32;
                    let l = layout(style, n, scale, max, &mut blocks);
                    assert!(l.w <= max && l.h <= (400.0 * scale) as i32, "{style} {}x{}", l.w, l.h);
                    for p in &l.pieces {
                        let (x, y, w, h) = match p {
                            Piece::Fill { r, .. } => (r.x, r.y, r.w, r.h),
                            Piece::Text { x, y, mask, .. } => (*x, *y, mask.w, mask.line_h),
                            Piece::Ring { .. } => continue,
                        };
                        assert!(x >= 0 && y >= 0 && x + w <= l.w && y + h <= l.h, "style {style} scale {scale}: {x},{y} {w}x{h} in {}x{}", l.w, l.h);
                    }
                }
            }
        }
    }

    #[test]
    fn the_picture_is_premultiplied_and_clear_at_its_edges() {
        let screen = vec![0xFFFFFF; 200 * 40];
        let b = Backdrop::new(200, 40, &screen).unwrap();
        for style in 1..STYLES.len() as u32 {
            let l = layout(style, &sample(), 1.0, 1440, &mut blocks);
            let p = paint(&l, Some((&b, 0, 0)));
            assert_eq!((p.w, p.h), (l.w + 48, l.h + 48));
            for px in &p.px {
                let a = px >> 24;
                assert!((px >> 16 & 255) <= a && (px >> 8 & 255) <= a && (px & 255) <= a, "{px:08x}");
            }
            assert_eq!(p.px[0], 0, "corner");
            assert!((0..p.w as usize).all(|x| p.px[x] >> 24 < 8), "the shadow doesn't end in a hard line");
            // Solid under the middle of the panel.
            assert_eq!(p.px[(p.h / 2 * p.w + p.w / 2) as usize] >> 24, 255);
        }
    }

    fn contrast_with_white(g: [f32; 3]) -> f32 {
        let lum = |c: f32| {
            let c = c / 255.0;
            if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        1.05 / (0.2126 * lum(g[0]) + 0.7152 * lum(g[1]) + 0.0722 * lum(g[2]) + 0.05)
    }

    #[test]
    fn white_text_stays_readable_over_any_colour() {
        for i in 0..125 {
            let c = [i % 5, i / 5 % 5, i / 25].map(|v| v as f32 * 63.75);
            let r = contrast_with_white(glass(c));
            assert!(r >= 4.5, "contrast {r} over {c:?}");
        }
    }

    #[test]
    fn glass_stands_out_over_a_dark_window() {
        let g = glass([32.0; 3]);
        assert!(g[0] >= 32.0 + 18.0, "{g:?}");
    }

    #[test]
    fn a_black_capture_is_no_backdrop() {
        assert!(Backdrop::new(4, 4, &[0xFF000000; 16]).is_none());
        assert!(Backdrop::new(4, 4, &[0; 3]).is_none());
    }

    #[test]
    fn a_wallpaper_washes_into_soft_colour() {
        // Red on the left half, blue on the right, in a picture smaller than the cells.
        let px: Vec<u8> = (0..20 * 10).flat_map(|i| if i % 20 < 10 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect();
        let (w, h, out) = wash(Some((20, 10, px)), 0x0078D4, true);
        assert_eq!(out.len(), (w * h * 3) as usize);
        let at = |x: u32| &out[((h / 2 * w + x) * 3) as usize..][..3];
        assert!(at(0)[0] > at(0)[2] + 40 && at(w - 1)[2] > at(w - 1)[0] + 40, "{:?} {:?}", at(0), at(w - 1));
    }

    #[test]
    fn settings_glass_has_colour_and_reads_whatever_the_wallpaper() {
        let flat = |r, g, b| Some((8, 8, [r, g, b, 255].repeat(64)));
        for pic in [None, flat(0, 0, 0), flat(12, 12, 14), flat(255, 255, 255), flat(255, 230, 0), Some((8, 8, vec![0; 3]))] {
            for accent in [0x0078D4, 0x4F5480, 0x000000, 0xFFB900] {
                for dark in [true, false] {
                    let (_, _, out) = wash(pic.clone(), accent, dark);
                    let mut colour = 0;
                    for p in out.chunks_exact(3) {
                        colour = colour.max(p.iter().max().unwrap() - p.iter().min().unwrap());
                        let r = contrast_with_white([p[0] as f32, p[1] as f32, p[2] as f32]);
                        assert!(if dark { r >= 6.0 } else { 21.0 / r >= 9.0 }, "{p:?} {r} dark {dark}");
                    }
                    assert!(colour >= 12, "{colour} {:?} {accent:x} {dark}", pic.as_ref().map(|p| &p.2[..3]));
                }
            }
        }
    }

    #[test]
    fn the_ring_covers_its_share() {
        let at = |deg: f32, share: f32| {
            let t = deg.to_radians();
            arc(48.0 * t.sin(), -48.0 * t.cos(), 48.0, 6.0, share)
        };
        assert_eq!(at(90.0, 0.5), 1.0);
        assert_eq!(at(270.0, 0.5), 0.0);
        assert_eq!(at(270.0, 1.0), 1.0);
        assert_eq!(at(180.0, 0.0), 0.0);
    }
}
