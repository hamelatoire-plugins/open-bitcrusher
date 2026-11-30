---
status: accepted (built)
---

# The quantizer's grid: 2^n levels over full scale, mid-tread or mid-rise

At `n` bits the quantizer has exactly `2^n` levels over -1..1, with a step `q = 2 / 2^n`, like an `n`-bit converter fed a full-scale signal. Anything louder is clamped to the outermost level, so the drive knob also hard-clips. The work is done in f64 so 24 bits stays exact.

Two placements are offered:

- **Mid-tread** (the default): levels at `k·q` for `k = -2^(n-1) … 2^(n-1)-1`, as in two's complement. Zero is a level, so silence stays silent, and -1 is a level while +1 isn't. At 1 bit the levels are -1 and 0.
- **Mid-rise**: levels at `(k + ½)·q` for the same `k`, symmetric around zero with no zero level. At 1 bit the levels are ±0.5: any signal becomes a square wave, and silence sits half a step off zero, which the DC blocker removes ([ADR 0007](0007-nothing-clicks.md)).

The bit depth is continuous from 1 to 24. With **Fractional** off it's rounded to a whole number, and the editor's knob moves in whole bits. With it on, `2^bits` needn't be a whole number: the step is still `2 / 2^bits`, and the levels are the multiples that fit inside -1..1, so the sound moves smoothly between the whole bit depths.

## Considered Options

- **`2^n - 1` steps, symmetric with a zero level:** neat on paper, but that isn't how converters work, and it gives `2^n - 1` levels, not `2^n`.
- **Fractional bits as a crossfade between the two whole bit depths around them:** smooth too, but it sounds like two grids at once rather than one coarser or finer grid.

## Consequences

- `whole_bit_depths_give_exactly_two_to_the_n_levels` checks the level count at 1 to 12 bits in both modes, in the quantizer alone and through the whole effect.
- -0.0 is turned into 0.0, so silence counts as one level.
- With Fractional off, the host still shows the parameter's unrounded value (for example after automation); the editor shows the bit depth in use.
