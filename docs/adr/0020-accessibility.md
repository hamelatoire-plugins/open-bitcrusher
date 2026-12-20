---
status: accepted
---

# Accessibility: keyboard control, contrast, and nothing told by colour alone

Ported from Open Bass Pedalboard's ADR 0068, which audited an editor drawn the same way (egui painter and `ui.interact`).

## What was built

- **Arrow keys on the knobs.** A focused knob steps 1 % on an arrow key, 10 % on Page Up or Down, and a tenth as far with Shift (`accessibility::key_step`). A knob that moves in whole units (Bits without Fractional) moves at least one bit per press. Tab moves focus; Space and Enter already click the switches and menus, which are egui widgets.
- **A focus ring** in the text colour around the focused knob.
- **Labels.** Each knob gives egui a `WidgetInfo` with its name and value (`"BITS: 8 bit"`). As the pedalboard found, nothing reaches the OS yet: egui-baseview has no AccessKit bridge, so a screen reader still sees an opaque window. The labels wait for that bridge.
- **Contrast.** Every text colour (LABEL, TEXT, ACCENT, INPUT, CLIP, METER) already reads at 4.5:1 or more on every panel; the lowest is LABEL on PANEL at 4.82. The editor's tests now hold that, using the real constants, so no colour changed.
- **Colour alone.** A clipping meter showed only red. Its peak readout now says `CLIP` as well. The input and crushed traces are blue and orange, which stay apart under protanopia, deuteranopia and tritanopia (Machado 2009 simulation, CIE76), and are also named in the corner and drawn differently (the crushed one in steps).
- `src/accessibility.rs` (the keyboard step, WCAG contrast and the colour-vision simulation) is copied from the pedalboard.

## Not built

- The AccessKit bridge into the host's window (a later, larger piece, per the pedalboard's ADR).
- A text-size setting. The smallest text is 10 to 11 pt; host zoom scales it through nice-plug-egui.
- No screen reader, and no host zoom, was tested.
