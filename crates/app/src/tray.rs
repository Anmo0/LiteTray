//! Shell_NotifyIcon wrapper. Icons are re-added when Explorer restarts (TaskbarCreated, R7).

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

pub const WM_TRAY: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 1;

pub struct TrayIcon {
    hwnd: HWND,
    id: u32,
    icon: Option<HICON>,
    tip: String,
    added: bool,
    /// Where another process says the icon is (this one has none of its own then).
    pub at: Option<RECT>,
}

fn fill(dst: &mut [u16], s: &str) {
    let n = dst.len() - 1;
    for (i, c) in s.encode_utf16().take(n).enumerate() {
        dst[i] = c;
    }
}

impl TrayIcon {
    pub fn new(hwnd: HWND, id: u32) -> Self {
        Self { hwnd, id, icon: None, tip: String::new(), added: false, at: None }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: self.id,
            uFlags: NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP | NIF_ICON,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icon.unwrap_or_default(),
            ..Default::default()
        };
        fill(&mut nid.szTip, &self.tip);
        nid
    }

    /// Sets icon and tooltip, adding the icon if it isn't shown yet. Takes ownership of `icon`.
    pub fn set(&mut self, icon: Option<HICON>, tip: &str) {
        if let (Some(old), Some(_)) = (self.icon, icon) {
            unsafe {
                let _ = DestroyIcon(old);
            }
        }
        if icon.is_some() {
            self.icon = icon;
        }
        self.tip = tip.to_string();
        if self.added {
            unsafe {
                let _ = Shell_NotifyIconW(NIM_MODIFY, &self.data());
            }
        } else {
            self.add();
        }
    }

    /// (Re-)adds the icon, e.g. after Explorer restarted.
    pub fn add(&mut self) {
        let mut nid = self.data();
        unsafe {
            self.added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
            nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &nid);
        }
    }

    /// A Windows notification from this icon, its picture `icon` (a device glyph, say); LiteTray's icon if None.
    /// The icon is destroyed afterwards.
    pub fn notify_with(&self, title: &str, text: &str, icon: Option<HICON>) {
        let mut nid = self.data();
        nid.uFlags = NIF_INFO;
        nid.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
        if let Some(i) = icon {
            nid.hBalloonIcon = i;
        }
        fill(&mut nid.szInfoTitle, title);
        fill(&mut nid.szInfo, text);
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
            if let Some(i) = icon {
                let _ = DestroyIcon(i);
            }
        }
    }

    pub fn remove(&mut self) {
        if self.added {
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
            }
            self.added = false;
        }
    }

    pub fn mark_lost(&mut self) {
        self.added = false;
    }

    pub fn is_added(&self) -> bool {
        self.added
    }

    pub fn tip(&self) -> &str {
        &self.tip
    }

    /// Screen rectangle of the icon, for placing the flyout.
    pub fn rect(&self) -> Option<RECT> {
        if self.at.is_some() || !self.added {
            return self.at;
        }
        let id = NOTIFYICONIDENTIFIER {
            cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: self.hwnd,
            uID: self.id,
            ..Default::default()
        };
        unsafe { Shell_NotifyIconGetRect(&id).ok() }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        self.remove();
        if let Some(i) = self.icon.take() {
            unsafe {
                let _ = DestroyIcon(i);
            }
        }
    }
}
