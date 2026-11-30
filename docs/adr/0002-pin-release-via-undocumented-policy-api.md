# Sound Setups move App Pins through the undocumented audio policy API

Sonar pins apps (Discord to "Sonar - Chat", and over a thousand other entries) so they ignore the Default Output; changing the default alone cannot move them. To make "switch to Voicemeeter and everything follows, switch back and Sonar's routing returns exactly", a Sound Setup saves every App Pin to disk before clearing them (Pin Release) and restores them on the way back. This needs Windows' undocumented IAudioPolicyConfig interface, the same one EarTrumpet uses, whose interface ID has changed between builds; LiteTray must detect an unsupported build and say so instead of failing silently.

## Consequences
- Sonar may re-pin newly launched apps while a Pin Release is active; this must be tested on the owner's PC, and if it happens LiteTray watches pins and pulls them back.
- LiteTray never touches microphones; input routing belongs to Sonar.

## Findings on the owner's PC (2026-11-30, read-only)
- `Windows.Media.Internal.AudioPolicyConfig` with IID `ab3d4648-…` works on build 26300 (`crates/app/examples/pin_probe.rs`).
- The 1,049 entries under `…\PolicyConfig\PropertyStore` are **not** App Pins. Each is Windows' volume memory for one (device, app) pair, keyed by the endpoint's KS topology path and the exe path, with an optional `{219ED5A0-…}` subkey holding volume, channel volumes and mute. There is one per Discord version per device it ever played on.
- Real App Pins are visible only through `GetPersistedDefaultAudioEndpoint(pid, …)`. At the time of probing, Sonar had pinned just Brave, OBS and Telegram, all to "Sonar - Media". Discord was running with **no** App Pin, so it reaches Sonar Chat through its own device setting or the Communications Output.

## Decision update
- Pin Release does **not** call `ClearAllPersistedApplicationDefaultEndpoints`. That would also wipe the pins of apps that aren't running, which cannot be restored because the API needs a process ID.
- Instead: (1) for each running process with a pin, save (exe path, role, device) to disk and set an empty pin; (2) while the release is active, do the same for every new audio session (this also covers Sonar re-pinning); (3) on the way back, re-pin running processes from the snapshot, and keep the rest as pending, re-pinned when that exe next opens an audio session.
- Discord's own Speaker setting is "Windows Default" (owner's screenshot, 2026-11-30), so it follows the Communications Output. The Voicemeeter setup sets both roles to VAIO, so Discord follows it with no pin work. Its microphone stays on Sonar.

## Test on the owner's PC (2026-11-30)
With Sonar active: `release` saved 4 entries (OBS and Brave, console and multimedia) to `pins.txt` before releasing 6 pins on 3 processes. Afterwards no process had a pin. Over 60 s of watching, Sonar did **not** re-pin the running apps. `restore` put the same pins back ("Sonar - Media" on OBS and both Brave processes, matching the probe before the test), and the snapshot emptied. Re-pinning of newly launched apps is covered by the session watcher in the app.
- Through the app itself (hotkey message, 2026-11-30): Sonar → Voicemeeter → Sonar left the pins exactly as before. With a test pin on `powershell.exe` stored while it wasn't running, a new PowerShell playing silence during the release got its stored pin, and the session watcher released it at once and saved it.
- Windows refuses `Get`/`SetPersistedDefaultAudioEndpoint` on processes without an audio session (E_INVALIDARG). So a snapshot entry leaves the file only after a re-pin succeeded on at least one process; otherwise it stays pending until that exe opens a session.
