//! Screen module `conditional` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct CondState {
    pub new_col: String,
    pub rules: Vec<CondRule>,
    pub fallback: String,
    pub as_float: bool,
    /// What a blank on either side of a rule gives (default: a blank cell).
    pub blank_choice: BlankChoice,
    /// The text for `BlankChoice::Value`.
    pub blank_text: String,
    /// The table the step is added to, for the live preview (read again for another table or step).
    pub table: Option<crate::ui::v6::data_tools::DataToolState>,
    /// Which table that is: the tab, the step being edited and the tab's steps.
    pub table_of: String,
    /// Where the value pickers' buttons were drawn (tests).
    pub pick_buttons: Vec<(usize, egui::Rect)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlankChoice {
    /// The result is a blank cell.
    Blank,
    /// The result is the text (or number) typed next to it.
    Value,
    /// The rule does not match: the next rule decides (what steps saved before this choice do).
    Skip,
}

impl CondState {
    /// The choice as the step stores it.
    pub fn blank_rule(&self) -> BlankRule {
        match self.blank_choice {
            BlankChoice::Blank => BlankRule::Result(String::new()),
            BlankChoice::Value => BlankRule::Result(self.blank_text.clone()),
            BlankChoice::Skip => BlankRule::FallThrough,
        }
    }

    /// Why the step cannot be added yet; the engine says the rest in the preview.
    fn missing(&self, taken: impl Fn(&str) -> bool) -> Option<String> {
        let name = self.new_col.trim();
        if name.is_empty() {
            return Some("Give the new column a name.".to_string());
        }
        if taken(name) {
            return Some(format!("The table already has a column '{name}'."));
        }
        self.rules.iter().find_map(|r| match (r.col_name.is_empty(), matches!(r.op, FilterOp::IsNull | FilterOp::IsNotNull) || !r.compare_val.trim().is_empty() || !r.values.is_empty()) {
            (true, _) => Some("Pick the column each rule reads.".to_string()),
            (_, false) => Some(if r.compare_is_col { "Pick the column to compare with." } else { "Give each rule a value to compare with." }.to_string()),
            _ => None,
        })
    }

    /// Loads a step's choice into the dialog.
    pub fn set_blank_rule(&mut self, rule: &BlankRule) {
        match rule {
            BlankRule::FallThrough => self.blank_choice = BlankChoice::Skip,
            BlankRule::Result(t) if t.trim().is_empty() => self.blank_choice = BlankChoice::Blank,
            BlankRule::Result(t) => {
                self.blank_choice = BlankChoice::Value;
                self.blank_text = t.clone();
            }
        }
    }
}

impl Default for CondState {
    fn default() -> Self {
        Self {
            new_col: "New_Category".to_string(),
            rules: vec![CondRule { col_name: String::new(), op: FilterOp::Eq, compare_val: String::new(), output_val: String::new(), compare_is_col: false, values: Vec::new() }],
            fallback: "Other".to_string(),
            as_float: false,
            blank_choice: BlankChoice::Blank,
            blank_text: String::new(),
            table: None,
            table_of: String::new(),
            pick_buttons: Vec::new(),
        }
    }
}

/// The operators of a rule whose value is picked from the column's list.
pub fn is_rule_pick_op(op: FilterOp) -> bool {
    matches!(op, FilterOp::Eq | FilterOp::NotEq | FilterOp::InList | FilterOp::NotInList)
}

/// What a rule has picked: its values, or (an old rule) the text typed as its value.
pub fn rule_selection(r: &CondRule) -> Vec<String> {
    if !r.values.is_empty() {
        return r.values.clone();
    }
    let t = r.compare_val.trim();
    if t.is_empty() {
        Vec::new()
    } else if matches!(r.op, FilterOp::InList | FilterOp::NotInList) {
        t.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
    } else {
        vec![t.to_string()]
    }
}

/// After a change in the picker: one value is "=", several are "In list" ("≠" / "Not in list" for the opposite).
pub fn normalize_rule_pick(r: &mut CondRule) {
    let negative = matches!(r.op, FilterOp::NotEq | FilterOp::NotInList);
    r.op = match (negative, r.values.len()) {
        (false, 0 | 1) => FilterOp::Eq,
        (false, _) => FilterOp::InList,
        (true, 0 | 1) => FilterOp::NotEq,
        (true, _) => FilterOp::NotInList,
    };
    r.compare_val = r.values.join(", ");
}

impl MicroParquetApp {
    /// v6: the prototype's Conditional Column window (`renderAddColumnDialog`, kind 'conditional'), with what the app had before: every
    /// comparison, values picked from the column's list, a comparison with another column, a number as the result and what a blank gives.
    pub(crate) fn render_conditional_modal(&mut self, ctx: &egui::Context, avail_cols: Vec<String>) -> ModalOutcome {
        use crate::ui::v6::add_column::{ink_of, input, label, preview, sheet, small_bold, text_field, Sheet};
        let tk = *theme::tokens(self.dark_mode);
        let ink = ink_of(self.dark_mode);
        let mut picker = std::mem::take(&mut self.picker);
        let totals = self.picker_totals.clone();
        let sort_lists = self.sort_lists.lists.clone();
        let calendar = self.calendar();
        let mut ask_values: Option<(String, Option<String>)> = None;
        let mut picker_buttons_seen: Vec<(usize, egui::Rect)> = Vec::new();

        // the table before this step, and its first rows with the new column
        let at = self.editing.as_ref().filter(|e| e.tool == ActiveToolModal::ConditionalCol).map(|e| e.index);
        let (table_name, table_of) = self.tabs.get(self.active_tab).map(|t| (t.title.clone(), format!("{} {at:?} {:?}", t.id, t.steps))).unwrap_or_default();
        let mut cond = std::mem::take(&mut self.cond);
        if cond.table.is_none() || (cond.table_of != table_of && !cond.table_of.is_empty()) {
            cond.table = Some(self.table_before(at));
        }
        cond.table_of = table_of;
        let mut table = cond.table.take().unwrap_or_default();
        table.follow(cond.rules.first().map(|r| r.col_name.as_str()).unwrap_or_default());
        let missing = cond.missing(|n| table.has(n));
        let step = TransformStep::ConditionalColumn { new_col: cond.new_col.trim().to_string(), rules: cond.rules.clone(), fallback: cond.fallback.clone(), output_as_float: cond.as_float, blank_result: cond.blank_rule() };
        if missing.is_none() {
            table.refresh_preview(&step, self);
        }
        let shown = table.take_preview();
        let new_col = cond.new_col.clone();
        let ready = missing.is_none() && shown.as_ref().is_none_or(|(_, p)| p.is_ok());

        let (close, go) = sheet(
            ctx,
            &ink,
            &Sheet { heading: "Conditional Column (IF / ELSE)", table: &table_name, new_col: &new_col, ready, editing: at.is_some() },
            &mut |ui| {
                text_field(ui, "New Column Name", &mut cond.new_col, false, &ink);
                ui.add_space(theme::AC_LABEL_GAP);
                crate::ui::kit::controls::checkbox(ui, &mut cond.as_float, "The result is a number");
                ui.add_space(theme::AC_FIELD_GAP);
                label(ui, "IF / ELSE IF Clauses", &ink);
                let mut remove_idx = None;
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(theme::AC_CHIP_GAP, theme::AC_CHIP_GAP);
                    for (idx, rule) in cond.rules.iter_mut().enumerate() {
                        ui.horizontal_wrapped(|ui| {
                            let word = egui::RichText::new(if idx == 0 { "IF" } else { "ELSE" }).font(egui::FontId::new(theme::AC_RULE_WORD, theme::family_semibold())).color(ink.accent);
                            ui.add_sized([theme::AC_RULE_WORD_W, ui.spacing().interact_size.y], egui::Label::new(word));
                            column_combo(ui, format!("cc_col_{idx}"), theme::AC_RULE_COL_W, &mut rule.col_name, &avail_cols);
                            theme::sized_combo(ui, theme::AC_RULE_OP_W, |ui| {
                                crate::ui::kit::controls::combo::from_id_salt(format!("cc_op_{idx}")).width(theme::AC_RULE_OP_W).selected_text(short_op(rule.op)).show_ui(ui, |ui| {
                                    for op in FilterOp::all() {
                                        ui.selectable_value(&mut rule.op, *op, op.label());
                                    }
                                });
                            });
                            if !matches!(rule.op, FilterOp::IsNull | FilterOp::IsNotNull) {
                                // the right-hand side: a value, or another column
                                theme::sized_combo(ui, theme::AC_RULE_KIND_W, |ui| {
                                    crate::ui::kit::controls::combo::from_id_salt(format!("cc_rhs_{idx}")).width(theme::AC_RULE_KIND_W).selected_text(if rule.compare_is_col { "column" } else { "value" }).show_ui(ui, |ui| {
                                        ui.selectable_value(&mut rule.compare_is_col, false, "value");
                                        ui.selectable_value(&mut rule.compare_is_col, true, "column");
                                    });
                                });
                                if rule.compare_is_col {
                                    column_combo(ui, format!("cc_cmp_{idx}"), theme::AC_RULE_COL_W, &mut rule.compare_val, &avail_cols);
                                } else if is_rule_pick_op(rule.op) {
                                    if picker.owner == Some(idx) && picker.field != rule.col_name {
                                        picker.owner = None;
                                    }
                                    let n = rule_selection(rule).len();
                                    let label = format!("{}  \u{25be}", micro_parquet::value_picker::picker_summary(n, false, totals.get(&rule.col_name).copied()));
                                    let b = ui.add(egui::Button::new(label).min_size(egui::vec2(theme::AC_RULE_VALUE_W, 0.0)));
                                    picker_buttons_seen.push((idx, b.rect));
                                    if b.clicked() && picker.toggle(idx, &rule.col_name) {
                                        ask_values = Some((rule.col_name.clone(), None));
                                    }
                                } else {
                                    ui.add(egui::TextEdit::singleline(&mut rule.compare_val).font(egui::FontId::monospace(theme::AC_TABLE_TEXT)).desired_width(theme::AC_RULE_VALUE_W - 2.0 * theme::AC_CARD_PAD));
                                }
                            }
                            ui.label(small_bold("THEN", ink.muted));
                            ui.add(egui::TextEdit::singleline(&mut rule.output_val).hint_text("result").desired_width(theme::AC_RULE_VALUE_W - 2.0 * theme::AC_CARD_PAD));
                            if ui.add(egui::Button::new(egui::RichText::new(theme::ph::X).color(ink.muted)).frame(false)).on_hover_text("Remove this clause").clicked() {
                                remove_idx = Some(idx);
                            }
                        });
                        // the picker of this rule, open under it (blanks have their own result, set below)
                        if picker.owner == Some(idx) && !rule.compare_is_col && is_rule_pick_op(rule.op) {
                            let mut values = rule_selection(rule);
                            let mut blank = false;
                            let order = crate::ui::value_picker::picker_order(&sort_lists, &rule.col_name);
                            picker.calendar = calendar;
                            let out = crate::ui::value_picker::picker_body(ui, &tk, &mut picker, &mut values, &mut blank, false, &order);
                            if out.changed {
                                rule.values = values;
                                normalize_rule_pick(rule);
                            }
                            if let Some(req) = out.request {
                                ask_values = Some((picker.field.clone(), req));
                            }
                        }
                    }
                    if ui.button("+ Add Clause").clicked() {
                        let (col_name, op) = cond.rules.last().map(|r| (r.col_name.clone(), r.op)).unwrap_or((avail_cols.first().cloned().unwrap_or_default(), FilterOp::Eq));
                        cond.rules.push(CondRule { col_name, op, compare_val: String::new(), output_val: String::new(), compare_is_col: false, values: Vec::new() });
                    }
                });
                if let Some(i) = remove_idx.filter(|_| cond.rules.len() > 1) {
                    cond.rules.remove(i);
                    picker.owner = None;
                }
                ui.add_space(theme::AC_FIELD_GAP);
                label(ui, "ELSE (Fallback Output)", &ink);
                input(ui, &mut cond.fallback, false);
                ui.add_space(theme::AC_FIELD_GAP);
                // a blank on either side of a rule (a column that is empty) is not "no": it gets its own result
                label(ui, "If either side of a rule is blank, the result is", &ink);
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut cond.blank_choice, BlankChoice::Blank, "blank");
                    ui.selectable_value(&mut cond.blank_choice, BlankChoice::Value, "this value");
                    if cond.blank_choice == BlankChoice::Value {
                        ui.add(egui::TextEdit::singleline(&mut cond.blank_text).desired_width(theme::FIELD_W_S));
                    }
                    ui.selectable_value(&mut cond.blank_choice, BlankChoice::Skip, "no match (try the next rule)").on_hover_text("What steps saved before this choice existed do: a blank never matches, so the next rule or ELSE decides.");
                });
                if let Some(why) = &missing {
                    ui.add_space(theme::AC_FIELD_GAP);
                    ui.label(egui::RichText::new(why).size(theme::AC_TABLE_TEXT).color(ink.muted));
                }
            },
            &mut |ui| {
                if missing.is_none() {
                    preview(ui, None, shown.as_ref().map(|(_, p)| p), &ink);
                }
            },
        );
        table.keep_preview(shown);
        cond.table = Some(table);
        cond.pick_buttons = picker_buttons_seen;
        self.cond = cond;
        self.picker = picker;
        if let Some((field, search)) = ask_values {
            self.picker.field = field;
            self.picker_request(search);
        }
        let step = if go { self.tool_step(&ActiveToolModal::ConditionalCol).map(|s| (s, false)) } else { None };
        if close || go {
            self.cond.table = None;
            self.cond.table_of.clear();
        }
        ModalOutcome { close: close || go, step }
    }
}

fn column_combo(ui: &mut egui::Ui, id: String, width: f32, value: &mut String, columns: &[String]) {
    theme::sized_combo(ui, width, |ui| {
        crate::ui::colpick::SearchCombo::from_id_salt(id).width(width).selected_text(if value.is_empty() { "column\u{2026}" } else { value.as_str() }).show_ui(ui, columns.len(), |ui, q| {
            for c in columns.iter().filter(|c| crate::ui::colpick::hit(q, c)) {
                ui.selectable_value(value, c.clone(), c);
            }
        });
    });
}

/// The comparison as the closed list shows it: ">=" of ">= (Greater or Equal)".
fn short_op(op: FilterOp) -> &'static str {
    let l = op.label();
    if l.starts_with(['=', '!', '<', '>']) { l.split(" (").next().unwrap_or(l) } else { l }
}
