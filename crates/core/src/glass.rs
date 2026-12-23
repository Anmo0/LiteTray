//! Glass: a pane that bends the picture behind it, on the CPU, for a pane that is painted a few
//! times and then stands still.
//!
//! The pane is flat in the middle and curves down near its outline, so close to the edge the
//! picture behind is pulled in from elsewhere, squeezed, and split a little into its colours. On
//! top lie the light: a thin rim that follows the direction of the light around the corners, a
//! glow on the side facing away from it, and a shadow underneath.
//!
//! The optics (bevel profile, continuous corners, order of the light layers, and the starting
//! values of the materials) are adapted from the shader of rust-glass by Mohammad Amara,
//! https://github.com/MasterKPG/rust-glass, MIT licensed: see THIRD_PARTY.md.

pub type Rgb = [f32; 3];

pub fn luma(c: Rgb) -> f32 {
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn vibrance(c: Rgb, s: f32) -> Rgb {
    let l = luma(c);
    c.map(|v| (l + (v - l) * s).clamp(0.0, 1.0))
}

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn rgb(c: u32) -> Rgb {
    [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.0)
}

/// Colours in 0..1, one pixel for `cell` screen pixels each way.
#[derive(Clone)]
struct Image {
    w: i32,
    h: i32,
    cell: f32,
    px: Vec<Rgb>,
}

impl Image {
    /// The colour at a point in screen pixels from the corner; outside, the nearest edge.
    fn at(&self, x: f32, y: f32) -> Rgb {
        let fx = (x / self.cell - 0.5).clamp(0.0, (self.w - 1) as f32);
        let fy = (y / self.cell - 0.5).clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (fx as usize, fy as usize);
        let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
        let w = self.w as usize;
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(self.h as usize - 1));
        let (a, b, c, d) = (&self.px[y0 * w + x0], &self.px[y0 * w + x1], &self.px[y1 * w + x0], &self.px[y1 * w + x1]);
        std::array::from_fn(|i| (a[i] * (1.0 - tx) + b[i] * tx) * (1.0 - ty) + (c[i] * (1.0 - tx) + d[i] * tx) * ty)
    }

    /// Averaged down `n` times each way.
    fn shrink(&self, n: i32) -> Image {
        let (w, h) = ((self.w / n).max(1), (self.h / n).max(1));
        let mut px = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let (mut s, mut k) = ([0f32; 3], 0f32);
                for yy in y * n..((y + 1) * n).min(self.h) {
                    for p in &self.px[(yy * self.w + x * n) as usize..(yy * self.w + ((x + 1) * n).min(self.w)) as usize] {
                        (0..3).for_each(|i| s[i] += p[i]);
                        k += 1.0;
                    }
                }
                px.push(s.map(|v| v / k.max(1.0)));
            }
        }
        Image { w, h, cell: self.cell * n as f32, px }
    }

    /// Three box blurs each way: close to a Gaussian of `sigma` screen pixels.
    fn blurred(mut self, sigma: f32) -> Image {
        let r = (((sigma / self.cell).powi(2) * 4.0 + 1.0).sqrt() - 1.0) / 2.0;
        if r < 0.3 {
            return self;
        }
        for _ in 0..3 {
            box_blur(&mut self.px, self.w as usize, self.h as usize, 1, self.w as usize, r);
            box_blur(&mut self.px, self.h as usize, self.w as usize, self.w as usize, 1, r);
        }
        self
    }
}

/// A box blur of `rows` lines of `len` pixels, `step` apart, the lines `next` apart. A running
/// sum, so the radius (which may be a fraction) costs nothing.
fn box_blur(v: &mut [Rgb], len: usize, rows: usize, step: usize, next: usize, r: f32) {
    let (whole, part) = (r as usize, r.fract());
    let k = 1.0 / (2.0 * r + 1.0);
    let mut line = vec![[0f32; 3]; len];
    for row in 0..rows {
        for (i, o) in line.iter_mut().enumerate() {
            *o = v[row * next + i * step];
        }
        let at = |i: isize| line[i.clamp(0, len as isize - 1) as usize];
        let mut sum = [0f32; 3];
        for j in -(whole as isize)..=whole as isize {
            let p = at(j);
            (0..3).for_each(|c| sum[c] += p[c]);
        }
        for i in 0..len {
            let (a, b) = (at(i as isize - whole as isize - 1), at(i as isize + whole as isize + 1));
            v[row * next + i * step] = std::array::from_fn(|c| (sum[c] + (a[c] + b[c]) * part) * k);
            let out = at(i as isize - whole as isize);
            (0..3).for_each(|c| sum[c] += b[c] - out[c]);
        }
    }
}

/// The screen behind the glass: nearly sharp for the rim, soft for the body, and very soft for
/// the light it gives off.
pub struct Scene {
    crisp: Image,
    soft: Image,
    wide: Image,
}

impl Scene {
    /// `px` (0xRRGGBB) is the screen shrunk by `cell` each way. None for an all-black picture:
    /// what Windows gives for a game that owns the screen or for protected video.
    pub fn new(w: i32, h: i32, cell: i32, px: &[u32], blur: f32) -> Option<Scene> {
        if w <= 0 || h <= 0 || px.len() != (w * h) as usize || px.iter().all(|p| p & 0xFFFFFF == 0) {
            return None;
        }
        let img = Image { w, h, cell: cell as f32, px: px.iter().map(|p| rgb(*p)).collect() };
        let wide = img.shrink((16 / cell).max(1)).blurred(blur.max(12.0) * 2.5);
        Some(Scene { soft: img.clone().blurred(blur), crisp: img.blurred((blur * 0.22).max(cell as f32 * 0.8)), wide })
    }

    /// One colour everywhere: for a screen that can't be read.
    pub fn plain(c: u32) -> Scene {
        let i = Image { w: 1, h: 1, cell: 1.0, px: vec![rgb(c)] };
        Scene { crisp: i.clone(), soft: i.clone(), wide: i }
    }

    /// How bright the screen is behind a rectangle, 0 to 1.
    pub fn brightness(&self, x: i32, y: i32, w: i32, h: i32) -> f32 {
        let n = 8;
        let sum: f32 = (0..n * n).map(|i| luma(self.soft.at(x as f32 + (i % n) as f32 / (n - 1) as f32 * w as f32, y as f32 + (i / n) as f32 / (n - 1) as f32 * h as f32))).sum();
        sum / (n * n) as f32
    }

    /// Lays soft coloured light over the scene: a little on any scene, most of it on one with no
    /// colour of its own. Glass over a flat dark window has nothing to show otherwise.
    pub fn light_up(&mut self, accent: u32, dark: bool) {
        let n = self.wide.px.len() as f32;
        let colour = self.wide.px.iter().map(|c| c.iter().fold(0f32, |a, b| a.max(*b)) - c.iter().fold(1f32, |a, b| a.min(*b))).sum::<f32>() / n;
        let dull = 1.0 - smooth(0.02, 0.15, colour);
        let a = lamp(accent);
        for i in [&mut self.crisp, &mut self.soft, &mut self.wide] {
            for k in 0..i.px.len() {
                let (x, y) = ((k as i32 % i.w) as f32 / i.w as f32, (k as i32 / i.w) as f32 / i.h as f32);
                let (l, strength) = aurora(x, y, a);
                let c = i.px[k];
                i.px[k] = if dark {
                    // Light adds to a dark scene; a white one it colours instead, like a gel.
                    let gel = dull * 0.64 * smooth(0.25, 0.9, luma(c));
                    let g = mix(a, l, strength * 0.9);
                    std::array::from_fn(|j| (c[j] + l[j] * (0.10 + 0.62 * dull) * (1.0 - c[j])) * (1.0 - gel * (1.0 - g[j])))
                } else {
                    mix(c, l.map(|v| 0.45 + v * 0.55), strength * (0.10 + 0.55 * dull))
                };
            }
        }
    }
}

/// The accent colour made vivid enough to be a light: Windows' own is often a dull grey-blue.
fn lamp(accent: u32) -> Rgb {
    let c = rgb(accent);
    let (hi, lo) = (c.iter().fold(0f32, |a, b| a.max(*b)), c.iter().fold(1f32, |a, b| a.min(*b)));
    if hi - lo < 0.04 {
        return [0.25, 0.48, 1.0];
    }
    // Full brightness, at least 70% saturated.
    let s = ((hi - lo) / hi).max(0.70);
    c.map(|v| 1.0 - s * (hi - v) / (hi - lo))
}

/// Three soft lights: the accent, a warmer neighbour, a cooler one. x and y run from 0 to 1.
fn aurora(x: f32, y: f32, a: Rgb) -> (Rgb, f32) {
    let warm = [(a[0] * 0.5 + 0.55).min(1.0), a[1] * 0.35 + 0.08, (a[2] * 0.6 + 0.30).min(1.0)];
    let cool = [a[0] * 0.15, (a[1] * 0.4 + 0.50).min(1.0), (a[2] * 0.5 + 0.40).min(1.0)];
    let near = |cx: f32, cy: f32, r: f32| (1.0 - ((x - cx).hypot((y - cy) * 0.8) / r).min(1.0)).powf(1.6);
    let l = [near(0.10, 0.08, 0.80), near(0.92, 0.18, 0.72), near(0.55, 1.05, 0.70)];
    (std::array::from_fn(|k| (a[k] * l[0] + warm[k] * l[1] + cool[k] * l[2]).min(1.0)), (l[0] + l[1] + l[2]).min(1.0))
}

/// Where a pane lies, in screen pixels from the scene's corner.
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
}

/// How much of a pixel at distance `d` the shape covers.
pub fn cover(d: f32) -> f32 {
    smooth(0.72, -0.72, d)
}

#[derive(Clone, Copy, Debug)]
pub struct Material {
    /// How far the curved edge pulls the picture inwards, and how wide that edge is.
    pub refraction: f32,
    pub depth: f32,
    /// A thin ring at the very outline that bends the other way.
    pub outer: f32,
    pub outer_depth: f32,
    /// How far red and blue part at the edge, as a share of the bend.
    pub dispersion: f32,
    /// The brightness behind is moved into this range, so the text reads.
    pub range: (f32, f32),
    pub saturation: f32,
    pub rim: f32,
    pub glow: f32,
    /// The light that gathers inside the far edge, below and to the right.
    pub halo: f32,
    /// How much of the sharp picture shows at the rim, 0 to 1.
    pub clarity: f32,
    pub shade: f32,
    pub shadow: f32,
    pub shadow_size: f32,
    pub shadow_y: f32,
    pub dark: bool,
    pub scale: f32,
}

impl Material {
    /// Small panes over anything: the notices.
    pub fn notice(dark: bool, scale: f32) -> Material {
        Material {
            refraction: 30.0 * scale,
            depth: 20.0 * scale,
            outer: 4.0 * scale,
            outer_depth: 5.0 * scale,
            dispersion: 0.16,
            range: if dark { (0.075, 0.45) } else { (0.60, 1.0) },
            saturation: 1.6,
            rim: if dark { 0.80 } else { 0.95 },
            glow: 0.20,
            halo: 0.30,
            clarity: 1.0,
            shade: 0.10,
            shadow: if dark { 0.42 } else { 0.24 },
            shadow_size: 17.0 * scale,
            shadow_y: 7.0 * scale,
            dark,
            scale,
        }
    }

    /// Large panes inside the Settings window.
    pub fn panel(dark: bool, scale: f32) -> Material {
        Material {
            refraction: 40.0 * scale,
            depth: 24.0 * scale,
            range: if dark { (0.045, 0.30) } else { (0.76, 1.0) },
            shadow: if dark { 0.34 } else { 0.14 },
            // Many panes side by side: a strong inner light would read as dirt along every edge.
            glow: 0.05,
            halo: 0.10,
            // Lines of text behind a long edge turn into teeth when they stay sharp.
            clarity: 0.35,
            ..Material::notice(dark, scale)
        }
    }

    /// The bend at `depth` pixels inside the outline, along the outward direction.
    fn lens(&self, depth: f32) -> f32 {
        self.outer * bevel(depth / self.outer_depth) - self.refraction * bevel(depth / self.depth)
    }

    /// The picture as seen through the pane, before any light on it.
    pub fn body(&self, s: &Scene, x: f32, y: f32, f: (f32, f32, f32)) -> Rgb {
        let (d, nx, ny) = f;
        let depth = (-d).max(0.0);
        let mut c = if depth < self.depth {
            let shift = self.lens(depth);
            // The rim of a pane stays clearer than its body.
            let clear = self.clarity * (1.0 - smooth(0.0, self.depth, depth));
            // Light leaves the body on the far side, so there the colours part the other way.
            let part = self.dispersion * if nx * LIGHT.0 + ny * LIGHT.1 < 0.0 { -0.7 } else { 1.0 };
            let see = |k: f32| {
                let (px, py) = (x + nx * shift * k, y + ny * shift * k);
                mix(s.soft.at(px, py), s.crisp.at(px, py), clear)
            };
            let (r, g, b) = (see(1.0 + part), see(1.0), see(1.0 - part));
            let c = [r[0], g[1], b[2]];
            // Light from the surroundings spills onto the edge.
            let out = self.depth * 0.8 + 6.0 * self.scale;
            mix(c, vibrance(s.wide.at(x + nx * out, y + ny * out), 1.5), 0.20 * (-depth / (self.depth * 0.8)).exp())
        } else {
            s.soft.at(x, y)
        };
        c = vibrance(c, self.saturation);
        // On dark glass the darker tones come through almost as they are and only the bright
        // ones are held back; on light glass it's an even range.
        c.map(|v| self.range.0 + tone(v, self.dark, 1.8) * (self.range.1 - self.range.0))
    }

    /// The light on the pane, over whatever has been drawn on its body.
    pub fn light(&self, mut c: Rgb, f: (f32, f32, f32), half: f32) -> Rgb {
        let (d, nx, ny) = f;
        let depth = (-d).max(0.0);
        let facing = nx * LIGHT.0 + ny * LIGHT.1;
        let (near, far) = (facing.max(0.0), (-facing).max(0.0));
        let body = (half * 0.95).min(40.0 * self.scale).max(1.0);
        // The flat middle, most of a large pane: no light reaches it.
        if depth >= body.max(self.depth * 0.55) {
            return c;
        }
        let e = 1.0 - smooth(0.0, body, depth);
        c = c.map(|v| v * (1.0 - self.shade * e * e * near));
        c = mix(c, [1.0; 3], self.glow * e * e * far);
        // Where the surface turns away it is a shade darker on light glass, lighter on dark.
        let band = 1.0 - smooth(0.0, (self.depth * 0.55).max(2.0), depth);
        c = mix(c, if self.dark { [1.0; 3] } else { [0.0; 3] }, band * band * if self.dark { 0.07 } else { 0.06 });
        // The rim: a fine line that fades into the body, brightest towards the light and, a bit
        // less, across from it.
        let gauss = |x: f32| (-x * x).exp();
        let rw = (0.85 * self.scale).max(0.9);
        // Further in, nothing of the rim is left to see (under half a step of 255).
        if depth > rw * 20.0 {
            return c;
        }
        let line = gauss((depth - rw * 0.55) / (rw * 0.68));
        let soft = (-depth / (rw * 3.2)).exp();
        let dir = near.powf(1.6) + 0.85 * far.powf(1.2);
        let key = 0.26 + 0.74 * dir.min(1.0);
        let halo = (-depth / (2.4 * self.scale)).exp() * self.halo * smooth(0.0, 0.5, far);
        let colour = mix([1.0; 3], vibrance(c, 1.4).map(|v| (v * 1.5 + 0.15).min(1.0)), 0.25);
        mix(c, colour, self.rim * (key * (0.62 * line + 0.38 * soft) + dir * halo))
    }

    /// How dark the shadow is at a point, on the ground around the pane.
    pub fn shade_at(&self, shape: &Shape, x: f32, y: f32) -> f32 {
        let (d, ..) = shape.field(x, y - self.shadow_y);
        let (near, ..) = shape.field(x, y);
        let soft = 1.0 / (1.0 + (d / (self.shadow_size * 0.38)).exp());
        self.shadow * soft + 0.16 * (-near.max(0.0) / (1.4 * self.scale)).exp()
    }
}

/// Lifts the darker tones by a curve of strength `k`, on dark glass only.
fn tone(v: f32, dark: bool, k: f32) -> f32 {
    if dark { (1.0 - (-v * k).exp()) / (1.0 - (-k).exp()) } else { v }
}

/// Towards the light: up and a little left.
const LIGHT: (f32, f32) = (-0.45, -0.893);

/// A quarter circle: 1 at the rim, falling steeply to 0 where the curved part ends.
fn bevel(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - (1.0 - u * u).max(0.0).sqrt()
}

/// Noise of under one step of 255, so soft gradients show no bands.
pub fn grain(x: i32, y: i32) -> f32 {
    let h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    ((h ^ h >> 15).wrapping_mul(0x2C1B_3C6D) >> 24) as f32 / 255.0 - 0.5
}

/// The glass of a window (Settings, the menu), as RGB bytes: the scene seen softly through the whole window,
/// with thick panes (x, y, w, h, radius) on it.
pub fn window(s: &Scene, w: i32, h: i32, panes: &[(f32, f32, f32, f32, f32)], dark: bool, scale: f32) -> Vec<u8> {
    let base = if dark { (0.045, 0.43) } else { (0.62, 1.0) };
    let m = Material::panel(dark, scale);
    let panes: Vec<Shape> = panes.iter().map(|p| Shape::new(p.0, p.1, p.2, p.3, p.4)).collect();
    let reach = m.shadow_size * 2.2 + m.shadow_y;
    let row = |y: i32, out: &mut [u8]| {
        let py = y as f32 + 0.5;
        let here: Vec<&Shape> = panes.iter().filter(|p| (py - p.cy).abs() < p.hh + reach).collect();
        for x in 0..w {
            let px = x as f32 + 0.5;
            let mut c = [0.0; 3];
            let mut open = 1.0;
            for p in here.iter().filter(|p| (px - p.cx).abs() < p.hw + 1.0) {
                let f = p.field(px, py);
                let a = cover(f.0);
                if a > 0.0 {
                    let b = m.light(m.body(s, px, py, f), f, p.hw.min(p.hh));
                    c = std::array::from_fn(|i| c[i] + b[i] * a);
                    open -= a;
                }
            }
            if open > 0.0 {
                // The panes' shadows, on what lies between them.
                let shade: f32 = here.iter().filter(|p| (px - p.cx).abs() < p.hw + reach).map(|p| 1.0 - m.shade_at(p, px, py)).product();
                let g = vibrance(s.soft.at(px, py), 1.5).map(|v| base.0 + tone(v, dark, 1.2) * (base.1 - base.0));
                c = std::array::from_fn(|i| c[i] + g[i] * shade * open);
            }
            let g = grain(x, y);
            for i in 0..3 {
                out[x as usize * 3 + i] = (c[i] * 255.0 + g + 0.5).clamp(0.0, 255.0) as u8;
            }
        }
    };
    // A maximized window is millions of pixels, and the menu has to open at once: a few threads
    // for a moment.
    let line = (w * 3) as usize;
    let mut out = vec![0u8; line * h as usize];
    let threads = if w * h > 100_000 { std::thread::available_parallelism().map_or(1, |n| n.get().clamp(1, 6)) } else { 1 };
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
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stripes(w: i32, h: i32) -> Vec<u32> {
        (0..w * h).map(|i| if i % w / 8 % 2 == 0 { 0xF0F0F0 } else { 0x101010 }).collect()
    }

    #[test]
    fn a_black_capture_is_no_scene() {
        assert!(Scene::new(4, 4, 2, &[0xFF000000; 16], 4.0).is_none());
        assert!(Scene::new(4, 4, 2, &[0; 3], 4.0).is_none());
    }

    #[test]
    fn a_blur_keeps_the_average_and_flattens() {
        let i = Image { w: 64, h: 16, cell: 1.0, px: stripes(64, 16).iter().map(|p| rgb(*p)).collect() };
        let mean = |i: &Image| i.px.iter().map(|c| c[0]).sum::<f32>() / i.px.len() as f32;
        let before = mean(&i);
        let b = i.blurred(12.0);
        assert!((mean(&b) - before).abs() < 0.03);
        assert!((b.at(20.0, 8.0)[0] - b.at(28.0, 8.0)[0]).abs() < 0.12);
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

    #[test]
    fn the_edge_bends_and_the_middle_does_not() {
        // A step from dark to light: at the edge the glass shows it from further inside.
        let px: Vec<u32> = (0..200 * 60).map(|i| if i % 200 < 30 { 0x000000 } else { 0xFFFFFF }).collect();
        let s = Scene::new(200, 60, 1, &px, 1.0).unwrap();
        let shape = Shape::new(20.0, 5.0, 160.0, 50.0, 16.0);
        let m = Material::notice(true, 1.0);
        let at = |x: f32| luma(m.body(&s, x, 30.0, shape.field(x, 30.0)));
        assert!(at(21.5) > at(100.0) * 0.8, "bent: {} {}", at(21.5), at(100.0));
        assert!((at(100.0) - m.range.1).abs() < 0.02);
    }

    #[test]
    fn dull_scenes_get_light_and_colourful_ones_stay() {
        let colour = |s: &Scene| s.soft.px.iter().map(|c| c.iter().fold(0f32, |a, b| a.max(*b)) - c.iter().fold(1f32, |a, b| a.min(*b))).fold(0f32, f32::max);
        for c in [0x202020u32, 0xFFFFFF, 0x0A0A0A] {
            for accent in [0x4F5480, 0x000000, 0x0078D4] {
                for dark in [true, false] {
                    let mut s = Scene::new(40, 30, 4, &[c; 1200], 8.0).unwrap();
                    s.light_up(accent, dark);
                    assert!(colour(&s) > 0.2, "{c:x} {accent:x} {dark} {}", colour(&s));
                }
            }
        }
        let mut s = Scene::new(40, 30, 4, &[0xC03020; 1200], 8.0).unwrap();
        s.light_up(0x0078D4, true);
        let c = s.soft.at(80.0, 60.0);
        assert!(c[0] > c[2] + 0.4, "{c:?}");
    }
}
