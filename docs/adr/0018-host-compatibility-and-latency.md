---
status: accepted
---

# Host compatibility: no latency, block-size independence, and validators in CI

Ported from Open Bass Pedalboard's ADRs 0069 and 0078 and its block-size fix (pedalboard commit 0483263).

## Latency

CLAP 1.2 allows `clap_host_latency::changed()` only inside `activate()`, and nice-plug (at `93940e8`) reports a change from wherever the plugin makes it. The pedalboard failed clap-validator when a footswitch changed its latency. Open Bitcrusher has **no latency**: every stage is causal and runs one sample at a time, so it reports none, and nothing can change it. `the_plugin_never_reports_a_latency` (`src/host_tests.rs`) fails if `lib.rs` ever reports one, pointing here. If latency is ever added, report it from `activate()` only, never from a parameter or a switch.

## Block size

The pedalboard's output depended on how the host cut its blocks, because a pending change was made at the end of an internal chunk. Open Bitcrusher has no chunks: `process` steps every smoother and runs `Crusher::process` once per sample, and nothing is decided per block. So there was nothing to fix; the tests now pin it. `src/host_tests.rs` drives the real parameters and smoothers the way `process` does, with every path on (fractional bits, TPDF dither, the Hz rate with jitter, every filter, a partial mix) and the knobs sweeping, and checks that host blocks of 1, 7, 64, 100, 441, 480, 512, 1024 and 4096 frames give **exactly** the same output as one block, in stereo and mono and at 44.1, 48, 88.2, 96 and 192 kHz. It also checks that the session state round-trips, that the parameter ids are unique, and that every saved id is still there.

Parameter changes from the host still land at the start of a block (the plugin doesn't ask for sample-accurate automation), as in any nice-plug plugin; that is the host's timing, not the plugin's.

## Validators

A new `validate` job in `.github/workflows/build.yml` runs `clap-validator` 0.4.1 on the CLAP bundle on Windows and Linux, and `pluginval` v1.0.4 at strictness 5 on the VST3 bundle on Windows, both pinned, as the pedalboard does. It is not in the ruleset and has `continue-on-error`, so a failure shows on the pull request without blocking a merge. The three required job names are unchanged, and `auval` stays in the macOS job.

## Not verified

The hand-run host matrix of the pedalboard's ADR 0069 (Logic, Reaper, Bitwig, Live, FL Studio, Cubase, Studio One) has not been run for this plugin.
