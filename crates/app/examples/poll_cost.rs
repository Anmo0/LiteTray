//! Lab only: what one look at Sonar costs, asked in different ways, twice a second.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Threading::GetCurrentThread;
#[link(name = "kernel32")]
unsafe extern "system" { fn QueryThreadCycleTime(t: HANDLE, c: *mut u64) -> i32; }
fn cycles() -> u64 { let mut c = 0; unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) }; c }
fn conn() -> BufReader<TcpStream> { let s = TcpStream::connect("127.0.0.1:53744").unwrap(); s.set_nodelay(true).unwrap(); BufReader::new(s) }
fn main() {
    let t0 = (Instant::now(), unsafe { core::arch::x86_64::_rdtsc() });
    let secs: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let long = litetray_core::http::request_text("GET", "127.0.0.1", 53744, "/classicRedirections");
    let run = |name: &'static str, at: u64, ms: u64, mut f: Box<dyn FnMut() + Send>| std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(at)); f(); f();
        let (_tx, rx) = std::sync::mpsc::channel::<()>();
        let n = secs * 1000 / ms; let a = cycles();
        for _ in 0..n { let _ = rx.recv_timeout(Duration::from_millis(ms)); f(); }
        (name, (cycles() - a) as f64 / n as f64, ms)
    });
    let l = long.clone();
    let parsed = move |ms: u64| { let (mut c, l) = (conn(), l.clone()); let _ = ms; Box::new(move || { c.get_mut().write_all(l.as_bytes()).unwrap(); let r = litetray_core::http::read_reply(&mut c).unwrap(); std::hint::black_box(litetray_core::sonar::parse_redirections(&r.body)); }) as Box<dyn FnMut() + Send> };
    let l = long.clone();
    let same = move || { let (mut c, l) = (conn(), l.clone()); let mut last: Vec<u8> = Vec::new(); Box::new(move || { c.get_mut().write_all(l.as_bytes()).unwrap(); let b = c.fill_buf().unwrap(); let e = b.windows(4).position(|w| w == b"\r\n\r\n").unwrap(); if b[e..] != last[..] { last = b[e..].to_vec(); } let n = b.len(); c.consume(n); }) as Box<dyn FnMut() + Send> };
    let small = || { let mut c = TcpStream::connect("127.0.0.1:53744").unwrap(); c.set_nodelay(true).unwrap(); Box::new(move || { let mut b = [0u8; 2048]; c.write_all(b"GET /classicRedirections HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap(); let n = c.read(&mut b).unwrap(); std::hint::black_box(&b[..n]); }) as Box<dyn FnMut() + Send> };
    let hs = vec![run("wait only", 0, 500, Box::new(|| {})), run("as v2.3.0: read and parsed", 50, 500, parsed(500)), run("compared as bytes", 100, 500, same()), run("shortest request", 150, 500, small()), run("compared, 250 ms", 200, 250, same()), run("compared, 100 ms", 30, 100, same())];
    let r: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    let hz = (unsafe { core::arch::x86_64::_rdtsc() } - t0.1) as f64 / t0.0.elapsed().as_secs_f64();
    for (n, c, ms) in r { println!("{n:<30} {:>7.1} us a look, {:.4}% of a core", c / hz * 1e6, c / hz * 100.0 * 1000.0 / ms as f64); }
}
