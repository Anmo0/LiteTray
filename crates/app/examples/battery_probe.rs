//! Battery debugging: sends the read-only battery queries and dumps raw replies.
use litetray::hid::{self, Dev};
use litetray_core::battery::*;
use std::time::Duration;

fn hex(b: &[u8]) -> String {
    b.iter().take(16).map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" ")
}

fn main() {
    for i in hid::list().into_iter().filter(|i| i.vid == 0x1532 && i.feature_len == 91) {
        println!("razer {:04x}:{:04x} {}", i.vid, i.pid, i.path);
        let Some(d) = Dev::open_for_features(&i.path) else { println!("  open failed: {:?}", std::io::Error::last_os_error()); continue };
        for txid in [0x1F, 0x3F, 0xFF] {
            let mut req = vec![0u8; 91];
            req[1..].copy_from_slice(&razer_request(txid, 0x07, 0x80, 0x02));
            let set = d.set_feature(&req);
            std::thread::sleep(Duration::from_millis(80));
            let mut rep = vec![0u8; 91];
            let get = d.get_feature(&mut rep);
            println!("  txid {txid:02x}: set={set} get={get} reply={} -> {:?}", hex(&rep[1..]), razer_battery(&rep[1..]));
        }
    }
    for i in hid::list().into_iter().filter(|i| i.vid == 0x1038 && i.output_len >= 2) {
        println!("nova {:04x}:{:04x} page={:04x} out={} in={}", i.vid, i.pid, i.usage_page, i.output_len, i.input_len);
        let Some(d) = Dev::open(&i.path) else { println!("  open failed: {:?}", std::io::Error::last_os_error()); continue };
        let mut req = vec![0u8; i.output_len];
        req[..2].copy_from_slice(&NOVA7_REQUEST);
        println!("  set_output={}", d.set_output(&req));
        for _ in 0..4 {
            match d.read(i.input_len, Duration::from_millis(400)) {
                Some(r) => println!("  read: {}", hex(&r)),
                None => { println!("  read: timeout"); break }
            }
        }
    }
}
