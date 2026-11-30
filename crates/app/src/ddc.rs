//! DDC/CI brightness (VCP 0x10). One worker thread per monitor; slider drags are coalesced
//! so only the latest value is written, at most every ~100 ms (R4). Never polled.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;
use windows::core::{BOOL, PCWSTR};
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::{HANDLE, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::*;

const VCP_BRIGHTNESS: u8 = 0x10;

/// One physical monitor reachable over DDC/CI.
pub struct Monitor {
    /// EDID manufacturer + product code, e.g. "BNQ7F32" (ZOWIE) or "AUS27EF" (ASUS).
    pub edid: String,
    /// GDI device name, e.g. `\\.\DISPLAY2`.
    pub gdi: String,
    pub rect: RECT,
    handle: HANDLE,
}

// The physical monitor handle is only used from its own worker thread.
unsafe impl Send for Monitor {}

impl Drop for Monitor {
    fn drop(&mut self) {
        let pm = [PHYSICAL_MONITOR { hPhysicalMonitor: self.handle, szPhysicalMonitorDescription: [0; 128] }];
        unsafe {
            let _ = DestroyPhysicalMonitors(&pm);
        }
    }
}

impl Monitor {
    /// (current, max) brightness. About 40 ms; call on the worker thread.
    pub fn read(&self) -> Option<(u32, u32)> {
        let (mut cur, mut max) = (0u32, 0u32);
        let ok = unsafe { GetVCPFeatureAndVCPFeatureReply(self.handle, VCP_BRIGHTNESS, None, &mut cur, Some(&mut max)) };
        (ok != 0 && max > 0).then_some((cur, max))
    }

    pub fn write(&self, value: u32) -> bool {
        unsafe { SetVCPFeature(self.handle, VCP_BRIGHTNESS, value) != 0 }
    }
}

/// `MONITOR\BNQ7F32\{...}\0007` → `BNQ7F32`.
pub fn edid_from_device_id(id: &str) -> Option<String> {
    let mut it = id.split('\\');
    (it.next()? == "MONITOR").then(|| it.next().map(str::to_string)).flatten()
}

fn wide_to_string(w: &[u16]) -> String {
    String::from_utf16_lossy(&w[..w.iter().position(|&c| c == 0).unwrap_or(w.len())])
}

/// EDID ID of the monitor on a GDI display (`\\.\DISPLAY2`).
pub fn edid_of_gdi(gdi: &str) -> Option<String> {
    let name: Vec<u16> = gdi.encode_utf16().chain(Some(0)).collect();
    let mut dd = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    unsafe { EnumDisplayDevicesW(PCWSTR(name.as_ptr()), 0, &mut dd, 0) }.as_bool().then_some(())?;
    edid_from_device_id(&wide_to_string(&dd.DeviceID))
}

/// Every display: (HMONITOR, GDI name, monitor rect).
pub fn displays() -> Vec<(HMONITOR, String, RECT)> {
    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
        let v = &mut *(lp.0 as *mut Vec<(HMONITOR, String, RECT)>);
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(h, &mut mi as *mut _ as *mut MONITORINFO).as_bool() {
            v.push((h, wide_to_string(&mi.szDevice), mi.monitorInfo.rcMonitor));
        }
        true.into()
    }
    let mut v: Vec<(HMONITOR, String, RECT)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

/// Monitors with a DDC/CI handle, keyed by EDID.
pub fn monitors() -> Vec<Monitor> {
    let mut out = Vec::new();
    for (h, gdi, rect) in displays() {
        let Some(edid) = edid_of_gdi(&gdi) else { continue };
        let mut n = 0u32;
        if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(h, &mut n) }.is_err() || n == 0 {
            continue;
        }
        let mut pms = vec![PHYSICAL_MONITOR::default(); n as usize];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(h, &mut pms) }.is_err() {
            continue;
        }
        // One physical monitor per HMONITOR on this PC; close any extras.
        let first = pms[0].hPhysicalMonitor;
        if pms.len() > 1 {
            unsafe {
                let _ = DestroyPhysicalMonitors(&pms[1..]);
            }
        }
        out.push(Monitor { edid, gdi, rect, handle: first });
    }
    out
}

/// Messages to a monitor worker.
pub enum Cmd {
    Set(u32),
    Read,
}

/// Runs a monitor on its own thread. `on_read` gets (edid, current, max).
pub fn spawn_worker(m: Monitor, on_read: impl Fn(&str, u32, u32) + Send + 'static) -> Sender<Cmd> {
    let (tx, rx): (Sender<Cmd>, Receiver<Cmd>) = channel();
    std::thread::spawn(move || {
        while let Ok(first) = rx.recv() {
            // Coalesce: keep only the newest Set, but honour any Read.
            let (mut set, mut read) = (None, false);
            for c in std::iter::once(first).chain(rx.try_iter()) {
                match c {
                    Cmd::Set(v) => set = Some(v),
                    Cmd::Read => read = true,
                }
            }
            if let Some(v) = set {
                m.write(v);
                std::thread::sleep(Duration::from_millis(100));
            }
            if read {
                if let Some((c, x)) = m.read() {
                    on_read(&m.edid, c, x);
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edid_parse() {
        assert_eq!(edid_from_device_id(r"MONITOR\BNQ7F32\{4d36e96e-e325-11ce-bfc1-08002be10318}\0007").as_deref(), Some("BNQ7F32"));
        assert_eq!(edid_from_device_id(r"PCI\VEN_10DE"), None);
        assert_eq!(edid_from_device_id(""), None);
    }
}

/// Monitor name from the EDID Windows stored for this EDID ID (first instance with a name).
pub fn friendly_name(edid: &str) -> Option<String> {
    use windows::Win32::System::Registry::*;
    let base = format!(r"SYSTEM\CurrentControlSet\Enum\DISPLAY\{edid}");
    let mut key = HKEY::default();
    let wbase: Vec<u16> = base.encode_utf16().chain(Some(0)).collect();
    unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, PCWSTR(wbase.as_ptr()), None, KEY_READ, &mut key) }.ok().ok()?;
    let mut found = None;
    for i in 0.. {
        let mut name = [0u16; 256];
        let mut len = name.len() as u32;
        if unsafe { RegEnumKeyExW(key, i, Some(windows::core::PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None) }.is_err() {
            break;
        }
        let sub = format!(r"{}\Device Parameters", String::from_utf16_lossy(&name[..len as usize]));
        let wsub: Vec<u16> = sub.encode_utf16().chain(Some(0)).collect();
        let mut buf = [0u8; 512];
        let mut blen = buf.len() as u32;
        let r = unsafe { RegGetValueW(key, PCWSTR(wsub.as_ptr()), windows::core::w!("EDID"), RRF_RT_REG_BINARY, None, Some(buf.as_mut_ptr() as _), Some(&mut blen)) };
        if r.is_ok() {
            if let Some(n) = litetray_core::edid::monitor_name(&buf[..blen as usize]) {
                found = Some(n);
                break;
            }
        }
    }
    unsafe {
        let _ = RegCloseKey(key);
    }
    found
}
