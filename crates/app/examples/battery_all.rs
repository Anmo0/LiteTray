//! One full battery round, as the app does it every 15 seconds, with its timing. Run twice to
//! see the second (cached) round.
fn main() {
    for round in 1..=2 {
        let t = std::time::Instant::now();
        let v = litetray::batteries::read_all();
        println!("round {round}: {:?}", t.elapsed());
        for s in v {
            println!("  {:<28} {:<18} {:?} {}", s.name, s.key, s.kind, s.text());
        }
    }
    let ids: std::collections::BTreeSet<String> = litetray::hid::list().iter().map(|i| format!("{:04x}:{:04x}", i.vid, i.pid)).collect();
    println!("HID devices: {}", ids.into_iter().collect::<Vec<_>>().join(" "));
}
