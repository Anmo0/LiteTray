//! Layout fix (absorbs radd): converts text typed with the wrong keyboard layout.
//! Runs on its own thread with a message-only window that owns the clipboard while
//! it works. Flow: wait for the hotkey's modifiers to be released → save the
//! clipboard → copy the selection (nothing selected = nothing happens) → convert →
//! paste → restore the clipboard → switch the window's layout. Differences from radd:
//! the clipboard is restored, mixed text converts by majority script, undo switches
//! the layout back, and terminals are left alone (Ctrl+C there can
//! interrupt a running program).
//!
//! In a full-screen game run as administrator, and only there, no key is pressed and nothing is
//! sent: Windows drops what a normal app sends to it. The owner cuts and pastes, and what was cut is
//! fixed on the clipboard in between when it is clearly in the wrong layout (`Worker::by_itself`).
//! The shortcut forces that or takes it back (`Worker::by_hand`). Everywhere else the clipboard is
//! the owner's: nothing that is cut or copied there is looked at.

use litetray_core::layout_fix::{convert, detect, put_back_at_end, put_back_once, same_text, ByHand, Direction, KeyMap};
use litetray_core::layout_guess::fix_if_clear;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The two layouts the fix converts between, as this PC has them: its Arabic layout (101,
/// 102, 102 AZERTY, any Arabic locale) and its Latin one (US, UK, …). Like radd, it uses
/// what Windows has installed; US English and Arabic (101) only when one is missing.
fn pick_layouts() -> Option<(HKL, HKL)> {
    let mut list = [HKL::default(); 32];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut list)) } as usize;
    let list = &list[..n.min(32)];
    let lang = |h: &HKL| (h.0 as usize & 0x3FF) as u16;
    let ar = list.iter().find(|h| lang(h) == 0x01).copied();
    // English first, else any layout that isn't Arabic (French, German, …).
    let en = list.iter().find(|h| lang(h) == 0x09).or_else(|| list.iter().find(|h| lang(h) != 0x01)).copied();
    Some((en.or_else(|| load_layout(w!("00000409")))?, ar.or_else(|| load_layout(w!("00000401")))?))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Smart,
    ToArabic,
    ToEnglish,
}

pub enum Cmd {
    Fix(Mode),
    Undo,
    /// The clipboard changed with an app in front that is out of reach.
    Copied,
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

/// How long a key stays down, and up, in a game: many look at the keyboard once a frame, and a
/// press that is over sooner is never seen. Two frames at 60 a second.
const GAME_KEY: Duration = Duration::from_millis(34);

fn send(keys: &[INPUT]) {
    unsafe {
        SendInput(keys, std::mem::size_of::<INPUT>() as i32);
    }
}

/// `times` presses of `vk`, all at once.
fn tap(vk: VIRTUAL_KEY, times: usize) {
    send(&[key(vk, false), key(vk, true)].repeat(times));
}

/// Presses `mods`+`vk` `times` times as one batch.
fn combo(mods: &[VIRTUAL_KEY], vk: VIRTUAL_KEY, times: usize) {
    let down = mods.iter().map(|m| key(*m, false));
    let up = mods.iter().rev().map(|m| key(*m, true));
    send(&down.chain([key(vk, false), key(vk, true)].repeat(times)).chain(up).collect::<Vec<_>>());
}

/// Ctrl or Shift held down in a game, from a look at the keyboard before the next key to one
/// after the last. Dropping it lets the key go, whatever happened in between.
struct Held(VIRTUAL_KEY);

impl Held {
    fn new(vk: VIRTUAL_KEY) -> Held {
        send(&[key(vk, false)]);
        let held = Held(vk);
        pump_sleep(GAME_KEY);
        held
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        send(&[key(self.0, true)]);
    }
}

/// One press in a game. `quick`: this game is told of every key, so the press can be over at once.
fn press(vk: VIRTUAL_KEY, quick: bool) {
    if quick {
        tap(vk, 1);
    } else {
        send(&[key(vk, false)]);
        pump_sleep(GAME_KEY);
        send(&[key(vk, true)]);
    }
    pump_sleep(GAME_KEY);
}

/// Sleeps while still answering messages sent to the clipboard window (see `work`).
fn pump_sleep(d: Duration) {
    let end = Instant::now() + d;
    loop {
        let mut msg = MSG::default();
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                // Thread messages (command wake-ups) need no dispatch: the loop drains the channel.
                if !msg.hwnd.is_invalid() {
                    DispatchMessageW(&msg);
                }
            }
        }
        let now = Instant::now();
        if now >= end {
            return;
        }
        std::thread::sleep((end - now).min(Duration::from_millis(5)));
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
        pump_sleep(Duration::from_millis(10));
    }
    true
}

// ---------- clipboard ----------

fn open_clipboard(owner: HWND) -> bool {
    for _ in 0..20 {
        if unsafe { OpenClipboard(Some(owner)) }.is_ok() {
            return true;
        }
        pump_sleep(Duration::from_millis(15));
    }
    false
}

/// Every memory-based clipboard format (GDI handle formats are left out; CF_DIB covers images).
/// None when the clipboard can't be opened: the fix then stops before changing anything,
/// since restoring an empty save would wipe the owner's clipboard.
fn save_clipboard(owner: HWND) -> Option<Vec<(u32, Vec<u8>)>> {
    let mut out = Vec::new();
    if !open_clipboard(owner) {
        return None;
    }
    // OLE's own bookkeeping points at the app that copied; put back raw it would point at a
    // data object that no longer owns the clipboard. Plain formats carry the actual content.
    let ole = unsafe { [RegisterClipboardFormatW(w!("Ole Private Data")), RegisterClipboardFormatW(w!("DataObject"))] };
    unsafe {
        let mut f = 0;
        loop {
            f = EnumClipboardFormats(f);
            if f == 0 {
                break;
            }
            // CF_BITMAP, CF_METAFILEPICT, CF_PALETTE, CF_ENHMETAFILE, CF_OWNERDISPLAY hold handles.
            if matches!(f, 2 | 3 | 9 | 14 | 0x80) || ole.contains(&f) {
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
    Some(out)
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

/// Puts text on the clipboard for the user to paste (kept in clipboard history like any copy).
pub fn copy_text(owner: HWND, text: &str) -> bool {
    if !open_clipboard(owner) {
        return false;
    }
    unsafe {
        let _ = EmptyClipboard();
        let w: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        put(13, std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2)); // CF_UNICODETEXT
        let _ = CloseClipboard();
    }
    true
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
    get_text_up_to(owner, usize::MAX)
}

/// None also when it takes more bytes than that.
fn get_text_up_to(owner: HWND, most: usize) -> Option<String> {
    if !open_clipboard(owner) {
        return None;
    }
    let mut out = None;
    unsafe {
        if let Some(hg) = GetClipboardData(13).ok().map(|h| HGLOBAL(h.0)).filter(|h| GlobalSize(*h) <= most) {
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

/// What is on the clipboard once its number is no longer `seq`. None if that takes longer than `wait`.
fn copied(owner: HWND, seq: u32, wait: Duration, settle: Duration) -> Option<String> {
    let start = Instant::now();
    while unsafe { GetClipboardSequenceNumber() } == seq {
        if start.elapsed() > wait {
            return None;
        }
        pump_sleep(Duration::from_millis(5));
    }
    pump_sleep(settle);
    get_text(owner).filter(|t| !t.is_empty())
}

const C: VIRTUAL_KEY = VIRTUAL_KEY(b'C' as u16);
const V: VIRTUAL_KEY = VIRTUAL_KEY(b'V' as u16);

/// Ctrl+C, then waits for the clipboard to change. None if nothing was copied.
fn copy_selection(owner: HWND) -> Option<String> {
    let seq = unsafe { GetClipboardSequenceNumber() };
    combo(&[VK_CONTROL], C, 1);
    copied(owner, seq, Duration::from_millis(400), Duration::from_millis(20))
}

/// The same in a game.
fn copy_in_game(owner: HWND, quick: bool, wait: Duration) -> Option<String> {
    let seq = unsafe { GetClipboardSequenceNumber() };
    let ctrl = Held::new(VK_CONTROL);
    if quick {
        tap(C, 1);
        return copied(owner, seq, wait, Duration::from_millis(5));
    }
    press(C, false);
    drop(ctrl);
    copied(owner, seq, wait, Duration::from_millis(5))
}

/// The first copy in a game also shows which kind it is. One that is told of every key answers a
/// press that is over at once; one that looks at the keyboard once a frame never sees it (and
/// nothing happens there), so it gets a longer one.
fn first_copy_in_game(owner: HWND) -> Option<(String, bool)> {
    let seq = unsafe { GetClipboardSequenceNumber() };
    {
        let _ctrl = Held::new(VK_CONTROL);
        tap(C, 1);
        if let Some(t) = copied(owner, seq, Duration::from_millis(60), Duration::from_millis(5)) {
            return Some((t, true));
        }
    }
    copy_in_game(owner, false, Duration::from_millis(800)).map(|t| (t, false))
}

fn paste(owner: HWND, text: &str) {
    if set_text(owner, text) {
        combo(&[VK_CONTROL], V, 1);
        // The target app reads the clipboard asynchronously; give it time before restoring.
        pump_sleep(Duration::from_millis(350));
    }
}

fn paste_in_game(owner: HWND, text: &str, quick: bool) {
    if set_text(owner, text) {
        let ctrl = Held::new(VK_CONTROL);
        press(V, quick);
        drop(ctrl);
        pump_sleep(Duration::from_millis(350));
    }
}

/// Puts `original` back where `converted` stands in a game's text box. Taking the letters back one
/// key at a time took 7 seconds for 100 of them, so they are selected in one go. What was selected
/// is copied and compared first: only the converted text is ever replaced.
fn undo_in_game(owner: HWND, converted: &str, original: &str, mut quick: bool) -> bool {
    let n = converted.chars().count();
    let mut late = false;
    let copy = |quick| copy_in_game(owner, quick, Duration::from_millis(400));
    if quick {
        {
            let _shift = Held::new(VK_SHIFT);
            // A window's queue holds 10,000 messages.
            for part in (0..n).step_by(1000) {
                tap(VK_LEFT, (n - part).min(1000));
                pump_sleep(GAME_KEY);
            }
        }
        match copy(true) {
            Some(t) if same_text(&t, converted) => {
                paste_in_game(owner, original, true);
                return true;
            }
            Some(_) => {}
            // Nothing got selected, or the game is stuck for a moment and copies only later. The
            // careful way, then, and a late copy isn't taken for the answer to the next one.
            None => (quick, late) = (false, true),
        }
    }
    // One press each, however long the text is: back to the start of the line, then all of it.
    let shift = Held::new(VK_SHIFT);
    press(VK_HOME, quick);
    drop(shift);
    if late {
        copy(false);
    }
    let line = copy(quick);
    if let Some(t) = line.as_deref().and_then(|t| put_back_at_end(t, converted, original)) {
        paste_in_game(owner, &t, quick);
        return true;
    }
    let ctrl = Held::new(VK_CONTROL);
    press(VIRTUAL_KEY(b'A' as u16), quick);
    drop(ctrl);
    let all = copy(quick);
    if let Some(t) = all.as_deref().and_then(|t| put_back_once(t, converted, original)) {
        paste_in_game(owner, &t, quick);
        return true;
    }
    if all.is_some() {
        press(VK_RIGHT, quick); // nothing stays selected
    }
    if quick || (all.is_some() && all != line) {
        return false; // all of it was seen, and the converted text isn't in it (any more)
    }
    // A game that looks at the keyboard once a frame and knows neither of the two.
    let shift = Held::new(VK_SHIFT);
    for _ in 0..n {
        press(VK_LEFT, false);
    }
    drop(shift);
    let found = copy(false).is_some_and(|t| same_text(&t, converted));
    if found {
        paste_in_game(owner, original, false);
    } else {
        press(VK_RIGHT, false);
    }
    found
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
    window: isize,
    original: String,
    converted: String,
    /// The game it was in is told of every key, so its keys can go out all at once.
    quick: bool,
    back_to: isize,
}

pub enum Outcome {
    Converted(Direction),
    Undone,
    /// On the clipboard only, for the owner to paste: the fixed text, or the one before it.
    ToPaste { fixed: bool },
    /// Nothing to do (no text, nothing changed, terminal, keys still held).
    Skipped(&'static str),
}

fn window_pid(h: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

/// The clipboard's number when the window in front came there.
static AT_FRONT: AtomicU32 = AtomicU32::new(0);

/// Another window came to the front. A copy made from now on is most likely its own.
pub fn came_to_front() {
    AT_FRONT.store(unsafe { GetClipboardSequenceNumber() }, Ordering::Relaxed);
}

/// What is on the clipboard was copied in the app of this window, as far as Windows can say. An
/// app may copy without giving its name; then it has to have happened since it came to the front.
fn copied_in(h: HWND) -> bool {
    match unsafe { GetClipboardOwner() } {
        Ok(owner) if !owner.is_invalid() => window_pid(owner) == window_pid(h),
        _ => AT_FRONT.load(Ordering::Relaxed) != unsafe { GetClipboardSequenceNumber() },
    }
}

/// Windows tells this window of every change of the clipboard (WM_CLIPBOARDUPDATE), or no more.
/// Only while a game that is out of reach is in front; the rest of the day nothing listens.
pub fn watch_copies(hwnd: HWND, on: bool) -> bool {
    unsafe {
        if on {
            AddClipboardFormatListener(hwnd).is_ok()
        } else {
            let _ = RemoveClipboardFormatListener(hwnd);
            false
        }
    }
}

/// An app run as administrator, and LiteTray isn't: Windows drops keys sent there, so the copy
/// and paste would silently do nothing.
pub fn out_of_reach(h: HWND) -> bool {
    runs_as_admin(window_pid(h)) && !runs_as_admin(std::process::id())
}

fn runs_as_admin(pid: u32) -> bool {
    use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows::Win32::System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut tok = HANDLE::default();
        let mut out = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = OpenProcessToken(p, TOKEN_QUERY, &mut tok).is_ok()
            && GetTokenInformation(tok, TokenElevation, Some(&mut out as *mut _ as *mut _), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut len).is_ok();
        if !tok.is_invalid() {
            let _ = CloseHandle(tok);
        }
        let _ = CloseHandle(p);
        ok && out.TokenIsElevated != 0
    }
}

/// The one place where the owner cuts and pastes: a full-screen game that is out of reach.
fn by_hand_here(h: HWND) -> bool {
    !h.is_invalid() && !is_terminal(h) && foreground_is_fullscreen() && out_of_reach(h)
}

struct Worker {
    owner: HWND,
    en: KeyMap,
    ar: KeyMap,
    en_hkl: isize,
    ar_hkl: isize,
    last: Option<Last>,
    hand: Option<ByHand>,
}

impl Worker {
    /// The two key maps for a direction: from, to.
    fn maps(&self, dir: Direction) -> (&KeyMap, &KeyMap) {
        match dir {
            Direction::ToArabic => (&self.en, &self.ar),
            Direction::ToEnglish => (&self.ar, &self.en),
        }
    }

    /// The shortcut in a game that is out of reach: the owner cut the text there, it is fixed on the
    /// clipboard, and the owner pastes it. Nothing is sent to the app, its layout included. Only
    /// text copied there is touched; what was copied elsewhere before stays as it is.
    /// No outcome of it shows a notice: the owner found them in the way.
    fn by_hand(&mut self, fg: HWND, mode: Mode) -> Outcome {
        if unsafe { IsClipboardFormatAvailable(13) }.is_err() {
            return Outcome::Skipped("nothing copied");
        }
        let Some(text) = get_text(self.owner) else { return Outcome::Skipped("copied text out of reach") };
        let wanted = match mode {
            Mode::Smart => None,
            Mode::ToArabic => Some(Direction::ToArabic),
            Mode::ToEnglish => Some(Direction::ToEnglish),
        };
        // Pressed again: the other form of the same text.
        let shown = self.hand.as_ref().is_some_and(|h| h.is_shown(&text));
        if shown && self.hand.as_ref().is_some_and(|h| wanted.is_none_or(|d| d == h.other().1)) {
            return self.turn_by_hand();
        }
        if text.is_empty() || !(shown || copied_in(fg)) {
            return Outcome::Skipped("nothing copied");
        }
        let Some(dir) = wanted.or_else(|| detect(&text)) else { return Outcome::Skipped("nothing to fix") };
        let (from, to) = self.maps(dir);
        let out = convert(&text, from, to);
        if out == text {
            return Outcome::Skipped("nothing to fix");
        }
        if !copy_text(self.owner, &out) {
            return Outcome::Skipped("copied text out of reach");
        }
        self.hand = Some(ByHand::new(text, out, dir));
        Outcome::ToPaste { fixed: true }
    }

    /// Something was cut or copied in a full-screen game that is out of reach. Text clearly in the
    /// wrong layout is fixed on the clipboard at once, so cutting and pasting is all it takes; any
    /// other stays. Windows doesn't say which keys are down there, so a copy is taken like a cut.
    fn by_itself(&mut self) -> Outcome {
        let fg = unsafe { GetForegroundWindow() };
        // LiteTray's own change of the clipboard ends here too: it isn't the game's.
        if !by_hand_here(fg) || unsafe { IsClipboardFormatAvailable(13) }.is_err() || !copied_in(fg) {
            return Outcome::Skipped("not from a game");
        }
        let seq = unsafe { GetClipboardSequenceNumber() };
        let Some(text) = get_text_up_to(self.owner, 4096) else { return Outcome::Skipped("no chat line") };
        // The owner had this one put back: it is meant to be so.
        if self.hand.as_ref().is_some_and(|h| !h.is_fixed() && h.is_shown(&text)) {
            return Outcome::Skipped("put back before");
        }
        let Some((out, dir)) = fix_if_clear(&text, &self.en, &self.ar) else { return Outcome::Skipped("not clearly in the wrong layout") };
        if unsafe { GetClipboardSequenceNumber() } != seq || !copy_text(self.owner, &out) {
            return Outcome::Skipped("copied text out of reach");
        }
        self.hand = Some(ByHand::new(text, out, dir));
        Outcome::ToPaste { fixed: true }
    }

    /// Puts the other form of the text on the clipboard.
    fn turn_by_hand(&mut self) -> Outcome {
        let owner = self.owner;
        let Some(h) = self.hand.as_mut() else { return Outcome::Skipped("nothing to undo") };
        if !copy_text(owner, h.other().0) {
            return Outcome::Skipped("copied text out of reach");
        }
        h.turn();
        Outcome::ToPaste { fixed: h.is_fixed() }
    }

    fn fix(&mut self, mode: Mode) -> Outcome {
        let fg = unsafe { GetForegroundWindow() };
        if by_hand_here(fg) {
            return self.by_hand(fg, mode);
        }
        if !wait_for_release() {
            return Outcome::Skipped("keys held");
        }
        let fg = unsafe { GetForegroundWindow() };
        if fg.is_invalid() || is_terminal(fg) {
            return Outcome::Skipped("terminal");
        }
        // It came to the front while the keys were let go.
        if by_hand_here(fg) {
            return self.by_hand(fg, mode);
        }
        if out_of_reach(fg) {
            return Outcome::Skipped("admin window");
        }
        let Some(saved) = save_clipboard(self.owner) else { return Outcome::Skipped("clipboard busy") };
        // Only selected text is converted (the owner selects first, then presses the shortcut).
        let game = foreground_is_fullscreen();
        let copy = if game { first_copy_in_game(self.owner) } else { copy_selection(self.owner).map(|t| (t, false)) };
        let Some((text, quick)) = copy.filter(|_| !line_copy(self.owner)) else {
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
        let (from, to) = self.maps(dir);
        let (hkl, back) = match dir {
            Direction::ToArabic => (self.ar_hkl, self.en_hkl),
            Direction::ToEnglish => (self.en_hkl, self.ar_hkl),
        };
        let out = convert(&text, from, to);
        if out == text {
            restore_clipboard(self.owner, &saved);
            return Outcome::Skipped("nothing to change");
        }
        if game {
            paste_in_game(self.owner, &out, quick);
        } else {
            paste(self.owner, &out);
        }
        restore_clipboard(self.owner, &saved);
        switch_layout(fg, hkl);
        self.last = Some(Last { window: fg.0 as isize, original: text, converted: out, quick, back_to: back });
        Outcome::Converted(dir)
    }

    fn undo(&mut self) -> Outcome {
        let fg = unsafe { GetForegroundWindow() };
        if by_hand_here(fg) {
            let there = self.hand.as_ref().is_some_and(|h| h.is_fixed() && get_text(self.owner).is_some_and(|t| h.is_shown(&t)));
            return if there { self.turn_by_hand() } else { Outcome::Skipped("nothing to undo") };
        }
        if !wait_for_release() {
            return Outcome::Skipped("keys held");
        }
        let fg = unsafe { GetForegroundWindow() };
        let Some(last) = self.last.take() else { return Outcome::Skipped("nothing to undo") };
        if last.window != fg.0 as isize {
            return Outcome::Skipped("other window");
        }
        let Some(saved) = save_clipboard(self.owner) else {
            self.last = Some(last);
            return Outcome::Skipped("clipboard busy");
        };
        if foreground_is_fullscreen() {
            if !undo_in_game(self.owner, &last.converted, &last.original, last.quick) {
                restore_clipboard(self.owner, &saved);
                // Pressed again, it takes the careful way.
                self.last = Some(Last { quick: false, ..last });
                return Outcome::Skipped("text changed");
            }
        } else {
            combo(&[VK_SHIFT], VK_LEFT, last.converted.chars().count());
            pump_sleep(Duration::from_millis(30));
            paste(self.owner, &last.original);
        }
        restore_clipboard(self.owner, &saved);
        switch_layout(fg, last.back_to);
        Outcome::Undone
    }
}

/// How long the worker waits for another shortcut before it goes.
const QUIET_MS: u32 = 20_000;

struct Shared {
    /// To the worker, and its thread, while there is one.
    slot: Mutex<Option<(Sender<Cmd>, u32)>>,
    /// The last conversion, for undo. It outlives the worker.
    last: Mutex<Option<Last>>,
    /// The same for text fixed on the clipboard only.
    hand: Mutex<Option<ByHand>>,
    done: Box<dyn Fn(Outcome) + Send + Sync>,
}

/// Sends commands to the worker and wakes its message loop. The worker is there only around a
/// shortcut: the first one starts it.
pub struct FixSender(Arc<Shared>);

/// `done` gets each outcome (for logging or a notice).
pub fn sender(done: impl Fn(Outcome) + Send + Sync + 'static) -> FixSender {
    FixSender(Arc::new(Shared { slot: Mutex::new(None), last: Mutex::new(None), hand: Mutex::new(None), done: Box::new(done) }))
}

impl FixSender {
    pub fn send(&self, cmd: Cmd) {
        let mut slot = self.0.slot.lock().unwrap();
        if let Some((tx, thread)) = slot.as_ref() {
            let _ = tx.send(cmd);
            let _ = unsafe { PostThreadMessageW(*thread, WM_APP, WPARAM(0), LPARAM(0)) };
            return;
        }
        let (tx, rx) = channel::<Cmd>();
        let (id_tx, id_rx) = std::sync::mpsc::sync_channel::<u32>(1);
        let _ = tx.send(cmd);
        let me = self.0.clone();
        if std::thread::Builder::new().name("layout-fix".into()).spawn(move || work(&me, rx, id_tx)).is_ok() {
            *slot = Some((tx, id_rx.recv().unwrap_or(0)));
        }
    }
}

/// The worker.
///
/// Its window owns the clipboard after every conversion, so its thread must keep
/// processing messages: another app's EmptyClipboard (its next Ctrl+C) sends the owner
/// WM_DESTROYCLIPBOARD and waits for it. The thread waits for messages, not on the channel. When
/// it goes, its window goes, and what it put on the clipboard stays there (it is all plain data).
fn work(all: &Shared, rx: Receiver<Cmd>, id_tx: SyncSender<u32>) {
    let mut msg = MSG::default();
    // Creates this thread's message queue before the id is handed out.
    unsafe {
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
    }
    let _ = id_tx.send(unsafe { windows::Win32::System::Threading::GetCurrentThreadId() });
    let owner = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("LiteTrayClipboard"), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) }.unwrap_or_default();
    let last = all.last.lock().unwrap().take();
    let hand = all.hand.lock().unwrap().take();
    let mut wk = pick_layouts().map(|(en, ar)| Worker { owner, en: keymap(en), ar: keymap(ar), en_hkl: en.0 as isize, ar_hkl: ar.0 as isize, last, hand });
    loop {
        while let Ok(cmd) = rx.try_recv() {
            if let Some(wk) = wk.as_mut() {
                (all.done)(match cmd {
                    Cmd::Fix(m) => wk.fix(m),
                    Cmd::Undo => wk.undo(),
                    Cmd::Copied => wk.by_itself(),
                });
            }
        }
        // Until a command's wake-up message, a message for the clipboard window, or long enough.
        if unsafe { MsgWaitForMultipleObjectsEx(None, QUIET_MS, QS_ALLINPUT, MWMO_INPUTAVAILABLE) } == WAIT_TIMEOUT {
            // Nothing can be sent while the slot is held, so no command is lost on the way out.
            let mut slot = all.slot.lock().unwrap();
            if let Ok(cmd) = rx.try_recv() {
                drop(slot);
                if let Some(wk) = wk.as_mut() {
                    (all.done)(match cmd {
                        Cmd::Fix(m) => wk.fix(m),
                        Cmd::Undo => wk.undo(),
                        Cmd::Copied => wk.by_itself(),
                    });
                }
                continue;
            }
            if let Some(w) = wk {
                *all.last.lock().unwrap() = w.last;
                *all.hand.lock().unwrap() = w.hand;
            }
            let _ = unsafe { DestroyWindow(owner) };
            *slot = None;
            return;
        }
        while unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool() {
            if !msg.hwnd.is_invalid() {
                unsafe { DispatchMessageW(&msg) };
            }
        }
    }
}

/// A full-screen app (a game) is in front: the fix hotkeys are released so Ctrl+K and friends
/// reach the game, unless they are to work there too.
pub fn foreground_is_fullscreen() -> bool {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() || matches!(class_of(fg).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
            return false;
        }
        let mut r = RECT::default();
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetWindowRect(fg, &mut r).is_err() || !GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
            return false;
        }
        let rect = |r: RECT| (r.left, r.top, r.right, r.bottom);
        litetray_core::placement::is_fullscreen(GetWindowLongW(fg, GWL_STYLE) as u32, rect(r), rect(mi.rcMonitor))
    }
}

/// Exposed for tests and probes: the key maps Windows reports for English and Arabic.
pub fn installed_maps() -> Option<(KeyMap, KeyMap)> {
    let (en, ar) = pick_layouts()?;
    Some((keymap(en), keymap(ar)))
}
