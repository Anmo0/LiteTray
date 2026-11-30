//! Prints the installed English/Arabic key maps' size and converts sample text. Read-only.
use litetray_core::layout_fix::{convert, detect};
fn main() {
    let (en, ar) = litetray::layout_fix::installed_maps().expect("layouts");
    println!("en keys: {}  ar keys: {}", en.keys.len(), ar.keys.len());
    for vk in [0x42u16, 0x54, 0xBF, 0x39, 0x30, 0xC0] {
        let f = |m: &litetray_core::layout_fix::KeyMap, s: bool| m.keys.iter().find(|k| k.0 == vk && k.1 == s).map(|k| k.2.clone()).unwrap_or_default();
        println!("vk {vk:02X}: en [{}|{}]  ar [{}|{}]", f(&en, false), f(&en, true), f(&ar, false), f(&ar, true));
    }
    for t in ["hgsghl ugd;l", "Hello, World?", "اثممخ صخقمي", "hgsghl اثممخ", "lhgr ;dt hgphg", "لاhgsghl"] {
        let d = detect(t);
        let out = match d {
            Some(litetray_core::layout_fix::Direction::ToArabic) => convert(t, &en, &ar),
            Some(litetray_core::layout_fix::Direction::ToEnglish) => convert(t, &ar, &en),
            None => t.to_string(),
        };
        println!("{t:<18} {d:?} -> {out}");
    }
}
