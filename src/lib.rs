use nice_plug::prelude::*;
use nice_plug_egui::EguiEditorState;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

pub mod accessibility;
pub mod crusher;
mod editor;
pub mod filter;
#[cfg(test)]
mod host_tests;
pub mod presets;
pub mod quantize;
pub mod update_check;
pub mod user_presets;

use crusher::{period_for_hz, Crusher, Dither, PeakMeter, RateMode, Settings, Tap};
use quantize::{QuantizeMode, MAX_BITS, MIN_BITS};

pub const DRIVE_MIN_DB: f32 = -12.0;
pub const DRIVE_MAX_DB: f32 = 24.0;
pub const OUTPUT_MIN_DB: f32 = -36.0;
pub const OUTPUT_MAX_DB: f32 = 12.0;
pub const MAX_FACTOR: f32 = 64.0;
pub const MIN_RATE_HZ: f32 = 50.0;
pub const MAX_RATE_HZ: f32 = 48_000.0;

/// How many samples of the signal the display keeps: enough for its widest view.
pub const SCOPE_LEN: usize = 1 << 15;

/// The last `SCOPE_LEN` samples of what goes into the crusher and what comes out, written by
/// the audio thread while the editor is open.
pub struct Scope {
    pub input: Box<[AtomicF32]>,
    pub crushed: Box<[AtomicF32]>,
    /// How many samples have been written so far. The newest is at `(written - 1) % SCOPE_LEN`.
    pub written: AtomicUsize,
}

impl Scope {
    fn new() -> Self {
        let buffer = || (0..SCOPE_LEN).map(|_| AtomicF32::new(0.0)).collect();
        Self {
            input: buffer(),
            crushed: buffer(),
            written: AtomicUsize::new(0),
        }
    }
}

/// What the audio thread hands to the editor.
pub struct Shared {
    /// The highest absolute input and output samples of L and R since the editor last took them.
    pub input_peaks: [AtomicF32; 2],
    pub output_peaks: [AtomicF32; 2],
    pub scope: Scope,
}

pub struct BitcrusherPlugin {
    params: Arc<BitcrusherParams>,
    editor_state: Arc<EguiEditorState>,
    shared: Arc<Shared>,
    /// Created in `activate()`, once the sample rate is known.
    crusher: Option<Crusher>,
    input_meter: PeakMeter,
    output_meter: PeakMeter,
}

#[derive(Params)]
pub struct BitcrusherParams {
    /// Whether the editor shows every control or only the main ones (ADR 0014). Saved with
    /// the session but not a parameter: it changes nothing in the sound.
    #[persist = "advanced_view"]
    pub advanced_view: Arc<AtomicBool>,
    /// The name of the user preset last selected in the menu (ADR 0015). Saved with the session.
    #[persist = "user-preset"]
    pub user_preset: Arc<RwLock<String>>,
    /// The gain before the crusher, in dB.
    #[id = "drive"]
    pub drive: FloatParam,
    /// From 1 to 24 bits.
    #[id = "bits"]
    pub bits: FloatParam,
    /// Whether the bit depth may fall between whole bits.
    #[id = "fractional"]
    pub fractional: BoolParam,
    #[id = "quantize"]
    pub quantize: EnumParam<QuantizeMode>,
    #[id = "dither"]
    pub dither: EnumParam<Dither>,
    #[id = "rate-mode"]
    pub rate_mode: EnumParam<RateMode>,
    /// How many host samples each held sample lasts, in the Factor rate mode.
    #[id = "downsample"]
    pub downsample: FloatParam,
    /// The reduced sample rate, in the Hz rate mode.
    #[id = "rate"]
    pub rate: FloatParam,
    /// From 0 to 1.
    #[id = "jitter"]
    pub jitter: FloatParam,
    #[id = "pre-filter"]
    pub pre_filter: BoolParam,
    /// An eighth-order low pass ahead of the anti-alias filter (ADR 0021).
    #[id = "steep-filter"]
    pub steep_filter: BoolParam,
    #[id = "post-filter"]
    pub post_filter: BoolParam,
    #[id = "dc-blocker"]
    pub dc_blocker: BoolParam,
    /// From 0 (dry) to 1 (wet).
    #[id = "mix"]
    pub mix: FloatParam,
    /// The gain after the mix, in dB.
    #[id = "output"]
    pub output: FloatParam,
}

fn db_to_string(db: f32) -> String {
    if db.abs() < 0.05 {
        "0.0 dB".to_owned()
    } else {
        format!("{db:+.1} dB")
    }
}

fn string_to_db(text: &str) -> Option<f32> {
    text.trim().trim_end_matches("dB").trim().parse().ok()
}

pub fn bits_to_string(bits: f32) -> String {
    if (bits - bits.round()).abs() < 0.005 {
        format!("{:.0} bit", bits.round())
    } else {
        format!("{bits:.2} bit")
    }
}

fn string_to_bits(text: &str) -> Option<f32> {
    let text = text
        .trim()
        .trim_end_matches('s')
        .trim_end_matches("bit")
        .trim();
    text.parse::<f32>()
        .ok()
        .map(|b| b.clamp(MIN_BITS, MAX_BITS))
}

fn factor_to_string(factor: f32) -> String {
    if factor < 9.95 {
        format!("{factor:.1}x")
    } else {
        format!("{factor:.0}x")
    }
}

fn string_to_factor(text: &str) -> Option<f32> {
    let text = text.trim().trim_end_matches(['x', 'X']).trim();
    text.parse::<f32>().ok().map(|f| f.clamp(1.0, MAX_FACTOR))
}

impl Default for BitcrusherParams {
    fn default() -> Self {
        Self {
            advanced_view: Arc::new(AtomicBool::new(false)),
            user_preset: Arc::new(RwLock::new(String::new())),
            drive: FloatParam::new(
                "Drive",
                0.0,
                FloatRange::Linear {
                    min: DRIVE_MIN_DB,
                    max: DRIVE_MAX_DB,
                },
            )
            .with_step_size(0.1)
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_value_to_string(Arc::new(db_to_string))
            .with_string_to_value(Arc::new(string_to_db)),
            bits: FloatParam::new(
                "Bit Depth",
                8.0,
                FloatRange::Linear {
                    min: MIN_BITS,
                    max: MAX_BITS,
                },
            )
            .with_step_size(0.01)
            .with_smoother(SmoothingStyle::Linear(30.0))
            .with_value_to_string(Arc::new(bits_to_string))
            .with_string_to_value(Arc::new(string_to_bits)),
            fractional: BoolParam::new("Fractional Bits", false),
            quantize: EnumParam::new("Quantize", QuantizeMode::MidTread),
            dither: EnumParam::new("Dither", Dither::Off),
            rate_mode: EnumParam::new("Rate Mode", RateMode::Factor),
            downsample: FloatParam::new(
                "Downsample",
                4.0,
                FloatRange::Skewed {
                    min: 1.0,
                    max: MAX_FACTOR,
                    factor: FloatRange::skew_factor(-1.5),
                },
            )
            .with_step_size(0.01)
            .with_smoother(SmoothingStyle::Logarithmic(30.0))
            .with_value_to_string(Arc::new(factor_to_string))
            .with_string_to_value(Arc::new(string_to_factor)),
            rate: FloatParam::new(
                "Rate",
                8_000.0,
                FloatRange::Skewed {
                    min: MIN_RATE_HZ,
                    max: MAX_RATE_HZ,
                    factor: FloatRange::skew_factor(-2.0),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(30.0))
            .with_value_to_string(formatters::v2s_f32_hz_then_khz(1))
            .with_string_to_value(formatters::s2v_f32_hz_then_khz()),
            jitter: FloatParam::new("Jitter", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_smoother(SmoothingStyle::Linear(20.0))
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            pre_filter: BoolParam::new("Anti-alias Filter", false),
            steep_filter: BoolParam::new("Steep Anti-alias", false),
            post_filter: BoolParam::new("Smoothing Filter", false),
            dc_blocker: BoolParam::new("DC Blocker", true),
            mix: FloatParam::new("Mix", 1.0, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_smoother(SmoothingStyle::Linear(20.0))
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),
            output: FloatParam::new(
                "Output",
                0.0,
                FloatRange::Linear {
                    min: OUTPUT_MIN_DB,
                    max: OUTPUT_MAX_DB,
                },
            )
            .with_step_size(0.1)
            .with_smoother(SmoothingStyle::Linear(20.0))
            .with_value_to_string(Arc::new(db_to_string))
            .with_string_to_value(Arc::new(string_to_db)),
        }
    }
}

impl BitcrusherParams {
    /// The names of the controls only the advanced view shows that are away from their
    /// defaults, so the simple view can say that something it hides is shaping the sound.
    pub fn hidden_changes(&self) -> Vec<&'static str> {
        fn changed<P: Param>(param: &P) -> bool {
            param.unmodulated_normalized_value() != param.default_normalized_value()
        }
        [
            ("Jitter", changed(&self.jitter)),
            ("Rate mode", changed(&self.rate_mode)),
            ("Fractional", changed(&self.fractional)),
            ("Quantizer", changed(&self.quantize)),
            ("Dither", changed(&self.dither)),
            ("Anti-alias", changed(&self.pre_filter)),
            ("Steep", changed(&self.steep_filter)),
            ("Smooth", changed(&self.post_filter)),
            ("DC blocker", changed(&self.dc_blocker)),
        ]
        .into_iter()
        .filter_map(|(name, changed)| changed.then_some(name))
        .collect()
    }

    /// The hold period for the rate knobs' values at `sample_rate`.
    fn period(&self, downsample: f32, rate_hz: f32, sample_rate: f32) -> f64 {
        match self.rate_mode.value() {
            RateMode::Factor => (downsample as f64).max(1.0),
            RateMode::Hertz => period_for_hz(rate_hz as f64, sample_rate as f64),
        }
    }

    /// The settings at the knobs' targets, without smoothing.
    fn settings(&self, sample_rate: f32) -> Settings {
        Settings {
            drive: util::db_to_gain(self.drive.value()),
            bits: self.bits.value(),
            fractional: self.fractional.value(),
            mode: self.quantize.value(),
            dither: self.dither.value() == Dither::Tpdf,
            period: self.period(self.downsample.value(), self.rate.value(), sample_rate),
            jitter: self.jitter.value(),
            pre_filter: self.pre_filter.value(),
            steep_filter: self.steep_filter.value(),
            post_filter: self.post_filter.value(),
            dc_blocker: self.dc_blocker.value(),
            mix: self.mix.value(),
            output: util::db_to_gain(self.output.value()),
        }
    }

    /// The settings for the next sample, moving every smoother one step.
    fn next_settings(&self, sample_rate: f32) -> Settings {
        let downsample = self.downsample.smoothed.next();
        let rate = self.rate.smoothed.next();
        Settings {
            drive: util::db_to_gain(self.drive.smoothed.next()),
            bits: self.bits.smoothed.next(),
            period: self.period(downsample, rate, sample_rate),
            jitter: self.jitter.smoothed.next(),
            mix: self.mix.smoothed.next(),
            output: util::db_to_gain(self.output.smoothed.next()),
            ..self.settings(sample_rate)
        }
    }
}

impl Default for BitcrusherPlugin {
    fn default() -> Self {
        Self {
            params: Arc::new(BitcrusherParams::default()),
            editor_state: editor::default_state(),
            shared: Arc::new(Shared {
                input_peaks: Default::default(),
                output_peaks: Default::default(),
                scope: Scope::new(),
            }),
            crusher: None,
            input_meter: PeakMeter::default(),
            output_meter: PeakMeter::default(),
        }
    }
}

impl Plugin for BitcrusherPlugin {
    const NAME: &'static str = "Open Bitcrusher";
    const VENDOR: &'static str = "hamelatoire";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(1),
            ..AudioIOLayout::const_default()
        },
    ];

    type Editor = editor::Editor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(
            self.editor_state.clone(),
            self.params.clone(),
            self.shared.clone(),
        )
    }

    /// The plugin has no latency and reports none. CLAP 1.2 allows a latency change only inside
    /// `activate()`, so if one is ever added, report it here and never from a parameter
    /// (ADR 0018).
    fn activate(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        let settings = self.params.settings(buffer_config.sample_rate);
        self.crusher = Some(Crusher::new(buffer_config.sample_rate, &settings));
        true
    }

    fn reset(&mut self) {
        if let Some(crusher) = self.crusher.as_mut() {
            let settings = self.params.settings(crusher.sample_rate());
            crusher.reset(&settings);
        }
        self.input_meter.take();
        self.output_meter.take();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let Some(crusher) = self.crusher.as_mut() else {
            return ProcessStatus::Normal;
        };
        let measure = self.editor_state.is_open();
        let sample_rate = crusher.sample_rate();
        let params = &*self.params;
        let scope = &self.shared.scope;
        let mut written = scope.written.load(Ordering::Relaxed);

        for mut samples in buffer.iter_samples() {
            let settings = params.next_settings(sample_rate);
            let mut frame = [0.0_f32; 2];
            let channels = samples.len().min(2);
            for (i, slot) in frame.iter_mut().enumerate().take(channels) {
                if let Some(sample) = samples.get_mut(i) {
                    *slot = *sample;
                }
            }
            if measure {
                self.input_meter.push(&frame[..channels]);
            }
            let tap: Tap = crusher.process(&settings, &mut frame[..channels]);
            for (i, value) in frame.iter().enumerate().take(channels) {
                if let Some(sample) = samples.get_mut(i) {
                    *sample = *value;
                }
            }
            if measure {
                self.output_meter.push(&frame[..channels]);
                let at = written % SCOPE_LEN;
                scope.input[at].store(tap.input, Ordering::Relaxed);
                scope.crushed[at].store(tap.crushed, Ordering::Relaxed);
                written = written.wrapping_add(1);
            }
        }

        if measure {
            scope.written.store(written, Ordering::Release);
            // Raise each shared peak, so the editor never misses one between frames.
            let pairs = [
                (&self.shared.input_peaks, self.input_meter.take()),
                (&self.shared.output_peaks, self.output_meter.take()),
            ];
            for (shared, peaks) in pairs {
                for (shared, peak) in shared.iter().zip(peaks) {
                    if peak > shared.load(Ordering::Relaxed) {
                        shared.store(peak, Ordering::Relaxed);
                    }
                }
            }
        }
        ProcessStatus::Normal
    }
}

impl ClapPlugin for BitcrusherPlugin {
    const CLAP_ID: &'static str = "com.hamelatoire.bitcrusher";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Bit depth and sample-rate reduction, with dither, filters and jitter");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
        ClapFeature::Mono,
        ClapFeature::Distortion,
    ];
}

impl Vst3Plugin for BitcrusherPlugin {
    const VST3_CLASS_ID: [u8; 16] = *b"HamelatoireBcrs_";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Distortion];
}

nice_export_clap!(BitcrusherPlugin);
nice_export_vst3!(BitcrusherPlugin);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trips() {
        assert_eq!(bits_to_string(8.0), "8 bit");
        assert_eq!(bits_to_string(7.53), "7.53 bit");
        assert_eq!(string_to_bits("12 bits"), Some(12.0));
        assert_eq!(string_to_bits("99"), Some(MAX_BITS));
        assert_eq!(factor_to_string(4.0), "4.0x");
        assert_eq!(factor_to_string(32.0), "32x");
        assert_eq!(string_to_factor("8x"), Some(8.0));
        assert_eq!(db_to_string(6.0), "+6.0 dB");
        assert_eq!(string_to_db("-3 dB"), Some(-3.0));
    }

    #[test]
    fn rate_modes_give_the_period() {
        let params = BitcrusherParams::default();
        assert_eq!(params.period(4.0, 8000.0, 48_000.0), 4.0);
        assert_eq!(params.period(0.5, 8000.0, 48_000.0), 1.0);
    }

    #[test]
    fn default_settings_crush() {
        let settings = BitcrusherParams::default().settings(48_000.0);
        assert_eq!(settings.bits, 8.0);
        assert_eq!(settings.period, 4.0);
        assert!(settings.dc_blocker && !settings.dither);
    }

    /// Sets a parameter the way a host does.
    fn set_plain<P: Param>(param: &P, value: P::Plain) {
        // SAFETY: the parameter outlives the call, and nothing else reads it meanwhile.
        unsafe {
            param
                .as_ptr()
                ._internal_set_normalized_value(param.preview_normalized(value))
        };
    }

    #[test]
    fn simple_view_flags_hidden_controls_that_shape_the_sound() {
        let params = BitcrusherParams::default();
        assert!(params.hidden_changes().is_empty());
        set_plain(&params.jitter, 0.3);
        set_plain(&params.dc_blocker, false);
        assert_eq!(params.hidden_changes(), ["Jitter", "DC blocker"]);
        // Controls the simple view shows don't count.
        set_plain(&params.bits, 4.0);
        set_plain(&params.downsample, 16.0);
        set_plain(&params.drive, 6.0);
        assert_eq!(params.hidden_changes().len(), 2);
    }

    #[test]
    fn the_view_is_saved_with_the_session() {
        let params = BitcrusherParams::default();
        params.advanced_view.store(true, Ordering::Relaxed);
        let saved = params.serialize_fields();
        let loaded = BitcrusherParams::default();
        assert!(!loaded.advanced_view.load(Ordering::Relaxed));
        loaded.deserialize_fields(&saved);
        assert!(loaded.advanced_view.load(Ordering::Relaxed));
    }
}
