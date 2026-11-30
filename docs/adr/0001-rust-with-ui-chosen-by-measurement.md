# Rust, with the UI library picked by measured idle memory

LiteTray is written in Rust (windows-rs for Windows APIs) because memory-safety bugs are the usual cause of crashes in long-running tray apps. The UI library is not picked by taste: a throwaway test (tray icon + flyout + one slider) is built in Slint and in plain Win32, and we keep Slint only if it idles under 15 MB of RAM and near 0% CPU, otherwise plain Win32. Tauri, egui, Iced and GPUI were rejected because each idles well above that budget (WebView2, GPU contexts) or, for GPUI, is built for the Zed editor with an unstable API.

## Result (2026-11-30)
Measured on the owner's PC with `prototypes/measure.ps1`: 10 s settle, then a 30 s window. Memory is the private working set, the number Task Manager shows. Release builds.

| Prototype | Flyout | Private WS | CPU (idle) |
|---|---|---|---|
| Plain Win32 | hidden after use | 1.5 MB | 0% |
| Plain Win32 | open | 1.4 MB | 0% |
| Slint 1.x, winit + software renderer | hidden after use | 2.4 MB | 0% |
| Slint 1.x, winit + software renderer | open | 2.4 MB | 0.01% |

Both pass, so we keep **Slint** (software renderer, winit backend), and the owner confirmed it. On-screen notices are a tiny Win32 window instead, because they must never activate or take focus (the owner games on the primary screen); that is simpler to guarantee in raw Win32.
