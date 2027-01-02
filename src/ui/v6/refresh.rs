//! Refresh and Refresh all (the owner's ask, 2 Jan 2027): the two buttons of the top bar, on every page.
//!
//! Charts, cards, measures, dashboards, reports and slides read their table as it is. A pivot tab holds its own copy of the table's
//! source and steps, so a change to the table reaches it only here: the steps before the pivot are replaced by the table's own, and
//! the pivot finds its fields again by name. Refresh brings the page up to the tables as they are now. Refresh all also reads every
//! file again first, and fetches the tables that came from the web. What it could not bring up to date is told in a window, so that
//! nobody takes an old figure for a new one.

use super::web_import::update_each;
use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::file_open::{AgainAsk, OpenAsk};
use micro_parquet::shell6::Panel6;
use micro_parquet::steps_edit::pipeline_hash;
use micro_parquet::web_import::{saved, OnlineDone, WebDone};
use std::path::Path;

pub mod words {
    pub const REFRESH: &str = "Refresh";
    pub const REFRESH_ALL: &str = "Refresh all";
    pub const REFRESH_TIP: &str = "Work this page out again from its tables as they are now. On the Data page: read the open table's files again";
    pub const REFRESH_ALL_TIP: &str = "Read every file again, fetch the tables from the web, and work out every table, pivot, chart, card, measure, report and slide";
    pub const NO_TABLE: &str = "Open a table first.";
    pub const READ_ONLY: &str = "Viewer mode is read-only. Switch to Author mode to refresh.";
    pub const ASK_TITLE: &str = "Which table is this pivot made from?";
    pub const ASK_BOX: &str = "Table";
    pub const ASK_NOTE: &str = "The table has changed since the pivot was made, so the app can't tell by itself. The pivot takes the steps of the table you pick.";
    pub const CANCEL: &str = "Cancel";
    pub const NOT_TITLE: &str = "Not everything is up to date";
    pub const NOT_LEAD: &str = "These could not be refreshed and still show what they had before:";
    pub const NOT_NOTE: &str = "Everything else was refreshed.";
    pub const OK: &str = "OK";
    pub const GOING: &str = "The tables from the web are being fetched already.";
    pub const ONLINE: &str = "Fetching the tables from the web";
    #[cfg(feature = "banking")]
    pub const NO_REPORTS: &str = "was not updated: the Bangladesh Bank report tables it is made from are not beside it. Update it where you fetched the reports.";
    pub const SAVE_TO_KEEP: &str = " Save the project to keep what was fetched.";
    pub const KEEPS_OLD: &str = "was not updated from the web and shows what it had.";
}

/// The table a pivot was made from.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PivotTable {
    Known(u64),
    /// Not known (a project saved while the pivot was behind its table): the open tables that read the same files.
    Ask(Vec<u64>),
    Closed,
}

/// What Refresh keeps between frames.
#[derive(Debug, Default)]
pub struct RefreshUi {
    /// The table each pivot was made from, by tab id. It stays known when the table's steps change.
    pub made_from: HashMap<u64, u64>,
    /// What each table made from other tables (and a pivot on one) was made from, by tab id; the tables are named by their ids.
    pub derived: HashMap<u64, micro_parquet::tool_runs::ToolRun>,
    /// The tabs the links were looked up for.
    tabs_seen: Vec<u64>,
    pub(super) checked_at: Option<f64>,
    /// The pivots and tables that show an older state of what they were made from, by title.
    pub behind: Vec<String>,
    /// The pivots whose table has to be asked for, and the table picked for the first.
    pub asking: Vec<u64>,
    pub picked: u64,
    /// What the last Refresh all could not bring up to date; shown in a window until it is closed.
    pub not_done: Vec<String>,
}

/// "3 tables", "1 table".
fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

impl MicroParquetApp {
    fn is_plain_table(&self, idx: usize) -> bool {
        self.tabs.get(idx).is_some_and(|t| !self.tab_is_pivot(idx) && !self.chart_tabs.contains_key(&t.id) && !matches!(t.source, TabSource::Unavailable { .. }))
    }

    /// The table pivot tab `id` was made from, also when the table has changed since.
    pub(crate) fn pivot_table_of(&self, id: u64) -> PivotTable {
        let plain = |t: u64| self.tab_position(t).is_some_and(|i| self.is_plain_table(i));
        if let Some(t) = self.shell6.refresh.made_from.get(&id) {
            return if plain(*t) { PivotTable::Known(*t) } else { PivotTable::Closed };
        }
        if let Some(t) = self.pivot_origin_tab(id) {
            return PivotTable::Known(t);
        }
        let Some(tab) = self.tabs.iter().find(|t| t.id == id) else { return PivotTable::Closed };
        let key = tab.steps.iter().rev().find_map(|s| s.as_pivot_spec()).map(|s| s.data_tab).unwrap_or_default();
        if let Some(t) = self.model_tab_id(&key).filter(|t| plain(*t)) {
            return PivotTable::Known(t);
        }
        let files = tab.source.files();
        let same: Vec<u64> = (0..self.tabs.len()).filter(|i| self.is_plain_table(*i)).filter_map(|i| self.tabs.get(i)).filter(|t| !files.is_empty() && t.source.files() == files).map(|t| t.id).collect();
        if same.is_empty() { PivotTable::Closed } else { PivotTable::Ask(same) }
    }

    /// Whether pivot tab `id` shows an older state of table `table`.
    fn pivot_is_behind(&self, id: u64, table: u64) -> bool {
        let find = |id: u64| self.tabs.iter().find(|t| t.id == id);
        let (Some(p), Some(t)) = (find(id), find(table)) else { return false };
        let Some(i) = p.steps.iter().rposition(|s| s.is_pivot()) else { return false };
        pipeline_hash(&p.source, &p.steps[..i]) != pipeline_hash(&t.source, &t.steps)
    }

    fn pivot_ids(&self) -> Vec<u64> {
        self.pivot_entries().iter().filter_map(|e| self.tabs.get(e.tab_idx)).map(|t| t.id).collect()
    }

    /// Called every frame: remembers which table each new pivot was made from while the two still match, and now and then looks for
    /// pivots that are behind their table.
    pub(crate) fn refresh_tick(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let ids: Vec<u64> = self.tabs.iter().map(|t| t.id).collect();
        let opened = ids != self.shell6.refresh.tabs_seen;
        if !opened && self.shell6.refresh.checked_at.is_some_and(|at| (now - at).abs() < theme::CHART_TAB_LINK_CHECK_S) {
            return;
        }
        let pivots = self.pivot_ids();
        if opened {
            for p in &pivots {
                if let (false, Some(t)) = (self.shell6.refresh.made_from.contains_key(p), self.pivot_origin_tab(*p)) {
                    self.shell6.refresh.made_from.insert(*p, t);
                }
            }
            self.shell6.refresh.made_from.retain(|p, _| ids.contains(p));
            self.shell6.refresh.tabs_seen = ids;
        }
        self.derived_remember();
        self.shell6.refresh.checked_at = Some(now);
        let tables = self.derived_ids().into_iter().filter(|t| self.derived_is_behind(*t));
        self.shell6.refresh.behind = pivots
            .into_iter()
            .filter(|p| match self.pivot_table_of(*p) {
                PivotTable::Known(t) => self.pivot_is_behind(*p, t),
                PivotTable::Ask(_) => true,
                PivotTable::Closed => false,
            })
            .chain(tables)
            .filter_map(|p| self.tabs.iter().find(|t| t.id == p).map(|t| t.title.clone()))
            .collect();
    }

    /// What Refresh says on hover while a pivot or a table is behind what it was made from.
    pub(crate) fn refresh_tip(&self) -> Option<String> {
        let behind = &self.shell6.refresh.behind;
        (!behind.is_empty()).then(|| {
            let (is, it) = if behind.len() == 1 { ("is", "it") } else { ("are", "them") };
            format!("What {} {is} made from has changed. Press Refresh to bring {it} up to date.", behind.iter().map(|t| format!("'{t}'")).collect::<Vec<_>>().join(", "))
        })
    }

    /// Gives pivot tab `id` the source and steps its table has now. `Ok(false)`: it had them already. `Err`: why the pivot stays as
    /// it was.
    fn pivot_take_table(&mut self, id: u64, table: u64) -> Result<bool, String> {
        let (Some(at), Some(t)) = (self.tab_position(id), self.tab_position(table).and_then(|i| self.tabs.get(i))) else { return Err("the pivot or its table is closed.".to_string()) };
        let Some(pivot) = self.tabs.get(at) else { return Err("the pivot is closed.".to_string()) };
        let name = pivot.title.clone();
        if !self.pivot_is_behind(id, table) {
            return Ok(false);
        }
        if let Some(bad) = t.issues.first() {
            return Err(format!("'{name}': step {} of its table '{}' can't run ({}). Put that step right, then press Refresh.", bad.index + 1, t.title, bad.reason.trim_end_matches('.')));
        }
        let Some(i) = pivot.steps.iter().rposition(|s| s.is_pivot()) else { return Ok(false) };
        let wanted = pivot.steps.get(i).and_then(|s| s.as_pivot_spec()).map(|s| s.table_columns()).unwrap_or_default();
        let have: Vec<String> = compile_tab_lazy(&t.source, &t.steps, &self.paths.temp_dir)
            .and_then(|mut lf| Ok(lf.collect_schema()?.iter_names().map(|n| n.to_string()).collect()))
            .map_err(|e| format!("'{name}': its table '{}' could not be read ({e:#}).", t.title))?;
        let missing: Vec<String> = wanted.into_iter().filter(|c| !have.contains(c)).map(|c| format!("'{c}'")).collect();
        if !missing.is_empty() {
            return Err(format!("'{name}' uses {}, which the table '{}' no longer has. Add the column again with the same name, or take it out of the pivot, then press Refresh.", missing.join(", "), t.title));
        }
        let (title, source, steps, formats) = (t.title.clone(), t.source.clone(), t.steps.clone(), t.col_formats.clone());
        let (failures, join, rows) = (t.parse_failures.clone(), t.join_status.clone(), t.row_check.clone());
        if let Some(p) = self.tabs.get_mut(at) {
            p.source = source;
            p.steps.splice(..i, steps);
            micro_parquet::stack::follow_step_labels(&mut p.steps);
            p.exec_steps = p.steps.len();
            p.parse_failures = failures;
            p.join_status = join;
            p.row_check = rows;
            p.viewport_offset = 0;
            for (c, f) in formats {
                p.col_formats.entry(c).or_insert(f);
            }
        }
        // not an undo step: the table's own change is what is undone
        self.apply(crate::ui::change::Change::no_undo(Panel6::Pivots, format!("Refresh pivot '{name}' from '{title}'")));
        Ok(true)
    }

    /// Everything that was worked out from the tables is asked for again when it is next shown: dashboard items, cards, filter
    /// values, charts, measures, report blocks and slides. The numbers on screen stay until the new ones come.
    pub(crate) fn forget_worked_out(&mut self) {
        let d = &mut self.dashboard_ui;
        d.last_tick_fp = None;
        for v in d.items.values_mut() {
            v.sig.clear();
            v.pending = None;
        }
        for v in d.values.values_mut() {
            v.sig.clear();
            v.pending = None;
        }
        for c in self.chart_tabs.values_mut() {
            c.source_sig.clear();
            c.pending_sig = None;
        }
        self.chart_tab_checked_at = 0.0;
        self.chart.submitted = None;
        for v in self.report_tables.values_mut() {
            v.sig.clear();
        }
        let s = &mut self.shell6;
        s.kpis_page.last_fp = None;
        s.measures_page.values_sig.clear();
        s.report_live_sig.clear();
        s.charts_abc.sig.clear();
        s.slides_page.work.forget();
    }

    /// Brings `pivots` up to their tables. Returns how many changed and why others did not; a pivot whose table is not known is
    /// asked about.
    fn refresh_pivots(&mut self, pivots: &[u64]) -> (Vec<u64>, Vec<String>) {
        let (mut done, mut not) = (Vec::new(), Vec::new());
        self.shell6.refresh.asking.clear();
        for id in pivots {
            match self.pivot_table_of(*id) {
                PivotTable::Known(t) => match self.pivot_take_table(*id, t) {
                    Ok(true) => done.push(*id),
                    Ok(false) => {}
                    Err(why) => not.push(why),
                },
                PivotTable::Ask(_) => self.shell6.refresh.asking.push(*id),
                // what it shows is the last state of the table that was closed
                PivotTable::Closed => {}
            }
        }
        self.shell6.refresh.checked_at = None;
        (done, not)
    }

    /// Brings the tables made from other tables and the pivots up to date, each after what it is made from (a pivot can be made from a
    /// joined table, and a table from a pivot).
    fn refresh_made(&mut self) -> (Vec<u64>, Vec<String>) {
        let mut all: Vec<u64> = Vec::new();
        loop {
            let (tables, mut not) = self.refresh_derived(&self.derived_ids());
            let (pivots, why) = self.refresh_pivots(&self.pivot_ids());
            let before = all.len();
            for id in tables.into_iter().chain(pivots) {
                if !all.contains(&id) {
                    all.push(id);
                }
            }
            if all.len() == before {
                not.extend(why);
                return (all, not);
            }
        }
    }

    pub(super) fn rebuild_tabs(&mut self, ids: &[u64]) {
        for id in ids {
            if let Some(i) = self.tab_position(*id) {
                self.refresh_tab_at(i, true, None);
            }
        }
    }

    /// Refresh, on the page that is open.
    pub(crate) fn refresh_this_page(&mut self) {
        if matches!(self.shell6.active_panel, Panel6::Pivots | Panel6::Visuals | Panel6::Measures | Panel6::Kpis | Panel6::DashboardStudio | Panel6::ReportStudio | Panel6::Slides) {
            if self.shell6.mode.is_read_only() {
                self.status_message = words::READ_ONLY.to_string();
                return;
            }
            if self.shell6.active_panel == Panel6::Pivots && self.tab_is_pivot(self.active_tab) {
                self.refresh_open_pivot();
                return;
            }
            let (done, not) = self.refresh_made();
            self.rebuild_tabs(&done);
            self.forget_worked_out();
            let n = done.iter().filter(|id| self.tab_position(**id).is_some_and(|i| self.tab_is_pivot(i))).count();
            let made: Vec<String> = [(done.len() - n, "table"), (n, "pivot")].into_iter().filter(|(n, _)| *n > 0).map(|(n, one)| count(n, one)).collect();
            let pivots = if made.is_empty() { String::new() } else { format!(" {} brought up to date.", made.join(" and ")) };
            self.status_message = with_problems(format!("Refreshed {} from the tables as they are now.{pivots} Refresh all also reads the files and the web again.", self.shell6.active_panel.label()), &not);
        } else {
            self.refresh_data();
        }
    }

    fn refresh_open_pivot(&mut self) {
        let Some((id, title)) = self.tabs.get(self.active_tab).map(|t| (t.id, t.title.clone())) else { return };
        let table = self.pivot_table_of(id);
        // the table of the pivot first, when it is made from other tables
        if let PivotTable::Known(t) = &table {
            let (done, not) = self.refresh_derived(&self.derived_chain(*t));
            self.rebuild_tabs(&done);
            if let Some(why) = not.first() {
                self.status_message = format!("Not refreshed. {why}");
                return;
            }
        }
        let (_, not) = self.refresh_pivots(&[id]);
        let name = match &table {
            PivotTable::Known(t) => self.tabs.iter().find(|x| x.id == *t).map(|t| t.title.clone()).unwrap_or_default(),
            PivotTable::Ask(_) => return,
            PivotTable::Closed => {
                self.status_message = format!("'{title}' can't be refreshed: the table it was made from is not open. Open it again and make the pivot from it.");
                return;
            }
        };
        if let Some(why) = not.first() {
            self.status_message = format!("Not refreshed. {why}");
            return;
        }
        self.forget_worked_out();
        self.refresh_tab_at(self.active_tab, true, Some(format!("Refreshed '{title}' from '{name}'.")));
    }

    /// Refresh all: Excel sheets are read into their copies first, on the worker; `refresh_all_after` does the rest.
    pub(crate) fn refresh_all(&mut self) {
        if self.shell6.mode.is_read_only() {
            self.status_message = words::READ_ONLY.to_string();
            return;
        }
        if self.jobs.kind_busy(JobKind::Web) {
            self.status_message = words::GOING.to_string();
            return;
        }
        self.shell6.refresh.not_done.clear();
        let mut sheets: Vec<micro_parquet::file_open::SheetCopy> = Vec::new();
        for t in self.tabs.iter().filter(|t| !self.chart_tabs.contains_key(&t.id)) {
            // (a file that is not there is said at the end, with the rest)
            for s in self.files_to_read(&t.title, &t.source.files(), None).map(|f| f.sheets).unwrap_or_default() {
                if !sheets.iter().any(|x| x.copy == s.copy) {
                    sheets.push(s);
                }
            }
        }
        if sheets.is_empty() {
            self.refresh_all_after(None);
        } else {
            self.open_on_worker(OpenAsk::Again(AgainAsk { tab: 0, title: "every table".to_string(), sheets, all: true }));
        }
    }

    /// The sheets are read: the tables from the web are fetched next, if any is open.
    pub(super) fn refresh_all_after(&mut self, done: Option<&AgainAsk>) {
        let mut files: Vec<PathBuf> = Vec::new();
        for f in self.tabs.iter().flat_map(|t| t.source.files()) {
            if !files.contains(&f) {
                files.push(f);
            }
        }
        // (one whose small file is gone is asked for too, and says why it can't be fetched)
        let listed = |f: &Path| self.settings.web_tables.iter().any(|t| Path::new(t) == f);
        let web: Vec<PathBuf> = files.iter().filter(|f| saved::recipe_path(f).is_file() || (f.is_file() && listed(f))).cloned().collect();
        #[cfg(feature = "banking")]
        let bank = micro_parquet::bb_data::run::asks_for(&files);
        #[cfg(feature = "banking")]
        let nothing = web.is_empty() && bank.is_empty();
        #[cfg(not(feature = "banking"))]
        let nothing = web.is_empty();
        let mut online = OnlineDone { sheets: done.cloned(), ..Default::default() };
        #[cfg(feature = "banking")]
        let alone: Vec<String> = micro_parquet::bb_data::run::without_reports(&files).iter().map(|n| format!("'{n}' {}", words::NO_REPORTS)).collect();
        #[cfg(not(feature = "banking"))]
        let alone: Vec<String> = Vec::new();
        if nothing {
            self.refresh_all_read(online, alone, Vec::new());
            return;
        }
        #[cfg(feature = "banking")]
        let site = self.shell6.bb_fetch.site.unwrap_or(|| Box::new(micro_parquet::bb_data::net::Site::default()));
        let now = chrono::Local::now().naive_local();
        self.status_message = format!("{}\u{2026}", words::ONLINE);
        self.web_job(words::ONLINE, move |s, b, ctx| {
            online.web = update_each(web, s, b, now, ctx);
            #[cfg(feature = "banking")]
            for ask in bank {
                let went = micro_parquet::bb_data::run::fetch_and_renew(site().as_ref(), &ask, now.date(), ctx);
                online.bank.push(went.map_err(|e| {
                    let names: Vec<&str> = ask.reports.iter().map(|r| r.name()).collect();
                    let why = if ctx.is_cancelled() { "Stopped by you.".to_string() } else { format!("{e:#}") };
                    format!("{}: {} {why}", names.join(", "), words::KEEPS_OLD)
                }));
            }
            Ok(WebDone::All(Box::new(online)))
        });
    }

    /// The web was read: what could not be fetched is kept for the window, and the rest of Refresh all follows.
    pub(crate) fn refresh_all_online_done(&mut self, done: OnlineDone) {
        // `notes`: an update that went well, with something to know about it; said in the status line, not in the window
        let (mut not, mut notes): (Vec<String>, Vec<String>) = Default::default();
        for (p, went) in &done.web {
            let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            match went {
                Err(e) => not.push(format!("'{name}' {} {e}", words::KEEPS_OLD)),
                Ok(o) => notes.extend(o.notes.iter().map(|n| format!("'{name}': {n}"))),
            }
        }
        #[cfg(feature = "banking")]
        not.extend(micro_parquet::bb_data::run::without_reports(&self.tabs.iter().flat_map(|t| t.source.files()).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>()).iter().map(|n| format!("'{n}' {}", words::NO_REPORTS)));
        #[cfg(feature = "banking")]
        for went in &done.bank {
            match went {
                Err(e) => not.push(e.clone()),
                Ok(f) => {
                    for d in &f.done {
                        match &d.error {
                            Some(e) => not.push(format!("'{}' {} {e}", d.report.name(), words::KEEPS_OLD)),
                            None => notes.extend(d.problems.iter().map(|p| format!("'{}', left out: {p}", d.report.name()))),
                        }
                    }
                    if let Some(Err(e)) = &f.analysis {
                        not.push(format!("The Bangladesh Bank master file was not made again. {e}"));
                    }
                }
            }
        }
        self.refresh_all_read(done, not, notes);
    }

    /// The last part of Refresh all: every source is as new as it gets, so everything is read and worked out again.
    fn refresh_all_read(&mut self, online: OnlineDone, mut not: Vec<String>, notes: Vec<String>) {
        let done = online.sheets.as_ref();
        not.extend(self.refresh_made().1);
        let mut copies: Vec<String> = Vec::new();
        let (mut tables, mut pivots) = (0, 0);
        let mut again: Vec<u64> = Vec::new();
        for (i, t) in self.tabs.iter().enumerate() {
            if self.chart_tabs.contains_key(&t.id) || matches!(t.source, TabSource::Unavailable { .. }) {
                continue;
            }
            let pivot = self.tab_is_pivot(i);
            match self.files_to_read(&t.title, &t.source.files(), done) {
                Ok(f) => {
                    copies.extend(f.copies.into_iter().filter(|_| !pivot).map(|c| format!("'{c}'")));
                    again.push(t.id);
                    if pivot { pivots += 1 } else { tables += 1 }
                }
                // the pivot of a table whose file is not there: said once, for the table
                Err(_) if pivot => {}
                Err(why) => not.push(why),
            }
        }
        self.rebuild_tabs(&again);
        self.forget_worked_out();
        let fetched = online.web.iter().filter(|(_, o)| o.is_ok()).count();
        #[cfg(feature = "banking")]
        let fetched = fetched + online.bank.iter().flatten().flat_map(|f| &f.done).filter(|d| d.error.is_none()).count();
        let from_web = if fetched == 0 { String::new() } else { format!(" {} fetched from the web.{}", count(fetched, "table"), if self.project.data.is_some() { words::SAVE_TO_KEEP } else { "" }) };
        copies.dedup();
        let kept = if copies.is_empty() { String::new() } else { format!(" No file to read again, so as before: {}.", copies.join(", ")) };
        let notes = if notes.is_empty() { String::new() } else { format!(" Good to know: {}", notes.join(" ")) };
        self.status_message = with_problems(format!("Refreshed {} and {}, and everything made from them.{from_web}{kept}{notes}", count(tables, "table"), count(pivots, "pivot")), &not);
        self.shell6.refresh.not_done = not;
        self.web_note_updates(online.web);
    }

    /// The window that names what Refresh all could not bring up to date.
    pub(crate) fn render_refresh_problems(&mut self, ctx: &egui::Context) {
        let not = self.shell6.refresh.not_done.clone();
        if not.is_empty() {
            return;
        }
        let (mut open, mut close) = (true, false);
        theme::modal(words::NOT_TITLE).small().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                ui.label(words::NOT_LEAD);
                kit::gap(ui);
                for line in &not {
                    kit::strip(ui, kit::Tone::Look, line);
                    kit::gap(ui);
                }
                kit::note(ui, words::NOT_NOTE);
            });
            d.footer(|ui| close = kit::main_button(ui, words::OK, None));
        });
        if close || !open {
            self.shell6.refresh.not_done.clear();
        }
    }

    /// The window that asks which table a pivot was made from.
    pub(crate) fn render_pivot_table_ask(&mut self, ctx: &egui::Context) {
        let Some(id) = self.shell6.refresh.asking.first().copied() else { return };
        let PivotTable::Ask(tables) = self.pivot_table_of(id) else {
            self.shell6.refresh.asking.remove(0);
            return;
        };
        let title_of = |id: u64| self.tabs.iter().find(|t| t.id == id).map(|t| t.title.clone()).unwrap_or_default();
        let name = title_of(id);
        let options: Vec<(u64, String)> = tables.iter().map(|t| (*t, title_of(*t))).collect();
        let mut picked = Some(self.shell6.refresh.picked).filter(|p| tables.contains(p)).or(tables.first().copied()).unwrap_or_default();
        let (mut open, mut go, mut cancel) = (true, false, false);
        theme::modal(words::ASK_TITLE).small().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                ui.label(theme::bold(format!("Pivot '{name}'")));
                kit::gap(ui);
                kit::choice_box(ui, "pivot_table_ask", words::ASK_BOX, &mut picked, &options);
                kit::gap(ui);
                kit::note(ui, words::ASK_NOTE);
            });
            d.footer(|ui| {
                ui.horizontal(|ui| {
                    go = kit::main_button(ui, words::REFRESH, None);
                    cancel = ui.button(words::CANCEL).clicked();
                });
            });
        });
        self.shell6.refresh.picked = picked;
        if go {
            self.pick_pivot_table(id, picked);
        } else if cancel || !open {
            self.shell6.refresh.asking.clear();
        }
    }

    /// The table of pivot `id` was picked: it is remembered, and the pivot is refreshed from it.
    pub(crate) fn pick_pivot_table(&mut self, id: u64, table: u64) {
        self.shell6.refresh.asking.retain(|p| *p != id);
        self.shell6.refresh.made_from.insert(id, table);
        self.shell6.refresh.checked_at = None;
        match self.pivot_take_table(id, table) {
            Ok(_) => {
                self.rebuild_tabs(&[id]);
                self.forget_worked_out();
                self.status_message = "Refreshed the pivot.".to_string();
            }
            Err(why) => self.status_message = format!("Not refreshed. {why}"),
        }
    }
}

/// The result, then what could not be refreshed.
fn with_problems(done: String, not: &[String]) -> String {
    if not.is_empty() { done } else { format!("{done} Not refreshed: {}", not.join(" ")) }
}
