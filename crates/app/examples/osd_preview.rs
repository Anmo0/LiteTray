//! Shows sample notices on the notice monitor (a BenQ/ZOWIE screen if there is one), to look
//! at the design. `cargo run --example osd_preview -- <look 0-4> "text" ...`
use litetray::{ddc, osd::{Osd, SHORT_MS}};
use litetray_core::notice::{glyph, Notice, BLUE};
use windows::Win32::UI::WindowsAndMessaging::*;

fn main() {
    let style: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).expect("look 0-4");
    let texts: Vec<String> = std::env::args().skip(2).collect();
    let d = ddc::displays();
    let (_, _, rect) = d.iter().find(|(_, gdi, _)| ddc::edid_of_gdi(gdi).is_some_and(|e| e.starts_with("BNQ"))).or(d.first()).cloned().expect("a monitor");
    println!("monitor {} {} {} {}", rect.left, rect.top, rect.right, rect.bottom);
    let osd = Osd::new().unwrap();
    for t in texts {
        osd.show(&Notice::new(glyph::INFO, BLUE, &t), style, rect, 96, SHORT_MS);
        let end = std::time::Instant::now() + std::time::Duration::from_millis(1800);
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
