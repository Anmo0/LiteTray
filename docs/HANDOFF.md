# LiteTray handoff (from the planning session, 2026-11-30)

Planning happened in another session.

Read first: `GLOSSARY.md`, `docs/adr/0001..0003`, `docs/research/features-and-risks.md`.

## Goal
One native Windows 11 tray app replacing EarTrumpet and Twinkle Tray (and battery readers like HaloBattery) on the owner's PC, using almost no resources. Personal use, unsigned, Windows 11 22H2+ (owner runs Insider build 26300). UI in English. The owner speaks Arabic; talk to them in Arabic.

## v1 scope (all decided by the owner)
1. **Sound Setups + Output Cycle**
   - One hotkey (default Ctrl+Alt+S; F13–F24 also accepted so Razer Synapse can map Fn+/ to F13) steps through an owner-chosen, ordered list of Sound Setups. Cycling only, no per-setup hotkeys.
   - A Sound Setup holds the Default Output, the Communications Output and the App Pins. The settings screen pre-fills a new setup from the current state.
   - The two main setups:
     - **Sonar**: default output "SteelSeries Sonar - Gaming", communications "Sonar - Chat", Sonar's own per-app pins.
     - **Voicemeeter**: default and communications both "Speakers (VB-Audio Voicemeeter VAIO)".
   - **Pin Release** (ADR 0002): switching to Voicemeeter first saves every App Pin to a file on disk, then clears the pins so every app follows the default. Switching back restores them exactly. Pins live under `HKCU\Software\Microsoft\Internet Explorer\LowRegistry\Audio\PolicyConfig\PropertyStore` (over 1,000 entries; Discord is pinned to Sonar Chat per version). Use IAudioPolicyConfig as EarTrumpet does; detect unsupported builds and tell the owner.
   - **To test**: whether Sonar re-pins newly launched apps during a Pin Release. If it does, watch pins and pull them back.
   - **Never touch microphones**; the mic belongs to Sonar.
   - Never delete a setup because its device is missing. At startup, re-apply the last setup only if the current state differs.
   - Show a small on-screen notice (~1.5 s) naming the new setup.
   - Per-app output routing as a feature of its own: not needed, since Sonar does it.
   - Also check what Sonar's own "set as default" button does, and mirror it.
2. **Volume**: a slider per app with an active audio session, plus the current device's master volume.
3. **Brightness**: DDC/CI for two monitors, the ZOWIE XL and the ASUS VG27AQ3A (no WMI brightness). Per-monitor min/max calibration, because the ZOWIE looks weaker; a Brightness Link that uses the calibration; Ctrl+Alt+Up/Down for ±10% with an on-screen notice.
4. **Keep Awake**: an on/off toggle, no timer, off after a reboot. A small dot on the tray icon while it's on.
5. **Batteries** (build last)
   - **Devices**: Razer Viper V3 Pro (USB 1532:00C1, Razer HID protocol), Arctis Nova 7 (dongle 1038:22A1, SteelSeries HID protocol; differs from the common 2202); DualShock 4 (054C:09CC) and MonsGeek keyboard dropped because both are wired (owner, 2026-11-30); and the GAMING DONGLE headset (0124:0C21) dropped too (owner, 2026-12-22): its only HID interface is media keys (000C:0001, input 3 bytes, no output or feature report), so there is no battery to read; it stays a Sonar and Windows sound output.
   - Windows exposes no battery level for any of these.
   - Synapse and SteelSeries GG are running: if a read fails, show "—".
   - Read every 5 minutes and whenever the flyout opens.
   - Show a Battery Icon per chosen device in the tray, with the percentage drawn on it and the device name on hover; the others appear only in the flyout.
   - Windows notification below 15%.
   - On first run, open the Settings page where the owner pins tray icons (apps can't force this).
   - AirPods Pro and MX-EP115: out of v1.

## Gaming screen (owner, 2026-11-30)
- The owner plays on the ASUS VG27AQ3A (primary, `\\.\DISPLAY1`, 2560x1440 at 0,0). The ZOWIE XL (`\\.\DISPLAY2`, BNQ7F32, 1920x1080 at -1920,200) is the side screen.
- On-screen notices (sound setup, brightness) appear on the ASUS again (owner, 2026-11-30 evening; default `notice_monitor = AUS27EF`), found by EDID ID, falling back to the primary. They still never take focus. The monitor can be changed in Settings.
- Notices never take focus or activate (WS_EX_NOACTIVATE, SWP_NOACTIVATE, no SetForegroundWindow), so a full-screen game is never minimised.
- During development, test windows also go on the ZOWIE and never take focus.

## UI
- Layout A: one stacked flyout above the tray (sound setup chips, app sliders, monitor sliders with Link and Keep Awake, battery section).
- Right-click menu: Settings, Start with Windows, Exit.
- Starts with Windows via the HKCU Run key, no admin. Settings are a small file in the user profile.

## Technology (ADR 0001)
- Rust with windows-rs.
- Pick the UI library by measurement: build the same tray + flyout + slider test in Slint and in plain Win32, and keep Slint only if it idles under 15 MB RAM and near 0% CPU; otherwise use plain Win32.
- Budget for the whole app: under 15 MB idle, ~0% CPU.

## Out of scope (ADR 0003)
Taskbar transparency (TranslucentTB stays), memory cleaning (PC Manager stays), mic-mute hotkey.

## Retiring the old apps
Keep EarTrumpet and Twinkle Tray until LiteTray has run for a week without problems.
The owner chose to retire them early: EarTrumpet 2.3.0 and Twinkle Tray (Store packages) were uninstalled on 2026-11-30. No separate battery reader was installed. Screenshots of LiteTray's UI (sample data) are in `docs/images/`.

## Environment status at handoff
- git available. No Rust or MSVC yet. Installs were started from the planning session, with the owner's approval:
  - `winget install Rustlang.Rustup`
  - `winget install Microsoft.VisualStudio.2022.BuildTools` with the VCTools workload (UAC prompt).
- Verify with `rustc -V` and `cargo -V` (refresh PATH from the Machine and User values), and check `link.exe` via vswhere.
- Rustup may still need `rustup default stable-x86_64-pc-windows-msvc`.

## Suggested order
1. Toolchain check and `git init`.
2. UI memory prototype (ADR 0001).
3. Pin Release test with Sonar.
4. Audio core.
5. Brightness, Keep Awake, hotkeys and notices.
6. Flyout, tray, settings and startup.
7. Batteries.

Use TDD where there's logic (setup diffing, cycle order, pin snapshot and restore, calibration math) behind seams over the Windows APIs. Commit in small steps, and don't push anywhere.

## Added after v1 (owner, 2026-11-30)
- **Customise** (owner, 2027-01-01): "full customisation of any feature: how long notices stay, the main interface, what shows and what doesn't", with Keep awake as the example of something to hide. What can be arranged is in `litetray_core::custom`, one line of settings.ini each (`menu`, `menu_parts`, `tray_menu`, `taskbar`, `taskbar_main_only`, `settings_pages`, `messages_off`, `message_seconds`, `message_place`, with a minus before what is hidden); `app/customise.rs` puts it on the page and follows it. Three rules: as it comes, nothing looks different from before; hiding never turns anything off; Keep awake shows itself while it is on. New in the menu, on the taskbar or among the pages: add its name to the list there, and older files show it. A new message goes through `App::say` with its `custom::Kind`, which knows whether it shows and for how long. The notices' look, the countdown size, the glass and the window's look moved there from General.
- **Shortcuts** (owner, 2027-01-01): "all shortcuts in one place, change them and see any clash with another program". The nine are one list in `litetray_core::shortcuts` (names, what may be a shortcut, who has the same keys); a new one goes there and gets its row on `ui/settings_shortcuts.slint`. The Sound and Display pages only show the keys and lead there, so no two places can disagree. New keys are heard by the Settings window itself (a window subclass in `app/shortcuts.rs`, no keyboard hook: antivirus programs take those for key loggers), and LiteTray lets its own go meanwhile. A press that another program has as a shortcut never arrives; only the key coming up does, and that is how it is told. Windows doesn't say who has one. `none` in settings.ini is a shortcut without keys.
- **Own buttons** (owner, 2027-01-01): "a button in the menu that opens a program, a folder or a website you use every day". `[button]` sections in settings.ini, the rules for them in `litetray_core::buttons`, Windows' side in `opener.rs`, off the UI thread. The target goes to the shell as it is, never through a command line, and through Explorer when LiteTray is elevated, so it never hands an administrator's rights on. Icons come from Windows, a website's from the website alone.
- **Close LiteTray** (owner, 2027-01-01): "a quit or close button when pressing the app's icon at the bottom". The menu's last line, outside the order of the panes (`menu_parts`: `close`), does what *Exit* does. It asks only when something would be lost: a Pomodoro that runs or is paused, or Keep awake.
- **Arabic interface** (owner, 2026-12-24): English or Arabic, picked in Settings > General and applied at once. All texts are in one gettext file, `crates/core/lang/ar/LC_MESSAGES/litetray.po`, for the windows (`@tr` in the .slint files) and the Rust code (`tr`, `fill` in `litetray_core::lang`); a test fails when a text has no Arabic or an entry is unused. Slint has no right-to-left layout, so `ui/dir.slint` gives every row its order and side: a new row needs `layout-order: Dir.at(n)` on its parts and `Dir.x` for fixed places. The files LiteTray writes for others (device list, AI prompt, usage.txt) stay in English.
- **Glass** (owner, 2026-12-27): Settings > General > Glass sets how see-through the glass is and its colour, for every window and notice (`glass`, `glass_colour` in settings.ini). Automatic colour and the middle of the slider are the look it was designed with, redone on 2027-01-01 (owner: "redesign the glass to be 100 times better without affecting speed or resource use"; the grey glass and its white rims didn't please): live colours, edges that light up in them, one rule for controls, and a title bar of Settings that is glass too. The colour of the event stays on the notices (their icon, ring and the Colour glass fill); the glass itself takes the picked colour. The Capsule, the prayer card and the Pomodoro panel aren't glass and keep their own colours. See ADR 0004.
- **Layout Fix** (replaces radd, see `docs/research/radd.md`): Ctrl+K smart, Ctrl+Alt+A to Arabic, Ctrl+Alt+E to English, Ctrl+Shift+Z undo; radd's own shortcuts, so muscle memory stays. It acts only on selected text (select first, then press the shortcut; nothing selected = nothing happens, as in radd), including the whole-line copy VS Code and Visual Studio make with no selection. Unlike radd it restores the clipboard, puts the layout back on undo, stays out of terminals, and releases its shortcuts while a full-screen game is in front, unless Settings > Shortcuts > Work in games too is on (`fix_in_games`, off by default; owner, 2027-01-01). In a game Ctrl and Shift are held for two frames around the other keys, since many games look at the keyboard once a frame; the first copy shows whether the game is told of every key or has to be given time for each. Undo in a game selects the whole text in one go (never letter by letter unless nothing else works), copies what it selected and replaces it only if the converted text is there (owner, 2027-01-01: undo must be instant). A maximised window isn't a game, even without a title bar and over the whole screen: ChatGPT's is like that when the taskbar hides itself. In a full-screen game run as administrator (Marvel Rivals is; owner, 2027-01-02: "the safe way", and "only in the games that need administrator rights; ChatGPT for example works the usual way") LiteTray sends nothing at all, neither keys nor the layout switch: the owner presses Ctrl+X and Ctrl+V (owner: "two presses, not three", "make it Ctrl+X"). While such a game is in front with Work in games too on, and only then, LiteTray listens for changes of the clipboard; `Worker::by_itself` fixes what was cut when `litetray_core::layout_guess` finds it clearly in the wrong layout, and leaves everything else. Windows hides which keys are down in an elevated app, so Ctrl+C is taken like Ctrl+X. Nowhere else is a cut or a copy looked at: every other window and game takes Ctrl+K the usual way, and an elevated app that isn't a full-screen game gets v2.5.0's notice. The shortcut is `Worker::by_hand`: it forces the fix or puts the earlier text back, and text put back isn't fixed by itself again. None of this shows a notice (owner, 2027-01-02: "I don't want notices when copying and pasting"); the log says what it did. Only text copied in that app is touched (the clipboard's owner is the same process, or, when it has no owner, it changed since the app came to the front), a second press puts the earlier text back, and what isn't text is left alone. Don't run LiteTray as administrator or give it uiAccess to get around this: it would press keys in games whose rules name such tools. radd must not run at the same time: both want the same shortcuts. The owner had radd removed on 2026-11-30 (MSIX package `Raadx.radd` 0.2.0, with its startup task and data); LiteTray holds all four shortcuts since.
- **Logo**: "Halo" (owner's pick of three, 2026-11-30): a dial arc around a warm glow, rose to peach on deep navy. Sources in `assets/`, regenerated by `examples/make_logo.rs` (its size preview goes to `target/preview_sizes.png`).
- The ASUS monitor speaker is chosen inside Sonar; no extra Sound Setup is needed (owner).
- **Sonar output** (owner, 2026-11-30): a "SONAR OUTPUT" row in the flyout lists Sonar's real outputs (headset, monitor speaker, dongle) and moves Sonar's game, chat, media and aux channels to the one clicked, through Sonar's local API (`docs/research/sonar-output.md`). The mic channel is never touched. This is how the ASUS speaker is chosen; no extra Sound Setup.
- **Voicemeeter starts with its setup**: applying a Sound Setup whose output is Voicemeeter starts Voicemeeter (the edition whose settings file exists, Banana here) if it isn't running, minimises its mixer and gives focus back. Voicemeeter's "About" window is closed automatically when it shows up in the first 10 s (owner, 2026-11-30).
- **Batteries on every taskbar**: the strip sits at the far left of the primary and the ZOWIE taskbar, as one button; the card opens above the strip clicked. The flyout and the card never get a taskbar button (they are owned by a hidden window). Chip rows in the flyout wrap instead of running off its edge.
- **OBS follows the Sound Setup** (owner, 2026-11-30): after a setup is applied, LiteTray tells OBS (built-in WebSocket server, port and password read from OBS's own config) to switch scene and checks each named audio input's device, correcting it if wrong. Rules live in the settings file as `[obs SETUP]` sections: Sonar → scene `Record` (Game = Sonar Gaming, Discord = Sonar Chat, Media = Sonar Media); Voicemeeter → scene `2p` (Audio Output Capture = Voicemeeter VAIO). Devices are matched by name. The shared Mic/Aux (Sonar Microphone) is left alone. Needs OBS's WebSocket server turned on (Tools > WebSocket Server Settings).
### Keeper (2026-12-01)
- `keep_translucenttb = true`: the keeper thread (10 s wakes, process list only) starts TranslucentTB again when it stops, at most 3 times in 3 minutes, then offers Restart Explorer. After any restart the tray menu offers Restart Explorer, since the helper usually stays stuck.
- `keep_wallpaper = true`: when Wallpaper Engine runs and its selection changes, a `--wallpaper-snapshot` child photographs each monitor and sets it as that monitor's Windows wallpaper. To change it: start Wallpaper Engine, pick, close it.