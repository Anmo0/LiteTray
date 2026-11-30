//! Lists HID interfaces of the Tracked Devices (attributes only; sends nothing).
fn main() {
    let ids = [0x1532u16, 0x1038, 0x054C, 0x3151, 0x0124];
    for i in litetray::hid::list().into_iter().filter(|i| ids.contains(&i.vid)) {
        println!("{:04x}:{:04x} page={:04x} usage={:04x} in={} out={} feat={}", i.vid, i.pid, i.usage_page, i.usage, i.input_len, i.output_len, i.feature_len);
    }
}
