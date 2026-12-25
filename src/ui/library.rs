//! R14: "Send to" for the project's visuals (pivots, charts, extended charts): each has "Send to" a dashboard page or the report. The dashboard tile and the report block read the same tab (or the same saved chart)
//! through the same engine path, so both show the same numbers.

use crate::ui::prelude::*;
use micro_parquet::project::SavedExtendedChart;
use micro_parquet::dashboard::DashItemKind;
use micro_parquet::report_studio::DesignBlockKind;
use micro_parquet::shell6::Panel6;

/// One entry of the library.
#[derive(Clone, Debug, PartialEq)]
pub enum VisualRef {
    /// A pivot tab, by project key (Q3b: "Send to report" also sends a data table this way: both are a Table block).
    Pivot { key: String, title: String },
    /// A chart tab, by project key.
    Chart { key: String, title: String },
    /// A chart from "More charts and maps".
    Extended(SavedExtendedChart),
}

impl VisualRef {
    pub fn title(&self) -> &str {
        match self {
            VisualRef::Pivot { title, .. } | VisualRef::Chart { title, .. } => title,
            VisualRef::Extended(c) => &c.title,
        }
    }

}

impl MicroParquetApp {

    /// "Send to ▸ Dashboard": the visual goes on the dashboard's current page, in the next free place. A pivot or a chart tab is
    /// shown from the tab itself, so the tile has the numbers the tab has.
    pub(crate) fn send_visual_to_dashboard(&mut self, v: &VisualRef) -> Result<String, String> {
        match v {
            VisualRef::Pivot { key, title } => self.dashboard_add_kind(DashItemKind::Pivot(key.clone()), None).map(|_| format!("Sent '{title}' to the dashboard.")),
            VisualRef::Chart { key, title } => self.dashboard_add_kind(DashItemKind::Chart(key.clone()), None).map(|_| format!("Sent '{title}' to the dashboard.")),
            VisualRef::Extended(c) => self.add_extended_chart_to_dashboard(c.clone()).map(|_| format!("Sent '{}' to the dashboard.", c.title)),
        }
    }

    /// Puts `kind` on the dashboard's open page and selects it. One undo step and one step-log line, written only when the tile
    /// was added: a refusal leaves the dashboard (and the undo list) as it was.
    pub(crate) fn dashboard_add_kind(&mut self, kind: DashItemKind, title: Option<String>) -> Result<String, String> {
        if self.shell6.mode.is_read_only() {
            return Err("Viewer mode is read-only. Switch to Author mode to change the dashboard.".to_string());
        }
        let prev = self.project.dashboard.clone();
        let mut dash = prev.clone().unwrap_or_default();
        if dash.pages.is_empty() {
            dash.pages.push(micro_parquet::dashboard::DashPage { id: "page_1".into(), title: "Overview".into(), layout: micro_parquet::dashboard::PageLayout::Columns, ..Default::default() });
        }
        let pi = self.dashboard_ui.page.min(dash.pages.len() - 1);
        let before = dash.pages[pi].items.len();
        self.dashboard_ui.notice.clear();
        self.dash_add_item(&mut dash, pi, kind);
        let added = dash.pages[pi].items.len() > before;
        let Some(item) = dash.pages[pi].items.last_mut().filter(|_| added) else {
            return Err(std::mem::take(&mut self.dashboard_ui.notice));
        };
        item.title_override = title.or(item.title_override.take());
        let id = item.id.clone();
        self.project.active = true;
        self.project.dashboard = Some(dash);
        self.apply_dashboard_change("Add tile", &prev.unwrap_or_default());
        self.dashboard_ui.last_tick_fp = None;
        self.project.dirty = true;
        Ok(id)
    }

    /// "Send to Dashboard" / "Send to Report" from a visual or a pivot (the prototype's `sendVisualTo…`): the send, then the page
    /// it went to opens with the new tile or block selected. A refusal says why on the status line and stays on the page.
    pub(crate) fn send_visual(&mut self, v: &VisualRef, to_dashboard: bool) {
        let r = if to_dashboard { self.send_visual_to_dashboard(v) } else { self.send_visual_to_report(v) };
        match r {
            Ok(msg) => {
                self.status_message = msg;
                self.activate_panel6(if to_dashboard { Panel6::DashboardStudio } else { Panel6::ReportStudio });
            }
            Err(e) => self.status_message = e,
        }
    }

    /// "Send to Dashboard" / "Send to Report" from the Visuals or Pivots page: chart or pivot tab `id`, named by its project key
    /// (the key the Dashboard and Report look tabs up by, and the one a saved project keeps), never by its file name.
    pub(crate) fn send_tab(&mut self, id: u64, to_dashboard: bool) {
        let Some(title) = self.tabs.iter().find(|t| t.id == id).map(|t| t.title.clone()) else { return };
        let key = self.model_ensure_key(id);
        let v = if self.chart_tabs.contains_key(&id) { VisualRef::Chart { key, title } } else { VisualRef::Pivot { key, title } };
        self.send_visual(&v, to_dashboard);
    }

    /// "Send to Slides" from the Visuals or Pivots page: the same tab, on a new last slide.
    pub(crate) fn send_tab_to_slides(&mut self, id: u64) {
        let Some(title) = self.tabs.iter().find(|t| t.id == id).map(|t| t.title.clone()) else { return };
        let key = self.model_ensure_key(id);
        let kind = if self.chart_tabs.contains_key(&id) { DashItemKind::Chart(key) } else { DashItemKind::Pivot(key) };
        self.send_to_slides(kind, &title);
    }

    /// "Send to ▸ Report": a new block after the selected one (else at the end). A saved extended chart must name its table and
    /// columns (it does once it was saved or added to a dashboard with the table open); a form the PDF can't draw is refused here.
    pub(crate) fn send_visual_to_report(&mut self, v: &VisualRef) -> Result<String, String> {
        if self.shell6.mode.is_read_only() {
            return Err("Viewer mode is read-only. Switch to Author mode to change the report.".to_string());
        }
        let kind = match v {
            VisualRef::Pivot { key, .. } => DesignBlockKind::Table { tab: key.clone() },
            VisualRef::Chart { key, .. } => DesignBlockKind::Chart { tab: key.clone() },
            VisualRef::Extended(c) => {
                micro_parquet::charts::extended::dashboard_form_check(&c.kind).map_err(|e| format!("The report can't print this chart: {e}"))?;
                if c.tab.is_empty() || c.missing().is_some() {
                    return Err(format!("'{}' does not name its table and columns yet. Open its table, then try again.", c.title));
                }
                DesignBlockKind::Extended { chart: c.clone() }
            }
        };
        self.shell6.propose_edit(micro_parquet::shell6::Panel6::ReportStudio, "Send to report");
        let after = self.shell6.report_selected.clone();
        let id = self.shell6.report.add(kind, after.as_deref());
        self.shell6.report_selected = Some(id);
        self.project.dirty = true;
        Ok(format!("Sent '{}' to the report.", v.title()))
    }
}
