//! v6 E4: the full-screen SQL editor (Data ▸ View ▸ SQL Editor, Ctrl+K). It is the step editor's dialog with the SQL
//! pieces: no pages list, the SQL toolbar, SQL colours, snippets made from the open table, and a live result pane. The
//! query runs on Polars SQL on the open table, which it calls `self`, and on every table linked in the Model by its tab
//! name (v6 G2, `sql_run`); the engine builds the rows, this file only
//! lays them out. Save as Step and Open Result in New Tab use the same check and the same change path as the old SQL tab.

use super::step_editor::{Act, EditorTables, Kind, Pane, StepEditor};
use crate::ui::prelude::*;
use crate::ui::theme_steplog as t;
use crate::ui::v6::model::{galley, line_h, Mc};
use crate::ui::v6::words::sqleditor as w;
use micro_parquet::sql_run::{self, SqlPreview, Tok};
use micro_parquet::sql_tidy;
use micro_parquet::step_replay::StepLogDone;

/// The editor's colours (`.tok-*`): the same palette as the step language.
pub(super) fn highlight(text: &str, dark: bool, ink: egui::Color32) -> egui::text::LayoutJob {
    highlight_tokens(text, &sql_run::tokens(text), dark, ink)
}

/// The text coloured by its tokens (SQL here, Python in v6 P2).
pub(super) fn highlight_tokens(text: &str, toks: &[(usize, usize, Tok)], dark: bool, ink: egui::Color32) -> egui::text::LayoutJob {
    let pick = |c: (egui::Color32, egui::Color32)| if dark { c.1 } else { c.0 };
    let size = t::SLOG_CODE_TEXT;
    let mut job = egui::text::LayoutJob::default();
    for &(from, to, kind) in toks {
        let (colour, italic, semibold) = match kind {
            Tok::Plain => (ink, false, false),
            Tok::Keyword => (pick(t::SLOG_TOK_KW), false, true),
            Tok::Function => (pick(t::SLOG_TOK_FN), false, false),
            Tok::Text => (pick(t::SLOG_TOK_STR), false, false),
            Tok::Number => (pick(t::SLOG_TOK_NUM), false, false),
            Tok::Comment => (pick(t::SLOG_TOK_CMT), true, false),
        };
        let family = if semibold { theme::family_mono_semibold() } else { egui::FontFamily::Monospace };
        job.append(&text[from..to], 0.0, egui::TextFormat { font_id: egui::FontId::new(size, family), color: colour, italics: italic, line_height: Some(size * t::SLOG_CODE_LINE), ..Default::default() });
    }
    job.wrap.max_width = f32::INFINITY;
    job
}

/// A column name as SQL writes it: in double quotes, a quote inside doubled.
fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// The snippets: a title and a query made from the open table's own columns (the prototype's three are for its demo
/// tables).
pub(crate) fn snippets(cols: &[(String, bool, bool)]) -> Vec<(String, String)> {
    let mut v = vec![("First 100 rows".to_string(), "SELECT * FROM self LIMIT 100;".to_string()), ("Row count".to_string(), "SELECT COUNT(*) AS Row_Count FROM self;".to_string())];
    let group = cols.iter().find(|c| !c.1 && !c.2).map(|c| c.0.clone());
    let number = cols.iter().find(|c| c.1).map(|c| c.0.clone());
    if let (Some(g), Some(n)) = (&group, &number) {
        v.push((format!("Total {n} by {g}"), format!("SELECT {g_q}, COUNT(*) AS Row_Count, SUM({n_q}) AS Total\nFROM self\nGROUP BY {g_q}\nORDER BY Total DESC;", g_q = quoted(g), n_q = quoted(n))));
    }
    if let Some(n) = &number {
        v.push((format!("Top 5 by {n}"), format!("SELECT * FROM self ORDER BY {} DESC LIMIT 5;", quoted(n))));
    }
    v
}

/// v6 G2: a model table's name as a query writes it: bare when it is one plain word, else in double quotes.
pub(crate) fn sql_table_name(title: &str) -> String {
    if !title.is_empty() && title.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !title.starts_with(|c: char| c.is_ascii_digit()) {
        title.to_string()
    } else {
        quoted(title)
    }
}

/// Another table a query or script can read.
pub(crate) struct OtherTable {
    pub title: String,
    pub nickname: Option<String>,
    pub columns: Vec<String>,
}

impl OtherTable {
    pub(crate) fn called(&self) -> &str {
        self.nickname.as_ref().unwrap_or(&self.title)
    }
    pub(crate) fn in_sql(&self) -> String {
        sql_table_name(self.called())
    }
    pub(crate) fn in_python(&self) -> String {
        self.nickname.clone().unwrap_or_else(|| format!("pivotry.table({})", serde_json::to_string(&self.title).unwrap_or_default()))
    }
}

fn columns_of(tab: &TabState) -> Vec<String> {
    tab.cached_slice.get_column_names().iter().map(|c| c.to_string()).collect()
}

impl MicroParquetApp {
    /// The table the open SQL or Python editor works on: the one it was opened on, also when a table made from it has come
    /// to the front since. Without an open editor, the open table.
    pub(crate) fn code_tab(&self) -> Option<&TabState> {
        // its table can be closed while the editor is in its own window: another table never takes its place
        let tab = match self.shell6.step_editor.as_ref().filter(|e| e.kind != Kind::Steps) {
            Some(e) => self.tabs.iter().find(|t| t.id == e.table.0),
            None => self.tabs.get(self.active_tab),
        };
        tab.filter(|t| !self.chart_tabs.contains_key(&t.id))
    }

    /// Why the open editor has no table to run on: it was closed, else `none`.
    pub(super) fn editor_no_table(&self, none: &str) -> String {
        self.shell6.step_editor.as_ref().filter(|e| !e.table.1.is_empty()).map_or_else(|| none.to_string(), |e| w::table_closed(&e.table.1))
    }

    /// The other tables a query or script can read besides `self` / `df`: those with a nickname, and (v6 G2) those linked in
    /// the project's Model.
    pub(crate) fn linked_tables_for_editor(&self) -> Vec<OtherTable> {
        let open = self.code_tab().map(|t| t.id);
        let Some(scope) = &self.project.model_ui.scope else { return Vec::new() };
        scope
            .tables
            .iter()
            .filter_map(|t| {
                let id = self.model_tab_id(&t.key).filter(|id| Some(*id) != open)?;
                let tab = self.tabs.iter().find(|x| x.id == id)?;
                Some(OtherTable { title: t.title.clone(), nickname: t.nickname.clone(), columns: columns_of(tab) })
            })
            .collect()
    }

    /// What the helper lists and the suggestions offer.
    pub(super) fn editor_tables(&self) -> EditorTables {
        let kind = self.shell6.step_editor.as_ref().map_or(Kind::Steps, |e| e.kind);
        let tables = || self.tabs.iter().filter(|t| !self.chart_tabs.contains_key(&t.id));
        if kind == Kind::Steps {
            return EditorTables { list: tables().map(|t| (t.title.clone(), columns_of(t))).collect(), ..Default::default() };
        }
        let sql = kind == Kind::Sql;
        let open = self.code_tab();
        let own = open.and_then(|t| self.project.nicknames.get(&t.id)).cloned();
        let mut list: Vec<(String, Vec<String>)> = open.map(|t| (if sql { "self" } else { "df" }.to_string(), columns_of(t))).into_iter().collect();
        if let (Some(n), Some((_, cols))) = (&own, list.first().cloned()) {
            list.push((n.clone(), cols));
        }
        list.extend(self.linked_tables_for_editor().into_iter().map(|t| (if sql { t.in_sql() } else { t.in_python() }, t.columns)));
        let read: Vec<u64> = self.project.model_ui.scope.iter().flat_map(|s| &s.tables).filter_map(|t| self.model_tab_id(&t.key)).collect();
        let unnamed = tables()
            .filter(|t| open.is_none_or(|o| o.id != t.id) && !read.contains(&t.id) && !self.project.nicknames.contains_key(&t.id) && !matches!(t.source, TabSource::Unavailable { .. }))
            .map(|t| (t.id, t.title.clone()))
            .collect();
        EditorTables { list, own, unnamed }
    }

    /// The open table's columns as `(name, is a number, is a date)`.
    fn sql_columns(&self) -> Vec<(String, bool, bool)> {
        let Some(tab) = self.tabs.get(self.active_tab).filter(|t| !self.chart_tabs.contains_key(&t.id)) else { return Vec::new() };
        tab.cached_slice.get_columns().iter().map(|c| (c.name().to_string(), c.dtype().is_numeric(), c.dtype().is_temporal())).collect()
    }

    /// Opens the editor on the open table's query (kept on the tab).
    pub(crate) fn open_sql_editor(&mut self) {
        let Some(tab) = self.tabs.get(self.active_tab).filter(|t| !self.chart_tabs.contains_key(&t.id)) else {
            self.status_message = w::NO_TABLE.to_string();
            return;
        };
        let id = tab.id;
        if self.editor_stays(Kind::Sql, Some(id), None) {
            return;
        }
        let Some(tab) = self.tabs.iter().find(|t| t.id == id) else { return };
        let rows = format_with_commas(tab.cached_slice.height() as f64, 0);
        let pane = Pane::Ready(w::ready(&tab.title, &rows));
        let mut snippets = snippets(&self.sql_columns());
        if let Some(other) = self.linked_tables_for_editor().first() {
            snippets.push((w::read_linked(other.called()), format!("SELECT * FROM {} LIMIT 100;", other.in_sql())));
        }
        let (id, title) = (tab.id, tab.title.clone());
        let mut ed = StepEditor::new(Kind::Sql, w::STARTER.to_string());
        ed.pane = pane;
        ed.snippets = snippets;
        self.code_begin(ed, id, &title);
    }

    pub(crate) fn sql_editor_act(&mut self, ctx: &egui::Context, act: &Act, text: &str) {
        match act {
            Act::Run => self.sql_run_query(text),
            Act::SaveStep => self.sql_add_step(text, false),
            Act::OpenTab => self.sql_add_step(text, true),
            Act::ImportSql => self.sql_import(),
            Act::ExportSql => self.sql_export(text),
            Act::Tidy => match sql_tidy::tidy(text) {
                Ok(tidied) => {
                    if let Some(e) = self.shell6.step_editor.as_mut() {
                        e.text = tidied;
                    }
                }
                Err(e) => self.step_editor_say(false, format!("{e:#}")),
            },
            Act::Copy => {
                ctx.copy_text(text.to_string());
                self.status_message = "Copied the query.".to_string();
            }
            _ => {}
        }
    }

    fn sql_run_query(&mut self, text: &str) {
        let Some(tab) = self.code_tab() else {
            let why = self.editor_no_table(w::NO_TABLE);
            return self.step_editor_say(false, why);
        };
        if text.trim().is_empty() {
            return self.step_editor_say(false, w::EMPTY);
        }
        let (source, steps, query, temp) = (tab.source.clone(), tab.steps.clone(), text.to_string(), self.paths.temp_dir.clone());
        let own = self.project.nicknames.get(&tab.id).cloned();
        self.code_keep();
        self.step_editor_busy(w::BUSY);
        self.jobs.submit(micro_parquet::jobs::JobKey::unique(micro_parquet::jobs::JobKind::StepLog), "Running the query", true, move |_ctx| {
            let result = sql_run::run_sql_preview(&source, &steps, &query, own.as_deref(), &temp).map_err(|e| format!("{e:#}"));
            Ok(micro_parquet::tab_jobs::JobOutput::StepLog(Box::new(StepLogDone::Sql(result))))
        });
    }

    /// Save as Step / Open Result in New Tab: the old SQL tab's check, then the step (the answer says in the pane).
    fn sql_add_step(&mut self, text: &str, new_tab: bool) {
        if self.code_tab().is_none() {
            let why = self.editor_no_table(w::NO_TABLE);
            return self.step_editor_say(false, why);
        }
        if text.trim().is_empty() {
            return self.step_editor_say(false, w::EMPTY);
        }
        self.code_keep();
        self.step_editor_busy(w::BUSY);
        self.run_sql_query(text, new_tab);
    }

    /// The query check came back: say what happened in the editor, if it is open.
    pub(crate) fn sql_editor_checked(&mut self, error: Option<&str>, table: &str, new_tab: bool) {
        if !self.shell6.step_editor.as_ref().is_some_and(|e| e.kind == Kind::Sql) {
            return;
        }
        match error {
            Some(e) => self.step_editor_say(false, e.to_string()),
            None => self.step_editor_say(true, if new_tab { w::tab_opened(table) } else { w::step_added(table) }),
        }
    }

    fn sql_import(&mut self) {
        let Some(path) = self.pick_file("SQL", &["sql", "txt"]) else { return };
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                self.code_import(&path, text, false);
                self.step_editor_say(true, w::imported(&path.display().to_string()));
            }
            Err(e) => self.step_editor_say(false, format!("Could not read {}: {e}", path.display())),
        }
    }

    fn sql_export(&mut self, text: &str) {
        let name = format!("{}_query.sql", micro_parquet::edition::APP_NAME.to_lowercase());
        let spec = crate::ui::save_dialog::SaveSpec::new("SQL (*.sql)", "sql", &name);
        if let Some(p) = crate::ui::save_dialog::choose_save_path(&spec) {
            match micro_parquet::whole_file::save(&p, text) {
                Ok(()) => self.step_editor_say(true, w::exported(&p.display().to_string())),
                Err(e) => self.step_editor_say(false, format!("Could not write {}: {e}", p.display())),
            }
        }
    }

    /// Save as Step / Open Result in New Tab: checks the query on the worker; the step is added when the check passes
    /// (the old SQL side panel's check, kept when the panel was removed in v6 P2).
    pub(crate) fn run_sql_query(&mut self, text: &str, new_tab: bool) {
        let Some(tab) = self.code_tab() else {
            return;
        };
        let query = text.trim().to_string();
        if query.is_empty() {
            return self.step_editor_say(false, w::EMPTY);
        }
        let req = micro_parquet::tab_jobs::SqlCheckRequest { tab_id: tab.id, source: tab.source.clone(), steps: tab.steps.clone(), query, own: self.project.nicknames.get(&tab.id).cloned(), new_tab, temp_dir: self.paths.temp_dir.clone() };
        let key = micro_parquet::jobs::JobKey::tab(micro_parquet::jobs::JobKind::SqlCheck, tab.id);
        self.jobs.submit(key, "Checking the query", false, move |ctx| micro_parquet::tab_jobs::check_sql_query(req, ctx).map(|r| micro_parquet::tab_jobs::JobOutput::SqlChecked(Box::new(r))));
        self.status_message = "Checking the query\u{2026}".to_string();
    }

    /// The worker's answer: the editor says it; a good query becomes a step through the change path.
    pub(crate) fn apply_sql_checked(&mut self, r: micro_parquet::tab_jobs::SqlChecked) {
        let Some(idx) = self.tab_position(r.tab_id) else {
            return;
        };
        let title = self.tabs.get(idx).map(|t| t.title.clone()).unwrap_or_default();
        self.sql_editor_checked(r.error.as_deref(), &title, r.new_tab);
        match r.error {
            Some(e) => self.status_message = format!("The query was not added: {}", e),
            None => {
                self.active_tab = idx;
                self.push_step_to_active_tab(micro_parquet::models::TransformStep::SqlQuery { query: r.query, tables: r.tables }, r.new_tab);
            }
        }
    }

    /// The query's answer, for the result pane.
    pub(crate) fn sql_editor_done(&mut self, r: Result<SqlPreview, String>) {
        // another editor may have taken its place meanwhile
        if !self.shell6.step_editor.as_ref().is_some_and(|e| e.kind == Kind::Sql) {
            return;
        }
        match r {
            Ok(p) => self.step_editor_set_pane(Pane::Sql(Box::new(p))),
            Err(e) => self.step_editor_say(false, e),
        }
    }
}

/// The result: the first rows as the prototype's table (`border-collapse`, header on the elevated colour, `p-2` cells,
/// numbers in the mono face).
pub(super) fn result_table(ui: &mut egui::Ui, inner: egui::Rect, p: &SqlPreview, m: &Mc) {
    let c = &m.c;
    let pad = t::SQL_CELL_PAD;
    let head_h = line_h(t::SQL_TABLE_TEXT) + 2.0 * pad;
    let row_h = head_h;
    let cut = |s: &str| -> String {
        if s.chars().count() > 80 { format!("{}\u{2026}", s.chars().take(80).collect::<String>()) } else { s.to_string() }
    };
    // one width per column: the widest of its header and its first rows
    let mut widths: Vec<f32> = Vec::new();
    for (i, name) in p.columns.iter().enumerate() {
        let mut wmax = galley(ui, name, t::SQL_TABLE_TEXT, theme::family_semibold(), c.text, None).size().x;
        for r in p.rows.iter().take(40) {
            let fam = if p.numeric[i] { egui::FontFamily::Monospace } else { egui::FontFamily::Proportional };
            wmax = wmax.max(galley(ui, &cut(&r[i]), t::SQL_TABLE_TEXT, fam, c.text, None).size().x);
        }
        widths.push((wmax + 2.0 * pad).clamp(t::SQL_CELL_MIN_W, t::SQL_CELL_MAX_W));
    }
    let total_w: f32 = widths.iter().sum::<f32>().max(inner.width());
    let total_h = head_h + row_h * p.rows.len() as f32;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    child.set_clip_rect(inner.intersect(ui.clip_rect()));
    egui::ScrollArea::both().id_salt("sql_result_scroll").auto_shrink([false, false]).show(&mut child, |ui| {
        let (area, _) = ui.allocate_exact_size(egui::vec2(total_w, total_h), egui::Sense::hover());
        let paint = ui.painter().clone();
        paint.rect(egui::Rect::from_min_size(area.min, egui::vec2(total_w, total_h)), 0.0, c.surface, egui::Stroke::new(1.0_f32, c.border), egui::StrokeKind::Middle);
        paint.rect_filled(egui::Rect::from_min_size(area.min, egui::vec2(total_w, head_h)), 0.0, c.elevated);
        let mut x = area.left();
        for (i, name) in p.columns.iter().enumerate() {
            let g = galley(ui, name, t::SQL_TABLE_TEXT, theme::family_semibold(), c.text, None);
            paint.galley(egui::pos2(x + pad, area.top() + pad), g, c.text);
            let fam = if p.numeric[i] { egui::FontFamily::Monospace } else { egui::FontFamily::Proportional };
            for (j, r) in p.rows.iter().enumerate() {
                if j == 0 {
                    paint.hline(area.x_range(), area.top() + head_h, egui::Stroke::new(1.0_f32, c.border));
                }
                let y = area.top() + head_h + row_h * j as f32;
                if i == 0 && j > 0 {
                    paint.hline(area.x_range(), y, egui::Stroke::new(1.0_f32, c.border));
                }
                let g = galley(ui, &cut(&r[i]), t::SQL_TABLE_TEXT, fam.clone(), c.text, None);
                paint.galley(egui::pos2(x + pad, y + pad), g, c.text);
            }
            x += widths[i];
        }
    });
}

/// The text above the table, and what stands in the pane before the first run.
pub(super) fn pane_meta(pane: &Pane) -> String {
    match pane {
        Pane::Sql(p) => w::meta(p.millis, p.total_rows, p.rows.len()),
        Pane::Busy(_) => String::new(),
        _ => w::RES_META.to_string(),
    }
}
