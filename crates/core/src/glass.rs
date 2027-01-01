//! Glass panes, painted see-through: the app has Windows blur what lies behind a window, live, and
//! lays these pictures over it. They hold what the blur alone doesn't give: the glass's own tone,
//! so text reads over anything, the thick panes, and their light: a thin rim that follows the
//! direction of the light around the corners, a glow on the side facing away from it, a shadow.
//!
//! The continuous corners, the order of the light layers and the starting values of the materials
//! are adapted from the shader of rust-glass by Mohammad Amara,
//! https://github.com/MasterKPG/rust-glass, MIT licensed: see THIRD_PARTY.md.

pub type Rgb = [f32; 3];

/// How round the panes of the menu and the tiles of the home board are (menu.slint, settings_board.slint).
pub const MENU_RADIUS: f32 = 22.0;
pub const TILE_RADIUS: f32 = 20.0;

pub fn luma(c: Rgb) -> f32 {
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How see-through the glass is, as picked in Settings: 0 solid, 50 as it was designed (everyone who
/// never moves the slider), 100 the clearest. Text reads at every step: the glass only goes as far
/// as 4.5 to 1 allows over black and over white, and gets the rest from `lens`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clear(u8);

impl Default for Clear {
    fn default() -> Clear {
        Clear::DESIGNED
    }
}

impl Clear {
    const MIDDLE: u8 = 50;
    pub const DESIGNED: Clear = Clear(Clear::MIDDLE);

    pub fn new(percent: u8) -> Clear {
        Clear(percent.min(100))
    }

    pub fn percent(self) -> u8 {
        self.0
    }

    /// The way from the middle to solid, 0 to 1.
    pub fn less(self) -> f32 {
        (1.0 - self.0 as f32 / Clear::MIDDLE as f32).max(0.0)
    }

    /// The way from the middle to the clearest, 0 to 1.
    pub fn more(self) -> f32 {
        (self.0 as f32 / Clear::MIDDLE as f32 - 1.0).max(0.0)
    }

    /// What Windows does to the live blur before the tone lies over it: colours strong enough to
    /// still be colours under the tone that text needs (a sunset under dark glass turned brown), and
    /// past the middle more of them. None: there is nothing to see through solid glass.
    pub fn lens(self, dark: bool) -> Option<Lens> {
        let more = self.more();
        (self.0 > 0).then_some(Lens { colour: 1.85 + 0.45 * more, curve: 1.0 - 0.10 * more, dark })
    }
}

/// How the live blur shows through glass past the middle of the slider: in stronger colours, and in
/// more steps where the glass is short of them, among the dark ones on dark glass and the light ones
/// on light. Black stays black and white stays white, so what the text needs holds; and it is a
/// curve, never a cut, so a night behind light glass or a white page behind dark doesn't turn into
/// one flat grey.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// How far each colour is from its grey, 1 as it was.
    pub colour: f32,
    /// The power each of red, green and blue is raised to, counted from black on dark glass and
    /// from white on light.
    pub curve: f32,
    pub dark: bool,
}

impl Lens {
    /// The stronger colours, counted from white on light glass: three factors and what is added, for
    /// each of red, green and blue.
    pub fn colours(&self) -> [[f32; 4]; 3] {
        let grey = [0.2126, 0.7152, 0.0722].map(|v| v * (1.0 - self.colour));
        std::array::from_fn(|to| {
            let hue = if self.dark { HUE[to] } else { [0.0; 3] };
            let own: [f32; 3] = std::array::from_fn(|from| grey[from] + if from == to { self.colour } else { 0.0 } + hue[from]);
            if self.dark { [own[0], own[1], own[2], 0.0] } else { [-own[0], -own[1], -own[2], 1.0] }
        })
    }

    /// What it makes of a colour, as Windows' own effects do it (live_glass.rs).
    #[cfg(test)]
    fn through(&self, c: Rgb) -> Rgb {
        self.colours().map(|m| {
            let v = (m[0] * c[0] + m[1] * c[1] + m[2] * c[2] + m[3]).clamp(0.0, 1.0).powf(self.curve);
            if self.dark { v } else { 1.0 - v }
        })
    }
}

/// What dark glass adds to red, green and blue, from the red, green and blue behind it. Yellow has less
/// green, or that of a lamp or a sun turns olive as it darkens; and a white page makes a cool grey, not
/// a dull one.
const HUE: [[f32; 3]; 3] = [[0.0, 0.0, -0.06], [-0.17, 0.0, 0.12], [0.0; 3]];

/// What stands in for the screen where there is no blur.
fn solid_ground(dark: bool) -> f32 {
    if dark { 0.12 } else { 0.85 }
}

/// What all glass in a window has in common.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub dark: bool,
    /// There is no live blur under it (transparency effects are off).
    pub solid: bool,
    pub scale: f32,
    pub clear: Clear,
    /// The colour picked for the glass. None: LiteTray's own.
    pub tint: Option<Rgb>,
}

impl Look {
    /// What a material makes of black and of white behind it, given as greys: from one tone for
    /// both (solid), over what it was designed with, to `most`.
    fn range(&self, designed: (f32, f32), most: (f32, f32)) -> (Rgb, Rgb) {
        // White can't be coloured, nor can black: a picked colour gets a little room at that end.
        let room = |r: (f32, f32)| match self.tint {
            None => r,
            Some(_) if self.dark => (r.0 + 0.06, r.1),
            Some(_) => (r.0, r.1 - 0.09),
        };
        let (designed, most) = (room(designed), room(most));
        // With nothing to see through it, it is the same at every step.
        let clear = if self.solid { Clear::default() } else { self.clear };
        let tone = designed.0 + (designed.1 - designed.0) * solid_ground(self.dark);
        let to = |v: f32, most: f32| v + (tone - v) * clear.less() + (most - v) * clear.more();
        let (black, white) = (to(designed.0, most.0), to(designed.1, most.1));
        match self.tint {
            Some(c) => (dyed(black, c), dyed(white, c)),
            // A breath of blue in the dark, as in the app's cards.
            None if self.dark => {
                let low = [0.85, 0.9, 1.35].map(|t| black * t);
                (low, low.map(|v| v + white - black))
            }
            // And the coolness of daylight in the light; both ends move together, as one see-through
            // colour can only do.
            None => {
                let low = [0.975, 0.985, 1.03].map(|t| (black * t).min(1.0));
                let span = (white - black).min(1.0 - low[2]);
                (low, low.map(|v| v + span))
            }
        }
    }

    /// The Settings window's ground between its panes.
    fn ground(&self) -> (Rgb, Rgb) {
        if self.dark { self.range((0.035, 0.32), (0.03, 0.40)) } else { self.range((0.64, 0.945), (0.50, 0.97)) }
    }

    /// That ground as one colour, for the title bar, which can't be glass.
    pub fn bar(&self) -> Rgb {
        let (black, white) = self.ground();
        mix(black, white, solid_ground(self.dark))
    }
}

fn linear(c: f32) -> f32 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// A grey in a colour, exactly as light as before to the eye: whatever colour is picked, text
/// stands out from it as much as it did.
pub fn dyed(grey: f32, colour: Rgb) -> Rgb {
    let y = linear(grey);
    // How much of the colour the glass takes on: a dark one shows less of it.
    let deep = if grey < 0.5 { 0.85 } else { 0.65 };
    let c = colour.map(linear);
    let own = luma(c);
    if own < 1e-4 {
        return [grey; 3];
    }
    let mut full = c.map(|v| v * y / own);
    let top = full.iter().copied().fold(0.0, f32::max);
    if top > 1.0 {
        // Too light for so pure a colour: paler, until it fits.
        let t = (top - 1.0) / (top - y);
        full = full.map(|v| v + (y - v) * t);
    }
    full.map(|v| {
        let v = y + (v - y) * deep;
        if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
    })
}

/// The colours of a card on the Settings window's glass, top and bottom: LiteTray's own, or in the
/// picked colour.
pub fn card(dark: bool, tint: Option<Rgb>) -> [Rgb; 2] {
    match (tint, dark) {
        (None, _) => [[1.0; 3]; 2],
        (Some(c), true) => [dyed(0.90, c), dyed(0.90, c)],
        (Some(c), false) => [dyed(0.965, c), dyed(0.955, c)],
    }
}

pub fn rgb(c: u32) -> Rgb {
    [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.0)
}

/// Where a pane lies, in screen pixels.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub cx: f32,
    pub cy: f32,
    pub hw: f32,
    pub hh: f32,
    r: f32,
    power: f32,
}

impl Shape {
    /// `radius` is that of the circle the corner looks like. The curve runs on into the straight
    /// side, so there is no spot where it starts.
    pub fn new(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Shape {
        let (hw, hh) = (w / 2.0, h / 2.0);
        let half = hw.min(hh);
        let want = radius * 1.35;
        let k = ((half - radius).max(0.0) / (want - radius).max(0.01)).clamp(0.0, 1.0);
        let r = radius.min(half) + (want - radius.min(half)) * k;
        Shape { cx: x + hw, cy: y + hh, hw, hh, r: r.max(0.01), power: 2.0 + 0.83 * k }
    }

    /// The distance to the outline (negative inside) and the direction outwards.
    pub fn field(&self, x: f32, y: f32) -> (f32, f32, f32) {
        let (px, py) = (x - self.cx, y - self.cy);
        let (sx, sy) = (if px < 0.0 { -1.0 } else { 1.0 }, if py < 0.0 { -1.0 } else { 1.0 });
        let (qx, qy) = (px.abs() - (self.hw - self.r), py.abs() - (self.hh - self.r));
        if qx > 0.0 && qy > 0.0 {
            let (ux, uy, n) = (qx / self.r, qy / self.r, self.power);
            let l = (ux.powf(n) + uy.powf(n)).powf(1.0 / n);
            let k = l.powf(1.0 - n) / self.r;
            let (gx, gy) = (ux.powf(n - 1.0) * k, uy.powf(n - 1.0) * k);
            let g = gx.hypot(gy).max(1e-5);
            return ((l - 1.0) / g, sx * gx / g, sy * gy / g);
        }
        let (ex, ey) = (qx - self.r, qy - self.r);
        // Inside, the direction turns gently from one side to the other instead of at a line.
        let t = smooth(-14.0, 14.0, ex - ey);
        let (nx, ny) = (sx * t, sy * (1.0 - t));
        let g = nx.hypot(ny).max(1e-5);
        (ex.max(ey), nx / g, ny / g)
    }

    /// The distance to the outline only (bit-identical to `field(x, y).0`, skipping the normal
    /// calculation on the straight sides).
    #[inline]
    pub fn dist(&self, x: f32, y: f32) -> f32 {
        let (px, py) = (x - self.cx, y - self.cy);
        let (qx, qy) = (px.abs() - (self.hw - self.r), py.abs() - (self.hh - self.r));
        if qx > 0.0 && qy > 0.0 {
            let (ux, uy, n) = (qx / self.r, qy / self.r, self.power);
            let l = (ux.powf(n) + uy.powf(n)).powf(1.0 / n);
            let k = l.powf(1.0 - n) / self.r;
            let (gx, gy) = (ux.powf(n - 1.0) * k, uy.powf(n - 1.0) * k);
            let g = gx.hypot(gy).max(1e-5);
            return (l - 1.0) / g;
        }
        (qx - self.r).max(qy - self.r)
    }
}

/// How much of a pixel at distance `d` the shape covers.
pub fn cover(d: f32) -> f32 {
    smooth(0.72, -0.72, d)
}

/// A spot of a pane, for its light: the distance to its outline and the way outwards (`Shape::field`),
/// how far along it lies (-1 left to 1 right), and how far under its top and over its bottom edge.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub field: (f32, f32, f32),
    along: f32,
    under: f32,
    over: f32,
}

impl Spot {
    #[inline]
    pub fn new(shape: &Shape, x: f32, y: f32, field: (f32, f32, f32)) -> Spot {
        Spot { field, along: (x - shape.cx) / shape.hw, under: y - (shape.cy - shape.hh), over: shape.cy + shape.hh - y }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Material {
    /// How far its light reaches in from the top and the bottom.
    pub depth: f32,
    /// What it makes of black and of white behind it, so the text reads over both.
    pub range: (Rgb, Rgb),
    /// How clear its very edge is: there the tone thins out, and what is behind lights up the rim
    /// in its own colour.
    pub edge: f32,
    /// The light from above on the rim, and its echo along the bottom.
    pub spark: f32,
    /// The soft light under the top edge.
    pub sky: f32,
    /// The colour from behind that gathers over the bottom edge.
    pub pool: f32,
    pub shadow: f32,
    pub shadow_size: f32,
    pub shadow_y: f32,
    pub dark: bool,
    pub scale: f32,
}

impl Material {
    /// Small panes over anything: the light and shadow of the notices, which bring their own tone.
    pub fn notice(dark: bool, scale: f32) -> Material {
        Material {
            depth: 34.0 * scale,
            range: Default::default(),
            edge: if dark { 0.80 } else { 0.62 },
            spark: if dark { 0.95 } else { 1.0 },
            sky: if dark { 0.075 } else { 0.30 },
            pool: if dark { 0.30 } else { 0.34 },
            shadow: if dark { 0.40 } else { 0.22 },
            shadow_size: 20.0 * scale,
            shadow_y: 9.0 * scale,
            dark,
            scale,
        }
    }

    /// Large panes inside the Settings window.
    pub fn panel(look: &Look) -> Material {
        let Look { dark, scale, .. } = *look;
        Material {
            range: if dark { look.range((0.06, 0.42), (0.04, 0.445)) } else { look.range((0.76, 1.0), (0.58, 1.0)) },
            shadow: if dark { 0.30 } else { 0.13 },
            ..Material::notice(dark, scale)
        }
    }

    /// The panes of the menu and the battery card, each on its own over anything: lighter than those
    /// of Settings, which have a window's tone around them (owner, 2026-12-27: too dark; then: see
    /// more through them). As clear as white text over a white page allows: past the middle of the
    /// slider it is `Clear::lens` that shows more.
    pub fn float(look: &Look) -> Material {
        Material { range: if look.dark { look.range((0.05, 0.455), (0.03, 0.458)) } else { look.range((0.72, 1.0), (0.54, 1.0)) }, ..Material::notice(look.dark, look.scale) }
    }

    /// The light on a solid pane, over whatever has been drawn on its body.
    pub fn light(&self, c: Rgb, at: Spot, half: f32) -> Rgb {
        let g = solid_ground(self.dark);
        let (e0, e1) = self.rim_range();
        let e = [e0 + (e1 - e0) * g; 3];
        self.lit(c, c, (e, e), at, half).0
    }

    /// The same for live glass: what it makes of black and of white behind it, lit.
    #[inline]
    pub fn light_pair(&self, c0: Rgb, c1: Rgb, at: Spot, half: f32) -> (Rgb, Rgb) {
        let (e0, e1) = self.rim_range();
        self.lit(c0, c1, ([e0; 3], [e1; 3]), at, half)
    }

    /// The tone at the very edge, over black and over white behind.
    fn rim_range(&self) -> (f32, f32) {
        if self.dark { (0.10, 1.0) } else { (0.30, 1.0) }
    }

    fn lit(&self, mut c0: Rgb, mut c1: Rgb, rim: (Rgb, Rgb), at: Spot, half: f32) -> (Rgb, Rgb) {
        let (d, nx, ny) = at.field;
        let (s, depth) = (self.scale, (-d).max(0.0));
        let reach = self.depth.min(half * 0.95).max(1.0);
        // The flat middle, most of a large pane: no light reaches it.
        if depth >= reach.max(RIM * s) {
            return (c0, c1);
        }
        // From above: a soft light under the top edge.
        let sky = 1.0 - smooth(0.0, reach, at.under);
        if sky > 0.0 {
            let t = self.sky * sky * sky;
            (c0, c1) = (mix(c0, [1.0; 3], t), mix(c1, [1.0; 3], t));
        }
        // Over the bottom edge the glass is clearer, and the colour from behind gathers there.
        let pool = 1.0 - smooth(0.0, reach * 0.8, at.over);
        if pool > 0.0 {
            let t = self.pool * pool * pool;
            (c0, c1) = (mix(c0, rim.0, t * 0.4), mix(c1, rim.1, t));
        }
        if depth >= RIM * s {
            return (c0, c1);
        }
        let facing = nx * LIGHT.0 + ny * LIGHT.1;
        let (near, far) = (facing.max(0.0), (-facing).max(0.0));
        // Behind the bright edge the thick glass turns away and is a shade darker.
        if depth < 8.0 * s {
            let turn = gauss((depth - 3.4 * s) / (1.7 * s)) * if self.dark { 0.20 } else { 0.05 };
            (c0, c1) = (c0.map(|v| v * (1.0 - turn)), c1.map(|v| v * (1.0 - turn)));
        }
        // The edge itself is clear: what is behind shows in its own colour.
        let w = s.max(1.0);
        let way = 0.45 + 0.55 * (near + far);
        let clear = self.edge * way * (gauss((depth - 0.45 * w) / (1.25 * w)) + GLOW * (-depth / (3.2 * s)).exp() * smooth(RIM * s, RIM * 0.5 * s, depth)).min(1.0);
        (c0, c1) = (mix(c0, rim.0, clear), mix(c1, rim.1, clear));
        if depth >= 2.5 * w {
            return (c0, c1);
        }
        // The light from above catches it, strongest left of the middle, and comes out again below.
        let across = gauss((at.along + 0.30) / 0.80);
        let spark = self.spark * gauss((depth - 0.5 * w) / (0.62 * w)) * (LINE + near * near * (0.25 + 0.75 * across) + 0.42 * far * far * (0.35 + 0.65 * gauss((at.along - 0.35) / 0.7)));
        (mix(c0, [1.0; 3], spark), mix(c1, [1.0; 3], spark))
    }

    /// How dark the shadow is at a point, on the ground around the pane.
    #[inline]
    pub fn shade_at(&self, shape: &Shape, x: f32, y: f32) -> f32 {
        self.shade_at_near(shape, x, y, shape.dist(x, y))
    }

    /// Same as `shade_at`, reusing an already-computed `shape.dist(x, y)`.
    #[inline]
    pub fn shade_at_near(&self, shape: &Shape, x: f32, y: f32, near: f32) -> f32 {
        let d = shape.dist(x, y - self.shadow_y);
        let soft = 1.0 / (1.0 + (d / (self.shadow_size * 0.38)).exp());
        self.shadow * soft + 0.16 * (-near.max(0.0) / (1.4 * self.scale)).exp()
    }
}

/// The light comes from above, a little from the left.
const LIGHT: (f32, f32) = (-0.34, -0.94);
/// The line of light all around, so a pane has an edge over black too.
const LINE: f32 = 0.13;
/// How wide the rim is, at 100% scaling.
const RIM: f32 = 12.0;
/// How much of the light in the edge spreads into the pane beside it.
const GLOW: f32 = 0.26;

fn gauss(x: f32) -> f32 {
    (-x * x).exp()
}

/// Noise of under one step of 255, so soft gradients show no bands.
pub fn grain(x: i32, y: i32) -> f32 {
    let h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    ((h ^ h >> 15).wrapping_mul(0x2C1B_3C6D) >> 24) as f32 / 255.0 - 0.5
}

/// The glass of a window (Settings), to lay over the live blur: premultiplied RGBA
/// bytes, with thick panes (x, y, w, h, radius) on it.
pub fn window(w: i32, h: i32, panes: &[(f32, f32, f32, f32, f32)], look: Look) -> Vec<u8> {
    if w <= 0 || h <= 0 {
        return Vec::new();
    }
    let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
    window_into(w, h, panes, look, &mut out);
    out
}

/// Paints `window` directly into a caller-owned RGBA buffer (at least `w * h * 4` bytes), avoiding
/// an extra full-frame allocation and copy when painting into a Slint `SharedPixelBuffer`.
pub fn window_into(w: i32, h: i32, panes: &[(f32, f32, f32, f32, f32)], look: Look, out: &mut [u8]) {
    paint_into(w, h, panes, look, false, out);
}

/// Panes that stand alone (the menu, the battery card): between them there is nothing but their
/// shadows, no window to see. A solid one has a window's ground.
pub fn floating(w: i32, h: i32, panes: &[(f32, f32, f32, f32, f32)], look: Look) -> Vec<u8> {
    if w <= 0 || h <= 0 {
        return Vec::new();
    }
    let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
    floating_into(w, h, panes, look, &mut out);
    out
}

/// Paints `floating` directly into a caller-owned RGBA buffer (at least `w * h * 4` bytes).
pub fn floating_into(w: i32, h: i32, panes: &[(f32, f32, f32, f32, f32)], look: Look, out: &mut [u8]) {
    paint_into(w, h, panes, look, !look.solid, out);
}

struct PaneInfo {
    shape: Shape,
    half: f32,
    /// Conservative inset from the pane boundary beyond which `Shape::field` is guaranteed flat
    /// (outside the corner superellipse and past `Material::light`'s early return).
    flat_inset: f32,
}

/// Precomputes the exact 256 grain-dithered RGBA outputs for a constant colour and alpha.
/// Bit-identical to evaluating `grain(x, y)` and clamping per pixel.
fn build_const_lut(c255: [f32; 3], a: u8) -> [[u8; 4]; 256] {
    std::array::from_fn(|i| {
        let g = i as f32 / 255.0 - 0.5;
        [
            ((c255[0] + g + 0.5).clamp(0.0, 255.0) as u8).min(a),
            ((c255[1] + g + 0.5).clamp(0.0, 255.0) as u8).min(a),
            ((c255[2] + g + 0.5).clamp(0.0, 255.0) as u8).min(a),
            a,
        ]
    })
}

#[inline]
fn fill_const_span(out: &mut [u8], y: i32, x0: i32, x1: i32, lut: &[[u8; 4]; 256]) {
    let yh = (y as u32).wrapping_mul(0x85EB_CA77);
    let mut xh = (x0 as u32).wrapping_mul(0x9E37_79B1);
    for px in out[x0 as usize * 4..x1 as usize * 4].chunks_exact_mut(4) {
        let h = xh ^ yh;
        let idx = ((h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D) >> 24) as usize;
        px.copy_from_slice(&lut[idx]);
        xh = xh.wrapping_add(0x9E37_79B1);
    }
}

fn paint_into(w: i32, h: i32, panes: &[(f32, f32, f32, f32, f32)], look: Look, alone: bool, out: &mut [u8]) {
    if w <= 0 || h <= 0 {
        return;
    }
    let line = (w as usize) * 4;
    let total = line * (h as usize);
    assert!(out.len() >= total, "glass output buffer too small: {} < {}", out.len(), total);
    let out = &mut out[..total];

    let Look { dark, solid, scale, .. } = look;
    // Alone, what is behind shows as it is.
    let base = if alone { ([0.0; 3], [1.0; 3]) } else { look.ground() };
    let m = if alone { Material::float(&look) } else { Material::panel(&look) };
    // A shadow cut off at the window's edge would show that edge.
    let fade = |x: f32, y: f32| if alone { smooth(0.0, 9.0 * scale, x.min(y).min(w as f32 - x).min(h as f32 - y)) } else { 1.0 };
    let reach = m.shadow_size * 2.2 + m.shadow_y;
    let of = |range: (Rgb, Rgb), back: f32| -> Rgb { std::array::from_fn(|i| range.0[i] * (1.0 - back) + range.1[i] * back) };

    let sg = solid_ground(dark);
    let ground_solid = if alone { [sg; 3] } else { of(base, sg) };
    let ground_0 = if alone { [0.0; 3] } else { of(base, 0.0) };
    let ground_1 = if alone { [1.0; 3] } else { of(base, 1.0) };
    let pane_solid = of(m.range, sg);
    let pane_0 = of(m.range, 0.0);
    let pane_1 = of(m.range, 1.0);

    // Precomputed constant colours for flat-ground and flat-interior spans (exact bit match).
    let (flat_ground_c255, flat_ground_a) = if solid {
        ([ground_solid[0] * 255.0, ground_solid[1] * 255.0, ground_solid[2] * 255.0], 255u8)
    } else {
        let a = 1.0 - ((ground_1[0] - ground_0[0] + ground_1[1] - ground_0[1] + ground_1[2] - ground_0[2]) / 3.0).clamp(0.0, 1.0);
        ([ground_0[0] * 255.0, ground_0[1] * 255.0, ground_0[2] * 255.0], (a * 255.0).round() as u8)
    };
    let (flat_pane_c255, flat_pane_a) = if solid {
        ([pane_solid[0] * 255.0, pane_solid[1] * 255.0, pane_solid[2] * 255.0], 255u8)
    } else {
        let a = 1.0 - ((pane_1[0] - pane_0[0] + pane_1[1] - pane_0[1] + pane_1[2] - pane_0[2]) / 3.0).clamp(0.0, 1.0);
        ([pane_0[0] * 255.0, pane_0[1] * 255.0, pane_0[2] * 255.0], (a * 255.0).round() as u8)
    };

    let flat_ground_lut = build_const_lut(flat_ground_c255, flat_ground_a);
    let flat_pane_lut = build_const_lut(flat_pane_c255, flat_pane_a);
    let threads = if (w as usize) * (h as usize) > 100_000 {
        std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).clamp(1, 6))
    } else {
        1
    };

    // Fast path for a window with no panes: pure flat ground (parallel for large windows).
    if panes.is_empty() {
        if alone && !solid {
            out.fill(0);
        } else if threads <= 1 {
            for (y, row_out) in out.chunks_mut(line).enumerate() {
                fill_const_span(row_out, y as i32, 0, w, &flat_ground_lut);
            }
        } else {
            let chunk_rows = ((h as usize) + threads - 1) / threads;
            std::thread::scope(|t| {
                for (ci, chunk) in out.chunks_mut(chunk_rows * line).enumerate() {
                    let y0 = (ci * chunk_rows) as i32;
                    let lut = &flat_ground_lut;
                    t.spawn(move || {
                        for (i, row_out) in chunk.chunks_mut(line).enumerate() {
                            fill_const_span(row_out, y0 + i as i32, 0, w, lut);
                        }
                    });
                }
            });
        }
        return;
    }

    let pane_infos: Vec<PaneInfo> = panes
        .iter()
        .map(|p| {
            let shape = Shape::new(p.0, p.1, p.2, p.3, p.4);
            let half = shape.hw.min(shape.hh);
            let flat_inset = m.depth.min(half * 0.95).max(RIM * scale).max(shape.r) + 1.0;
            PaneInfo { shape, half, flat_inset }
        })
        .collect();

    let row = |y: i32, row_out: &mut [u8]| {
        let py = y as f32 + 0.5;
        let mut here_stack = [0usize; 16];
        let mut here_len = 0usize;
        let mut here_overflow: Vec<usize> = Vec::new();
        for (idx, p) in pane_infos.iter().enumerate() {
            if (py - p.shape.cy).abs() < p.shape.hh + reach {
                if here_len < here_stack.len() && here_overflow.is_empty() {
                    here_stack[here_len] = idx;
                    here_len += 1;
                } else {
                    if here_overflow.is_empty() {
                        here_overflow.extend_from_slice(&here_stack[..here_len]);
                    }
                    here_overflow.push(idx);
                }
            }
        }
        let here: &[usize] = if here_overflow.is_empty() { &here_stack[..here_len] } else { &here_overflow };

        if here.is_empty() {
            if alone && !solid {
                row_out.fill(0);
            } else {
                fill_const_span(row_out, y, 0, w, &flat_ground_lut);
            }
            return;
        }

        // Compute active x range for all panes touching this row; pixels outside are pure ground.
        let mut active_lo = w;
        let mut active_hi = 0i32;
        for &idx in here {
            let s = &pane_infos[idx].shape;
            let lo = ((s.cx - s.hw - reach - 0.5).floor() as i32).clamp(0, w);
            let hi = ((s.cx + s.hw + reach + 0.5).ceil() as i32).clamp(0, w);
            active_lo = active_lo.min(lo);
            active_hi = active_hi.max(hi);
        }
        if active_lo > 0 {
            if alone && !solid {
                row_out[..active_lo as usize * 4].fill(0);
            } else {
                fill_const_span(row_out, y, 0, active_lo, &flat_ground_lut);
            }
        }
        if active_hi < w {
            if alone && !solid {
                row_out[active_hi as usize * 4..].fill(0);
            } else {
                fill_const_span(row_out, y, active_hi, w, &flat_ground_lut);
            }
        }

        // Find guaranteed flat-interior x intervals (single pane covering 100%, past light depth,
        // outside corner zone, and strictly outside any other pane's cover reach).
        let mut flats: [(i32, i32); 8] = [(0, 0); 8];
        let mut flats_len = 0usize;
        for &idx in here {
            let p = &pane_infos[idx];
            let s = &p.shape;
            if (py - s.cy).abs() > s.hh - p.flat_inset || s.hw <= p.flat_inset {
                continue;
            }
            // Start with strict interior [x_lo, x_hi] (every integer x satisfies |x+0.5 - cx| <= hw - flat_inset).
            let mut x0 = ((s.cx - (s.hw - p.flat_inset) - 0.5).ceil() as i32).clamp(active_lo, active_hi);
            let mut x1 = ((s.cx + (s.hw - p.flat_inset) - 0.5).floor() as i32 + 1).clamp(active_lo, active_hi);
            if x0 >= x1 {
                continue;
            }
            // Exclude any other pane whose cover bounding box touches this row.
            let mut overlaps = false;
            for &other_idx in here {
                if other_idx == idx {
                    continue;
                }
                let os = &pane_infos[other_idx].shape;
                if (py - os.cy).abs() >= os.hh + 1.0 {
                    continue;
                }
                let ox0 = ((os.cx - os.hw - 1.0 - 0.5).floor() as i32).clamp(0, w);
                let ox1 = ((os.cx + os.hw + 1.0 + 0.5).ceil() as i32).clamp(0, w);
                if ox1 <= x0 || ox0 >= x1 {
                    continue;
                }
                // Trim from left or right if partial; skip flat fast-path if fully splitting.
                if ox0 <= x0 && ox1 >= x1 {
                    overlaps = true;
                    break;
                } else if ox0 <= x0 {
                    x0 = ox1;
                } else if ox1 >= x1 {
                    x1 = ox0;
                } else {
                    overlaps = true;
                    break;
                }
            }
            if !overlaps && x0 < x1 && flats_len < flats.len() {
                flats[flats_len] = (x0, x1);
                flats_len += 1;
            }
        }
        let flats = &mut flats[..flats_len];
        flats.sort_unstable_by_key(|r| r.0);

        let mut flat_i = 0usize;
        let mut x = active_lo;
        let none = Spot { field: (0.0, 0.0, 0.0), along: 0.0, under: 0.0, over: 0.0 };
        let mut on_buf: [(Spot, f32, f32); 8] = [(none, 0.0, 0.0); 8];
        let mut on_extra: Vec<(Spot, f32, f32)> = Vec::new();
        while x < active_hi {
            while flat_i < flats.len() && flats[flat_i].1 <= x {
                flat_i += 1;
            }
            if flat_i < flats.len() && x >= flats[flat_i].0 && x < flats[flat_i].1 {
                let end = flats[flat_i].1;
                fill_const_span(row_out, y, x, end, &flat_pane_lut);
                x = end;
                flat_i += 1;
                continue;
            }

            let px = x as f32 + 0.5;
            let mut on_len = 0usize;
            on_extra.clear();
            let mut cov_sum = 0.0f32;
            for &idx in here {
                let p = &pane_infos[idx];
                if (px - p.shape.cx).abs() < p.shape.hw + 1.0 && (py - p.shape.cy).abs() < p.shape.hh + 1.0 {
                    let f = p.shape.field(px, py);
                    let cov = cover(f.0);
                    if cov > 0.0 {
                        cov_sum += cov;
                        if on_len < on_buf.len() && on_extra.is_empty() {
                            on_buf[on_len] = (Spot::new(&p.shape, px, py, f), p.half, cov);
                            on_len += 1;
                        } else {
                            if on_extra.is_empty() {
                                on_extra.extend_from_slice(&on_buf[..on_len]);
                            }
                            on_extra.push((Spot::new(&p.shape, px, py, f), p.half, cov));
                        }
                    }
                }
            }
            let on: &[(Spot, f32, f32)] = if on_extra.is_empty() { &on_buf[..on_len] } else { &on_extra };
            let open = 1.0 - cov_sum.min(1.0);
            // The panes' shadows, on what lies between them.
            let shade: f32 = if open > 0.0 {
                let mut prod = 1.0f32;
                let fd = fade(px, py);
                for &idx in here {
                    let s = &pane_infos[idx].shape;
                    if (px - s.cx).abs() < s.hw + reach {
                        prod *= 1.0 - m.shade_at(s, px, py) * fd;
                    }
                }
                prod
            } else {
                1.0
            };
            let factor = shade * open;
            let (c, a) = if solid {
                let mut c = ground_solid.map(|v| v * factor);
                for &(f, half, cov) in on {
                    let b = m.light(pane_solid, f, half);
                    c = [c[0] + b[0] * cov, c[1] + b[1] * cov, c[2] + b[2] * cov];
                }
                (c, 1.0)
            } else {
                let mut c0 = ground_0.map(|v| v * factor);
                let mut c1 = ground_1.map(|v| v * factor);
                for &(f, half, cov) in on {
                    let (b0, b1) = m.light_pair(pane_0, pane_1, f, half);
                    c0 = [c0[0] + b0[0] * cov, c0[1] + b0[1] * cov, c0[2] + b0[2] * cov];
                    c1 = [c1[0] + b1[0] * cov, c1[1] + b1[1] * cov, c1[2] + b1[2] * cov];
                }
                (c0, 1.0 - ((c1[0] - c0[0] + c1[1] - c0[1] + c1[2] - c0[2]) / 3.0).clamp(0.0, 1.0))
            };
            let (g, a) = (grain(x, y), (a * 255.0).round() as u8);
            let o = &mut row_out[x as usize * 4..][..4];
            o[0] = ((c[0] * 255.0 + g + 0.5).clamp(0.0, 255.0) as u8).min(a);
            o[1] = ((c[1] * 255.0 + g + 0.5).clamp(0.0, 255.0) as u8).min(a);
            o[2] = ((c[2] * 255.0 + g + 0.5).clamp(0.0, 255.0) as u8).min(a);
            o[3] = a;
            x += 1;
        }
    };

    // A maximized window is millions of pixels, and the menu has to open at once: a few threads
    // for a moment, keeping small surfaces inline to avoid spawn overhead.
    if threads <= 1 {
        for (y, row_out) in out.chunks_mut(line).enumerate() {
            row(y as i32, row_out);
        }
        return;
    }
    // Handed out in thin strips: rows with small panes are all edge, and cost several times more.
    const STRIP: usize = 12;
    let strips = std::sync::Mutex::new(out.chunks_mut(line * STRIP).enumerate());
    std::thread::scope(|t| {
        for _ in 0..threads {
            t.spawn(|| loop {
                let next = strips.lock().unwrap().next();
                let Some((k, rows)) = next else { break };
                rows.chunks_mut(line).enumerate().for_each(|(i, r)| row((k * STRIP + i) as i32, r));
            });
        }
    });
    drop(strips);
}

/// The pane of the Settings window's sidebar (settings_nav.slint) in a window of this size: x, y,
/// width, height, corner radius. On the right when the window reads from there; `under` is where the
/// window's parts start, below its title bar.
pub fn sidebar(w: i32, h: i32, scale: f32, right: bool, under: f32) -> (f32, f32, f32, f32, f32) {
    let (gap, wide) = (8.0 * scale, 256.0 * scale);
    (if right { w as f32 - gap - wide } else { gap }, under + gap, wide, h as f32 - under - 2.0 * gap, 20.0 * scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sidebars_glass_stays_at_its_edge_in_any_window() {
        for (w, scale) in [(780, 1.0), (940, 1.0), (1920, 1.15), (2560, 1.5)] {
            let (x, y, wide, tall, _) = sidebar(w, 660, scale, true, 26.0);
            assert!((w as f32 - (x + wide) - 8.0 * scale).abs() < 0.01 && y + tall < 660.0);
            assert_eq!(sidebar(w, 660, scale, false, 26.0).0, 8.0 * scale);
        }
    }

    #[test]
    fn the_field_is_a_distance_with_a_direction() {
        let s = Shape::new(10.0, 10.0, 200.0, 80.0, 24.0);
        let (d, nx, ny) = s.field(110.0, 10.0);
        assert!(d.abs() < 0.01 && nx.abs() < 0.01 && ny < -0.99);
        assert!(s.field(110.0, 50.0).0 < -39.0 && s.field(110.0, 0.0).0 > 9.9);
        // The corner itself is cut, and points up and left.
        let (d, nx, ny) = s.field(10.0, 10.0);
        assert!(d > 5.0 && nx < -0.6 && ny < -0.6);
    }

    /// The pixel at x, y of a window's glass with `back` behind it.
    fn seen(px: &[u8], w: i32, x: i32, y: i32, back: f32) -> Rgb {
        let p = &px[((y * w + x) * 4) as usize..][..4];
        std::array::from_fn(|i| p[i] as f32 / 255.0 + back * (1.0 - p[3] as f32 / 255.0))
    }

    fn look(dark: bool, clear: u8) -> Look {
        Look { dark, solid: false, scale: 1.0, clear: Clear::new(clear), tint: None }
    }

    /// LiteTray's own, then colours from every corner: pure, pale, dark, black and white.
    fn tints() -> Vec<Option<Rgb>> {
        let part = |i: u32| [0.0, 0.3, 1.0][i as usize % 3];
        std::iter::once(None).chain((0..27).map(|i| Some([part(i), part(i / 3), part(i / 9)]))).collect()
    }

    fn lum(c: Rgb) -> f32 {
        luma(c.map(|c| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }))
    }

    /// White text on dark glass, black on light.
    fn contrast(dark: bool, back: Rgb) -> f32 {
        let (ink, b) = (if dark { 1.0 } else { 0.0 }, lum(back));
        (f32::max(ink, b) + 0.05) / (f32::min(ink, b) + 0.05)
    }

    #[test]
    fn text_reads_on_glass_of_every_colour() {
        for tint in tints() {
            for (dark, clear) in [true, false].into_iter().flat_map(|d| [0, 50, 100].map(|c| (d, c))) {
                let look = Look { tint, ..look(dark, clear) };
                let g = look.ground();
                // The cards lie on the ground, thinnest at the clear end (Tone.card in settings_parts.slint).
                let more = look.clear.more();
                let thin = if dark { [0.085 - 0.035 * more, 0.05 - 0.02 * more] } else { [0.66 - 0.34 * more, 0.46 - 0.24 * more] };
                let cards = card(dark, tint).into_iter().zip(thin).map(|(c, a)| contrast(dark, mix(if dark { g.1 } else { g.0 }, c, a))).collect::<Vec<_>>();
                for back in [g.0, g.1, look.bar(), Material::panel(&look).range.0, Material::panel(&look).range.1, Material::float(&look).range.0, Material::float(&look).range.1] {
                    assert!(contrast(dark, back) >= 4.5, "dark {dark}, {clear}, {tint:?}: {}", contrast(dark, back));
                }
                assert!(cards.iter().all(|c| *c >= 4.5), "dark {dark}, {clear}, {tint:?}: {cards:?}");
                assert!((0..3).all(|i| g.0[i] <= g.1[i] + 1e-4), "white behind is never darker than black");
            }
        }
    }

    #[test]
    fn a_picked_colour_shows() {
        let blue = |c: Rgb| c[2] - c[0];
        for dark in [true, false] {
            let own = Look { tint: Some(rgb(0x3D7BFF)), ..look(dark, 50) }.ground();
            let auto = look(dark, 50).ground();
            assert!(blue(own.0) > blue(auto.0) + 0.08 && blue(own.1) > blue(auto.1) + 0.05, "dark {dark}: {own:?}");
        }
    }

    #[test]
    fn a_window_shows_what_is_behind_and_its_text_still_reads() {
        for dark in [true, false] {
            // How much the pane and the window beside it let through, step by step.
            let mut before = [-1.0; 2];
            for clear in [0, 25, 50, 75, 100] {
                let px = window(400, 300, &[(20.0, 20.0, 200.0, 200.0, 16.0)], look(dark, clear));
                assert_eq!(px.len(), 400 * 300 * 4);
                assert!(px.chunks(4).all(|p| p[..3].iter().all(|c| *c <= p[3])), "premultiplied");
                for (i, (x, y)) in [(120, 120), (320, 150)].into_iter().enumerate() {
                    let (black, white) = (seen(&px, 400, x, y, 0.0), seen(&px, 400, x, y, 1.0));
                    let through = luma(white) - luma(black);
                    assert!(through > before[i] + 0.01, "dark {dark} at {x}: {clear} is clearer than the step before");
                    before[i] = through;
                    match clear {
                        0 => assert!(through < 0.01, "dark {dark}: solid"),
                        50 => assert!(through > 0.18, "dark {dark}: lets the screen through"),
                        _ => {}
                    }
                    for back in [black, white] {
                        let c = contrast(dark, back);
                        assert!(c >= 4.5, "dark {dark} at {x}, {clear}: {c}");
                    }
                }
            }
        }
    }

    #[test]
    fn floating_panes_have_no_window_around_them() {
        for (dark, clear) in [true, false].into_iter().flat_map(|d| [0, 50, 100].map(|c| (d, c))) {
            let px = floating(300, 300, &[(10.0, 10.0, 280.0, 130.0, 14.0), (10.0, 160.0, 280.0, 130.0, 14.0)], look(dark, clear));
            assert!(px.chunks(4).all(|p| p[..3].iter().all(|c| *c <= p[3])), "premultiplied");
            // Nothing at all along the window's edge, corners included; only shadow between them.
            for i in 0..300 {
                for (x, y) in [(i, 0), (i, 299), (0, i), (299, i)] {
                    assert!(px[((y * 300 + x) * 4 + 3) as usize] <= 2, "dark {dark}: the edge shows at {x}, {y}");
                }
            }
            assert!(seen(&px, 300, 150, 150, 1.0)[0] > 0.45, "dark {dark}: the gap is open");
            for back in [0.0, 1.0] {
                assert!(contrast(dark, seen(&px, 300, 150, 75, back)) >= 4.5, "dark {dark}, {clear}: reads");
            }
        }
        assert!(floating(60, 40, &[(5.0, 5.0, 30.0, 30.0, 8.0)], Look { solid: true, ..look(true, 50) }).chunks(4).all(|p| p[3] == 255), "solid without a blur");
    }

    #[test]
    fn without_a_blur_it_is_solid_and_the_same_at_every_step() {
        let at = |clear| window(60, 40, &[(5.0, 5.0, 30.0, 30.0, 8.0)], Look { solid: true, ..look(true, clear) });
        assert!(at(50).chunks(4).all(|p| p[3] == 255));
        assert!(at(0) == at(50) && at(100) == at(50));
    }

    #[test]
    fn the_lens_shows_more_and_keeps_the_limits() {
        assert_eq!(Clear::default().percent(), 50);
        assert_eq!(Clear::new(200).percent(), 100);
        assert!(Clear::new(0).lens(true).is_none() && Clear::default().lens(false).is_some());
        for dark in [true, false] {
            for lens in [50, 100].map(|c| Clear::new(c).lens(dark).unwrap()) {
                assert!(lens.through([0.0; 3]).iter().all(|v| v.abs() < 1e-5), "black stays black");
                let white = lens.through([1.0; 3]);
                assert!(white.iter().all(|v| *v <= 1.0 + 1e-5 && *v > 0.93), "white stays white: {white:?}");
            }
        }
    }

    /// Every colour behind stands out from its grey at least as much at every step past the middle as
    /// at the middle (a pale one may lose a hair), and any two things behind stay as far apart, to within a tenth: also a night behind light glass
    /// and a white page behind dark.
    #[test]
    fn clearer_never_shows_less() {
        let apart = |a: Rgb, b: Rgb| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
        // Nights in violet, blue, brown and green, dusk, orange, pages in yellow, blue and rose,
        // white, black and grey.
        let behind = [0x231A3D, 0x101A33, 0x3A2A0C, 0x123A20, 0x6A3F63, 0xE08A55, 0xFFF0C8, 0xD8ECFF, 0xFFD0DA, 0xFFFFFF, 0x000000, 0x808080].map(rgb);
        for (dark, tint) in [true, false].into_iter().flat_map(|d| [None, Some(rgb(0x3D7BFF)), Some(rgb(0xFF5C8A))].map(|t| (d, t))) {
            let seen = |step: u8, c: Rgb| -> Rgb {
                let look = Look { tint, ..look(dark, step) };
                let c = look.clear.lens(dark).map_or(c, |l| l.through(c));
                let r = Material::float(&look).range;
                std::array::from_fn(|i| r.0[i] + (r.1[i] - r.0[i]) * c[i])
            };
            let more = |step: u8, a: Rgb, b: Rgb| apart(seen(step, a), seen(step, b)) / apart(seen(50, a), seen(50, b));
            for step in [60, 75, 90, 100] {
                for (i, c) in behind.into_iter().enumerate() {
                    if i < 9 {
                        assert!(more(step, c, [luma(c); 3]) >= 0.97, "dark {dark}, {step}, {tint:?}: {c:?}: {}", more(step, c, [luma(c); 3]));
                    }
                    for other in &behind[i + 1..] {
                        assert!(more(step, c, *other) >= 0.9, "dark {dark}, {step}, {tint:?}: {c:?} beside {other:?}: {}", more(step, c, *other));
                    }
                }
            }
        }
    }

    /// Exact original reference painter retained solely for byte-identical differential testing.
    fn paint_reference(w: i32, h: i32, panes: &[(f32, f32, f32, f32, f32)], look: Look, alone: bool) -> Vec<u8> {
        let Look { dark, solid, scale, .. } = look;
        let base = if alone { ([0.0; 3], [1.0; 3]) } else { look.ground() };
        let m = if alone { Material::float(&look) } else { Material::panel(&look) };
        let fade = |x: f32, y: f32| if alone { smooth(0.0, 9.0 * scale, x.min(y).min(w as f32 - x).min(h as f32 - y)) } else { 1.0 };
        let panes: Vec<Shape> = panes.iter().map(|p| Shape::new(p.0, p.1, p.2, p.3, p.4)).collect();
        let reach = m.shadow_size * 2.2 + m.shadow_y;
        let of = |range: (Rgb, Rgb), back: f32| -> Rgb { std::array::from_fn(|i| range.0[i] * (1.0 - back) + range.1[i] * back) };
        let line = (w * 4) as usize;
        let mut out = vec![0u8; line * h as usize];
        for y in 0..h {
            let py = y as f32 + 0.5;
            let here: Vec<&Shape> = panes.iter().filter(|p| (py - p.cy).abs() < p.hh + reach).collect();
            let row_out = &mut out[y as usize * line..][..line];
            for x in 0..w {
                let px = x as f32 + 0.5;
                let on: Vec<_> = here.iter().filter(|p| (px - p.cx).abs() < p.hw + 1.0).map(|p| (Spot::new(p, px, py, p.field(px, py)), p.hw.min(p.hh))).filter(|(f, _)| cover(f.field.0) > 0.0).collect();
                let open = 1.0 - on.iter().map(|(f, _)| cover(f.field.0)).sum::<f32>().min(1.0);
                let shade: f32 = if open > 0.0 { here.iter().filter(|p| (px - p.cx).abs() < p.hw + reach).map(|p| 1.0 - m.shade_at(p, px, py) * fade(px, py)).product() } else { 1.0 };
                let over = |back: f32| {
                    let ground = if alone { [back; 3] } else { of(base, back) };
                    let mut c = ground.map(|v| v * shade * open);
                    for (f, half) in &on {
                        let b = if solid {
                            m.light(of(m.range, back), *f, *half)
                        } else {
                            let pair = m.light_pair(of(m.range, 0.0), of(m.range, 1.0), *f, *half);
                            if back < 0.5 { pair.0 } else { pair.1 }
                        };
                        c = std::array::from_fn(|i| c[i] + b[i] * cover(f.field.0));
                    }
                    c
                };
                let (c, a) = if solid {
                    (over(solid_ground(dark)), 1.0)
                } else {
                    let (c, w) = (over(0.0), over(1.0));
                    (c, 1.0 - ((0..3).map(|i| w[i] - c[i]).sum::<f32>() / 3.0).clamp(0.0, 1.0))
                };
                let (g, a) = (grain(x, y), (a * 255.0).round() as u8);
                let o = &mut row_out[x as usize * 4..][..4];
                (0..3).for_each(|i| o[i] = ((c[i] * 255.0 + g + 0.5).clamp(0.0, 255.0) as u8).min(a));
                o[3] = a;
            }
        }
        out
    }

    #[test]
    fn optimized_glass_is_byte_identical_to_reference() {
        let cases: &[(&str, i32, i32, Vec<(f32, f32, f32, f32, f32)>, bool)] = &[
            ("zero_panes_win", 120, 80, vec![], false),
            ("zero_panes_float", 120, 80, vec![], true),
            ("sidebar_ltr", 420, 320, vec![sidebar(420, 320, 1.0, false, 0.0)], false),
            ("sidebar_rtl_mt", 480, 320, vec![sidebar(480, 320, 1.5, true, 39.0)], false),
            ("flyout_multi", 360, 420, vec![(10.0, 10.0, 340.0, 180.0, 14.0), (10.0, 200.0, 340.0, 90.0, 14.0), (10.0, 300.0, 200.0, 100.0, 14.0), (220.0, 300.0, 130.0, 100.0, 14.0)], true),
            ("overlapping", 260, 200, vec![(20.0, 20.0, 160.0, 140.0, 16.0), (100.0, 40.0, 140.0, 130.0, 16.0)], false),
        ];
        let looks = [
            Look { dark: true, solid: false, scale: 1.0, clear: Clear::new(50), tint: None },
            Look { dark: false, solid: false, scale: 1.5, clear: Clear::new(100), tint: Some(rgb(0x3D7BFF)) },
            Look { dark: true, solid: false, scale: 1.0, clear: Clear::new(0), tint: Some(rgb(0xFF5C8A)) },
            Look { dark: true, solid: true, scale: 1.25, clear: Clear::new(50), tint: None },
        ];
        for (name, w, h, panes, is_float) in cases {
            for &lk in &looks {
                let got = if *is_float { floating(*w, *h, panes, lk) } else { window(*w, *h, panes, lk) };
                let want = paint_reference(*w, *h, panes, lk, *is_float && !lk.solid);
                assert_eq!(got, want, "pixel mismatch in {name} look={lk:?}");
            }
        }
        // Zero-size guards must never panic.
        let mut empty = [];
        window_into(0, 10, &[], looks[0], &mut empty);
        floating_into(10, 0, &[], looks[0], &mut empty);
    }
}
