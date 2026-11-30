//! Probe: capture a window by handle (hex) to a BMP. cargo run -p litetray --example we_capture -- <hwnd-hex> <out.bmp>
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let h = isize::from_str_radix(&a[1], 16).unwrap();
    unsafe { let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED); }
    match litetray::capture::window(windows::Win32::Foundation::HWND(h as *mut _)) {
        Ok(f) => {
            println!("{}x{} blank={}", f.width, f.height, f.is_blank());
            f.save_bmp(std::path::Path::new(&a[2])).unwrap();
        }
        Err(e) => println!("error: {e}"),
    }
}
