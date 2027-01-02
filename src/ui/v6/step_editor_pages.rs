//! v6 G3a: the Model and Measures pages in the step log editor. The editor shows each page as it is now, written as
//! commands (`steps_lang::model_cmds`, `measure_cmds`); Check reads them back and checks them as the pages do; Apply changes
//! makes the page match them through the one change path (one undoable change per page, with its own step-log line).
//! Later sessions add the Pivots, Visuals, KPIs, Dashboard and Report pages here the same way.

use crate::ui::prelude::*;
use micro_parquet::dashboard::DashItemKind;
use micro_parquet::model::{AsOf, Link};
use micro_parquet::steps_lang::guide_pages::PAGES;
use micro_parquet::steps_lang::log::Log;
use micro_parquet::steps_lang::measure_cmds::{self as mc, MeasuresState};
use micro_parquet::steps_lang::model_cmds::{self as mo, ModelState};
use micro_parquet::steps_lang::pages::{pending_id, Names};
use micro_parquet::steps_lang::record_page::{self as rp};
use micro_parquet::steps_lang::{kpi_cmds, pivot_cmds, visual_cmds};

/// The lines that wait for the pivots and visuals the same text makes (their tabs open in the background).
#[derive(Debug, Default)]
pub(crate) struct LatePages {
    pub names: Vec<String>,
    pub dashboard: Option<micro_parquet::steps_lang::dashboard_cmds::DashboardState>,
    pub kpis: Option<rp::ListState>,
    pub report: Option<micro_parquet::steps_lang::report_cmds::ReportState>,
    /// v6 G3e: the pivots' and the visuals' order as written, applied to the tabs once the new ones are open.
    pub pivot_order: Option<Vec<String>>,
    pub visual_order: Option<Vec<String>>,
}

/// The pages read from the editor's text, checked and ready to apply (`None`: the page is not shown, so it is left alone).
#[derive(Debug, Default)]
pub(crate) struct PagesRead {
    pub model: Option<ModelState>,
    pub measures: Option<MeasuresState>,
    pub pivots: Option<rp::ListState>,
    pub visuals: Option<rp::ListState>,
    pub kpis: Option<rp::ListState>,
    pub dashboard: Option<micro_parquet::steps_lang::dashboard_cmds::DashboardState>,
    pub report: Option<micro_parquet::steps_lang::report_cmds::ReportState>,
    /// v6 G3e: the renames `Edit` lines with `new_name` make, (first name, last name), for the pivots and the visuals.
    pub pivot_renames: Vec<(String, String)>,
    pub visual_renames: Vec<(String, String)>,
}

impl PagesRead {
    /// True when the editor shows at least one page that has commands.
    pub(crate) fn any(&self) -> bool {
        self.model.is_some() || self.measures.is_some() || self.pivots.is_some() || self.visuals.is_some() || self.kpis.is_some() || self.dashboard.is_some() || self.report.is_some()
    }
}

/// True when the editor's page `shown` shows page `page`'s commands.
fn shows(shown: &str, page: &str) -> bool {
    shown == "All" || shown == page
}

impl MicroParquetApp {
    /// Every open table (not chart tabs) with its project key and tab id, for naming tables in page commands.
    pub(crate) fn page_names(&self) -> Names {
        Names::new(self.tabs.iter().filter(|t| !self.chart_tabs.contains_key(&t.id)).map(|t| (t.title.clone(), self.project.keys.get(&t.id).cloned(), t.id)).collect())
    }

    /// The Model page's state as Undo keeps it.
    pub(crate) fn model_page_state(&self) -> ModelState {
        let (links, as_of, calendar, plans, column_kinds) = self.model_undo_state();
        ModelState { links, as_of, calendar, plans, column_kinds }
    }

    /// The Measures page's state as Undo keeps it.
    pub(crate) fn measures_page_state(&self) -> MeasuresState {
        let (formulas, meta) = self.measures_state();
        MeasuresState { formulas, model: micro_parquet::steps_lang::model_measure_cmds::sorted(self.project.model.measures.clone()), meta }
    }

    /// One page's state as commands, or why it cannot be written.
    pub(crate) fn page_state_text(&self, page: &str) -> anyhow::Result<String> {
        match page {
            "Model" => mo::write_state(&self.model_page_state(), &self.page_names()),
            "Measures" => mc::write_state(&self.measures_page_state(), &self.page_names()),
            "Pivots" => rp::write_state(&pivot_cmds::KIND, &self.pivots_page_state()?, &self.page_names()),
            "Visuals" => rp::write_state(&visual_cmds::KIND, &self.visuals_page_state()?, &self.page_names()),
            "KPIs" => rp::write_state(&kpi_cmds::KIND, &self.kpis_page_state()?, &self.page_names()),
            "Dashboard" => micro_parquet::steps_lang::dashboard_cmds::write_state(&self.dashboard_page_state()?, &self.all_names()),
            "Report" => micro_parquet::steps_lang::report_cmds::write_state(&self.report_page_state()?, &self.all_names()),
            other => anyhow::bail!("The {other} page has no commands yet."),
        }
    }

    /// The pages' states for the editor's text. A page that cannot be written shows why, as a note (Apply then leaves it).
    pub(crate) fn page_states(&self) -> Vec<(&'static str, String)> {
        PAGES.iter().map(|p| (*p, self.page_state_text(p).unwrap_or_else(|e| format!("// The {p} page could not be written: {e:#}\n")))).collect()
    }

    /// Reads and checks the pages the editor shows (`shown`: "All" or a page). A page command on a page that is not shown
    /// is refused, so a page is never changed from a view that does not show it.
    pub(crate) fn read_pages(&self, log: &Log, shown: &str) -> Result<PagesRead, String> {
        for (page, calls) in &log.pages {
            if let Some(c) = calls.first().filter(|_| !shows(shown, page)) {
                return Err(format!("Line {}: {} is a command of the {page} page. Pick {page} or All in the list to change that page.", c.line, c.command));
            }
        }
        let mut out = PagesRead::default();
        let calls = |p: &str| log.pages.get(p).cloned().unwrap_or_default();
        if shows(shown, "Model") {
            self.page_state_text("Model").map_err(|e| format!("The Model page can't be changed here: {e:#}"))?;
            let names = self.page_names();
            let s = mo::read_state(&calls("Model"), self.model_page_state().calendar, &names).map_err(|e| format!("{e:#}"))?;
            self.check_model_links(&s.links)?;
            self.check_model_plans(&s)?;
            out.model = Some(s);
        }
        if shows(shown, "Measures") {
            let names = self.page_names();
            let s = mc::read_state(&calls("Measures"), &names).map_err(|e| format!("{e:#}"))?;
            mc::check(&s)?;
            for m in &s.model {
                if self.tab_index_of_key(m.tab()).is_none() {
                    return Err(format!("[{}]: its table is not open.", m.name()));
                }
            }
            for m in &self.project.model.measures {
                if s.model.iter().any(|n| n.name() == m.name()) {
                    continue;
                }
                let users = self.model_measure_users(m.name(), &s);
                if !users.is_empty() {
                    return Err(format!("[{}] is used by {}. Change those first.", m.name(), users.join(", ")));
                }
            }
            for f in &self.project.model.formula_measures {
                if s.formulas.iter().any(|g| g.name == f.name) {
                    continue;
                }
                let users = self.formula_measure_users(&f.name);
                if !users.is_empty() {
                    return Err(format!("[{}] is used by {}. Change those first; a rename on the Measures page carries them along.", f.name, users.join(", ")));
                }
            }
            out.measures = Some(s);
        }
        let names = self.page_names();
        // a page that cannot be written (a pivot made on a file that is not a project table, a closed table) is left alone when
        // the editor shows All and no line is for it; it is refused when its own page is shown or a line is for it
        let writable = |page: &str| -> Result<bool, String> {
            match self.page_state_text(page) {
                Ok(_) => Ok(true),
                Err(_) if shown == "All" && calls(page).is_empty() => Ok(false),
                Err(e) => Err(format!("The {page} page can't be changed here: {e:#}")),
            }
        };
        if shows(shown, "Pivots") && writable("Pivots")? {
            let s = rp::read_state(&pivot_cmds::KIND, &calls("Pivots"), &names).map_err(|e| format!("{e:#}"))?;
            self.check_pivots(&s)?;
            out.pivot_renames = rp::renames(&pivot_cmds::KIND, &calls("Pivots"));
            out.pivots = Some(s);
        }
        if shows(shown, "Visuals") && writable("Visuals")? {
            let s = rp::read_state(&visual_cmds::KIND, &calls("Visuals"), &names).map_err(|e| format!("{e:#}"))?;
            self.check_visuals(&s)?;
            out.visual_renames = rp::renames(&visual_cmds::KIND, &calls("Visuals"));
            out.visuals = Some(s);
        }
        // cards and blocks may name a pivot or visual that the same text makes
        let planned: Vec<(String, bool)> = out.pivots.iter().flat_map(|s| s.items.iter().map(|e| (e.name.clone(), false))).chain(out.visuals.iter().flat_map(|s| s.items.iter().map(|e| (e.name.clone(), true)))).collect();
        let all = self.all_names().with_planned(planned);
        if shows(shown, "Dashboard") && writable("Dashboard")? {
            let s = micro_parquet::steps_lang::dashboard_cmds::read_state(&calls("Dashboard"), &all).map_err(|e| format!("{e:#}"))?;
            self.check_dashboard(&s, &all)?;
            out.dashboard = Some(s);
        }
        if shows(shown, "KPIs") && writable("KPIs")? {
            let s = rp::read_state(&kpi_cmds::KIND, &calls("KPIs"), &names).map_err(|e| format!("{e:#}"))?;
            let pages: Vec<String> = match &out.dashboard {
                Some(d) => d.pages.items.iter().map(|p| p.name.clone()).collect(),
                None => self.project.dashboard.iter().flat_map(|d| d.pages.iter().map(|p| p.title.clone())).collect(),
            };
            self.check_kpis(&s, &pages)?;
            out.kpis = Some(s);
        }
        if let Some(d) = &out.dashboard {
            if let Some(why) = self.deleted_page_refusal(d, out.kpis.as_ref()) {
                return Err(why);
            }
        }
        if shows(shown, "Report") && writable("Report")? {
            let s = micro_parquet::steps_lang::report_cmds::read_state(&calls("Report"), &all).map_err(|e| format!("{e:#}"))?;
            self.check_report(&s, &all)?;
            out.report = Some(s);
        }
        Ok(out)
    }

    /// Checks every link as the Edit Relationship dialog does (tables that can be linked, key columns and their types).
    fn check_model_links(&self, links: &[Link]) -> Result<(), String> {
        let mut model = self.project.model.clone();
        model.links = links.to_vec();
        let id_of = |key: &str| pending_id(key).or_else(|| self.model_tab_id(key));
        for (i, l) in links.iter().enumerate() {
            let info = |key: &str| {
                id_of(key).and_then(|id| self.model_tab_info(id)).map(|mut t| {
                    t.key = key.to_string();
                    t
                })
            };
            let (Some(d), Some(k)) = (info(&l.data_tab), info(&l.lookup_tab)) else {
                return Err("A link names a table that is not open.".to_string());
            };
            micro_parquet::model::validate_link(&model, l, Some(i), &d, &k).map_err(|e| format!("Link {} to {}: {e:#}", d.title, k.title))?;
        }
        Ok(())
    }

    /// Checks every plan as the plan dialog does (two different open tables, a date month column, key columns on both sides), and
    /// every column tag (the column is in its table and holds numbers).
    fn check_model_plans(&self, s: &ModelState) -> Result<(), String> {
        let info = |key: &str| pending_id(key).or_else(|| self.model_tab_id(key)).and_then(|id| self.model_tab_info(id));
        let has = |t: &micro_parquet::model::TabInfo, c: &str| t.columns.iter().find(|(n, _)| n == c).map(|(_, d)| d.clone());
        for p in &s.plans {
            let (Some(d), Some(l)) = (info(&p.data_tab), info(&p.plan_tab)) else { return Err("A plan names a table that is not open.".to_string()) };
            if let Some(why) = micro_parquet::model::tab_refusal(&d).or_else(|| micro_parquet::model::tab_refusal(&l)) {
                return Err(why);
            }
            if p.data_tab == p.plan_tab {
                return Err("The plan table must be a different table from the data table.".to_string());
            }
            match has(&l, &p.month_column) {
                Some(dt) if matches!(dt, polars::prelude::DataType::Date | polars::prelude::DataType::Datetime(..)) => {}
                Some(_) => return Err(format!("The plan's month column '{}' of '{}' is not a date.", p.month_column, l.title)),
                None => return Err(format!("'{}' has no column '{}' (the plan's month column).", l.title, p.month_column)),
            }
            if p.keys.is_empty() {
                return Err(format!("The plan of '{}' has no key columns. Name the columns that identify a line of the plan.", d.title));
            }
            for k in &p.keys {
                if has(&d, &k.data).is_none() {
                    return Err(format!("'{}' has no column '{}' (a plan key).", d.title, k.data));
                }
                if has(&l, &k.lookup).is_none() {
                    return Err(format!("'{}' has no column '{}' (a plan key).", l.title, k.lookup));
                }
            }
        }
        for k in &s.column_kinds {
            let Some(t) = info(&k.tab) else { return Err("A column tag names a table that is not open.".to_string()) };
            match has(&t, &k.column) {
                Some(dt) if dt.is_numeric() => {}
                Some(_) => return Err(format!("'{}' of '{}' is not a number column, so it can't be a balance or a flow.", k.column, t.title)),
                None => return Err(format!("'{}' has no column '{}'.", t.title, k.column)),
            }
        }
        Ok(())
    }

    /// The pages as the text writes them (shown pages from `read`, the others as they are), for Tidy and Export.
    pub(crate) fn page_states_from(&self, read: &PagesRead) -> Vec<(&'static str, String)> {
        let mut out = self.page_states();
        for (p, text) in out.iter_mut() {
            let written = match *p {
                "Model" => read.model.as_ref().map(|s| mo::write_state(s, &self.page_names())),
                "Measures" => read.measures.as_ref().map(|s| mc::write_state(s, &self.page_names())),
                "Pivots" => read.pivots.as_ref().map(|s| rp::write_state(&pivot_cmds::KIND, s, &self.page_names())),
                "Visuals" => read.visuals.as_ref().map(|s| rp::write_state(&visual_cmds::KIND, s, &self.page_names())),
                "KPIs" => read.kpis.as_ref().map(|s| rp::write_state(&kpi_cmds::KIND, s, &self.page_names())),
                "Dashboard" => read.dashboard.as_ref().map(|s| micro_parquet::steps_lang::dashboard_cmds::write_state(s, &self.all_names())),
                "Report" => read.report.as_ref().map(|s| micro_parquet::steps_lang::report_cmds::write_state(s, &self.all_names())),
                _ => None,
            };
            if let Some(Ok(t)) = written {
                *text = t;
            }
        }
        out
    }

    /// Makes the pages match what was read; one undoable change per page that differs. Returns how many pages changed.
    pub(crate) fn apply_pages(&mut self, read: PagesRead) -> usize {
        let mut changed = 0;
        // a pivot or visual renamed keeps its tab (and its undo history); it is renamed before anything else is applied
        let pivot_renames = match (&read.pivots, self.pivots_page_state()) {
            (Some(want), Ok(now)) => rp::pair_renames(&now, want, &read.pivot_renames),
            _ => Vec::new(),
        };
        let visual_renames = match (&read.visuals, self.visuals_page_state()) {
            (Some(want), Ok(now)) => rp::pair_renames(&now, want, &read.visual_renames),
            _ => Vec::new(),
        };
        let renamed: Vec<&String> = pivot_renames.iter().chain(&visual_renames).map(|(_, new)| new).collect();
        let made_now: Vec<String> = read.pivots.iter().chain(read.visuals.iter()).flat_map(|s| s.items.iter().map(|e| e.name.clone())).filter(|n| !self.tabs.iter().any(|t| t.title == *n) && !renamed.contains(&n)).collect();
        if let Some(mut s) = read.model.filter(|s| *s != self.model_page_state()) {
            let before = self.model_undo_state();
            for l in s.links.iter_mut() {
                for key in [&mut l.data_tab, &mut l.lookup_tab] {
                    if let Some(id) = pending_id(key) {
                        *key = self.model_ensure_key(id);
                    }
                }
            }
            for l in self.project.model.links.clone() {
                if !s.links.contains(&l) {
                    self.project.model_ui.runtime.remove(&(l.data_tab, l.lookup_tab));
                }
            }
            for p in s.plans.iter_mut() {
                for key in [&mut p.data_tab, &mut p.plan_tab] {
                    if let Some(id) = pending_id(key) {
                        *key = self.model_ensure_key(id);
                    }
                }
            }
            for k in s.column_kinds.iter_mut() {
                if let Some(id) = pending_id(&k.tab) {
                    k.tab = self.model_ensure_key(id);
                }
            }
            s.column_kinds = micro_parquet::steps_lang::model_cmds::sorted_kinds(std::mem::take(&mut s.column_kinds));
            let calendar = s.calendar;
            self.restore_model_undo_state((std::mem::take(&mut s.links), std::mem::replace(&mut s.as_of, AsOf::Latest), calendar, std::mem::take(&mut s.plans), std::mem::take(&mut s.column_kinds)));
            self.apply_model_change("Change the model in the step log editor", before);
            changed += 1;
        }
        if let Some(mut s) = read.measures.filter(|s| *s != self.measures_page_state()) {
            let before = self.measures_state();
            let model_before = self.project.model.measures.clone();
            for m in s.model.iter_mut() {
                let key = self.real_key(m.tab());
                match m {
                    micro_parquet::measures::NamedMeasure::Base { tab, .. } | micro_parquet::measures::NamedMeasure::Ratio { tab, .. } => *tab = key,
                    micro_parquet::measures::NamedMeasure::Plan { tab, plan_tab, .. } => {
                        *tab = key;
                        *plan_tab = self.real_key(&plan_tab.clone());
                    }
                }
            }
            let _ = model_before;
            self.project.model.measures = s.model;
            self.project.model.formula_measures = s.formulas;
            self.project.model.measure_meta = s.meta;
            self.apply_measures_change("Change the measures in the step log editor".to_string(), before);
            self.shell6.report_live_sig.clear();
            self.project.dirty = true;
            changed += 1;
        }
        // the dashboard comes after the pivots and visuals its cards show, and before the KPI cards, which are put on its pages
        let pivot_order = read.pivots.as_ref().map(|s| s.items.iter().map(|e| e.name.clone()).collect::<Vec<_>>());
        let visual_order = read.visuals.as_ref().map(|s| s.items.iter().map(|e| e.name.clone()).collect::<Vec<_>>());
        let did_pivots = read.pivots.is_some_and(|want| self.apply_pivots(&want, &pivot_renames));
        let did_visuals = read.visuals.is_some_and(|want| self.apply_visuals(&want, &visual_renames));
        changed += usize::from(did_pivots) + usize::from(did_visuals);
        // a pivot or visual made just now opens in the background: what shows it waits until its tab is open (second pass)
        let text = format!("{:?}{:?}", read.dashboard, read.report);
        let opening = !made_now.is_empty();
        let waiting: Vec<String> = made_now.into_iter().filter(|n| text.contains(&micro_parquet::steps_lang::pages::planned_key(n).escape_debug().to_string())).collect();
        let mut late = LatePages { names: waiting, dashboard: read.dashboard, kpis: read.kpis, report: read.report, pivot_order, visual_order };
        if late.names.is_empty() {
            changed += self.apply_late_pages(LatePages { dashboard: late.dashboard.take(), kpis: late.kpis.take(), report: late.report.take(), ..Default::default() });
        }
        // the order is applied once every new tab is open (at once when none is new)
        if opening {
            self.late_pages = Some(late);
        } else {
            let (p, v) = self.apply_tab_order(late.pivot_order.as_deref(), late.visual_order.as_deref());
            changed += usize::from(p && !did_pivots) + usize::from(v && !did_visuals);
        }
        changed
    }

    /// The Dashboard, KPIs and Report lines, once the tabs they show are open. Returns how many pages changed.
    pub(crate) fn apply_late_pages(&mut self, late: LatePages) -> usize {
        let mut changed = 0;
        if let Some(want) = &late.dashboard {
            changed += usize::from(self.apply_dashboard_state(want, late.kpis.as_ref()));
        }
        if let Some(want) = &late.kpis {
            changed += usize::from(self.apply_kpis(want));
        }
        if let Some(want) = &late.report {
            changed += usize::from(self.apply_report_state(want));
        }
        changed
    }

    /// Second pass of Apply: runs the waiting Dashboard, KPIs and Report lines when the pivots and visuals they show have opened.
    /// Called after the finished jobs are applied.
    pub(crate) fn run_late_pages(&mut self) {
        let Some(late) = self.late_pages.as_ref() else { return };
        let open = |n: &String| self.tabs.iter().any(|t| t.title == *n);
        let missing: Vec<String> = late.names.iter().filter(|n| !open(n)).cloned().collect();
        let ordered = late.pivot_order.iter().chain(&late.visual_order).flatten().all(open);
        if (!missing.is_empty() || !ordered) && self.jobs.kind_busy(micro_parquet::jobs::JobKind::Load) {
            return;
        }
        let (pivot_order, visual_order) = (late.pivot_order.clone(), late.visual_order.clone());
        self.apply_tab_order(pivot_order.as_deref(), visual_order.as_deref());
        if !missing.is_empty() {
            self.late_pages = None;
            self.status_message = format!("'{}' did not open, so the Dashboard, KPIs and Report lines that show it were not applied.", missing.join("', '"));
            return;
        }
        let Some(late) = self.late_pages.take() else { return };
        let changed = self.apply_late_pages(late);
        if changed > 0 && !self.status_message.starts_with("The ") {
            self.status_message = format!("Applied the Dashboard, KPIs and Report lines that show the new pivots and visuals ({changed} page(s)).");
        }
    }

    /// The measures (in `s`, the state they will be in) and KPI cards that use model measure `name`.
    pub(crate) fn model_measure_users(&self, name: &str, s: &MeasuresState) -> Vec<String> {
        use micro_parquet::measures::NamedMeasure;
        let mut users: Vec<String> = s
            .model
            .iter()
            .filter(|m| match m {
                NamedMeasure::Ratio { numerator, denominator, .. } => numerator.iter().chain(denominator).any(|t| t.measure == name),
                NamedMeasure::Plan { actual, .. } => actual == name,
                NamedMeasure::Base { .. } => false,
            })
            .map(|m| format!("[{}]", m.name()))
            .collect();
        if let Some(d) = &self.project.dashboard {
            for p in &d.pages {
                for it in &p.items {
                    if let DashItemKind::Kpi(k) = &it.kind {
                        if matches!(&k.source, micro_parquet::kpi::KpiSource::Measure(m) if m == name) {
                            users.push(format!("the KPI card '{}' on '{}'", k.title, p.title));
                        }
                    }
                }
            }
        }
        users
    }

    /// The pivots, KPI cards and other formula measures that show or use formula measure `name`.
    pub(crate) fn formula_measure_users(&self, name: &str) -> Vec<String> {
        let mut users: Vec<String> = {
            let (engine, _) = self.project.model.formula_engine();
            engine.measures.iter().filter(|(n, e)| *n != name && micro_parquet::formula_measures::referenced_measures(&engine, e).iter().any(|u| u == name)).map(|(n, _)| format!("[{n}]")).collect()
        };
        let shows = |v: &micro_parquet::models::PivotValue| v.agg == micro_parquet::models::PivotAgg::Formula && v.field == name;
        for t in &self.tabs {
            if t.steps.iter().any(|st| st.as_pivot_spec().is_some_and(|p| p.values.iter().any(shows))) {
                users.push(format!("the pivot in '{}'", t.title));
            }
        }
        if let Some(d) = &self.project.dashboard {
            for p in &d.pages {
                for it in &p.items {
                    if let micro_parquet::dashboard::DashItemKind::Kpi(k) = &it.kind {
                        if matches!(&k.source, micro_parquet::kpi::KpiSource::Value { value, .. } if shows(value)) {
                            users.push(format!("the KPI card '{}' on '{}'", k.title, p.title));
                        }
                    }
                }
            }
        }
        users
    }
}

/// The words of the pages' check, when every line reads back.
pub(crate) fn pages_ok_text(read: &PagesRead) -> String {
    let mut parts = Vec::new();
    if let Some(m) = &read.model {
        let as_of = match &m.as_of {
            AsOf::Latest => mo::LATEST.to_string(),
            AsOf::Date(d) => d.clone(),
        };
        parts.push(format!("Model: {} link(s), as-of {as_of}", m.links.len()));
    }
    if let Some(m) = &read.measures {
        parts.push(format!("Measures: {} formula measure(s), {} model measure(s)", m.formulas.len(), m.model.len()));
    }
    for (label, s) in [("Pivots", &read.pivots), ("Visuals", &read.visuals), ("KPIs", &read.kpis)] {
        if let Some(s) = s {
            parts.push(super::step_editor_records::count_text(label, s));
        }
    }
    if let Some(s) = &read.dashboard {
        parts.push(super::step_editor_dash::dashboard_count_text(s));
    }
    if let Some(s) = &read.report {
        parts.push(super::step_editor_dash::report_count_text(s));
    }
    format!("{} read back and pass their checks.", parts.join("; "))
}
