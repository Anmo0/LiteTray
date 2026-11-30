//! Layout fix (absorbs radd): converts text typed with the wrong keyboard layout.
//! Runs on its own thread with a message-only window that owns the clipboard while
//! it works. Flow: wait for the hotkey's modifiers to be released → save the
//! clipboard → copy the selection (nothing selected = nothing happens) → convert →
//! paste → restore the clipboard → switch the window's layout. Differences from radd:
//! the clipboard is restored, mixed text converts by majority script, undo switches
//! the layout back, and terminals are left alone (Ctrl+C there can
//! interrupt a running program).

use litetray_core::layout_fix::{convert, detect, Direction, KeyMap};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const HKL_EN: isize = 0x0409_0409;
pub const HKL_AR: isize = 0x0401_0401;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Smart,
    ToArabic,
    ToEnglish,
}

pub enum Cmd {
    Fix(Mode),
    Undo,
}

/// What each key types in a layout, read from Windows (ToUnicodeEx), so the table is
/// exactly what this PC's layouts produce, including two-letter keys like "لا".
fn keymap(hkl: HKL) -> KeyMap {
    let mut vks: Vec<u16> = vec![0x20];
    vks.extend(0x30..=0x39);
    vks.extend(0x41..=0x5A);
    vks.extend(0xBA..=0xC0);
    vks.extend(0xDB..=0xDF);
    let mut keys = Vec::new();
    for vk in vks {
        for shift in [false, true] {
            let mut state = [0u8; 256];
            if shift {
                state[VK_SHIFT.0 as usize] = 0x80;
            }
            let mut buf = [0u16; 8];
            let scan = unsafe { MapVirtualKeyExW(vk as u32, MAPVK_VK_TO_VSC, Some(hkl)) };
            // Flag 0x4: don't change the keyboard state (no dead-key side effects).
            let n = unsafe { ToUnicodeEx(vk as u32, scan, &state, &mut buf, 0x4, Some(hkl)) };
            if n > 0 {
                let t = String::from_utf16_lossy(&buf[..n as usize]);
                if !t.chars().any(char::is_control) {
                    keys.push((vk, shift, t));
                }
            }
        }
    }
    KeyMap { keys }
}

fn load_layout(id: PCWSTR) -> Option<HKL> {
    unsafe { LoadKeyboardLayoutW(id, KLF_NOTELLSHELL).ok() }
}

// ---------- input ----------

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    let extended = matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_DELETE | VK_INSERT);
    let mut flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    if extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: vk, wScan: unsafe { MapVirtualKeyW(vk.0 as u32, MAPVK_VK_TO_VSC) } as u16, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

/// Presses `mods`+`vk` `times` times as one batch.
fn combo(mods: &[VIRTUAL_KEY], vk: VIRTUAL_KEY, times: usize) {
    let mut v = Vec::new();
    for m in mods {
        v.push(key(*m, false));
    }
    for _ in 0..times {
        v.push(key(vk, false));
        v.push(key(vk, true));
    }
    for m in mods.iter().rev() {
        v.push(key(*m, true));
    }
    unsafe {
        SendInput(&v, std::mem::size_of::<INPUT>() as i32);
    }
}

fn modifiers_down() -> bool {
    [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

/// The hotkey itself is still held when we start; Ctrl+C sent now would be Ctrl+Alt+C.
fn wait_for_release() -> bool {
    let start = Instant::now();
    while modifiers_down() {
        if start.elapsed() > Duration::from_millis(1500) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    true
}

// ---------- clipboard ----------

fn open_clipboard(owner: HWND) -> bool {
    for _ in 0..20 {
        if unsafe { OpenClipboard(Some(owner)) }.is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    false
}

/// Every memory-based clipboard format (GDI handle formats are left out; CF_DIB covers images).
fn save_clipboard(owner: HWND) -> Vec<(u32, Vec<u8>)> {
    let mut out = Vec::new();
    if !open_clipboard(owner) {
        return out;
    }
    unsafe {
        let mut f = 0;
        loop {
            f = EnumClipboardFormats(f);
            if f == 0 {
                break;
            }
            // CF_BITMAP, CF_METAFILEPICT, CF_PALETTE, CF_ENHMETAFILE, CF_OWNERDISPLAY hold handles.
            if matches!(f, 2 | 3 | 9 | 14 | 0x80) {
                continue;
            }
            if let Ok(h) = GetClipboardData(f) {
                let hg = HGLOBAL(h.0);
                let p = GlobalLock(hg) as *const u8;
                if !p.is_null() {
                    let n = GlobalSize(hg);
                    out.push((f, std::slice::from_raw_parts(p, n).to_vec()));
                    let _ = GlobalUnlock(hg);
                }
            }
        }
        let _ = CloseClipboard();
    }
    out
}

unsafe fn put(format: u32, bytes: &[u8]) {
    if let Ok(hg) = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)) {
        let p = GlobalLock(hg) as *mut u8;
        if !p.is_null() {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            let _ = GlobalUnlock(hg);
            if SetClipboardData(format, Some(HANDLE(hg.0))).is_err() {
                let _ = GlobalFree(Some(hg));
            }
        }
    }
}

fn restore_clipboard(owner: HWND, saved: &[(u32, Vec<u8>)]) {
    if !open_clipboard(owner) {
        return;
    }
    unsafe {
        let _ = EmptyClipboard();
        for (f, b) in saved {
            put(*f, b);
        }
        let _ = CloseClipboard();
    }
}

/// Sets text, marked so clipboard history (Win+V) and cloud clipboard skip it.
fn set_text(owner: HWND, text: &str) -> bool {
    if !open_clipboard(owner) {
        return false;
    }
    unsafe {
        let _ = EmptyClipboard();
        let w: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        put(13, std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2)); // CF_UNICODETEXT
        for name in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")] {
            let f = RegisterClipboardFormatW(name);
            if f != 0 {
                put(f, &0u32.to_le_bytes());
            }
        }
        let _ = CloseClipboard();
    }
    true
}

fn get_text(owner: HWND) -> Option<String> {
    if !open_clipboard(owner) {
        return None;
    }
    let mut out = None;
    unsafe {
        if let Ok(h) = GetClipboardData(13) {
            let hg = HGLOBAL(h.0);
            let p = GlobalLock(hg) as *const u16;
            if !p.is_null() {
                let n = GlobalSize(hg) / 2;
                let s = std::slice::from_raw_parts(p, n);
                out = Some(String::from_utf16_lossy(&s[..s.iter().position(|&c| c == 0).unwrap_or(n)]));
                let _ = GlobalUnlock(hg);
            }
        }
        let _ = CloseClipboard();
    }
    out
}

/// VS Code and Visual Studio copy the whole line when nothing is selected, and mark it.
/// Such a copy means "nothing selected", so the fix must not run.
fn line_copy(owner: HWND) -> bool {
    unsafe {
        let vs = RegisterClipboardFormatW(w!("VisualStudioEditorOperationsLineCutCopyClipboardTag"));
        if vs != 0 && IsClipboardFormatAvailable(vs).is_ok() {
            return true;
        }
        let code = RegisterClipboardFormatW(w!("vscode-editor-data"));
        if code == 0 || IsClipboardFormatAvailable(code).is_err() || !open_clipboard(owner) {
            return false;
        }
        let mut empty = false;
        if let Ok(h) = GetClipboardData(code) {
            let hg = HGLOBAL(h.0);
            let p = GlobalLock(hg) as *const u8;
            if !p.is_null() {
                let s = String::from_utf8_lossy(std::slice::from_raw_parts(p, GlobalSize(hg)));
                empty = s.replace(' ', "").contains("\"isFromEmptySelection\":true");
                let _ = GlobalUnlock(hg);
            }
        }
        let _ = CloseClipboard();
        empty
    }
}

/// Ctrl+C, then waits for the clipboard to change. None if nothing was copied.
fn copy_selection(owner: HWND) -> Option<String> {
    let seq = unsafe { GetClipboardSequenceNumber() };
    combo(&[VK_CONTROL], VIRTUAL_KEY(b'C' as u16), 1);
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(400) {
        if unsafe { GetClipboardSequenceNumber() } != seq {
            std::thread::sleep(Duration::from_millis(20));
            return get_text(owner).filter(|t| !t.is_empty());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

fn paste(owner: HWND, text: &str) {
    if set_text(owner, text) {
        combo(&[VK_CONTROL], VIRTUAL_KEY(b'V' as u16), 1);
        // The target app reads the clipboard asynchronously; give it time before restoring.
        std::thread::sleep(Duration::from_millis(350));
    }
}

// ---------- windows ----------

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// Terminals: Ctrl+C there can interrupt a running program, so the fix stays out.
fn is_terminal(h: HWND) -> bool {
    matches!(class_of(h).as_str(), "ConsoleWindowClass" | "CASCADIA_HOSTING_WINDOW_CLASS" | "mintty" | "VirtualConsoleClass" | "PuTTY")
}

fn switch_layout(h: HWND, hkl: isize) {
    unsafe {
        let _ = PostMessageW(Some(h), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(hkl));
    }
}

struct Last {
    window: HWND,
    original: String,
    converted_chars: usize,
    back_to: isize,
}

pub enum Outcome {
    Converted(Direction),
    Undone,
    /// Nothing to do (no text, nothing changed, terminal, keys still held).
    Skipped(&'static str),
}

struct Worker {
    owner: HWND,
    en: KeyMap,
    ar: KeyMap,
    last: Option<Last>,
}

impl Worker {
    fn fix(&mut self, mode: Mode) -> Outcome {
        if !wait_for_release() {
            return Outcome::Skipped("keys held");
        }
        let fg = unsafe { GetForegroundWindow() };
        if fg.is_invalid() || is_terminal(fg) {
            return Outcome::Skipped("terminal");
        }
        let saved = save_clipboard(self.owner);
        // Only selected text is converted (the owner selects first, then presses the shortcut).
        let Some(text) = copy_selection(self.owner).filter(|_| !line_copy(self.owner)) else {
            restore_clipboard(self.owner, &saved);
            return Outcome::Skipped("nothing selected");
        };
        let dir = match mode {
            Mode::ToArabic => Direction::ToArabic,
            Mode::ToEnglish => Direction::ToEnglish,
            Mode::Smart => match detect(&text) {
                Some(d) => d,
                None => {
                    restore_clipboard(self.owner, &saved);
                    return Outcome::Skipped("no letters");
                }
            },
        };
        let (from, to, hkl, back) = match dir {
            Direction::ToArabic => (&self.en, &self.ar, HKL_AR, HKL_EN),
            Direction::ToEnglish => (&self.ar, &self.en, HKL_EN, HKL_AR),
        };
        let out = convert(&text, from, to);
        if out == text {
            restore_clipboard(self.owner, &saved);
            return Outcome::Skipped("nothing to change");
        }
        paste(self.owner, &out);
        restore_clipboard(self.owner, &saved);
        switch_layout(fg, hkl);
        self.last = Some(Last { window: fg, original: text, converted_chars: out.chars().count(), back_to: back });
        Outcome::Converted(dir)
    }

    fn undo(&mut self) -> Outcome {
        if !wait_for_release() {
            return Outcome::Skipped("keys held");
        }
        let fg = unsafe { GetForegroundWindow() };
        let Some(last) = self.last.take() else { return Outcome::Skipped("nothing to undo") };
        if last.window != fg {
            return Outcome::Skipped("other window");
        }
        let saved = save_clipboard(self.owner);
        combo(&[VK_SHIFT], VK_LEFT, last.converted_chars);
        std::thread::sleep(Duration::from_millis(30));
        paste(self.owner, &last.original);
        restore_clipboard(self.owner, &saved);
        switch_layout(fg, last.back_to);
        Outcome::Undone
    }
}

/// Starts the worker. `done` gets each outcome (for logging or a notice).
pub fn spawn(done: impl Fn(Outcome) + Send + 'static) -> Sender<Cmd> {
    let (tx, rx) = channel::<Cmd>();
    std::thread::Builder::new()
        .name("layout-fix".into())
        .spawn(move || {
            let owner = unsafe {
                CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("LiteTrayClipboard"), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None)
            }
            .unwrap_or_default();
            let (Some(en), Some(ar)) = (load_layout(w!("00000409")), load_layout(w!("00000401"))) else { return };
            let mut wk = Worker { owner, en: keymap(en), ar: keymap(ar), last: None };
            while let Ok(cmd) = rx.recv() {
                let o = match cmd {
                    Cmd::Fix(m) => wk.fix(m),
                    Cmd::Undo => wk.undo(),
                };
                done(o);
            }
        })
        .expect("layout fix thread");
    tx
}

/// A full-screen app (a game) is in front: the fix hotkeys are released so Ctrl+K and
/// friends reach the game.
pub fn foreground_is_fullscreen() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() || matches!(class_of(fg).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() {
            return false;
        }
        let m = windows::Win32::Graphics::Gdi::MonitorFromWindow(fg, windows::Win32::Graphics::Gdi::MONITOR_DEFAULTTONEAREST);
        let mut mi = windows::Win32::Graphics::Gdi::MONITORINFO { cbSize: std::mem::size_of::<windows::Win32::Graphics::Gdi::MONITORINFO>() as u32, ..Default::default() };
        if !windows::Win32::Graphics::Gdi::GetMonitorInfoW(m, &mut mi).as_bool() {
            return false;
        }
        let style = GetWindowLongW(fg, GWL_STYLE) as u32;
        let captionless = style & WS_CAPTION.0 != WS_CAPTION.0;
        captionless && r.left <= mi.rcMonitor.left && r.top <= mi.rcMonitor.top && r.right >= mi.rcMonitor.right && r.bottom >= mi.rcMonitor.bottom
    }
}

/// Exposed for tests and probes: the key maps Windows reports for English and Arabic.
pub fn installed_maps() -> Option<(KeyMap, KeyMap)> {
    Some((keymap(load_layout(w!("00000409"))?), keymap(load_layout(w!("00000401"))?)))
}
