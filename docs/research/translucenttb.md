# Folding TranslucentTB into LiteTray? (study for v2, 2026-11-30)

## What TranslucentTB costs now (measured on the owner's PC)
`TranslucentTB.exe` 2026.4 (Store), after 60 s idle:

| | |
|---|---|
| Private working set (Task Manager "Memory") | **15.9 MB** |
| Commit | 59.4 MB |
| Threads | 26 |
| CPU | 0.003% (31 ms in 60 s) |
| Inside Explorer | `ExplorerTAP.dll` (576 KB) and `ExplorerHooks.dll` (209 KB) loaded into `explorer.exe` |

For comparison, LiteTray with everything (sound, brightness, batteries, layout fix, Sonar, OBS) idles at about 2.9 MB.

## How it works on this Windows
On Windows 11 22H2 and later the taskbar is XAML inside Explorer, so a separate program can't make it transparent from outside. TranslucentTB loads `ExplorerTAP.dll` into Explorer through Windows' XAML diagnostics interface (the one Visual Studio's live visual tree uses), finds the taskbar's background elements and makes them transparent; `ExplorerHooks.dll` hooks how Explorer sets the window's composition. The `.exe` is the settings, tray icon and rules engine (maximised window, Start open, and so on).

This is also why it failed today: when the TranslucentTB process stopped, its helper stayed loaded in Explorer, and a new TranslucentTB couldn't take it over until Explorer restarted.

## Option A: build it into LiteTray
- LiteTray would need its own helper DLL injected into Explorer through the same XAML diagnostics route, written against Explorer's XAML tree (C++/WinRT, or Rust with hand-written WinRT/XAML interop), plus the window-composition hook.
- Saving: about 14 MB of RAM (16 MB → roughly 1-2 MB more in LiteTray), and one fewer program.
- Risks: code running inside Explorer can take the whole taskbar and desktop down when it goes wrong; the taskbar's XAML element names change between Windows builds, and the owner is on Insider builds that change often. This is the reason ADR 0003 left it out.
- Licence: TranslucentTB is GPL-3.0, so its code can't be copied into LiteTray without making LiteTray GPL too; it would be written from scratch.
- Effort: days of work, and upkeep after Windows updates.

## Option B: keep TranslucentTB, let LiteTray look after it
- LiteTray checks that TranslucentTB is running (when Explorer restarts, and every so often) and starts it again if it stopped. If its helper is stuck in Explorer (the black taskbar seen today), LiteTray can tell the owner and offer to restart Explorer.
- Cost: almost nothing (one process check); no code inside Explorer.
- The same watch could cover Wallpaper Engine, whose stopping also made the taskbar look black today.

## Recommendation
Option B now. Option A only if the 14 MB matters enough to accept code inside Explorer and the upkeep that comes with it on Insider builds.

## Decision (owner, 2026-12-01)
Option B, without Wallpaper Engine (the owner turns it off on purpose). Instead LiteTray keeps the picture Wallpaper Engine showed as the Windows wallpaper. See TESTING.md "Keeper round".