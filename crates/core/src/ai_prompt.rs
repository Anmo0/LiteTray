//! The "Ask your AI" prompt on the Batteries page. The user pastes it into an AI that can work
//! on their PC (Codex, Claude Code, Antigravity…), which writes batteries.ini in LiteTray's
//! format so a device LiteTray doesn't know yet shows its battery.

use crate::custom_battery::{FILE_NAME, FORMAT};

/// The prompt. `report` is LiteTray's device list (batteries::device_report: what it reads now
/// and every HID device with vendor:product ID and name, no serial numbers).
pub fn build(version: &str, report: &str) -> String {
    format!(
        "I use LiteTray {version}, a Windows tray app that shows the battery of wireless mice, keyboards and headsets. \
It reads extra devices from %APPDATA%\\LiteTray\\{FILE_NAME}, a file in the format below. \
Please make that file for the devices on this PC whose battery LiteTray doesn't show yet.

Steps:
1. From the device list at the end, find my wireless devices with a battery (usually a USB dongle or receiver) that are not under \"Read now\" with a level. Bluetooth devices come from Windows itself, so skip them.
2. For each one, find how its battery is read over HID: the request bytes and where the level is in the reply. Good sources are HeadsetControl, Solaar, OpenRazer, libratbag and the vendor's own protocol notes.
3. If you can run code on this PC, check each request before writing it, for example with Python and the hidapi package: open the device's vendor collection, send the request, and read the reply.
4. Write %APPDATA%\\LiteTray\\{FILE_NAME} in exactly this format, one [section] per device. If the file already exists, keep its entries and add yours.
5. Tell me which devices you added, which you checked on the device, and which you couldn't find a protocol for.

Rules:
- Only send requests that read the battery or status. Never send anything that changes the device's settings, lighting or firmware, and don't install drivers or vendor apps.
- Change no other file in the LiteTray folder.
- Leave out a device you aren't sure about rather than guess its bytes; put it in the file as a ; comment with what you found.

After that I open LiteTray's battery flyout, and it reads the file.

--- {FILE_NAME} format ---
{FORMAT}
--- End of format ---

--- LiteTray device list ---
{}
--- End of list ---
",
        report.trim_end()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_task_format_and_list() {
        let report = "LiteTray 1.4.3 device list\n\nAll HID devices\n  1038:12AD  USB  SteelSeries Arctis 7\n";
        let p = build("1.4.3", report);
        assert!(p.contains("LiteTray 1.4.3"));
        assert!(p.contains("%APPDATA%\\LiteTray\\batteries.ini"));
        assert!(p.contains("1038:12AD  USB  SteelSeries Arctis 7"));
        assert!(p.contains(FORMAT));
        assert!(p.contains("percent_at"));
        assert!(p.contains("Never send anything that changes the device's settings"));
        assert!(p.ends_with("--- End of list ---\n"));
    }

    #[test]
    fn empty_list_still_reads() {
        let p = build("1.0.0", "");
        assert!(p.contains("--- LiteTray device list ---\n\n--- End of list ---"));
    }
}
