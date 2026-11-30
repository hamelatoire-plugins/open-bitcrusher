---
status: accepted (built)
---

# Sample-rate reduction is a sample-and-hold on a counter in host samples

The reduced rate is a hold period `P` in host samples, at least 1. In the **Factor** mode the knob is `P` itself (1× to 64×). In the **Hz** mode `P = host rate / target`, so 8 kHz sounds the same at 44.1, 48 or 96 kHz. A countdown in f64 loses one per host sample; when it reaches zero the current input is taken and `P` is added back. A whole `P` holds every sample for exactly `P` samples; a fractional one alternates between the two whole lengths around it and keeps the right average rate (8 kHz at 44.1 kHz holds 5 or 6 samples, 5.5125 on average).

**Jitter** varies each hold's length at random, up to ±50 % at 100 %, around the same average, like a wobbly converter clock. Both channels share one clock, so the stereo image holds.

The held value isn't interpolated between host samples: the aliasing and uneven steps that brings are the sound people reach for. The filters ([ADR 0005](0005-filters-follow-the-reduced-rate.md)) tame it for those who don't want it.

## Considered Options

- **A phase accumulator from 0 to 1:** it adds `1/P` per sample, which isn't exact in binary for most `P`, so a whole factor would now and then hold one sample too few or too many.
- **Resampling with band-limited interpolation:** a clean downsampler, not a bitcrusher.

## Consequences

- `hold_lasts_the_factor` and `hold_follows_a_target_rate_at_any_host_rate` check the run lengths at host rates from 44.1 to 192 kHz; `jitter_varies_the_hold_around_the_same_rate` checks the jitter keeps the average.
- A sudden drop of the period never leaves a backlog: the countdown restarts from the new period.
