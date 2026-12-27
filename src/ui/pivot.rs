//! The older group-and-total step: columns to group by, values with a calculation each, and a first-N limit. New pivots are made on the
//! Pivots page; this window edits the steps saved before it, on the window guide (docs/v6-old-builders-decisions.md).

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct PivotState {
    pub group_cols: Vec<(String, bool)>,
    pub aggs: Vec<AggSpec>,
    pub new_target: String,
    pub new_func: AggFunc,
    pub new_weight: String,
    pub new_alias: String,
    pub new_fmt: ColumnFormatSpec,
    pub top_n: usize,
    pub open_in_new_tab: bool,
    /// The conversion to the new pivot waiting for the user's confirmation (Phase 4 item 1).
    pub convert: Option<micro_parquet::pivot_table::PivotConversion>,
    /// Why the step cannot be converted, shown under the button.
    pub convert_error: Option<String>,
}

impl Default for PivotState {
    fn default() -> Self {
        Self {
            group_cols: Vec::new(),
            aggs: Vec::new(),
            new_target: "Balance".to_string(),
            new_func: AggFunc::Sum,
            new_weight: "Balance".to_string(),
            new_alias: "Total_Balance".to_string(),
            new_fmt: ColumnFormatSpec {
                        fmt_type: MetricFormatType::Auto,
                        decimals: 2,
                    },
            top_n: 0,
            open_in_new_tab: true,
            convert: None,
            convert_error: None,
        }
    }
}

/// The window's title.
pub(crate) const GROUP_TITLE: &str = "Group and summarise";
const CONVERT_TITLE: &str = "Convert to new pivot";

/// What a value is, under its name in the list: "Sum of Balance, 2 decimals".
fn value_words(a: &AggSpec) -> String {
    let by = a.weight_col.as_ref().map(|w| format!(" by {w}")).unwrap_or_default();
    let decimals = a.format_spec.decimals;
    format!("{} of {}{by} \u{b7} {} \u{b7} {decimals} decimal{}", a.func.label(), a.target_col, a.format_spec.fmt_type.label(), if decimals == 1 { "" } else { "s" })
}

impl MicroParquetApp {
    /// Why the summary cannot be made yet.
    fn group_problem(&self, columns: &[String]) -> Option<String> {
        // (without a group or without a value the step would leave the table as it is, and say nothing)
        if !self.pivot.group_cols.iter().any(|(_, on)| *on) {
            return Some("Tick at least one column to group by.".to_string());
        }
        if self.pivot.aggs.is_empty() {
            return Some("Add a value: choose a calculation and a column, then press Add value.".to_string());
        }
        let gone = |c: &&String| !columns.contains(c);
        if let Some(c) = self.pivot.group_cols.iter().filter(|(_, on)| *on).map(|(c, _)| c).find(gone) {
            return Some(format!("The table has no column '{c}'. Untick it under Group by."));
        }
        if let Some((a, c)) = self.pivot.aggs.iter().find_map(|a| [Some(&a.target_col), a.weight_col.as_ref()].into_iter().flatten().find(gone).map(|c| (&a.alias, c))) {
            return Some(format!("The table has no column '{c}'. Remove the value '{a}' and add it again."));
        }
        None
    }

    /// Why the value being typed cannot be added yet.
    fn group_value_problem(&self, columns: &[String]) -> Option<String> {
        let p = &self.pivot;
        let name = p.new_alias.trim();
        if !columns.contains(&p.new_target) {
            return Some("Choose the column first.".to_string());
        }
        if p.new_func == AggFunc::WeightedAvg && !columns.contains(&p.new_weight) {
            return Some("Choose the column to weight by.".to_string());
        }
        if name.is_empty() {
            return Some("Type a name for the value.".to_string());
        }
        if p.aggs.iter().any(|a| a.alias == name) || p.group_cols.iter().any(|(c, on)| *on && c == name) {
            return Some(format!("The result already has a column '{name}'. Type another name."));
        }
        None
    }

    /// The step as the button saves it: what the window cannot show is kept from the step being edited.
    fn group_step(&self) -> Option<TransformStep> {
        let made = self.tool_step(&ActiveToolModal::GroupByPivot)?;
        let original = self.editing.as_ref().and_then(|ed| self.tabs.iter().find(|t| t.id == ed.tab_id).and_then(|t| t.steps.get(ed.index)));
        Some(match original {
            Some(o) => crate::ui::step_edit::keep_uneditable(o.inner(), made),
            None => made,
        })
    }

    fn group_values(&mut self, ui: &mut egui::Ui, columns: &[String]) {
        ui.horizontal(|ui| {
            kit::label(ui, "Values");
            if !self.pivot.aggs.is_empty() && theme::xs_button(ui, "Remove all").clicked() {
                self.pivot.aggs.clear();
            }
        });
        if self.pivot.aggs.is_empty() {
            kit::empty(ui, "No value yet. Add one below.");
        }
        let mut remove = None;
        for (i, a) in self.pivot.aggs.iter().enumerate() {
            let (_, gone) = kit::list_row(ui, &a.alias, &value_words(a), None, |ui| theme::xs_button(ui, "Remove").clicked());
            if gone {
                remove = Some(i);
            }
        }
        if let Some(i) = remove {
            self.pivot.aggs.remove(i);
        }
        kit::gap(ui);
        let why = self.group_value_problem(columns);
        let p = &mut self.pivot;
        let weighted = p.new_func == AggFunc::WeightedAvg;
        kit::side_by_side(ui, if weighted { 3 } else { 2 }, |cols| {
            let functions: Vec<(AggFunc, String)> = AggFunc::all().iter().map(|f| (*f, f.label().to_string())).collect();
            if let Some(ui) = cols.get_mut(0) {
                kit::choice_box(ui, "piv_func", "Calculation", &mut p.new_func, &functions);
            }
            if let Some(ui) = cols.get_mut(1) {
                kit::column_box(ui, "piv_tgt", "Column", &mut p.new_target, columns, None);
            }
            if let Some(ui) = cols.get_mut(2) {
                kit::column_box(ui, "piv_wgt", "Weighted by", &mut p.new_weight, columns, None);
            }
        });
        kit::gap(ui);
        kit::side_by_side(ui, 3, |cols| {
            let [name, format, decimals] = cols else { return };
            kit::text_box(name, "Name", &mut p.new_alias);
            let formats: Vec<(MetricFormatType, String)> = MetricFormatType::all().iter().map(|f| (*f, f.label().to_string())).collect();
            kit::choice_box(format, "piv_fmt", "Number format", &mut p.new_fmt.fmt_type, &formats);
            kit::number_box(decimals, "Decimals", &mut p.new_fmt.decimals, 0..=6, 0.1, ""); // not a size: a drag speed
        });
        kit::gap(ui);
        if kit::small_button(ui, "Add value", why.is_none(), why.as_deref().unwrap_or_default()).clicked() {
            p.aggs.push(AggSpec {
                target_col: p.new_target.clone(),
                func: p.new_func,
                weight_col: weighted.then(|| p.new_weight.clone()),
                alias: p.new_alias.trim().to_string(),
                format_spec: p.new_fmt,
            });
        }
    }

    pub(crate) fn render_pivot_modal(&mut self, ctx: &egui::Context, avail_cols: Vec<String>) -> ModalOutcome {
        let mut close = false;
        let mut open = true;
        let mut step: Option<(TransformStep, bool)> = None;
        let editing = self.editing.is_some();
        let problem = self.group_problem(&avail_cols);
        let made = self.group_step();
        let view = self.live_step(ctx, problem.clone().map_or_else(|| made.clone().ok_or_else(String::new), Err));
        theme::modal(GROUP_TITLE).large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            d.split(
                None,
                true,
                |ui| {
                    if let Some(e) = &self.pivot.convert_error {
                        kit::strip(ui, kit::Tone::Stopped, e);
                        kit::gap(ui);
                    }
                    kit::label(ui, "Group by");
                    let names: Vec<String> = self.pivot.group_cols.iter().map(|(n, _)| n.clone()).collect();
                    let mut picked: Vec<String> = self.pivot.group_cols.iter().filter(|(_, on)| *on).map(|(n, _)| n.clone()).collect();
                    egui::ScrollArea::vertical().id_salt("group_by").max_height(theme::GROUP_LIST_H).auto_shrink([false, true]).show(ui, |ui| kit::tick_list(ui, "group_by", &names, &mut picked));
                    for (n, on) in &mut self.pivot.group_cols {
                        *on = picked.contains(n);
                    }
                    kit::gap(ui);
                    self.group_values(ui, &avail_cols);
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |cols| {
                        let [left, _] = cols else { return };
                        kit::number_box(left, "Keep only the first rows (0 = all)", &mut self.pivot.top_n, 0..=10000, 0.2, ""); // not a size: a drag speed
                    });
                    if !editing {
                        kit::gap(ui);
                        crate::ui::kit::controls::checkbox(ui, &mut self.pivot.open_in_new_tab, "Open in a new tab");
                    }
                },
                |ui| view.show(ui),
            );
            let note = if editing { kit::words::EDIT } else if self.pivot.open_in_new_tab { kit::words::NEW_TAB } else { kit::words::UNDO };
            d.footer_note(note, |ui| {
                if kit::main_button(ui, if editing { "Save step" } else { "Create summary" }, problem.as_deref()) {
                    step = made.clone().map(|s| (s, self.pivot.open_in_new_tab));
                    close = true;
                }
                if editing && ui.button("Convert to new pivot\u{2026}").on_hover_text("Turns this step into one the Pivots page can edit. You see the column names that change before anything is converted.").clicked() {
                    match made.as_ref().map(micro_parquet::pivot_table::convert_group_by_pivot) {
                        Some(Ok(c)) => {
                            self.pivot.convert = Some(c);
                            self.pivot.convert_error = None;
                        }
                        Some(Err(e)) => self.pivot.convert_error = Some(format!("{e:#}")),
                        None => {}
                    }
                }
                if ui.button(kit::words::CANCEL).clicked() {
                    close = true;
                }
            });
        });
        if self.pivot.convert.is_some() && self.render_pivot_convert_confirm(ctx) == Some(true) {
            close = true;
        }
        if close || !open {
            self.pivot.convert_error = None;
        }
        ModalOutcome { close: close || !open, step }
    }
}

impl MicroParquetApp {
    /// The confirmation of "Convert to new pivot": lists the output columns whose names change and
    /// what else changes. `Some(true)` when the step was converted (close the older dialog),
    /// `Some(false)` when the user went back.
    pub(crate) fn render_pivot_convert_confirm(&mut self, ctx: &egui::Context) -> Option<bool> {
        let conv = self.pivot.convert.clone()?;
        let mut result: Option<bool> = None;
        let mut open = true;
        theme::modal(CONVERT_TITLE).small().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                if conv.renames.is_empty() {
                    kit::strip(ui, kit::Tone::Good, "No column name changes.");
                } else {
                    kit::strip(ui, kit::Tone::Look, "These column names will change. Later steps and saved macros that use the old names must be changed to the new ones.");
                    kit::gap(ui);
                    let rows: Vec<Vec<kit::Cell>> = conv.renames.iter().map(|(old, new)| vec![kit::Cell::mono(old), kit::Cell::mono(new)]).collect();
                    kit::grid(ui, &["Name now", "New name"], &rows, None);
                }
                if !conv.notes.is_empty() {
                    kit::gap(ui);
                    kit::label(ui, "What else changes");
                    for n in &conv.notes {
                        kit::note(ui, format!("\u{2022} {n}"));
                    }
                }
            });
            d.footer_note("Nothing has changed yet.", |ui| {
                if theme::primary_button(ui, "Convert").clicked() {
                    result = Some(true);
                }
                if ui.button("Back").clicked() {
                    result = Some(false);
                }
            });
        });
        if !open {
            result = Some(false);
        }
        match result {
            Some(true) => {
                self.apply_pivot_conversion(conv);
                self.pivot.convert = None;
                Some(true)
            }
            Some(false) => {
                self.pivot.convert = None;
                Some(false)
            }
            None => None,
        }
    }

    /// Replaces the step being edited by the new pivot step, in place (the tab's other steps stay).
    pub(crate) fn apply_pivot_conversion(&mut self, conv: micro_parquet::pivot_table::PivotConversion) {
        let Some(ed) = self.editing.clone() else {
            return;
        };
        let Some(pos) = self.tabs.iter().position(|t| t.id == ed.tab_id) else {
            self.status_message = "The tab of the edited step was closed; nothing was changed.".to_string();
            return;
        };
        self.active_tab = pos;
        let was_off = self.tabs.get(pos).and_then(|t| t.steps.get(ed.index)).is_some_and(|s| s.is_skipped());
        let mut step = TransformStep::from_pivot_spec(conv.spec);
        if was_off {
            step = TransformStep::Skipped { step: Box::new(step) };
        }
        let status = format!("Step {} converted to the new pivot.", ed.index + 1);
        self.replace_step_in_active_tab(ed.index, step, &status);
        self.selected_step = Some(ed.index);
    }
}
