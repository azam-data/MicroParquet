//! v6 T1: the dialogs of the Data page's tools: Append, Keep rows, Unpivot, Split Column and the prototype's Add Column
//! windows (Bin / Bucket, Index, Duplicate, Window / Rank), with a live 6-row preview of what the step makes. Also the two
//! tools with no dialog that need the table first: Fill Down and Detect Types. Every value comes from the engine.

use crate::app::{ActiveToolModal, MicroParquetApp};
use crate::ui::theme;
use crate::ui::ModalOutcome;
use micro_parquet::commands::CommandId;
use micro_parquet::engine::{apply_steps_to, compile_tab_lazy};
use micro_parquet::models::{grid_cell_text, SqlJoinKind, TabSource, TransformStep};
use micro_parquet::table_steps::{self as ts, KeepWhich, WindowFunc};
use polars::prelude::*;

/// The most rows the preview of a window step reads (a rank needs every row).
const WINDOW_PREVIEW_ROWS: usize = 500_000;
const PREVIEW_ROWS: IdxSize = 6;
/// The bin presets: the prototype's two, as edges the person can change.
pub(super) const BIN_PRESETS: [(&str, &str); 2] = [("Balance tiers", "25000000, 50000000, 100000000"), ("Rate bands", "6, 9")];

pub mod words {
    pub const APPLY_COLUMN: &str = "Apply & Add Column";
    pub const APPLY: &str = "Apply";
    pub const CANCEL: &str = "Cancel";
    pub const NOTE: &str = "Non-destructive: adds a replayable step to the query pipeline.";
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
    pub(super) edges: String,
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
        CommandId::KeepTopRows => "Keep top rows",
        CommandId::KeepBottomRows => "Keep bottom rows",
        CommandId::KeepRowRange => "Keep a range of rows",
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

/// True for the tools that show the preview.
fn previews(kind: CommandId) -> bool {
    matches!(kind, CommandId::SplitColumn | CommandId::CalcColumn | CommandId::BinColumn | CommandId::IndexColumn | CommandId::DuplicateColumn | CommandId::WindowColumn)
}

pub(super) fn unused(columns: &[(String, DataType)], wanted: &str) -> String {
    let taken = |n: &str| columns.iter().any(|(c, _)| c == n);
    if !taken(wanted) {
        return wanted.to_string();
    }
    (2..).map(|i| format!("{wanted}_{i}")).find(|n| !taken(n)).unwrap_or_default()
}

fn combo(ui: &mut egui::Ui, id: &str, label: &str, value: &mut String, options: &[String]) {
    ui.label(label);
    crate::ui::kit::controls::combo::from_id_salt(id).selected_text(if value.is_empty() { "(none)" } else { value.as_str() }).show_ui(ui, |ui| {
        for o in options {
            ui.selectable_value(value, o.clone(), if o.is_empty() { "(none)" } else { o.as_str() });
        }
    });
    ui.end_row();
}

fn field(ui: &mut egui::Ui, label: &str, value: &mut String) {
    ui.label(label);
    ui.add(egui::TextEdit::singleline(value).desired_width(theme::FIELD_W_SORT_COLUMN));
    ui.end_row();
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

    /// The Calculated Column window, with a step's name and expression.
    pub(crate) fn set_formula(&mut self, new_col: String, formula: String) {
        self.kind = Some(CommandId::CalcColumn);
        self.new_col = new_col;
        self.formula = formula;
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
        let tk = *theme::tokens(self.dark_mode);
        let mut state = std::mem::take(&mut self.data_tool);
        let tabs: Vec<(usize, String)> = self.tabs.iter().enumerate().filter(|(i, _)| *i != self.active_tab).map(|(i, t)| (i, t.title.clone())).collect();
        let table = self.tabs.get(self.active_tab).map(|t| t.title.clone()).unwrap_or_default();
        let append = kind == CommandId::AppendTabs;
        let built = if append { None } else { Some(state.build()) };
        if previews(kind) {
            if let Some(Ok(step)) = &built {
                let key = format!("{step:?}");
                if state.preview.as_ref().is_none_or(|(k, _)| *k != key) {
                    let rows = state.rows_for(step, self);
                    state.preview = Some((key, rows));
                }
            }
        }
        let width = if previews(kind) { theme::DIALOG_W_PIVOT } else { theme::DIALOG_W_ABOUT };
        let (mut close, mut go) = (false, false);
        theme::modal(title(kind)).subtitle(format!("Table: {table}")).default_width(width).show(ctx, |d| {
            let content = |ui: &mut egui::Ui| {
                if previews(kind) {
                    ui.columns(2, |cols| {
                        if let [left, right] = cols {
                            form(left, &mut state, kind, &tabs, &tk);
                            preview(right, &state, built.as_ref(), &tk);
                        }
                    });
                } else {
                    form(ui, &mut state, kind, &tabs, &tk);
                    if let Some(Err(why)) = &built {
                        theme::error_label(ui, why);
                    }
                }
            };
            // only the list of columns can be longer than the window
            if kind == CommandId::Unpivot {
                d.body_scroll(content);
            } else {
                d.body(content);
            }
            d.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    let ready = if append { tabs.iter().any(|(i, _)| *i == state.other_tab) } else { matches!(built, Some(Ok(_))) };
                    let label = words::APPLY;
                    if ui.add_enabled_ui(ready, |ui| theme::primary_button(ui, label)).inner.clicked() {
                        go = true;
                    }
                    if ui.button(words::CANCEL).clicked() {
                        close = true;
                    }
                    if !append {
                        ui.label(egui::RichText::new(words::NOTE).size(theme::TEXT_LABEL).color(tk.muted));
                    }
                });
            });
        });
        let mut step = None;
        if go {
            close = true;
            if append {
                self.append_tab(state.other_tab);
            } else if let Some(Ok(s)) = built {
                self.data_tool_format(&s);
                step = Some((s, false));
            }
        }
        self.data_tool = if close { DataToolState::default() } else { state };
        ModalOutcome { close, step }
    }

    /// Append: a new tab with the other tab's rows under the active tab's.
    fn append_tab(&mut self, other: usize) {
        let (Some(top), Some(under)) = (self.tabs.get(self.active_tab).cloned(), self.tabs.get(other).cloned()) else {
            self.status_message = "Append: the other tab is no longer open. Pick it again.".to_string();
            return;
        };
        let cut = |t: &micro_parquet::models::TabState| t.steps.get(..t.exec_steps.min(t.steps.len())).map(<[_]>::to_vec).unwrap_or_default();
        self.create_tab_from_source(
            format!("Append({}+{})", top.title, under.title),
            TabSource::JoinedTabs {
                left_steps: cut(&top),
                left_source: Box::new(top.source),
                right_steps: cut(&under),
                right_source: Box::new(under.source),
                join_kind: SqlJoinKind::Append,
                join_keys: Vec::new(),
                right_cols_to_keep: Vec::new(),
                keep_first_duplicate_right: false,
            },
            Vec::new(),
            top.col_formats,
        );
    }
}

fn form(ui: &mut egui::Ui, s: &mut DataToolState, kind: CommandId, tabs: &[(usize, String)], tk: &theme::Tokens) {
    egui::Grid::new("data_tool_form").num_columns(2).striped(false).spacing(egui::vec2(theme::SPACE_M, theme::SPACE_S)).show(ui, |ui| match kind {
        CommandId::AppendTabs => {
            ui.label("Rows to add from:");
            let chosen = tabs.iter().find(|(i, _)| *i == s.other_tab).map(|(_, t)| t.clone()).unwrap_or_else(|| "(open another table first)".to_string());
            crate::ui::kit::controls::combo::from_id_salt("append_tab").selected_text(chosen).show_ui(ui, |ui| {
                for (i, t) in tabs {
                    ui.selectable_value(&mut s.other_tab, *i, t);
                }
            });
            ui.end_row();
        }
        CommandId::KeepTopRows | CommandId::KeepBottomRows => field(ui, "Number of rows:", &mut s.count),
        CommandId::KeepRowRange => {
            field(ui, "First row:", &mut s.first);
            field(ui, "Number of rows:", &mut s.count);
        }
        CommandId::SplitColumn => {
            let text: Vec<String> = s.columns.iter().filter(|(_, t)| *t == DataType::String).map(|(n, _)| n.clone()).collect();
            combo(ui, "split_column", "Column:", &mut s.column, &text);
            field(ui, "Split at:", &mut s.delimiter);
            field(ui, "Number of columns:", &mut s.parts);
        }
        _ => {}
    });
    if kind == CommandId::Unpivot {
        crate::ui::kit::controls::checkbox(ui, &mut s.others, "Unpivot every column except the ticked ones");
        ui.add_space(theme::SPACE_S);
        for (name, _) in &s.columns {
            let mut on = s.picked.contains(name);
            if crate::ui::kit::controls::checkbox(ui, &mut on, name.as_str()).changed() {
                if on {
                    s.picked.push(name.clone());
                } else {
                    s.picked.retain(|p| p != name);
                }
            }
        }
        ui.label(egui::RichText::new(format!("The result has the columns {} and {}. Columns of different types become decimal numbers if all are numbers, else text.", ts::UNPIVOT_NAME, ts::UNPIVOT_VALUE)).size(theme::TEXT_LABEL).color(tk.muted));
    }
    if kind == CommandId::AppendTabs {
        ui.label(egui::RichText::new("Columns are matched by name. A column one table lacks is blank for its rows. The result opens in a new tab.").size(theme::TEXT_LABEL).color(tk.muted));
    }
}

fn preview(ui: &mut egui::Ui, s: &DataToolState, built: Option<&Result<TransformStep, String>>, tk: &theme::Tokens) {
    ui.label(egui::RichText::new(words::PREVIEW).size(theme::TEXT_LABEL).color(tk.muted).strong());
    ui.add_space(theme::SPACE_S);
    let rows = match (built, &s.preview) {
        (Some(Err(why)), _) => Err(why.as_str()),
        (_, Some((_, p))) => p.as_ref().map(|p| &p.rows).map_err(String::as_str),
        _ => Err(words::NO_ROWS),
    };
    match rows {
        Err(why) => theme::error_label(ui, why),
        Ok(rows) => {
            egui::ScrollArea::horizontal().id_salt("data_tool_preview").show(ui, |ui| {
                egui::Grid::new("data_tool_preview_grid").striped(true).spacing(egui::vec2(theme::SPACE_M, theme::SPACE_XS)).show(ui, |ui| {
                    for (i, row) in rows.iter().enumerate() {
                        for cell in row {
                            let t = egui::RichText::new(cell).size(theme::TEXT_LABEL);
                            ui.label(if i == 0 { t.color(tk.muted).strong() } else { t });
                        }
                        ui.end_row();
                    }
                });
            });
        }
    }
}
