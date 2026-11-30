# Switching to the ASUS speaker: Sonar or Windows outputs? (2026-11-30)

*Read-only look at SteelSeries GG's local API; nothing was changed.*

## How the sound flows
Apps play into Sonar's virtual devices (Gaming, Chat, Media, Aux). Sonar mixes them and sends each channel to one real output. GG's `C:\ProgramData\SteelSeries\GG\coreProps.json` gives the GG address; `GET /subApps` there gives Sonar's local web server (`http://127.0.0.1:<port>`). On this PC Sonar is in classic mode, and `GET /classicRedirections` shows all four render channels going to `VG27AQ3A (NVIDIA High Definition Audio)`, the ASUS speaker.

## The two ways
- **Inside Sonar** (what the owner does now): the Windows default stays "Sonar - Gaming", so no app has to move its audio stream; only Sonar's own output changes. EQ, ChatMix and the per-app channel routing stay. Games keep playing without a hiccup. The slow part is doing it by hand in GG.
- **Windows output** (change the default device to the ASUS speaker): bypasses Sonar for apps that follow the default, but apps pinned to Sonar's devices (Discord on Sonar Chat, Brave/OBS/Telegram on Media) keep going through Sonar to whatever Sonar outputs, so it is only half a switch unless pins are released too (the Voicemeeter setup does that). A running game often keeps its old device until restarted. EQ is lost.

## Verdict
Sonar is the right place to switch, and LiteTray now does it from the flyout (built 2026-11-30 at the owner's request).

## The switch route
Found in Sonar's `SoundStage.Api.dll` (route template `{id}/deviceId/{deviceId}` on the classic redirections controller): `PUT /classicRedirections/<channel>/deviceId/<device id, braces percent-encoded>` answers 200; POST and PATCH answer 405. Tested on the owner's PC: game, chat, media and aux all moved to the ASUS speaker and back to the Arctis Nova 7; the mic channel stayed put.
