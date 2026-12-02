---
status: accepted (built)
---

# Factory presets are applied by the editor through the host

The editor has a preset menu in its header with twelve factory presets, from subtle to destroyed: Light Grit, Vintage Sampler, Home Console, Telephone Line, Toy Keyboard, Wobbly Clock, Clean Decimate, Alias Shimmer, Noisy Converter, Fractional Crunch, One-Bit Fuzz and Total Wreck. A preset is a list of parameter IDs and plain values in `src/presets.rs`; any parameter it leaves out goes back to its default, so applying a preset always gives the same sound. Mix and output are left where they are, so a preset can be auditioned at the user's level and blend. Drive is part of a preset, since how hard the signal hits the quantizer is part of the sound.

Applying a preset sets each parameter through the host like a knob move, so it's undoable and recorded by automation. The factory presets have no parameter of their own: the menu shows a preset's name for as long as every parameter matches it, and "Custom" once something moves. This is the same design as Open Lo-fi's presets.

The same menu also lists the user's own presets, saved as JSON files in their Documents folder; see [ADR 0015](0015-user-presets-as-json-files.md). The only thing saved with the session for presets is the name of the selected user preset.

## Considered Options

- **A preset parameter the host can automate:** switching it would have to set every other parameter from the audio thread, which hosts don't expect, and its saved value could disagree with the knobs.
- **The host's own preset system:** it differs per format and host, and CLAP presets need a preset-discovery factory nice-plug doesn't provide.

## Consequences

- Adding a preset is a new entry in `PRESETS`. Tests check that every value names a real parameter and fits its range, that applying a preset sets its parameters, that an applied preset is recognised until a knob moves, and that every preset makes sound without NaNs.
- The presets only use generic names. Don't name them after products or brands.
