//! Screen module `rate_band`: the Rate profile tool (Banking), which puts a rate column into
//! labelled bands ("09. 8%–9%"), like the maturity bucketer does for days to maturity.

use crate::ui::prelude::*;
use crate::ui::pick::{choices, footer, need, settle, Pressed};
use crate::ui::window_kit as kit;

/// State of this screen.
pub struct RateBandState {
    pub rate_col: String,
    /// Custom edges (a list) instead of fixed-width bands.
    pub custom: bool,
    pub start: f64,
    pub end: f64,
    pub step: f64,
    /// The custom edges as typed ("0, 5, 7, 9, 12").
    pub edges_text: String,
    /// Bands are [a, b) instead of (a, b].
    pub lower_inclusive: bool,
    pub new_col: String,
    pub presets: Vec<RateBandDef>,
    /// The name a saved preset gets (empty: the profile is not named).
    pub preset_name: String,
    /// "Number the bands (09. 8%–9%)": off for new steps (W3); an edited step keeps its own.
    pub numbered: bool,
    /// Where the tick box was drawn (tests).
    pub numbered_rect: Option<egui::Rect>,
}

impl Default for RateBandState {
    fn default() -> Self {
        let d = RateBandDef::default_profile();
        let mut s = Self {
            rate_col: "Rate".to_string(),
            custom: false,
            start: 0.0,
            end: 15.0, // not a size: percent
            step: 1.0,
            edges_text: "0, 5, 7, 9, 12".to_string(),
            lower_inclusive: false,
            new_col: "Rate_Band".to_string(),
            presets: RateBandDef::default_presets(),
            preset_name: String::new(),
            numbered: false,
            numbered_rect: None,
        };
        s.load(&d);
        s.preset_name.clear();
        s
    }
}

impl RateBandState {
    /// The profile the settings describe, or why they do not make one.
    pub fn def(&self) -> anyhow::Result<RateBandDef> {
        let name = if self.preset_name.trim().is_empty() { self.describe() } else { self.preset_name.trim().to_string() };
        let mode = if self.custom {
            RateBandMode::Custom { edges: parse_rate_edges(&self.edges_text)? }
        } else {
            RateBandMode::Fixed { start_pct: self.start, end_pct: self.end, step_pct: self.step }
        };
        let def = RateBandDef { name, mode, lower_inclusive: self.lower_inclusive, numbered: self.numbered };
        def.edges()?;
        Ok(def)
    }

    /// A short name for the settings: "0% to 15% by 1%" or "Edges 0, 5, 7, 9, 12".
    pub fn describe(&self) -> String {
        if self.custom {
            let e = parse_rate_edges(&self.edges_text).unwrap_or_default();
            format!("Edges {}", e.iter().map(|x| fmt_pct(*x)).collect::<Vec<_>>().join(", "))
        } else {
            format!("{}% to {}% by {}%", fmt_pct(self.start), fmt_pct(self.end), fmt_pct(self.step))
        }
    }

    /// Puts a profile's settings into the dialog.
    pub fn load(&mut self, def: &RateBandDef) {
        match &def.mode {
            RateBandMode::Fixed { start_pct, end_pct, step_pct } => {
                self.custom = false;
                (self.start, self.end, self.step) = (*start_pct, *end_pct, *step_pct);
            }
            RateBandMode::Custom { edges } => {
                self.custom = true;
                self.edges_text = edges.iter().map(|x| fmt_pct(*x)).collect::<Vec<_>>().join(", ");
            }
        }
        self.lower_inclusive = def.lower_inclusive;
        self.preset_name = def.name.clone();
    }
}

impl MicroParquetApp {
    fn rate_band_step(&self, cols: &[String]) -> Result<TransformStep, String> {
        let s = &self.rate_band;
        need(cols, &[("rate", &s.rate_col)])?;
        s.def().and_then(|d| d.labels()).map_err(|e| format!("{e:#}"))?;
        self.tool_step(&ActiveToolModal::RateBand).ok_or_else(|| "Type the name of the new column.".to_string())
    }

    fn save_rate_bands(&mut self) {
        let Ok(def) = self.rate_band.def() else { return };
        let file = self.paths.rate_bands_file();
        match RateBandDef::save_custom_preset(&file, def.clone()) {
            Ok(()) => {
                self.rate_band.presets = RateBandDef::load_all_presets(&file);
                self.status_message = format!("Saved the set of rate bands '{}'.", def.name);
            }
            Err(e) => self.status_message = format!("Could not save the set: {e:#}"),
        }
    }

    pub(crate) fn render_rate_band_modal(&mut self, ctx: &egui::Context, cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        let mut save = false;
        if self.editing.is_none() {
            settle(&mut self.rate_band.rate_col, &cols, &["rate"]);
        }
        let labels = self.rate_band.def().and_then(|d| d.labels()).ok();
        let made = self.rate_band_step(&cols);
        let problem = made.as_ref().err().cloned();
        let view = self.live_step(ctx, made.clone());
        theme::modal("Rate profile").large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            let s = &mut self.rate_band;
            d.split(
                None,
                true,
                |ui| {
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "rb_col", "Rate column (%)", &mut s.rate_col, &cols, None);
                        kit::mono_box(&mut c[1], "Name of the new column", &mut s.new_col);
                    });
                    kit::gap(ui);
                    // the saved sets lie next to the maturity buckets in portable_data
                    kit::side_by_side(ui, 2, |c| {
                        let mut picked: Option<RateBandDef> = None;
                        kit::label(&mut c[0], "Saved set");
                        let w = c[0].available_width();
                        crate::ui::kit::controls::combo::from_id_salt("rb_preset").width(w).selected_text(if s.preset_name.is_empty() { kit::words::CHOOSE } else { s.preset_name.as_str() }).show_ui(&mut c[0], |ui| {
                            for p in &s.presets {
                                if ui.selectable_label(p.name == s.preset_name, &p.name).clicked() {
                                    picked = Some(p.clone());
                                }
                            }
                        });
                        if let Some(p) = picked {
                            s.load(&p);
                        }
                        kit::text_box(&mut c[1], "Name to save it under", &mut s.preset_name);
                    });
                    save = kit::small_button(ui, "Save the set", labels.is_some() && !s.preset_name.trim().is_empty(), "Type a name, and bands that work, first.").clicked();
                    kit::gap(ui);
                    choices(ui, "Bands", &mut s.custom, &[(false, "Fixed width"), (true, "Custom edges")]);
                    kit::gap(ui);
                    if s.custom {
                        kit::mono_box(ui, "Edges (%), with commas between them", &mut s.edges_text);
                    } else {
                        kit::side_by_side(ui, 3, |c| {
                            kit::number_box(&mut c[0], "Start", &mut s.start, theme::RATE_PCT_RANGE, theme::RATE_DRAG_SPEED, " %");
                            kit::number_box(&mut c[1], "End", &mut s.end, theme::RATE_PCT_RANGE, theme::RATE_DRAG_SPEED, " %");
                            kit::number_box(&mut c[2], "Step", &mut s.step, theme::RATE_STEP_RANGE, theme::RATE_STEP_DRAG_SPEED, " %");
                        });
                    }
                    kit::gap(ui);
                    choices(ui, "A rate on the edge of two bands goes to", &mut s.lower_inclusive, &[(false, "the lower band"), (true, "the upper band")]);
                    kit::note(ui, if s.lower_inclusive { "9.00 falls in 9%\u{2013}10%." } else { "9.00 falls in 8%\u{2013}9%." });
                    kit::gap(ui);
                    let r = crate::ui::kit::controls::checkbox(ui, &mut s.numbered, "Number the bands (09. 8%\u{2013}9%)")
                        .on_hover_text("Off: the labels read 8%\u{2013}9% and pivots, charts and sorts put them in band order. On: the labels start with a number, as in earlier versions, so they also sort in band order as plain text.");
                    s.numbered_rect = Some(r.rect);
                    if let Some(l) = &labels {
                        kit::gap(ui);
                        kit::label(ui, &format!("{} bands", l.bands.len()));
                        let mut all: Vec<&str> = vec![l.zero.as_str()];
                        all.extend(l.bands.iter().map(|s| s.as_str()));
                        all.extend([l.above.as_str(), l.below.as_str(), l.blank.as_str()]);
                        kit::note(ui, all.join("  \u{b7}  "));
                    }
                },
                |ui| view.show(ui),
            );
            pressed = footer(d, kit::words::UNDO, "Add rate bands", problem.as_deref(), None);
        });
        if save {
            self.save_rate_bands();
        }
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: if pressed.main { made.ok().map(|s| (s, false)) } else { None } }
    }
}
