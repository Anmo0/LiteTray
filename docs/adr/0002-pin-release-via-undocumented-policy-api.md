# Sound Setups move App Pins through the undocumented audio policy API

Sonar pins apps (Discord to "Sonar - Chat", and over a thousand other entries) so they ignore the Default Output; changing the default alone cannot move them. To make "switch to Voicemeeter and everything follows, switch back and Sonar's routing returns exactly", a Sound Setup saves every App Pin to disk before clearing them (Pin Release) and restores them on the way back. This needs Windows' undocumented IAudioPolicyConfig interface, the same one EarTrumpet uses, whose interface ID has changed between builds; LiteTray must detect an unsupported build and say so instead of failing silently.

## Consequences
- Sonar may re-pin newly launched apps while a Pin Release is active; this must be tested on the owner's PC, and if it happens LiteTray watches pins and pulls them back.
- LiteTray never touches microphones; input routing belongs to Sonar.
