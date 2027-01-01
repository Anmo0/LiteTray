//! Small helpers for the UI: app icons (loaded asynchronously on an on-demand COM STA worker
//! so Shell extraction never blocks the UI thread), glyphs, tints and model updates.

use crate::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, OnceLock};

struct IconQueue {
    items: VecDeque<(String, u32)>,
    worker_alive: bool,
}

fn icon_queue() -> &'static Mutex<IconQueue> {
    static Q: OnceLock<Mutex<IconQueue>> = OnceLock::new();
    Q.get_or_init(|| Mutex::new(IconQueue { items: VecDeque::new(), worker_alive: false }))
}

/// On-demand COM STA worker for Shell icon extraction: initializes COM STA, drains prioritized
/// requests (visible rows first), sends `SharedPixelBuffer` back to the UI thread, uninitializes
/// COM cleanly, and exits when the queue empties (never blocking an STA thread idle).
fn enqueue_icon(path: String, px: u32, priority: bool) {
    let should_spawn = {
        let mut q = icon_queue().lock().unwrap();
        let key = (path, px);
        if let Some(pos) = q.items.iter().position(|k| *k == key) {
            if priority && pos > 0 {
                if let Some(item) = q.items.remove(pos) {
                    q.items.push_front(item);
                }
            }
        } else if priority {
            q.items.push_front(key);
        } else {
            q.items.push_back(key);
        }
        if q.worker_alive {
            false
        } else {
            q.worker_alive = true;
            true
        }
    };
    if !should_spawn {
        return;
    }
    let _ = std::thread::Builder::new().name("app-icons".into()).spawn(|| {
        let com = unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED | windows::Win32::System::Com::COINIT_DISABLE_OLE1DDE,
            )
        };
        loop {
            let next = {
                let mut q = icon_queue().lock().unwrap();
                match q.items.pop_front() {
                    Some(item) => Some(item),
                    None => {
                        q.worker_alive = false;
                        None
                    }
                }
            };
            let Some((path, px)) = next else { break };
            let read = match path.strip_prefix(FILE_ICON) {
                Some(file) => std::fs::read(file).ok().and_then(|d| litetray::appicon::picture(&d, px as i32)).map(|(w, h, buf)| (w, h, litetray::appicon::on_a_plate(buf, w))),
                None => litetray::appicon::exe_icon(&path, px as i32),
            };
            let loaded = read
                .map(|(w, h, buf)| slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&buf, w, h));
            post(move |a| a.on_icon_ready(path, px, loaded));
        }
        if com.is_ok() {
            unsafe {
                windows::Win32::System::Com::CoUninitialize();
            }
        }
    });
}

/// In front of a path: the icon isn't the one Windows has for that file, the file is the icon.
pub(crate) const FILE_ICON: &str = "picture:";

/// What there is of an icon.
pub(crate) enum Icon {
    Here(slint::Image),
    Coming,
    /// There is none, or what it belongs to is gone.
    None,
}

/// Above this many it starts over. The list of programs shows hundreds at once, and must fit.
pub(crate) const ICONS_KEPT: usize = 1000;

/// App icons for the volume rows, cached by `(exe_path, physical_px)`.
/// Executable paths and FileDescriptions are resolved on the audio thread (`AppSession`) so the
/// UI thread never runs `OpenProcess`, Toolhelp snapshots or `GetFileVersionInfoW`.
#[derive(Default)]
pub(crate) struct IconCache {
    images: RefCell<HashMap<(String, u32), slint::Image>>,
    pending: RefCell<HashSet<(String, u32)>>,
    /// Those there is nothing to show for (`of_path` only).
    none: RefCell<HashSet<(String, u32)>>,
}

impl IconCache {
    /// What the app is called on screen (`mixer::label`), using metadata from the audio thread.
    pub(crate) fn label(&self, s: &litetray::audio::AppSession) -> String {
        litetray_core::mixer::label(&s.name, s.description.as_deref().unwrap_or(""))
    }

    /// Exact physical pixel icon for the 18px logical slot at `scale`. Returns immediately from
    /// cache or queues background COM STA loading (visible rows first) without blocking UI.
    pub(crate) fn get(&self, s: &litetray::audio::AppSession, scale: f32, priority: bool) -> slint::Image {
        let Some(path) = s.exe_path.as_deref() else { return slint::Image::default() };
        let px = (18.0 * scale.max(1.0)).round() as u32;
        let key = (path.to_string(), px);
        if let Some(img) = self.images.borrow().get(&key) {
            return img.clone();
        }
        if self.pending.borrow_mut().insert(key.clone()) {
            enqueue_icon(key.0, key.1, priority);
        } else if priority {
            enqueue_icon(key.0, key.1, true);
        }
        slint::Image::default()
    }

    /// The icon of a file, a folder or a program of the Start menu, `size` large at a scale of 1.
    pub(crate) fn of_path(&self, path: &str, size: f32, scale: f32) -> Icon {
        let key = (path.to_string(), (size * scale.max(1.0)).round() as u32);
        if let Some(img) = self.images.borrow().get(&key) {
            return Icon::Here(img.clone());
        }
        if self.none.borrow().contains(&key) {
            return Icon::None;
        }
        if self.pending.borrow_mut().insert(key.clone()) {
            enqueue_icon(key.0, key.1, false);
        }
        Icon::Coming
    }

    /// This one may be another now.
    pub(crate) fn forget(&self, path: &str) {
        self.images.borrow_mut().retain(|k, _| k.0 != path);
        self.none.borrow_mut().retain(|k| k.0 != path);
    }

    /// What wasn't there may be back.
    pub(crate) fn look_again(&self) {
        self.none.borrow_mut().clear();
    }

    /// Prewarms icons for up to `limit` sessions at `scale` (priority first).
    pub(crate) fn prewarm(&self, sessions: &[litetray::audio::AppSession], scale: f32, limit: usize) {
        for (i, s) in sessions.iter().take(limit).enumerate() {
            let _ = self.get(s, scale, i < 5);
        }
    }

    /// Stores a completed icon buffer (or clears pending on failure so it can retry later).
    /// Returns true if a new image was stored.
    pub(crate) fn finish(&self, path: String, px: u32, buf: Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>>) -> bool {
        let key = (path, px);
        self.pending.borrow_mut().remove(&key);
        let Some(buf) = buf else { return self.none.borrow_mut().insert(key) };
        let mut images = self.images.borrow_mut();
        if images.len() >= ICONS_KEPT {
            images.clear();
        }
        images.insert(key, slint::Image::from_rgba8_premultiplied(buf));
        true
    }
}

/// Sonar's and Voicemeeter's virtual devices: not offered as plain setups for a new user.
pub(crate) fn is_virtual_output(name: &str) -> bool {
    ["SteelSeries Sonar", "Voicemeeter", "VB-Audio"].iter().any(|n| name.contains(n))
}

/// Segoe Fluent Icons glyph for a tracked device.
pub(crate) fn device_glyph(kind: batteries::Kind) -> char {
    match kind {
        batteries::Kind::Mouse => '\u{E962}',    // Mouse
        batteries::Kind::Headset => '\u{E7F6}',  // Headphone
        batteries::Kind::Keyboard => '\u{E765}', // Keyboard
        batteries::Kind::Controller => '\u{E7FC}', // Game
        batteries::Kind::Other => '\u{E702}',    // Bluetooth
    }
}

/// Battery glyph colour: green while charging, red below the low-battery level, white otherwise.
pub(crate) fn battery_tint(percent: u32, charging: bool, low: u8) -> u32 {
    if charging {
        0x6CCB5F
    } else if percent < low as u32 {
        0xFF6B6B
    } else {
        0xFFFFFF
    }
}
/// Updates a model's rows in place: replacing a model rebuilds its rows, and a slider being
/// dragged would be destroyed mid-drag (Link made every drag step do that).
pub(crate) fn sync<T: Clone + PartialEq + 'static>(cur: ModelRc<T>, rows: Vec<T>, set: impl FnOnce(ModelRc<T>)) {
    if let Some(vm) = cur.as_any().downcast_ref::<VecModel<T>>() {
        if vm.row_count() == rows.len() {
            for (i, r) in rows.into_iter().enumerate() {
                if vm.row_data(i).as_ref() != Some(&r) {
                    vm.set_row_data(i, r);
                }
            }
        } else {
            vm.set_vec(rows);
        }
        return;
    }
    set(ModelRc::new(VecModel::from(rows)));
}
