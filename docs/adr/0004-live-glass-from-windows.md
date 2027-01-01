# Glass is Windows' live blur, not a picture of the screen

The glass of the notices, Settings and the menu used to be painted over a photograph of the screen. It bent and coloured the picture at the edges, but it stood still while the screen behind it changed (owner, 2026-12-24: "I want real glass"). Keeping it fresh meant photographing the screen without LiteTray's own window in it, for which Windows only offers `magnification.dll`: that kept about 14 MB per picture, took about 0.4 s of CPU each time, and closed LiteTray when a part reached over a monitor's edge.

Windows now blurs what is behind, live, on the graphics card. LiteTray paints a see-through picture over it: the tone that keeps text readable (4.5 to 1 over black and white alike, tested), the panes, their rims and shadows.

- **Settings** uses the blur-behind accent of `SetWindowCompositionAttribute`. It is undocumented, as is the API of ADR 0002, and used by TranslucentTB among others. The documented system backdrop turns flat grey whenever the window isn't in front (tried on build 26300).
- **Notices, the menu and the battery card** need rounder corners than Windows gives a window, and no window to see around or between their panes (owner, 2026-12-27: "why is there a square behind it?"), so each pane lies on one of `Windows.UI.Composition`'s host backdrop brush, which is documented.

## How see-through, and in what colour (owner, 2026-12-27)

Settings > Customise > Glass and window changes only the painted picture, so everything above stays as it is. The middle of the slider is the look the glass was designed with.

- **Towards solid** the tone goes to one colour for whatever is behind.
- **Towards clear** the tone alone can't go much further: white text over a white page needs 4.5 to 1, and the menu was there already. So the panes of the notices, the menu and the battery card look at the blur through two effects of the compositor (Direct2D's colour matrix and gamma transfer): what is behind gets stronger colours, and a gentle curve that keeps black black and white white, so the brightest it can get stays the same. The first try made everything 1.6 times stronger and cut it off at white (at black on light glass); a white page behind dark glass and a night behind light glass then came out as one flat grey. (Since 2027-01-01 the effects are always on; see below.)
- **A picked colour** is laid on by its hue only, at the lightness the glass had (`glass::dyed` keeps the WCAG luminance), so text reads on every colour as it did without one.

## The living edge (owner, 2027-01-01: "make it 100 times better, without costing speed or resources")

The glass until then was grey over most things, with the same white rim drawn around every pane. Now the colours are those of what is behind:

- **The effects are always on**, not only towards clear: colours come through nearly twice as strong, yellow with less green in it (it turned olive as it darkened), and a white page behind dark glass makes a cool grey.
- **The tone is thin at a pane's very edge and thick inside** (`glass::Material::lit`). So the rim lights up in the live colour behind it, and a little of that spreads inwards, in the one picture LiteTray painted anyway. Over black a fine line of light still marks the edge.
- **One rule for controls:** ink (white on dark glass, near-black on light) for levels and for the one that is chosen, the accent only for what is switched on. Cards on the Settings pages are quiet fills; glass is for what floats: the menu, the notices, the sidebar and the board's tiles.

Tried and left: one sheet of glass for the whole menu (calmer, but the parts ran together), and plain frosted panes with a hairline (close to Windows' own, and as grey as before). Bending the picture at the edge, as Apple's Liquid Glass does, isn't to be had: Windows' compositor refuses transforms, displacement and masks over a host backdrop (tried one by one on a real Windows: "Backdrop brushes cannot be transformed").

**Settings** got two things for it (`app/settings_frame.rs`):

- A pane of the same live glass right under the window, as the window's own blur takes no effects. Both at once cost the compositor a third more while the window moved, and the pane alone costs no more than the window's own blur did. So that is off while the pane is there, and back for the moments when Windows moves the window by itself (maximizing, minimizing, snapping), which a second window can't follow.
- Its title bar is part of the glass. Windows paints one in a single colour, a seam over the glass, so the window reaches up to its top edge and LiteTray draws the three buttons; Windows is still told which is which, so snapping, the layouts at the maximize button and the title bar's menu work.

## Consequences
- With "Transparency effects" off, or if a Windows build drops the accent, the windows are solid.
- The glass doesn't bend what is behind it at its edges; it lights up there in its colour.
- Nothing of LiteTray's reads the screen for its looks. Screenshots, recordings and OBS see the glass as it is.
