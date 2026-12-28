//! Minimal HID access: enumerate interfaces, feature/output reports, timed input reads.

use std::time::Duration;
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

#[derive(Clone, Debug)]
pub struct Info {
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub input_len: usize,
    pub output_len: usize,
    pub feature_len: usize,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn open(path: &str, access: u32, overlapped: bool) -> Option<HANDLE> {
    let p = wide(path);
    let flags = if overlapped { FILE_FLAG_OVERLAPPED } else { FILE_FLAGS_AND_ATTRIBUTES(0) };
    unsafe { CreateFileW(PCWSTR(p.as_ptr()), access, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, flags, None) }.ok()
}

fn describe(path: &str) -> Option<Info> {
    // Access 0 is enough for attributes and caps, even on devices held by other apps.
    let h = open(path, 0, false)?;
    let mut info = None;
    unsafe {
        let mut a = HIDD_ATTRIBUTES { Size: std::mem::size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
        let mut pp = PHIDP_PREPARSED_DATA::default();
        if HidD_GetAttributes(h, &mut a) && HidD_GetPreparsedData(h, &mut pp) {
            let mut caps = HIDP_CAPS::default();
            if HidP_GetCaps(pp, &mut caps).is_ok() {
                info = Some(Info {
                    path: path.to_string(),
                    vid: a.VendorID,
                    pid: a.ProductID,
                    usage_page: caps.UsagePage,
                    usage: caps.Usage,
                    input_len: caps.InputReportByteLength as usize,
                    output_len: caps.OutputReportByteLength as usize,
                    feature_len: caps.FeatureReportByteLength as usize,
                });
            }
            let _ = HidD_FreePreparsedData(pp);
        }
        let _ = CloseHandle(h);
    }
    info
}

/// The device's product name ("Razer DeathAdder V3 Pro"), asked only when needed: it's a round
/// trip to the device. A name once read is kept per interface path (paths change when a device
/// is plugged into another port), so later battery rounds don't ask again.
pub fn product(path: &str) -> Option<String> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static NAMES: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let names = NAMES.get_or_init(Default::default);
    if let Some(n) = names.lock().ok().and_then(|m| m.get(path).cloned()) {
        return Some(n);
    }
    let name = ask_product(path)?;
    if let Ok(mut m) = names.lock() {
        // A handful of devices in practice; the cap only guards against a pathological churn.
        if m.len() > 256 {
            m.clear();
        }
        m.insert(path.to_string(), name.clone());
    }
    Some(name)
}

fn ask_product(path: &str) -> Option<String> {
    let h = open(path, 0, false)?;
    let mut buf = [0u16; 128];
    let ok = unsafe { HidD_GetProductString(h, buf.as_mut_ptr() as _, (buf.len() * 2) as u32) };
    unsafe {
        let _ = CloseHandle(h);
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..n]).trim().to_string();
    (ok && !s.is_empty()).then_some(s)
}

/// A Bluetooth HID interface: those batteries come from Windows (bluetooth.rs) instead.
pub fn is_bluetooth(path: &str) -> bool {
    let p = path.to_ascii_lowercase();
    p.contains("{00001124-") || p.contains("{00001812-") || p.contains("bthle")
}

/// Every present HID interface. Reuses descriptors for unchanged interface paths so repeated
/// refreshes only open newly arrived interfaces (never caching failed describes).
pub fn list() -> Vec<Info> {
    use std::collections::{HashMap, HashSet};
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<String, Info>>> = OnceLock::new();
    let current = paths();
    let live: HashSet<&str> = current.iter().map(String::as_str).collect();
    let cache = CACHE.get_or_init(Default::default);
    let mut cached = cache.lock().unwrap();
    cached.retain(|p, _| live.contains(p.as_str()));
    let mut out = Vec::with_capacity(current.len());
    for p in current {
        if let Some(info) = cached.get(&p) {
            out.push(info.clone());
        } else if let Some(info) = describe(&p) {
            cached.insert(p, info.clone());
            out.push(info);
        }
    }
    out
}

/// Asked of the configuration manager itself: setupapi.dll, the usual way, brings Windows'
/// certificate libraries along and keeps them in the process.
fn paths() -> Vec<String> {
    let guid = unsafe { HidD_GetHidGuid() };
    // A device may come between the two calls: then once more.
    for _ in 0..3 {
        let mut n = 0u32;
        if unsafe { CM_Get_Device_Interface_List_SizeW(&mut n, &guid, None, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) } != CR_SUCCESS {
            break;
        }
        let mut buf = vec![0u16; n as usize];
        match unsafe { CM_Get_Device_Interface_ListW(&guid, None, &mut buf, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) } {
            CR_SUCCESS => return strings(&buf),
            CR_BUFFER_SMALL => continue,
            _ => break,
        }
    }
    Vec::new()
}

/// The strings of a list as Windows gives it: one after the other, each ended by a zero.
pub(crate) fn strings(list: &[u16]) -> Vec<String> {
    list.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
}

/// An open HID interface (read/write, overlapped for timed reads).
pub struct Dev(HANDLE);

impl Drop for Dev {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

impl Dev {
    pub fn open(path: &str) -> Option<Self> {
        open(path, (GENERIC_READ | GENERIC_WRITE).0, true).map(Dev)
    }

    /// Opens with no read/write access: enough for feature reports, and the only way into
    /// mouse and keyboard collections, which Windows holds exclusively.
    pub fn open_for_features(path: &str) -> Option<Self> {
        open(path, 0, false).map(Dev)
    }

    /// `buf[0]` is the report ID.
    pub fn set_feature(&self, buf: &[u8]) -> bool {
        unsafe { HidD_SetFeature(self.0, buf.as_ptr() as _, buf.len() as u32) }
    }

    /// `buf[0]` must hold the report ID on entry.
    pub fn get_feature(&self, buf: &mut [u8]) -> bool {
        unsafe { HidD_GetFeature(self.0, buf.as_mut_ptr() as _, buf.len() as u32) }
    }

    /// `buf[0]` is the report ID.
    pub fn set_output(&self, buf: &[u8]) -> bool {
        unsafe { HidD_SetOutputReport(self.0, buf.as_ptr() as _, buf.len() as u32) }
    }

    /// Writes an output report over the interrupt pipe (what most vendor tools use); `buf[0]` is
    /// the report ID and `buf` is padded to the report length. Falls back to a control transfer.
    pub fn write(&self, buf: &[u8], report_len: usize) -> bool {
        let mut b = buf.to_vec();
        if b.len() < report_len {
            b.resize(report_len, 0);
        }
        let sent = unsafe {
            let Ok(ev) = CreateEventW(None, true, false, PCWSTR::null()) else { return false };
            let mut ov = OVERLAPPED { hEvent: ev, ..Default::default() };
            let mut n = 0u32;
            let ok = match WriteFile(self.0, Some(&b), None, Some(&mut ov)) {
                Ok(()) => true,
                Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {
                    if WaitForSingleObject(ev, 500) == WAIT_OBJECT_0 {
                        GetOverlappedResult(self.0, &ov, &mut n, false).is_ok()
                    } else {
                        let _ = CancelIoEx(self.0, Some(&ov));
                        let _ = GetOverlappedResult(self.0, &ov, &mut n, true);
                        false
                    }
                }
                Err(_) => false,
            };
            let _ = CloseHandle(ev);
            ok
        };
        sent || self.set_output(&b)
    }

    /// One input report (report ID first), or None after `timeout`.
    pub fn read(&self, len: usize, timeout: Duration) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; len];
        unsafe {
            let ev = CreateEventW(None, true, false, PCWSTR::null()).ok()?;
            let mut ov = OVERLAPPED { hEvent: ev, ..Default::default() };
            let mut got = 0u32;
            let started = ReadFile(self.0, Some(&mut buf), None, Some(&mut ov));
            let ok = match started {
                Ok(()) => GetOverlappedResult(self.0, &ov, &mut got, false).is_ok(),
                Err(e) if e.code() == ERROR_IO_PENDING.to_hresult() => {
                    if WaitForSingleObject(ev, timeout.as_millis() as u32) == WAIT_OBJECT_0 {
                        GetOverlappedResult(self.0, &ov, &mut got, false).is_ok()
                    } else {
                        let _ = CancelIoEx(self.0, Some(&ov));
                        let _ = GetOverlappedResult(self.0, &ov, &mut got, true);
                        false
                    }
                }
                Err(_) => false,
            };
            let _ = CloseHandle(ev);
            ok.then(|| {
                buf.truncate(got as usize);
                buf
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::PWSTR;

    /// As setupapi.dll lists them.
    fn paths_the_usual_way() -> Vec<String> {
        let mut out = Vec::new();
        unsafe {
            let guid = HidD_GetHidGuid();
            let set = SetupDiGetClassDevsW(Some(&guid), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE).unwrap();
            for i in 0.. {
                let mut ifd = SP_DEVICE_INTERFACE_DATA { cbSize: std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
                if SetupDiEnumDeviceInterfaces(set, None, &guid, i, &mut ifd).is_err() {
                    break;
                }
                let mut need = 0u32;
                let _ = SetupDiGetDeviceInterfaceDetailW(set, &ifd, None, 0, Some(&mut need), None);
                let mut buf = vec![0u8; need as usize];
                let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
                (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                SetupDiGetDeviceInterfaceDetailW(set, &ifd, Some(detail), need, None, None).unwrap();
                out.push(PWSTR((*detail).DevicePath.as_ptr() as *mut u16).to_string().unwrap());
            }
            let _ = SetupDiDestroyDeviceInfoList(set);
        }
        out
    }

    #[test]
    fn lists_the_same_interfaces_as_setupapi() {
        let sorted = |mut v: Vec<String>| {
            v.iter_mut().for_each(|p| p.make_ascii_lowercase());
            v.sort();
            v
        };
        let (mine, theirs) = (sorted(paths()), sorted(paths_the_usual_way()));
        println!("{} HID interfaces", mine.len());
        assert_eq!(mine, theirs);
    }
}
