use crate::accessibility::{key_step, KEY_STEP};
use crate::crusher::{Dither, RateMode};
use crate::presets::{current, KEPT, PRESETS};
use crate::quantize::{quantize, QuantizeMode};
use crate::update_check::{self, Notice, Updates};
use crate::user_presets::{Factory, PresetMenu};
use crate::{bits_to_string, BitcrusherParams, Shared, SCOPE_LEN};
use egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Vec2};
use nice_plug::{context::gui::GuiContext, editor::dpi::LogicalSize, prelude::*};
use nice_plug_egui::{
    create_egui_editor, resizable_window::ResizableWindow, EguiEditor, EguiEditorState,
    EguiNiceSettings, NiceEguiApp, RepaintNotifier,
};
use std::f32::consts::PI;
use std::sync::atomic::Ordering;
use std::sync::Arc;

const BACKGROUND: Color32 = Color32::from_rgb(18, 22, 28);
const PANEL: Color32 = Color32::from_rgb(27, 34, 43);
const GRAPH: Color32 = Color32::from_rgb(13, 17, 23);
const GRID: Color32 = Color32::from_rgb(44, 53, 66);
const LABEL: Color32 = Color32::from_rgb(130, 142, 158);
const TEXT: Color32 = Color32::from_gray(220);
const ACCENT: Color32 = Color32::from_rgb(255, 150, 60);
const INPUT: Color32 = Color32::from_rgb(110, 160, 210);
const CLIP: Color32 = Color32::from_rgb(255, 90, 80);
const METER: Color32 = Color32::from_rgb(90, 200, 120);

/// How fast the level meters fall, in dB per second.
const METER_FALL_DB: f32 = 24.0;
const METER_FLOOR_DB: f32 = -60.0;
const METER_WIDTH: f32 = 170.0;
/// The display's top and bottom, in full scale.
const SCOPE_RANGE: f32 = 1.1;
/// Quantizer levels are drawn behind the waveform up to this many bits.
const MAX_GRID_BITS: f64 = 6.0;

/// How many samples the display spans.
const ZOOMS: [(usize, &str); 4] = [(256, "256"), (1024, "1k"), (4096, "4k"), (16384, "16k")];

/// What the display remembers between frames.
struct State {
    /// In L, In R, Out L, Out R in dB, falling at `METER_FALL_DB`.
    meters_db: [f32; 4],
    max_db: [f32; 4],
    zoom: usize,
    /// Starts the view on a rising zero crossing of the input, so a steady tone stands still.
    sync: bool,
    frozen: bool,
    input: Vec<f32>,
    crushed: Vec<f32>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            meters_db: [METER_FLOOR_DB; 4],
            max_db: [f32::NEG_INFINITY; 4],
            zoom: 1024,
            sync: true,
            frozen: false,
            input: Vec::new(),
            crushed: Vec::new(),
        }
    }
}

impl State {
    fn update(&mut self, shared: &Shared, dt: f32) {
        let peaks = shared.input_peaks.iter().chain(shared.output_peaks.iter());
        for (i, peak) in peaks.enumerate() {
            let gain = peak.swap(0.0, Ordering::Relaxed);
            let db = util::gain_to_db(gain).max(METER_FLOOR_DB);
            self.meters_db[i] = db.max(self.meters_db[i] - METER_FALL_DB * dt);
            if gain > 0.0 {
                self.max_db[i] = self.max_db[i].max(util::gain_to_db(gain));
            }
        }
        if !self.frozen {
            self.read_scope(shared);
        }
    }

    /// Copies the `zoom` samples to show out of the shared ring.
    fn read_scope(&mut self, shared: &Shared) {
        let scope = &shared.scope;
        let written = scope.written.load(Ordering::Acquire);
        let span = self.zoom;
        let available = written.min(SCOPE_LEN);
        self.input.clear();
        self.crushed.clear();
        if available < span {
            return;
        }
        let read = |buffer: &[AtomicF32], at: usize| buffer[at % SCOPE_LEN].load(Ordering::Relaxed);
        // The newest start that still shows `span` samples, moved back to a rising zero
        // crossing when syncing. Look back at most one more span.
        let mut start = written - span;
        if self.sync {
            let oldest = written - available;
            let limit = start.saturating_sub(span).max(oldest + 1);
            let mut at = start;
            while at > limit {
                if read(&scope.input, at - 1) < 0.0 && read(&scope.input, at) >= 0.0 {
                    start = at;
                    break;
                }
                at -= 1;
            }
        }
        for at in start..start + span {
            self.input.push(read(&scope.input, at));
            self.crushed.push(read(&scope.crushed, at));
        }
    }
}

const WINDOW_SIZE: LogicalSize<f32> = LogicalSize::new(880.0, 560.0);
/// As wide as the default: the header's presets and Updates menu need it.
const MIN_SIZE: LogicalSize<f32> = LogicalSize::new(880.0, 520.0);

pub type Editor = EguiEditor<BitcrusherEditor>;

pub fn default_state() -> Arc<EguiEditorState> {
    EguiEditorState::from_size(WINDOW_SIZE, 1.0)
}

pub fn create(
    editor_state: Arc<EguiEditorState>,
    params: Arc<BitcrusherParams>,
    shared: Arc<Shared>,
) -> Option<Editor> {
    create_egui_editor(
        editor_state,
        RepaintNotifier::new(),
        EguiNiceSettings::new()
            .with_resize_hint(ResizeHint::resizable().with_min_logical_size(MIN_SIZE)),
        BitcrusherEditor {
            presets: PresetMenu::new(
                crate::BitcrusherPlugin::NAME,
                crate::BitcrusherPlugin::CLAP_ID,
                &KEPT,
                params.user_preset.clone(),
            ),
            params,
            shared,
            gui: None,
            state: State::default(),
            updates: Updates::new(),
        },
    )
}

pub struct BitcrusherEditor {
    params: Arc<BitcrusherParams>,
    shared: Arc<Shared>,
    /// Only set while the window is open.
    gui: Option<GuiContext>,
    state: State,
    /// The preset menu, with the user presets (ADR 0015).
    presets: PresetMenu,
    /// The opt-in update check (ADR 0017). Lives in the editor only; `process` never sees it.
    updates: Updates,
}

impl NiceEguiApp for BitcrusherEditor {
    fn build(
        &mut self,
        ctx: egui::Context,
        gui: GuiContext,
        _frame: &mut nice_plug_egui::Frame,
    ) -> Result<(), nice_plug_egui::baseview::HandlerError> {
        let mut style = (*ctx.global_style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BACKGROUND;
        style.visuals.selection.bg_fill = ACCENT.gamma_multiply(0.6);
        ctx.set_global_style(style);
        self.gui = Some(gui);
        self.presets.refresh();
        // Only does anything if the user has turned the update check on (ADR 0017).
        self.updates.start();
        Ok(())
    }

    fn editor_closed(&mut self) {
        self.gui = None;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut nice_plug_egui::Frame) {
        let Some(gui) = self.gui.as_ref() else {
            return;
        };
        let setter = &gui.param_setter();
        let params = &*self.params;
        let shared = &*self.shared;
        let state = &mut self.state;
        let presets = &mut self.presets;
        let updates = &mut self.updates;

        ui.ctx().request_repaint();
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        state.update(shared, dt);

        ResizableWindow::new("resize")
            .min_size(Vec2::new(MIN_SIZE.width, MIN_SIZE.height))
            .show(ui, |ui| {
                egui::Frame::default().inner_margin(10.0).show(ui, |ui| {
                    top_bar(ui, params, gui, presets, updates);
                    ui.add_space(8.0);

                    let full = ui.available_rect_before_wrap();
                    ui.allocate_rect(full, Sense::hover());
                    // The simple view has one row of knobs, so the waveform gets the rest.
                    let advanced = params.advanced_view.load(Ordering::Relaxed);
                    let controls_height = if advanced { 190.0 } else { 100.0 };
                    let upper = Rect::from_min_max(
                        full.min,
                        Pos2::new(full.right(), full.bottom() - controls_height - 10.0),
                    );
                    let meter_rect = Rect::from_min_max(
                        Pos2::new(upper.right() - METER_WIDTH, upper.top()),
                        upper.max,
                    );
                    let scope_rect = Rect::from_min_max(
                        upper.min,
                        Pos2::new(meter_rect.left() - 10.0, upper.bottom()),
                    );
                    let controls = Rect::from_min_max(
                        Pos2::new(full.left(), full.bottom() - controls_height),
                        full.max,
                    );
                    scope(ui, scope_rect, params, state);
                    view_controls(ui, scope_rect, state);
                    meters(ui, meter_rect, state);
                    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(controls));
                    controls_panel(&mut child, setter, params, advanced);
                });
            });
    }
}

fn set<P: Param>(setter: &ParamSetter, param: &P, value: P::Plain) {
    setter.begin_set_parameter(param);
    setter.set_parameter(param, value);
    setter.end_set_parameter(param);
}

fn top_bar(
    ui: &mut egui::Ui,
    params: &BitcrusherParams,
    gui: &GuiContext,
    presets: &mut PresetMenu,
    updates: &mut Updates,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("OPEN BITCRUSHER")
                .size(17.0)
                .strong()
                .color(Color32::from_gray(225)),
        );
        ui.add_space(14.0);
        let advanced = params.advanced_view.load(Ordering::Relaxed);
        for (text, value, hover) in [
            (
                "SIMPLE",
                false,
                "The main controls only. The hidden ones keep working as set",
            ),
            (
                "ADVANCED",
                true,
                "Every control: jitter, rate mode, quantizer, dither and the filters",
            ),
        ] {
            if ui
                .add_sized(
                    [76.0, 22.0],
                    egui::Button::selectable(advanced == value, text),
                )
                .on_hover_text(hover)
                .clicked()
            {
                params.advanced_view.store(value, Ordering::Relaxed);
            }
        }
        ui.add_space(14.0);
        ui.label(RichText::new("PRESET").size(12.0).color(LABEL));
        let factory: Vec<Factory> = PRESETS
            .iter()
            .map(|p| Factory {
                name: p.name,
                description: p.description,
            })
            .collect();
        let selected = current(params).and_then(|c| PRESETS.iter().position(|p| p.name == c.name));
        let chosen = presets.ui(ui, params, gui, &factory, selected);
        if let Some(preset) = chosen.and_then(|i| PRESETS.get(i)) {
            preset.apply(params, gui);
        }
        ui.add_space(8.0);
        update_menu(ui, updates);
    });
}

/// The waveform's own controls, in its top right corner: the span, Sync and Freeze. They sit
/// here because the header has no room for them beside the presets and the Updates menu.
fn view_controls(ui: &mut egui::Ui, rect: Rect, state: &mut State) {
    let row = Rect::from_min_max(
        Pos2::new(rect.left() + 220.0, rect.top() + 3.0),
        Pos2::new(rect.right() - 8.0, rect.top() + 25.0),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(row));
    let ui = &mut child;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui
            .selectable_label(state.frozen, "Freeze")
            .on_hover_text("Stops the waveform so you can look at it")
            .clicked()
        {
            state.frozen = !state.frozen;
        }
        if ui
            .selectable_label(state.sync, "Sync")
            .on_hover_text(
                "Starts the view on a rising zero crossing, so a steady tone stands still",
            )
            .clicked()
        {
            state.sync = !state.sync;
        }
        ui.add_space(8.0);
        for &(zoom, name) in ZOOMS.iter().rev() {
            let hover = format!("Shows the last {zoom} samples");
            if ui
                .selectable_label(state.zoom == zoom, name)
                .on_hover_text(hover)
                .clicked()
            {
                state.zoom = zoom;
            }
        }
        ui.label(RichText::new("VIEW").size(12.0).color(LABEL));
    });
}

/// The update menu (ADR 0017): the notice when a newer release is out, and the opt-in setting.
/// The text says exactly what is sent. Nothing is downloaded or installed.
fn update_menu(ui: &mut egui::Ui, updates: &mut Updates) {
    let notice: Option<Notice> = updates.visible();
    // A new release lights the menu's text, so the notice doesn't look like the idle menu.
    let label = match &notice {
        Some(_) => RichText::new("New version").color(ACCENT).strong(),
        None => RichText::new("Updates"),
    };
    egui::ComboBox::from_id_salt("update-menu")
        .width(96.0)
        .selected_text(label)
        .show_ui(ui, |ui| {
            ui.set_min_width(260.0);
            if let Some(n) = &notice {
                ui.label(format!("{} is out.", n.tag));
                if ui.button("Open release page").clicked() {
                    update_check::open_release_page(&n.url);
                }
                if ui.button("Skip this version").clicked() {
                    updates.skip(&n.tag);
                }
                if ui.button("Dismiss").clicked() {
                    updates.dismiss();
                }
                ui.separator();
            }
            let mut on = updates.state.enabled;
            if ui.checkbox(&mut on, "Check for updates").changed() {
                updates.set_enabled(on);
            }
            ui.label(
                RichText::new(
                    "Off by default. When on, at most once a day, it asks GitHub for the latest \
                     release. Sent: your IP address and this plugin's version. Nothing is \
                     downloaded or installed.",
                )
                .small(),
            );
        });
}

/// A switch drawn as a selectable label, lit in `color` while on.
fn toggle(ui: &mut egui::Ui, setter: &ParamSetter, param: &BoolParam, text: &str, hover: &str) {
    let on = param.value();
    let label = if on {
        RichText::new(text).color(ACCENT).strong()
    } else {
        RichText::new(text)
    };
    if ui
        .selectable_label(on, label)
        .on_hover_text(hover)
        .clicked()
    {
        set(setter, param, !on);
    }
}

/// A row of choices for an enum parameter.
fn choices<E: Enum + PartialEq + Copy + 'static>(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    param: &EnumParam<E>,
    options: &[(E, &str)],
) {
    let current = param.value();
    for &(option, hover) in options {
        let name = E::variants()[option.to_index()];
        if ui
            .selectable_label(current == option, name)
            .on_hover_text(hover)
            .clicked()
        {
            set(setter, param, option);
        }
    }
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).size(12.0).color(LABEL));
}

/// The bit depth the crusher uses, which is rounded unless the fractional mode is on.
fn effective_bits(params: &BitcrusherParams) -> f32 {
    let bits = params.bits.value();
    if params.fractional.value() {
        bits
    } else {
        bits.round()
    }
}

fn controls_panel(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    params: &BitcrusherParams,
    advanced: bool,
) {
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 6.0, PANEL);

    let knob_row = Rect::from_min_size(
        rect.min + Vec2::new(0.0, 10.0),
        Vec2::new(rect.width(), 52.0),
    );
    let hertz = params.rate_mode.value() == RateMode::Hertz;
    let snap_bits = !params.fractional.value();
    let bits_text = bits_to_string(effective_bits(params));
    let mut knobs: Vec<(&FloatParam, &str, f32, Option<String>, bool)> = vec![
        (&params.drive, "DRIVE", 0.0, None, false),
        (
            &params.bits,
            "BITS",
            crate::quantize::MAX_BITS,
            Some(bits_text),
            snap_bits,
        ),
        if hertz {
            (&params.rate, "RATE", crate::MAX_RATE_HZ, None, false)
        } else {
            (&params.downsample, "RATE", 1.0, None, false)
        },
        (&params.mix, "MIX", 0.0, None, false),
        (&params.output, "OUTPUT", 0.0, None, false),
    ];
    if advanced {
        knobs.insert(3, (&params.jitter, "JITTER", 0.0, None, false));
    }
    let cell = knob_row.width() / knobs.len() as f32;
    for (i, (param, label, neutral, text, snap)) in knobs.into_iter().enumerate() {
        let area = Rect::from_min_size(
            Pos2::new(knob_row.left() + cell * i as f32 + 10.0, knob_row.top()),
            Vec2::new(cell - 14.0, 48.0),
        );
        knob(ui, setter, param, label, area, neutral, text, snap);
    }

    if !advanced {
        hidden_warning(
            ui,
            params,
            Rect::from_min_max(
                Pos2::new(rect.left() + 14.0, knob_row.bottom() + 6.0),
                Pos2::new(rect.right() - 14.0, rect.bottom() - 4.0),
            ),
        );
        return;
    }

    let below = Rect::from_min_max(
        Pos2::new(rect.left() + 14.0, knob_row.bottom() + 16.0),
        Pos2::new(rect.right() - 14.0, rect.bottom() - 10.0),
    );
    let half = below.width() / 2.0;
    let left = Rect::from_min_size(below.min, Vec2::new(half - 10.0, below.height()));
    let right = Rect::from_min_size(
        below.min + Vec2::new(half, 0.0),
        Vec2::new(half, below.height()),
    );

    let mut ui_left = ui.new_child(egui::UiBuilder::new().max_rect(left));
    let ui = &mut ui_left;
    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
    section(ui, "BIT DEPTH");
    ui.horizontal(|ui| {
        choices(
            ui,
            setter,
            &params.quantize,
            &[
                (QuantizeMode::MidTread, "A level at zero, like an integer converter: silence stays silent"),
                (QuantizeMode::MidRise, "Levels either side of zero, symmetric: even quiet signals toggle between two levels"),
            ],
        );
        ui.separator();
        toggle(ui, setter, &params.fractional, "Fractional", "Lets the bit depth fall between whole bits, for smooth sweeps");
    });
    ui.add_space(4.0);
    section(ui, "DITHER (no noise shaping)");
    ui.horizontal(|ui| {
        choices(
            ui,
            setter,
            &params.dither,
            &[
                (
                    Dither::Off,
                    "No dither: the error follows the signal, the gritty sound",
                ),
                (
                    Dither::Tpdf,
                    "Triangular dither of one step: turns the distortion into steady hiss",
                ),
            ],
        );
    });

    let mut ui_right = ui_left.new_child(egui::UiBuilder::new().max_rect(right));
    let ui = &mut ui_right;
    ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
    section(ui, "SAMPLE RATE");
    ui.horizontal(|ui| {
        choices(
            ui,
            setter,
            &params.rate_mode,
            &[
                (
                    RateMode::Factor,
                    "Holds each sample for a number of host samples",
                ),
                (
                    RateMode::Hertz,
                    "Holds samples at a rate in hertz, the same at any host rate",
                ),
            ],
        );
    });
    ui.add_space(4.0);
    section(ui, "FILTERS");
    ui.horizontal(|ui| {
        toggle(ui, setter, &params.pre_filter, "Anti-alias", "Low-passes the input below the reduced rate's Nyquist frequency, so nothing folds back");
        toggle(ui, setter, &params.steep_filter, "Steep", "Adds an eighth-order low pass to the anti-alias filter: about 40 dB less aliasing, a little less top end. Only heard with Anti-alias on");
        toggle(ui, setter, &params.post_filter, "Smooth", "Low-passes the held steps at the same frequency, rounding them off");
        toggle(ui, setter, &params.dc_blocker, "DC Blocker", "Removes the offset low bit depths leave (5 Hz high pass)");
    });
}

/// In the simple view, a warning when a control it hides is shaping the sound. Clicking it
/// opens the advanced view.
fn hidden_warning(ui: &mut egui::Ui, params: &BitcrusherParams, rect: Rect) {
    let hidden = params.hidden_changes();
    if hidden.is_empty() {
        return;
    }
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let text = format!("Also set in Advanced: {}", hidden.join(", "));
    let label = egui::Label::new(RichText::new(text).size(11.0).color(ACCENT))
        .truncate()
        .sense(Sense::click());
    if child
        .add(label)
        .on_hover_text(
            "These controls are hidden here but still shape the sound. Click to show them",
        )
        .clicked()
    {
        params.advanced_view.store(true, Ordering::Relaxed);
    }
}

/// A knob with its name and value beside it. Drag up and down to turn it (hold Shift for fine
/// steps), double-click to reset it. With `snap`, it moves in whole units.
#[allow(clippy::too_many_arguments)]
fn knob(
    ui: &mut egui::Ui,
    setter: &ParamSetter,
    param: &FloatParam,
    label: &str,
    area: Rect,
    neutral: f32,
    text: Option<String>,
    snap: bool,
) {
    let knob_rect = Rect::from_min_size(area.min, Vec2::splat(area.height()));
    let id = ui.scope_id().with(label);
    let response = ui.interact(knob_rect, id, Sense::click_and_drag());
    let shown = text.clone().unwrap_or_else(|| param.to_string());
    // The name and value a screen reader would read, once one is bridged (ADR 0020).
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("{label}: {shown}"))
    });

    if response.double_clicked() {
        set(setter, param, param.default_plain_value());
    } else if response.drag_started() {
        setter.begin_set_parameter(param);
        let start = param.unmodulated_normalized_value();
        ui.data_mut(|d| d.insert_temp(id, start));
    } else if response.dragged() {
        // Accumulate the drag separately, since the parameter rounds to its step size.
        let fine = ui.input(|i| i.modifiers.shift);
        let delta = -response.drag_delta().y / if fine { 1000.0 } else { 200.0 };
        let normalized = ui.data_mut(|d| {
            let value = d.get_temp_mut_or(id, param.unmodulated_normalized_value());
            *value = (*value + delta).clamp(0.0, 1.0);
            *value
        });
        if snap {
            setter.set_parameter(param, param.preview_plain(normalized).round());
        } else {
            setter.set_parameter_normalized(param, normalized);
        }
    }
    if response.drag_stopped() {
        setter.end_set_parameter(param);
    }
    // With focus, the arrow keys and Page Up and Down turn the knob (ADR 0020). A knob that
    // moves in whole units moves at least one unit per press.
    if response.has_focus() {
        let step = key_step(ui);
        if step != 0.0 {
            setter.begin_set_parameter(param);
            if snap {
                let units = step / KEY_STEP;
                let units = if units.abs() < 1.0 {
                    units.signum()
                } else {
                    units.round()
                };
                setter.set_parameter(param, param.value().round() + units);
            } else {
                let normalized = (param.unmodulated_normalized_value() + step).clamp(0.0, 1.0);
                setter.set_parameter_normalized(param, normalized);
            }
            setter.end_set_parameter(param);
        }
    }

    let painter = ui.painter();
    let center = knob_rect.center();
    let radius = knob_rect.width() / 2.0 - 3.0;
    let (start, sweep) = (0.75 * PI, 1.5 * PI);
    let arc = |from: f32, to: f32| -> Vec<Pos2> {
        (0..=32)
            .map(|i| {
                let a = start + sweep * (from + (to - from) * i as f32 / 32.0);
                center + Vec2::angled(a) * radius
            })
            .collect()
    };
    let value = param.unmodulated_normalized_value();
    let origin = param.preview_normalized(neutral);
    painter.add(Shape::line(arc(0.0, 1.0), Stroke::new(4.0_f32, GRID)));
    painter.add(Shape::line(
        arc(origin.min(value), origin.max(value)),
        Stroke::new(4.0_f32, ACCENT),
    ));
    let hovered = response.hovered() || response.dragged();
    painter.circle_filled(
        center,
        radius - 6.0,
        Color32::from_gray(if hovered { 70 } else { 55 }),
    );
    if response.has_focus() {
        // Where keyboard focus is: a ring in the text colour (ADR 0020).
        painter.circle_stroke(center, radius + 3.0, Stroke::new(2.0_f32, TEXT));
    }
    let angle = start + sweep * value;
    painter.line_segment(
        [
            center + Vec2::angled(angle) * (radius - 16.0),
            center + Vec2::angled(angle) * (radius - 7.0),
        ],
        Stroke::new(3.0_f32, Color32::WHITE),
    );

    let text_x = knob_rect.right() + 8.0;
    painter.text(
        Pos2::new(text_x, area.center().y - 2.0),
        Align2::LEFT_BOTTOM,
        label,
        FontId::proportional(13.0),
        Color32::from_gray(225),
    );
    painter.text(
        Pos2::new(text_x, area.center().y + 2.0),
        Align2::LEFT_TOP,
        shown,
        FontId::proportional(13.0),
        LABEL,
    );
}

/// The waveform: the input after the drive in blue, the crushed signal in orange, over the
/// quantizer's levels when there are few enough to see.
fn scope(ui: &mut egui::Ui, rect: Rect, params: &BitcrusherParams, state: &State) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, GRAPH);
    let plot = rect.shrink2(Vec2::new(8.0, 10.0));
    let y_for = |v: f32| plot.center().y - (v / SCOPE_RANGE).clamp(-1.0, 1.0) * plot.height() / 2.0;

    // Full scale and zero.
    for v in [-1.0, 0.0, 1.0] {
        painter.line_segment(
            [
                Pos2::new(plot.left(), y_for(v)),
                Pos2::new(plot.right(), y_for(v)),
            ],
            Stroke::new(1.0_f32, GRID),
        );
    }
    // The quantizer's levels.
    let bits = effective_bits(params) as f64;
    if bits <= MAX_GRID_BITS {
        let mode = params.quantize.value();
        let count = (bits.exp2().ceil() as usize).max(2);
        let mut last = f64::NAN;
        for i in 0..=count * 4 {
            let x = -1.0 + 2.0 * i as f64 / (count * 4) as f64;
            let level = quantize(x, bits, mode);
            if level != last {
                last = level;
                let y = y_for(level as f32);
                painter.line_segment(
                    [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
                    Stroke::new(1.0_f32, ACCENT.gamma_multiply(0.15)),
                );
            }
        }
    }

    draw_trace(
        &painter,
        plot,
        &state.input,
        INPUT.gamma_multiply(0.8),
        1.2,
        false,
        &y_for,
    );
    draw_trace(&painter, plot, &state.crushed, ACCENT, 1.6, true, &y_for);

    painter.text(
        plot.left_top() + Vec2::new(4.0, 2.0),
        Align2::LEFT_TOP,
        "Input (after drive)",
        FontId::proportional(12.0),
        INPUT,
    );
    painter.text(
        plot.left_top() + Vec2::new(130.0, 2.0),
        Align2::LEFT_TOP,
        "Crushed",
        FontId::proportional(12.0),
        ACCENT,
    );
    if state.frozen {
        painter.text(
            plot.right_bottom() + Vec2::new(-4.0, -2.0),
            Align2::RIGHT_BOTTOM,
            "FROZEN",
            FontId::proportional(12.0),
            TEXT,
        );
    }
}

/// Draws `samples` across `plot`: as steps or lines while there's room for every sample, as a
/// min-max band per pixel when there isn't.
fn draw_trace(
    painter: &egui::Painter,
    plot: Rect,
    samples: &[f32],
    color: Color32,
    width: f32,
    steps: bool,
    y_for: &dyn Fn(f32) -> f32,
) {
    if samples.len() < 2 {
        return;
    }
    let n = samples.len();
    let columns = plot.width().floor().max(1.0) as usize;
    let stroke = Stroke::new(width, color);
    if n <= columns {
        let dx = plot.width() / (n - 1) as f32;
        let mut points = Vec::with_capacity(n * 2);
        for (i, &v) in samples.iter().enumerate() {
            let x = plot.left() + i as f32 * dx;
            if steps && i > 0 {
                points.push(Pos2::new(x, y_for(samples[i - 1])));
            }
            points.push(Pos2::new(x, y_for(v)));
        }
        painter.add(Shape::line(points, stroke));
    } else {
        let per = n as f32 / columns as f32;
        let mut previous = samples[0];
        for c in 0..columns {
            let from = (c as f32 * per) as usize;
            let to = (((c + 1) as f32 * per) as usize).clamp(from + 1, n);
            // Include the last sample of the column before, so the trace stays joined.
            let (lo, hi) = samples[from..to]
                .iter()
                .fold((previous, previous), |(lo, hi), &v| (lo.min(v), hi.max(v)));
            previous = samples[to - 1];
            let x = plot.left() + c as f32 + 0.5;
            painter.line_segment(
                [
                    Pos2::new(x, y_for(hi) - width / 2.0),
                    Pos2::new(x, y_for(lo) + width / 2.0),
                ],
                Stroke::new(1.0_f32, color),
            );
        }
    }
}

/// The input and output peak meters for L and R, with the highest level so far below each bar.
fn meters(ui: &mut egui::Ui, rect: Rect, state: &mut State) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, PANEL);
    let inner = rect.shrink(10.0);
    let top = inner.top() + 40.0;
    let bottom = inner.bottom() - 26.0;
    let y_for = |db: f32| top + (db / METER_FLOOR_DB).clamp(0.0, 1.0) * (bottom - top);

    let scale_x = inner.left() + 20.0;
    for db in (0..=60).step_by(12) {
        let text = if db == 0 {
            "0".to_owned()
        } else {
            format!("-{db}")
        };
        painter.text(
            Pos2::new(scale_x, y_for(-(db as f32))),
            Align2::RIGHT_CENTER,
            text,
            FontId::proportional(11.0),
            LABEL,
        );
    }

    let gap = 4.0;
    let group_gap = 10.0;
    let bar_width = ((inner.right() - scale_x - 6.0) - 2.0 * gap - group_gap) / 4.0;
    let mut x = scale_x + 6.0;
    for group in 0..2 {
        let group_left = x;
        for side in 0..2 {
            let i = group * 2 + side;
            let bar = Rect::from_min_max(Pos2::new(x, top), Pos2::new(x + bar_width, bottom));
            painter.text(
                Pos2::new(bar.center().x, top - 4.0),
                Align2::CENTER_BOTTOM,
                ["L", "R"][side],
                FontId::proportional(11.0),
                LABEL,
            );
            painter.rect_filled(bar, 2.0, GRAPH);
            let db = state.meters_db[i];
            let color = if db > -0.1 { CLIP } else { METER };
            painter.rect_filled(
                Rect::from_min_max(Pos2::new(bar.left(), y_for(db)), bar.max),
                2.0,
                color.gamma_multiply(0.9),
            );
            let max = state.max_db[i];
            if max.is_finite() {
                let y = y_for(max.min(0.0));
                painter.line_segment(
                    [Pos2::new(bar.left(), y), Pos2::new(bar.right(), y)],
                    Stroke::new(1.5_f32, if max > -0.1 { CLIP } else { TEXT }),
                );
            }
            let max_rect = Rect::from_center_size(
                Pos2::new(bar.center().x, inner.bottom() - 8.0),
                Vec2::new(bar_width + gap, 18.0),
            );
            let response = ui.interact(max_rect, ui.scope_id().with(("max", i)), Sense::click());
            painter.text(
                max_rect.center(),
                Align2::CENTER_CENTER,
                // Over full scale reads CLIP, so the warning isn't colour alone (ADR 0020).
                if max > -0.1 {
                    "CLIP".to_owned()
                } else if max.is_finite() {
                    format!("{max:.0}")
                } else {
                    "-inf".to_owned()
                },
                FontId::monospace(10.0),
                if max > -0.1 { CLIP } else { TEXT },
            );
            if response
                .on_hover_text("Highest level so far. Click to reset.")
                .clicked()
            {
                state.max_db[i] = f32::NEG_INFINITY;
            }
            x += bar_width + gap;
        }
        painter.text(
            Pos2::new((group_left + x - gap) / 2.0, inner.top()),
            Align2::CENTER_TOP,
            ["In", "Out"][group],
            FontId::proportional(14.0),
            TEXT,
        );
        x += group_gap - gap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::accessibility::{contrast, delta_e, linear, simulate};

    fn rgb(c: Color32) -> [u8; 3] {
        [c.r(), c.g(), c.b()]
    }

    const PANELS: [Color32; 3] = [BACKGROUND, PANEL, GRAPH];

    #[test]
    fn every_text_colour_reads_at_4_5_to_1_on_every_panel() {
        let colours = [
            ("LABEL", LABEL),
            ("TEXT", TEXT),
            ("ACCENT", ACCENT),
            ("INPUT", INPUT),
            ("CLIP", CLIP),
            ("METER", METER),
        ];
        for (name, colour) in colours {
            for bg in PANELS {
                let ratio = contrast(rgb(colour), rgb(bg));
                assert!(ratio >= 4.5, "{name} on {bg:?} is {ratio:.2}");
            }
        }
    }

    /// The input and crushed traces are blue and orange, which stay apart under every
    /// simulation; the crushed one is also drawn in steps and named in the corner.
    #[test]
    fn the_two_traces_stay_apart_under_colour_vision_deficiency() {
        for kind in ["protan", "deutan", "tritan"] {
            let d = delta_e(simulate(rgb(INPUT), kind), simulate(rgb(ACCENT), kind));
            assert!(d > 20.0, "INPUT and ACCENT under {kind}: {d:.1}");
        }
    }

    /// The meter's green and the clip red come close for a deuteranope, which is why a clip
    /// also reads CLIP under the bar.
    #[test]
    fn clip_is_not_told_by_colour_alone() {
        let normal = delta_e(linear(rgb(METER)), linear(rgb(CLIP)));
        let deutan = delta_e(
            simulate(rgb(METER), "deutan"),
            simulate(rgb(CLIP), "deutan"),
        );
        assert!(deutan < normal, "normal {normal:.1}, deutan {deutan:.1}");
        assert!(include_str!("editor.rs").contains(&["\"CL", "IP\""].concat()));
    }
}
