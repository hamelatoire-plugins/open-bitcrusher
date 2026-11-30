---
status: accepted (built)
---

# Dither is TPDF of one step, without noise shaping

The **Dither** switch adds triangular (TPDF) noise of ±1 step, the sum of two uniform values in ±½ step, to each held sample before the quantizer. It's drawn once per held sample, so the hold stays flat. TPDF of that size makes the quantization error's mean and variance independent of the signal: the gritty, signal-following distortion turns into steady hiss, and a signal smaller than a step still comes through on average.

There's no noise shaping. At the bit depths a bitcrusher is used at, shaping would push a lot of noise into the audible top end and change the character rather than hide it, and an error-feedback loop at 2 or 3 bits easily runs away.

The noise comes from a deterministic xorshift generator, one per channel with its own seed, so tests and renders repeat exactly.

## Consequences

- `dither_is_zero_mean` checks that a constant between two levels averages back to its own value with dither (without, it always lands on one level), in both quantizer modes, and that dithered silence averages to zero. `noise_is_zero_mean_and_bounded` checks the generator.
