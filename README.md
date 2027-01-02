<p align="center"><img src="docs/promo/banner.png" alt="LiteTray: one small Windows 11 tray app for sound, brightness, batteries, prayer times and a focus timer" width="100%"></p>

# LiteTray

**One small tray app for Windows 11 that replaces a handful of others.** It switches your sound output with one hotkey, gives every app its own volume slider, dims your monitors, and fixes text typed in the wrong keyboard layout. Your mouse and headset batteries, the next prayer and a Pomodoro timer sit right on the taskbar. It updates itself with one click.

It's written in Rust with native Windows APIs and stays out of the way: **about 23 MB of memory in use (4.9 MB committed, 3.6 MB private working set) and 0.01% of one CPU core while idle**, [measured](#resource-use-compared) on the owner's PC (v2.4.0).

**[Download the latest version](../../releases/latest)** · Windows 11, free, no installer · [How to install](#install)

[العربية ↓](#بالعربي)

<p align="center"><img src="docs/images/settings.png" alt="LiteTray's Settings window: a glass sidebar that shows each page's current state, and the Sound page" width="100%"></p>

## Features

Everything here works with plain Windows: no other app needed. This page follows the newest code; the [release notes](../../releases) say what each version has.

<p align="center"><img src="docs/promo/replaces.png" alt="What LiteTray does: sound setups, app volume, brightness, batteries, prayer times, Pomodoro, layout fix, looks and integrations" width="100%"></p>

### English or Arabic
Settings → General → **Language**. Everything changes at once, with no restart: Settings, the panel, the tray menu, notices and error messages. In Arabic the windows read from the right. A new install starts in Arabic when Windows itself is in Arabic. Choosing Arabic also turns the prayer times and the Pomodoro to Arabic; they keep a language setting of their own (Settings → Prayer times).

<p align="center"><img src="docs/images/settings_ar.png" alt="LiteTray's Settings in Arabic, reading from the right" width="85%"></p>

### The panel
Click the tray icon for what you change during the day, in the same glass as Settings: the volume and where the sound goes, a slider for each app, brightness, batteries and Keep Awake. The apps that play now stand first, as many as fit, and *All apps* opens the rest. Press the name of a part (Sound, Display, Batteries) to open its page in Settings; `Esc` goes back or closes.

<p align="center"><img src="docs/images/panel.png" alt="The panel above the tray icon: volume and setups, apps, brightness, batteries, Keep Awake, your own buttons and Close LiteTray" width="440"></p>

### Make it yours
Settings → **Customise** decides what shows and in which order. Every list there has a small picture of the result beside it, and each part of the page has an *Original* button that puts it back as it came (and then *Undo*). An update never changes what you see: until you change something, everything looks as it always did.
- **The menu:** drag Sound, Display, Batteries, Keep Awake and your own buttons into your order, or hide any of them. Sound's setups, Sonar outputs and apps can be left out one by one, and so can the items of the right-click menu (Settings and Exit always stay).
- **Your buttons:** up to 12 buttons in the menu for what you open every day. Pick a program from the ones on your PC (or browse for its file), pick a folder, or type a website's address. Each gets its own icon; give it another name, drag it into place, hide it or take it off. They open with your usual rights even when LiteTray runs as administrator, and one whose program or folder is gone says so. With no buttons the menu is as it always was.
- **Close LiteTray:** the menu's last line ends LiteTray altogether, like *Exit* in the right-click menu. With a Pomodoro or Keep Awake going, it asks once first. It can be hidden too.
- **The taskbar:** which readouts stand there and in which order, their size, and whether only the main screen's taskbar has them.
- **Messages:** which kinds show, how long each stays (1 to 20 seconds; the Pomodoro's, which waits for an answer, 5 to 120), on which of six places of which screen, and in which look.
- **Settings itself:** the glass, sidebar or board, and which pages it lists in which order. General and Customise are always there.

Hiding is not turning off: a hidden Pomodoro goes on counting, a hidden prayer time is still announced, a hidden battery still warns you when it is low. Keep Awake is the one that won't stay hidden: while it is on it shows itself in the menu, so the PC never stays awake without you knowing. All of it is plain text in `settings.ini` too.

### Shortcuts
Settings → **Shortcuts** has all nine in one place: the next sound setup, mute for the sound and for the microphone, brighter and darker, and the four of the layout fix. Click a shortcut's keys and press the new ones. Each can be cleared, or put back as it came.
- **Two with the same keys:** LiteTray says which of its shortcuts has them already, and can move them over in one click.
- **Keys another program has:** the row turns red instead of failing quietly, and LiteTray says so once when it starts. Windows doesn't tell which program it is; close programs one at a time, and the row clears as soon as the keys are free. New keys another program has are refused, and the old ones stay.
- **Keys that would get in your way:** a plain letter, or `Ctrl+C`, `Ctrl+X` and `Ctrl+V`, aren't taken. Others that programs commonly use are, with a note.

### Sound
- **Sound Setups.** A setup is where the sound goes: a default output and a communications output (plus the per-app output pins). `Ctrl+Alt+S` (or F13-F24) cycles through your setups in order, with a small on-screen notice. On first run LiteTray makes a setup for each of your real outputs (up to four, when there are at least two), so the hotkey switches between your speakers and headphones straight away; Settings can add a setup from whatever is active now. Settings → Sound lists each setup on one line with its name and output; a separate calls output and Pin Release are under **More options for each setup**, which stays on by itself when a setup uses them.
- **Pin Release** (under *More options for each setup*). A setup can save every per-app output pin to disk and clear them so all apps follow the default. Switching back restores them exactly.
- **System sound mute** (hotkey + click-to-mute). Click the speaker icon or percentage (`100%`) beside the master volume slider in the panel or Settings to mute or unmute Windows sound immediately (dragging above `0%` unmutes automatically). Turn on **System sound → Mute it with a hotkey** in Settings → Sound and pick its keys in Settings → Shortcuts (e.g. `Ctrl+Alt+V` or `F14`, works inside full-screen games with an on-screen notice and tray menu switch). When SteelSeries Sonar is the active output, it mutes Sonar's own classic master directly.
- **Microphone mute hotkey** (off until you turn it on in Settings > Sound). `Ctrl+Alt+M` mutes and unmutes the default microphones, the communications one Discord and Teams use included, and works inside full-screen games. While the mic is muted the tray icon turns into a red crossed-out microphone, so it's never left muted by mistake. Once it's on, the tray menu has the same switch.
- **Follow the headset** (optional: Settings → Sound → *Follow the headset*, off until you turn it on). Pick a headset from the devices with a battery, a setup for when it turns on and one for when it turns off. Turn the headset on and the sound moves to it; turn it off or let the battery run out and it moves back. It works for headsets whose dongle stays plugged in, like the Arctis Nova 7, because it goes by the headset answering, not by the dongle. Dongles LiteTray asks directly (SteelSeries, HyperX, Corsair, Razer and those in `batteries.ini`) get one small request every 2 seconds, so the switch takes about 2 to 3 seconds; Bluetooth and Logitech headsets are looked at less often and take longer. Starting LiteTray never switches by itself.
  - **With SteelSeries Sonar** (the Sonar integration on, and Sonar lists the headset): LiteTray moves Sonar's output instead, since Windows plays to Sonar and Sonar picks the real device. On: Sonar goes to the headset. Off: Sonar goes back to where it played before, or to your speakers or monitor, never to another headset or dongle that isn't worn, and outputs that play in another room (like Steam's streaming speakers) come last. No setups are needed then, so Settings hides the two setup pickers.
  - **Keep Sonar's devices in your order** (Settings → Sound, with the Sonar integration on; off until you turn it on). Sonar sometimes reorders its Device Manager or lets excluded devices back in. LiteTray remembers your order for its outputs and microphones and puts it back.
  - **Using SteelSeries GG already?** Its own *Backup device switch* (GG → Settings → Sonar) does the same for SteelSeries headsets: put the headset first and your monitor or speakers next in its priority list and turn on the switch for when the wireless headset turns off. Use one of the two, not both.
- **Per-app volume** with each app's own name and crisp DPI-matched icon. Click any app's icon to mute or unmute it directly (dragging above `0%` unmutes). One slider per app, gathered from *every* output, not just the default. Discord gets two sliders: **Discord call** (the people you talk to) and **Discord sounds** (mute, deafen and notification sounds).

### Monitors
- **Brightness over DDC/CI** for each external monitor, with per-monitor min/max calibration, an optional link that moves all monitors together, and `Ctrl+Alt+Up/Down` for ±10%; the two keys and the step (5, 10, 20 or 25%) are yours to change in Settings → **Display**, or turn them off.
- **Keep Awake** toggle (a dot appears on the tray icon while it's on).

### Batteries
- **On the taskbar,** at its far left, on every taskbar: a small mouse and headset readout. Click it for a card with the details, in the look you pick: Classic, Bars, Rings, Cells or Segments. Levels are read when a cable is plugged in and when the card or flyout opens, so charging shows almost at once; between those, every 15 seconds while a device charges or a level moves, and every 2 minutes once everything has held still for a minute. Below 10% a Windows notification (or an on-screen notice, see *Looks*) asks you to charge that device ("Charge your mouse"), with the device's own icon; pick your own level (5 to 50%) in Settings → **Batteries**. It comes once, then again only after the device has charged past that level by 5 points. Only devices that are connected show up.
- **Razer mouse settings** (optional: Settings → Batteries → *Mouse settings on the card*, off until you turn it on). The battery card then changes the mouse's DPI (− and + move it by 50, 400 to 3200 are one click, and any number from 100 to 35,000 can be typed) and its polling rate, 125 to 8000 Hz. Both are saved in the mouse itself, so they work without Razer Synapse. Tested on the Viper V3 Pro; over its cable the mouse stops at 1000 Hz, so the card shows only the rates of the connection in use, and changes by itself when you plug the cable in or go back to the dongle.
- **Bluetooth devices:** any connected Bluetooth headset, earbuds, mouse or keyboard that reports its battery to Windows (the level shown in Settings → Bluetooth & devices) shows up on its own, with no setup. Windows gives no charging state for these.
- **Xbox controllers** running on their battery. Windows gives four steps only (empty, low, medium, full).
- **Wireless dongles, read straight over HID** (Windows has no battery level for them), with no vendor app needed:
  - **Logitech:** mice, keyboards and G headsets on Unifying, Bolt and Lightspeed receivers (up to six devices each) or on a cable, over HID++ 2.0, the protocol G HUB and Logi Options+ use. Name and type come from the device.
  - **Razer:** every mouse, keyboard and dongle that uses Razer's 90-byte report protocol (Viper, DeathAdder, Basilisk, Naga, BlackWidow and others).
  - **SteelSeries:** Arctis 1, 7, 7+, 7P, 7X, 9, Pro, Nova 3P, Nova 5, Nova 7 (all versions) and Nova Pro Wireless.
  - **HyperX:** Cloud II Wireless and Cloud Alpha Wireless. **Corsair:** Void, HS70, HS75 and HS80 wireless.
  - Only read requests are sent for batteries; the one thing LiteTray writes to a device is a change you make in *Razer mouse settings* above. The protocol facts come from Solaar (Logitech), OpenRazer (Razer) and HeadsetControl (headsets); the code is LiteTray's own. Only the Viper V3 Pro and Arctis Nova 7 are tested on hardware so far: if your device reads wrong, open an issue.
  - A headset whose dongle sends no battery level (such as "GAMING DONGLE", USB 0124:0C21) isn't in the battery list; it stays a sound output.
- **A device LiteTray doesn't know yet:** Settings → Batteries → **Let your AI add it** copies a ready prompt with this PC's device list. Paste it into an AI that can work on your PC (Codex, Claude Code, Antigravity and the like). It finds the device's battery protocol and writes `%APPDATA%\LiteTray\batteries.ini`, a short file that says which request to send and where the level is in the reply. LiteTray reads it when the battery flyout opens, and the Batteries page shows any line it couldn't read. The prompt tells the AI to send read requests only. Or press **Save list** there and attach the list to an [issue](../../issues).
- Every detected device shows on the taskbar, in the menu and on the card; Settings → **Batteries** keeps one off the taskbar, or hides it everywhere. Settings lists only the devices this PC has.

<p align="center"><img src="docs/images/battery_card.png" alt="The battery card in its five looks" width="100%"></p>

### Prayer times
- **Next prayer on the taskbar,** beside the batteries, with a minaret: `العصر 1س 05د` until the adhan, then `الإقامة 12د` in green until the iqama. It's on by default; Settings turns it off. Click it for the prayer card, in green and gold: the Umm al-Qura Hijri date, a countdown to the adhan (then the time since it) and to the iqama, and today's times (Sunrise shows when its time ends, 15 minutes later, in place of an iqama). Pick its look: Classic, Timeline or Mihrab.
- **A notice at prayer time.** When the adhan comes, a notice with a mosque says "حان الآن وقت صلاة العصر" (or "It's time for Asr") for 3 seconds (or as long as you set in Settings → Customise → Messages), in the look you picked for notices. It never takes the focus. It's on by default; *Notice at prayer time* in Settings → **Prayer times** turns it off.
- **Arabic by default,** laid out right to left in a Naskh face (Amiri where installed, else Sakkal Majalla, which comes with Windows' Arabic fonts). English is one switch away in Settings.
- Umm al-Qura method (Fajr at 18.5°, Isha 90 minutes after Maghrib, 120 in Ramadan), computed on the PC with no internet. Within a minute of the published times in the cities and dates it's tested on. The Hijri date (and so Ramadan) comes only from Windows' own Umm al-Qura calendar.
- The countdown is drawn larger and semibold than the battery text so it reads at a glance; Settings → Customise → Taskbar → *Countdown size* picks Normal, Large (default) or Larger. Arabic countdowns use IBM Plex Sans Arabic, which comes inside LiteTray, with digits of equal width, so the text stands still while it counts down. On a light taskbar everything is drawn dark.
- Pick the city and language in Settings → **Prayer times** (Riyadh by default): 125 main cities in the list, and a search that finds every one of the 4,553 Saudi towns and villages in GeoNames offline, in Arabic or English, plus cities anywhere else. Pressing *Search* also asks open-meteo.com for those: only the name you typed is sent, and those cities use the PC's time zone. Iqama waits default to Fajr 25, Dhuhr 20, Asr 20, Maghrib 10 and Isha 20 minutes; set your mosque's own on the same page.

<p align="center"><img src="docs/images/prayer_card.png" alt="The prayer card in its three looks: Classic, Timeline and Mihrab" width="100%"></p>

<p align="center"><img src="docs/images/prayer_notice.png" alt="The notice at prayer time, in Arabic and in English" width="100%"></p>

### Pomodoro
- **A focus timer on the taskbar** (off by default; turn it on in Settings → **Pomodoro**). Click it to start a 25-minute focus, click again to pause or resume, right-click it to stop. When the focus ends a 5-minute break starts on its own; when the break ends the timer waits for your next click.
- **You see when it ends.** A notice on the screen says what ended and what comes next, with buttons: take the break or go on for 5 more minutes, and start the next focus after a break. It stays until you press one, close it, or have been at the PC for 20 seconds (or the time you set), so it waits for you if you stepped away. It never takes the focus from what you're typing in. An optional sound comes with it (off by default).
- **You see how it went.** Red counts a focus, green a break, a pause sign in the same colour is a pause. A focus that ran to its end leaves a green check mark and "Finished"; one you stopped says "Stopped", and never counts as finished.
- **Hold it down for the controls** (a long press, half a second): pause, skip, restart, stop, 5 minutes more or less for what is running, the focus and break lengths, and the way to all its settings. They work with the keyboard too (Tab, Enter, `+`, `-`, Esc). The tray icon's menu opens them as well.
- Once it runs, the counter shows the time left to the second. It wakes for that only while it runs: not while it waits or is paused, and once a minute behind a full-screen app on your only screen.

<p align="center"><img src="docs/images/pomodoro.png" alt="The Pomodoro on the taskbar, its controls, and the notice when a focus ends" width="100%"></p>

### Typing
- **Layout fix** (on by default when an Arabic keyboard layout is installed). Typed Arabic with the English layout on, or the reverse? Select it and press `Ctrl+K`: the text is converted to the other layout and the window switches to that layout. `Ctrl+Alt+A` / `Ctrl+Alt+E` force Arabic / English, and `Ctrl+Shift+Z` undoes it. Your clipboard is restored afterwards, terminals are left alone, and the hotkeys are released while a full-screen game is in front. Turn on **Work in games too** (Settings > Shortcuts) to use them there as well: it works in games whose chat can select, copy and paste. LiteTray presses `Ctrl+C` and `Ctrl+V` for you, which some online games don't allow, so check your game's rules first. Some games **run as administrator**, and Windows lets no key of LiteTray's through to them, so it presses none there. In such a game, full screen and with **Work in games too** on, select the text and press `Ctrl+X`, then `Ctrl+V`: what you cut is fixed in between when it is clearly in the wrong layout, and stays as it is when it isn't. The shortcut, pressed before `Ctrl+V`, fixes what LiteTray wasn't sure of, or brings back the text as it was. No notice is shown, and the keyboard layout stays as it is. Everywhere else, other games included, `Ctrl+K` works as usual and what you cut or copy is left alone.

### Looks
- **On-screen notices:** LiteTray (the default, a pane like those of Settings), Clear glass, Colour glass (fills up to the brightness or battery level, in a colour for what happened), Ring, or Capsule, in Settings → Customise → Messages. The glass is live: Windows blurs what is behind the notice and it changes as that changes. *Use it for every message* shows the battery and update messages this way too (the Pomodoro's and the prayer times' always are), instead of Windows notifications. *Show them on* picks the monitor.
- **Glass:** Settings → Customise → **Glass and window** sets both for the whole app at once: the menu, the Settings window, the battery card and the glass notices. *Colour* is LiteTray's own (dark or light with Windows), one of eight, or a shade and strength of your own. *Transparency* goes from solid to clear, with the look it came with in the middle. Text stays readable at every step, whatever is behind. With Windows' transparency effects off the glass is solid, in the colour you picked.
- **Settings window:** Live sidebar (the default: each page shows its current state) or Home board (every tool as a live tile). A larger window shows more instead of stretching: the board's tiles open up into app volumes, every monitor, all the prayer times and the timer, and pages stand in two columns. It is live glass too, and so is the menu. With Windows' transparency effects off, they are solid.
- **Cards:** the battery card has five looks and the prayer card three, each picked on its own page.

<p align="center"><img src="docs/images/notices.png" alt="The on-screen notices in their five looks" width="100%"></p>

### Updates
- **One-click updates.** Every 3 days LiteTray asks GitHub whether a newer release is out. When there is one, a notification says so and the tray menu gets *Update to x.y.z*. Choose it and LiteTray downloads the new version, checks it against the release's SHA-256 checksum (and refuses it if they differ), replaces itself and restarts. The check can be turned off in Settings.
- **Test versions first** (off by default). With Settings → General → *Get test versions first* on, LiteTray also takes releases marked *pre-release* on GitHub. Publish a release as a pre-release to try it on your own PC; untick *pre-release* once it's good, and everyone else gets it on their next check.

## Integrations

For apps you may already use. Settings → **Integrations** lists them, shows which are installed on your PC, and turns each on with one switch. All are off on a new install.

| Integration | What LiteTray does with it |
|---|---|
| **SteelSeries Sonar** | The panel can pick which physical device Sonar plays to, and the master slider and mute control drive Sonar's own classic master volume and mute (Sonar ignores the Windows volume of its virtual devices). *Follow the headset* moves Sonar's output when the headset turns on or off. Which microphone Sonar uses is left alone, unless you turn on *Keep its devices in your order*. Turning it on adds a "Sonar" Sound Setup. |
| **Voicemeeter** | Picking a setup that outputs to Voicemeeter starts Voicemeeter in the background (minimised, About box closed). Turning it on adds a "Voicemeeter" Sound Setup. |
| **OBS Studio** | Each setup can switch OBS to a scene and make sure each audio source captures the right device, through OBS's built-in WebSocket server (rules in `settings.ini`, below). |
| **TranslucentTB** | Started again if it stops; the tray menu offers *Restart Explorer*, since TranslucentTB's helper can stay stuck inside Explorer after a crash. |
| **Apollo** | A switch in the panel (next to Keep Awake) starts and stops Apollo's game-streaming service with Apollo's own settings. Turning the integration on asks for admin once: Apollo then stops starting with Windows, and your account may start and stop it without another prompt. |
| **Wallpaper Engine** | When you pick a wallpaper, LiteTray photographs it on each monitor and sets the picture as the Windows wallpaper, so turning Wallpaper Engine off keeps the picture instead of a black desktop. |

## Screenshots

**On the taskbar:** batteries, the next prayer and the timer, at the far left

<img src="docs/images/taskbar.png" alt="LiteTray's readouts on the taskbar, in English and in Arabic" width="100%">

**Settings, maximized:** the Home board opens up

<img src="docs/images/settings_large.png" alt="The Home board in a maximized window: app volumes, batteries, prayer times, the timer, both monitors and more" width="100%">

These are LiteTray's real windows on a Windows test machine, filled with sample data.

## Resource use compared

LiteTray replaced three apps on the PC it was built for. Each was measured there while idle; LiteTray's numbers are from the settled v2.4.0 measurement on that same PC below.

| Replaced app | What it did | Built with | Processes | Memory | LiteTray (v2.4.0), same kind of memory | Less memory |
|---|---|---|---|---|---|---|
| EarTrumpet | Per-app volume | C# / WPF | 1 | 88 MB in use | 22.6 MB | **74%** |
| Twinkle Tray | Monitor brightness | Electron | 4-5 | 444 MB in use | 22.6 MB | **95%** |
| radd | Layout fix | WebView2 | 8 | 64 MB private | 4.9 MB | **92%** |
| **All three** | | | **13-14** | **at least 596 MB** | **22.6 MB, 1 resident process** | **96%** |

The total uses radd's private memory, since its memory in use wasn't measured and can only be larger.

**Owner's PC measurements** (16 cores, windows closed, with SteelSeries Sonar, Razer Viper V3 Pro, Arctis Nova 7, two DDC/CI monitors, prayer times, layout fix and TranslucentTB keeper active; v2.3.2 and v2.4.0 measured from outside with `examples/footprint.rs`):

| | v2.0.0 | v2.1.0 | v2.3.2 | **v2.4.0** |
|---|---|---|---|---|
| CPU while idle (of one core) | 0.62% | 0.11% | 0.0051% | **0.011%** (`6.5 ms/min`) |
| Private memory (commit) | 11.4 MB | 10.5-10.7 MB | 5.34 MB | **4.91 MB** |
| Private working set | — | — | 3.92 MB | **3.55 MB** |
| Memory in use (working set) | 41 MB | 41-52 MB | 27.39 MB (peak 29.1) | **22.56 MB** (peak 24.2) |
| Handles (GDI / USER) | 830-835 | 666-670 | 325 (17 / 24) | **302 (16 / 18)** |
| Threads | 20 | 14-18 | 8 | **11** (settled) |

**What v2.4.0 sped up (Release `opt-level=3` on the owner's PC, [details](docs/TESTING.md)):**

| Path | v2.3.2 | **v2.4.0** | Speedup |
|---|---|---|---|
| Settings glass `2560×1440` (0-pane / sidebar) | 6.45 ms / 13.70 ms | **0.62 ms / 3.31 ms** | **10.4x / 4.1x** (-14.1 MB clone, byte-identical) |
| Menu glass `600×1020` (5 panes) | 12.44 ms | **5.88 ms** | **2.1x** (byte-identical) |
| On-screen notices (`1.5×` DPI, all 5 styles) | 10.3–32.4 ms | **2.1–4.7 ms** | **4.7x–7.3x** (byte-identical) |
| App icon extraction on UI thread (5 apps) | 83.87 ms blocking | **0.00 ms** | Offloaded to on-demand COM STA worker + hover prewarm |
| Resident audio refresh (10 outputs, 7 sessions) | 14.11 ms | **1.97 ms** | **7.2x** lighter |
| Cached HID enumeration (28 interfaces) | 1.16 ms | **0.13 ms** | **9.2x** faster |

The windows run in a second process that lives only while a window is open and for 15 seconds after, so UI memory goes straight back to Windows. Memory in use counts Windows DLLs shared with other apps; private memory is LiteTray's own.

**Automated test-machine comparison (v2.3.0 vs two-process architecture, 27 December 2026, [details](docs/TESTING.md)):**

| | v2.3.0 | Two-process (`v2.3.1+`) |
|---|---|---|
| CPU while idle (of one core) | 0.038% | **0.0027%** |
| CPU with the Pomodoro running | 0.15% | **0.047%** |
| Private memory, idle / after windows used | 8.5 MB / 12.6 MB | **3.4 MB / 3.4 MB** |
| Memory in use after windows used | 39 MB | **16 MB** |

Sonar and Windows tell LiteTray when Sonar's output moves, so its notice comes at once and LiteTray no longer has to ask twice a second (after Sonar has announced four switches on your PC).

To measure it on your own PC, open Settings → General and press **Measure** beside *Measure what LiteTray uses*. It records LiteTray's CPU, memory, handles and threads once a minute for 10 minutes while you use the PC as usual, then opens `usage.txt` with the averages and whether anything kept growing.

LiteTray doesn't replace TranslucentTB (taskbar transparency) or SteelSeries Sonar; it works alongside them.

## Install

LiteTray is for **Windows 11** (x64).

- **Download:** get [`litetray.exe`](../../releases/latest/download/litetray.exe) from the [latest release](../../releases/latest), put it in a folder you can write to (for example `%LOCALAPPDATA%\Programs\LiteTray`, so one-click updates can replace it), and run it. Turn on *Start with Windows* from the tray icon's right-click menu.
- **Update:** when a new version is out, right-click the tray icon and choose *Update to x.y.z* (or press *Check now*, then *Update now*, in Settings → General). From a script, `litetray.exe --update-now` starts LiteTray and updates it at once; exit LiteTray first, since only one copy runs at a time.
- **Build from source:** install [Rust](https://rustup.rs), then:

  ```powershell
  cargo build --release
  ```

  The exe is `target\release\litetray.exe`. `cargo test --workspace` runs the tests for the pure logic in `crates/core`.

**Releases** are built by GitHub Actions, not on a developer's PC: pushing a tag such as `v1.2.0` builds `litetray.exe` on GitHub's Windows runner and attaches it, with a SHA-256 checksum, to the release of that name. Every push to `main` is also built and tested (`.github/workflows/`). To try a release before friends get it, tick *Set as a pre-release* when publishing it; only PCs with *Get test versions first* on take it until it's unticked.

On first run LiteTray opens Windows' taskbar settings so you can keep its icon visible, then its own settings window. After that, click the tray icon for the panel and right-click it for the menu.

## Settings

Everything is in `%APPDATA%\LiteTray\settings.ini`, written by the settings window. The OBS rules are changed only in the file:

```ini
[obs Sonar]                 ; when the "Sonar" setup is applied:
scene = Record
audio = Game => SteelSeries Sonar - Gaming ; Discord => SteelSeries Sonar - Chat
```

## If Windows warns about LiteTray

`litetray.exe` is unsigned and new, so SmartScreen may say "Windows protected your PC" and Microsoft Defender's cloud check can flag it as a false positive. What LiteTray does to look like what it is:

- No hidden helper programs: Start with Windows registers its sign-in task through Task Scheduler's own API (no `schtasks.exe`, no temporary files), and **Restart Explorer** goes through Restart Manager, the API installers use (no `taskkill`).
- Nothing starts with Windows, and nothing is downloaded, unless you turn it on or ask for an update. Updates are checked against the SHA-256 published with each release.
- Releases are built from this repository by GitHub Actions, never on a personal PC, and each one comes with the exe's SHA-256.

If Defender removes it anyway, report the false positive at [microsoft.com/wdsi/filesubmission](https://www.microsoft.com/en-us/wdsi/filesubmission) (choose "Incorrectly detected as malware"), then restore it from Windows Security → Protection history.

## Code signing policy

Release builds are not code-signed for now. If they are signed later, these rules apply:

- Releases are built only by GitHub Actions from this repository's public source (`.github/workflows/release.yml`); nothing built on a personal PC is signed.
- Committer and reviewer: [Anmo0](https://github.com/Anmo0). Approver: [Anmo0](https://github.com/Anmo0) approves every signing request.
- Every release has a SHA-256 checksum next to the exe; the built-in updater refuses a download that doesn't match it.

## If LiteTray stops

If LiteTray closes by itself, it writes what happened to `%APPDATA%\LiteTray\crash.txt`: the time, the version, and where in the code it stopped. Nothing is sent anywhere. Attach that file to an [issue](../../issues) so it can be fixed. The file keeps only the newest entries and stays under 32 KB.

## Privacy

LiteTray has no account, no telemetry and no ads. It goes online for three things only:

- **Updates:** every 3 days it asks GitHub (`api.github.com`) for the latest release, and downloads it from GitHub when you choose to update. You can turn the check off in Settings → General → *Check automatically*.
- **Finding a city for prayer times:** when you press *Search*, the name you typed goes to `open-meteo.com`. Cities in the list, and the prayer times themselves, need no internet.
- **The icon of a website you made a button for:** it is asked of that website itself, or of the address its own page gives for the icon, and then kept. No other service learns which sites you have buttons for.

None of them says anything about you or your PC beyond what any web request carries. Otherwise it only talks to programs on your own PC that you turn on as integrations: SteelSeries GG/Sonar's local API and OBS's local WebSocket server. Its settings stay in `%APPDATA%\LiteTray`.

## Uninstall

1. Right-click the tray icon, untick *Start with Windows*, then choose *Exit*.
2. Delete `litetray.exe` and the folder `%APPDATA%\LiteTray` (settings, saved app pins, kept wallpaper pictures, `batteries.ini` and any `crash.txt` or `usage.txt`).

If the wallpaper keeper set your wallpaper, pick another one in Windows Settings first, since the pictures live in that folder. If you turned on the Apollo integration, Apollo no longer starts with Windows: set *ApolloService* back to Automatic in Windows' Services if you want that again. LiteTray installs nothing else.

## How it's built

- `crates/core`: pure logic (setup switching plans, settings, brightness math, battery protocols, layout conversion, mixer rows, update checks), tested on its own.
- `crates/app`: the Windows side, using windows-rs (Core Audio, DDC/CI, HID, WinHTTP, Windows.Graphics.Capture) and a [Slint](https://slint.dev) UI with the software renderer.
- `docs/`: the design notes, decisions (ADRs) and test results from the owner's PC.

LiteTray isn't affiliated with SteelSeries, Razer, OBS, VB-Audio, TranslucentTB or Wallpaper Engine; it only talks to what they expose on your own PC.

## License and credits

LiteTray's code is under the [MIT license](LICENSE). [THIRD_PARTY.md](THIRD_PARTY.md) has the full notices for what it adapts or includes.

<a href="https://slint.dev"><picture><source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-dark.svg"><img src="https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-light.svg" alt="Made with Slint" height="72"></picture></a>

- **Glass:** the light on its edges is adapted from [rust-glass](https://github.com/MasterKPG/rust-glass) by Mohammad Amara (MIT).
- **Arabic countdown font:** cut down from [IBM Plex Sans Arabic](https://github.com/IBM/plex) and renamed "LiteTray Arabic" (SIL Open Font License 1.1).
- **Saudi cities, towns and villages:** [GeoNames](https://www.geonames.org) ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), shortened to names, places and sizes.
- **City search elsewhere:** [Open-Meteo](https://open-meteo.com) ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).
- **Battery protocols:** the facts, not the code, come from [Solaar](https://github.com/pwr-Solaar/Solaar), [OpenRazer](https://github.com/openrazer/openrazer) and [HeadsetControl](https://github.com/Sapd/HeadsetControl).

---

## بالعربي

**لايت تراي** تطبيق صغير في شريط المهام لـ Windows 11، يغني عن كم برنامج مع بعض، ويشتغل مع Windows العادي بدون أي برنامج ثاني.

**[حمّل آخر نسخة](../../releases/latest)**، حط `litetray.exe` في مجلد تقدر تكتب فيه، وشغّله. ما يحتاج تثبيت.

- **عربي بالكامل:** من الإعدادات > General > **Language · اللغة** اختر العربية، ويتحوّل كل شي على طول بدون إعادة تشغيل: الإعدادات واللوحة وقائمة الأيقونة والإشعارات، والنوافذ تنقرأ من اليمين. وأي وقت ترجع للإنجليزي من نفس المكان.
- **كل شي من أيقونة وحدة:** اضغط على الأيقونة جنب الساعة وتطلع لك لوحة فيها الصوت وصوت كل برنامج (الشغّال الحين أول) والسطوع والبطاريات وإبقاء الجهاز صاحي. وتضغط على اسم القسم تنفتح صفحته في الإعدادات.
- **الصوت بزر واحد:** `Ctrl+Alt+S` يبدّل بين السماعة والسبيكر وغيرها. من أول تشغيل يجهّز لك إعداد لكل مخرج صوت حقيقي عندك (لين أربعة).
- **الصوت يتبع السماعة (اختياري):** تشغّل السماعة ويتحول الصوت لها، وتطفيها ويرجع. ياخذ ثانيتين إلى ثلاث مع سماعات SteelSeries وHyperX وCorsair وRazer اللاسلكية، وأطول شوي مع البلوتوث وLogitech. مع السونار ينقل مخرج السونار نفسه. تفعّله من الإعدادات > Sound > **Follow the headset**. ولو تستخدم ميزة "Backup device switch" في SteelSeries GG، شغّل وحدة منهم بس.
- **كتم صوت النظام بالكامل (اختصار + ضغطة مباشرة):** اضغط على أيقونة السماعة أو نسبة الصوت (`100%`) في القائمة الرئيسية أو الإعدادات لكتم صوت ويندوز أو إعادته فورًا (وسحب المنزلق فوق `0%` يلغي الكتم تلقائيًا). ومن الإعدادات > الصوت > **صوت النظام** تقدر تحدد اختصارًا عامًا يعمل حتى داخل الألعاب (مثل `Ctrl+Alt+V` أو `F14`)، ومع Sonar يكتم الصوت العام في Sonar مباشرة.
- **كتم المايك بزر (اختياري):** `Ctrl+Alt+M` يكتم المايك ويرجعه، حتى وأنت داخل اللعبة، وأيقونة البرنامج تصير مايك أحمر وهو مكتوم. تفعّله من الإعدادات > Sound.
- **صوت كل برنامج لحاله:** سلايدر لكل برنامج مع أيقونته الواضحة (اضغط على أيقونة أي تطبيق لكتمه مباشرة). وDiscord له سلايدرين: واحد للكول وواحد لأصوات التطبيق (الميوت والدفن).
- **سطوع الشاشات:** عن طريق DDC/CI، مع معايرة لكل شاشة، وربط الشاشات مع بعض، و`Ctrl+Alt+Up/Down`.
- **البطاريات على شريط المهام:** بطارية الماوس والسماعة في أقصى اليسار، وتضغط عليها تطلع لك بطاقة بالتفاصيل بخمسة أشكال تختار منها. ويجيك تنبيه لما تنزل البطارية تحت 10٪، والنسبة تغيّرها من الإعدادات.
- **أوقات الصلاة:** الصلاة الجاية والوقت الباقي على شريط المهام، وبعد الأذان عدّاد للإقامة. ولما يدخل الوقت يطلع لك إشعار لطيف 3 ثواني: «حان الآن وقت صلاة العصر»، وتوقفه من الإعدادات > Prayer times. على تقويم أم القرى وبدون إنترنت، والبطاقة لها ثلاثة أشكال.
- **مؤقت بومودورو:** 25 دقيقة تركيز و5 راحة، والعدّاد بالثواني على شريط المهام. لما تخلص الجولة يطلع لك إشعار فيه أزرار: تاخذ الاستراحة أو تزيد 5 دقايق. ضغطة تبدأ وتوقف مؤقتًا، وكلك يمين ينهيه، وضغطة مطوّلة تفتح لك التحكم كامل. تشغّله من الإعدادات > Pomodoro.
- **خصّصه على كيفك:** من الإعدادات > **تخصيص** تختار وش يظهر وش يختفي وترتيبه: أقسام القائمة (مثلًا تخفي إبقاء مستيقظًا)، والعدادات على شريط المهام، وصفحات الإعدادات، وقائمة الزر الأيمن. وتختار أي رسائل تطلع لك وكم ثانية تبقى وفي أي مكان من الشاشة. الإخفاء ما يوقف الميزة، وفيه زر يرجّع كل شي مثل ما كان.
- **الشكل على ذوقك:** خمسة أشكال للإشعارات منها الزجاجي، وشكلين لنافذة الإعدادات، والزجاج حي: اللي ورا النافذة يبان من خلالها ويتغيّر معها أول بأول. وتختار لون الزجاج ودرجة شفافيته من الإعدادات > تخصيص > **الزجاج والنافذة**.
- **تصحيح لغة الكتابة:** كتبت عربي والكيبورد إنجليزي؟ حدد النص واضغط `Ctrl+K` ويتحوّل.
- **جهاز ما يعرفه البرنامج؟** من الإعدادات > Batteries اضغط **Copy prompt** وانسخ البرومت للذكاء الاصطناعي اللي يشتغل على جهازك (Codex أو Claude Code أو Antigravity). يدوّر طريقة قراءة بطارية جهازك ويكتب ملف `batteries.ini`، والبرنامج يقرأه أول ما تفتح لوحة البطاريات.
- **التحديث بضغطة زر:** كل 3 أيام يشيّك على GitHub، وإذا فيه نسخة جديدة تختار "Update" من القائمة. يتأكد من بصمة الملف قبل ما يركّبه.

**التكاملات (اختيارية):** من الإعدادات تقدر تفعّل Sonar وVoicemeeter وOBS وTranslucentTB وWallpaper Engine وApollo بزر، والبرنامج يوريك أيها مثبت عندك.

**الخصوصية:** ما فيه حساب ولا تتبّع. يتصل بالإنترنت لشيئين بس: يشيّك على التحديثات في GitHub، ويبحث عن مدينتك في `open-meteo.com` إذا ضغطت بحث، وما يرسل إلا الاسم اللي كتبته.

كل هذا وهو ياخذ **تقريبًا 22.6 ميقا رام مستخدمة (4.9 ميقا محجوزة / 3.6 ميقا خاصة فيه) و0.01٪ فقط من نواة معالج وحدة في الخمول**، حسب قياس مباشر على الجهاز بنسخة `v2.4.0`. يعني ذاكرة أقل بـ **96٪** من البرامج الثلاثة اللي استبدلها مع بعض (596+ ميقا)، وأخف بمرتين من نسخة `2.1.0` مع تسريع رسم الزجاج والإشعارات حتى **10×**.

<p align="center"><img src="docs/promo/comparison.png" alt="مقارنة استهلاك الذاكرة بين LiteTray والبرامج اللي استبدلها" width="100%"></p>

الرخصة: MIT. وحقوق الأشياء اللي استخدمها البرنامج مذكورة تحت [License and credits](#license-and-credits).
