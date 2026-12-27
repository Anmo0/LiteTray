//! Where a running process spends processor time and memory, seen from outside it, so the look
//! itself costs the process nothing: `footprint <pid> <seconds> [--map]`.
//!
//! CPU comes from Windows' cycle counters (the tick-based times miss work shorter than 15 ms), per
//! thread with its name and how often it woke. `--map` lists what its memory is.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Threading::*;

#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySystemInformation(class: u32, buf: *mut u8, len: u32, need: *mut u32) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn QueryThreadCycleTime(thread: HANDLE, cycles: *mut u64) -> i32;
    fn QueryProcessCycleTime(process: HANDLE, cycles: *mut u64) -> i32;
}

fn tsc() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}

/// (thread id, context switches) of every thread of `pid`, from SystemProcessInformation (its
/// layout on 64-bit Windows: 256 bytes per process, then 80 per thread).
fn threads(pid: u32) -> Vec<(u32, u32)> {
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let mut need = 0;
        let r = unsafe { NtQuerySystemInformation(5, buf.as_mut_ptr(), buf.len() as u32, &mut need) };
        if r == 0 {
            break;
        }
        buf.resize(buf.len() * 2, 0);
    }
    let u32_at = |o: usize| u32::from_le_bytes(buf[o..o + 4].try_into().unwrap());
    let u64_at = |o: usize| u64::from_le_bytes(buf[o..o + 8].try_into().unwrap());
    let mut at = 0;
    loop {
        if u64_at(at + 80) == pid as u64 {
            let n = u32_at(at + 4) as usize;
            return (0..n).map(|i| at + 256 + i * 80).map(|t| (u64_at(t + 48) as u32, u32_at(t + 64))).collect();
        }
        match u32_at(at) {
            0 => return Vec::new(),
            next => at += next as usize,
        }
    }
}

struct Look {
    tsc: u64,
    at: Instant,
    process: u64,
    threads: BTreeMap<u32, (u64, u32, String)>,
}

fn look(p: HANDLE, pid: u32) -> Look {
    let mut process = 0;
    unsafe { QueryProcessCycleTime(p, &mut process) };
    let threads = threads(pid)
        .into_iter()
        .filter_map(|(tid, switches)| unsafe {
            let h = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, false, tid).ok()?;
            let mut c = 0;
            QueryThreadCycleTime(h, &mut c);
            let name = GetThreadDescription(h).ok().and_then(|n| n.to_string().ok()).unwrap_or_default();
            let _ = CloseHandle(h);
            Some((tid, (c, switches, name)))
        })
        .collect();
    Look { tsc: tsc(), at: Instant::now(), process, threads }
}

fn mb(b: usize) -> f64 {
    b as f64 / 1048576.0
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let pid: u32 = args[1].parse().expect("pid");
    let secs: f64 = args[2].parse().expect("seconds");
    let p = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, pid) }.expect("open");
    let a = look(p, pid);
    std::thread::sleep(Duration::from_secs_f64(secs));
    let b = look(p, pid);
    let mut m = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
    let _ = unsafe { GetProcessMemoryInfo(p, &mut m as *mut _ as _, m.cb) };
    let (mut handles, spent) = (0, b.at.duration_since(a.at).as_secs_f64());
    let _ = unsafe { GetProcessHandleCount(p, &mut handles) };
    let ticks = (b.tsc - a.tsc) as f64;
    let wakes: u32 = b.threads.iter().map(|(t, x)| x.1.wrapping_sub(a.threads.get(t).map_or(0, |y| y.1))).sum();
    println!(
        "TOTAL cpu {:.4}% of a core ({:.2} ms/min, {:.0} ms since start) wakes/s {:.2} | commit {:.2} MB private-ws {:.2} MB in-use {:.2} MB (peak {:.1}) | handles {handles} gdi {} user {} threads {}",
        (b.process - a.process) as f64 / ticks * 100.0,
        (b.process - a.process) as f64 / ticks * 60_000.0,
        b.process as f64 / (ticks / spent) * 1000.0,
        wakes as f64 / spent,
        mb(m.PrivateUsage),
        mb(m.PrivateWorkingSetSize),
        mb(m.WorkingSetSize),
        mb(m.PeakWorkingSetSize),
        unsafe { GetGuiResources(p, GR_GDIOBJECTS) },
        unsafe { GetGuiResources(p, GR_USEROBJECTS) },
        b.threads.len()
    );
    for (t, (c, s, name)) in &b.threads {
        let (c0, s0) = a.threads.get(t).map_or((0, 0), |x| (x.0, x.1));
        println!("  thread {t:>6} {name:<16} {:.4}%  wakes {:>5}  since start {:.1} ms", (c - c0) as f64 / ticks * 100.0, s.wrapping_sub(s0), *c as f64 / (ticks / spent) * 1000.0);
    }
    if args.iter().any(|a| a == "--map") {
        map(p);
    }
}

/// Resident memory by what it is: its own ("private") and shared pages of each file, heaps, stacks.
fn map(p: HANDLE) {
    #[derive(Default, Clone)]
    struct Part {
        commit: usize,
        own: usize,
        shared: usize,
    }
    let mut parts: BTreeMap<String, Part> = BTreeMap::new();
    let mut allocs: BTreeMap<usize, (Part, bool, u32)> = BTreeMap::new();
    let mut at = 0usize;
    let mut i = MEMORY_BASIC_INFORMATION::default();
    while unsafe { VirtualQueryEx(p, Some(at as _), &mut i, size_of::<MEMORY_BASIC_INFORMATION>()) } != 0 {
        let (base, size) = (i.BaseAddress as usize, i.RegionSize);
        at = base + size;
        if i.State != MEM_COMMIT {
            continue;
        }
        let mut pages: Vec<PSAPI_WORKING_SET_EX_INFORMATION> = (0..size / 4096).map(|k| PSAPI_WORKING_SET_EX_INFORMATION { VirtualAddress: (base + k * 4096) as _, ..Default::default() }).collect();
        for c in pages.chunks_mut(4096) {
            let _ = unsafe { K32QueryWorkingSetEx(p, c.as_mut_ptr() as _, (std::mem::size_of_val(c)) as u32) };
        }
        let (mut own, mut shared) = (0, 0);
        for g in &pages {
            let f = unsafe { g.VirtualAttributes.Flags };
            if f & 1 != 0 {
                if f >> 15 & 1 != 0 { shared += 4096 } else { own += 4096 }
            }
        }
        let priv_commit = if i.Type == MEM_PRIVATE || i.Protect.0 & (PAGE_READWRITE.0 | PAGE_EXECUTE_READWRITE.0) != 0 { size } else { 0 };
        if i.Type == MEM_PRIVATE {
            let e = allocs.entry(i.AllocationBase as usize).or_insert((Part::default(), false, i.AllocationProtect.0));
            e.0.commit += size;
            e.0.own += own;
            e.0.shared += shared;
            e.1 |= i.Protect.0 & PAGE_GUARD.0 != 0;
            continue;
        }
        let mut n = [0u16; 1024];
        let len = unsafe { K32GetMappedFileNameW(p, i.AllocationBase, &mut n) } as usize;
        let name = String::from_utf16_lossy(&n[..len]).rsplit('\\').next().unwrap_or_default().to_lowercase();
        let e = parts.entry(format!("{} {}", if i.Type == MEM_IMAGE { "image" } else { "mapped" }, if name.is_empty() { "(section)" } else { &name })).or_default();
        e.commit += priv_commit;
        e.own += own;
        e.shared += shared;
    }
    let mut kinds: BTreeMap<&str, (Part, usize)> = BTreeMap::new();
    let mut big: Vec<(usize, Part)> = Vec::new();
    for (base, (part, guard, _)) in allocs {
        let k = kinds.entry(if guard { "stacks" } else { "heap/other private" }).or_default();
        k.0.commit += part.commit;
        k.0.own += part.own;
        k.0.shared += part.shared;
        k.1 += 1;
        if !guard {
            big.push((base, part));
        }
    }
    for (k, (part, n)) in kinds {
        println!("  MAP {k} x{n}: commit {:.2} own {:.2} shared {:.2}", mb(part.commit), mb(part.own), mb(part.shared));
    }
    big.sort_by_key(|b| std::cmp::Reverse(b.1.own));
    for (base, b) in big.iter().take(12) {
        println!("  MAP   block {base:#x}: commit {:.2} own {:.2}", mb(b.commit), mb(b.own));
    }
    let sum = |t: &str, f: fn(&Part) -> usize| mb(parts.iter().filter(|p| p.0.starts_with(t)).map(|p| f(p.1)).sum());
    println!("  MAP images: n {} commit {:.2} own {:.2} shared {:.2}; mapped files: own {:.2} shared {:.2}", parts.keys().filter(|k| k.starts_with("image")).count(), sum("image", |p| p.commit), sum("image", |p| p.own), sum("image", |p| p.shared), sum("mapped", |p| p.own), sum("mapped", |p| p.shared));
    let mut v: Vec<_> = parts.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1.own + x.1.shared));
    for (n, x) in v.iter().take(70) {
        println!("  MAP   {n}: commit {:.2} own {:.2} shared {:.2}", mb(x.commit), mb(x.own), mb(x.shared));
    }
}
