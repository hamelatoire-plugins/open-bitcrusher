---
status: accepted
---

# An optional steep anti-alias, and why the clean-lows split isn't here

Ported from Open Bass Pedalboard's ADR 0048, which measured the bitcrusher it copied from this repository (`crusher.rs`, `quantize.rs` and `filter.rs` were still identical). It found three things; this ADR says what each means here.

## The steep anti-alias: adopted, as an option

The anti-alias filter is a 4th-order Butterworth at 0.45 of the reduced rate (ADR 0005). The pedalboard measured a 4.7 kHz tone held at 6 kHz folding to 1.3 kHz at about -21 dB with it, and at about -61 dB with an extra 8th-order Butterworth at the same cutoff ahead of it. The cost is top end just under the cutoff, which is part of a crusher's character, so it is a choice, not a default.

- A new switch, **Steep** (`steep-filter`, "Steep Anti-alias"), off by default, in the advanced view beside Anti-alias. It is only heard with Anti-alias on, so it is a modifier of that filter rather than a filter of its own. Saved sessions and the factory presets sound as before.
- `filter.rs` gains `SteepLowPass`, four of the same Simper SVF sections with the 8th-order Butterworth Qs, so its cutoff follows the rate knob every sample without zipper noise.
- `crusher.rs` runs it ahead of the 4th-order filter, at the same cutoff, and fades it in and out like every switch (ADR 0007; it is in `switches_fade`). It always runs, so switching it on doesn't start from stale state. The dry path is untouched, so `no_mix_is_bit_exact_dry` still holds with it on.
- `the_steep_filter_cuts_the_alias_further` measures the same 4.7 kHz case: it asks for at least 30 dB more than the anti-alias alone.

`Settings::steep_filter` defaults to false, so the pedalboard can copy `crusher.rs` and `filter.rs` back unchanged in use, and replace its own four alias biquads with `steep_filter: s.alias`: the filter is the same order and cutoff, ahead of the same 4th-order one.

CPU: four more SVF sections per channel, always run. Latency: none.

## The clean-lows split: not adopted

The pedalboard's main finding was that its **Lows** control, a 2nd-order subtractive split at 200 Hz, leaked the bass into the crushed band, and a 4th-order Linkwitz-Riley split fixed it. Open Bitcrusher has no split and no Lows control, so there is no leak to fix. Adding one would be a new feature voiced for bass, and it doesn't fit this plugin's rules: the 4th-order split shifts the phase of the clean band, so the pedalboard had to take its dry signal from the split's allpass to stop a partial mix combing the fundamental. Here that would put a stage on the dry path and break "no mix is dry, bit for bit". A general-purpose plugin can leave the low end to a parallel bus.

## The decays: nothing to change

The pedalboard found that the mid-tread quantizer cuts a decaying note to exact zero at half a step, and that mid-rise or dither turn the cut into a steady floor. Open Bitcrusher already offers both (the Quantize and Dither switches), so the user already has that choice.

## Not verified

Listening. The tests check levels, not how it sounds.
