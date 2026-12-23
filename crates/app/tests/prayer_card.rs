//! The prayer card on a countdown's tick: only the changed areas are drawn again, and the card
//! must come out as if it were drawn whole. (A see-through Path is drawn once per changed area,
//! so where two overlap it came out twice as strong: a box around the countdowns.)
slint::include_modules!();

use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::ComponentHandle;
use std::rc::Rc;

struct Offscreen(Rc<MinimalSoftwareWindow>);

impl Platform for Offscreen {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn draw(w: &MinimalSoftwareWindow, buffer: &mut [PremultipliedRgbaColor], kind: RepaintBufferType) {
    slint::platform::update_timers_and_animations();
    w.request_redraw();
    w.draw_if_needed(|r| {
        r.set_repaint_buffer_type(kind);
        r.render(buffer, 420);
    });
}

#[test]
fn a_tick_draws_the_same_card_as_a_full_repaint() {
    let w = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
    slint::platform::set_platform(Box::new(Offscreen(w.clone()))).unwrap();
    let c = PrayerCard::new().unwrap();
    c.show().unwrap();
    w.set_size(slint::PhysicalSize::new(420, 700));
    c.set_next_name("Asr".into());
    c.set_widest("0h 00m 00s".into());
    let blank = || vec![PremultipliedRgbaColor::default(); 420 * 700];
    // Not the timeline: the smoothed edge of its moving gold arc does change from tick to tick.
    for style in [0, 2] {
        c.set_style(style);
        let (mut ticked, mut whole) = (blank(), blank());
        draw(&w, &mut ticked, RepaintBufferType::NewBuffer);
        for s in [38, 37, 36] {
            c.set_adhan_in(format!("34m {s}s").into());
            c.set_iqama_in(format!("1h 14m {s}s").into());
            c.set_progress(0.9 - s as f32 / 1000.0);
            draw(&w, &mut ticked, RepaintBufferType::ReusedBuffer);
        }
        draw(&w, &mut whole, RepaintBufferType::NewBuffer);
        let off = ticked.iter().zip(&whole).filter(|(a, b)| a.green.abs_diff(b.green) > 4).count();
        assert!(off == 0, "style {style}: {off} pixels differ after a tick");
    }
}
