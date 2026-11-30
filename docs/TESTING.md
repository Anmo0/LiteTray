# Hardware tests (run when the owner isn't gaming)

Automated tests: `cargo test --workspace` (pure logic in `crates/core`).
Read-only probes, safe any time: `pin_probe`, `audio_probe`, `hid_list` (`cargo run --example <name>`).

These change the PC and need the owner's go-ahead:

1. **Pin Release with Sonar** (`cargo run --example pin_test -- <step>`)
   - `status`, then `release` while Sonar is the active setup. Check that Brave, OBS and Telegram now follow the default.
   - Launch an app Sonar routes (e.g. a game) and run `watch 120`. Does Sonar re-pin it? (The app re-releases new sessions anyway.)
   - `restore`. Check that Brave, OBS and Telegram are back on "Sonar - Media".
   - Press Sonar's own "set as default" and compare with what LiteTray's Sonar setup sets.
2. **First launch of LiteTray** (`target\release\litetray.exe`): Settings opens, the Windows tray settings page opens, and the Sonar and Voicemeeter setups are pre-filled.
3. **Cycle hotkey** Ctrl+Alt+S: the notice shows on the ZOWIE without taking focus, and the outputs and pins switch both ways.
4. **Brightness**: DDC read and write on both monitors (the ZOWIE's DDC/CI is unverified), calibration, Link, Ctrl+Alt+Up/Down.
5. **Keep Awake**: the dot appears on the tray icon; `powercfg /requests` shows LiteTray.
6. **Batteries**: Viper V3 Pro, Arctis Nova 7 (22A1), DualShock 4. MonsGeek and the GAMING DONGLE show "connected".
7. **Idle budget**: `prototypes\measure.ps1 -AttachPid <pid>` after 1 minute idle: under 15 MB private working set, ~0% CPU.
8. **Start with Windows**: right-click menu → Start with Windows, then sign out and in.
