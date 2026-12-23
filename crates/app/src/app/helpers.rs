//! Small helpers for the UI: app icons, glyphs, tints and model updates.

use crate::*;

/// App icons for the volume rows, read once per exe (pid -> exe path -> image). The UI thread
/// is a COM STA, which the Shell's image factory needs.
#[derive(Default)]
pub(crate) struct IconCache {
    paths: RefCell<std::collections::HashMap<u32, Option<String>>>,
    images: RefCell<std::collections::HashMap<String, slint::Image>>,
    names: RefCell<std::collections::HashMap<String, String>>,
}

impl IconCache {
    fn path(&self, pid: u32, name: &str) -> Option<String> {
        if demo::on() && name != "System sounds" { return None; }
        self.paths
            .borrow_mut()
            .entry(pid)
            .or_insert_with(|| {
                if name == "System sounds" {
                    std::env::var("SystemRoot").ok().map(|r| format!(r"{r}\System32\SndVol.exe"))
                } else {
                    litetray::audio::exe_path(litetray::audio::app_process(pid))
                }
            })
            .clone()
    }

    /// What the app is called on screen (`mixer::label`).
    pub(crate) fn label(&self, pid: u32, name: &str) -> String {
        let described = self.path(pid, name).map(|p| self.names.borrow_mut().entry(p).or_insert_with_key(|p| litetray::appicon::exe_description(p).unwrap_or_default()).clone());
        litetray_core::mixer::label(name, &described.unwrap_or_default())
    }

    pub(crate) fn get(&self, pid: u32, name: &str) -> slint::Image {
        if demo::on() && name != "System sounds" {
            let f = std::path::Path::new(".github/tmp/icons").join(format!("{}.rgba", name.replace(' ', "_")));
            return std::fs::read(f).map(|b| slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(&b, 32, 32))).unwrap_or_default();
        }
        let Some(path) = self.path(pid, name) else { return slint::Image::default() };
        self.images
            .borrow_mut()
            .entry(path.clone())
            .or_insert_with(|| {
                litetray::appicon::exe_icon(&path, 32)
                    .map(|(w, h, px)| slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(&px, w, h)))
                    .unwrap_or_default()
            })
            .clone()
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
