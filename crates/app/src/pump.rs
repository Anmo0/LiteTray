//! The resident process's own event loop: work handed over from other threads, and timers, on a
//! hidden window. Plain Windows messages, so nothing runs, and no UI library is loaded, while
//! there is nothing to do.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Duration;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

type Job = Box<dyn FnOnce() + Send>;

static WINDOW: AtomicIsize = AtomicIsize::new(0);

enum Ring {
    Once(Box<dyn FnOnce()>),
    Again(Rc<dyn Fn()>),
}

thread_local! {
    static RINGS: RefCell<Vec<(usize, Ring)>> = const { RefCell::new(Vec::new()) };
    static LAST: Cell<usize> = const { Cell::new(0) };
}

fn window() -> Option<HWND> {
    Some(HWND(WINDOW.load(Ordering::Acquire) as _)).filter(|h| !h.is_invalid())
}

/// Call once on the thread that will `run`, before anything else here.
pub fn start() {
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
        let wc = WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hinst, lpszClassName: w!("LiteTrayPump"), ..Default::default() };
        RegisterClassW(&wc);
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("LiteTrayPump"), PCWSTR::null(), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hinst), None).expect("pump window");
        WINDOW.store(h.0 as isize, Ordering::Release);
    }
}

/// Runs `f` on the loop's thread, after what was posted before it. From any thread.
pub fn post(f: impl FnOnce() + Send + 'static) {
    let Some(h) = window() else { return };
    let job: Box<Job> = Box::new(Box::new(f));
    let p = Box::into_raw(job);
    if unsafe { PostMessageW(Some(h), WM_APP, WPARAM(0), LPARAM(p as isize)) }.is_err() {
        drop(unsafe { Box::from_raw(p) });
    }
}

/// Until `quit`.
pub fn run() {
    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

pub fn quit() {
    unsafe { PostQuitMessage(0) };
}

fn ring(after: Duration, r: Ring) -> usize {
    let id = LAST.get() + 1;
    LAST.set(id);
    RINGS.with_borrow_mut(|v| v.push((id, r)));
    if let Some(h) = window() {
        unsafe { SetTimer(Some(h), id, after.as_millis().min(0x7FFF_FFFF) as u32, None) };
    }
    id
}

fn silence(id: usize) -> Option<Ring> {
    if let Some(h) = window() {
        let _ = unsafe { KillTimer(Some(h), id) };
    }
    RINGS.with_borrow_mut(|v| v.iter().position(|r| r.0 == id).map(|i| v.swap_remove(i).1))
}

/// Runs `f` once, that much later, on this (the loop's) thread.
pub fn after(wait: Duration, f: impl FnOnce() + 'static) {
    ring(wait, Ring::Once(Box::new(f)));
}

/// One appointment at a time: a new one replaces the one before.
#[derive(Default)]
pub struct Timer(Cell<usize>);

impl Timer {
    pub fn once(&self, wait: Duration, f: impl FnOnce() + 'static) {
        self.stop();
        self.0.set(ring(wait, Ring::Once(Box::new(f))));
    }

    pub fn every(&self, wait: Duration, f: impl Fn() + 'static) {
        self.stop();
        self.0.set(ring(wait, Ring::Again(Rc::new(f))));
    }

    pub fn stop(&self) {
        drop(silence(self.0.replace(0)));
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        self.stop();
    }
}

unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_APP if lp.0 != 0 => {
            let job = unsafe { Box::from_raw(lp.0 as *mut Job) };
            job();
            LRESULT(0)
        }
        WM_TIMER => {
            let again = RINGS.with_borrow(|v| {
                v.iter().find(|r| r.0 == wp.0).and_then(|r| match &r.1 {
                    Ring::Again(f) => Some(f.clone()),
                    Ring::Once(_) => None,
                })
            });
            match again {
                Some(f) => f(),
                None => {
                    if let Some(Ring::Once(f)) = silence(wp.0) {
                        f();
                    }
                }
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn work_and_timers_run_on_the_loop() {
        start();
        let said: Arc<Mutex<Vec<&str>>> = Default::default();
        let say = |s: &'static str| {
            let v = said.clone();
            move || v.lock().unwrap().push(s)
        };
        let t = Timer::default();
        t.once(Duration::from_millis(30), say("replaced"));
        t.once(Duration::from_millis(30), say("once"));
        let gone = Timer::default();
        gone.once(Duration::from_millis(10), say("stopped"));
        gone.stop();
        let beat = Timer::default();
        beat.every(Duration::from_millis(40), say("beat"));
        let first = say("posted");
        std::thread::spawn(move || post(first)).join().unwrap();
        after(Duration::from_millis(400), quit);
        run();
        let v = said.lock().unwrap();
<<<<<<< HEAD
        assert_eq!(v[..2], ["posted", "once"]);
        assert!(v[2..].len() >= 2 && v[2..].iter().all(|s| *s == "beat"), "{v:?}");
=======
        // Two timers a few milliseconds apart may come in either order on a busy PC.
        let times = |what: &str| v.iter().filter(|s| **s == what).count();
        assert!(v[0] == "posted" && times("once") == 1 && times("beat") >= 2 && v.len() == 2 + times("beat"), "{v:?}");
>>>>>>> perf/lighter
    }
}
