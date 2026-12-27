# The windows live in a process of their own

LiteTray is on all day and its windows are open for seconds of it. Yet nearly everything it held in memory was there for them: a library that has been used in a process stays in it, and Slint, its fonts and what Windows loads for them were loaded at start and never left (owner, 2026-12-27: "I don't like the resource use").

So the exe runs as two processes. The one that is always there has the tray icon, the taskbar strip, the hotkeys, the notices and everything that watches something, on a plain Windows message loop (`pump`). The menu, the cards, the Pomodoro's controls and Settings run in a second one (`litetray.exe --windows`, `app::link`). It starts when the mouse comes to rest on the tray icon or the strip, so that it is there by the time of the click, and goes 15 seconds after the last window closed. Then all of it goes back to Windows, not just what a cleanup would find.

The same reasoning put the two other things that load a lot for little in short-lived processes: an HTTPS request (`apart`), as the wallpaper snapshot already was. Libraries that only some features use load with their first use (`build.rs`).

## Considered
- **Dropping the windows when they close, in the same process.** Frees the pictures and widgets, not the libraries, their data and the heap's holes.
- **Trimming the working set** (`EmptyWorkingSet`, as many tray apps do). The number in Task Manager falls, but nothing is freed: the pages are read back on the next use, from disk if it comes to it. ADR 0003 turned that down for other programs' memory and it is no better for our own.

## Asking less
Memory was one half. The other was that LiteTray asked for things around the clock that hardly ever change: which output Sonar uses (twice a second, nearly all of its processor time), whether a program runs, whether the taskbars are still there. Those now wait to be told: Windows says when an audio device or one of Sonar's own streams changes, when SteelSeries GG comes to the front, when a program ends, a folder is written to or a strip is lost. A rare look remains behind each, in case nothing told.

## Consequences
- A switch of Sonar's that none of these announce is noticed one to two minutes late instead of at once. The second time that happens, LiteTray goes back to asking twice a second on that PC, for good (`sonar::Pace`, `sonar_watch.txt`).
- A window that hasn't been used for a while takes a moment longer to open if the click comes without the mouse resting first.
- The two talk in lines of JSON over the second one's input and output; nothing else can reach it. What a window shows comes from the resident process (`Shown`) and what the user does goes to it (`Act`), so the settings file and the devices have one owner.
- When the second process ends in any way, the resident one just starts another at the next click. When the resident one ends, its windows go with it.
- Code that runs in the resident process must not touch a window: `Made` logs it.
