//! Lists Bluetooth devices with the battery level Windows reports for them, and how long the scan takes.
fn main() {
    let t = std::time::Instant::now();
    let enumerators = litetray::bluetooth::enumerators();
    println!("listing took {:?}: {enumerators:?}", t.elapsed());
    let t = std::time::Instant::now();
    let v = litetray::bluetooth::read(&enumerators);
    println!("scan took {:?}", t.elapsed());
    for d in v {
        println!("{:3}%  {}  {}", d.percent, d.name, d.id);
    }
}
