//! On-screen notices in the looks picked in Settings: what a notice says (`Notice`), where its
//! parts go (`layout`) and its pixels (`paint`). All plain arithmetic: the app supplies the text
//! as coverage masks and shows the result.
//!
//! The glass is real (owner, 2026-12-24: not a picture of the screen): the app lays a pane that
//! Windows keeps blurring live right under the notice, and what is painted here is see-through.
//! How much shows is set so the text reads whatever comes to lie behind it.

use crate::glass::{self, mix, rgb, Look, Material, Rgb, Shape, Spot};

/// The looks, as stored in settings.ini (owner, 2026-12-22: all of them, picked in Settings).
/// "classic" is the app's own look (owner, 2026-12-24, in place of the flat pill it once was): a
/// pane of the Settings window's glass, light or dark with the rest of the app.
pub const STYLES: [&str; 5] = ["classic", "clear", "fill", "ring", "capsule"];

pub const BLUE: u32 = 0x60CDFF;
pub const RED: u32 = 0xFF6B6B;
pub const AMBER: u32 = 0xFFC95C;
pub const GREEN: u32 = 0x6CCB5F;
/// A prayer's: the gold of its card.
pub const GOLD: u32 = 0xE2BD55;

/// Segoe Fluent Icons.
pub mod glyph {
    pub const INFO: char = '\u{E946}';
    pub const WARNING: char = '\u{E7BA}';
    pub const SPEAKER: char = '\u{E767}';
    pub const SPEAKER_OFF: char = '\u{E74F}';
    pub const MIC: char = '\u{E720}';
    pub const MIC_OFF: char = '\u{EC54}';
    pub const BRIGHTNESS: char = '\u{E706}';
    pub const UPDATE: char = '\u{E895}';
    pub const FOCUS: char = '\u{E916}';
    pub const BREAK: char = '\u{EC32}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const DONE: char = '\u{E73E}';
    pub const CLOSE: char = '\u{E711}';
    /// Not in the font: `mosque` draws it.
    pub const MOSQUE: char = '\0';
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Notice {
    pub glyph: char,
    /// The colour of the event, 0xRRGGBB.
    pub tint: u32,
    pub title: String,
    pub sub: String,
    /// A number to show large ("60%").
    pub value: String,
    /// The level it stands for, 0..=100.
    pub level: Option<u8>,
    /// What can be pressed on it, the likely one first. With any, there is a cross to close it
    /// too, and `Laid::button_at` counts that one last.
    pub actions: Vec<String>,
}

impl Notice {
    /// A notice from one line of text. "Sonar → Nova 7" names the new thing first and what
    /// changed under it; "OBS: no answer" and "It stopped. Try this" split into two lines.
    pub fn new(glyph: char, tint: u32, text: &str) -> Notice {
        let (title, sub) = split(text);
        Notice { glyph, tint, title, sub, value: String::new(), level: None, actions: Vec::new() }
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

    /// The small line under the title.
    pub fn detail(mut self, sub: &str) -> Notice {
        self.sub = sub.to_string();
        self
    }

    pub fn actions(mut self, labels: &[&str]) -> Notice {
        self.actions = labels.iter().map(|l| l.to_string()).collect();
        self
    }

    /// Arabic text, or an Arabic interface: the notice is laid out from the right.
    pub fn rtl(&self) -> bool {
        crate::lang::arabic() || is_rtl(&self.title)
    }
}

/// The text starts in Arabic.
pub fn is_rtl(text: &str) -> bool {
    text.starts_with(crate::lang::RLM) || text.chars().find(|c| c.is_alphabetic()).is_some_and(is_arabic)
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

/// A mosque with a crescent on its dome and a minaret on each side, `size` pixels square: how
/// much of each pixel it covers.
pub fn mosque(size: i32) -> Mask {
    const N: i32 = 6;
    let at = |p: i32, i: i32| ((p * N + i) as f32 + 0.5) / (size * N) as f32;
    let hits = |x: i32, y: i32| (0..N * N).filter(|i| in_mosque(at(x, i % N), at(y, i / N))).count() as i32;
    let a = (0..size * size).map(|p| (hits(p % size, p / size) * 255 / (N * N)) as u8).collect();
    Mask { w: size, h: size, line_h: size, a }
}

/// Is (u, v) inside the mosque? Both 0 to 1, from the top left.
fn in_mosque(u: f32, v: f32) -> bool {
    let circle = |x: f32, y: f32, r: f32| (u - x).powi(2) + (v - y).powi(2) <= r * r;
    // From the middle, and from the nearer minaret's middle.
    let (d, m) = ((u - 0.5).abs(), (u - 0.105).abs().min((u - 0.895).abs()));
    let within = |from: f32, to: f32| v >= from && v < to;
    // Narrowing to a point `h` above `v0`, rounded like a dome.
    let arch = |v0: f32, h: f32| (1.0 - ((v0 - v) / h).clamp(0.0, 1.0).powf(1.7)).powf(0.8);
    let crescent = circle(0.5, 0.10, 0.062) && !circle(0.528, 0.082, 0.052);
    let dome = within(0.235, 0.50) && d < 0.23 * arch(0.50, 0.265) || within(0.50, 0.585) && d < 0.23 - 0.19 * (v - 0.50);
    let door = within(0.69, 0.93) && d < 0.072 * arch(0.775, 0.085);
    let hall = within(0.585, 0.635) && d < 0.255 || within(0.635, 0.93) && d < 0.29 || within(0.80, 0.93) && d < 0.44;
    let minaret = within(0.27, 0.39) && m < 0.052 * (v - 0.27) / 0.12
        || within(0.39, 0.93) && m < 0.045
        || within(0.43, 0.468) && m < 0.073
        || within(0.60, 0.63) && m < 0.062
        || m * m + (v - 0.255).powi(2) <= 0.0185 * 0.0185;
    crescent || within(0.16, 0.26) && d < 0.013 || dome || hall && !door || minaret || within(0.93, 0.975) && d < 0.47
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

enum Piece {
    Fill { r: Rect, radius: f32, color: u32, alpha: f32 },
    /// The event's colour filling the pane like a liquid, up to a share of its width.
    Liquid { level: f32, alpha: f32, flip: bool },
    Ring { cx: f32, cy: f32, radius: f32, width: f32, share: f32, color: u32, alpha: f32 },
    Text { x: i32, y: i32, mask: Mask, color: u32, alpha: f32 },
    /// Something to press, brighter under the mouse. Its label is a Text of its own.
    Button { r: Rect, kind: Kind },
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Main,
    Other,
    Close,
}

pub struct Laid {
    pub w: i32,
    pub h: i32,
    pub radius: f32,
    pub glass: bool,
    scale: f32,
    /// The event's colour and where its light sits in the pane: x, y, reach.
    tint: u32,
    lamp: (f32, f32, f32),
    pieces: Vec<Piece>,
    /// The button under the mouse.
    pub hover: Option<usize>,
    /// The glass is the light kind, with dark text.
    pub light: bool,
    /// There is no live glass under it (transparency effects are off): nearly solid then.
    pub solid: bool,
    /// How see-through the glass is, and the colour picked for it.
    pub clear: glass::Clear,
    pub glass_tint: Option<Rgb>,
}

impl Laid {
    fn buttons(&self) -> impl Iterator<Item = Rect> + '_ {
        self.pieces.iter().filter_map(|p| if let Piece::Button { r, .. } = p { Some(*r) } else { None })
    }

    /// The button at a point of the panel: an index into the notice's actions, and one past them
    /// for the cross. A little room around each counts too.
    pub fn button_at(&self, x: i32, y: i32) -> Option<usize> {
        let near = (4.0 * self.scale) as i32;
        self.buttons().position(|r| x >= r.x - near && x < r.x + r.w + near && y >= r.y - near && y < r.y + r.h + near)
    }
}

/// The space around the panel for its shadow, at 100% scaling.
const MARGIN: f32 = 40.0;

pub fn margin(scale: f32) -> i32 {
    (MARGIN * scale).round() as i32
}

/// The glass's own colour, dark and light, and how much of it lies over what shows through. Even
/// white behind dark glass, or black behind light, leaves the text a contrast of 4.5 to 1.
const VEIL: [(u32, f32); 2] = [(0x111217, 0.70), (0xF7F8FB, 0.70)];
/// The least of it, dark and light, at the clear end of the slider in Settings.
const THIN: [f32; 2] = [0.665, 0.60];

/// How strong the light of the event's colour is around the icon.
const LAMP: f32 = 0.24;

const WHITE: u32 = 0xFFFFFF;
/// The opposite of the text's own colour: what stands on a button filled with it.
const PAPER: u32 = 0x000001;
const DIM: f32 = 0.70;

/// Places a notice's parts. `style` is an index into STYLES; `max_w` the widest panel.
pub fn layout(style: u32, n: &Notice, scale: f32, max_w: i32, text: &mut TextFn) -> Laid {
    let mut l = match style {
        3 => ring(n, scale, text),
        _ => bar(style, n, scale, max_w, text),
    };
    if n.rtl() && style != 3 {
        for p in &mut l.pieces {
            match p {
                Piece::Fill { r, .. } | Piece::Button { r, .. } => r.x = l.w - r.x - r.w,
                Piece::Liquid { flip, .. } => *flip = true,
                Piece::Ring { cx, .. } => *cx = l.w as f32 - *cx,
                Piece::Text { x, mask, .. } => *x = l.w - *x - mask.w,
            }
        }
        l.lamp.0 = l.w as f32 - l.lamp.0;
    }
    l
}

/// The buttons in a row from `x`, their middles at `mid`, the cross last. Returns where they end.
fn button_row(p: &mut Vec<Piece>, labels: Vec<Mask>, cross: Mask, x: i32, mid: i32, scale: f32) -> i32 {
    let s = |v: f32| (v * scale).round() as i32;
    let mut x = x;
    let h = s(BUTTON);
    for (i, m) in labels.into_iter().enumerate() {
        let r = Rect { x, y: mid - h / 2, w: m.w + s(PRESS_PAD) * 2, h };
        p.push(Piece::Button { r, kind: if i == 0 { Kind::Main } else { Kind::Other } });
        x += r.w + s(8.0);
        p.push(Piece::Text { x: r.x + s(PRESS_PAD), y: mid - m.line_h / 2, mask: m, color: if i == 0 { PAPER } else { WHITE }, alpha: 1.0 });
    }
    let r = Rect { x, y: mid - s(CROSS) / 2, w: s(CROSS), h: s(CROSS) };
    p.push(Piece::Button { r, kind: Kind::Close });
    p.push(Piece::Text { x: x + (r.w - cross.w) / 2, y: mid - cross.line_h / 2, mask: cross, color: WHITE, alpha: 0.75 });
    x + r.w
}

const BUTTON: f32 = 40.0;
const PRESS_PAD: f32 = 18.0;
const CROSS: f32 = 32.0;

fn bar(style: u32, n: &Notice, scale: f32, max_w: i32, text: &mut TextFn) -> Laid {
    let s = |v: f32| (v * scale).round() as i32;
    let (own, clear, fill, capsule) = (style == 0, style == 1, style == 2, style == 4);
    let h = s(if own { 112.0 } else if capsule { 88.0 } else { 104.0 });
    let low = n.level.is_some_and(|l| l <= 10);
    // Where the text starts and ends, and the sizes of title, line under it, and value.
    let icon_box = s(if capsule || own { 64.0 } else { 44.0 });
    let left = s(if capsule {
        12.0
    } else if fill && low {
        // A nearly empty level stays clear of the icon.
        52.0
    } else if own {
        24.0
    } else {
        28.0
    });
    let text_x = left + icon_box + s(if capsule { 18.0 } else { 24.0 });
    let right = s(if capsule { 36.0 } else { 32.0 });
    let (mut title_px, sub_px, value_px) = if capsule { (26.0, 16.0, 30.0) } else if own { (36.0, 19.0, 36.0) } else if fill { (30.0, 17.0, 38.0) } else { (30.0, 17.0, 30.0) };

    if !n.actions.is_empty() {
        title_px = if own { 28.0 } else { 25.0 };
    }
    let value = (!n.value.is_empty()).then(|| text(if clear || own { Face::Semibold } else { Face::Bold }, s(value_px), &n.value, max_w / 2, 1));
    let labels: Vec<Mask> = n.actions.iter().map(|a| text(Face::Semibold, s(16.0), a, s(220.0), 1)).collect();
    let buttons_w = if labels.is_empty() { 0 } else { labels.iter().map(|m| m.w + s(PRESS_PAD) * 2 + s(8.0)).sum::<i32>() + s(CROSS) + s(28.0) };
    // The cross ends nearer the edge than a text would.
    let right = if labels.is_empty() { right } else { s(18.0) };
    let value_w = value.as_ref().map_or(0, |v| v.w + s(26.0)) + buttons_w;
    let room = (max_w - text_x - right - value_w).max(s(120.0));
    let mut title = text(Face::Semibold, s(title_px), &n.title, room, 1);
    // Long text goes on two lines in a smaller font.
    if title.w > s(560.0).min(room - 1) {
        title = text(Face::Semibold, s(title_px * 0.74), &n.title, s(560.0).min(room), 2);
    }
    let sub = (!n.sub.is_empty()).then(|| text(Face::Regular, s(sub_px), &n.sub, room, 1));
    let text_w = title.w.max(sub.as_ref().map_or(0, |m| m.w));
    let w = (text_x + text_w + value_w + right).clamp(s(if capsule { 300.0 } else if fill { 380.0 } else { 330.0 }), max_w.max(s(380.0)));

    let mut p = Vec::new();
    if fill {
        p.push(Piece::Liquid { level: n.level.map_or(1.0, |l| l as f32 / 100.0), alpha: if low { 0.90 } else { 0.62 }, flip: false });
    }
    let icon = text(Face::Icon, s(if capsule { 34.0 } else { 40.0 }), &n.glyph.to_string(), icon_box * 2, 1);
    if capsule {
        let r = Rect { x: left, y: (h - icon_box) / 2, w: icon_box, h: icon_box };
        p.push(Piece::Fill { r, radius: icon_box as f32 / 2.0, color: n.tint, alpha: 1.0 });
    }
    if own {
        // Like a picked button in Settings: the colour, with the icon cut out of it.
        let r = Rect { x: left, y: (h - icon_box) / 2, w: icon_box, h: icon_box };
        p.push(Piece::Fill { r, radius: 18.0 * scale, color: n.tint, alpha: 1.0 });
    }
    p.push(Piece::Text { x: left + (icon_box - icon.w) / 2, y: (h - icon.line_h) / 2, mask: icon, color: if capsule { 0x14161A } else if own { PAPER } else { WHITE }, alpha: 1.0 });

    if !labels.is_empty() {
        let cross = text(Face::Icon, s(13.0), &glyph::CLOSE.to_string(), s(CROSS), 1);
        button_row(&mut p, labels, cross, w - right - buttons_w + s(28.0), h / 2, scale);
    }
    // The level is a thin line under the text.
    let line = if (clear || own) && n.level.is_some() { s(4.0) + s(7.0) } else { 0 };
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
        p.push(Piece::Fill { r, radius: t as f32 / 2.0, color: WHITE, alpha: 0.2 });
        p.push(Piece::Fill { r: Rect { w: (r.w * l as i32 / 100).max(t), ..r }, radius: t as f32 / 2.0, color: if low { RED } else if own { n.tint } else { WHITE }, alpha: 1.0 });
    }
    Laid { w, h, radius: if capsule { h as f32 / 2.0 } else if own { 28.0 * scale } else { 34.0 * scale }, glass: !capsule, scale, tint: n.tint, lamp: (left as f32 + icon_box as f32 / 2.0, h as f32 / 2.0, h as f32 * 1.05), pieces: p, hover: None, light: false, solid: false, clear: Default::default(), glass_tint: None }
}

fn ring(n: &Notice, scale: f32, text: &mut TextFn) -> Laid {
    let s = |v: f32| (v * scale).round() as i32;
    let w = s(212.0);
    let room = w - s(28.0);
    let title = text(Face::Semibold, s(17.0), &n.title, room, 3);
    let sub = (!n.sub.is_empty()).then(|| text(Face::Regular, s(14.0), &n.sub, room, 3));
    let block = title.line_h + sub.as_ref().map_or(0, |m| m.line_h);
    // The buttons stand under the text, one to a line.
    let labels: Vec<Mask> = n.actions.iter().map(|a| text(Face::Semibold, s(15.0), a, room - s(16.0), 1)).collect();
    let line = s(BUTTON - 4.0) + s(8.0);
    let foot = s(16.0) + if labels.is_empty() { 0 } else { s(8.0) + line * labels.len() as i32 - s(8.0) };
    // A square for short text; it grows down for a long one.
    let text_top = s(138.0);
    let h = (text_top + block + foot).max(w);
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
    let top = text_top + (h - foot - text_top - block) / 2;
    let sub_y = top + title.line_h;
    p.push(Piece::Text { x: (w - title.w) / 2, y: top, mask: title, color: WHITE, alpha: 1.0 });
    if let Some(m) = sub {
        p.push(Piece::Text { x: (w - m.w) / 2, y: sub_y, mask: m, color: WHITE, alpha: DIM });
    }
    if !labels.is_empty() {
        let first = h - s(16.0) + s(8.0) - line * labels.len() as i32;
        for (i, m) in labels.into_iter().enumerate() {
            let r = Rect { x: s(14.0), y: first + line * i as i32, w: room, h: line - s(8.0) };
            p.push(Piece::Button { r, kind: if i == 0 { Kind::Main } else { Kind::Other } });
            p.push(Piece::Text { x: (w - m.w) / 2, y: r.y + (r.h - m.line_h) / 2, mask: m, color: if i == 0 { PAPER } else { WHITE }, alpha: 1.0 });
        }
        let cross = text(Face::Icon, s(13.0), &glyph::CLOSE.to_string(), s(CROSS), 1);
        let r = Rect { x: w - s(CROSS) - s(14.0), y: s(14.0), w: s(CROSS), h: s(CROSS) };
        p.push(Piece::Button { r, kind: Kind::Close });
        p.push(Piece::Text { x: r.x + (r.w - cross.w) / 2, y: r.y + (r.h - cross.line_h) / 2, mask: cross, color: WHITE, alpha: 0.75 });
    }
    Laid { w, h, radius: 40.0 * scale, glass: true, scale, tint: n.tint, lamp: (cx, cy, w as f32 * 0.55), pieces: p, hover: None, light: false, solid: false, clear: Default::default(), glass_tint: None }
}

/// The finished picture: premultiplied 0xAARRGGBB, the panel plus `margin` on every side.
pub struct Picture {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

/// Paints a notice, see-through where its glass is.
pub fn paint(l: &Laid) -> Picture {
    let m = margin(l.scale);
    let (w, h) = (l.w + 2 * m, l.h + 2 * m);
    let light = l.glass && l.light;
    let n = Material::notice(!light, l.scale);
    // The Settings window's glass, with a notice's shadow.
    let mat = Material { shadow: n.shadow, shadow_size: n.shadow_size, shadow_y: n.shadow_y, ..Material::panel(&Look { dark: !light, solid: l.solid, scale: l.scale, clear: l.clear, tint: l.glass_tint }) };
    let (body, veil) = if l.glass { VEIL[light as usize] } else { (0x1B1C20, 1.0) };
    let thin = THIN[light as usize];
    // A picked colour lies a little lighter and thicker on dark glass, or it would look black.
    let (body, veil, thin) = match l.glass_tint {
        Some(c) if l.glass && light => (glass::dyed(0.90, c), veil, thin),
        Some(c) if l.glass => (glass::dyed(0.125, c), veil + 0.07, thin + 0.07),
        _ => (rgb(body), veil, thin),
    };
    let veil = if l.solid { veil.max(0.97) } else if l.glass { veil + (1.0 - veil) * l.clear.less() + (thin - veil) * l.clear.more() } else { veil };
    let (ox, oy) = (m as f32, m as f32);
    let shape = Shape::new(ox, oy, l.w as f32, l.h as f32, l.radius);
    let half = shape.hw.min(shape.hh);
    let ink = if light { rgb(0x0B0D12) } else { [1.0; 3] };
    let paint_of = |c: u32| match c {
        WHITE => ink,
        PAPER => if light { [1.0; 3] } else { rgb(0x0B0D12) },
        c if light && l.glass => deep(rgb(c), 0.62),
        c => rgb(c),
    };
    let tint = rgb(l.tint);
    // On light glass a colour lies thin under the dark text, on dark glass deep under the white.
    let dye = if light { mix(tint, [1.0; 3], 0.18) } else { deep(tint, 0.50) };
    // Precompute piece colours, bounding boxes and invariants once before the pixel loop.
    struct PreFill {
        r: Rect,
        radius: f32,
        color: Rgb,
        alpha: f32,
        bx0: f32,
        bx1: f32,
        by0: f32,
        by1: f32,
    }
    struct PreRing {
        cx: f32,
        cy: f32,
        radius: f32,
        width: f32,
        share: f32,
        color: Rgb,
        alpha: f32,
        r_min_sq: f32,
        r_max_sq: f32,
    }
    enum PrePiece {
        Fill(PreFill),
        Liquid { level: f32, alpha: f32, flip: bool },
        Ring(PreRing),
    }
    struct PreButton {
        r: Rect,
        radius: f32,
        alpha: f32,
        bx0: f32,
        bx1: f32,
        by0: f32,
        by1: f32,
    }
    let mut pre_pieces: Vec<PrePiece> = Vec::with_capacity(l.pieces.len());
    let mut buttons: Vec<PreButton> = Vec::new();
    let mut btn_idx = 0usize;
    for p in &l.pieces {
        match p {
            Piece::Fill { r, radius, color, alpha } => {
                pre_pieces.push(PrePiece::Fill(PreFill {
                    r: *r,
                    radius: *radius,
                    color: paint_of(*color),
                    alpha: *alpha,
                    bx0: r.x as f32 - 1.0,
                    bx1: (r.x + r.w) as f32 + 1.0,
                    by0: r.y as f32 - 1.0,
                    by1: (r.y + r.h) as f32 + 1.0,
                }));
            }
            Piece::Liquid { level, alpha, flip } => {
                pre_pieces.push(PrePiece::Liquid { level: *level, alpha: *alpha, flip: *flip });
            }
            Piece::Ring { cx, cy, radius, width, share, color, alpha } => {
                let reach = width / 2.0 + 0.5;
                let r_min = (radius - reach).max(0.0);
                let r_max = radius + reach;
                pre_pieces.push(PrePiece::Ring(PreRing {
                    cx: *cx,
                    cy: *cy,
                    radius: *radius,
                    width: *width,
                    share: *share,
                    color: paint_of(*color),
                    alpha: *alpha,
                    r_min_sq: r_min * r_min,
                    r_max_sq: r_max * r_max,
                }));
            }
            Piece::Button { r, kind } => {
                let over = l.hover == Some(btn_idx);
                btn_idx += 1;
                let alpha = match kind {
                    Kind::Main => if over { 1.0 } else { 0.90 },
                    Kind::Other => if over { 0.30 } else { 0.18 },
                    Kind::Close => if over { 0.20 } else { 0.0 },
                };
                if alpha > 0.0 {
                    buttons.push(PreButton {
                        r: *r,
                        radius: r.h as f32 / 2.0,
                        alpha,
                        bx0: r.x as f32 - 1.0,
                        bx1: (r.x + r.w) as f32 + 1.0,
                        by0: r.y as f32 - 1.0,
                        by1: (r.y + r.h) as f32 + 1.0,
                    });
                }
            }
            Piece::Text { .. } => {}
        }
    }
    let lamp_light = mix(tint, [1.0; 3], 0.25);
    let lamp_dark = deep(tint, 0.85);
    let liq_hi = mix(tint, [1.0; 3], 0.55);
    let base0 = mix([0.0; 3], body, veil);
    let base1 = mix([1.0; 3], body, veil);
    let fade_lim = m as f32 * 0.6;
    let lw_f = l.w as f32;
    let lh_f = l.h as f32;
    let two_pass = veil < 1.0;

    let mut out = vec![0u32; (w * h) as usize];
    let paint_row = |y: i32, row_out: &mut [u32]| {
        let gy = y as f32 + 0.5;
        let edge_y = gy.min(h as f32 - gy);
        let py = gy - oy;
        let in_y = (gy - shape.cy).abs() < shape.hh + 1.0;
        for x in 0..w {
            let gx = x as f32 + 0.5;
            if !in_y || (gx - shape.cx).abs() >= shape.hw + 1.0 {
                let edge = gx.min(w as f32 - gx).min(edge_y);
                let shadow = mat.shade_at(&shape, gx, gy) * glass::smooth(0.0, fade_lim, edge);
                row_out[x as usize] = ((shadow * 255.0).round() as u32) << 24;
                continue;
            }
            let f = shape.field(gx, gy);
            let cover = glass::cover(f.0);
            // The shadow ends inside the margin.
            let shadow = if cover < 1.0 {
                let edge = gx.min(w as f32 - gx).min(edge_y);
                mat.shade_at_near(&shape, gx, gy, f.0) * glass::smooth(0.0, fade_lim, edge) * (1.0 - cover)
            } else {
                0.0
            };
            if cover <= 0.0 {
                row_out[x as usize] = ((shadow * 255.0).round() as u32) << 24;
                continue;
            }
            let px = gx - ox;
            let (mut c0, mut c1) = (base0, base1);
            if l.glass {
                // Compute lamp distance & exponential ONCE per pixel, shared by both endpoints.
                let r = (px - l.lamp.0).hypot((py - l.lamp.1) * 1.15) / l.lamp.2;
                let a = (-r * r * 1.7).exp() * LAMP;
                if light {
                    c0 = mix(c0, lamp_light, a);
                    if two_pass {
                        c1 = mix(c1, lamp_light, a);
                    }
                } else {
                    c0 = [c0[0] + lamp_dark[0] * a * (1.0 - c0[0]), c0[1] + lamp_dark[1] * a * (1.0 - c0[1]), c0[2] + lamp_dark[2] * a * (1.0 - c0[2])];
                    if two_pass {
                        c1 = [c1[0] + lamp_dark[0] * a * (1.0 - c1[0]), c1[1] + lamp_dark[1] * a * (1.0 - c1[1]), c1[2] + lamp_dark[2] * a * (1.0 - c1[2])];
                    }
                }
            }
            for p in &pre_pieces {
                match p {
                    PrePiece::Fill(pf) => {
                        if px >= pf.bx0 && px <= pf.bx1 && py >= pf.by0 && py <= pf.by1 {
                            let a = (0.5 - distance(px - pf.r.x as f32, py - pf.r.y as f32, pf.r.w as f32, pf.r.h as f32, pf.radius)).clamp(0.0, 1.0);
                            if a > 0.0 {
                                let t = a * pf.alpha;
                                c0 = mix(c0, pf.color, t);
                                if two_pass {
                                    c1 = mix(c1, pf.color, t);
                                }
                            }
                        }
                    }
                    PrePiece::Liquid { level, alpha, flip } => {
                        let lx = if *flip { lw_f - px } else { px };
                        let v = py / lh_f * 2.0 - 1.0;
                        let end = level * lw_f - 9.0 * l.scale * (1.0 - v * v).max(0.0).sqrt() + 5.0 * l.scale;
                        let full = *level >= 1.0;
                        let into = if full { 1e3 } else { end - lx };
                        let la = if full { alpha * (1.0 - 0.62 * glass::smooth(0.15, 1.05, lx / lw_f)) } else { *alpha };
                        let fill_t = la * (into / l.scale + 0.5).clamp(0.0, 1.0);
                        let (hi_t, glow_t) = if !full {
                            let t = into / l.scale;
                            (0.80 * (-(t - 0.9).powi(2) / 1.1).exp(), if t > 0.0 { 0.34 * (-t / 16.0).exp() } else { 0.0 })
                        } else {
                            (0.0, 0.0)
                        };
                        let lum0 = glass::luma(c0);
                        let toned0 = dye.map(|d| (d * (0.80 + 0.55 * lum0) + 0.05 * lum0).min(1.0));
                        c0 = mix(c0, toned0, fill_t);
                        if !full {
                            c0 = mix(c0, liq_hi, hi_t);
                            if glow_t > 0.0 {
                                c0 = mix(c0, tint, glow_t);
                            }
                        }
                        if two_pass {
                            let lum1 = glass::luma(c1);
                            let toned1 = dye.map(|d| (d * (0.80 + 0.55 * lum1) + 0.05 * lum1).min(1.0));
                            c1 = mix(c1, toned1, fill_t);
                            if !full {
                                c1 = mix(c1, liq_hi, hi_t);
                                if glow_t > 0.0 {
                                    c1 = mix(c1, tint, glow_t);
                                }
                            }
                        }
                    }
                    PrePiece::Ring(pr) => {
                        let (dx, dy) = (px - pr.cx, py - pr.cy);
                        let dsq = dx * dx + dy * dy;
                        if dsq >= pr.r_min_sq && dsq <= pr.r_max_sq {
                            let t = pr.alpha * arc(dx, dy, pr.radius, pr.width, pr.share);
                            if t > 0.0 {
                                c0 = mix(c0, pr.color, t);
                                if two_pass {
                                    c1 = mix(c1, pr.color, t);
                                }
                            }
                        }
                    }
                }
            }
            for b in &buttons {
                if px >= b.bx0 && px <= b.bx1 && py >= b.by0 && py <= b.by1 {
                    let a = (0.5 - distance(px - b.r.x as f32, py - b.r.y as f32, b.r.w as f32, b.r.h as f32, b.radius)).clamp(0.0, 1.0);
                    if a > 0.0 {
                        let t = a * b.alpha;
                        c0 = mix(c0, ink, t);
                        if two_pass {
                            c1 = mix(c1, ink, t);
                        }
                    }
                }
            }
            let (c, solid) = if l.glass {
                if two_pass {
                    let (r0, r1) = mat.light_pair(c0, c1, Spot::new(&shape, gx, gy, f), half);
                    (r0, 1.0 - ((r1[0] - r0[0] + r1[1] - r0[1] + r1[2] - r0[2]) / 3.0).clamp(0.0, 1.0))
                } else {
                    (mat.light(c0, Spot::new(&shape, gx, gy, f), half), 1.0)
                }
            } else {
                let rim_t = 0.11 * (1.0 + f.0 + l.scale.max(1.0) - 0.5).clamp(0.0, 1.0);
                let r0 = mix(c0, [1.0; 3], rim_t);
                if two_pass {
                    let r1 = mix(c1, [1.0; 3], rim_t);
                    (r0, 1.0 - ((r1[0] - r0[0] + r1[1] - r0[1] + r1[2] - r0[2]) / 3.0).clamp(0.0, 1.0))
                } else {
                    (r0, 1.0)
                }
            };
            let n = glass::grain(x, y);
            let a = ((solid * cover + shadow) * 255.0).round().min(255.0) as u32;
            let ch = |v: f32| (((v * 255.0 + n).clamp(0.0, 255.0) * cover).round() as u32).min(a);
            row_out[x as usize] = a << 24 | ch(c[0]) << 16 | ch(c[1]) << 8 | ch(c[2]);
        }
    };

    let threads = if (w as usize) * (h as usize) > 40_000 {
        std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).clamp(1, 6))
    } else {
        1
    };
    let wu = w as usize;
    if threads <= 1 {
        for (y, row_out) in out.chunks_mut(wu).enumerate() {
            paint_row(y as i32, row_out);
        }
    } else {
        const STRIP: usize = 8;
        let strips = std::sync::Mutex::new(out.chunks_mut(wu * STRIP).enumerate());
        std::thread::scope(|t| {
            for _ in 0..threads {
                t.spawn(|| loop {
                    let next = strips.lock().unwrap().next();
                    let Some((k, rows)) = next else { break };
                    for (i, r) in rows.chunks_mut(wu).enumerate() {
                        paint_row((k * STRIP + i) as i32, r);
                    }
                });
            }
        });
    }
    for p in &l.pieces {
        let Piece::Text { x, y, mask, color, alpha } = p else { continue };
        let color = paint_of(*color);
        // The quieter lines get stronger as the glass gets clearer.
        let alpha = if l.glass && !l.solid { alpha + (1.0 - alpha) * 0.75 * l.clear.more() } else { *alpha };
        for my in 0..mask.h {
            for mx in 0..mask.w {
                let (ox, oy) = (x + mx + m, y + my + m);
                let a = mask.a[(my * mask.w + mx) as usize] as f32 / 255.0 * alpha;
                if a > 0.0 && ox >= m && oy >= m && ox < m + l.w && oy < m + l.h {
                    let i = (oy * w + ox) as usize;
                    let under = out[i];
                    let ch = |k: usize| {
                        let sh = 16 - 8 * k;
                        let u = (under >> sh & 255) as f32;
                        ((u + (color[k] * 255.0 - u) * a).round() as u32) << sh
                    };
                    let u = (under >> 24) as f32;
                    out[i] = ((u + (255.0 - u) * a).round() as u32) << 24 | ch(0) | ch(1) | ch(2);
                }
            }
        }
    }
    Picture { w, h, px: out }
}

/// A darker shade of the same colour.
fn deep(c: glass::Rgb, k: f32) -> glass::Rgb {
    c.map(|v| v * k)
}

/// Distance to a rounded box at 0,0 of size w x h (negative inside).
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

    fn asks() -> Notice {
        Notice::new(glyph::BREAK, GREEN, "اكتملت جولة التركيز: بدأت استراحة 5 دقائق").actions(&["5 دقائق زيادة", "تخطي الاستراحة"])
    }

    #[test]
    fn buttons_are_where_they_look_and_the_cross_is_last() {
        for style in 0..STYLES.len() as u32 {
            for n in [asks(), Notice::new(glyph::FOCUS, RED, "Break is over").actions(&["Start focus"])] {
                let l = layout(style, &n, 1.5, 2160, &mut blocks);
                let r: Vec<Rect> = l.buttons().collect();
                assert_eq!(r.len(), n.actions.len() + 1);
                for (i, r) in r.iter().enumerate() {
                    assert_eq!(l.button_at(r.x + r.w / 2, r.y + r.h / 2), Some(i), "style {style}");
                }
                for (a, b) in r.iter().zip(&r[1..]) {
                    assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "style {style}: apart");
                }
                assert_eq!(l.button_at(l.w / 2, 2), None);
            }
        }
        let l = layout(1, &sample(), 1.0, 1440, &mut blocks);
        assert_eq!(l.buttons().count(), 0);
    }

    #[test]
    fn a_button_answers_the_mouse() {
        let mut l = layout(4, &asks(), 1.0, 1440, &mut |f, px, t, m, n| if f == Face::Icon { blocks(f, px, t, m, n) } else { Mask { a: vec![0; blocks(f, px, t, m, n).a.len()], ..blocks(f, px, t, m, n) } });
        let r = l.buttons().nth(1).unwrap();
        let at = ((r.y + r.h / 2 + 40) * (l.w + 80) + r.x + r.w / 2 + 40) as usize;
        let before = paint(&l).px[at] & 255;
        l.hover = Some(1);
        assert!(paint(&l).px[at] & 255 > before);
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
        assert_eq!(t("Layout fix: the clipboard is busy, try again."), p("Layout fix", "the clipboard is busy, try again."));
        assert_eq!(t("Text fixed. Press Ctrl+V to paste it"), p("Text fixed", "Press Ctrl+V to paste it"));
        assert_eq!(t("Version 1.5.8"), p("Version 1.5.8", ""));
    }

    #[test]
    fn the_value_moves_out_of_the_title() {
        let n = sample();
        assert_eq!((n.title.as_str(), n.value.as_str()), ("Brightness", "60%"));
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
        for style in 0..STYLES.len() as u32 {
            for n in [&long, &low, &sample(), &asks()] {
                for scale in [1.0, 1.5, 2.0] {
                    let max = (1440.0 * scale) as i32;
                    let l = layout(style, n, scale, max, &mut blocks);
                    assert!(l.w <= max && l.h <= (400.0 * scale) as i32, "{style} {}x{}", l.w, l.h);
                    for p in &l.pieces {
                        let (x, y, w, h) = match p {
                            Piece::Liquid { .. } => (0, 0, 1, 1),
                            Piece::Fill { r, .. } | Piece::Button { r, .. } => (r.x, r.y, r.w, r.h),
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
        for style in 0..STYLES.len() as u32 {
            let l = layout(style, &sample(), 1.0, 1440, &mut blocks);
            let p = paint(&l);
            assert_eq!((p.w, p.h), (l.w + 80, l.h + 80));
            for px in &p.px {
                let a = px >> 24;
                assert!((px >> 16 & 255) <= a && (px >> 8 & 255) <= a && (px & 255) <= a, "{px:08x}");
            }
            assert_eq!(p.px[0], 0, "corner");
            assert!((0..p.w as usize).all(|x| p.px[x] >> 24 < 8), "the shadow doesn't end in a hard line");
            // Glass lets the screen through beside its parts; the capsule doesn't.
            let a = p.px[((p.h - 46) * p.w + p.w / 2) as usize] >> 24;
            assert_eq!(a < 230, style != 4, "style {style}: {a}");
        }
    }

    #[test]
    fn the_glass_goes_from_solid_to_clearer() {
        for style in 0..STYLES.len() as u32 - 1 {
            for light in [false, true] {
                let alpha = [0, 25, 50, 75, 100].map(|c| {
                    let mut l = layout(style, &sample(), 1.0, 1440, &mut blocks);
                    (l.light, l.clear) = (light, glass::Clear::new(c));
                    let p = paint(&l);
                    p.px[((p.h - 46) * p.w + p.w / 2) as usize] >> 24
                });
                assert_eq!(alpha[0], 255, "style {style}: solid");
                assert!(alpha.windows(2).all(|a| a[0] > a[1]), "style {style}: {alpha:?}");
            }
        }
    }

    #[test]
    fn the_text_reads_whatever_comes_behind() {
        // The text takes its room but isn't drawn, to see what it would stand on.
        let mut unseen = |f: Face, px: i32, t: &str, m: i32, n: i32| { let b = blocks(f, px, t, m, n); Mask { a: vec![0; b.a.len()], ..b } };
        let lum = |c: glass::Rgb| glass::luma(c.map(|c| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }));
        let mut poor = Vec::new();
        for style in 0..STYLES.len() as u32 - 1 {
            for (light, solid, clear) in [(false, false, 0), (false, false, 50), (false, false, 100), (true, false, 0), (true, false, 50), (true, false, 100), (false, true, 50), (true, true, 50)] {
                // Every event on LiteTray's own glass, and one on glass of each picked colour.
                let own = [BLUE, RED, AMBER, GREEN, GOLD].map(|t| (t, None));
                let picked = [0xFF0000, 0xFFFF00, 0x00FF00, 0x00FFFF, 0x0000FF, 0xFF00FF].map(|c| (AMBER, Some(rgb(c))));
                for (tint, picked) in own.into_iter().chain(picked).filter(|t| t.1.is_none() || style == 1) {
                    let mut l = layout(style, &Notice::new(glyph::INFO, tint, "Sonar \u{2192} Arctis Nova 7"), 1.0, 1440, &mut unseen);
                    (l.light, l.solid, l.clear) = (light, solid, glass::Clear::new(clear));
                    l.glass_tint = picked;
                    let p = paint(&l);
                    let ink = lum(if light { rgb(0x0B0D12) } else { [1.0; 3] });
                    // The title and the line under it: the last two texts.
                    let texts: Vec<_> = l.pieces.iter().filter_map(|p| if let Piece::Text { x, y, mask, .. } = p { Some((*x, *y, mask.w, mask.line_h)) } else { None }).collect();
                    let worst = texts[texts.len() - 2..].iter().flat_map(|&(x, y, w, h)| (0..=8).flat_map(move |i| (1..4).map(move |k| (x + (w - 1) * i / 8 + 40, y + h * k / 4 + 40)))).flat_map(|(x, y)| {
                        let px = p.px[(y * p.w + x) as usize];
                        [0.0f32, 0.5, 1.0].map(|back| {
                            let c: glass::Rgb = std::array::from_fn(|i| (px >> (16 - 8 * i) & 255) as f32 / 255.0 + back * (1.0 - (px >> 24) as f32 / 255.0));
                            let b = lum(c);
                            (ink.max(b) + 0.05) / (ink.min(b) + 0.05)
                        })
                    }).fold(99.0, f32::min);
                    // Filled with a colour the text is large, which needs 3 to 1.
                    if worst < if style == 2 { 3.0 } else { 4.5 } { poor.push(format!("style {style} light {light} solid {solid} clear {clear} tint {tint:06x} on {picked:?}: {worst}")); }
                }
            }
        }
        assert!(poor.is_empty(), "{poor:#?}");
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

    /// Exact original reference painter retained solely for byte-identical differential testing.
    fn paint_reference(l: &Laid) -> Picture {
        let m = margin(l.scale);
        let (w, h) = (l.w + 2 * m, l.h + 2 * m);
        let light = l.glass && l.light;
        let n = Material::notice(!light, l.scale);
        let mat = Material { shadow: n.shadow, shadow_size: n.shadow_size, shadow_y: n.shadow_y, ..Material::panel(&Look { dark: !light, solid: l.solid, scale: l.scale, clear: l.clear, tint: l.glass_tint }) };
        let (body, veil) = if l.glass { VEIL[light as usize] } else { (0x1B1C20, 1.0) };
        let thin = THIN[light as usize];
        let (body, veil, thin) = match l.glass_tint {
            Some(c) if l.glass && light => (glass::dyed(0.90, c), veil, thin),
            Some(c) if l.glass => (glass::dyed(0.125, c), veil + 0.07, thin + 0.07),
            _ => (rgb(body), veil, thin),
        };
        let veil = if l.solid { veil.max(0.97) } else if l.glass { veil + (1.0 - veil) * l.clear.less() + (thin - veil) * l.clear.more() } else { veil };
        let (ox, oy) = (m as f32, m as f32);
        let shape = Shape::new(ox, oy, l.w as f32, l.h as f32, l.radius);
        let half = shape.hw.min(shape.hh);
        let ink = if light { rgb(0x0B0D12) } else { [1.0; 3] };
        let paint_of = |c: u32| match c {
            WHITE => ink,
            PAPER => if light { [1.0; 3] } else { rgb(0x0B0D12) },
            c if light && l.glass => deep(rgb(c), 0.62),
            c => rgb(c),
        };
        let tint = rgb(l.tint);
        let dye = if light { mix(tint, [1.0; 3], 0.18) } else { deep(tint, 0.50) };
        let buttons: Vec<(Rect, f32)> = l
            .pieces
            .iter()
            .filter_map(|p| if let Piece::Button { r, kind } = p { Some((*r, *kind)) } else { None })
            .enumerate()
            .map(|(i, (r, kind))| {
                let over = l.hover == Some(i);
                (r, match kind {
                    Kind::Main => if over { 1.0 } else { 0.90 },
                    Kind::Other => if over { 0.30 } else { 0.18 },
                    Kind::Close => if over { 0.20 } else { 0.0 },
                })
            })
            .collect();
        let mut out = vec![0u32; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let (gx, gy) = (x as f32 + 0.5, y as f32 + 0.5);
                let f = shape.field(gx, gy);
                let cover = glass::cover(f.0);
                let fade = |v: f32| glass::smooth(0.0, m as f32 * 0.6, v);
                let edge = (x as f32 + 0.5).min(w as f32 - x as f32 - 0.5).min(y as f32 + 0.5).min(h as f32 - y as f32 - 0.5);
                let shadow = if cover < 1.0 { mat.shade_at(&shape, gx, gy) * fade(edge) * (1.0 - cover) } else { 0.0 };
                if cover <= 0.0 {
                    out[(y * w + x) as usize] = ((shadow * 255.0).round() as u32) << 24;
                    continue;
                }
                let (px, py) = (gx - ox, gy - oy);
                let over = |back: f32| {
                    let mut c = mix([back; 3], body, veil);
                    if l.glass {
                        let r = (px - l.lamp.0).hypot((py - l.lamp.1) * 1.15) / l.lamp.2;
                        let a = (-r * r * 1.7).exp() * LAMP;
                        c = if light { mix(c, mix(tint, [1.0; 3], 0.25), a) } else { std::array::from_fn(|i| c[i] + deep(tint, 0.85)[i] * a * (1.0 - c[i])) };
                    }
                    for p in &l.pieces {
                        match p {
                            Piece::Fill { r, radius, color, alpha } => {
                                let (qx, qy) = (px - r.x as f32, py - r.y as f32);
                                let a = (0.5 - distance(qx, qy, r.w as f32, r.h as f32, *radius)).clamp(0.0, 1.0);
                                if a > 0.0 {
                                    c = mix(c, paint_of(*color), a * alpha);
                                }
                            }
                            Piece::Liquid { level, alpha, flip } => {
                                let x = if *flip { l.w as f32 - px } else { px };
                                let v = py / l.h as f32 * 2.0 - 1.0;
                                let end = level * l.w as f32 - 9.0 * l.scale * (1.0 - v * v).max(0.0).sqrt() + 5.0 * l.scale;
                                let full = *level >= 1.0;
                                let into = if full { 1e3 } else { end - x };
                                let lum = glass::luma(c);
                                let alpha = if full { alpha * (1.0 - 0.62 * glass::smooth(0.15, 1.05, x / l.w as f32)) } else { *alpha };
                                let toned = dye.map(|t| (t * (0.80 + 0.55 * lum) + 0.05 * lum).min(1.0));
                                c = mix(c, toned, alpha * (into / l.scale + 0.5).clamp(0.0, 1.0));
                                if !full {
                                    let t = into / l.scale;
                                    c = mix(c, mix(tint, [1.0; 3], 0.55), 0.80 * (-(t - 0.9).powi(2) / 1.1).exp());
                                    if t > 0.0 {
                                        c = mix(c, tint, 0.34 * (-t / 16.0).exp());
                                    }
                                }
                            }
                            Piece::Ring { cx, cy, radius, width, share, color, alpha } => {
                                c = mix(c, paint_of(*color), alpha * arc(px - cx, py - cy, *radius, *width, *share));
                            }
                            Piece::Text { .. } | Piece::Button { .. } => {}
                        }
                    }
                    for (r, alpha) in &buttons {
                        let a = (0.5 - distance(px - r.x as f32, py - r.y as f32, r.w as f32, r.h as f32, r.h as f32 / 2.0)).clamp(0.0, 1.0);
                        if a > 0.0 {
                            c = mix(c, ink, a * alpha);
                        }
                    }
                    c
                };
                let at = Spot::new(&shape, gx, gy, f);
                let edge = |c| mix(c, [1.0; 3], 0.11 * (1.0 + f.0 + l.scale.max(1.0) - 0.5).clamp(0.0, 1.0));
                let (c, c1) = match (l.glass, veil < 1.0) {
                    (true, true) => mat.light_pair(over(0.0), over(1.0), at, half),
                    (true, false) => (mat.light(over(0.0), at, half), [0.0; 3]),
                    _ => (edge(over(0.0)), edge(over(1.0))),
                };
                let solid = if veil < 1.0 { 1.0 - ((c1[0] - c[0] + c1[1] - c[1] + c1[2] - c[2]) / 3.0).clamp(0.0, 1.0) } else { 1.0 };
                let n = glass::grain(x, y);
                let a = ((solid * cover + shadow) * 255.0).round().min(255.0) as u32;
                let ch = |v: f32| (((v * 255.0 + n).clamp(0.0, 255.0) * cover).round() as u32).min(a);
                out[(y * w + x) as usize] = a << 24 | ch(c[0]) << 16 | ch(c[1]) << 8 | ch(c[2]);
            }
        }
        for p in &l.pieces {
            let Piece::Text { x, y, mask, color, alpha } = p else { continue };
            let color = paint_of(*color);
            let alpha = if l.glass && !l.solid { alpha + (1.0 - alpha) * 0.75 * l.clear.more() } else { *alpha };
            for my in 0..mask.h {
                for mx in 0..mask.w {
                    let (ox, oy) = (x + mx + m, y + my + m);
                    let a = mask.a[(my * mask.w + mx) as usize] as f32 / 255.0 * alpha;
                    if a > 0.0 && ox >= m && oy >= m && ox < m + l.w && oy < m + l.h {
                        let i = (oy * w + ox) as usize;
                        let under = out[i];
                        let ch = |k: usize| {
                            let sh = 16 - 8 * k;
                            let u = (under >> sh & 255) as f32;
                            ((u + (color[k] * 255.0 - u) * a).round() as u32) << sh
                        };
                        let u = (under >> 24) as f32;
                        out[i] = ((u + (255.0 - u) * a).round() as u32) << 24 | ch(0) | ch(1) | ch(2);
                    }
                }
            }
        }
        Picture { w, h, px: out }
    }

    #[test]
    fn optimized_notice_is_byte_identical_to_reference() {
        for style in 0..STYLES.len() as u32 {
            for (notice, hover) in [(sample(), None), (asks(), Some(1)), (Notice::new(glyph::INFO, BLUE, "Sonar \u{2192} Arctis Nova 7"), None)] {
                for &(light, solid, clear, tint, scale) in &[
                    (false, false, 50, None, 1.0),
                    (true, false, 100, Some(rgb(0x3D7BFF)), 1.5),
                    (false, true, 0, Some(rgb(0xFF5C8A)), 1.0),
                ] {
                    let mut l = layout(style, &notice, scale, (1440.0 * scale) as i32, &mut blocks);
                    (l.light, l.solid, l.clear, l.glass_tint, l.hover) = (light, solid, glass::Clear::new(clear), tint, hover);
                    let got = paint(&l);
                    let want = paint_reference(&l);
                    assert_eq!((got.w, got.h), (want.w, want.h));
                    assert_eq!(got.px, want.px, "notice mismatch style={style} light={light} solid={solid} clear={clear} scale={scale}");
                }
            }
        }
    }
}
