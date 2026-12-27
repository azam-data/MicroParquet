//! The older calculated column: one column and a number (or a second column), with + − × ÷. New ones are made in Add Column; this window
//! edits the steps saved before it, on the window guide (docs/v6-old-builders-decisions.md).

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct CalcState {
    pub new_col: String,
    pub left_col: String,
    pub op: MathOp,
    pub right_is_col: bool,
    pub right_val: String,
}

impl Default for CalcState {
    fn default() -> Self {
        Self {
            new_col: "Balance_Crore".to_string(),
            left_col: "Balance".to_string(),
            op: MathOp::Div,
            right_is_col: false,
            right_val: "10000000".to_string(),
        }
    }
}

/// The window's title.
pub(crate) const CALC_TITLE: &str = "Calculated column";

const OPERATIONS: [(MathOp, &str); 4] = [(MathOp::Add, "Add (+)"), (MathOp::Sub, "Subtract (\u{2212})"), (MathOp::Mul, "Multiply (\u{d7})"), (MathOp::Div, "Divide (\u{f7})")];

impl MicroParquetApp {
    /// Why the column cannot be made yet.
    fn calc_problem(&self, columns: &[String]) -> Option<String> {
        let c = &self.calc;
        let known = |name: &String| columns.contains(name);
        if c.new_col.trim().is_empty() {
            return Some("Type a name for the new column.".to_string());
        }
        if !known(&c.left_col) {
            return Some(if c.left_col.is_empty() { "Choose a column.".to_string() } else { format!("The table has no column '{}'. Choose another.", c.left_col) });
        }
        if c.right_is_col {
            return (!known(&c.right_val)).then(|| if c.right_val.is_empty() { "Choose the second column.".to_string() } else { format!("The table has no column '{}'. Choose another.", c.right_val) });
        }
        match micro_parquet::engine::parse_math_scalar(&c.new_col, &c.right_val) {
            Ok(v) if v == 0.0 && c.op == MathOp::Div => Some("A column cannot be divided by 0.".to_string()),
            Ok(_) => None,
            Err(_) => Some("Type a number, such as 10000000 or 0.5.".to_string()),
        }
    }

    pub(crate) fn render_calc_modal(&mut self, ctx: &egui::Context, avail_cols: Vec<String>) -> ModalOutcome {
        let mut close = false;
        let mut open = true;
        let mut step: Option<(TransformStep, bool)> = None;
        let editing = self.editing.is_some();
        let problem = self.calc_problem(&avail_cols);
        let made = self.tool_step(&ActiveToolModal::MathFormula);
        let view = self.live_step(ctx, problem.clone().map_or_else(|| made.clone().ok_or_else(String::new), Err));
        theme::modal(CALC_TITLE).large().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            d.split(
                None,
                true,
                |ui| {
                    let c = &mut self.calc;
                    kit::text_box(ui, "New column name", &mut c.new_col);
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |cols| {
                        let [left, right] = cols else { return };
                        kit::column_box(left, "math_l", "Column", &mut c.left_col, &avail_cols, None);
                        kit::choice_box(right, "math_op", "Operation", &mut c.op, &OPERATIONS.map(|(o, t)| (o, t.to_string())));
                    });
                    kit::gap(ui);
                    let before = c.right_is_col;
                    kit::switch(ui, "With", &mut c.right_is_col, &[(false, "A number"), (true, "Another column")]);
                    if c.right_is_col != before {
                        c.right_val.clear();
                    }
                    kit::gap(ui);
                    if c.right_is_col {
                        kit::column_box(ui, "math_r_col", "Second column", &mut c.right_val, &avail_cols, None);
                    } else {
                        kit::mono_box(ui, "Number", &mut c.right_val);
                    }
                },
                |ui| view.show(ui),
            );
            d.footer_note(if editing { kit::words::EDIT } else { kit::words::UNDO }, |ui| {
                if kit::main_button(ui, if editing { "Save step" } else { "Add column" }, problem.as_deref()) {
                    step = made.map(|s| (s, false));
                    close = true;
                }
                if ui.button(kit::words::CANCEL).clicked() {
                    close = true;
                }
            });
        });
        ModalOutcome { close: close || !open, step }
    }
}
