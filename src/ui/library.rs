//! R14: "Send to" for the project's visuals (pivots, charts, extended charts): each has "Send to" a dashboard page or the report. The dashboard tile and the report block read the same tab (or the same saved chart)
//! through the same engine path, so both show the same numbers.

use crate::ui::prelude::*;
use micro_parquet::project::SavedExtendedChart;
use micro_parquet::dashboard::DashItemKind;
use micro_parquet::report_studio::DesignBlockKind;

/// One entry of the library.
#[derive(Clone, Debug, PartialEq)]
pub enum VisualRef {
    /// A pivot tab, by project key.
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
            VisualRef::Pivot { key, title } => self.dashboard_add_kind(DashItemKind::Pivot(key.clone())).map(|_| format!("Sent '{title}' to the dashboard.")),
            VisualRef::Chart { key, title } => self.dashboard_add_kind(DashItemKind::Chart(key.clone())).map(|_| format!("Sent '{title}' to the dashboard.")),
            VisualRef::Extended(c) => self.add_extended_chart_to_dashboard(c.clone()).map(|_| format!("Sent '{}' to the dashboard.", c.title)),
        }
    }

    fn dashboard_add_kind(&mut self, kind: DashItemKind) -> Result<String, String> {
        if self.shell6.mode.is_read_only() {
            return Err("Viewer mode is read-only. Switch to Author mode to change the dashboard.".to_string());
        }
        self.project.active = true;
        if let Some(prev) = self.project.dashboard.clone() {
            self.apply_dashboard_change("Add tile", &prev);
        }
        let mut dash = self.project.dashboard.take().unwrap_or_default();
        if dash.pages.is_empty() {
            dash.pages.push(micro_parquet::dashboard::DashPage { id: "page_1".into(), title: "Overview".into(), ..Default::default() });
        }
        let pi = self.dashboard_ui.page.min(dash.pages.len() - 1);
        let before = dash.pages[pi].items.len();
        self.dash_add_item(&mut dash, pi, kind);
        let added = dash.pages[pi].items.len() > before;
        let id = dash.pages[pi].items.last().filter(|_| added).map(|i| i.id.clone());
        self.project.dashboard = Some(dash);
        let Some(id) = id else {
            return Err(std::mem::take(&mut self.dashboard_ui.notice));
        };
        self.dashboard_ui.last_tick_fp = None;
        self.project.dirty = true;
        Ok(id)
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
                if c.tab.is_empty() || c.cat_col.is_empty() || c.val_col.is_empty() {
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
