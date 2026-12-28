//! Battery levels Windows already knows for Bluetooth devices (the level shown in Settings >
//! Bluetooth & devices). Works for any Bluetooth headset, mouse or keyboard that reports one,
//! with no vendor code. Windows keeps the level on one of the device's driver nodes; the
//! device's own name is on its BTHENUM\DEV_ / BTHLE\DEV_ node in the same container.
//!
//! Listing every device node on the PC is the costly part (hundreds of nodes), so that is done
//! only by `enumerators`, when devices change; each read then asks just the Bluetooth
//! enumerators it found (BTHENUM, BTHLE, BTHLEDEVICE, ...).

use windows::core::{GUID, HSTRING, PCWSTR};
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

/// A property of a device node.
fn prop(node: u32, key: &DEVPROPKEY) -> Option<Vec<u8>> {
    unsafe {
        let mut ty = DEVPROPTYPE::default();
        let mut need = 0u32;
        let _ = CM_Get_DevNode_PropertyW(node, key, &mut ty, None, &mut need, 0);
        if need == 0 {
            return None;
        }
        let mut buf = vec![0u8; need as usize];
        (CM_Get_DevNode_PropertyW(node, key, &mut ty, Some(buf.as_mut_ptr()), &mut need, 0) == CR_SUCCESS).then_some(buf)
    }
}

fn text(buf: &[u8]) -> String {
    let w: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&w)
}

/// The instance ids of every present device node of `enumerator` (None: every node on the PC).
/// Asked of the configuration manager itself, like the HID interfaces (see `hid`).
/// Returns `None` when the Configuration Manager call failed so callers never cache an error.
fn instances_opt(enumerator: Option<&str>) -> Option<Vec<String>> {
    let filter = enumerator.map(HSTRING::from);
    let name = filter.as_ref().map_or(PCWSTR::null(), |f| PCWSTR(f.as_ptr()));
    let flags = CM_GETIDLIST_FILTER_PRESENT | if filter.is_some() { CM_GETIDLIST_FILTER_ENUMERATOR } else { 0 };
    // A device may come between the two calls: then once more.
    for _ in 0..3 {
        let mut n = 0u32;
        if unsafe { CM_Get_Device_ID_List_SizeW(&mut n, name, flags) } != CR_SUCCESS {
            return None;
        }
        let mut buf = vec![0u16; n as usize];
        match unsafe { CM_Get_Device_ID_ListW(name, &mut buf, flags) } {
            CR_SUCCESS => return Some(crate::hid::strings(&buf)),
            CR_BUFFER_SMALL => continue,
            _ => return None,
        }
    }
    None
}

fn instances(enumerator: Option<&str>) -> Vec<String> {
    instances_opt(enumerator).unwrap_or_default()
}

/// The node with this instance id.
fn node(instance: &str) -> Option<u32> {
    let mut node = 0;
    (unsafe { CM_Locate_DevNodeW(&mut node, &HSTRING::from(instance), CM_LOCATE_DEVNODE_NORMAL) } == CR_SUCCESS).then_some(node)
}

/// The Bluetooth enumerators present now ("BTHENUM", "BTHLEDEVICE", ...), from one pass over
/// every device node. Bluetooth nodes are those whose instance id starts with BTH.
/// Returns `None` if the Configuration Manager call failed so callers never cache a failure.
pub fn enumerators_checked() -> Option<Vec<String>> {
    let all = instances_opt(None)?;
    let mut out: Vec<String> = Vec::new();
    for instance in all {
        let Some(e) = instance.split('\\').next().map(|e| e.to_ascii_uppercase()) else { continue };
        if e.starts_with("BTH") && !out.contains(&e) {
            out.push(e);
        }
    }
    Some(out)
}

pub fn enumerators() -> Vec<String> {
    enumerators_checked().unwrap_or_default()
}

fn nodes(enumerators: &[String]) -> Vec<Node> {
    let mut out = Vec::new();
    for e in enumerators {
        for instance in instances(Some(e)) {
            // Only Bluetooth devices: their nodes sit under BTHENUM, BTHLE, BTHLEDEVICE or BTHHFENUM.
            if !instance.to_ascii_uppercase().starts_with("BTH") {
                continue;
            }
            let Some(n) = node(&instance) else { continue };
            let Some(container) = prop(n, &DEVPKEY_Device_ContainerId).filter(|b| b.len() >= 16).map(|b| GUID::from_u128(u128::from_le_bytes(b[..16].try_into().unwrap()))) else { continue };
            let name = prop(n, &DEVPKEY_Device_FriendlyName).or_else(|| prop(n, &DEVPKEY_Device_DeviceDesc)).map(|b| text(&b)).unwrap_or_default();
            let battery = prop(n, &BATTERY).and_then(|b| b.first().copied()).filter(|&p| p <= 100);
            let connected = prop(n, &CONNECTED).and_then(|b| b.first().copied()).map(|b| b != 0);
            out.push(Node { instance, name, container, battery, connected });
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn prop_the_usual_way(set: HDEVINFO, dev: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<Vec<u8>> {
        unsafe {
            let mut ty = DEVPROPTYPE::default();
            let mut need = 0u32;
            let _ = SetupDiGetDevicePropertyW(set, dev, key, &mut ty, None, Some(&mut need), 0);
            let mut buf = vec![0u8; need as usize];
            SetupDiGetDevicePropertyW(set, dev, key, &mut ty, Some(&mut buf), None, 0).ok().filter(|_| need > 0)?;
            Some(buf)
        }
    }

    #[test]
    fn nodes_and_their_properties_are_the_ones_setupapi_gives() {
        const KEYS: [&DEVPROPKEY; 3] = [&DEVPKEY_Device_ContainerId, &DEVPKEY_Device_FriendlyName, &DEVPKEY_Device_DeviceDesc];
        for enumerator in [None, Some("ROOT"), Some("PCI")] {
            let filter = enumerator.map(HSTRING::from);
            let mut theirs = Vec::new();
            unsafe {
                let set = SetupDiGetClassDevsW(None, filter.as_ref().map_or(PCWSTR::null(), |f| PCWSTR(f.as_ptr())), None, DIGCF_ALLCLASSES | DIGCF_PRESENT).unwrap();
                for i in 0.. {
                    let mut dev = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
                    if SetupDiEnumDeviceInfo(set, i, &mut dev).is_err() {
                        break;
                    }
                    let id = text(&prop_the_usual_way(set, &dev, &DEVPKEY_Device_InstanceId).unwrap()).to_uppercase();
                    theirs.push((id, KEYS.map(|k| prop_the_usual_way(set, &dev, k))));
                }
                let _ = SetupDiDestroyDeviceInfoList(set);
            }
            let mut mine: Vec<_> = instances(enumerator).into_iter().map(|id| (id.to_uppercase(), KEYS.map(|k| prop(node(&id).unwrap(), k)))).collect();
            mine.sort();
            theirs.sort();
            println!("{enumerator:?}: {} nodes", mine.len());
            assert!(!mine.is_empty() || enumerator == Some("PCI"));
            assert_eq!(mine, theirs);
        }
    }
}
