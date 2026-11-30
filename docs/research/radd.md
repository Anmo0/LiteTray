# radd (Raadx, Microsoft Store 9N00D9M9T5L8, v0.2.0): what it is and whether LiteTray can absorb it

*Looked at 2026-11-30, read-only: package manifest, imported names and crate names visible in the exe, the app's own settings file, and process memory. Nothing was decompiled or changed.*

## What it does
It fixes text typed with the wrong keyboard layout: `hgsghl ugdl` becomes `السلام عليكم` and the reverse. The manifest describes it as "Fix text typed in the wrong keyboard layout with one shortcut."
The owner's settings (`…\Packages\Raadx.radd_…\LocalCache\Roaming\com.moode.keyshift\state.json`):
- Hotkeys: **Ctrl+K** "smart" (detects the direction), Ctrl+Alt+A → Arabic, Ctrl+Alt+E → English, Ctrl+Shift+Z undo, Ctrl+Alt+P pause, Ctrl+Shift+K open.
- `autoSelect: line` (if nothing is selected, it takes the current line), `switchLayout: true` (afterwards it switches Windows' layout to the target language), `mixedText: true`, `excludedApps`, `gamingMode`. Analytics and auto-update are off.
- Use: 47 conversions between 2026-10-09 and 2026-11-29, about one a day.

## How it works (from imports and crates)
Tauri 2 (Rust + WebView2 UI): `tauri-plugin-global-shortcut` (`RegisterHotKey`), `SendInput` (copy, paste, select), `GetClipboardData`/`SetClipboardData`, and `GetKeyboardLayout` + `ToUnicodeEx`: it maps keys through the layouts installed in Windows (`deviceLayouts: true`), not a fixed table. It also bundles reqwest/rustls, the updater and an analytics module. (`uiautomationcore.dll` is loaded in the process, but the exe has no UI Automation references, so that comes from WebView2 or Windows, not radd.)

## Cost
`radd.exe` 3.2 MB private working set plus **7 msedgewebview2 processes ≈ 60.6 MB**, so about **64 MB** in total, 0% CPU idle.

## Fit for LiteTray
Yes, inside the budget. The whole feature is a hotkey, the clipboard, SendInput and a character table: no WebView, a few hundred KB.
- Logic in core (TDD): the Arabic 101 ↔ US key table, including Shift and the لا ligature (one key, two characters); direction detection for mixed text; line auto-select rules.
- Windows seam: RegisterHotKey; wait for the hotkey's modifiers to be released; save the clipboard; select the line if needed (Shift+Home) or use the selection; Ctrl+C; convert; set the clipboard; Ctrl+V; restore the clipboard; `WM_INPUTLANGCHANGEREQUEST` to the foreground window to switch layout; undo keeps the last original.
- Risks: global Ctrl+K takes that key from every app (radd already does this); clipboard restore should keep non-text formats and stay out of Win+V history; never send input while a full-screen game is in front (radd's "gaming mode").

## Second look (same day): corrections and what is still unverified
- **Telemetry**: the exe posts to a Supabase endpoint (`…supabase.co/rest/v1/rpc/radd_ingest…`). `state.json` shows usage stats were reported through 2026-10-21 (`retainedSent: true`), before the owner turned analytics and usage stats off. The queue is empty now and radd had no open TCP connections when checked.
- **The owner's layouts**: en-US (0409) and Arabic (101) (0401). A table for exactly these two covers this PC; `ToUnicodeEx`, as radd does, would cover any layout.
- **Ctrl+Shift+Z** (radd's undo) is also global, so it takes redo away from editors that use it, just as Ctrl+K is taken from every app.
- **Not seen running**: the copy → convert → paste → clipboard-restore flow is inferred from imports and settings, not watched. Also unknown: how "smart" picks the direction, what `mixedText` does exactly, whether non-text clipboard content survives, and what `excludedApps`, `gamingMode` and `profiles` do in practice.

## Watched running (2026-11-30, in a plain test text box)
| Case | radd |
|---|---|
| English keys `hgsghl ugd;l`, selected, Ctrl+K | `السلام عليكم`; layout switches to Arabic (0401) |
| Arabic keys `hello world`, selected, Ctrl+K | `hello world`; layout switches to English (0409) |
| `Hello, World?`, Ctrl+Alt+A | `أثممخو ًخقمي؟` (Shift layer and `؟` correct) |
| `bhfs` (the `b` key = لا) | `لاابس` |
| Arabic Shift keys (لإ لأ لآ إ أ) back to English | `TGBYH` |
| Undo Ctrl+Shift+Z | restores the original text, but leaves the layout on Arabic |
| **Nothing selected** (`autoSelect: line`) | did nothing |
| **Mixed** (`hgsghl` + Arabic-layout `hello`) | did nothing |
| **Clipboard** | left holding the converted text; what was there before is lost |
| Shortcut sent by `SendInput` | works (it's a RegisterHotKey) |

## Removed
Uninstalled on 2026-11-30 at the owner's request (`Remove-AppxPackage Raadx.radd_0.2.0.0_x64__z36yz27ffc8k0`). The package, its startup task and its `%LOCALAPPDATA%\Packages\Raadx.radd_*` data are gone. Afterwards Ctrl+K, Ctrl+Alt+A, Ctrl+Alt+E and Ctrl+Shift+Z still could not be registered by another process (error 1409), so LiteTray holds them.
