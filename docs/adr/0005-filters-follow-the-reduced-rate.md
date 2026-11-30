---
status: accepted (built)
---

# The anti-alias and smoothing filters follow the reduced rate

Two optional low-pass filters sit around the sample-and-hold. Both are fourth-order Butterworth (24 dB per octave) with the cutoff at 0.45 × the reduced rate, just under its Nyquist frequency, and never above 0.45 × the host rate:

- **Anti-alias**, before the hold: removes what would fold back below the reduced Nyquist frequency, for a darker, cleaner "low sample rate" sound.
- **Smooth**, after the quantizer: rounds off the held steps and the images above the reduced Nyquist frequency, like a converter's reconstruction filter.

Each is two topology-preserving-transform state-variable filters, whose cutoff can move every sample while the rate knob turns, without zipper noise or instability. Both always run, so their state stays warm, and the switches fade between the filtered and unfiltered signal ([ADR 0007](0007-nothing-clicks.md)).

## Considered Options

- **Direct-form biquads:** cheaper per sample, but they misbehave when their coefficients move quickly.
- **Fixed cutoffs:** simpler, but they'd either cut too much at high rates or let aliasing through at low ones.

## Consequences

- `filters_tame_aliasing` checks that a 15 kHz tone held at 8 kHz, which aliases to 1 kHz, drops by over 40 dB with the anti-alias filter on.
- With jitter, the cutoff follows the average period.
