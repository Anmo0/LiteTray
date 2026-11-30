# radd (Raadx, Microsoft Store 9N00D9M9T5L8, v0.2.0): what it is and whether LiteTray can absorb it

*Looked at 2026-11-30, read-only: package manifest, imported names and crate names visible in the exe, the app's own settings file, and process memory. Nothing was decompiled or changed.*

## What it does
It fixes text typed with the wrong keyboard layout: `hgsghl ugdl` becomes `السلام عليكم` and the reverse. The manifest describes it as "Fix text typed in the wrong keyboard layout with one shortcut."
The owner's settings (`…\Packages\Raadx.radd_…\LocalCache\Roaming\com.moode.keyshift\state.json`):
- Hotkeys: **Ctrl+K** "smart" (detects the direction), Ctrl+Alt+A → Arabic, Ctrl+Alt+E → English, Ctrl+Shift+Z undo, Ctrl+Alt+P pause, Ctrl+Shift+K open.
- `autoSelect: line` (if nothing is selected, it takes the current line), `switchLayout: true` (afterwards it switches Windows' layout to the target language), `mixedText: true`, `excludedApps`, `gamingMode`. Analytics and auto-update are off.
- Use: 47 conversions between 2026-10-09 and 2026-11-29, about one a day.

## How it works (from imports and crates)
Tauri 2 (Rust + WebView2 UI): `tauri-plugin-global-shortcut` (`RegisterHotKey`), `SendInput` (copy, paste, select), `GetClipboardData`/`SetClipboardData`, `GetKeyboardLayout` + `ToUnicodeEx` (maps keys between layouts), and UI Automation loaded. It also bundles reqwest/rustls, the updater and an analytics module.

## Cost
`radd.exe` 3.2 MB private working set plus **7 msedgewebview2 processes ≈ 60.6 MB**, so about **64 MB** in total, 0% CPU idle.

## Fit for LiteTray
Yes, inside the budget. The whole feature is a hotkey, the clipboard, SendInput and a character table: no WebView, a few hundred KB.
- Logic in core (TDD): the Arabic 101 ↔ US key table, including Shift and the لا ligature (one key, two characters); direction detection for mixed text; line auto-select rules.
- Windows seam: RegisterHotKey; wait for the hotkey's modifiers to be released; save the clipboard; select the line if needed (Shift+Home) or use the selection; Ctrl+C; convert; set the clipboard; Ctrl+V; restore the clipboard; `WM_INPUTLANGCHANGEREQUEST` to the foreground window to switch layout; undo keeps the last original.
- Risks: global Ctrl+K takes that key from every app (radd already does this); clipboard restore should keep non-text formats and stay out of Win+V history; never send input while a full-screen game is in front (radd's "gaming mode").
