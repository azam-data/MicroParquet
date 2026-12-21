//! v6 G3a: the Model and Measures pages in the step log editor. The editor shows each page as it is now, written as
//! commands (`steps_lang::model_cmds`, `measure_cmds`); Check reads them back and checks them as the pages do; Apply changes
//! makes the page match them through the one change path (one undoable change per page, with its own step-log line).
//! Later sessions add the Pivots, Visuals, KPIs, Dashboard and Report pages here the same way.

use crate::ui::prelude::*;
use micro_parquet::model::{AsOf, Link};
use micro_parquet::steps_lang::guide_pages::PAGES;
use micro_parquet::steps_lang::log::Log;
use micro_parquet::steps_lang::measure_cmds::{self as mc, MeasuresState};
use micro_parquet::steps_lang::model_cmds::{self as mo, ModelState};
use micro_parquet::steps_lang::pages::{pending_id, Names};

/// The pages read from the editor's text, checked and ready to apply (`None`: the page is not shown, so it is left alone).
#[derive(Debug, Default)]
pub(crate) struct PagesRead {
    pub model: Option<ModelState>,
    pub measures: Option<MeasuresState>,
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
        let (links, as_of, calendar) = self.model_undo_state();
        ModelState { links, as_of, calendar }
    }

    /// The Measures page's state as Undo keeps it.
    pub(crate) fn measures_page_state(&self) -> MeasuresState {
        let (formulas, meta) = self.measures_state();
        MeasuresState { formulas, meta }
    }

    /// One page's state as commands, or why it cannot be written.
    fn page_state_text(&self, page: &str) -> anyhow::Result<String> {
        match page {
            "Model" => mo::write_state(&self.model_page_state(), &self.page_names()),
            "Measures" => mc::write_state(&self.measures_page_state()),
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
            out.model = Some(s);
        }
        if shows(shown, "Measures") {
            let s = mc::read_state(&calls("Measures")).map_err(|e| format!("{e:#}"))?;
            let model_measures: Vec<String> = self.project.model.measures.iter().map(|m| m.name().to_string()).collect();
            mc::check(&s, &model_measures)?;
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

    /// The pages as the text writes them (shown pages from `read`, the others as they are), for Tidy and Export.
    pub(crate) fn page_states_from(&self, read: &PagesRead) -> Vec<(&'static str, String)> {
        let mut out = self.page_states();
        for (p, text) in out.iter_mut() {
            let written = match *p {
                "Model" => read.model.as_ref().map(|s| mo::write_state(s, &self.page_names())),
                "Measures" => read.measures.as_ref().map(mc::write_state),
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
            let calendar = s.calendar;
            self.restore_model_undo_state((std::mem::take(&mut s.links), std::mem::replace(&mut s.as_of, AsOf::Latest), calendar));
            self.apply_model_change("Change the model in the step log editor", before);
            changed += 1;
        }
        if let Some(s) = read.measures.filter(|s| *s != self.measures_page_state()) {
            let before = self.measures_state();
            self.project.model.formula_measures = s.formulas;
            self.project.model.measure_meta = s.meta;
            self.apply_measures_change("Change the measures in the step log editor".to_string(), before);
            self.shell6.report_live_sig.clear();
            self.project.dirty = true;
            changed += 1;
        }
        changed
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
        parts.push(format!("Measures: {} formula measure(s)", m.formulas.len()));
    }
    format!("{} read back and pass their checks.", parts.join("; "))
}
