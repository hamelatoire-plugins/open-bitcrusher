---
status: accepted (built)
---

# Simple and advanced views

The window has two views, picked with SIMPLE and ADVANCED at the top, next to the PRESET menu (which works in both):

- **Simple** (the default) shows Drive, Bits, Rate (the downsample factor or the rate in Hz, following the rate mode), Mix and Output. The waveform and meters take the height the switches gave up.
- **Advanced** adds Jitter, the quantizer (mid-tread or mid-rise), Fractional bits, the rate mode, Dither, and the Anti-alias, Smooth and DC blocker switches.

The view only changes what's drawn. Every parameter stays the same in both views: hidden ones keep their values, keep shaping the sound, and stay automatable. Switching views never changes the audio.

When a control the simple view hides is away from its default, the simple view says so in orange under its knobs ("Also set in Advanced: Jitter, Dither"). Clicking that line opens the advanced view. `BitcrusherParams::hidden_changes` decides what counts. The DC blocker is on by default, so turning it off counts.

The view is saved with the session in a `#[persist = "advanced_view"]` field, not a parameter, so hosts don't list it among the automatable parameters. The window size is the same in both views.

## Considered Options

- **Putting the rate mode in the simple view:** the Rate knob already follows it, and choosing between a factor and hertz is a second decision most users don't need.
- **Reset the hidden controls when switching to simple:** switching views would change the sound, and switching back would lose settings.
- **A parameter for the view:** it would show up in the host's automation list, and automating a view makes no sense.
- **Open sessions saved before this change in the advanced view:** sessions don't record which view they were made in, so the hidden-settings warning covers them instead.

## Consequences

- `advanced_view` is a saved identity like the parameter IDs: renaming it resets every saved session to the simple view.
- A new control has to be put in one view or the other. If it goes in the advanced view only, add it to `hidden_changes`.
- `simple_view_flags_hidden_controls_that_shape_the_sound` and `the_view_is_saved_with_the_session` cover the warning and the saving. How the views look still needs checking in a host or the standalone.
