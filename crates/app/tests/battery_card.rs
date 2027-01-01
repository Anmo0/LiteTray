//! The battery card's mouse part, drawn in memory: it shows only with a Razer mouse, its keys and
//! its field ask for the right DPI and polling rate, and it fits in every look.
//! With SHOTS=<dir> each look is saved there as a picture, in English and Arabic.
slint::include_modules!();

use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
use slint::platform::{Key, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

const W: usize = 340;
const H: usize = 640;

struct Offscreen(Rc<MinimalSoftwareWindow>);

impl Platform for Offscreen {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn draw(w: &MinimalSoftwareWindow) -> Vec<PremultipliedRgbaColor> {
    let mut px = vec![PremultipliedRgbaColor::default(); W * H];
    slint::platform::update_timers_and_animations();
    w.request_redraw();
    w.draw_if_needed(|r| {
        r.render(&mut px, W);
    });
    px
}

fn click(w: &MinimalSoftwareWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    w.dispatch_event(WindowEvent::PointerMoved { position });
    w.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    w.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
}

fn key(w: &MinimalSoftwareWindow, text: impl Into<slint::SharedString>) {
    let text = text.into();
    w.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    w.dispatch_event(WindowEvent::KeyReleased { text });
}

fn save(px: &[PremultipliedRgbaColor], height: usize, name: &str) {
    let Some(dir) = std::env::var_os("SHOTS") else { return };
    let mut p = resvg::tiny_skia::Pixmap::new(W as u32, height as u32).unwrap();
    for (to, c) in p.data_mut().chunks_exact_mut(4).zip(px) {
        to.copy_from_slice(&[c.red, c.green, c.blue, 255]);
    }
    p.save_png(std::path::Path::new(&dir).join(name)).unwrap();
}

fn row(device: &str, name: &str, level: i32, charging: bool) -> BatteryRow {
    BatteryRow {
        device: device.into(),
        name: name.into(),
        percent: format!("{level}%").into(),
        battery: "\u{E859}".into(),
        status: litetray_core::lang::tr(if charging { "Charging" } else { "On battery" }).into(),
        tint: slint::Color::from_rgb_u8(255, 255, 255),
        level,
        charging,
        low: false,
    }
}

#[test]
fn the_mouse_part() {
    let w = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Offscreen(w.clone()))).unwrap();
    let c = BatteryCard::new().unwrap();
    let asked: Rc<RefCell<Vec<String>>> = Default::default();
    let log = |a: &Rc<RefCell<Vec<String>>>| a.clone();
    let (a, weak) = (log(&asked), c.as_weak());
    c.on_dpi_step(move |up| a.borrow_mut().push(format!("step {up} from {}", weak.unwrap().get_dpi())));
    let a = log(&asked);
    c.on_dpi_picked(move |d| a.borrow_mut().push(format!("pick {d}")));
    let a = log(&asked);
    c.on_rate_picked(move |r| a.borrow_mut().push(format!("rate {r}")));
    c.set_rates(ModelRc::from(Rc::new(VecModel::from(litetray_core::battery::RATES.map(i32::from).to_vec()))));
    let (a, weak) = (log(&asked), c.as_weak());
    c.on_dpi_typed(move |t| {
        a.borrow_mut().push(format!("typed {t}"));
        if let Some(d) = litetray_core::battery::dpi_typed(&t) {
            weak.unwrap().set_dpi(d as i32);
        }
    });
    c.show().unwrap();
    w.dispatch_event(WindowEvent::WindowActiveChanged(true));

    for (lang, ar) in [("en", false), ("ar", true)] {
        litetray_core::lang::set_arabic(ar);
        slint::select_bundled_translation(if ar { "ar" } else { "" }).unwrap();
        c.set_batteries(ModelRc::from(Rc::new(VecModel::from(vec![row("\u{E962}", "Viper V3 Pro", 82, false), row("\u{E7F6}", "Arctis Nova 7", 64, true)]))));
        for style in 0..5 {
            c.set_style(style);
            let tall = |dpi: i32, note: &str| {
                c.set_dpi(dpi);
                c.set_mouse_note(note.into());
                w.set_size(slint::PhysicalSize::new(W as u32, H as u32));
                let px = draw(&w);
                let h = c.get_tall() as usize;
                assert!(h < H, "style {style}: {h} px tall");
                (px, h)
            };
            c.set_rate(0);
            let (_, plain) = tall(0, "");
            let (px, with) = tall(3200, "");
            assert!((80..=110).contains(&(with - plain)), "style {style}: the part is {} px tall", with - plain);
            save(&px, with, &format!("card_{lang}_{style}_no_rate.png"));
            c.set_rate(4000);
            let (px, rated) = tall(3200, "");
            assert!((50..=70).contains(&(rated - with)), "style {style}: the rates are {} px tall", rated - with);
            save(&px, rated, &format!("card_{lang}_{style}.png"));
            // On its glass, over a bright and a dark half.
            let g = litetray_core::glass::floating(W as i32, rated as i32, &[(0.0, 0.0, W as f32, rated as f32, 20.0)], litetray_core::glass::Look { dark: c.get_dark(), solid: false, scale: 1.0, clear: Default::default(), tint: None });
            c.set_glass(slint::Image::from_rgba8_premultiplied(slint::SharedPixelBuffer::clone_from_slice(&g, W as u32, rated as u32)));
            let glass = draw(&w);
            let over: Vec<_> = glass.iter().enumerate().map(|(i, p)| {
                let back = if i % W < W / 2 { 235u32 } else { 30 };
                let mix = |v: u8| (v as u32 + back * (255 - p.alpha as u32) / 255).min(255) as u8;
                PremultipliedRgbaColor { red: mix(p.red), green: mix(p.green), blue: mix(p.blue), alpha: 255 }
            }).collect();
            save(&over, rated, &format!("glass_{lang}_{style}.png"));
            c.set_glass(Default::default());
            asked.borrow_mut().clear();
            click(&w, if ar { 45.0 } else { W as f32 - 45.0 }, rated as f32 - 12.0 - 12.0 - 15.0);
            assert_eq!(*asked.borrow(), ["rate 8000"], "style {style} {lang}");
            let (px, noted) = tall(3200, litetray_core::lang::tr("The mouse didn't answer. Move it and try again."));
            assert!(noted > rated, "style {style}: the note has no line");
            save(&px, noted, &format!("card_{lang}_{style}_note.png"));

            c.set_rate(0);
            // From the reading side: the name, -, the field, +; under them the four usual ones.
            tall(3200, "");
            let at = |x: f32| if ar { W as f32 - x } else { x };
            let (keys, usual) = (with as f32 - 12.0 - 12.0 - 30.0 - 8.0 - 17.0, with as f32 - 12.0 - 12.0 - 15.0);
            asked.borrow_mut().clear();
            click(&w, at(W as f32 - 24.0 - 17.0), keys);
            click(&w, at(W as f32 - 24.0 - 34.0 - 6.0 - 78.0 - 6.0 - 17.0), keys);
            click(&w, at(60.0), usual);
            assert_eq!(*asked.borrow(), ["step true from 3200", "step false from 3200", "pick 400"], "style {style} {lang}");

            // Typing over the number, then letters: the field always ends on the DPI in use.
            for (typed, dpi) in [("850", 850), ("fast", 850)] {
                asked.borrow_mut().clear();
                click(&w, at(W as f32 - 24.0 - 34.0 - 6.0 - 39.0), keys);
                // The press picked the whole number: typing replaces it.
                for ch in typed.chars() {
                    key(&w, ch);
                }
                key(&w, Key::Return);
                assert_eq!((asked.borrow().clone(), c.get_dpi()), (vec![format!("typed {typed}")], dpi), "style {style} {lang}");
                asked.borrow_mut().clear();
                key(&w, Key::Return);
                assert_eq!(*asked.borrow(), [format!("typed {dpi}")], "the field shows the DPI in use");
            }
            // Typed and left without Enter, by a press on the DPI in use: the number comes back.
            tall(400, "");
            click(&w, at(W as f32 - 24.0 - 34.0 - 6.0 - 39.0), keys);
            key(&w, '9');
            click(&w, at(60.0), usual);
            asked.borrow_mut().clear();
            key(&w, Key::Return);
            assert_eq!(*asked.borrow(), ["typed 400"], "style {style} {lang}");
        }
    }
}
