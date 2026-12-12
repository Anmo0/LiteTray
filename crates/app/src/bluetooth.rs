//! Battery levels Windows already knows for Bluetooth devices (the level shown in Settings >
//! Bluetooth & devices). Works for any Bluetooth headset, mouse or keyboard that reports one,
//! with no vendor code. Windows keeps the level on one of the device's driver nodes; the
//! device's own name is on its BTHENUM\DEV_ / BTHLE\DEV_ node in the same container.
//!
//! Listing every device node on the PC is the costly part (hundreds of nodes), so that is done
//! only by `enumerators`, when devices change; each read then asks just the Bluetooth
//! enumerators it found (BTHENUM, BTHLE, BTHLEDEVICE, ...).

use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::*;
use windows::Win32::Foundation::DEVPROPKEY;

/// {104EA319-6EE2-4701-BD47-8DDBF425BBE5},2: battery percent, a byte.
const BATTERY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };
/// {83DA6326-97A6-4088-9453-A1923F573B29},15: connected right now, a boolean. Paired devices stay
/// listed (with their last battery level) while switched off, so this filters them out.
const CONNECTED: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29), pid: 15 };

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// The device's container id, stable across reconnects: the settings key.
    pub id: String,
    pub name: String,
    pub percent: u8,
}

struct Node {
    instance: String,
    name: String,
    container: GUID,
    battery: Option<u8>,
    /// None when the node doesn't say.
    connected: Option<bool>,
}

fn prop(set: HDEVINFO, dev: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    unsafe {
        let mut ty = DEVPROPTYPE::default();
        let mut need = 0u32;
        let _ = SetupDiGetDevicePropertyW(set, dev, key, &mut ty, None, Some(&mut need), 0);
        if need == 0 {
            return None;
        }
        let mut buf = vec![0u8; need as usize];
        SetupDiGetDevicePropertyW(set, dev, key, &mut ty, Some(&mut buf), None, 0).ok()?;
        Some(buf)
    }
}

fn text(buf: &[u8]) -> String {
    let w: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&w)
}

/// Calls `each` with every present device node of `enumerator` (None: every node on the PC).
fn for_each_node(enumerator: Option<&str>, mut each: impl FnMut(HDEVINFO, &SP_DEVINFO_DATA)) {
    let wide: Option<Vec<u16>> = enumerator.map(|e| e.encode_utf16().chain(Some(0)).collect());
    let filter = wide.as_ref().map(|w| PCWSTR(w.as_ptr())).unwrap_or(PCWSTR::null());
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(None, filter, None, DIGCF_ALLCLASSES | DIGCF_PRESENT) else { return };
        let mut i = 0;
        loop {
            let mut dev = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, i, &mut dev).is_err() {
                break;
            }
            i += 1;
            each(set, &dev);
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
}

/// The Bluetooth enumerators present now ("BTHENUM", "BTHLEDEVICE", ...), from one pass over
/// every device node. Bluetooth nodes are those whose instance id starts with BTH.
pub fn enumerators() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for_each_node(None, |set, dev| {
        let Some(instance) = prop(set, dev, &DEVPKEY_Device_InstanceId).map(|b| text(&b)) else { return };
        let Some(e) = instance.split('\\').next().map(|e| e.to_ascii_uppercase()) else { return };
        if e.starts_with("BTH") && !out.contains(&e) {
            out.push(e);
        }
    });
    out
}

fn nodes(enumerators: &[String]) -> Vec<Node> {
    let mut out = Vec::new();
    for e in enumerators {
        for_each_node(Some(e), |set, dev| {
            let Some(instance) = prop(set, dev, &DEVPKEY_Device_InstanceId).map(|b| text(&b)) else { return };
            // Only Bluetooth devices: their nodes sit under BTHENUM, BTHLE, BTHLEDEVICE or BTHHFENUM.
            if !instance.to_ascii_uppercase().starts_with("BTH") {
                return;
            }
            let Some(container) = prop(set, dev, &DEVPKEY_Device_ContainerId).filter(|b| b.len() >= 16).map(|b| GUID::from_u128(u128::from_le_bytes(b[..16].try_into().unwrap()))) else { return };
            let name = prop(set, dev, &DEVPKEY_Device_FriendlyName).or_else(|| prop(set, dev, &DEVPKEY_Device_DeviceDesc)).map(|b| text(&b)).unwrap_or_default();
            let battery = prop(set, dev, &BATTERY).and_then(|b| b.first().copied()).filter(|&p| p <= 100);
            let connected = prop(set, dev, &CONNECTED).and_then(|b| b.first().copied()).map(|b| b != 0);
            out.push(Node { instance, name, container, battery, connected });
        });
    }
    out
}

/// Connected Bluetooth devices that report a battery level, one per physical device, from the
/// nodes of `enumerators` (see `enumerators`).
pub fn read(enumerators: &[String]) -> Vec<Device> {
    let all = nodes(enumerators);
    let mut out: Vec<Device> = Vec::new();
    for n in all.iter().filter(|n| n.battery.is_some()) {
        let id = format!("{:?}", n.container);
        if out.iter().any(|d| d.id == id) {
            continue;
        }
        let same: Vec<&Node> = all.iter().filter(|m| m.container == n.container).collect();
        // Connected if any node says so; a device whose nodes never say counts as connected.
        let says: Vec<bool> = same.iter().filter_map(|m| m.connected).collect();
        if !says.is_empty() && !says.contains(&true) {
            continue;
        }
        let own = same.iter().find(|m| is_device_node(&m.instance) && !m.name.is_empty());
        let name = own.map(|m| m.name.clone()).unwrap_or_else(|| n.name.clone());
        out.push(Device { id, name, percent: n.battery.unwrap() });
    }
    out
}

fn is_device_node(instance: &str) -> bool {
    let u = instance.to_ascii_uppercase();
    u.starts_with("BTHENUM\\DEV_") || u.starts_with("BTHLE\\DEV_")
}
