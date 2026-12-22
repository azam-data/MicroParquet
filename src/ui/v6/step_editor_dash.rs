//! v6 G3c: the Dashboard and Report pages in the step log editor, like G3a's and G3b's pages. The editor shows each page as
//! commands (`steps_lang::dashboard_cmds`, `report_cmds`); Check reads them back and checks what the pages check (tabs that are
//! open and of the right kind, slots, sizes); Apply makes the page match through the one change path, as one undoable change.
//! Pictures and the report's logo are named by their file's location (v6 G3f); Check reads a new or moved file. KPI cards (the
//! KPIs page's) and what a reader picked on a page are not commands and stay as they are.

use crate::ui::change::Change;
use crate::ui::prelude::*;
use micro_parquet::dashboard::DashItemKind;
use micro_parquet::shell6::Panel6;
use micro_parquet::steps_lang::dashboard_cmds::{self as dc, DashboardState};
use micro_parquet::steps_lang::pages::{pending_id, Names};
use micro_parquet::steps_lang::report_cmds::{self as rc, ReportState};
use serde_json::Value;

impl MicroParquetApp {
    /// Every open tab (tables, pivots and charts) with its project key and tab id, for naming the tabs a card or block shows.
    pub(crate) fn all_names(&self) -> Names {
        Names::new(self.tabs.iter().map(|t| (t.title.clone(), self.project.keys.get(&t.id).cloned(), t.id)).collect())
    }

    pub(crate) fn dashboard_page_state(&self) -> anyhow::Result<DashboardState> {
        dc::state_of(self.project.dashboard.as_ref(), &self.all_names())
    }

    pub(crate) fn report_page_state(&self) -> anyhow::Result<ReportState> {
        rc::state_of(Some(&self.shell6.report))
    }

    /// The tab with project key (or stand-in) `key`: its id, and whether it is a chart tab.
    fn tab_kind_of(&self, key: &str) -> Option<(u64, bool)> {
        let id = pending_id(key).or_else(|| self.model_tab_id(key))?;
        self.tabs.iter().any(|t| t.id == id).then(|| (id, self.chart_tabs.contains_key(&id)))
    }

    fn is_pivot_tab(&self, id: u64) -> bool {
        self.tabs.iter().find(|t| t.id == id).is_some_and(|t| t.steps.iter().any(|s| s.as_pivot_spec().is_some()))
    }

    /// What is wrong with a tab named for `what` (a card or block), or `None`: it is open and of the kind the card or block shows.
    fn tab_refusal(&self, names: &Names, what: &str, key: &str, want: TabWant) -> Option<String> {
        if let Some(visual) = names.planned_is_visual(key) {
            // a tab the same text makes: it is open by the time the card is made
            return match want {
                TabWant::Chart if !visual => Some(format!("{what}: its tab is a pivot made by this text. A chart card shows a chart tab (made on the Visuals page).")),
                TabWant::Pivot if visual => Some(format!("{what}: its tab is a visual made by this text. A pivot card shows a pivot tab (made on the Pivots page).")),
                TabWant::Table if visual => Some(format!("{what}: its table is a chart. Name a table.")),
                _ => None,
            };
        }
        let Some((id, chart)) = self.tab_kind_of(key) else { return Some(format!("{what}: its tab is not open. Open it, or apply the line that makes it first.")) };
        match want {
            TabWant::Chart if !chart => Some(format!("{what}: its tab is not a chart. A chart card shows a chart tab (made on the Visuals page).")),
            TabWant::Pivot if chart || !self.is_pivot_tab(id) => Some(format!("{what}: its tab is not a pivot. A pivot card shows a pivot tab (made on the Pivots page).")),
            TabWant::Table if chart => Some(format!("{what}: its table is a chart. Name a table.")),
            _ => None,
        }
    }

    /// Why the Dashboard commands (as written) cannot be made, or `None`: every card is one the app reads, its tab is open and of
    /// the right kind, its slot is one of its page's, and a chart or pivot card's page is on the dashboard.
    pub(crate) fn check_dashboard(&self, s: &DashboardState, names: &Names) -> Result<(), String> {
        for e in &s.pages.items {
            for f in e.rec.get("filters").and_then(Value::as_array).into_iter().flatten() {
                let tab = f.get("tab").and_then(Value::as_str).unwrap_or("");
                if let Some(why) = self.tab_refusal(names, &format!("The page \"{}\"'s filter", e.name), tab, TabWant::Table) {
                    return Err(why);
                }
            }
        }
        for t in &s.templates.items {
            if t.rec.get("blake3").and_then(Value::as_str).unwrap_or("").is_empty() {
                return Err(format!("The design \"{}\" has no blake3 (the fingerprint of its picture).", t.name));
            }
        }
        for e in &s.cards.items {
            let kind = dc::card_item_kind(e).map_err(|er| format!("{er:#}"))?;
            let what = format!("The card \"{}\"", e.name);
            let refusal = match &kind {
                DashItemKind::Chart(k) => self.tab_refusal(names, &what, k, TabWant::Chart),
                DashItemKind::Pivot(k) => self.tab_refusal(names, &what, k, TabWant::Pivot),
                DashItemKind::TableChart(t) => self.tab_refusal(names, &what, &t.tab, TabWant::Table),
                DashItemKind::Extended(c) => self.tab_refusal(names, &what, &c.tab, TabWant::Table),
                DashItemKind::Image(p) => picture_refusal(&p.file, self.dashboard_picture_files(&e.name).as_slice()).map(|why| format!("{what}: {why}")),
                _ => None,
            };
            if let Some(why) = refusal {
                return Err(why);
            }
            if let Some(slot) = e.rec.get("slot").and_then(Value::as_str) {
                let page = s.pages.items.iter().find(|p| p.name == e.group);
                let slots = page.and_then(|p| p.rec.get("slots")).and_then(Value::as_array);
                let found = slots.into_iter().flatten().find(|x| x.get("name").and_then(Value::as_str) == Some(slot));
                let Some(found) = found else { return Err(format!("{what}: its page \"{}\" has no empty place called \"{slot}\".", e.group)) };
                let sk: micro_parquet::dashboard::SlotKind = serde_json::from_value(found.get("kind").cloned().unwrap_or(Value::Null)).unwrap_or_default();
                if !sk.accepts(&kind) {
                    return Err(format!("{what}: the place \"{slot}\" takes {} only.", sk.label()));
                }
            }
            if let Some(span) = e.rec.get("span").filter(|v| !v.is_null()) {
                let cols = span.get("cols").and_then(Value::as_u64).unwrap_or(0);
                let height = span.get("height").and_then(Value::as_u64).unwrap_or(0);
                if !(3..=12).contains(&cols) || !(96..=520).contains(&height) {
                    return Err(format!("{what}: span needs cols from 3 to 12 and a height from 96 to 520."));
                }
            }
        }
        Ok(())
    }

    /// The file locations of the pictures the dashboard has now under card name `card` (none, or one).
    fn dashboard_picture_files(&self, card: &str) -> Vec<String> {
        let Ok(now) = self.dashboard_page_state() else { return Vec::new() };
        now.cards.items.iter().filter(|e| e.name == card && e.rec.get("kind").and_then(Value::as_str) == Some("Picture")).filter_map(|e| e.rec.get("content").and_then(|c| c.get("file")).and_then(Value::as_str).map(str::to_string)).collect()
    }

    /// Why the Report commands (as written) cannot be made, or `None`.
    pub(crate) fn check_report(&self, s: &ReportState, names: &Names) -> Result<(), String> {
        if let Some(logo) = s.settings.as_ref().and_then(|m| m.get("logo")).filter(|v| !v.is_null()) {
            let Some(file) = logo.as_str() else { return Err("The report's logo is the location of a PNG or JPEG file, in double quotes, or none.".into()) };
            let now: Vec<String> = self.shell6.report.logo.iter().map(|l| l.file.clone()).collect();
            if let Some(why) = picture_refusal(file, &now) {
                return Err(format!("The report's logo: {why}"));
            }
        }
        if let Some(tab) = s.settings.as_ref().and_then(|m| m.get("data_tab")).and_then(Value::as_str).filter(|t| !t.is_empty()) {
            if let Some(why) = self.tab_refusal(names, "The report's data_tab", tab, TabWant::Table) {
                return Err(why);
            }
        }
        for (i, b) in s.blocks.iter().enumerate() {
            let what = format!("Block {}", i + 1);
            let tab = b.get("content").and_then(|c| c.get("tab")).and_then(Value::as_str).unwrap_or("");
            let refusal = match b.get("kind").and_then(Value::as_str).unwrap_or("") {
                "Table" => self.tab_refusal(names, &what, tab, TabWant::Pivot),
                "Chart" => self.tab_refusal(names, &what, tab, TabWant::Chart),
                "Extended" => self.tab_refusal(names, &what, tab, TabWant::Table),
                _ => None,
            };
            if let Some(why) = refusal {
                return Err(why);
            }
            let num = |k: &str| b.get(k).and_then(Value::as_u64).unwrap_or(0);
            let w = num("width");
            if w != 0 && !(micro_parquet::report_studio::MIN_BLOCK_PCT as u64..=100).contains(&w) {
                return Err(format!("{what}: width must be 0 (the full width) or {} to 100.", micro_parquet::report_studio::MIN_BLOCK_PCT));
            }
            let h = num("height_mm");
            if h != 0 && h < micro_parquet::report_studio::MIN_BLOCK_MM as u64 {
                return Err(format!("{what}: height_mm must be 0 (as tall as its content) or at least {}.", micro_parquet::report_studio::MIN_BLOCK_MM));
            }
        }
        Ok(())
    }

    /// Makes the dashboard match `want`; one undoable change. Returns whether anything changed.
    pub(crate) fn apply_dashboard_state(&mut self, want: &DashboardState, kpis: Option<&micro_parquet::steps_lang::record_page::ListState>) -> bool {
        let Ok(now) = self.dashboard_page_state() else { return false };
        let mut want = want.clone();
        if want.settings.is_none() {
            want.settings = now.settings.clone();
        }
        if now == want {
            return false;
        }
        self.project.active = true;
        let before = self.project.dashboard.clone().unwrap_or_default();
        let names = self.all_names();
        let mut counter = self.dashboard_ui.next_id;
        let mut new_id = |prefix: &str, taken: &[String]| loop {
            counter += 1;
            let id = format!("{prefix}{counter}");
            if !taken.contains(&id) {
                return id;
            }
        };
        let mut keys: Vec<(u64, String)> = Vec::new();
        let ids: Vec<u64> = self.tabs.iter().map(|t| t.id).collect();
        for id in ids.into_iter().filter(|id| !self.project.keys.contains_key(id)) {
            keys.push((id, micro_parquet::steps_lang::pages::pending_key(id)));
        }
        // a table with no key yet gets one only when a line uses it
        let used = |d: &DashboardState, stand_in: &str| format!("{d:?}").contains(&stand_in.escape_debug().to_string());
        let mut made: Vec<(String, String)> = Vec::new();
        for (id, stand_in) in &keys {
            if used(&want, stand_in) {
                made.push((stand_in.clone(), self.model_ensure_key(*id)));
            }
        }
        // tabs the same text made (their stand-ins in the lines) now have keys
        made.extend(self.planned_keys(&format!("{want:?}")));
        // KPI cards on a page the lines delete go with it when the KPIs lines no longer list them
        let mut old = self.project.dashboard.clone();
        if let Some(d) = old.as_mut() {
            for p in d.pages.iter_mut().filter(|p| !want.pages.items.iter().any(|w| w.name == p.title)) {
                let title = p.title.clone();
                p.items.retain(|it| !matches!(&it.kind, DashItemKind::Kpi(_)) || kpis.is_some_and(|k| kpi_listed(k, &title, it)));
            }
        }
        let built = dc::build(old.as_ref(), &want, &names, &mut |k| made.iter().find(|(s, _)| s == k).map_or(k.to_string(), |(_, r)| r.clone()), &mut new_id);
        self.dashboard_ui.next_id = counter;
        match built {
            Ok(dash) => {
                let kept = self.settle_dashboard_edit(before, dash, false);
                self.project.dirty = true;
                kept
            }
            Err(e) => {
                self.status_message = format!("{e:#}");
                false
            }
        }
    }

    /// Makes the report match `want`; one undoable change. Returns whether anything changed.
    pub(crate) fn apply_report_state(&mut self, want: &ReportState) -> bool {
        let Ok(now) = self.report_page_state() else { return false };
        let mut want = want.clone();
        if want.settings.is_none() {
            want.settings = now.settings.clone();
        }
        if now == want {
            return false;
        }
        let mut made: Vec<(String, String)> = Vec::new();
        let ids: Vec<u64> = self.tabs.iter().map(|t| t.id).filter(|id| !self.project.keys.contains_key(id)).collect();
        for id in ids {
            let stand_in = micro_parquet::steps_lang::pages::pending_key(id);
            if format!("{want:?}").contains(&stand_in.escape_debug().to_string()) {
                made.push((stand_in, self.model_ensure_key(id)));
            }
        }
        made.extend(self.planned_keys(&format!("{want:?}")));
        let built = rc::build(Some(&self.shell6.report), &want, &mut |k| made.iter().find(|(s, _)| s == k).map_or(k.to_string(), |(_, r)| r.clone()));
        match built {
            Ok(design) => {
                let snap = self.shell6.capture_undo_snapshot();
                self.shell6.report = design;
                self.apply(Change::pages(Panel6::ReportStudio, "Change the report in the step log editor", snap));
                self.project.dirty = true;
                true
            }
            Err(e) => {
                self.status_message = format!("{e:#}");
                false
            }
        }
    }
}

impl MicroParquetApp {
    /// For each open tab whose planned stand-in (`pages::planned_key`) is in `text`: the stand-in and the tab's project key.
    fn planned_keys(&mut self, text: &str) -> Vec<(String, String)> {
        let tabs: Vec<(u64, String)> = self.tabs.iter().map(|t| (t.id, t.title.clone())).collect();
        let mut out = Vec::new();
        for (id, title) in tabs {
            let stand_in = micro_parquet::steps_lang::pages::planned_key(&title);
            if text.contains(&stand_in.escape_debug().to_string()) {
                out.push((stand_in, self.model_ensure_key(id)));
            }
        }
        out
    }

    /// Why the dashboard lines cannot delete a page that has KPI cards the KPIs lines still list; `None` when fine.
    pub(crate) fn deleted_page_refusal(&self, want: &DashboardState, kpis: Option<&micro_parquet::steps_lang::record_page::ListState>) -> Option<String> {
        let d = self.project.dashboard.as_ref()?;
        for p in d.pages.iter().filter(|p| !want.pages.items.iter().any(|w| w.name == p.title)) {
            for it in p.items.iter().filter(|it| matches!(it.kind, DashItemKind::Kpi(_))) {
                if kpis.is_none() {
                    return Some(format!("The page \"{}\" has KPI cards on it. Pick All in the list, so the KPIs lines can say they go too, or delete the cards first.", p.title));
                }
                if kpis.is_some_and(|k| kpi_listed(k, &p.title, it)) {
                    return Some(format!("The page \"{}\" has KPI cards the KPIs lines still list. Delete those lines too, or keep the page.", p.title));
                }
            }
        }
        None
    }
}

/// Why the picture at `file` cannot be read, or `None`; a location in `known` (a picture the page has now) is not read again.
fn picture_refusal(file: &str, known: &[String]) -> Option<String> {
    if known.iter().any(|k| k == file) {
        return None;
    }
    if file.trim().is_empty() {
        return Some("give the location of a PNG or JPEG file.".into());
    }
    micro_parquet::dashboard::ImageSpec::from_file(std::path::Path::new(file)).err().map(|e| format!("{e:#}"))
}

/// Whether the KPIs lines `k` still list item `it` (a KPI card) on page `page`.
fn kpi_listed(k: &micro_parquet::steps_lang::record_page::ListState, page: &str, it: &micro_parquet::dashboard::DashItem) -> bool {
    let DashItemKind::Kpi(spec) = &it.kind else { return false };
    let name = it.title_override.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| spec.title.clone());
    k.items.iter().any(|e| e.group == page && e.name == name)
}

#[derive(Clone, Copy)]
enum TabWant {
    Chart,
    Pivot,
    Table,
}

/// The words of the check for the Dashboard and Report pages.
pub(crate) fn dashboard_count_text(s: &DashboardState) -> String {
    format!("Dashboard: {} page(s), {} card(s), {} design(s)", s.pages.items.len(), s.cards.items.len(), s.templates.items.len())
}

pub(crate) fn report_count_text(s: &ReportState) -> String {
    format!("Report: {} block(s)", s.blocks.len())
}
