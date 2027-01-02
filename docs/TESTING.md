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
6. **Batteries**: Viper V3 Pro, Arctis Nova 7 (22A1). The GAMING DONGLE isn't listed (no battery to read), here or in the headset switch; it stays in the Sonar output row.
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

## Full pass (2026-11-30 evening, release build, audio routing untouched)
| Area | Result |
|---|---|
| Unit tests | 42 pass. |
| Start, single instance | One process; a second copy exits by itself and only toggles the flyout. |
| Explorer restart (TaskbarCreated) | Tray icon put back (`Shell_NotifyIconGetRect` finds it). |
| Flyout opened/closed 20 times | Alive, private memory 5.5 → 5.8 MB. |
| Monitor change + wake from sleep (messages) | Alive; brightness works afterwards. |
| Brightness Ctrl+Alt+Up/Down | ASUS 18→28→18, ZOWIE 19→29→19 (read back over DDC); notice on the ZOWIE, focus stays where it was. |
| Corrupt settings file | Starts with the tray icon; the real file put back byte for byte. |
| Layout fix suites | 17/17 and 9/9 (two older tests updated to the select-first rule; one read the clipboard after a copy). |
| Layout fix stress | 30 conversions in a row: 30 converted, clipboard kept, ~416 ms each, memory flat at 3.6 MB. Six presses 100 ms apart: sane end state, clipboard kept. |
| Idle after all of it | 2.7 MB private working set, 0% CPU over 60 s, 11 threads. Default output still Sonar Gaming, communications Sonar Chat. |

**Bug found and fixed.** After a conversion LiteTray's clipboard window owned the clipboard, but its thread waited on a channel and never processed messages. The next app to copy (its EmptyClipboard sends the owner WM_DESTROYCLIPBOARD and waits) stalled; LiteTray's own next Ctrl+C then timed out, so every second press reported "nothing selected" and the clipboard ended empty. Now the worker blocks in GetMessage (commands wake it with a thread message) and every wait pumps messages. A plain Ctrl+C right after a conversion now lands in ~108 ms (before: stuck). Two more guards: if the clipboard can't be opened at the start, the fix stops ("clipboard busy") instead of later emptying it, and OLE's private bookkeeping formats (`Ole Private Data`, `DataObject`) are no longer put back raw.

## Owner feedback round (2026-11-30, 21:00-21:30)
| Change | Check |
|---|---|
| Brightness slider with Link | Bug: every refresh replaced the slider rows, so a dragged slider was rebuilt mid-drag (Link refreshed on every step, so it moved 1% at a time). Rows now update in place, and a slider keeps following its value after a drag. Real mouse drags: Link on 30→70→30 on both screens in one drag each; Link off ZOWIE 30→70 alone, then ASUS 30→60 alone, then both back to 30. 7/7 pass, read back over DDC. |
| Notices on the ASUS | Brightness notice shown at 1120,1240 (bottom centre of the ASUS). |
| Battery strip in the taskbar | Layered child of `Shell_TrayWnd` on its own thread, placed left of `TrayNotifyWnd`: mouse 100% (green, charging), headset 58%. A click opens the Battery Status card above it. Idle afterwards: 2.9 MB private working set, 0% CPU over 60 s, 11 threads. |
| Not checked | The strip after an Explorer restart (the 2 s timer should recreate it), a light taskbar (text is white), and a taskbar on the ZOWIE. |
## Second feedback round (2026-11-30, 21:30-22:10)
| Change | Check |
|---|---|
| Halo logo | Icons regenerated (16-256 px, normal and Keep Awake), rebuilt into the exe. |
| No taskbar buttons | With the card and with the flyout open, the taskbar shows no LiteTray button (owner window at creation). |
| Strip at the far left, one button | Primary strip at 8,1392; ZOWIE strip at -1912,1232. One hover highlight over both devices. The card opens above the strip clicked (from the ZOWIE: at -1908,981). |
| Sonar output | Row lists GAMING DONGLE, VG27AQ3A, Arctis Nova 7 with the current one marked. Clicking switched all four render channels to the ASUS speaker and back; mic unchanged. 8 unit tests for the parsing. |
| Chip wrapping | Three Sonar outputs wrap to two lines; the flyout is re-placed above the taskbar once the Sonar row arrives. |
| Voicemeeter launch | `vm_probe`: Banana starts, its mixer is minimised, focus returns; a second call starts no second copy. Closed again afterwards. Not tested through the real Voicemeeter setup (that switches audio). |
| Idle | 2.9 MB private working set, 0.002% CPU over 60 s, 12 threads. |
## OBS and Voicemeeter round (2026-11-30, 22:30)
| Change | Check |
|---|---|
| OBS rules in settings | Parse and round-trip tests pass (names with spaces and `=`). |
| OBS login | The v5 authentication string matches the protocol's documented example. |
| OBS switch | After the owner turned the WebSocket server on: login OK (OBS 33.0.3, websocket 5.7.6), not recording or streaming. Cycle Sonar → Voicemeeter: default and comms VAIO, Voicemeeter started, OBS scene 2p. Back to Sonar: Sonar Gaming / Chat, OBS scene Record. With OBS's Media input pointed at Sonar Chat on purpose, pressing Sonar corrected it to Sonar Media (`fixed: ["Media"]`). |
| Voicemeeter About window | Closing code in place; the About window didn't appear on the test launch, so the close itself is unverified. Mixer minimised and focus returned. |
## Volume slider and taskbar check (2026-11-30, 22:55)
| Item | Result |
|---|---|
| Volume slider "broken" | The volume itself changed (System sounds read back 0.76, 0.50, 0.80 from Windows), but the number beside the slider stayed at 100 until the flyout reopened: moves updated the app's copy of the volume, not the flyout row. Now every move updates the slider rows. Real drags: the number reads 75 mid-drag and 50 at the end; brightness with Link off 45% → 60%. Restored to 100 and 31/31. |
| Black taskbar | Not LiteTray. TranslucentTB and Wallpaper Engine (`wallpaper64`) had both stopped, and the Windows wallpaper under Wallpaper Engine is a solid black image, so the transparent taskbar showed black. Started TranslucentTB, restarted Explorer (no folder windows open; its old helper was still loaded), started Wallpaper Engine: taskbar pixels went from 0,0,0 to the wallpaper (27-37). LiteTray's icon and both battery strips came back by themselves after the Explorer restart. |
## Master volume with Sonar (2026-11-30, 23:10)
The first volume slider set the Windows volume of the default device, "SteelSeries Sonar - Gaming". Sonar ignores its virtual devices' Windows volume, so it changed nothing (the owner: "set it to 0, nothing happened"). When the default output is a Sonar device, the slider is now "Sonar master" and sets Sonar's own master volume (`PUT /volumeSettings/classic/Master/Volume/<0-1>`, found in SoundStage.Api.dll). Real drag: Sonar master 1.0 → 0.0 → 1.0; the Windows device volume stayed 1.0. App sliders were already working (they change each app's Windows session volume before Sonar).
## Keeper round: TranslucentTB watchdog and wallpaper keeper (2026-12-01, 01:30)
Owner: keep TranslucentTB running (option B of `docs/research/translucenttb.md`), leave Wallpaper Engine alone (it is off on purpose), and make the picture Wallpaper Engine shows stay as the Windows wallpaper when it is turned off.

| Check | Result |
|---|---|
| Wallpaper snapshot (`litetray.exe --wallpaper-snapshot`, run by the keeper 10 s after a new Wallpaper Engine selection) | Both monitors photographed through Windows.Graphics.Capture of Progman with the desktop icons hidden for ~0.3 s; BMPs in `%APPDATA%\LiteTray\wallpaper`, set per monitor with IDesktopWallpaper. Pictures clean (no icons) |
| Wallpaper Engine closed after the snapshot | Both screens kept the same pictures (no black) |
| TranslucentTB force-closed | Keeper started it again 5 s later |
| Taskbar after that restart | Not clear: the new TranslucentTB can't take over its helper still loaded in Explorer. Restarting Explorer made it clear again. So after every restart LiteTray now shows a notice and a "Restart Explorer" tray menu item |
| Idle after install | 3.23 MB private working set, 0.01% CPU, 16 threads |

Capture notes: PrintWindow/BitBlt give black for Wallpaper Engine's DirectX windows; `wallpaper64 -control screenshot` produced nothing; WGC refuses the child windows (WPEDesktopDX11Window, WorkerW, E_INVALIDARG) and accepts only top-level Progman, which includes the icons, hence the brief hide. The snapshot runs in a child process so Direct3D never loads into the tray process.

**Found on the way, fixed:** Claude Code runs as a packaged (MSIX) app, so every file written under `%APPDATA%` from its shells went to `%LOCALAPPDATA%\Packages\Claude_pzs8sxrjxfjjc\LocalCache\Roaming\LiteTray`, and the Run key into its private registry. The real `%APPDATA%\LiteTray` didn't exist and LiteTray wasn't set to start with Windows; Explorer also couldn't read the wallpaper files (0x80070002). Settings and the Run key were copied to the real places from a process started through WMI (outside the package), the shadow copy removed, and LiteTray relaunched the same way. Future tests: start LiteTray with `Invoke-CimMethod Win32_Process Create`, not from the shell directly.
## App sliders with Sonar (2026-12-01, 01:55)
Owner: the app sliders (Brave, Claude, Discord) did nothing. Cause: LiteTray read sessions only from the default output (Sonar Gaming), but with Sonar each app plays on its own channel (Brave on Sonar Media, Discord on Sonar Chat from a second process), so the slider moved an idle session. Now rows come from every active output, one per app name (`core::mixer`), and a slider sets every session of that app; Sonar's own streams (audiodg, SteelSeries*) get no row.

| Check (through LiteTray's mixer code, `app_volume_probe`) | Result |
|---|---|
| Brave to 0.5 | Playing session on Sonar Media 0.50 (plus its idle ones on Gaming and Voicemeeter); restored to 1.0 |
| Discord to 0.5 | Both processes (Sonar Gaming pid 25948, Sonar Chat pid 52504) 0.50; restored |
| audiodg / SteelSeries sessions | Untouched |
## Discord call and sounds rows (2026-12-01, 02:05)
Owner: give Discord two sliders, one for the call and one for its app sounds (mute/deafen). Discord's call runs in a renderer process that loads `discord_voice.node` (on Sonar Chat); its app sounds come from its `audio.mojom.AudioService` utility process (on the default output). LiteTray names sessions "Discord call" / "Discord sounds" by that module (`core::mixer::app_name`, module list read once per process).

| Check | Result |
|---|---|
| "Discord call" to 0.5 | Only pid 52504 (voice engine, Sonar Chat) 0.50; sounds stayed 1.00; restored |
| "Discord sounds" to 0.5 | Only pid 25948 (both its sessions) 0.50; call stayed 1.00; restored |
## Snapshot timing reverted (2026-12-01, 02:15)
Owner preferred the earlier behaviour (snapshot only when the selection changes, 10 s wakes, lower cost); the 2 s / every-start version (425d98a) was reverted. To refresh the kept picture: pick a different wallpaper in Wallpaper Engine.

## Updates and integrations, v1.2.0 (2026-12-03)
Owner: one-click updates from GitHub (check every 3 days), and a general edition where Sonar, Voicemeeter and the rest are optional integrations, off for a new install, while the owner's own install stays as it is.

| Check | Result |
|---|---|
| Owner's settings.ini (no integration keys, first_run_done = true) | Read as Sonar, Voicemeeter and OBS on; TranslucentTB and wallpaper keepers kept on; notices stay on the ASUS (core test `owners_old_settings_keep_their_integrations`) |
| New user (blank settings, integrations off), run with its own APPDATA | No Sonar row in the panel; master slider is the Windows endpoint; batteries show only connected devices; four setups made, one per output, duplicate "Headphones" named from the brackets (GAMING DONGLE, Arctis Nova 7) |
| Update from a 1.0.5 build with `--update-now` (real GitHub, release v1.1.0) | Found v1.1.0, downloaded it and its checksum, hash matched, litetray.exe swapped within ~1 s, old copy kept as litetray.old.exe and the new exe started (1.1.0 itself exits at once because it predates the wait-for-old-process step) |
| Core | 66 tests: version comparison, release JSON (refused without a checksum or as a pre-release), checksum file, 3-day timing, settings migration |
## No sound on the monitor speaker (2026-12-04)
Owner switched Sonar's output to the VG27AQ3A and heard nothing. Sonar routed all four channels there correctly; the monitor's Windows endpoint was muted. LiteTray now unmutes a device when it sends sound to it: the Sonar output picker and a Sound Setup's default output. Tested: muted the endpoint, LiteTray's `Audio::unmute` brought it back.

## Start with Windows came up late (2026-12-05, v1.2.2)
Owner: LiteTray didn't start at power-on. The Shell-Core log showed it did, but Windows started the Run-key apps in batches: sign-in at 6:20:19, LiteTray at 6:22:04. *Start with Windows* now creates a Task Scheduler task with a sign-in trigger (no admin needed), which runs right at sign-in; the Run key is the fallback if the task can't be created, and an install that used the Run key moves to the task on its next start. Tested: the owner's install moved over (task created, Run entry removed), and `schtasks /run /tn LiteTray` started it.

## 10-minute resource measurement (2026-12-13, v1.5.2)
Owner's PC, 16 cores, normal use, Settings → General → *Measure how much LiteTray uses* (the exe still called itself 1.5.0; the version fix came later in v1.5.3).

| Minute | CPU % (one core) | Memory MB | Private MB | Handles | GDI | USER | Threads |
|---|---|---|---|---|---|---|---|
| 0 | - | 56.6 | 16.6 | 733 | 69 | 47 | 25 |
| 1 | 11.11 | 57.7 | 17.4 | 706 | 69 | 48 | 22 |
| 2 | 9.08 | 53.8 | 17.6 | 733 | 69 | 47 | 21 |
| 3 | 8.22 | 48.7 | 19.4 | 731 | 71 | 49 | 21 |
| 4 | 8.07 | 48.6 | 20.3 | 773 | 71 | 47 | 23 |
| 5 | 0.26 | 49.6 | 20.3 | 739 | 71 | 47 | 23 |
| 6 | 0.18 | 48.1 | 20.3 | 740 | 71 | 48 | 23 |
| 7 | 0.18 | 40.3 | 20.2 | 730 | 71 | 48 | 20 |
| 8 | 0.26 | 41.4 | 20.2 | 732 | 71 | 48 | 20 |
| 9 | 0.29 | 40.4 | 20.1 | 725 | 71 | 48 | 17 |
| 10 | 0.18 | 40.4 | 20.2 | 725 | 71 | 48 | 20 |

Average CPU 3.78% of one core (0.236% of the PC). Peak 57.7 MB in use, 20.3 MB private. First to last: handles -8, GDI +2, USER +1, private +3.7 MB, flat from minute 4: no leak. Left to look at: the 8-11% CPU in the first 4 minutes.

## Headset switch with the Arctis Nova 7 and Sonar (2026-12-13)
With Sonar on, the switch changed only the Windows default (a Sonar virtual device), so nothing moved (PR 16 now moves Sonar's output). Off then picked the first other Sonar output, "Headphones (GAMING DONGLE)", an unworn headset; PR 17 sends it to the speakers or monitor instead, the previous output first, outputs in another room ("Speakers (Steam Streaming Speakers)", the living room TV) last. The owner's goal (Nova 7 off → VG27AQ3A) works with SteelSeries GG's own Sonar *Backup device switch* (priority Nova 7, VG27AQ3A, Steam Streaming; "auto-switch when Nova Wireless headset is powered off" on), confirmed on the PC; LiteTray's switch stays optional and off there.

## Live glass, the Settings crash and idle use (2026-12-24, v2.1.0)
| Check | Result |
|---|---|
| Crash with Settings maximized | v2.0.0: closed at the second look behind the window, 0xC0000005 in magnification.dll, part (-32,0)-(2560,1424), the same in all four earlier dumps. Now nothing reads the screen; ten changes behind a maximized window, minimized and restored: alive. |
| Live glass | Settings, the menu and all glass notices over stripes that change colour while they stand: the glass follows, in front or not, and shows in screenshots. 40 changes and moves of Settings: under 20 ms of CPU. |
| Pomodoro sound | A real 1-minute focus: the sound at 60.0 s and again at 62.0 s on the output's level meter. |
| Idle, 10 minutes | 0.11% of one core, private 10.5-10.7 MB, in use 41-52 MB. v2.0.0 the same night: 0.62%, 11.4 MB, 41 MB (3 minutes). |
| Settings maximized | 39.5 MB private; 12.4 MB two minutes after closing. |
| Not checked | Light theme on screen (its readability is tested in `glass.rs` and `notice.rs`), and Windows with transparency effects off. |

## Razer mouse settings, popups and floating glass (2026-12-27, v2.3.0)
| Check | Result |
|---|---|
| DPI and polling rate on the Viper V3 Pro | Set from the real card and read back from the mouse, with Synapse running and closed. Dongle (00C1): 125 to 8000 Hz. Cable (00C0): the older command, 125, 500 and 1000 only. |
| Typed DPI | 1650 typed at 800 came out as 8001650 and was capped to 35000: a press now picks the whole number, and a number out of range is refused. |
| The card behind the taskbar | The mouse part came back while the card was open: it grew down to 1547 on a screen of 1440. Now 4 times off and on, sampled every 15 ms: its bottom never below 1380 (taskbar from 1392). Prayer and Pomodoro too, on both screens. |
| Floating glass | The menu and the card over a white page and a dark one: no window to see around the panes, the text reads. |
| Not checked | Two monitors with different scaling, taskbar at another edge, rates measured on a moving mouse. |

## Glass: how see-through and its colour (2026-12-27)
On Windows CI (Windows Server, no graphics card, so the blur was switched on by hand: `ForceEffectMode = 2` under `HKLM\SOFTWARE\Microsoft\Windows\DWM`, then a restart of dwm.exe). Not on the owner's PC.

| Check | Result |
|---|---|
| Default | The painted glass is byte for byte that of v2.3.0: windows, floating panes and the five notice looks, dark and light, solid and glass, at 100, 125 and 150 %. |
| Slider and colours with a real mouse | Each step shows at once; `settings.ini` has them after it is left alone; the menu opens in them after a restart. |
| Solid, original and clear | Settings, the menu, the battery card and the notices over a photo, and over half white, half black: the text reads, dark and light. Over a page of pale colours and over a night of dim ones, clear shows more of them than original on dark and on light glass (at first it cut both off to one grey). |
| Colours | Blue, turquoise, green, gold, rose and one mixed, in English and Arabic, dark and light. |
| Transparency effects switched off and on while Settings is open | It turns solid in the picked colour and says why; then glass again. |
| Not checked | A real graphics card, two monitors, Wallpaper Engine. |

## Two processes and asking less (2026-12-27)
v2.3.0 and this version side by side on GitHub's Windows machine (4 cores, Windows Server 2025), with the owner's settings, stand-ins for SteelSeries GG, Sonar, TranslucentTB and Wallpaper Engine, driven with real clicks and keys and measured from outside with `examples/footprint.rs`.

| Check | v2.3.0 | This version |
|---|---|---|
| CPU of one core, second minute after start | 0.030-0.046% | 0.0023-0.0031% |
| CPU of one core, five minutes from the seventh on | 0.049%, 4.9 wakes a second | 0.0022%, 0.1 wakes a second |
| Pomodoro running | 0.10-0.16% | 0.044-0.049% |
| CPU time in the first 5 s | 140-170 ms | 50-58 ms |
| Private memory (commit) idle; after every window was opened once | 8.5 MB; 12.6 MB | 3.4 MB; 3.4 MB |
| Private working set, the same | 3.5 MB; 10.4 MB | 2.1 MB; 2.1 MB |
| Memory in use, the same | 26 MB; 39 MB | 16 MB; 16 MB |
| Private working set with Settings open | 14.5 MB | 11.9 MB (both processes) |
| A window opened after a while (its process has to start) | 23-64 ms | 63-84 ms |
| The same with the mouse resting on the strip first, or within 15 s | 11-28 ms | 13-26 ms |

In the five-minute run Windows had by then taken back most of what v2.3.0 had in use by itself (15.2 MB, against 16.3 MB here), so an idle LiteTray whose windows were never opened gains nothing there; the gain is in what is its own, and after its windows were used.

For scale, on that machine: a Windows process that does nothing has 1.2 MB committed, 0.8 MB private working set and 6.6 MB in use; one with a tray icon 1.6, 1.1 and 9.2.

| Check | Result |
|---|---|
| Looks | The menu, the battery, prayer and Pomodoro cards, all seven pages of Settings, the strip and the notices, in pictures beside v2.3.0's: the same. |
| Settings | Eight changes made by mouse: the same lines in `settings.ini` as v2.3.0 writes, and followed at once. Arabic to English: windows, menu and notices at once. |
| Bug found and fixed | Settings opened in English when it was the first window of a fresh process. |
| Ends | Exit from the menu leaves neither process nor strip. The windows' process killed: the next click opens the menu again (81 ms). The resident one killed: the windows go with it. |
| Layout fix | Converted, and undone after its thread had gone. |
| Update check | Answered from a process of its own. |
| Not checked | What only the owner's PC has: the real Sonar, the Razer mouse, headsets, two monitors, brightness, audio outputs, a game in front. |

### Sonar's switches shown at once (2026-12-27, evening)
The owner turned down the late notice of a switch that nothing announces. LiteTray now listens to Sonar itself (ADR 0005), played here by a stand-in that says what other programs' notes say the real one does. From the switch to the notice on the screen:

| Who moved Sonar | v2.3.0 | This version |
|---|---|---|
| Sonar itself, and it says so | 17-506 ms | 9-22 ms |
| Nobody says so, from the first switch on, before Sonar has earned trust | 463-543 ms | 25-484 ms |
| By hand in GG's window, trusted | up to 500 ms | 46-482 ms |
| Sonar just started anew, trusted | up to 500 ms, once found | 23-221 ms |
| Another program, saying nothing, nothing playing, trusted: the first time, and from then on | up to 500 ms | up to 30 s once (21 s here); then 25-505 ms, for good |

| CPU of one core while idle | v2.3.0 | This version |
|---|---|---|
| Until Sonar has announced four moves | 0.037-0.044% | 0.030-0.035% |
| From then on: second minute | 0.036% | 0.0023% |
| From then on: five minutes, from the fifth on | 0.038% | 0.0027% |

| The best saved output comes back (a wireless headset turned on) and Sonar doesn't move by itself: until LiteTray moves it | v2.3.0 | This version |
|---|---|---|
| Sonar says so | 2.5-4.7 s | 0.2 s |
| Nobody says so | 1.8-4.3 s | up to 5 s, as before |

If Sonar first announces its moves and then, trusted, goes silent, a headset turned off and on again within 30 seconds isn't noticed that one time.

The five-minute figure of the table further up (0.0022%) was taken before this change. Two bugs these tests found, both fixed: after losing its trust Sonar's lists were still checked rarely for up to two minutes, and a check of the lists put the next look off by half a second.

Not seen: the real Sonar saying it, and Windows' announcements of its streams (the test machine has no audio outputs).

Joined with the glass option (#40), beside main as it was with that option alone (one process), on a screen with the blur forced on (the machine has no graphics card):

| Check | Result |
|---|---|
| Glass at 0, 50 and 100% clear, in the automatic colour, blue and purple, dark and light | The menu, the battery card, a notice and Settings: 40 pictures, the same pixel for pixel (one had the test machine's own console behind it, only in one of the two runs). |
| Picked by mouse with Settings open | The colour, and the slider held and let go: the window and a notice already on screen follow, the slider stays where it was let go, `settings.ini` gets the same lines. Then the menu, the card and a notice: the same as main's. |
| Windows' transparency off and on, light and dark, with Settings open | Everything follows, notices too; the same as main's. |
| Restarted | The picked glass is there from the first notice and the first menu. |
| Menu opened the first time | 76-81 ms (44-64 in main) at any glass; then 16-18. |
| CPU of one core, five minutes from the fifth on | 0.0030% (v2.3.0: 0.0422%); 3.4 MB private memory (8.6). |

## Shortcuts in one place, and own buttons (2027-01-01)
On a Windows machine of GitHub's (1920×1080; made-up devices, no sound output of its own), the release build of main (`efd04f1`) with this beside main's. Keys and clicks were real ones, sent from outside. Not tried on the owner's PC, with real games, two monitors or 125-150% scaling; nor the sound mute's own effect, since that machine has nothing to mute.

| Check | Result |
|---|---|
| No buttons and the closing line hidden, English and Arabic | The menu and the right-click menu: the same pixel for pixel as main's. |
| *Close LiteTray*, by mouse and by keyboard | Both processes are gone within 0.1 s, exit code 0. With a Pomodoro running the first press only says that it stops, a second one in the same place does nothing, Esc takes it back with the menu still open, and the button at the other end closes. |
| New keys pressed on a row | They work and the old ones are free again; the keys held so far show while they are held. |
| Keys another of LiteTray's has | Refused with that one's name; *Use it here instead* moves them over and leaves the other *Not set*. |
| Keys another program has, pressed for a row | Refused, the old ones go on working. |
| Keys another program had before LiteTray started | One message at the start, the row, the sidebar and the board's tile in red. That program closed: the row is clear within 3 s with the page open, and the shortcut works. With Settings shut it works again after the next change of window. |
| `K`, `Shift+K`, `Ctrl+V`, a volume key | Not taken, and it goes on listening. `Ctrl+G` and `F13` are; `Ctrl+S` too, with a note that other programs lose it. |
| Esc, a click elsewhere, Settings closed, or LiteTray's windows ended by force while it listens | All shortcuts work again. |
| Clear, and back to the original | `settings.ini` says `none`, then the old keys. |
| A program from the list, a website, a folder and a program through Windows' dialogs | Added with their names and icons. "not a site" is refused with an example. |
| Pressed in the menu: a program, a folder, a website, one that is gone | Open in front after 0.1-0.4 s, the browser after 1.4 s the first time; the last says it isn't there any more. LiteTray as administrator: Explorer opens them, not LiteTray. |
| Rename, drag, hide, remove, undo; 0, 1, 2, 3, 5, 7 and 12 buttons; the buttons alone | As they should, in the menu and in `settings.ini`. |
| The pages in both languages, dark and light, at 780×520, 940×960, maximised and 2560×1400, sidebar and board | Looked at. |
| Left alone for a minute, twice, in turns with main | 0.116-0.123% of one core and 2.6 MB private memory before, 0.120-0.132% and 2.6-2.7 MB now, with 12 buttons as without (most of that processor time is the check's own hook). |

Joined with the faster undo and the redesigned glass, the same checks were run again on that build: all as above, the two processes included. What the three do to each other:

| Together | Result |
|---|---|
| Undo in games with the shortcuts as they come and with others picked on the Shortcuts page, five kinds of stand-in game | 0.17 to 0.29 s for 6, 100 and 400 letters; 7 s for 100 before. |
| The Shortcuts page, the own buttons, the closing line and its question in the new glass; both languages, dark and light, 780×520 to 2560×1400, sidebar and board | Looked at. |
| Menu on screen: first time; again (three runs, in turns with `efd04f1`) | 63-75 ms; 31-39 ms before, 63-68 ms; 31-33 ms now |
| Settings on screen after (18 openings each) | 173 ms before, 177 ms now |
| Private memory with the menu open; with Settings open | 6.3 MB; 11.1 MB before, 6.6 MB; 11.3 MB now |
| Left alone for a minute, twice | 0.111-0.120% of one core and 2.6-2.7 MB before, 0.114-0.119% and 2.6-2.7 MB now |

## Customise: what shows, where, for how long (2027-01-01)
On a Windows machine of GitHub's (1920×1080, no Sonar, monitors, batteries or headset of its own: made-up ones stood in), the release build beside v2.4.0's (`a6c9247`). Not tried on the owner's PC, nor with two taskbars, real devices or 125-150% scaling.

| Check | Result |
|---|---|
| Nothing customised, English and Arabic | The menu, a notice, the battery card, the right-click menu and the taskbar strip: the same pixel for pixel as v2.4.0. A notice stays 2.5 s as before, the prayer one 3 s. |
| By mouse: hide Keep awake and Display, drag Batteries on top, apps out of Sound, Start with Windows out of the right-click menu | Each shows in the menu the next time it opens, and the menu shrinks to what is left. The grip follows the arrow keys too. |
| Original, then Undo | `settings.ini` and the menu are back as they came, then back as they were. |
| Keep awake on while hidden | It shows in the menu with its switch on. Turned off, it is gone again the next time. |
| The strip: hide, reorder, hide all three, show one | Follows at once; with nothing on it there is no strip window. |
| Messages in each of the six places, in all five styles, set to 4 s | In place, clear of the taskbar, 3.8 s on screen between two looks. Brightness off: none, and the prayer one still comes. Pomodoro off: none, its countdown goes on. Low battery in LiteTray's style: 6 s. |
| Another brightness shortcut | The new one works and the old one is free. |
| The page in both languages, dark and light, at 780×520, 940×900, maximised and 2560×1400 | Looked at in all four tabs; the board with pages hidden too. |
| Left alone for a minute, twice, in turns with v2.4.0 | 0.12% of one core and 2.65 MB private memory in both (most of that processor time is the check's own hook); with parts hidden 0.12% and 2.40 MB. |
| The home board as it opens | Its tiles are glass from the start. In v2.4.0 they had no glass until the window was resized. |

## v2.4.0 performance overhaul and global system mute (2026-12-28)
Measured on the owner's PC (16 cores, dual monitors 2560×1440 + 1920×1080, SteelSeries Sonar, Razer Viper V3 Pro, Arctis Nova 7, prayer times, layout fix and TranslucentTB keeper running), comparing `v2.3.2` (`fa707f6`) against `v2.4.0` (`0e05d5d`) in release builds (`opt-level = 3`, LTO) and live processes measured from outside with `examples/footprint.rs`.

| Live resident metric (owner's PC, idle) | v2.3.2 (`PID 46788`) | v2.4.0 (`PID 17164`, 30 s settled) |
|---|---|---|
| CPU of one core | 0.0051% (3.07 ms/min) | 0.0109% (6.53 ms/min; `batteries` 0.0000%, 0 wakes) |
| Private memory (commit) | 5.34 MB | 4.91 MB |
| Private working set | 3.92 MB | 3.55 MB |
| Memory in use (working set / peak) | 27.39 MB / 29.1 MB | 22.56 MB / 24.2 MB |
| Handles (GDI / USER) | 325 (17 / 24) | 302 (16 / 18) |

| Subsystem / rendering benchmark (`opt-level=3`, release) | v2.3.2 | v2.4.0 | Speedup |
|---|---|---|---|
| Settings glass `2560×1440` (0-pane) | 6.452 ms | 0.618 ms | 10.44× (byte-identical, -14.06 MB clone) |
| Settings glass `2560×1440` (sidebar) | 13.701 ms | 3.311 ms | 4.14× (byte-identical, -14.06 MB clone) |
| Settings glass `940×660` (sidebar) | 4.257 ms | 1.493 ms | 2.85× (byte-identical) |
| Menu glass `600×1020` (5 panes) | 12.437 ms | 5.876 ms | 2.12× (byte-identical) |
| Battery card glass `510×380` | 3.474 ms | 1.484 ms | 2.34× (byte-identical) |
| Notice Brightness 60% (`1.5×`, classic / fill / capsule) | 17.07 / 19.65 / 10.26 ms | 3.23 / 3.14 / 2.13 ms | 5.29× / 6.27× / 4.83× (byte-identical) |
| Notice Arabic + buttons (`1.5×`, classic / fill / ring) | 29.30 / 32.41 / 22.50 ms | 4.75 / 4.46 / 3.35 ms | 6.17× / 7.27× / 6.72× (byte-identical) |
| App icon extraction on UI thread (5 apps) | 83.87 ms | 0.00 ms | COM STA worker + hover prewarm |
| Resident audio refresh (10 outputs, 7 sessions) | 14.109 ms | 1.972 ms | 7.15× |
| `hid::list()` (28 live interfaces, cold vs cached) | 1.162 ms | 0.127 ms | 9.2× |
| Dead PID check (`exe_path_checked`) | Toolhelp snapshot | 0.2 µs | Zero Toolhelp fallback |

| Verification | Result |
|---|---|
| `cargo test --workspace --locked` | 220 passed, 0 failed (including `optimized_glass_is_byte_identical_to_reference`, `optimized_notice_is_byte_identical_to_reference`, `slider_drags_coalesce_while_preserving_barriers`, `every_text_has_its_arabic`). |
| Live hardware probes (`--release`) | `audio_probe`, `hid_list`, `device_report` read all 10 outputs, 7 sessions, 9 HID devices, Viper V3 Pro and Arctis Nova 7 cleanly. |
| Visual check | `demo_shots` and `settings_shots` inspected in English (LTR) and Arabic (RTL) including the clickable master mute speaker/percentage button and Settings → Sound system mute hotkey section. |

## Layout fix in ChatGPT and in games (2027-01-01)
On GitHub's Windows machine, v2.4.0 beside the new build. ChatGPT itself can't be signed in to there, so a stand-in was used: Electron with a ProseMirror message box, as ChatGPT's is, its window given the style measured on the real app.

**Cause in ChatGPT.** Its window drops its title bar while maximised (style `0x14C70000` to `0x15070000`; measured by three people in openai/codex issue 63890) and covers exactly the work area. Where the taskbar hides itself the work area is the whole screen, so LiteTray took ChatGPT for a full-screen game and let its shortcuts go; `Ctrl+K` then opened ChatGPT's own search. A maximised window with a sizing border is an app now (`placement::is_fullscreen`).

| Stand-in chat app | v2.4.0 | New |
|---|---|---|
| In a window; maximised with its title bar | converted | converted |
| Maximised as ChatGPT is, the taskbar hides itself | **nothing; Ctrl+K reached the app** | converted, also with Ctrl+Alt+A and Ctrl+Alt+E |
| The same, the taskbar always there | not run | converted |
| Nothing selected; two lines; Arabic to English; undo; clipboard afterwards | as they should be | the same |

| Stand-in games (borderless, over the whole screen) | Option off | Option on |
|---|---|---|
| Keys from window messages | the game gets Ctrl+K, as in v2.4.0 | converted in about 0.33 s, undone, clipboard kept |
| Raw input, ordinary messages off | the same | the same |
| Keys looked at once a frame (60 a second) | the same | the same; the game also sees the Ctrl+K itself. Ctrl+C with no pause between its keys was never seen, so in a game each key is held for two frames. |
| SDL (pygame), full screen | the same | the same; "select the text first" shows over the game |

| Check | Result |
|---|---|
| The switch in Settings, both languages and looks | Followed at once by the game in front, on and off. Off for anyone who updates. |
| Idle, one minute, v2.4.0 / new / new with the switch on | 0.0110 / 0.0106 / 0.0108% of one core; 2.52 / 2.47 / 2.51 MB committed |
| Not checked | The real ChatGPT app and any real game. A game run as administrator (LiteTray says it can't type there), one whose chat can't select, copy or paste, and one that refuses keys sent by programs stay out of reach. |

## Undo in games at once (2027-01-01)
Undo selected the converted text one letter at a time, with a pause around each, so that games which look at the keyboard once a frame could follow: 7 s for 100 letters. Now all of it is selected in one go. Measured on GitHub's Windows machine beside main at `efd04f1`, in twelve stand-in games with a real caret; from the shortcut let go to the text on the screen.

| Stand-in game | Undo, 100 letters | Undo, 400 letters | Ctrl+K |
|---|---|---|---|
| Told of every key (window messages, raw input, SDL; Ctrl and Shift looked up at once or once a frame; 60 and 30 frames a second) | 7.0 s, now 0.18 to 0.23 s | 27.5 s (window messages), now 0.18 to 0.24 s | 0.18 to 0.21 s, now 0.11 to 0.17 s |
| Looks at all keys once a frame (60 and 30 a second) | 7.0 s, now 0.28 to 0.29 s | now 0.27 to 0.29 s | 0.18 to 0.20 s, now 0.26 to 0.30 s |
| The same, its chat box doesn't know Shift+Home | 6.9 s, now 0.88 s | now 0.87 s | the same |
| The same, and doesn't know Ctrl+A either | 7.0 s, now 8.3 s: letter by letter is all that is left | now 29 s | the same |

| Check | Result |
|---|---|
| Text before, after and on both sides of the converted part; Arabic to English; the same word twice | Only the converted part is undone. |
| Typed on after converting | The converted part is found and undone (0.4 to 0.5 s), where the chat box knows Ctrl+A. |
| The text is gone, or can't be told from the same word elsewhere in the box | Nothing is changed, and a notice says so. The second happens only in a game that looks at the keys once a frame and doesn't know Shift+Home. |
| Ctrl, Shift and Alt afterwards; the clipboard | Let go every time; kept every time. |
| Outside games | As before. |
| Not checked | A real game. |

## The living edge: glass redesigned (2027-01-01)
On GitHub's Windows machine (1920×1080, no graphics card: Windows' compositor ran on the processor, with the blur forced on), the new build beside main as it was (`efd04f1`), in turns. Made-up devices and a made-up Sonar. Not tried on the owner's PC, nor on two monitors, at 125-150% scaling or with an animated wallpaper.

| Looked at | Result |
|---|---|
| The menu, a notice, the battery card, Settings and the board over a dusk, a bright beach, a night, a page half white and half code, and plain white; dark and light | The colours behind come through and the edges light up in them. Found on the way and fixed: white pages made dark glass mauve, the chosen button vanished on light glass over white, and the edge nearly did over black. |
| Solid to clear in five steps, blue and pink, dark and light | Each step differs, and the text reads. |
| In Arabic, dark and light | The same, from the right. |
| Transparency effects switched off and on while Settings is open | Solid, then glass again. |
| The title bar of Settings by mouse: moved, sized at a corner and at the top edge, maximized and back by its button and by double click, snapped, minimized and back, its right-click menu, another window in front and back, another virtual desktop and back, closed | As every window does it, and the glass follows. Nothing is left on the screen afterwards. |

| Measured (three runs each, in turns) | main | New |
|---|---|---|
| Settings on screen after (6 openings a run) | 190 ms | 154 ms |
| The compositor's work to open it | 85 ms | 68 ms |
| The compositor's work while Settings is dragged, per second | 1221 ms | 1021 ms |
| Menu on screen: first time; again | 63-70 ms; 31-35 ms | 61-68 ms; 29-32 ms |
| Private memory with the menu open; with Settings open | 6.3 MB; 11.1 MB | 6.4 MB; 11.4 MB (its title bar is now in its picture) |
| Settings open and still, 4-5 s | 0 ms | 0 ms |
| Left alone for a minute | 0.119% of one core (mostly the check's own hook), 2.68 MB committed | 0.129%, 2.64 MB |
| Painting the glass (Linux, 400×600 menu; 2560×1440 board) | 8.5-10.7 ms; 53 ms | 8.7-9.2 ms; 48-49 ms |

The first build had the window's own blur and the pane's at once: that took the compositor 1775 ms per second of dragging against 1334, which is why there is one at a time.

## Layout fix in apps run as administrator (2027-01-02)
Owner: Ctrl+K did nothing in Marvel Rivals, which runs as administrator. Then: no notices, two presses instead of three, Ctrl+X. On GitHub's Windows machine, with stand-in games run elevated (high integrity) and LiteTray started as Windows starts it for a person: not elevated, medium integrity. Another normal program pressed a key ten times with the game in front and the game got none of them, so Windows' barrier was really there. A keyboard hook noted every key pressed by a program other than the tester; beside a game that isn't elevated it did see LiteTray's.

**What a normal program sees of the keys there.** With a game that isn't elevated in front, `GetAsyncKeyState` showed the X or the C held when the clipboard changed. With an elevated one it showed nothing, so a cut can't be told from a copy and both are taken the same way.

**When is a line clearly in the wrong layout?** Measured on real lines that had no part in making or tuning it: Dota 2 match chat (CONDA, its test and validation files), chat rooms (NPS Chat), and Saudi tweets and Gulf tweets (Saudi irony dataset, the half not used for tuning; ArSarcasm) cut into pieces of one to six words. Each line as it is, which must stay, and as it looks typed on the other layout, which must be fixed.

| Lines | Right ones changed | Wrong ones fixed |
|---|---|---|
| Dota 2 | 81 of 12,000 (0.68%) | 11,211 of 12,000 (93.4%) |
| Chat rooms | 38 of 7,801 (0.49%) | 7,603 of 7,801 (97.5%) |
| Saudi | 40 of 12,000 (0.33%) | 11,771 of 12,000 (98.1%) |
| Gulf | 9 of 1,978 (0.46%) | 1,919 of 1,978 (97.0%) |
| All | 168 of 33,779 (0.50%) | 32,504 of 33,779 (96.2%) |
| Of them: 5 letters or more | 52 of 25,982 (0.20%) | 24,991 of 25,170 (99.3%) |
| 2 to 4 letters | 110 of 7,452 (1.48%) | 7,393 of 8,110 (91.2%) |

Right ones it changed are mostly keys hit at random and rare short words ("sf", يشيخ); wrong ones it left are mostly single letters, faces, and words that are right in both ("wp" is صح, "hi" is اه). A line takes 0.3 ms.

| Stand-in games run as administrator, full screen | Result |
|---|---|
| v2.5.0 | "can't type into an app run as administrator"; text unchanged |
| Ctrl+X, Ctrl+V, in games reading window messages, raw input, the keys once a frame, SDL, and one that copies without naming itself as the clipboard's owner | Pasted fixed, both ways. Fixed 2-17 ms after the game's own change of the clipboard, and with the V pressed 200 to 0 ms after the X was let go, 3 of 3 each time |
| Right, mixed and unclear text, digits | Pasted as it was |
| The shortcut after a cut | The text as it was; cut once more it stays so; the shortcut again fixes it. Text that wasn't clear is fixed by it. |
| Text copied elsewhere before, or by another program while the game is in front; a picture | Left as it is |
| Keys LiteTray pressed, language changes it asked of the game, notices | 0, 0, 0 |
| *Work in games too* off | The game gets its own Ctrl+K, and a cut stays as it is |

Then the owner: "only in the games that need administrator rights; ChatGPT for example works the usual way". In each of these the same was done: a line in the wrong layout, one to Arabic and one to English, cut, and copied, and pasted; then Ctrl+K, and undo.

| Everywhere else | What is cut or copied | Ctrl+K |
|---|---|---|
| The ChatGPT stand-in (Electron, its window styles), in a window; maximised with the taskbar hiding itself, and not; straight after a game run as administrator | As it is, LiteTray never puts anything there | Fixed in place, undone, clipboard kept |
| A normal window; normal games, *Work in games too* on | The same | The same |
| A window run as administrator | The same | "can't type into an app run as administrator", as in v2.5.0 |
| The Electron stand-in run as administrator, maximised | The same | "select the text first", as in v2.5.0: Windows doesn't let LiteTray see that it is elevated |
| *Work in games too* off: a normal game; a game run as administrator | The same | The game's own |

| Elsewhere | Result |
|---|---|
| Windows and games that aren't elevated, v2.5.0 beside the new build | The same: converted, undone, clipboard kept |
| The note in Settings, both languages | Looked at, nothing cut off |
| Idle, one minute, twice each, v2.5.0 / new | 0.0007 and 0.0009 / 0.0008 and 0.0009% of one core; 2.16 and 2.21 / 2.22 and 2.16 MB committed. The exe is 0.17 MB larger (16.65 MB). |
| Idle with the elevated game in front, one minute, v2.5.0 / new | 0.0017 / 0.0018% of one core; 2.23 / 2.16 MB committed |
| Not checked | Marvel Rivals itself, and whether its chat box accepts Ctrl+X and Ctrl+V: nothing found says so either way. A program that names no owner and copies in the background while the game is in front is taken for the game. |
