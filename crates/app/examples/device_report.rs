//! Prints the device list that Settings > Batteries > "Save device list" writes.
fn main() {
    print!("{}", litetray::batteries::device_report());
}
