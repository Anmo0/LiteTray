//! Glass panes, painted see-through: the app has Windows blur what lies behind a window, live, and
//! lays these pictures over it. They hold what the blur alone doesn't give: the glass's own tone,
//! so text reads over anything, the thick panes, and their light: a thin rim that follows the
//! direction of the light around the corners, a glow on the side facing away from it, a shadow.
//!
//! The continuous corners, the order of the light layers and the starting values of the materials
//! are adapted from the shader of rust-glass by Mohammad Amara,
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
}

/// How much of a pixel at distance `d` the shape covers.
pub fn cover(d: f32) -> f32 {
    smooth(0.72, -0.72, d)
}

#[derive(Clone, Copy, Debug)]
pub struct Material {
    /// How wide its curved edge is.
    pub depth: f32,
    /// What it makes of black and of white behind it, so the text reads over both.
    pub range: (f32, f32),
    pub rim: f32,
    pub glow: f32,
    /// The light that gathers inside the far edge, below and to the right.
    pub halo: f32,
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
            depth: 20.0 * scale,
            range: if dark { (0.075, 0.45) } else { (0.60, 1.0) },
            rim: if dark { 0.80 } else { 0.95 },
            glow: 0.20,
            halo: 0.30,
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
            depth: 24.0 * scale,
            range: if dark { (0.045, 0.30) } else { (0.76, 1.0) },
            shadow: if dark { 0.34 } else { 0.14 },
            // Many panes side by side: a strong inner light would read as dirt along every edge.
            glow: 0.05,
            halo: 0.10,
            ..Material::notice(dark, scale)
        }
    }

    /// The panes of the menu and the battery card, each on its own over anything: lighter than those
    /// of Settings, which have a window's tone around them (owner, 2026-12-27: too dark; then: see
    /// more through them). As clear as white text over a white page allows.
    pub fn float(dark: bool, scale: f32) -> Material {
        Material { range: if dark { (0.07, 0.455) } else { (0.56, 1.0) }, ..Material::panel(dark, scale) }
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

const LIGHT: (f32, f32) = (-0.45, -0.893);

/// Noise of under one step of 255, so soft gradients show no bands.
pub fn grain(x: i32, y: i32) -> f32 {
    let h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    ((h ^ h >> 15).wrapping_mul(0x2C1B_3C6D) >> 24) as f32 / 255.0 - 0.5
}

/// The glass of a window (Settings), to lay over the live blur: premultiplied RGBA
/// bytes, with thick panes (x, y, w, h, radius) on it. `solid` when there is no blur under it.
pub fn window(w: i32, h: i32, panes: &[(f32, f32, f32, f32, f32)], dark: bool, solid: bool, scale: f32) -> Vec<u8> {
    paint(w, h, panes, dark, solid, scale, false)
}

/// Panes that stand alone (the menu, the battery card): between them there is nothing but their
/// shadows, no window to see. `solid` as in `window`, with a window's ground.
pub fn floating(w: i32, h: i32, panes: &[(f32, f32, f32, f32, f32)], dark: bool, solid: bool, scale: f32) -> Vec<u8> {
    paint(w, h, panes, dark, solid, scale, !solid)
}

fn paint(w: i32, h: i32, panes: &[(f32, f32, f32, f32, f32)], dark: bool, solid: bool, scale: f32, alone: bool) -> Vec<u8> {
    // Alone, what is behind shows as it is.
    let base = if alone { (0.0, 1.0) } else if dark { (0.045, 0.43) } else { (0.62, 1.0) };
    // A breath of blue in the dark, as in the app's cards.
    let tone = if dark { [0.95, 1.0, 1.25] } else { [1.0; 3] };
    let m = if alone { Material::float(dark, scale) } else { Material::panel(dark, scale) };
    // A shadow cut off at the window's edge would show that edge.
    let fade = |x: f32, y: f32| if alone { smooth(0.0, 9.0 * scale, x.min(y).min(w as f32 - x).min(h as f32 - y)) } else { 1.0 };
    let panes: Vec<Shape> = panes.iter().map(|p| Shape::new(p.0, p.1, p.2, p.3, p.4)).collect();
    let reach = m.shadow_size * 2.2 + m.shadow_y;
    let of = |range: (f32, f32), back: f32| tone.map(|t| (range.0 * t).min(1.0) * (1.0 - back) + range.1 * back);
    let row = |y: i32, out: &mut [u8]| {
        let py = y as f32 + 0.5;
        let here: Vec<&Shape> = panes.iter().filter(|p| (py - p.cy).abs() < p.hh + reach).collect();
        for x in 0..w {
            let px = x as f32 + 0.5;
            let on: Vec<_> = here.iter().filter(|p| (px - p.cx).abs() < p.hw + 1.0).map(|p| (p.field(px, py), p.hw.min(p.hh))).filter(|(f, _)| cover(f.0) > 0.0).collect();
            let open = 1.0 - on.iter().map(|(f, _)| cover(f.0)).sum::<f32>().min(1.0);
            // The panes' shadows, on what lies between them.
            let shade: f32 = if open > 0.0 { here.iter().filter(|p| (px - p.cx).abs() < p.hw + reach).map(|p| 1.0 - m.shade_at(p, px, py) * fade(px, py)).product() } else { 1.0 };
            let over = |back: f32| {
                let ground = if alone { [back; 3] } else { of(base, back) };
                let mut c = ground.map(|v| v * shade * open);
                for (f, half) in &on {
                    let b = m.light(of(m.range, back), *f, *half);
                    c = std::array::from_fn(|i| c[i] + b[i] * cover(f.0));
                }
                c
            };
            // Over black it is the glass's own light; what white behind adds is what it lets through.
            let (c, a) = if solid {
                (over(if dark { 0.12 } else { 0.85 }), 1.0)
            } else {
                let (c, w) = (over(0.0), over(1.0));
                (c, 1.0 - ((0..3).map(|i| w[i] - c[i]).sum::<f32>() / 3.0).clamp(0.0, 1.0))
            };
            let (g, a) = (grain(x, y), (a * 255.0).round() as u8);
            let o = &mut out[x as usize * 4..][..4];
            (0..3).for_each(|i| o[i] = ((c[i] * 255.0 + g + 0.5).clamp(0.0, 255.0) as u8).min(a));
            o[3] = a;
        }
    };
    // A maximized window is millions of pixels, and the menu has to open at once: a few threads
    // for a moment.
    let line = (w * 4) as usize;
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

/// The pane of the Settings window's sidebar (settings_nav.slint) in a window of this size: x, y,
/// width, height, corner radius. On the right when the window reads from there.
pub fn sidebar(w: i32, h: i32, scale: f32, right: bool) -> (f32, f32, f32, f32, f32) {
    let (gap, wide) = (8.0 * scale, 256.0 * scale);
    (if right { w as f32 - gap - wide } else { gap }, gap, wide, h as f32 - 2.0 * gap, 20.0 * scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sidebars_glass_stays_at_its_edge_in_any_window() {
        for (w, scale) in [(780, 1.0), (940, 1.0), (1920, 1.15), (2560, 1.5)] {
            let (x, y, wide, tall, _) = sidebar(w, 660, scale, true);
            assert!((w as f32 - (x + wide) - 8.0 * scale).abs() < 0.01 && y + tall < 660.0);
            assert_eq!(sidebar(w, 660, scale, false).0, 8.0 * scale);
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

    #[test]
    fn a_window_shows_what_is_behind_and_its_text_still_reads() {
        let lum = |c: Rgb| luma(c.map(|c| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }));
        for dark in [true, false] {
            let px = window(400, 300, &[(20.0, 20.0, 200.0, 200.0, 16.0)], dark, false, 1.0);
            assert_eq!(px.len(), 400 * 300 * 4);
            assert!(px.chunks(4).all(|p| p[..3].iter().all(|c| *c <= p[3])), "premultiplied");
            // In the pane, and on the window beside it.
            for (x, y) in [(120, 120), (320, 150)] {
                let (black, white) = (seen(&px, 400, x, y, 0.0), seen(&px, 400, x, y, 1.0));
                assert!(luma(white) - luma(black) > 0.2, "dark {dark}: lets the screen through");
                for back in [black, white] {
                    let (ink, b) = (if dark { 1.0 } else { 0.0 }, lum(back));
                    let contrast = (f32::max(ink, b) + 0.05) / (f32::min(ink, b) + 0.05);
                    assert!(contrast >= 4.5, "dark {dark} at {x}: {contrast}");
                }
            }
        }
    }

    #[test]
    fn floating_panes_have_no_window_around_them() {
        let lum = |c: Rgb| luma(c.map(|c| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }));
        for dark in [true, false] {
            let px = floating(300, 300, &[(10.0, 10.0, 280.0, 130.0, 14.0), (10.0, 160.0, 280.0, 130.0, 14.0)], dark, false, 1.0);
            assert!(px.chunks(4).all(|p| p[..3].iter().all(|c| *c <= p[3])), "premultiplied");
            // Nothing at all along the window's edge, corners included; only shadow between them.
            for i in 0..300 {
                for (x, y) in [(i, 0), (i, 299), (0, i), (299, i)] {
                    assert!(px[((y * 300 + x) * 4 + 3) as usize] <= 2, "dark {dark}: the edge shows at {x}, {y}");
                }
            }
            assert!(seen(&px, 300, 150, 150, 1.0)[0] > 0.45, "dark {dark}: the gap is open");
            for back in [seen(&px, 300, 150, 75, 0.0), seen(&px, 300, 150, 75, 1.0)] {
                let (ink, b) = (if dark { 1.0 } else { 0.0 }, lum(back));
                assert!((f32::max(ink, b) + 0.05) / (f32::min(ink, b) + 0.05) >= 4.5, "dark {dark}: reads");
            }
        }
        assert!(floating(60, 40, &[(5.0, 5.0, 30.0, 30.0, 8.0)], true, true, 1.0).chunks(4).all(|p| p[3] == 255), "solid without a blur");
    }

    #[test]
    fn without_a_blur_it_is_solid() {
        assert!(window(60, 40, &[(5.0, 5.0, 30.0, 30.0, 8.0)], true, true, 1.0).chunks(4).all(|p| p[3] == 255));
    }
}
