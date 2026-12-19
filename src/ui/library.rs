//! R14: the Visuals library. It lists what the project holds (pivots, charts, extended charts and data tables), and each entry has
//! "Send to" a dashboard page or the report. The dashboard tile and the report block read the same tab (or the same saved chart)
//! through the same engine path, so both show the same numbers.

use crate::ui::prelude::*;
use micro_parquet::dashboard::DashItemKind;
use micro_parquet::project::SavedExtendedChart;
use micro_parquet::report_studio::DesignBlockKind;
use micro_parquet::shell6::{Panel6, VisualFilter};

/// One entry of the library.
#[derive(Clone, Debug, PartialEq)]
pub enum VisualRef {
    /// A pivot tab, by project key.
    Pivot { key: String, title: String },
    /// A chart tab, by project key.
    Chart { key: String, title: String },
    /// A data tab, by project key (it prints in the report; a dashboard shows pivots).
    Table { key: String, title: String },
    /// A chart saved from "More charts and maps".
    Extended(SavedExtendedChart),
}

impl VisualRef {
    pub fn title(&self) -> &str {
        match self {
            VisualRef::Pivot { title, .. } | VisualRef::Chart { title, .. } | VisualRef::Table { title, .. } => title,
            VisualRef::Extended(c) => &c.title,
        }
    }

    /// What kind of visual it is, as the list says it.
    pub fn kind_word(&self) -> String {
        match self {
            VisualRef::Pivot { .. } => "Pivot".to_string(),
            VisualRef::Chart { .. } => "Chart".to_string(),
            VisualRef::Table { .. } => "Table".to_string(),
            VisualRef::Extended(c) => format!("{} chart", c.kind),
        }
    }
}

/// What a click in the library asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum LibraryAct {
    Open(VisualRef),
    ToDashboard(VisualRef),
    ToReport(VisualRef),
    /// R20: a pivot kept in Visuals becomes a data source (listed in Data too).
    ToData(VisualRef),
}

impl MicroParquetApp {
    /// The entries the chip `filter` shows, in the order of the project: pivots, charts, extended charts, tables.
    pub(crate) fn library_items(&mut self, filter: VisualFilter) -> Vec<VisualRef> {
        let rc = self.report_ctx();
        let mut out = Vec::new();
        if matches!(filter, VisualFilter::All | VisualFilter::Pivots) {
            out.extend(rc.pivot_tabs.iter().map(|(key, title)| VisualRef::Pivot { key: key.clone(), title: title.clone() }));
        }
        if matches!(filter, VisualFilter::All | VisualFilter::Charts) {
            out.extend(rc.chart_tabs.iter().map(|(key, title)| VisualRef::Chart { key: key.clone(), title: title.clone() }));
            out.extend(self.project.extended_charts.iter().cloned().map(VisualRef::Extended));
        }
        if matches!(filter, VisualFilter::All | VisualFilter::Tables) {
            out.extend(rc.data_tabs.iter().map(|(key, title)| VisualRef::Table { key: key.clone(), title: title.clone() }));
        }
        out
    }

    /// The library under the shelves: one row per visual, with Open and "Send to ▾ Dashboard / Report".
    pub(crate) fn render_visuals_library(&mut self, ui: &mut egui::Ui, max_h: f32) {
        let tk = *theme::tokens(self.dark_mode);
        let filter = self.shell6.visual_filter;
        let items = self.library_items(filter);
        let read_only = self.shell6.mode.is_read_only();
        let heading = theme::semibold(format!("Saved visuals ({})", items.len()));
        if items.is_empty() {
            ui.label(heading);
            let line = if filter == VisualFilter::Kpis {
                "KPI cards are made from a measure: Measures, then Send to a dashboard KPI card."
            } else {
                "Nothing saved yet. Build a pivot or a chart, or save one from More charts and maps."
            };
            ui.label(egui::RichText::new(line).color(tk.muted));
            return;
        }
        let mut act: Option<LibraryAct> = None;
        // R19/R20: the list starts folded (owner, 10 Dec 2026: it squeezed the chart under it to nothing on the office laptop);
        // its heading opens it, and egui keeps it open or shut from then on.
        egui::CollapsingHeader::new(heading).id_salt("visuals_library_head").default_open(false).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("visuals_library").max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
                for v in &items {
                    ui.horizontal(|ui| {
                        ui.label(theme::semibold(v.title()));
                        ui.label(egui::RichText::new(v.kind_word()).color(tk.muted));
                        if ui.button("Open").clicked() {
                            act = Some(LibraryAct::Open(v.clone()));
                        }
                        ui.add_enabled_ui(!read_only, |ui| {
                            ui.menu_button(format!("Send to {}", theme::ph::CARET_DOWN), |ui| {
                                let on_dash = !matches!(v, VisualRef::Table { .. });
                                if ui.add_enabled(on_dash, egui::Button::new("Dashboard")).on_disabled_hover_text("A dashboard shows pivots and charts. Send a pivot of this table.").clicked() {
                                    act = Some(LibraryAct::ToDashboard(v.clone()));
                                    ui.close_menu();
                                }
                                if ui.button("Report").clicked() {
                                    act = Some(LibraryAct::ToReport(v.clone()));
                                    ui.close_menu();
                                }
                                if self.visual_only(v) && ui.button("Data (as a data source)").on_hover_text("List this pivot in Data too, as a table other steps, links and pivots can use").clicked() {
                                    act = Some(LibraryAct::ToData(v.clone()));
                                    ui.close_menu();
                                }
                            });
                        });
                    });
                }
            });
        });
        match act {
            Some(LibraryAct::Open(v)) => self.open_visual(&v),
            Some(LibraryAct::ToDashboard(v)) => {
                self.status_message = self.send_visual_to_dashboard(&v).unwrap_or_else(|e| e);
            }
            Some(LibraryAct::ToReport(v)) => {
                self.status_message = self.send_visual_to_report(&v).unwrap_or_else(|e| e);
            }
            Some(LibraryAct::ToData(v)) => {
                if let VisualRef::Pivot { key, title } = &v {
                    if let Some(id) = self.model_tab_id(key) {
                        self.project.visual_only_ids.remove(&id);
                        self.project.dirty = true;
                        self.status_message = format!("'{title}' is now a data source: it is listed in Data too.");
                    }
                }
            }
            None => {}
        }
    }

    /// Opens the visual: a tab comes to the front in Data, a saved extended chart loads into More charts and maps.
    pub(crate) fn open_visual(&mut self, v: &VisualRef) {
        let key = match v {
            VisualRef::Pivot { key, .. } | VisualRef::Chart { key, .. } | VisualRef::Table { key, .. } => key.clone(),
            VisualRef::Extended(c) => c.tab.clone(),
        };
        let idx = self.model_tab_id(&key).and_then(|id| self.tabs.iter().position(|t| t.id == id));
        if let Some(i) = idx {
            self.active_tab = i;
        }
        match v {
            VisualRef::Extended(c) => {
                self.shell6.charts_abc.load_saved_chart(c);
                self.shell6.charts_abc.open = true;
                self.activate_panel6(Panel6::Visuals);
            }
            // R20: a pivot kept in Visuals opens there (Data does not list it)
            _ if self.visual_only(v) => self.activate_panel6(Panel6::Visuals),
            _ => self.activate_panel6(Panel6::Data),
        }
    }

    /// R20: a pivot built from the shelves and kept in Visuals only.
    pub(crate) fn visual_only(&self, v: &VisualRef) -> bool {
        match v {
            VisualRef::Pivot { key, .. } => self.model_tab_id(key).is_some_and(|id| self.project.visual_only_ids.contains(&id)),
            _ => false,
        }
    }

    /// "Send to ▸ Dashboard": the visual goes on the dashboard's current page, in the next free place. A pivot or a chart tab is
    /// shown from the tab itself, so the tile has the numbers the tab has.
    pub(crate) fn send_visual_to_dashboard(&mut self, v: &VisualRef) -> Result<String, String> {
        match v {
            VisualRef::Table { title, .. } => Err(format!("'{title}' is a data table. A dashboard shows pivots and charts: build a pivot of it first.")),
            VisualRef::Extended(c) => self.add_extended_chart_to_dashboard(c.clone()).map(|_| format!("Sent '{}' to the dashboard.", c.title)),
            VisualRef::Pivot { key, title } => self.dashboard_add_kind(DashItemKind::Pivot(key.clone())).map(|_| format!("Sent '{title}' to the dashboard.")),
            VisualRef::Chart { key, title } => self.dashboard_add_kind(DashItemKind::Chart(key.clone())).map(|_| format!("Sent '{title}' to the dashboard.")),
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
            VisualRef::Pivot { key, .. } | VisualRef::Table { key, .. } => DesignBlockKind::Table { tab: key.clone() },
            VisualRef::Chart { key, .. } => DesignBlockKind::Chart { tab: key.clone() },
            VisualRef::Extended(c) => {
                micro_parquet::charts::extended::dashboard_form_check(&c.kind).map_err(|e| format!("The report can't print this chart: {e}"))?;
                if c.tab.is_empty() || c.cat_col.is_empty() || c.val_col.is_empty() {
                    return Err(format!("'{}' does not name its table and columns yet. Open its table, then save the chart again in More charts and maps.", c.title));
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
