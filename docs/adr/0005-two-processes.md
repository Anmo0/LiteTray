# The windows live in a process of their own

LiteTray is on all day and its windows are open for seconds of it. Yet nearly everything it held in memory was there for them: a library that has been used in a process stays in it, and Slint, its fonts and what Windows loads for them were loaded at start and never left (owner, 2026-12-27: "I don't like the resource use").

So the exe runs as two processes. The one that is always there has the tray icon, the taskbar strip, the hotkeys, the notices and everything that watches something, on a plain Windows message loop (`pump`). The menu, the cards, the Pomodoro's controls and Settings run in a second one (`litetray.exe --windows`, `app::link`). It starts when the mouse comes to rest on the tray icon or the strip, so that it is there by the time of the click, and goes 15 seconds after the last window closed. Then all of it goes back to Windows, not just what a cleanup would find.

The same reasoning put the two other things that load a lot for little in short-lived processes: an HTTPS request (`apart`), as the wallpaper snapshot already was. Libraries that only some features use load with their first use (`build.rs`).

## Considered
- **Dropping the windows when they close, in the same process.** Frees the pictures and widgets, not the libraries, their data and the heap's holes.
- **Trimming the working set** (`EmptyWorkingSet`, as many tray apps do). The number in Task Manager falls, but nothing is freed: the pages are read back on the next use, from disk if it comes to it. ADR 0003 turned that down for other programs' memory and it is no better for our own.

## Asking less
Memory was one half. The other was that LiteTray asked for things around the clock that hardly ever change: which output Sonar uses (twice a second, nearly all of its processor time), whether a program runs, whether the taskbars are still there. Those now wait to be told: Windows says when an audio device or one of Sonar's own streams changes, when SteelSeries GG comes to the front, when a program ends, a folder is written to or a strip is lost. A rare look remains behind each, in case nothing told.

### Sonar
A switch of Sonar's has to show at once, the first one included (owner, 2026-12-27: "I need it to be immediate, as soon as it switches"), and best by being told rather than by asking (owner, the same day). Who tells:

| What moved Sonar | Who says so |
|---|---|
| Sonar itself: a headset turned on or off, a device plugged in or out | Sonar, on the line its own window listens to (`ws://<Sonar>/sock`, `sonar::Ear`): `SONAR_EVENT_REDIRECTION_STATUS_UPDATE`, `..._FALLBACK_UPDATED`, `..._DEVICE_STATUS_UPDATE` |
| Any of it while sound plays or a device comes or goes | Windows: Sonar's own streams on the real outputs and microphones start, stop or appear elsewhere, or the device changes (`audio_thread::Watching`) |
| The user in GG's window | Nobody: Sonar doesn't repeat what came over its web API. But Windows says when GG's window comes to the front, and while it is there Sonar is asked twice a second |
| LiteTray | Itself |
| Another program over Sonar's web API, with nothing playing | Nobody |

None of this is documented by SteelSeries; it was found in the notes of other open-source programs (DataNext27/SteelSeries-NET-API, AminoBatlog/steelseries-assist, TheWoomy27/steelseries-gg-linux). So it has to show itself: LiteTray asks twice a second, as before, until Sonar has announced four moves on this PC (a headset turned on and off twice) and missed none (`sonar::Trust`, kept in `sonar_watch.txt`). Then it asks every 30 seconds and checks the lists every two minutes. One move that came unannounced and has no other explanation, and it asks twice a second on that PC for good.

- **Asking twice a second for ever, but cheaper.** Even the barest question costs 75-85 µs of processor time, nearly all of it Windows' network code: 0.015% of a core around the clock, several times all the rest of LiteTray.
- Asking is not free for Sonar either: another program's user measured Sonar losing handles to being asked every half second, until it crashed (DataNext27/TouchPortal_SteelSeriesGG, issue 18; not seen on the owner's PC so far, nor looked for).

## Consequences
- Once Sonar is trusted, a move by another program over its web API while nothing plays can show up to 30 seconds late, once. From then on LiteTray asks twice a second on that PC.
- A window that hasn't been used for a while takes a moment longer to open if the click comes without the mouse resting first.
- The two talk in lines of JSON over the second one's input and output; nothing else can reach it. What a window shows comes from the resident process (`Shown`) and what the user does goes to it (`Act`), so the settings file and the devices have one owner.
- When the second process ends in any way, the resident one just starts another at the next click. When the resident one ends, its windows go with it.
- Code that runs in the resident process must not touch a window: `Made` logs it.
