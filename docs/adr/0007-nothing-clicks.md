---
status: accepted (built)
---

# Nothing clicks, and no mix is the dry signal bit for bit

Turning or automating a control must not click:

- **Knobs** (drive, bit depth, rate, jitter, mix, output) go through nice-plug smoothers before they reach `Crusher`: linear over 20–30 ms, logarithmic for the rate.
- **A change of whole bit depth** crossfades between the old and the new quantizer over 10 ms. Both quantize the same held sample, so the fade is between two versions of the same signal. In the fractional mode the smoothed bit depth glides instead, since each step is tiny.
- **Switches** (anti-alias, smooth, DC blocker) fade over 10 ms between their stage's input and output. The stages always run, so there's nothing to warm up.
- The **DC blocker**, a 5 Hz one-pole high pass on the wet signal and on by default, removes the offset that low bit depths and mid-rise leave, which would otherwise thump when the mix changes or the plugin is bypassed.
- The rate needs no fade: the hold only ever changes on a new sample.

At **0 % mix** the output is the dry input times the output gain: bit for bit at 0 dB, whatever the other stages do. The wet chain keeps running, so turning the mix back up is smooth.

## Consequences

- `bit_depth_change_crossfades_instead_of_jumping`, `switches_fade` and `no_mix_is_bit_exact_dry` check these. A new switch should fade the same way and join `switches_fade`.
- The quantizer mode and dither switches don't fade: they're rarely changed, and the step is at most one level.
