//! v6 P2: the full-screen Python editor (Data ▸ View ▸ Python Editor, Ctrl+K). It is the step editor's dialog with the
//! Python pieces, as the prototype's `openIdeEditor('python')`: the Python toolbar, Python colours, snippets made from the
//! open table, and the live result with what the script printed. The script runs in the Python pack's own Python, in a
//! separate process (`micro_parquet::python`); Python is looked for only when this editor opens. Save as Step adds a
//! `PythonScript` step through the one change path, so undo, the step log and replay see it like any other step.

use super::step_editor::{Act, Kind, Pane, StepEditor};
use crate::ui::prelude::*;
use crate::ui::theme_steplog as t;
use crate::ui::v6::model::{galley, Mc};
use crate::ui::v6::words::pyeditor as w;
use micro_parquet::python::runner::PythonPreview;
use micro_parquet::python::{self, syntax, RunError};
use micro_parquet::step_replay::{PySave, StepLogDone};
use micro_parquet::treat_as::{self, ScriptValue};

/// v6 P3: the editor is open on a Python chart: a new one of table tab `New(id)`, or the visual `Visual(id)` (a chart tab).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PyChart {
    New(u64),
    Visual(u64),
}

/// What the result pane holds after a run: the result, or why the script stopped, and what it printed.
#[derive(Clone, Debug)]
pub(crate) struct PyPane {
    pub result: Result<PythonPreview, RunError>,
    /// v6 P3: a chart run's picture, kept as the chart keeps it.
    pub picture: Option<micro_parquet::dashboard::ImageSpec>,
}

/// A text as a Python string (JSON's quoting is valid Python).
fn quoted(name: &str) -> String {
    serde_json::to_string(name).unwrap_or_else(|_| format!("\"{name}\""))
}

/// The open table's columns as the written scripts need them: (name, number, date) in order, and the number column a script
/// totals first and the rate column, each with how it is totalled (`treat_as::script_value`: a rate is never added up).
pub(crate) struct PyCols {
    pub cols: Vec<(String, bool, bool)>,
    pub value: Option<ScriptValue>,
    pub rate: Option<ScriptValue>,
    /// The balance columns and the date they are on: a script reads them on the last date, never added across dates.
    pub closing: Vec<micro_parquet::charts::closing::ClosingColumn>,
}

impl PyCols {
    pub(crate) fn of(tab: &TabState) -> PyCols {
        let cols: Vec<(String, bool, bool)> = tab.cached_slice.get_columns().iter().map(|c| (c.name().to_string(), c.dtype().is_numeric(), c.dtype().is_temporal())).collect();
        let numeric: Vec<String> = cols.iter().filter(|c| c.1).map(|c| c.0.clone()).collect();
        let roles = micro_parquet::treat_as::Roles::of_source(&tab.source);
        let control = tab.control_col.as_deref();
        let closing = micro_parquet::charts::closing::columns_of(&tab.cached_slice.schema(), &roles, numeric.iter().cloned()); // slice-ok: the columns' names and types only
        PyCols { closing, value: treat_as::script_value(&numeric, control, &roles), rate: treat_as::script_rate(&numeric, control, &roles), cols }
    }

    /// The table a script totals `v` from: `df`, or its rows on the last date when `v` is (or is weighted by) a balance.
    fn rows_for(&self, v: &ScriptValue) -> String {
        let read = match v {
            ScriptValue::WeightedRate { weight, .. } => weight,
            other => other.column(),
        };
        match self.closing.iter().find(|c| c.column == *read).map(|c| quoted(&c.date)) {
            Some(d) => format!("df.filter(pl.col({d}) == pl.col({d}).max())"),
            None => "df".to_string(),
        }
    }

    fn group(&self) -> Option<String> {
        self.cols.iter().find(|c| !c.1 && !c.2).map(|c| c.0.clone())
    }
}

/// A group-by aggregation that gives `v` under its own column name: a sum, a balance-weighted average, or a plain average.
fn agg_of(v: &ScriptValue) -> String {
    match v {
        ScriptValue::Total(n) => format!("pl.col({}).sum()", quoted(n)),
        ScriptValue::WeightedRate { rate, weight } => {
            let (r, w) = (quoted(rate), quoted(weight));
            format!("((pl.col({r}) * pl.col({w})).sum() / pl.col({w}).sum()).alias({r})")
        }
        ScriptValue::PlainRate(r) => format!("pl.col({}).mean()", quoted(r)),
    }
}

/// How the chart title and the snippet name say what `v` is: "Balance", "Int_Rate (weighted by Balance)".
fn value_words(v: &ScriptValue) -> String {
    match v {
        ScriptValue::Total(n) => n.clone(),
        ScriptValue::WeightedRate { rate, weight } => format!("{rate} (weighted by {weight})"),
        ScriptValue::PlainRate(r) => format!("{r} (plain average: no balance column)"),
    }
}

/// The snippets: the prototype's three (a new column, a total by group, a top-5 share) made from the open table's own
/// columns, a balance-weighted average when the table has a rate, and the pandas way in and out. A rate is never added up.
pub(crate) fn snippets(pc: &PyCols) -> Vec<(String, String)> {
    let mut v = Vec::new();
    let group = pc.group();
    if let Some(n) = pc.value.as_ref().map(|x| x.column().to_string()) {
        let new = quoted(&format!("{n}_x100"));
        v.push((format!("New column from {n}"), format!("df = df.with_columns((pl.col({}) * 100).alias({new}))", quoted(&n))));
    }
    if let (Some(g), Some(v0 @ ScriptValue::Total(n))) = (&group, &pc.value) {
        let rows = pc.rows_for(v0);
        v.push((
            format!("Total {n} by {g}"),
            format!("df = (\n    {rows}.group_by({})\n    .agg(pl.len().alias(\"Rows\"), pl.col({}).sum().alias(\"Total\"))\n    .sort(\"Total\", descending=True)\n)", quoted(g), quoted(n)),
        ));
    }
    if let (Some(g), Some(r @ (ScriptValue::WeightedRate { .. } | ScriptValue::PlainRate(_)))) = (&group, &pc.rate) {
        let rows = pc.rows_for(r);
        v.push((format!("Average {} by {g}", value_words(r)), format!("df = {rows}.group_by({}).agg({}).sort({}, descending=True)", quoted(g), agg_of(r), quoted(r.column()))));
    }
    if let Some(v0 @ ScriptValue::Total(n)) = &pc.value {
        let (q, rows) = (quoted(n), pc.rows_for(v0));
        v.push((format!("Top-5 share of {n}"), format!("rows = {rows}\ntop5_pct = rows.sort({q}, descending=True).head(5)[{q}].sum() / rows[{q}].sum() * 100\nprint(f\"Top 5 share: {{top5_pct:.2f}}%\")")));
    }
    v.push(("Work in pandas".to_string(), "pdf = df.to_pandas()\n# ... pandas code on pdf ...\ndf = pl.from_pandas(pdf)".to_string()));
    v
}

/// v6 P3: a chart script made from the table's own columns: the ten largest values of the table's main number column by the
/// first text column, as columns, handed back with the numbers behind them. A balance is added up; a rate (only when the table
/// has no other number) is averaged with the balance as weight, never added (`treat_as::script_value`).
pub(crate) fn chart_starter(pc: &PyCols) -> String {
    let colour = format!("#{:06x}", micro_parquet::charts::colours::Colour::Slot(0).hex(false));
    let head = "# A Python chart: draw with matplotlib or seaborn, then hand the figure back with pivotry.show(fig).\n# df is the table (after its steps and the page's filters); the chart runs again when they change.\nimport matplotlib.pyplot as plt\n\n";
    match (pc.group(), &pc.value) {
        (Some(g), Some(v)) => {
            let (gq, nq, rows) = (quoted(&g), quoted(v.column()), pc.rows_for(v));
            format!(
                "{head}totals = {rows}.group_by({gq}).agg({}).sort({nq}, descending=True).head(10)\n\nfig, ax = plt.subplots(figsize=(8, 4.5))\nax.bar(totals[{gq}].cast(pl.String).to_list(), totals[{nq}].to_list(), color=\"{colour}\")\nax.set_title({})\nax.tick_params(axis=\"x\", labelrotation=30)\nfig.tight_layout()\npivotry.show(fig, data=totals)\n",
                agg_of(v),
                quoted(&format!("{} by {g} (top 10)", value_words(v)))
            )
        }
        (_, Some(v)) => {
            let nq = quoted(v.column());
            format!("{head}fig, ax = plt.subplots(figsize=(8, 4.5))\nax.hist(df[{nq}].drop_nulls().to_list(), bins=20, color=\"{colour}\")\nax.set_title({})\nfig.tight_layout()\npivotry.show(fig)\n", quoted(&format!("Spread of {}", v.column())))
        }
        _ => format!("{head}fig, ax = plt.subplots(figsize=(8, 4.5))\nax.bar([\"Rows\"], [df.height], color=\"{colour}\")\nfig.tight_layout()\npivotry.show(fig)\n"),
    }
}

/// The editor's colours (`.tok-*`), from the Python tokens.
pub(super) fn highlight(text: &str, dark: bool, ink: egui::Color32) -> egui::text::LayoutJob {
    super::sql_editor::highlight_tokens(text, &syntax::tokens(text), dark, ink)
}

impl MicroParquetApp {
    /// Opens the editor on the table's saved notebook, or a new one. Python is looked for now (files only, nothing is started);
    /// when it cannot be used the pane says what failed and what to ask IT, and the rest of the app carries on.
    pub(crate) fn open_python_editor(&mut self) {
        let Some(tab) = self.tabs.get(self.active_tab).filter(|t| !self.chart_tabs.contains_key(&t.id)) else {
            self.status_message = w::NO_TABLE.to_string();
            return;
        };
        let id = tab.id;
        if self.editor_stays(Kind::Python, Some(id), None) {
            return;
        }
        let Some(tab) = self.tabs.iter().find(|t| t.id == id) else { return };
        let rows = format_with_commas(tab.cached_slice.height() as f64, 0);
        let ready = w::ready(&tab.title, &rows);
        let ed = StepEditor::new(Kind::Python, syntax::STARTER.to_string());
        let (pc, id, title) = (PyCols::of(tab), tab.id, tab.title.clone());
        self.python_editor_show(ed, ready, &pc, id, &title);
    }

    /// Opens the editor with its pane (Python is looked for now, files only) and snippets made from `cols`.
    fn python_editor_show(&mut self, mut ed: StepEditor, ready: String, pc: &PyCols, table: u64, title: &str) {
        ed.pane = match python::message(&python::check()) {
            None => Pane::Ready(ready),
            Some(why) => Pane::Message { ok: false, text: why },
        };
        ed.snippets = snippets(pc);
        ed.snippets.insert(0, (w::CHART_SNIPPET.to_string(), chart_starter(pc)));
        if let Some(other) = self.linked_tables_for_editor().first() {
            ed.snippets.push((super::words::sqleditor::read_linked(other.called()), format!("other = {}\nprint(other.head())", other.in_python())));
        }
        self.code_begin(ed, table, title);
    }

    /// v6 P3: the editor on a Python chart: the script of visual `visual`, or (with `None`) a new chart of the first table,
    /// started from a chart made from its columns. Save Chart keeps it.
    pub(crate) fn open_python_chart_editor(&mut self, visual: Option<u64>) {
        let (table_id, text, target) = match visual {
            Some(v) => {
                let Some(script) = self.visual_spec(v).and_then(|s| s.python.map(|p| p.script)) else { return };
                let Some(src) = self.chart_tabs.get(&v).and_then(|i| i.source_tab) else {
                    self.status_message = w::CHART_NO_TABLE.to_string();
                    return;
                };
                (src, script, PyChart::Visual(v))
            }
            None => {
                let Some(i) = self.table_to_start_from() else {
                    self.status_message = w::NO_TABLE.to_string();
                    return;
                };
                let id = self.tabs[i].id;
                (id, String::new(), PyChart::New(id))
            }
        };
        if self.editor_stays(Kind::Python, Some(table_id), Some(target)) {
            return;
        }
        let Some(tab) = self.tabs.iter().find(|t| t.id == table_id) else {
            self.status_message = w::CHART_NO_TABLE.to_string();
            return;
        };
        let pc = PyCols::of(tab);
        let ready = w::chart_ready(&tab.title, &format_with_commas(tab.cached_slice.height() as f64, 0));
        let text = if text.is_empty() { chart_starter(&pc) } else { text };
        let mut ed = StepEditor::new(Kind::Python, text);
        ed.py_chart = Some(target);
        let title = tab.title.clone();
        self.python_editor_show(ed, ready, &pc, table_id, &title);
    }

    /// The table tab a run reads: the chart's table for a Python chart, else the open table.
    pub(super) fn python_table_tab(&self) -> Option<u64> {
        match self.shell6.step_editor.as_ref().and_then(|e| e.py_chart) {
            Some(PyChart::New(t)) => Some(t),
            Some(PyChart::Visual(v)) => self.chart_tabs.get(&v).and_then(|i| i.source_tab),
            None => self.code_tab().map(|t| t.id),
        }
    }

    pub(crate) fn python_editor_act(&mut self, ctx: &egui::Context, act: &Act, text: &str) {
        let chart = self.shell6.step_editor.as_ref().and_then(|e| e.py_chart);
        match act {
            Act::Run => self.python_run(text, PySave::No),
            Act::SaveStep => self.python_run(text, PySave::Step),
            Act::SaveChart => self.python_run(
                text,
                match chart {
                    Some(PyChart::Visual(v)) => PySave::Chart(v),
                    _ => PySave::NewChart,
                },
            ),
            Act::Cancel => {
                if let Some(id) = self.shell6.step_editor.as_mut().and_then(|e| e.job.take()) {
                    self.jobs.cancel(id);
                }
            }
            Act::ImportSql => self.python_import(),
            Act::ExportSql => self.python_export(text, false),
            Act::ExportJupyter => self.python_export(text, true),
            Act::Tidy => match python::tidy::tidy(text) {
                Ok(tidied) => {
                    if let Some(e) = self.shell6.step_editor.as_mut() {
                        e.text = tidied;
                    }
                }
                Err(no) => {
                    let notebook = self.shell6.step_editor.as_ref().is_some_and(|e| e.notebook);
                    let why = match notebook.then(|| micro_parquet::saved_code::locate(text, no.line)).flatten() {
                        Some((cell, line)) => w::not_tidied_cell(cell, line, &no.why),
                        None => w::not_tidied(no.line, &no.why),
                    };
                    self.step_editor_say(false, why);
                }
            },
            Act::Copy => {
                ctx.copy_text(text.to_string());
                self.status_message = "Copied the script.".to_string();
            }
            _ => {}
        }
    }

    /// Run Script, Save as Step or (v6 P3) Save Chart: each runs the script first, so a script that stops is never kept. A script
    /// that calls `pivotry.show` (and every run of a Python chart) runs as a chart.
    pub(super) fn python_run(&mut self, text: &str, save: PySave) {
        let Some(tab) = self.python_table_tab().and_then(|id| self.tabs.iter().find(|t| t.id == id)) else {
            let why = self.editor_no_table(w::NO_TABLE);
            return self.step_editor_say(false, why);
        };
        if self.shell6.step_editor.as_ref().is_some_and(|e| e.job.is_some()) {
            return;
        }
        let in_chart = self.shell6.step_editor.as_ref().is_some_and(|e| e.py_chart.is_some());
        if save == PySave::Step && python::chart::calls_show(text) {
            return self.step_editor_say(false, w::SHOW_IN_STEP);
        }
        // a table sent on from a notebook may have charts in the cells before it
        let new_table = matches!(save, PySave::NewTable(_));
        let chart = !new_table && (in_chart || matches!(save, PySave::NewChart | PySave::Chart(_)) || python::chart::calls_show(text));
        let exec = tab.exec_steps.min(tab.steps.len());
        let steps = if chart { tab.steps[..exec].to_vec() } else { tab.steps.clone() };
        let (tab_id, source, script, temp) = (tab.id, tab.source.clone(), text.to_string(), self.paths.temp_dir.clone());
        let own = self.project.nicknames.get(&tab_id).cloned();
        let notebook = self.shell6.step_editor.as_ref().is_some_and(|e| e.notebook);
        self.code_keep();
        self.step_editor_busy(if notebook { crate::ui::v6::words::notebook::SENDING } else { w::BUSY });
        let id = self.jobs.submit(micro_parquet::jobs::JobKey::unique(micro_parquet::jobs::JobKind::StepLog), "Running the Python script", true, move |ctx| {
            let result = python::runner::preview_on_tab(&source, &steps, &script, own.as_deref(), &temp, chart, &|| ctx.is_cancelled());
            Ok(micro_parquet::tab_jobs::JobOutput::StepLog(Box::new(StepLogDone::Python { tab_id, script, save, result })))
        });
        if let Some(e) = self.shell6.step_editor.as_mut() {
            e.job = Some(id);
        }
    }

    /// The run came back: show it, and keep a good run as Save asked: the next step of the table it ran on, a new Python chart
    /// of that table, or the script of the Python chart.
    pub(crate) fn python_editor_done(&mut self, tab_id: u64, script: String, save: PySave, mut result: Result<PythonPreview, RunError>) {
        let notebook = self.shell6.step_editor.as_ref().is_some_and(|e| e.notebook);
        if let Err(e) = &mut result {
            // the script's line, said as the notebook shows it
            if !notebook {
                // a script's lines are its own
            } else if let Some((cell, line)) = e.line.and_then(|l| micro_parquet::saved_code::locate(&script, l)) {
                e.message.push_str(&w::in_cell(cell, line));
            }
        }
        if let Some(e) = self.shell6.step_editor.as_mut() {
            e.job = None;
        }
        let picture = result.as_ref().ok().and_then(|r| r.picture.as_ref()).map(micro_parquet::charts::picture::image_of);
        let tables = result.as_ref().ok().map(|r| r.tables.clone());
        if let (true, PySave::NewTable(to), Ok(now)) = (notebook, save, &result) {
            let step = TransformStep::PythonScript { script, tables: now.tables.clone() };
            return self.notebook_sent(tab_id, step, now, to);
        }
        match &result {
            // a notebook has no result pane: the message stands over its cells
            Err(e) if notebook => self.step_editor_say(false, e.message.clone()),
            _ if notebook => {}
            _ => self.step_editor_set_pane(Pane::Python(Box::new(PyPane { result, picture: picture.clone() }))),
        }
        let Some(tables) = tables else { return };
        self.apply(crate::ui::change::Change::no_undo(micro_parquet::shell6::Panel6::Data, w::ran_line(&script)));
        let last = picture;
        match save {
            PySave::No | PySave::NewTable(_) => {}
            PySave::Step => {
                let Some(idx) = self.tab_position(tab_id) else { return };
                let title = self.tabs.get(idx).map(|t| t.title.clone()).unwrap_or_default();
                self.active_tab = idx;
                self.push_step_to_active_tab(micro_parquet::models::TransformStep::PythonScript { script, tables }, false);
                self.status_message = w::step_added(&title);
            }
            PySave::NewChart => {
                let Some(idx) = self.tab_position(tab_id) else { return };
                if self.shell6.mode.is_read_only() {
                    return self.step_editor_say(false, crate::ui::v6::visuals::words::READ_ONLY);
                }
                let shown = script.clone();
                let title = w::chart_title(self.chart_tabs.len() + 1);
                let spec = micro_parquet::charts::spec::ChartSpec { python: Some(micro_parquet::charts::spec::PythonChart { script, tables, last }), ..Default::default() };
                match self.visual_create(idx, title.clone(), spec) {
                    Ok(id) => {
                        self.apply(crate::ui::change::Change::no_undo(micro_parquet::shell6::Panel6::Visuals, format!("New Python chart '{title}'")));
                        if let Some(e) = self.shell6.step_editor.as_mut().filter(|e| !e.notebook) {
                            e.py_chart = Some(PyChart::Visual(id));
                            e.shown = shown;
                        }
                        self.status_message = w::chart_added(&title);
                        self.step_editor_say(true, w::chart_added(&title));
                    }
                    Err(e) => self.step_editor_say(false, e),
                }
            }
            PySave::Chart(id) => {
                if !self.chart_tabs.contains_key(&id) {
                    return self.step_editor_say(false, w::NOT_A_PYTHON_CHART);
                }
                let shown = script.clone();
                self.visual_edit(id, "Change the Python chart's script", |s| {
                    let Some(p) = s.python.as_mut() else { return Err(w::NOT_A_PYTHON_CHART.to_string()) };
                    let changed = p.script != script || p.tables != tables;
                    p.script = script;
                    p.tables = tables;
                    if last.is_some() {
                        p.last = last;
                    }
                    Ok(changed)
                });
                if let Some(e) = self.shell6.step_editor.as_mut() {
                    e.shown = shown;
                }
                self.step_editor_say(true, w::CHART_SAVED);
            }
        }
    }

    /// A `.py` file opens as saved code of its own, a Jupyter file as a notebook; on a chart it takes the script's place.
    fn python_import(&mut self) {
        let Some(path) = self.pick_file("Python or Jupyter", &["ipynb", "py", "txt"]) else { return };
        let jupyter = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ipynb"));
        let read = std::fs::read_to_string(&path).map_err(anyhow::Error::from).and_then(|t| if jupyter { python::ipynb::read(&t).map(|(c, note)| (micro_parquet::saved_code::script_of(&c), note)) } else { Ok((t, None)) });
        match read {
            Ok((text, note)) => {
                self.code_import(&path, text, jupyter);
                let notebook = self.shell6.step_editor.as_ref().is_some_and(|e| e.notebook);
                self.step_editor_say(true, format!("{}{}", w::imported(&path.display().to_string(), notebook), note.map(|n| format!(" {n}")).unwrap_or_default()));
            }
            Err(e) => self.step_editor_say(false, format!("Could not read {}: {e:#}", path.display())),
        }
    }

    /// The notebook as a Python script, or (`jupyter`) as a Jupyter file with what its cells showed.
    fn python_export(&mut self, text: &str, jupyter: bool) {
        let name = self.shell6.step_editor.as_ref().and_then(|e| e.note.clone()).unwrap_or_else(|| format!("{}_transform", micro_parquet::edition::APP_NAME.to_lowercase()));
        let name: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect();
        let (kind, ext) = if jupyter { ("Jupyter notebook (*.ipynb)", "ipynb") } else { ("Python (*.py)", "py") };
        let table = self.python_table_tab().and_then(|id| self.tabs.iter().find(|t| t.id == id)).map(|t| t.title.clone()).unwrap_or_default();
        let body = match (jupyter, &self.shell6.notebook) {
            (true, Some(nb)) => nb.to_jupyter(&table),
            _ => Ok(text.to_string()),
        };
        let body = match body {
            Ok(b) => b,
            Err(e) => return self.step_editor_say(false, format!("{e:#}")),
        };
        let spec = crate::ui::save_dialog::SaveSpec::new(kind, ext, format!("{name}.{ext}"));
        if let Some(p) = crate::ui::save_dialog::choose_save_path(&spec) {
            match micro_parquet::whole_file::save(&p, body) {
                Ok(()) => self.step_editor_say(true, if jupyter { w::exported_jupyter(&p.display().to_string(), &table) } else { w::exported(&p.display().to_string()) }),
                Err(e) => self.step_editor_say(false, format!("Could not write {}: {e}", p.display())),
            }
        }
    }
}

/// The text above the result.
pub(super) fn pane_meta(pane: &Pane) -> String {
    match pane {
        Pane::Python(p) => match &p.result {
            Ok(r) => w::meta(r.table.millis, r.table.total_rows, r.table.rows.len(), r.reused),
            Err(_) => String::new(),
        },
        Pane::Busy(_) => String::new(),
        _ => w::RES_META.to_string(),
    }
}

/// The result: why it stopped (red box), the table (as the SQL editor's), and under it what the script printed.
pub(super) fn result(ui: &mut egui::Ui, inner: egui::Rect, p: &PyPane, m: &Mc, say: impl Fn(&egui::Ui, egui::Rect, &mut f32, &str)) {
    let c = &m.c;
    let mut y = inner.top();
    let printed = match &p.result {
        Ok(r) => r.printed.as_str(),
        Err(e) => {
            say(ui, inner, &mut y, &e.message);
            e.printed.as_str()
        }
    };
    let out_h = if printed.trim().is_empty() { 0.0 } else if p.result.is_ok() { (inner.height() * t::PY_OUT_FRAC).max(t::PY_OUT_MIN_H) } else { (inner.bottom() - y).max(0.0) };
    if let Ok(r) = &p.result {
        let table = egui::Rect::from_min_max(egui::pos2(inner.left(), y), egui::pos2(inner.right(), (inner.bottom() - out_h - if out_h > 0.0 { t::PY_OUT_GAP } else { 0.0 }).max(y)));
        // v6 P3: a chart's picture on top, the numbers behind it under it
        let table = match &p.picture {
            Some(spec) => {
                let pic_h = (table.height() * t::PY_CHART_FRAC).floor();
                let area = egui::Rect::from_min_size(table.min, egui::vec2(table.width(), pic_h));
                let l = micro_parquet::charts::picture::place(micro_parquet::charts::layout::ChartLayout::blank(area, c.surface), spec, area);
                crate::ui::chart_render::paint_layout(ui.painter(), &l);
                egui::Rect::from_min_max(egui::pos2(table.left(), area.bottom() + t::PY_OUT_GAP), table.max)
            }
            None => table,
        };
        super::sql_editor::result_table(ui, table, &r.table, m);
    }
    if out_h <= 0.0 {
        return;
    }
    let area = egui::Rect::from_min_max(egui::pos2(inner.left(), inner.bottom() - out_h), inner.max);
    let lg = galley(ui, w::PRINTED, t::SLOG_RES_TABLE_TEXT, theme::family_semibold(), c.muted, None);
    ui.painter().galley(area.min, lg.clone(), c.muted);
    let body = egui::Rect::from_min_max(egui::pos2(area.left(), area.top() + lg.size().y + t::PY_OUT_LABEL_GAP), area.max);
    ui.painter().rect(body, egui::epaint::CornerRadiusF32::same(t::SLOG_SNIP_RADIUS), c.surface, egui::Stroke::new(1.0_f32, c.border), egui::StrokeKind::Middle);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body.shrink(t::PY_OUT_PAD)));
    child.set_clip_rect(body.shrink(t::PY_OUT_PAD).intersect(ui.clip_rect()));
    egui::ScrollArea::both().id_salt("py_printed").auto_shrink([false, false]).stick_to_bottom(true).show(&mut child, |ui| {
        ui.label(egui::RichText::new(printed).font(egui::FontId::new(t::SLOG_SNIP_CODE, egui::FontFamily::Monospace)).color(c.text2));
    });
}
