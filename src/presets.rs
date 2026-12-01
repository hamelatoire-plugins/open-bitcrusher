//! The factory presets (ADR 0013).
//!
//! A preset is a list of parameter values by ID, in plain units (switches 0 or 1, choices by
//! their index). Any parameter a preset leaves out goes back to its default, so applying a
//! preset always lands on the same sound. The editor applies them through the host like any
//! other knob move, so they're undoable and automatable, and it shows a preset's name for as
//! long as every parameter still matches it.

use nice_plug::context::gui::GuiContext;
use nice_plug::prelude::*;

pub struct Preset {
    pub name: &'static str,
    pub description: &'static str,
    pub values: &'static [(&'static str, f32)],
}

// Choice indices: quantize 0 = mid-tread, 1 = mid-rise; dither 0 = off, 1 = TPDF;
// rate-mode 0 = factor, 1 = Hz.
pub const PRESETS: [Preset; 12] = [
    Preset {
        name: "Light Grit",
        description: "12 bits at half the rate: a touch of edge that sits behind the mix",
        values: &[("bits", 12.0), ("downsample", 2.0)],
    },
    Preset {
        name: "Vintage Sampler",
        description: "A 12-bit sampler at 26 kHz, filtered like the old hardware so it stays warm",
        values: &[
            ("bits", 12.0),
            ("rate-mode", 1.0),
            ("rate", 26_000.0),
            ("pre-filter", 1.0),
            ("post-filter", 1.0),
        ],
    },
    Preset {
        name: "Home Console",
        description: "8 bits at 22 kHz with every alias left in: bright, buzzy game-machine sound",
        values: &[("bits", 8.0), ("rate-mode", 1.0), ("rate", 22_000.0)],
    },
    Preset {
        name: "Telephone Line",
        description:
            "8 bits at 8 kHz, band-limited and pushed a little, like a voice down the line",
        values: &[
            ("drive", 3.0),
            ("bits", 8.0),
            ("rate-mode", 1.0),
            ("rate", 8_000.0),
            ("pre-filter", 1.0),
            ("post-filter", 1.0),
        ],
    },
    Preset {
        name: "Toy Keyboard",
        description: "6 bits at 11 kHz on an unsteady clock, like a cheap battery-powered keyboard",
        values: &[
            ("bits", 6.0),
            ("rate-mode", 1.0),
            ("rate", 11_000.0),
            ("jitter", 0.15),
        ],
    },
    Preset {
        name: "Wobbly Clock",
        description:
            "10 bits, held six samples at a time on a clock that drifts all over the place",
        values: &[("bits", 10.0), ("downsample", 6.0), ("jitter", 0.6)],
    },
    Preset {
        name: "Clean Decimate",
        description:
            "Full bit depth, an eighth of the rate, with both filters: duller, not dirtier",
        values: &[
            ("bits", 24.0),
            ("downsample", 8.0),
            ("pre-filter", 1.0),
            ("post-filter", 1.0),
        ],
    },
    Preset {
        name: "Alias Shimmer",
        description: "Full bit depth held 16 samples with no filters: pure, metallic aliasing",
        values: &[("bits", 24.0), ("downsample", 16.0)],
    },
    Preset {
        name: "Noisy Converter",
        description: "6 bits with TPDF dither at the full rate: grit turns into a steady hiss",
        values: &[("bits", 6.0), ("dither", 1.0), ("downsample", 1.0)],
    },
    Preset {
        name: "Fractional Crunch",
        description: "4.5 bits between whole steps, driven and held three samples",
        values: &[
            ("drive", 6.0),
            ("bits", 4.5),
            ("fractional", 1.0),
            ("downsample", 3.0),
        ],
    },
    Preset {
        name: "One-Bit Fuzz",
        description: "A single mid-rise bit at the full rate: everything becomes a square wave",
        values: &[
            ("drive", 6.0),
            ("bits", 1.0),
            ("quantize", 1.0),
            ("downsample", 1.0),
        ],
    },
    Preset {
        name: "Total Wreck",
        description: "2 bits held 32 samples on a jittery clock, driven hard: barely recognisable",
        values: &[
            ("drive", 12.0),
            ("bits", 2.0),
            ("quantize", 1.0),
            ("downsample", 32.0),
            ("jitter", 0.3),
        ],
    },
];

/// The parameters a preset doesn't set itself: the global ones, which stay where the user
/// put them.
pub const KEPT: [&str; 2] = ["mix", "output"];

impl Preset {
    /// The normalized value this preset gives the parameter, or `None` for one it keeps.
    ///
    /// # Safety
    ///
    /// `param` must point into parameters that are still alive.
    pub unsafe fn target(&self, id: &str, param: ParamPtr) -> Option<f32> {
        if KEPT.contains(&id) {
            return None;
        }
        unsafe {
            Some(match self.values.iter().find(|(i, _)| *i == id) {
                Some(&(_, plain)) => param.preview_normalized(plain),
                None => param.default_normalized_value(),
            })
        }
    }

    /// Whether every parameter matches this preset.
    pub fn matches(&self, params: &dyn Params) -> bool {
        params.param_map().into_iter().all(|(id, ptr, _)| unsafe {
            self.target(&id, ptr)
                .is_none_or(|t| (ptr.unmodulated_normalized_value() - t).abs() < 1e-4)
        })
    }

    /// Sets every parameter through the host, as one gesture per parameter.
    pub fn apply(&self, params: &dyn Params, gui: &GuiContext) {
        for (id, ptr, _) in params.param_map() {
            unsafe {
                if let Some(t) = self.target(&id, ptr) {
                    gui.raw_begin_set_parameter(ptr);
                    gui.raw_set_parameter_normalized(ptr, t);
                    gui.raw_end_set_parameter(ptr);
                }
            }
        }
    }
}

/// The preset the parameters match, if any.
pub fn current(params: &dyn Params) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.matches(params))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BitcrusherParams;

    /// Sets every parameter the way the editor's `apply` would, without a host.
    fn load(params: &BitcrusherParams, preset: &Preset) {
        for (id, ptr, _) in params.param_map() {
            unsafe {
                if let Some(t) = preset.target(&id, ptr) {
                    ptr._internal_set_normalized_value(t);
                }
            }
        }
    }

    fn set_plain<P: Param>(param: &P, plain: P::Plain) {
        let ptr = param.as_ptr();
        unsafe { ptr._internal_set_normalized_value(param.preview_normalized(plain)) };
    }

    #[test]
    fn presets_name_real_parameters_in_range() {
        let params = BitcrusherParams::default();
        let map = params.param_map();
        let mut names: Vec<_> = PRESETS.iter().map(|p| p.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), PRESETS.len(), "preset names must be unique");
        for preset in &PRESETS {
            for &(id, plain) in preset.values {
                assert!(!KEPT.contains(&id), "{}: {id} is kept", preset.name);
                let (_, ptr, _) = map
                    .iter()
                    .find(|(i, _, _)| i == id)
                    .unwrap_or_else(|| panic!("{}: no parameter {id}", preset.name));
                let back = unsafe { ptr.preview_plain(ptr.preview_normalized(plain)) };
                assert!(
                    (back - plain).abs() <= plain.abs() * 1e-3 + 1e-3,
                    "{}: {id} = {plain} comes back as {back}",
                    preset.name
                );
            }
        }
    }

    #[test]
    fn nan_free_through_every_preset() {
        for preset in &PRESETS {
            let params = BitcrusherParams::default();
            load(&params, preset);
            let settings = params.settings(48_000.0);
            let mut crusher = crate::crusher::Crusher::new(48_000.0, &settings);
            let mut heard = false;
            for i in 0..48_000 {
                let x = 0.8 * (i as f32 * 2.0 * std::f32::consts::PI * 220.0 / 48_000.0).sin();
                let mut frame = [x, -x];
                crusher.process(&settings, &mut frame);
                assert!(frame.iter().all(|v| v.is_finite()), "{}", preset.name);
                heard |= frame.iter().any(|&v| v != 0.0);
            }
            assert!(heard, "{} is silent", preset.name);
        }
    }

    #[test]
    fn applying_a_preset_sets_its_parameters() {
        let params = BitcrusherParams::default();
        let preset = PRESETS.iter().find(|p| p.name == "Telephone Line").unwrap();
        set_plain(&params.jitter, 0.8);
        set_plain(&params.output, -6.0);
        load(&params, preset);
        assert_eq!(params.bits.value(), 8.0);
        assert_eq!(params.rate_mode.value(), crate::crusher::RateMode::Hertz);
        assert!((params.rate.value() - 8_000.0).abs() < 1.0);
        assert!(params.pre_filter.value() && params.post_filter.value());
        assert_eq!(params.drive.value(), 3.0);
        // Left out, so back to its default.
        assert_eq!(params.jitter.value(), 0.0);
        // Kept where the user put it.
        assert_eq!(params.output.value(), -6.0);
    }

    #[test]
    fn an_applied_preset_is_recognised_until_a_knob_moves() {
        let params = BitcrusherParams::default();
        assert!(current(&params).is_none());
        for preset in &PRESETS {
            load(&params, preset);
            assert_eq!(current(&params).map(|p| p.name), Some(preset.name));
            // The global controls don't count.
            set_plain(&params.mix, 0.3);
            set_plain(&params.output, -3.0);
            assert_eq!(current(&params).map(|p| p.name), Some(preset.name));
        }
        set_plain(&params.jitter, 0.99);
        assert!(current(&params).is_none());
    }
}
