//! Host compatibility checks (ADR 0018). Test-only: nothing here is built into the plugin.
//!
//! Each run copies the way `BitcrusherPlugin::process` drives the crusher: the parameters'
//! smoothers move one step per sample, and each sample goes through `Crusher::process` with
//! those settings. Hosts cut the same audio into blocks of any size, and offline bounces use
//! other sizes than real-time playback, so the output must not depend on where the blocks fall.

use crate::crusher::{Crusher, Settings};
use crate::BitcrusherParams;
use nice_plug::prelude::*;

const SR: f32 = 48_000.0;

type Frame = [f32; 2];

/// One second of a decaying chord with a noise burst on each beat, the right channel a little
/// different so the stereo paths are not identical.
fn input(frames: usize, sr: f32) -> Vec<Frame> {
    use std::f32::consts::TAU;
    let beat = (sr / 2.0) as usize;
    let mut seed = 7u32;
    (0..frames)
        .map(|n| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed >> 8) as f32 / (1u32 << 24) as f32 * 2.0 - 1.0;
            let t = n as f32 / sr;
            let hit = (-((n % beat) as f32 / sr) / 0.03).exp() * noise;
            let tone = (TAU * 220.0 * t).sin()
                + 0.5 * (TAU * 330.0 * t).sin()
                + 0.3 * (TAU * 5_100.0 * t).sin();
            let env = (-t / 0.8).exp();
            [0.4 * env * tone + 0.2 * hit, 0.35 * env * tone + 0.25 * hit]
        })
        .collect()
}

/// Sets a parameter the way a host does, and starts its smoother towards the new value.
fn set_plain<P: Param>(param: &P, value: P::Plain) {
    // SAFETY: the parameter outlives the call, and nothing else reads it meanwhile.
    unsafe {
        param
            .as_ptr()
            ._internal_set_normalized_value(param.preview_normalized(value))
    };
}

/// Every path the host can reach: fractional bits, dither, the Hz rate mode with jitter, every
/// filter, drive and a partial mix.
fn busy() -> BitcrusherParams {
    let params = BitcrusherParams::default();
    set_plain(&params.fractional, true);
    set_plain(&params.dither, crate::crusher::Dither::Tpdf);
    set_plain(&params.rate_mode, crate::crusher::RateMode::Hertz);
    set_plain(&params.pre_filter, true);
    set_plain(&params.steep_filter, true);
    set_plain(&params.post_filter, true);
    params
}

/// Moves the knobs to new values, so their smoothers sweep during the run, as an automation
/// lane or a knob turned at the start of playback would.
fn sweep(params: &BitcrusherParams, sr: f32) {
    let moves: [(&FloatParam, f32); 6] = [
        (&params.drive, 9.0),
        (&params.bits, 5.3),
        (&params.rate, 6_300.0),
        (&params.jitter, 0.4),
        (&params.mix, 0.7),
        (&params.output, -3.0),
    ];
    for (param, value) in moves {
        set_plain(param, value);
        param.smoothed.set_target(sr, param.value());
    }
}

/// Runs `input` the way the plugin does, `host_block` frames per host call.
fn run_as_host(input: &[Frame], channels: usize, host_block: usize, sr: f32) -> Vec<Frame> {
    let params = busy();
    let mut crusher = Crusher::new(sr, &params.settings(sr));
    sweep(&params, sr);
    let mut out = input.to_vec();
    for block in out.chunks_mut(host_block) {
        for frame in block {
            let settings: Settings = params.next_settings(sr);
            crusher.process(&settings, &mut frame[..channels]);
        }
    }
    out
}

/// The largest sample difference between two runs, over every channel.
fn max_diff(a: &[Frame], b: &[Frame]) -> f32 {
    a.iter()
        .zip(b)
        .flat_map(|(x, y)| (0..2).map(move |c| (x[c] - y[c]).abs()))
        .fold(0.0, f32::max)
}

/// The output must not depend on the host's block size (ADR 0018).
#[test]
fn block_size_does_not_change_the_output() {
    let input = input(SR as usize, SR);
    let reference = run_as_host(&input, 2, input.len(), SR);
    assert!(reference.iter().flatten().any(|x| x.abs() > 0.01));
    for host_block in [1usize, 7, 64, 100, 441, 480, 512, 1024, 4096] {
        let out = run_as_host(&input, 2, host_block, SR);
        assert_eq!(max_diff(&reference, &out), 0.0, "host block {host_block}");
    }
}

/// Mono, the plugin's second layout, gives the same answer at any block size.
#[test]
fn block_size_does_not_change_the_mono_output() {
    let input: Vec<Frame> = input(SR as usize / 2, SR)
        .into_iter()
        .map(|f| [f[0], 0.0])
        .collect();
    let reference = run_as_host(&input, 1, input.len(), SR);
    for host_block in [1usize, 64, 441, 512] {
        let out = run_as_host(&input, 1, host_block, SR);
        assert_eq!(
            max_diff(&reference, &out),
            0.0,
            "mono host block {host_block}"
        );
    }
}

/// Hosts run at 44.1, 48, 88.2, 96 and 192 kHz. Each rate must stay finite and audible, and the
/// block size must not matter at any of them.
#[test]
fn every_common_sample_rate_is_finite_and_block_size_independent() {
    for sr in [44_100.0f32, 48_000.0, 88_200.0, 96_000.0, 192_000.0] {
        let input = input(sr as usize / 2, sr);
        let reference = run_as_host(&input, 2, input.len(), sr);
        let finite = reference.iter().flatten().all(|x| x.is_finite());
        let rms =
            (reference.iter().map(|f| f[0] * f[0]).sum::<f32>() / reference.len() as f32).sqrt();
        assert!(finite && rms > 0.01, "{sr} Hz: finite {finite}, rms {rms}");
        let out = run_as_host(&input, 2, 480, sr);
        assert_eq!(max_diff(&reference, &out), 0.0, "{sr} Hz, host block 480");
    }
}

/// The plugin has no latency, so it reports none and nothing can change it (ADR 0018). CLAP 1.2
/// allows a latency change only inside `activate()`, and nice-plug reports one from anywhere, so
/// a call outside `activate()` would fail clap-validator. If latency is ever added, report it
/// from `activate()` only and never from a parameter.
#[test]
fn the_plugin_never_reports_a_latency() {
    let source = include_str!("lib.rs");
    let call = ["set_latency", "_samples("].concat();
    assert!(
        !source.contains(&call),
        "lib.rs reports a latency: see ADR 0018"
    );
}

/// The host saves the parameters and the persisted fields as a session, and restores them into a
/// fresh instance. Every field must come back as it was saved, and every id must be unique.
#[test]
fn the_session_state_round_trips() {
    use std::sync::atomic::Ordering;

    let params = BitcrusherParams::default();
    params.advanced_view.store(true, Ordering::Relaxed);
    *params.user_preset.write().unwrap() = "My Crunch".to_owned();
    let saved = params.serialize_fields();
    let restored = BitcrusherParams::default();
    restored.deserialize_fields(&saved);
    assert!(restored.advanced_view.load(Ordering::Relaxed));
    assert_eq!(*restored.user_preset.read().unwrap(), "My Crunch");
    let map = params.param_map();
    let mut ids: Vec<_> = map.iter().map(|(id, _, _)| id.clone()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), map.len());
}

/// The saved parameter ids are permanent (AGENTS.md): this list only grows.
#[test]
fn the_saved_ids_are_all_still_there() {
    let params = BitcrusherParams::default();
    let map = params.param_map();
    for id in [
        "drive",
        "bits",
        "fractional",
        "quantize",
        "dither",
        "rate-mode",
        "downsample",
        "rate",
        "jitter",
        "pre-filter",
        "steep-filter",
        "post-filter",
        "dc-blocker",
        "mix",
        "output",
    ] {
        assert!(map.iter().any(|(i, _, _)| i == id), "{id} is missing");
    }
}
