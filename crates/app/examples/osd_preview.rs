//! Shows sample notices on the notice monitor (a BenQ/ZOWIE screen if there is one), to look
//! at the design. "Brightness 60%" shows a level, "Microphone muted" a warning, "Sonar|Headset"
//! a second line. `cargo run --example osd_preview -- <look 0-4> "text" ...`
use litetray::{ddc, osd::{Osd, Spot, LOOK_MS}};
use litetray_core::notice::{glyph, Notice, AMBER, BLUE, RED};
use windows::Win32::UI::WindowsAndMessaging::*;

fn main() {
    let style: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).expect("look 0-4");
    let texts: Vec<String> = std::env::args().skip(2).collect();
    let d = ddc::displays();
    let (_, _, rect) = d.iter().find(|(_, gdi, _)| ddc::edid_of_gdi(gdi).is_some_and(|e| e.starts_with("BNQ"))).or(d.first()).cloned().expect("a monitor");
    // Clear of the taskbar.
    let rect = windows::Win32::Foundation::RECT { bottom: rect.bottom - 48, ..rect };
    println!("monitor {} {} {} {}", rect.left, rect.top, rect.right, rect.bottom);
    let osd = Osd::new().unwrap();
    let last = texts.len();
    for (i, t) in texts.into_iter().enumerate() {
        let n = match t.rsplit_once(' ') {
            Some((_, v)) if v.ends_with('%') => Notice::new(glyph::BRIGHTNESS, AMBER, &t).value(v, v.trim_end_matches('%').parse().ok()),
            _ if t.contains("muted") => Notice::new(glyph::MIC_OFF, RED, &t),
            _ => match t.split_once('|') {
                Some((sub, title)) => Notice::new(glyph::SPEAKER, BLUE, title).detail(sub),
                None => Notice::new(glyph::INFO, BLUE, &t),
            },
        };
        osd.show(&n, Spot { style, place: litetray_core::custom::BOTTOM, work: rect, dpi: 96 }, LOOK_MS);
        let end = std::time::Instant::now() + std::time::Duration::from_millis(if i + 1 < last { 1800 } else { 3000 });
        while std::time::Instant::now() < end {
            unsafe {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
    }
}
