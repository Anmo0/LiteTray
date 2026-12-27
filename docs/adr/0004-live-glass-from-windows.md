# Glass is Windows' live blur, not a picture of the screen

The glass of the notices, Settings and the menu used to be painted over a photograph of the screen. It bent and coloured the picture at the edges, but it stood still while the screen behind it changed (owner, 2026-12-24: "I want real glass"). Keeping it fresh meant photographing the screen without LiteTray's own window in it, for which Windows only offers `magnification.dll`: that kept about 14 MB per picture, took about 0.4 s of CPU each time, and closed LiteTray when a part reached over a monitor's edge.

Windows now blurs what is behind, live, on the graphics card. LiteTray paints a see-through picture over it: the tone that keeps text readable (4.5 to 1 over black and white alike, tested), the panes, their rims and shadows.

- **Settings** uses the blur-behind accent of `SetWindowCompositionAttribute`. It is undocumented, as is the API of ADR 0002, and used by TranslucentTB among others. The documented system backdrop turns flat grey whenever the window isn't in front (tried on build 26300).
- **Notices, the menu and the battery card** need rounder corners than Windows gives a window, and no window to see around or between their panes (owner, 2026-12-27: "why is there a square behind it?"), so each pane lies on one of `Windows.UI.Composition`'s host backdrop brush, which is documented.

## Consequences
- With "Transparency effects" off, or if a Windows build drops the accent, the windows are solid.
- The glass no longer bends what is behind it at its edges.
- Nothing of LiteTray's reads the screen for its looks. Screenshots, recordings and OBS see the glass as it is.
