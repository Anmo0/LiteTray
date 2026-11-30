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
6. **Batteries**: Viper V3 Pro, Arctis Nova 7 (22A1). The GAMING DONGLE shows "connected".
7. **Idle budget**: `prototypes\measure.ps1 -AttachPid <pid>` after 1 minute idle: under 15 MB private working set, ~0% CPU.
8. **Start with Windows**: right-click menu → Start with Windows, then sign out and in.

## Results on the owner's PC (2026-11-30, overnight while the owner slept)
| Test | Result |
|---|---|
| Pin Release with `pin_test` | Pass. Pins saved before release, none left after, Sonar didn't re-pin running apps in 60 s, restore exact. |
| Cycle hotkey in the app | Pass. Sonar → Voicemeeter → Sonar, pins back exactly; notice on the ZOWIE, no focus taken. |
| Session watcher | Pass. A pinned app started during the release was released at once and saved. |
| Pin restore bug | Found and fixed: entries for processes without an audio session were dropped; now they stay pending. |
| First launch | Two crashes fixed (the notice window painted an empty string). Settings and the tray settings page open; Sonar and Voicemeeter setups pre-filled. |
| Brightness | Pass on both monitors (ZOWIE DDC/CI works): Ctrl+Alt+Up 18/19 → 28/29, Down back to 18/19, notice on the ZOWIE. |
| Keep Awake | Switch turns on and off (left off). Not checked with `powercfg /requests`, which needs admin. |
| Batteries | Viper V3 Pro 100% charging (zero-access handle needed), Arctis Nova 7 (22A1) 58% (percent format), GAMING DONGLE "connected". |
| Idle budget (release, after using the flyout) | 4.4 MB private working set, 0% CPU over 60 s, 10 threads. |
| Start with Windows | HKCU Run entry set to the installed copy (`install.ps1` → `%LOCALAPPDATA%\Programs\LiteTray`). Not yet seen at a real sign-in. |

## Layout Fix results (2026-11-30, debug and release builds)
Test windows only (a guard refuses to send keys anywhere else). 25 checks, all passing:
plain Edit box, RichEdit, Chromium `<textarea>` and `<input>` (Edge InPrivate); smart in both directions; forced Ctrl+Alt+A and Ctrl+Alt+E; the Shift layer and two-letter keys (لإ لأ لآ لا); undo (text and layout); nothing selected = nothing changes (text, layout, clipboard; owner: select first, then the shortcut); multi-line selection; ~1,300 characters; empty box (no change, clipboard untouched); clipboard text and an image kept; two fast presses; Windows Terminal left alone; a borderless full-screen window (simulated game) received Ctrl+K and Ctrl+Alt+A itself, and the shortcuts came back once it closed. Idle with the feature: 4.5 MB private working set, 0% CPU, 11 threads (radd alone: about 64 MB).
Real game, 2026-11-30: Overwatch launched from Battle.net on the ASUS screen (2560x1440). Within a second of it coming to the front, Ctrl+K and Ctrl+Alt+A could be registered by another process (LiteTray had let them go, so the game gets them). When the game closed and Battle.net came to the front, they were held again. LiteTray during the game: 3.7 MB private memory, 0.00% CPU over 10 s. Checked with a probe that sends no input to the game.
Not tested: the VS Code / Visual Studio whole-line-copy guard (neither is installed).
