<p align="center"><img src="docs/promo/banner.png" alt="LiteTray: one tiny Windows 11 tray app for sound setups, app volume, monitor brightness and device batteries" width="100%"></p>

# LiteTray

**One small tray app for Windows 11 that replaces a handful of others.** It switches your sound setup with one hotkey, gives every app its own volume slider (SteelSeries Sonar included), dims your monitors over DDC/CI, shows your mouse and headset batteries right on the taskbar, and fixes text typed in the wrong keyboard layout.

It's written in Rust with native Windows APIs and stays out of the way: **about 3 MB of memory and ~0% CPU at idle.**

[العربية ↓](#بالعربي)

<p align="center"><img src="docs/promo/replaces.png" alt="LiteTray features" width="100%"></p>

## Features

### Sound
- **Sound Setups.** A setup is a default output, a communications output and the per-app output pins. `Ctrl+Alt+S` (or F13-F24) cycles through your setups in order, with a small on-screen notice. Settings can create a setup from whatever is active now.
- **Pin Release.** Switching to a setup like Voicemeeter can save every per-app output pin to disk and clear them so all apps follow the default. Switching back restores them exactly.
- **Per-app volume.** One slider per app, gathered from *every* output, not just the default. This matters with SteelSeries Sonar, where each app plays on its own Sonar channel. Discord gets two sliders: **Discord call** (the people you talk to) and **Discord sounds** (mute, deafen and notification sounds).
- **Sonar aware.** With Sonar as the output, the master slider drives Sonar's own master volume (Sonar ignores the Windows volume of its virtual devices). The flyout can pick which physical device Sonar plays to; the microphone is never touched.
- **Voicemeeter.** Picking a setup that outputs to Voicemeeter starts Voicemeeter in the background (minimised, About box closed).
- **OBS.** Each setup can switch OBS to a scene and make sure each audio source captures the right device, through OBS's built-in WebSocket server.

### Monitors
- **Brightness over DDC/CI** for each external monitor, with per-monitor min/max calibration, an optional link that moves all monitors together, and `Ctrl+Alt+Up/Down` for ±10%.
- **Keep Awake** toggle (a dot appears on the tray icon while it's on).

### Batteries
- **On the taskbar,** at the far left next to Start, on every taskbar: a small mouse and headset readout. Click it for a card with the details. A Windows notification fires below 15%.
- Supported now: Razer Viper V3 Pro, SteelSeries Arctis Nova 7, and a "GAMING DONGLE" headset (shown as connected). These are read straight over HID, since Windows exposes no battery level for them. More devices need their protocol added in `crates/app/src/batteries.rs`.

### Typing
- **Layout fix.** Typed Arabic with the English layout on, or the reverse? Select it and press `Ctrl+K`: the text is converted to the other layout and the window switches to that layout. `Ctrl+Alt+A` / `Ctrl+Alt+E` force Arabic / English, and `Ctrl+Shift+Z` undoes it. Your clipboard is restored afterwards, terminals are left alone, and the hotkeys are released while a full-screen game is in front.

### Desktop
- **TranslucentTB keeper.** If TranslucentTB stops, LiteTray starts it again and offers *Restart Explorer* in its tray menu, since TranslucentTB's helper can stay stuck inside Explorer after a crash.
- **Wallpaper keeper.** When you pick a wallpaper in Wallpaper Engine, LiteTray photographs it on each monitor and sets the picture as the Windows wallpaper. Turn Wallpaper Engine off and the desktop keeps the picture instead of going black.

## Screenshots

| Flyout | Battery card |
|---|---|
| <img src="docs/images/flyout.png" width="300" alt="LiteTray flyout with sound setups, Sonar output, volume, brightness and batteries"> | <img src="docs/images/battery_card.png" width="300" alt="Battery card opened from the taskbar"> |

**Batteries on the taskbar** (the readout sits left of Start; click it for the card)

<img src="docs/images/taskbar.png" alt="Battery readout at the left of the taskbar with the battery card open" width="100%">

The flyout, card and settings shots are LiteTray's real windows filled with sample data (`crates/app/examples/demo_shots.rs`); the taskbar around the readout is drawn to keep personal desktops out of the pictures.

## Resource use compared

LiteTray replaced three apps on the PC it was built for. Each was measured idle on that PC, and LiteTray is shown on the same measure, both right after it starts and after its panel has been opened (Windows keeps the panel's memory around).

| Replaced app | What it did | Built with | Processes | Memory | LiteTray, same measure | Less memory |
|---|---|---|---|---|---|---|
| EarTrumpet | Per-app volume | C# / WPF | 1 | 88 MB working set | 24-44 MB | **50-73%** |
| Twinkle Tray | Monitor brightness | Electron | 4-5 | 444 MB working set | 24-44 MB | **90-95%** |
| radd | Layout fix | WebView2 | 8 | 64 MB private (Task Manager) | 3.2-9.9 MB | **85-95%** |
| **All three** | | | **13-14** | **at least 596 MB** working set | **24-44 MB, 1 process** | **93-96%** |

CPU at idle is about 0% for all of them, LiteTray included (0.01% over a 30 s sample). The total for all three uses radd's private memory as its working set, which can only be larger, so the real saving is a little bigger.

LiteTray doesn't replace TranslucentTB (taskbar transparency) or SteelSeries Sonar; it works alongside them.

## Code signing policy

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org) (applied for; until it is granted, release builds are unsigned).

- Releases are built only by GitHub Actions from this repository's public source (`.github/workflows/release.yml`); nothing built on a personal PC is signed.
- Committer and reviewer: [Anmo0](https://github.com/Anmo0). Approver: [Anmo0](https://github.com/Anmo0) approves every signing request.
- Every release has a SHA-256 checksum next to the exe.

## Privacy

LiteTray doesn't collect, send or share any data. It makes no network connections except to programs on your own PC that you use with it: SteelSeries GG/Sonar's local API and OBS's local WebSocket server (both on `127.0.0.1`). Its settings stay in `%APPDATA%\LiteTray`.

## Uninstall

1. Right-click the tray icon, untick *Start with Windows*, then choose *Exit*.
2. Delete `litetray.exe` and the folder `%APPDATA%\LiteTray` (settings, saved app pins and kept wallpaper pictures).

If the wallpaper keeper set your wallpaper, pick another one in Windows Settings first, since the pictures live in that folder. LiteTray installs nothing else.

## License

[MIT](LICENSE)

**Settings**

<img src="docs/images/settings.png" width="520" alt="LiteTray settings window">

## Install

LiteTray is for **Windows 11** (x64).

- **Download:** grab `litetray.exe` from the [latest release](../../releases/latest), put it anywhere (for example `%LOCALAPPDATA%\Programs\LiteTray`), and run it. Turn on *Start with Windows* from the tray icon's right-click menu.
- **Build from source:** install [Rust](https://rustup.rs), then:

  ```powershell
  cargo build --release
  ```

  The exe is `target\release\litetray.exe`. `cargo test --workspace` runs the tests for the pure logic in `crates/core`.

**Releases** are built by GitHub Actions, not on a developer's PC: pushing a tag such as `v1.1.0` builds `litetray.exe` on GitHub's Windows runner and attaches it, with a SHA-256 checksum, to the release of that name. Every push to `main` is also built and tested (`.github/workflows/`).

On first run LiteTray opens Windows' taskbar settings so you can keep its icon visible, then its own settings window.

## Settings

Everything is in `%APPDATA%\LiteTray\settings.ini`, written by the settings window. A few options exist only in the file:

```ini
[general]
keep_translucenttb = true   ; restart TranslucentTB when it stops
keep_wallpaper = true       ; keep Wallpaper Engine's picture as the Windows wallpaper

[obs Sonar]                 ; when the "Sonar" setup is applied:
scene = Record
audio = Game => SteelSeries Sonar - Gaming ; Discord => SteelSeries Sonar - Chat
```

## How it's built

- `crates/core`: pure logic (setup switching plans, settings, brightness math, battery protocols, layout conversion, mixer rows), tested on its own.
- `crates/app`: the Windows side, using windows-rs (Core Audio, DDC/CI, HID, WinHTTP, Windows.Graphics.Capture) and a Slint UI with the software renderer.
- `docs/`: the design notes, decisions (ADRs) and test results from the owner's PC.

LiteTray isn't affiliated with SteelSeries, Razer, OBS, VB-Audio, TranslucentTB or Wallpaper Engine; it only talks to what they expose on your own PC.

---

## بالعربي

**لايت تراي** تطبيق صغير في شريط المهام لـ Windows 11، يغني عن كم برنامج مع بعض:

- **إعدادات الصوت:** تبدّل بين Sonar وVoicemeeter (أو أي إعداد تسويه) بزر واحد `Ctrl+Alt+S`.
- **صوت كل برنامج لحاله:** سلايدر لكل برنامج، يشتغل مع Sonar. وDiscord له سلايدرين: واحد للكول وواحد لأصوات التطبيق (الميوت والدفن).
- **مخرج Sonar:** تختار السماعة اللي يطلع منها صوت Sonar من نفس النافذة.
- **سطوع الشاشات:** عن طريق DDC/CI، مع معايرة لكل شاشة، وربط الشاشتين مع بعض، و`Ctrl+Alt+أعلى/أسفل`.
- **البطاريات على شريط المهام:** بطارية الماوس والسماعة جنب زر ابدأ، وتضغط عليها تطلع لك التفاصيل.
- **تصحيح لغة الكتابة:** كتبت عربي والكيبورد إنجليزي؟ حدد النص واضغط `Ctrl+K` ويتحوّل.
- **OBS وVoicemeeter:** OBS يغيّر المشهد مع إعداد الصوت، وVoicemeeter يشتغل لحاله لما تختاره.
- **TranslucentTB وWallpaper Engine:** يرجّع TranslucentTB لو انقفل، ويخلي صورة Wallpaper Engine خلفية ثابتة لما تطفيه.

كل هذا وهو ياخذ **تقريباً ٣ ميقا رام وصفر معالج** وهو شغال بالخلفية، يعني ذاكرة أقل بـ **٩٣-٩٦٪** من البرامج الثلاثة اللي استبدلها مع بعض (جدول المقارنة فوق).

<p align="center"><img src="docs/promo/comparison.png" alt="مقارنة استهلاك الذاكرة بين LiteTray والبرامج اللي استبدلها" width="100%"></p>

الرخصة: MIT.
