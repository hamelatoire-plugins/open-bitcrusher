---
status: accepted (built)
---

# The waveform and the meters come from the audio thread through atomics

The editor shows a scrolling waveform of the input after the drive against the crushed signal before the mix, with the quantizer's levels drawn behind them up to 6 bits, plus peak meters for the input and the output. While the editor is open, `process` writes each sample's channel average of both signals into a ring of 32768 `AtomicF32`s, bumps a write counter, and raises the shared peaks. Nothing is allocated or locked on the audio thread.

Each frame the editor copies the last 256 to 16384 samples. **Sync** moves the view back to a rising zero crossing of the input, at most one view's width back, so a steady tone stands still; **Freeze** stops copying. While there's room for every sample, the crushed trace is drawn as steps; otherwise both traces are drawn as a min–max band per pixel column.

## Considered Options

- **A lock-free queue of blocks:** exact, but the editor only needs the latest few thousand samples, and a torn read of one sample is invisible.

## Consequences

- A read can mix samples from two audio buffers at the edge of the view: a one-frame visual glitch at most.
- Nothing is measured while the window is closed.
