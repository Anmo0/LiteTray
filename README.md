<p align="center"><img src="docs/promo/banner.png" alt="LiteTray: one tiny Windows 11 tray app for sound setups, app volume, monitor brightness and device batteries" width="100%"></p>

# LiteTray

**One small tray app for Windows 11 that replaces a handful of others.** It switches your sound output with one hotkey, gives every app its own volume slider, dims your monitors over DDC/CI, shows your mouse and headset batteries right on the taskbar, and fixes text typed in the wrong keyboard layout. It updates itself with one click.

It's written in Rust with native Windows APIs and stays out of the way: **about 40 MB of memory (20 MB of it its own) and about 0.2% of one CPU core once it has settled**, measured over 10 minutes on the owner's PC.

[العربية ↓](#بالعربي)

<p align="center"><img src="docs/promo/replaces.png" alt="LiteTray features" width="100%"></p>

## Features

Everything here works with plain Windows: no other app needed.

### Sound
- **Sound Setups.** A setup is where the sound goes: a default output and a communications output (plus the per-app output pins). `Ctrl+Alt+S` (or F13-F24) cycles through your setups in order, with a small on-screen notice. On first run LiteTray makes one setup per output, so the hotkey switches between your speakers and headphones straight away; Settings can add a setup from whatever is active now. Settings → Sound lists the setups first, each on one line with its name and output; a separate calls output and Pin Release are under **More options for each setup**, which stays on by itself when a setup uses them.
- **Pin Release** (under *More options for each setup*). A setup can save every per-app output pin to disk and clear them so all apps follow the default. Switching back restores them exactly.
- **Microphone mute hotkey** (off until you turn it on in Settings > Sound). `Ctrl+Alt+M` mutes and unmutes the default microphones, the communications one Discord and Teams use included, and works inside full-screen games. While the mic is muted the tray icon turns into a red crossed-out microphone, so it's never left muted by mistake. The tray menu has the same switch.
- **Switch the sound when a headset turns on** (optional: Settings → Sound → *Headset*, off until you turn it on). Pick a headset from the devices with a battery, a setup for when it turns on and one for when it turns off. Turn the headset on and the sound moves to it within about 2 seconds; turn it off or let the battery run out and it moves back within about 3 seconds. It works for headsets whose dongle stays plugged in, like the Arctis Nova 7, because it goes by the headset answering, not by the dongle: LiteTray asks the headset every 2 seconds with one small request. Starting LiteTray never switches by itself.
  - **With SteelSeries Sonar** (the Sonar integration on, and Sonar lists the headset): LiteTray moves Sonar's output instead, since Windows plays to Sonar and Sonar picks the real device. On: Sonar goes to the headset. Off: Sonar goes back to where it played before, or to your speakers or monitor, never to another headset or dongle that isn't worn, and outputs that play in another room (like Steam's streaming speakers) come last. No setups are needed then, so Settings hides the two setup pickers.
  - **Using SteelSeries GG already?** Its own *Backup device switch* (GG → Settings → Sonar) does the same for SteelSeries headsets: put the headset first and your monitor or speakers next in its priority list and turn on the switch for when the wireless headset turns off. Use one of the two, not both.
- **Per-app volume** with each app's icon. One slider per app, gathered from *every* output, not just the default. Discord gets two sliders: **Discord call** (the people you talk to) and **Discord sounds** (mute, deafen and notification sounds).

### Monitors
- **Brightness over DDC/CI** for each external monitor, with per-monitor min/max calibration, an optional link that moves all monitors together, and `Ctrl+Alt+Up/Down` for ±10%.
- **Keep Awake** toggle (a dot appears on the tray icon while it's on).

### Batteries
- **On the taskbar,** at the far left next to Start, on every taskbar: a small mouse and headset readout. Click it for a card with the details. Levels are read when a cable is plugged in and when the card or flyout opens, so charging shows almost at once; between those, every 15 seconds while a device charges or a level moves, and every 2 minutes once everything has held still for a minute. Below 10% a Windows notification (or an on-screen notice, see *Looks*) asks you to charge that device ("Charge your mouse"), with the device's own icon; pick your own level (5 to 50%) in Settings → **Batteries**. It comes once, then again only after the device has charged past that level by 5 points. Only devices that are connected show up.
- **Bluetooth devices:** any connected Bluetooth headset, earbuds, mouse or keyboard that reports its battery to Windows (the level shown in Settings → Bluetooth & devices) shows up on its own, with no setup. Windows gives no charging state for these.
- **Wireless dongles, read straight over HID** (Windows has no battery level for them), with no vendor app needed:
  - **Logitech:** mice, keyboards and G headsets on Unifying, Bolt and Lightspeed receivers (up to six devices each) or on a cable, over HID++ 2.0, the protocol G HUB and Logi Options+ use. Name and type come from the device.
  - **Razer:** every mouse, keyboard and dongle that uses Razer's 90-byte report protocol (Viper, DeathAdder, Basilisk, Naga, BlackWidow and others).
  - **SteelSeries:** Arctis 1, 7, 7+, 7P, 7X, 9, Pro, Nova 3P, Nova 5, Nova 7 (all versions) and Nova Pro Wireless.
  - **HyperX:** Cloud II Wireless and Cloud Alpha Wireless. **Corsair:** Void, HS70, HS75 and HS80 wireless.
  - Only read requests are sent. The protocol facts come from Solaar (Logitech), OpenRazer (Razer) and HeadsetControl (headsets); the code is LiteTray's own. Only the Viper V3 Pro and Arctis Nova 7 are tested on hardware so far: if your device reads wrong, open an issue.
  - A headset whose dongle sends no battery level (such as "GAMING DONGLE", USB 0124:0C21) isn't in the battery list; it stays a sound output.
- **A device LiteTray doesn't know yet:** Settings → Batteries → **Let your AI add a device** copies a ready prompt with this PC's device list. Paste it into an AI that can work on your PC (Codex, Claude Code, Antigravity and the like). It finds the device's battery protocol and writes `%APPDATA%\LiteTray\batteries.ini`, a short file that says which request to send and where the level is in the reply. LiteTray reads it when the battery flyout opens, and the Batteries page shows any line it couldn't read. The prompt tells the AI to send read requests only.
- Every detected device shows on the taskbar; hide one in Settings → **Batteries**. Settings lists only the devices this PC has.

### Prayer times
- **Next prayer on the taskbar,** beside the batteries, with a minaret: `العصر 1س 05د` until the adhan, then `الإقامة 12د` in green until the iqama. Click it for the prayer card: deep green and gold with an eight-pointed-star frieze, the Umm al-Qura Hijri date, a countdown to the adhan (then the time since it) and to the iqama, and today's times (the Sunrise row shows when the sunrise time ends, 15 minutes after sunrise, in the iqama column).
- **Arabic by default,** laid out right to left in an elegant Naskh face (Amiri where installed, else Sakkal Majalla, which ships with Windows). English is one switch away in Settings.
- Umm al-Qura method (Fajr at 18.5°, Isha 90 minutes after Maghrib, 120 in Ramadan), computed on the PC with no internet. Within a minute of the published Umm al-Qura times for Riyadh and Jazan. The Hijri date (and so Ramadan) comes only from Windows' own Umm al-Qura calendar.
- The countdown is drawn larger and semibold than the battery text so it reads at a glance; Settings → General → *Countdown size* picks Normal, Large (default) or Larger. Arabic countdowns use IBM Plex Sans Arabic, which comes inside LiteTray, with digits of equal width, so the text stands still while it counts down. On a light taskbar everything is drawn dark.
- Pick the city and language in Settings → **Prayer times** (Riyadh by default): 125 main cities in the list, and a search that finds every one of the 4,553 Saudi towns and villages in GeoNames offline, in Arabic or English, plus any city in the world online (only the typed name goes to open-meteo.com; those cities use the PC's time zone). Iqama waits default to Fajr 25, Dhuhr 20, Asr 20, Maghrib 10 and Isha 20 minutes; change them with `iqama = 25,20,20,10,20` in `settings.ini`.

### Pomodoro
- **A focus timer on the taskbar** (off by default; turn it on in Settings → **Pomodoro**). Click it to start a 25-minute focus, click again to pause or resume, right-click it to stop. When the focus ends a 5-minute break starts on its own; when the break ends the timer waits for your next click.
- **You see when it ends.** A notice on the screen says what ended and what comes next, with buttons: take the break or go on for 5 more minutes, and start the next focus after a break. It stays until you press one, close it, or have been at the PC for 20 seconds, so it waits for you if you stepped away. It never takes the focus from what you're typing in. An optional sound comes with it (off by default).
- **You see how it went.** Red counts a focus, green a break, a pause sign in the same colour is a pause. A focus that ran to its end leaves a green check mark and "Finished"; one you stopped says "Stopped", and never counts as finished.
- **Hold it down for the controls** (a long press, half a second): pause, skip, restart, stop, 5 minutes more or less for what is running, the focus and break lengths, and the way to all its settings. They work with the keyboard too (Tab, Enter, `+`, `-`, Esc). The tray icon's menu opens them as well.
- Once it runs, the counter shows the time left to the second. It wakes for that only while it runs: not while it waits or is paused, and once a minute behind a full-screen app on your only screen.

### Typing
- **Layout fix** (on by default when an Arabic keyboard layout is installed). Typed Arabic with the English layout on, or the reverse? Select it and press `Ctrl+K`: the text is converted to the other layout and the window switches to that layout. `Ctrl+Alt+A` / `Ctrl+Alt+E` force Arabic / English, and `Ctrl+Shift+Z` undoes it. Your clipboard is restored afterwards, terminals are left alone, and the hotkeys are released while a full-screen game is in front.

### Updates
- **Looks.** Settings → General picks how messages and the Settings window look; the cards are picked on their own pages.
  - **On-screen notices:** Classic (the dark pill), Clear glass, Colour glass (fills up to the brightness or battery level, in a colour for what happened), Ring, or Capsule. The glass shows the screen behind the notice and bends it at the edges, light over a bright screen and dark over a dark one. It is painted from one small picture of the screen, taken when the notice opens, so nothing runs while it stays. *Use this style for every message* shows the battery and update messages this way too (the Pomodoro's always are), instead of Windows notifications.
  - **Settings window:** Live sidebar (each page shows its current state) or Home board (every tool as a live tile). Where there is room, looks are picked from pictures. A larger window shows more instead of stretching: the board's tiles open up into app volumes, every monitor, all the prayer times and the timer, and pages stand in two columns. It is glass too: you see what lies behind the window, and it follows when you move it. It looks again when the windows behind it change, and stops when you close it.
- **One-click updates.** Every 3 days LiteTray asks GitHub whether a newer release is out. When there is one, Windows shows a notification and the tray menu gets *Update to x.y.z*. LiteTray downloads it, checks it against the release's SHA-256 checksum (and refuses it if they differ), replaces itself and restarts. The check can be turned off in Settings.
- **Test versions first** (off by default). With Settings → General → *Get test versions first* on, LiteTray also takes releases marked *pre-release* on GitHub. Publish a release as a pre-release to try it on your own PC; untick *pre-release* once it's good, and everyone else gets it on their next check.

## Integrations

For apps you may already use. Settings → **Integrations** lists them, shows which are installed on your PC, and turns each on with one switch. All are off on a new install.

| Integration | What LiteTray does with it |
|---|---|
| **SteelSeries Sonar** | The panel can pick which physical device Sonar plays to, and the master slider drives Sonar's own master volume (Sonar ignores the Windows volume of its virtual devices). The headset switch moves Sonar's output when the headset turns on or off. The microphone is never touched. Turning it on adds a "Sonar" Sound Setup. |
| **Voicemeeter** | Picking a setup that outputs to Voicemeeter starts Voicemeeter in the background (minimised, About box closed). Turning it on adds a "Voicemeeter" Sound Setup. |
| **OBS Studio** | Each setup can switch OBS to a scene and make sure each audio source captures the right device, through OBS's built-in WebSocket server (rules in `settings.ini`, below). |
| **TranslucentTB** | Started again if it stops; the tray menu offers *Restart Explorer*, since TranslucentTB's helper can stay stuck inside Explorer after a crash. |
| **Apollo** | A switch in the panel (next to Keep Awake) starts and stops Apollo's game-streaming service with Apollo's own settings. Turning the integration on asks for admin once: Apollo then stops starting with Windows, and your account may start and stop it without another prompt. |
| **Wallpaper Engine** | When you pick a wallpaper, LiteTray photographs it on each monitor and sets the picture as the Windows wallpaper, so turning Wallpaper Engine off keeps the picture instead of a black desktop. |

## Screenshots

| Panel | Battery card |
|---|---|
| <img src="docs/images/flyout.png" width="300" alt="LiteTray panel with sound setups, Sonar output, volume with app icons, brightness and batteries"> | <img src="docs/images/battery_card.png" width="300" alt="Battery card opened from the taskbar"> |

**Batteries on the taskbar** (the readout sits left of Start; click it for the card)

<img src="docs/images/taskbar.png" alt="Battery readout at the left of the taskbar with the battery card open" width="100%">

**Settings** with the Integrations section

<img src="docs/images/settings.png" width="520" alt="LiteTray settings window with sound setups and integrations">

The panel, card and settings shots are LiteTray's real windows filled with sample data (`crates/app/examples/demo_shots.rs`); the taskbar around the readout is drawn to keep personal desktops out of the pictures.

## Resource use compared

LiteTray replaced three apps on the PC it was built for. Each was measured idle on that PC, and LiteTray is shown on the same measure, both right after it starts and after its panel has been opened (Windows keeps the panel's memory around).

| Replaced app | What it did | Built with | Processes | Memory | LiteTray, same measure | Less memory |
|---|---|---|---|---|---|---|
| EarTrumpet | Per-app volume | C# / WPF | 1 | 88 MB working set | 24-44 MB | **50-73%** |
| Twinkle Tray | Monitor brightness | Electron | 4-5 | 444 MB working set | 24-44 MB | **90-95%** |
| radd | Layout fix | WebView2 | 8 | 64 MB private (Task Manager) | 3.2-9.9 MB | **85-95%** |
| **All three** | | | **13-14** | **at least 596 MB** working set | **24-44 MB, 1 process** | **93-96%** |

CPU at idle is about 0% for all of them. The total for all three uses radd's private memory as its working set, which can only be larger, so the real saving is a little bigger.

**Latest measurement** (v1.5.2, owner's PC with 16 cores, 13 December 2026, 10 minutes of normal use, with Settings → General → *Measure how much LiteTray uses*):

| | First 4 minutes | Minutes 5-10 |
|---|---|---|
| CPU (of one core) | 8-11% | 0.2-0.3% |
| Memory in use | 49-58 MB | 40-50 MB, settling at 40 MB |
| Private memory | 17-20 MB | 20 MB, flat |
| Handles / threads | 706-773 / 21-25 | 725-740 / 17-23 |

Average CPU over the 10 minutes was 3.8% of one core (0.24% of the whole PC). Nothing kept growing: from first to last sample handles went down by 8 and GDI and USER objects moved by 1-2. The extra CPU in the first minutes after start is the one thing left to trim.

To measure it on your own PC, open Settings → General → *Measure how much LiteTray uses*. It records LiteTray's CPU, memory, handles and threads once a minute for 10 minutes while you use the PC as usual, then opens `usage.txt` with the averages and whether anything kept growing.

LiteTray doesn't replace TranslucentTB (taskbar transparency) or SteelSeries Sonar; it works alongside them.

## Install

LiteTray is for **Windows 11** (x64).

- **Download:** grab `litetray.exe` from the [latest release](../../releases/latest), put it in a folder you can write to (for example `%LOCALAPPDATA%\Programs\LiteTray`, so one-click updates can replace it), and run it. Turn on *Start with Windows* from the tray icon's right-click menu.
- **Update:** when a new version is out, right-click the tray icon and choose *Update to x.y.z* (or Settings → Updates → *Check now*). Running `litetray.exe --update-now` does the same from a script.
- **Build from source:** install [Rust](https://rustup.rs), then:

  ```powershell
  cargo build --release
  ```

  The exe is `target\release\litetray.exe`. `cargo test --workspace` runs the tests for the pure logic in `crates/core`.

**Releases** are built by GitHub Actions, not on a developer's PC: pushing a tag such as `v1.2.0` builds `litetray.exe` on GitHub's Windows runner and attaches it, with a SHA-256 checksum, to the release of that name. Every push to `main` is also built and tested (`.github/workflows/`). To try a release before friends get it, tick *Set as a pre-release* when publishing it; only PCs with *Get test versions first* on take it until it's unticked.

On first run LiteTray opens Windows' taskbar settings so you can keep its icon visible, then its own settings window.

## Settings

Everything is in `%APPDATA%\LiteTray\settings.ini`, written by the settings window. OBS rules exist only in the file:

```ini
[obs Sonar]                 ; when the "Sonar" setup is applied:
scene = Record
audio = Game => SteelSeries Sonar - Gaming ; Discord => SteelSeries Sonar - Chat
```

## If Windows warns about LiteTray

`litetray.exe` is unsigned and new, so SmartScreen may say "Windows protected your PC" and Microsoft Defender's cloud check can flag it as a false positive. What LiteTray does to look like what it is:

- No hidden helper programs: Start with Windows registers its sign-in task through Task Scheduler's own API (no `schtasks.exe`, no temporary files), and **Restart Explorer** goes through Restart Manager, the API installers use (no `taskkill`).
- Nothing starts with Windows, and nothing is downloaded, unless you turn it on or ask for an update. Updates are checked against the SHA-256 published with each release.
- The build is reproducible from this repository by GitHub Actions; each release lists the exe's SHA-256.

If Defender removes it anyway, report the false positive at [microsoft.com/wdsi/filesubmission](https://www.microsoft.com/en-us/wdsi/filesubmission) (choose "Incorrectly detected as malware"), then restore it from Windows Security → Protection history.

## Code signing policy

Release builds are not code-signed for now. If they are signed later, these rules apply:

- Releases are built only by GitHub Actions from this repository's public source (`.github/workflows/release.yml`); nothing built on a personal PC is signed.
- Committer and reviewer: [Anmo0](https://github.com/Anmo0). Approver: [Anmo0](https://github.com/Anmo0) approves every signing request.
- Every release has a SHA-256 checksum next to the exe; the built-in updater refuses a download that doesn't match it.

## If LiteTray stops

If LiteTray closes by itself, it writes what happened to `%APPDATA%\LiteTray\crash.txt`: the time, the version, and where in the code it stopped. Nothing is sent anywhere. Attach that file to an [issue](../../issues) so it can be fixed. The file keeps only the newest entries and stays under 32 KB.

## Privacy

LiteTray doesn't collect, send or share any data. Its only internet connection is the update check: every 3 days it asks GitHub (`api.github.com`) for the latest release, and downloads it from GitHub when you choose to update. It sends nothing about you or your PC beyond what any web request carries, and the check can be turned off in Settings → Updates. Otherwise it only talks to programs on your own PC that you turn on as integrations: SteelSeries GG/Sonar's local API and OBS's local WebSocket server (both on `127.0.0.1`). Its settings stay in `%APPDATA%\LiteTray`.

## Uninstall

1. Right-click the tray icon, untick *Start with Windows*, then choose *Exit*.
2. Delete `litetray.exe` and the folder `%APPDATA%\LiteTray` (settings, saved app pins, kept wallpaper pictures and any crash.txt).

If the wallpaper keeper set your wallpaper, pick another one in Windows Settings first, since the pictures live in that folder. LiteTray installs nothing else.

## How it's built

- `crates/core`: pure logic (setup switching plans, settings, brightness math, battery protocols, layout conversion, mixer rows, update checks), tested on its own.
- `crates/app`: the Windows side, using windows-rs (Core Audio, DDC/CI, HID, WinHTTP, Windows.Graphics.Capture) and a Slint UI with the software renderer.
- `docs/`: the design notes, decisions (ADRs) and test results from the owner's PC.

LiteTray isn't affiliated with SteelSeries, Razer, OBS, VB-Audio, TranslucentTB or Wallpaper Engine; it only talks to what they expose on your own PC.

## License

[MIT](LICENSE)

---

## بالعربي

**لايت تراي** تطبيق صغير في شريط المهام لـ Windows 11، يغني عن كم برنامج مع بعض، ويشتغل مع Windows العادي بدون أي برنامج ثاني:

- **إعدادات الصوت:** تبدّل بين السماعات بزر واحد `Ctrl+Alt+S`. من أول تشغيل يسوي لكل سماعة إعداد لحالها.
- **صفحة الصوت صارت أبسط:** الإعدادات أول شي، وكل إعداد في سطر واحد فيه اسمه ومخرجه. مخرج المكالمات وPin Release تحت "خيارات أكثر لكل إعداد".
- **الصوت يتحول للسماعة لما تشتغل (اختياري):** تختار السماعة وإعداد الصوت لما تشتغل ولما تطفى. تشغّلها ويتحول الصوت لها خلال ثانيتين تقريبًا، وتطفيها أو تخلص بطاريتها ويرجع خلال 3 ثواني تقريبًا. مع السونار ينقل مخرج السونار نفسه، ولما تطفيها يروح للسماعات أو الشاشة مو لسماعة ثانية. ولو تستخدم SteelSeries GG، فيه ميزة "Backup device switch" تسوي نفس الشي، فشغّل وحدة منهم بس. تفعّله من الإعدادات > Sound > Optional.
- **كتم المايك بزر:** `Ctrl+Alt+M` يكتم المايك ويرجعه، حتى وأنت داخل اللعبة، وأيقونة البرنامج تصير مايك أحمر وهو مكتوم. تفعّله من الإعدادات > Sound.
- **صوت كل برنامج لحاله:** سلايدر لكل برنامج مع أيقونته. وDiscord له سلايدرين: واحد للكول وواحد لأصوات التطبيق (الميوت والدفن).
- **سطوع الشاشات:** عن طريق DDC/CI، مع معايرة لكل شاشة، وربط الشاشتين مع بعض، و`Ctrl+Alt+أعلى/أسفل`.
- **البطاريات على شريط المهام:** بطارية الماوس والسماعة جنب زر ابدأ، وتضغط عليها تطلع لك التفاصيل. ويجيك تنبيه لما تنزل البطارية تحت 10٪، والنسبة تغيّرها من الإعدادات.
- **أوقات الصلاة:** الصلاة الجاية والوقت الباقي على شريط المهام، وبعد الأذان عدّاد للإقامة. على تقويم أم القرى وبدون إنترنت.
- **مؤقت بومودورو:** 25 دقيقة تركيز و5 راحة على شريط المهام، تشغّله من الإعدادات.
- **جهاز ما يعرفه البرنامج؟** من الإعدادات > Batteries اضغط **Copy prompt** وانسخ البرومت للذكاء الاصطناعي اللي يشتغل على جهازك (Codex أو Claude Code أو Antigravity). يدوّر طريقة قراءة بطارية جهازك ويكتب ملف `batteries.ini`، والبرنامج يقرأه أول ما تفتح لوحة البطاريات.
- **تصحيح لغة الكتابة:** كتبت عربي والكيبورد إنجليزي؟ حدد النص واضغط `Ctrl+K` ويتحوّل.
- **التحديث بضغطة زر:** كل ٣ أيام يشيّك على GitHub، وإذا فيه نسخة جديدة تختار "Update" من القائمة. يتأكد من بصمة الملف قبل ما يركّبه.

**التكاملات (اختيارية):** من الإعدادات تقدر تفعّل Sonar وVoicemeeter وOBS وTranslucentTB وWallpaper Engine بزر، والبرنامج يوريك أيها مثبت عندك.

كل هذا وهو ياخذ **تقريباً ٤٠ ميقا رام (٢٠ منها خاصة فيه) و٠.٢٪ من نواة معالج وحدة** بعد ما يستقر، حسب قياس ١٠ دقايق على جهازي، يعني ذاكرة أقل بـ **٩٣٪ تقريبًا** من البرامج الثلاثة اللي استبدلها مع بعض. أول ٤ دقايق بعد التشغيل ياخذ أكثر (٨ إلى ١١٪ من نواة).

<p align="center"><img src="docs/promo/comparison.png" alt="مقارنة استهلاك الذاكرة بين LiteTray والبرامج اللي استبدلها" width="100%"></p>

الرخصة: MIT.
