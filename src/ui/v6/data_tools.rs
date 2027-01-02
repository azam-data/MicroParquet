//! v6 T1: the dialogs of the Data page's tools: Append, Keep rows, Unpivot, Split Column and the prototype's Add Column
//! windows (Bin / Bucket, Index, Duplicate, Window / Rank), with a live 6-row preview of what the step makes. Also the two
//! tools with no dialog that need the table first: Fill Down and Detect Types. Every value comes from the engine.

use crate::app::{ActiveToolModal, MicroParquetApp};
use crate::ui::theme;
use crate::ui::window_kit as kit;
use crate::ui::ModalOutcome;
use micro_parquet::commands::CommandId;
use micro_parquet::engine::{apply_steps_to, compile_tab_lazy};
use micro_parquet::models::{grid_cell_text, SqlJoinKind, TabSource, TransformStep};
use micro_parquet::table_steps::{self as ts, KeepWhich, WindowFunc};
use micro_parquet::window_preview::Outcome;
use polars::prelude::*;

/// The most rows the preview of a window step reads (a rank needs every row).
const WINDOW_PREVIEW_ROWS: usize = 500_000;
const PREVIEW_ROWS: IdxSize = 6;
/// The bin presets: the prototype's two, as edges the person can change.
pub(super) const BIN_PRESETS: [(&str, &str); 2] = [("Balance tiers", "25000000, 50000000, 100000000"), ("Rate bands", "6, 9")];

pub mod words {
    pub const APPLY_COLUMN: &str = "Apply & Add Column";
    pub const SAVE_STEP: &str = "Save step";
    pub const CANCEL: &str = crate::ui::window_kit::words::CANCEL;
    pub const NOTE: &str = crate::ui::window_kit::words::UNDO;
    pub const PREVIEW: &str = "LIVE 6-ROW OUTPUT PREVIEW";
    pub const EXPRESSION: &str = "Expression";
    pub const NO_EXPRESSION: &str = "Type an expression, or click a field above to start one.";
    pub const NO_ROWS: &str = "The preview has no rows.";
}

/// The preview's cells (the first row is the heading), which columns hold numbers and which one the step adds.
pub(crate) struct Preview {
    pub rows: Vec<Vec<String>>,
    pub numeric: Vec<bool>,
    /// The first column the step adds.
    pub new_from: usize,
}

/// The open tool and what was typed into it.
#[derive(Default)]
pub struct DataToolState {
    pub(super) kind: Option<CommandId>,
    pub(super) columns: Vec<(String, DataType)>,
    pub(super) column: String,
    pub(super) new_col: String,
    pub(super) other_tab: usize,
    pub(super) count: String,
    pub(super) first: String,
    pub(super) picked: Vec<String>,
    pub(super) others: bool,
    pub(super) delimiter: String,
    pub(super) parts: String,
    pub(super) preset: usize,
    pub(crate) edges: String,
    pub(super) start: String,
    pub(super) step: String,
    pub(super) func: WindowFunc,
    pub(super) partition: String,
    pub(super) formula: String,
    /// The table before the new step.
    pub(super) input: Option<LazyFrame>,
    /// The step the preview was made for, and the preview.
    pub(super) preview: Option<(String, Result<Preview, String>)>,
}

fn title(kind: CommandId) -> &'static str {
    match kind {
        CommandId::AppendTabs => "Append (Stack)",
        CommandId::KeepTopRows | CommandId::KeepBottomRows | CommandId::KeepRowRange => "Keep rows",
        CommandId::Unpivot => "Unpivot columns",
        CommandId::SplitColumn => "Split Column",
        CommandId::CalcColumn => "Add Column \u{b7} Calculated Column",
        CommandId::BinColumn => "Add Column \u{b7} Bin / Bucket Column",
        CommandId::IndexColumn => "Add Column \u{b7} Index Column",
        CommandId::DuplicateColumn => "Add Column \u{b7} Duplicate Column",
        CommandId::WindowColumn => "Add Column \u{b7} Window / Rank Function",
        _ => "",
    }
}

pub(super) fn unused(columns: &[(String, DataType)], wanted: &str) -> String {
    let taken = |n: &str| columns.iter().any(|(c, _)| c == n);
    if !taken(wanted) {
        return wanted.to_string();
    }
    (2..).map(|i| format!("{wanted}_{i}")).find(|n| !taken(n)).unwrap_or_default()
}

fn whole(text: &str, what: &str) -> Result<i64, String> {
    text.trim().parse::<i64>().map_err(|_| format!("{what}: type a whole number."))
}

impl DataToolState {
    /// The preview shows column `c` beside the result.
    pub(crate) fn follow(&mut self, c: &str) {
        if self.column != c {
            self.column = c.to_string();
            self.preview = None;
        }
    }

    pub(crate) fn has(&self, column: &str) -> bool {
        self.columns.iter().any(|(c, _)| c == column)
    }

    /// Works the preview out again when `step` is not the one it was made for.
    pub(crate) fn refresh_preview(&mut self, step: &TransformStep, app: &MicroParquetApp) {
        let key = format!("{step:?}");
        if self.preview.as_ref().is_none_or(|(k, _)| *k != key) {
            let rows = self.rows_for(step, app);
            self.preview = Some((key, rows));
        }
    }

    pub(crate) fn take_preview(&mut self) -> Option<(String, Result<Preview, String>)> {
        self.preview.take()
    }

    pub(crate) fn keep_preview(&mut self, p: Option<(String, Result<Preview, String>)>) {
        self.preview = p;
    }

    /// The window of a step this module makes, filled in with the step's settings (the inverse of `build`).
    pub(crate) fn set_from_step(&mut self, step: &TransformStep) {
        self.count = "100".into();
        self.first = "1".into();
        let kind = match step.clone() {
            TransformStep::FormulaColumn { new_col, formula } => {
                self.new_col = new_col;
                self.formula = formula;
                CommandId::CalcColumn
            }
            TransformStep::KeepRows { keep, first, count } => {
                self.count = count.to_string();
                if keep == KeepWhich::Range {
                    self.first = first.to_string();
                }
                match keep {
                    KeepWhich::Top => CommandId::KeepTopRows,
                    KeepWhich::Bottom => CommandId::KeepBottomRows,
                    KeepWhich::Range => CommandId::KeepRowRange,
                }
            }
            TransformStep::Unpivot { columns, others } => {
                self.picked = columns;
                self.others = others;
                CommandId::Unpivot
            }
            TransformStep::SplitColumn { column, delimiter, parts } => {
                self.column = column;
                self.delimiter = delimiter;
                self.parts = parts.to_string();
                CommandId::SplitColumn
            }
            TransformStep::BinColumn { column, new_col, edges } => {
                self.column = column;
                self.new_col = new_col;
                // the preset with these edges is ticked; edges of one's own tick none
                self.preset = BIN_PRESETS.iter().position(|(_, e)| ts::parse_edges(e).is_ok_and(|e| e == edges)).unwrap_or(BIN_PRESETS.len());
                self.edges = edges.iter().map(f64::to_string).collect::<Vec<_>>().join(", ");
                CommandId::BinColumn
            }
            TransformStep::IndexColumn { new_col, start, step } => {
                self.new_col = new_col;
                self.start = start.to_string();
                self.step = step.to_string();
                CommandId::IndexColumn
            }
            TransformStep::DuplicateColumn { column, new_col } => {
                self.column = column;
                self.new_col = new_col;
                CommandId::DuplicateColumn
            }
            TransformStep::WindowColumn { func, partition, order, new_col } => {
                self.func = func;
                self.partition = partition;
                self.column = order;
                self.new_col = new_col;
                CommandId::WindowColumn
            }
            _ => return,
        };
        self.kind = Some(kind);
    }

    pub(super) fn numbers(&self) -> Vec<String> {
        self.columns.iter().filter(|(_, t)| t.is_numeric()).map(|(n, _)| n.clone()).collect()
    }

    pub(super) fn names(&self) -> Vec<String> {
        self.columns.iter().map(|(n, _)| n.clone()).collect()
    }

    /// The step the dialog makes now, or why it cannot yet.
    pub(crate) fn build(&self) -> Result<TransformStep, String> {
        let kind = self.kind.ok_or_else(|| "No tool is open.".to_string())?;
        let need = |c: &str| if c.is_empty() { Err("Pick a column.".to_string()) } else { Ok(c.to_string()) };
        let name = || if self.new_col.trim().is_empty() { Err("Give the new column a name.".to_string()) } else if self.columns.iter().any(|(c, _)| c == self.new_col.trim()) { Err(format!("The table already has a column '{}'.", self.new_col.trim())) } else { Ok(self.new_col.trim().to_string()) };
        Ok(match kind {
            CommandId::KeepTopRows | CommandId::KeepBottomRows | CommandId::KeepRowRange => {
                let count = whole(&self.count, "Number of rows")?;
                let first = if kind == CommandId::KeepRowRange { whole(&self.first, "First row")? } else { 0 };
                if count < 1 || (kind == CommandId::KeepRowRange && first < 1) {
                    return Err("The numbers must be 1 or more.".to_string());
                }
                let keep = match kind {
                    CommandId::KeepTopRows => KeepWhich::Top,
                    CommandId::KeepBottomRows => KeepWhich::Bottom,
                    _ => KeepWhich::Range,
                };
                TransformStep::KeepRows { keep, first: first as u64, count: count as u64 }
            }
            CommandId::Unpivot => {
                if self.picked.is_empty() {
                    return Err("Tick at least one column.".to_string());
                }
                if self.others && self.picked.len() == self.columns.len() {
                    return Err("Leave at least one column unticked to unpivot.".to_string());
                }
                TransformStep::Unpivot { columns: self.picked.clone(), others: self.others }
            }
            CommandId::SplitColumn => {
                let parts = whole(&self.parts, "Number of columns")?;
                if self.delimiter.is_empty() {
                    return Err("Type the character or text to split at.".to_string());
                }
                if !(2..=i64::from(ts::MAX_PARTS)).contains(&parts) {
                    return Err(format!("The number of columns must be from 2 to {}.", ts::MAX_PARTS));
                }
                TransformStep::SplitColumn { column: need(&self.column)?, delimiter: self.delimiter.clone(), parts: parts as u32 }
            }
            CommandId::CalcColumn => {
                let new_col = name()?;
                if self.formula.trim().is_empty() {
                    return Err(words::NO_EXPRESSION.to_string());
                }
                TransformStep::FormulaColumn { new_col, formula: self.formula.trim().to_string() }
            }
            CommandId::BinColumn => TransformStep::BinColumn { column: need(&self.column)?, new_col: name()?, edges: ts::parse_edges(&self.edges).map_err(|e| e.to_string())? },
            CommandId::IndexColumn => TransformStep::IndexColumn { new_col: name()?, start: whole(&self.start, "Starting index")?, step: whole(&self.step, "Step increment")? },
            CommandId::DuplicateColumn => TransformStep::DuplicateColumn { column: need(&self.column)?, new_col: name()? },
            CommandId::WindowColumn => {
                let order = need(&self.column)?;
                if self.func == WindowFunc::RunningTotal && ts::is_rate_name(&order) {
                    return Err(format!("'{order}' is a rate. Rates are not added up (their total is a balance-weighted average)."));
                }
                TransformStep::WindowColumn { func: self.func, partition: self.partition.clone(), order, new_col: name()? }
            }
            _ => return Err("No tool is open.".to_string()),
        })
    }

    /// Up to 6 rows of the first columns and the new ones, as the grid would write them (header row first).
    pub(super) fn rows_for(&self, step: &TransformStep, app: &MicroParquetApp) -> Result<Preview, String> {
        let input = self.input.clone().ok_or_else(|| "The table could not be read.".to_string())?;
        let whole_table = matches!(step, TransformStep::WindowColumn { .. });
        if whole_table && app.tabs.get(app.active_tab).is_some_and(|t| t.total_rows > WINDOW_PREVIEW_ROWS) {
            return Err("This table is large, so the ranks are worked out when you apply the step.".to_string());
        }
        let input = if whole_table { input } else { input.limit(PREVIEW_ROWS) };
        let df = apply_steps_to(input, std::slice::from_ref(step)).and_then(|lf| Ok(lf.limit(PREVIEW_ROWS).collect()?)).map_err(|e| format!("{e:#}"))?;
        let old = |n: &str| self.columns.iter().any(|(c, _)| c == n);
        let shown: Vec<&Series> = df.get_columns().iter().filter(|c| !old(c.name())).collect();
        // the first two columns and the one the step reads say which row it is
        let mut context: Vec<&Series> = df.get_columns().iter().filter(|c| old(c.name())).take(2).collect();
        if let Ok(c) = df.column(&self.column) {
            if !context.iter().any(|x| x.name() == c.name()) {
                context.push(c);
            }
        }
        let new_from = context.len();
        context.extend(shown);
        let empty = Default::default();
        let formats = app.tabs.get(app.active_tab).map(|t| &t.col_formats).unwrap_or(&empty);
        let mut rows = vec![context.iter().map(|c| c.name().to_string()).collect::<Vec<_>>()];
        for i in 0..df.height() {
            rows.push(context.iter().map(|c| grid_cell_text(c, i, formats, app.num_format, app.global_decimals).unwrap_or_else(|| "(blank)".to_string())).collect());
        }
        Ok(Preview { rows, numeric: context.iter().map(|c| c.dtype().is_numeric()).collect(), new_from })
    }
}

impl MicroParquetApp {
    /// The table of the active tab as its steps leave it.
    fn active_input(&self) -> Result<LazyFrame, String> {
        self.input_before(usize::MAX)
    }

    /// The table of the active tab before its step `at`.
    fn input_before(&self, at: usize) -> Result<LazyFrame, String> {
        let tab = self.tabs.get(self.active_tab).ok_or_else(|| "Open a table first.".to_string())?;
        compile_tab_lazy(&tab.source, &tab.steps[..tab.exec_steps.min(tab.steps.len()).min(at)], &self.paths.temp_dir).map_err(|e| format!("{e:#}"))
    }

    /// The table a new column is added to (or was: `at` is the step being edited), for the window's live preview.
    pub(crate) fn table_before(&self, at: Option<usize>) -> DataToolState {
        let input = self.input_before(at.unwrap_or(usize::MAX));
        let mut s = DataToolState { kind: Some(CommandId::Conditional), ..Default::default() };
        if let Ok(mut lf) = input {
            s.columns = lf.collect_schema().map(|sch| sch.iter().map(|(n, t)| (n.to_string(), t.clone())).collect()).unwrap_or_default();
            s.input = Some(lf);
        }
        s
    }

    /// Conditional Column with an empty first rule on the selected column, else on the first number.
    pub(crate) fn open_conditional(&mut self) {
        let table = self.table_before(None);
        let column = self.selected_column.clone().filter(|c| table.columns.iter().any(|(n, _)| n == c)).or_else(|| table.numbers().first().cloned()).or_else(|| table.names().first().cloned()).unwrap_or_default();
        let number = table.numbers().contains(&column);
        let mut cond = crate::ui::conditional::CondState { new_col: unused(&table.columns, "New_Category"), ..Default::default() };
        if let Some(rule) = cond.rules.first_mut() {
            rule.col_name = column;
            rule.op = if number { micro_parquet::models::FilterOp::Gte } else { micro_parquet::models::FilterOp::Eq };
        }
        cond.table = Some(table);
        self.cond = cond;
        self.active_tool = ActiveToolModal::ConditionalCol;
    }

    pub(crate) fn open_data_tool(&mut self, id: CommandId) {
        let mut input = match self.active_input() {
            Ok(lf) => lf,
            Err(e) => {
                self.status_message = e;
                return;
            }
        };
        let columns: Vec<(String, DataType)> = match input.collect_schema() {
            Ok(s) => s.iter().map(|(n, t)| (n.to_string(), t.clone())).collect(),
            Err(e) => {
                self.status_message = e.to_string();
                return;
            }
        };
        let selected = self.selected_column.clone().filter(|c| columns.iter().any(|(n, _)| n == c));
        let mut s = DataToolState { kind: Some(id), count: "100".into(), first: "1".into(), delimiter: ",".into(), parts: "2".into(), start: "1".into(), step: "1".into(), edges: BIN_PRESETS[0].1.into(), ..Default::default() };
        let is = |c: &Option<String>, f: fn(&DataType) -> bool| c.clone().filter(|c| columns.iter().any(|(n, t)| n == c && f(t)));
        let first_of = |f: fn(&DataType) -> bool| columns.iter().find(|(_, t)| f(t)).map(|(n, _)| n.clone()).unwrap_or_default();
        let number: fn(&DataType) -> bool = |t| t.is_numeric();
        let text: fn(&DataType) -> bool = |t| *t == DataType::String;
        s.column = match id {
            CommandId::SplitColumn => is(&selected, text).unwrap_or_else(|| first_of(text)),
            CommandId::BinColumn | CommandId::WindowColumn => is(&selected, number).unwrap_or_else(|| first_of(number)),
            _ => selected.clone().unwrap_or_else(|| columns.first().map(|c| c.0.clone()).unwrap_or_default()),
        };
        s.picked = selected.into_iter().collect();
        s.new_col = match id {
            CommandId::CalcColumn => unused(&columns, "New_Column"),
            CommandId::BinColumn => unused(&columns, &format!("{}_Bucket", s.column)),
            CommandId::IndexColumn => unused(&columns, "Row_Index"),
            CommandId::DuplicateColumn => unused(&columns, &format!("{}_Copy", s.column)),
            CommandId::WindowColumn => unused(&columns, "Rank"),
            _ => String::new(),
        };
        s.other_tab = (0..self.tabs.len()).find(|i| *i != self.active_tab).unwrap_or(0);
        s.columns = columns;
        s.input = Some(input);
        self.data_tool = s;
        self.active_tool = ActiveToolModal::DataTool;
    }

    /// Fill Down on the selected column.
    pub(crate) fn fill_down_selected(&mut self) {
        match self.selected_column_type() {
            Some((column, _)) => self.push_step_to_active_tab(TransformStep::FillDown { column }, false),
            None => self.status_message = micro_parquet::ribbon::FILL_DOWN_NO_COLUMN.to_string(),
        }
    }

    /// Detect Types: the engine's steps for the text columns that hold only numbers or dates, added at once.
    pub(crate) fn detect_types(&mut self) {
        match self.active_input().and_then(|lf| ts::detect_types(lf).map_err(|e| format!("{e:#}"))) {
            Ok(steps) if steps.is_empty() => self.status_message = "Detect Types: no text column holds only numbers or only dates.".to_string(),
            Ok(steps) => {
                for step in steps {
                    self.push_step_to_active_tab(step, false);
                }
            }
            Err(e) => self.status_message = e,
        }
    }

    /// Adds the dialog's step; a new column that shows like another (a copy, a percent rank) takes its number format.
    pub(super) fn data_tool_format(&mut self, step: &TransformStep) {
        use micro_parquet::models::{ColumnFormatSpec, MetricFormatType};
        let spec = match step {
            TransformStep::DuplicateColumn { column, new_col } => self.tabs.get(self.active_tab).and_then(|t| t.col_formats.get(column)).map(|s| (new_col.clone(), *s)),
            TransformStep::WindowColumn { func: WindowFunc::PercentRank, new_col, .. } => Some((new_col.clone(), ColumnFormatSpec { fmt_type: MetricFormatType::PercentAsIs, decimals: 1 })),
            _ => None,
        };
        if let Some(spec) = spec {
            self.columns.apply_formats = Some(vec![spec]);
        }
    }

    pub(crate) fn render_data_tool_modal(&mut self, ctx: &egui::Context) -> ModalOutcome {
        let Some(kind) = self.data_tool.kind else {
            return ModalOutcome { close: true, step: None };
        };
        if super::add_column::is_add_column(kind) {
            return self.render_add_column(ctx, kind);
        }
        let mut state = std::mem::take(&mut self.data_tool);
        let tabs: Vec<(usize, String)> = self.tabs.iter().enumerate().filter(|(i, _)| *i != self.active_tab).map(|(i, t)| (i, t.title.clone())).collect();
        let append = kind == CommandId::AppendTabs;
        let made: Result<Outcome, String> = if append { self.append_source(state.other_tab).map(|(_, s, _)| Outcome::Table(Box::new(s))) } else { state.build().map(Outcome::Step) };
        let problem = made.as_ref().err().cloned();
        let view = self.live(ctx, made);
        let other = tabs.iter().find(|(i, _)| *i == state.other_tab).map(|(_, t)| t.clone()).unwrap_or_default();
        let (mut open, mut cancel, mut go) = (true, false, false);
        let main = match kind {
            CommandId::AppendTabs => "Append the rows".to_string(),
            CommandId::Unpivot => {
                let n = if state.others { state.columns.len() - state.picked.len().min(state.columns.len()) } else { state.picked.len() };
                format!("Unpivot {n} column{}", if n == 1 { "" } else { "s" })
            }
            CommandId::SplitColumn => "Split column".to_string(),
            _ => "Keep rows".to_string(),
        };
        let editing = self.editing.is_some();
        let main = if editing { words::SAVE_STEP.to_string() } else { main };
        let halves = matches!(kind, CommandId::Unpivot | CommandId::SplitColumn);
        let window = theme::modal(title(kind)).beside(self.table_beside()).open(&mut open);
        let says = |r: &kit::Drawn| match kind {
            CommandId::AppendTabs => format!("{} rows: {} from this table, {} from {other}", kit::number(r.rows_after), kit::number(r.rows_before), kit::number(r.rows_after.saturating_sub(r.rows_before))),
            CommandId::KeepTopRows | CommandId::KeepBottomRows | CommandId::KeepRowRange => format!("{} of {} rows stay", kit::number(r.rows_after), kit::number(r.rows_before)),
            CommandId::Unpivot => format!("{} rows become {}", kit::number(r.rows_before), kit::number(r.rows_after)),
            _ => format!("{} rows, {} new columns", kit::number(r.rows_after), r.new_columns),
        };
        if halves { window.large() } else { window.medium() }.show(ctx, |d| {
            if halves {
                d.split(None, true, |ui| form(ui, &mut state, kind, &tabs), |ui| view.show_with(ui, says));
            } else {
                d.body(|ui| {
                    form(ui, &mut state, kind, &tabs);
                    kit::gap(ui);
                    view.show_with(ui, says);
                });
            }
            d.footer_note(if append { kit::words::NEW_TAB } else if editing { kit::words::EDIT } else { kit::words::UNDO }, |ui| {
                go = kit::main_button(ui, &main, problem.as_deref());
                cancel = ui.button(words::CANCEL).clicked();
            });
        });
        let close = cancel || go || !open;
        let mut step = None;
        if go {
            if append {
                self.append_tab(state.other_tab);
            } else if let Ok(s) = state.build() {
                self.data_tool_format(&s);
                step = Some((s, false));
            }
        }
        self.data_tool = if close { DataToolState::default() } else { state };
        ModalOutcome { close, step }
    }

    /// What Append makes: the other tab's rows under the active tab's.
    fn append_source(&self, other: usize) -> Result<(String, TabSource, std::collections::HashMap<String, micro_parquet::models::ColumnFormatSpec>), String> {
        let (Some(top), Some(under)) = (self.tabs.get(self.active_tab), self.tabs.get(other).filter(|_| other != self.active_tab)) else {
            return Err("Open another table first, then pick it here.".to_string());
        };
        let cut = |t: &micro_parquet::models::TabState| t.steps.get(..t.exec_steps.min(t.steps.len())).map(<[_]>::to_vec).unwrap_or_default();
        let source = TabSource::JoinedTabs {
            left_steps: cut(top),
            left_source: Box::new(top.source.clone()),
            right_steps: cut(under),
            right_source: Box::new(under.source.clone()),
            join_kind: SqlJoinKind::Append,
            join_keys: Vec::new(),
            right_cols_to_keep: Vec::new(),
            keep_first_duplicate_right: false,
        };
        Ok((format!("Append({}+{})", top.title, under.title), source, top.col_formats.clone()))
    }

    /// Append: a new tab with the other tab's rows under the active tab's.
    fn append_tab(&mut self, other: usize) {
        match self.append_source(other) {
            Ok((title, source, formats)) => self.create_tab_from_source(title, source, Vec::new(), formats),
            Err(why) => self.status_message = format!("Append: {why}"),
        }
    }
}

fn form(ui: &mut egui::Ui, s: &mut DataToolState, kind: CommandId, tabs: &[(usize, String)]) {
    match kind {
        CommandId::AppendTabs => {
            kit::choice_box(ui, "append_tab", "Rows to add from", &mut s.other_tab, tabs);
            kit::gap(ui);
            kit::note(ui, "Columns are matched by name. A column one table lacks is blank for its rows.");
        }
        CommandId::KeepTopRows | CommandId::KeepBottomRows | CommandId::KeepRowRange => {
            let mut which = kind;
            kit::switch(ui, "Which rows", &mut which, &[(CommandId::KeepTopRows, "Top rows"), (CommandId::KeepBottomRows, "Bottom rows"), (CommandId::KeepRowRange, "A range")]);
            s.kind = Some(which);
            kit::gap(ui);
            kit::side_by_side(ui, 2, |cols| {
                if let [a, b] = cols {
                    if which == CommandId::KeepRowRange {
                        kit::mono_box(a, "First row", &mut s.first);
                        kit::mono_box(b, "Number of rows", &mut s.count);
                    } else {
                        kit::mono_box(a, "Number of rows", &mut s.count);
                    }
                }
            });
        }
        CommandId::SplitColumn => {
            let text: Vec<String> = s.columns.iter().filter(|(_, t)| *t == DataType::String).map(|(n, _)| n.clone()).collect();
            kit::column_box(ui, "split_column", "Column", &mut s.column, &text, None);
            kit::gap(ui);
            kit::side_by_side(ui, 2, |cols| {
                if let [a, b] = cols {
                    kit::mono_box(a, "Split at", &mut s.delimiter);
                    kit::mono_box(b, "Number of columns", &mut s.parts);
                }
            });
        }
        _ => {
            kit::switch(ui, "Turn into rows", &mut s.others, &[(false, "The ticked columns"), (true, "All other columns")]);
            kit::gap(ui);
            kit::label(ui, if s.others { "Columns that stay as they are" } else { "Columns to turn into rows" });
            let names = s.names();
            kit::tick_list(ui, "unpivot_cols", &names, &mut s.picked);
            kit::gap(ui);
            kit::note(ui, format!("The result has the columns {} and {}. Columns of different types become decimal numbers if all are numbers, else text.", ts::UNPIVOT_NAME, ts::UNPIVOT_VALUE));
        }
    }
}
