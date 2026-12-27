//! Reads a Razer mouse's DPI and polling rate: cargo run -p litetray --example mouse_probe
//! `-- test` changes both, in the mouse's own memory, and puts them back.
use litetray::batteries::{change_mouse, read_mouse, Change, MouseSeen, Present};

fn main() {
    let present = Present::list();
    let mut which = None;
    let was = read_mouse(&present, &mut which);
    println!("now: {was:?}");
    let (true, MouseSeen::Is(m)) = (std::env::args().any(|a| a == "test"), was) else { return };
    let rate = |r| Change { rate: Some(r), dpi: None };
    let back = Change { dpi: Some(m.dpi), rate: Some(m.rate) };
    for to in [Change { dpi: Some(m.dpi - 50), rate: None }, rate(1000), rate(500), back] {
        let t = std::time::Instant::now();
        let r = change_mouse(which.as_deref(), m.id, to);
        println!("{to:?}: {r:?} in {} ms", t.elapsed().as_millis());
    }
    println!("another mouse's change: {:?}", change_mouse(which.as_deref(), m.id ^ 1, rate(500)));
    println!("at the end: {:?}", read_mouse(&present, &mut which));
}
