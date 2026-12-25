//! Screen module `buckets` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::pick::{footer, need, need_date, settle, Pressed};
use crate::ui::window_kit as kit;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct BucketState {
    pub mat_col: String,
    pub cutoff: String,
    pub presets: Vec<CustomBucketDef>,
    pub selected_preset_idx: usize,
    pub null_sight: bool,
    pub new_col: String,
    pub show_custom_creator: bool,
    pub draft: CustomBucketDef,
}

impl Default for BucketState {
    fn default() -> Self {
        Self {
            mat_col: "Matdat".to_string(),
            cutoff: crate::ui::cashflow_ladder::last_month_end(chrono::Local::now().date_naive()),
            presets: Vec::new(),
            selected_preset_idx: 0,
            null_sight: true,
            new_col: "Maturity_Bucket".to_string(),
            show_custom_creator: false,
            draft: CustomBucketDef {
                        name: "c-m-b-1".to_string(),
                        rules: vec![
                            BucketRuleItem { max_days: 7, label: "01. 1-7 Days".to_string() },
                            BucketRuleItem { max_days: 30, label: "02. 8-30 Days".to_string() },
                            BucketRuleItem { max_days: 90, label: "03. 31-90 Days".to_string() },
                            BucketRuleItem { max_days: 365, label: "04. 91-365 Days".to_string() },
                        ],
                        overflow_label: "05. Over 1 Year".to_string(),
                        overdue_label: "06. Overdue / Matured".to_string(),
                        null_sight_label: "01. Sight / Open".to_string(),
                        null_long_label: "05. Non-Maturing Core".to_string(),
                    },
        }
    }
}

impl MicroParquetApp {
    fn bucket_step(&self, cols: &[String]) -> Result<TransformStep, String> {
        let s = &self.buckets;
        need(cols, &[("maturity date", &s.mat_col)])?;
        need_date(&s.cutoff)?;
        if s.new_col.trim().is_empty() {
            return Err("Type the name of the new column.".to_string());
        }
        let step = self.tool_step(&ActiveToolModal::MaturityBucket).ok_or_else(|| "Choose a set of buckets.".to_string())?;
        // a set that is being typed is shown before it is saved
        Ok(match step {
            TransformStep::MaturityBucket { mat_col, cutoff_date, null_as_sight, new_col, .. } if s.show_custom_creator => TransformStep::MaturityBucket { mat_col, cutoff_date, bucket_def: s.draft.clone(), null_as_sight, new_col },
            step => step,
        })
    }

    /// The boxes of a new set of buckets. True when it is to be saved.
    fn bucket_set_editor(ui: &mut egui::Ui, draft: &mut CustomBucketDef) -> bool {
        kit::text_box(ui, "Name of the new set", &mut draft.name);
        kit::gap(ui);
        let mut remove = None;
        let count = draft.rules.len();
        kit::side_by_side(ui, 2, |c| {
            kit::label(&mut c[0], "Up to (days)");
            kit::label(&mut c[1], "Name of the bucket");
        });
        for (i, rule) in draft.rules.iter_mut().enumerate() {
            kit::side_by_side(ui, 2, |c| {
                let w = c[0].available_width();
                c[0].add_sized(egui::vec2(w, theme::CONTROL_H), egui::DragValue::new(&mut rule.max_days).range(1..=36500)); // not a size: days
                c[1].with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if kit::small_button(ui, "Remove", count > 1, "A set needs at least one bucket.").clicked() {
                        remove = Some(i);
                    }
                    ui.add(egui::TextEdit::singleline(&mut rule.label).desired_width(f32::INFINITY));
                });
            });
        }
        if let Some(i) = remove {
            draft.rules.remove(i);
        }
        if theme::xs_button(ui, "+ Add bucket").clicked() {
            let next = draft.rules.last().map(|r| r.max_days + 30).unwrap_or(30);
            draft.rules.push(BucketRuleItem { max_days: next, label: format!("Up to {next} Days") });
        }
        kit::gap(ui);
        kit::side_by_side(ui, 3, |c| {
            kit::text_box(&mut c[0], "Longer than all of them", &mut draft.overflow_label);
            kit::text_box(&mut c[1], "Overdue", &mut draft.overdue_label);
            kit::text_box(&mut c[2], "No maturity (sight)", &mut draft.null_sight_label);
        });
        kit::gap(ui);
        kit::small_button(ui, "Save the set", !draft.name.trim().is_empty(), "Type a name first.").clicked()
    }

    fn save_bucket_set(&mut self) {
        match CustomBucketDef::save_custom_preset(&self.paths.buckets_file, self.buckets.draft.clone()) {
            Ok(_) => {
                self.buckets.presets = CustomBucketDef::load_all_presets(&self.paths.buckets_file);
                self.buckets.selected_preset_idx = self.buckets.presets.len().saturating_sub(1);
                self.buckets.show_custom_creator = false;
                self.status_message = format!("Saved the set of buckets '{}'.", self.buckets.draft.name);
            }
            Err(e) => self.status_message = format!("Could not save the set of buckets: {e:#}"),
        }
    }

    pub(crate) fn render_buckets_modal(&mut self, ctx: &egui::Context, cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut pressed = Pressed::default();
        let mut save = false;
        if self.editing.is_none() {
            settle(&mut self.buckets.mat_col, &cols, &["matdat", "matur"]);
        }
        let made = self.bucket_step(&cols);
        let view = self.live_step(ctx, made.clone());
        let problem = if self.buckets.show_custom_creator { Some("Save the new set first, or close it.".to_string()) } else { made.as_ref().err().cloned() };
        theme::modal("Maturity bucketer").large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            let s = &mut self.buckets;
            d.split(
                None,
                true,
                |ui| {
                    kit::side_by_side(ui, 2, |c| {
                        kit::column_box(&mut c[0], "alm_mat", "Maturity date", &mut s.mat_col, &cols, None);
                        kit::mono_box(&mut c[1], "Cutoff date (YYYY-MM-DD)", &mut s.cutoff);
                    });
                    kit::gap(ui);
                    let sets: Vec<(usize, String)> = s.presets.iter().enumerate().map(|(i, p)| (i, p.name.clone())).collect();
                    ui.add_enabled_ui(!s.show_custom_creator, |ui| kit::choice_box(ui, "alm_preset_combo", "Buckets", &mut s.selected_preset_idx, &sets));
                    if theme::xs_button(ui, if s.show_custom_creator { "Close the new set" } else { "New set\u{2026}" }).clicked() {
                        s.show_custom_creator = !s.show_custom_creator;
                    }
                    kit::gap(ui);
                    if s.show_custom_creator {
                        save = Self::bucket_set_editor(ui, &mut s.draft);
                        kit::gap(ui);
                    }
                    kit::mono_box(ui, "Name of the new column", &mut s.new_col);
                    kit::gap(ui);
                    crate::ui::kit::controls::checkbox(ui, &mut s.null_sight, "A blank maturity (current, savings) counts as sight");
                },
                |ui| view.show(ui),
            );
            pressed = footer(d, kit::words::UNDO, "Add bucket column", problem.as_deref(), None);
        });
        if save {
            self.save_bucket_set();
        }
        ModalOutcome { close: pressed.main || pressed.cancel || !open, step: if pressed.main { made.ok().map(|s| (s, false)) } else { None } }
    }
}
