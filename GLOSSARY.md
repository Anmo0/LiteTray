# LiteTray Glossary

**LiteTray**: one small tray app that replaces EarTrumpet and Twinkle Tray on the owner's PC.

**Output Device**: a Windows playback endpoint sound can go to, such as "Arctis Nova 7" headphones or "Voicemeeter VAIO". Not to be confused with an app's volume.
_Avoid_: mixer, speaker (when meaning any output)

**Default Output**: the Output Device Windows sends sound to when an app hasn't chosen one itself.

**Communications Output**: the Output Device Windows gives to call apps (Discord, Teams); it can differ from the Default Output.

**App Pin**: a per-app choice of Output Device that overrides the Default Output for that app (Sonar pins Discord to "Sonar - Chat", for example).

**Sound Setup**: a named, saved state of where sound goes: the Default Output, the Communications Output, and the App Pins that belong with them. Switching to a Sound Setup restores all of it exactly.
_Avoid_: profile, preset, device (when meaning the whole state)

**Pin Release**: what happens when switching to a Sound Setup that sends everything to one device (such as Voicemeeter): all App Pins are saved, then cleared so every app follows the Default Output. Switching back to the earlier Sound Setup puts the saved App Pins back exactly.

**Output Cycle**: the owner-chosen, ordered list of Sound Setups that one hotkey steps through.
_Avoid_: mixer list

**App Volume**: the volume level of one running app's sound, separate from the device volume.

**Monitor Brightness**: the backlight level of one physical monitor, set on the monitor itself.

**Brightness Link**: a mode where changing one monitor's brightness changes all monitors together.

**Tracked Device**: a wireless device the owner chose whose battery level LiteTray reads and shows (mouse, keyboard, headset, controller).

**Battery Icon**: a tray icon, separate from LiteTray's main icon, that shows a Tracked Device's battery level.

**Keep Awake**: a mode that stops the PC from sleeping and the screen from turning off until it's switched off.

**Layout Fix**: converting text typed with the wrong keyboard layout (`hgsghl` → "السلام", `اثممخ` → "hello") with one shortcut, then switching the window to the right layout. Absorbed from the radd app.
_Avoid_: translate (nothing is translated, only keys are re-read)
