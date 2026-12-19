//! v6 S1: the KPIs page. It lists the KPI cards on the project's dashboard and opens one there. The full page (cards, KPI from
//! a column, targets and red/amber/green bands) is session V3.

use super::words as w;
use crate::ui::prelude::*;
use micro_parquet::dashboard::{DashItemKind, Dashboard};
use micro_parquet::shell6::Panel6;

/// One KPI card the page lists.
#[derive(Clone, Debug, PartialEq)]
pub struct KpiEntry {
    pub page: usize,
    pub page_title: String,
    pub item_id: String,
    pub title: String,
}

/// The KPI cards of `dash`, page by page.
pub fn kpi_entries(dash: &Dashboard) -> Vec<KpiEntry> {
    let mut v = Vec::new();
    for (pi, page) in dash.pages.iter().enumerate() {
        for item in &page.items {
            if let DashItemKind::Kpi(spec) = &item.kind {
                let title = item.title_override.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| spec.title.clone());
                v.push(KpiEntry { page: pi, page_title: page.title.clone(), item_id: item.id.clone(), title });
            }
        }
    }
    v
}

impl MicroParquetApp {
    /// Opens the Dashboard page; with `card`, on that card's page with the card selected.
    pub(crate) fn open_kpi_on_dashboard(&mut self, card: Option<&KpiEntry>) {
        self.activate_panel6(Panel6::DashboardStudio);
        if let Some(c) = card {
            self.dashboard_ui.page = c.page;
            self.dashboard_ui.selected = Some(c.item_id.clone());
        }
    }

    pub(crate) fn render_kpis_page(&mut self, ui: &mut egui::Ui) {
        let tk = theme::active_tokens(self.dark_mode);
        // (a project without a dashboard yet has no cards; work that is not a project has no dashboard at all)
        let entries = self.project.active.then(|| self.project.dashboard.as_ref().map(kpi_entries).unwrap_or_default());
        let mut go: Option<Option<KpiEntry>> = None;
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        egui::Frame::none().inner_margin(egui::Margin::same(theme::SPACE_L)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = theme::SPACE_S;
            ui.label(theme::semibold(w::KPIS_TITLE).size(theme::TEXT_HINT_TITLE).color(tk.ink));
            match &entries {
                None => {
                    ui.label(egui::RichText::new(w::KPIS_NEED_PROJECT).color(tk.muted));
                }
                Some(list) => {
                    ui.label(egui::RichText::new(w::KPIS_LINE).color(tk.muted));
                    let b = ui.button(w::KPIS_GO_DASHBOARD);
                    rects.push((w::KPIS_GO_DASHBOARD.to_string(), b.rect));
                    if b.clicked() {
                        go = Some(None);
                    }
                    ui.add_space(theme::SPACE_S);
                    if list.is_empty() {
                        ui.label(egui::RichText::new(w::KPIS_NONE).color(tk.muted));
                    }
                    for e in list {
                        let r = ui
                            .add(egui::Button::new(format!("{}  {}", theme::ph::GAUGE, e.title)).frame(false))
                            .on_hover_text(format!("On the page '{}'", e.page_title));
                        rects.push((format!("KPI {}", e.title), r.rect));
                        if r.clicked() {
                            go = Some(Some(e.clone()));
                        }
                    }
                }
            }
        });
        self.ws.hint_rects = rects;
        if let Some(card) = go {
            self.open_kpi_on_dashboard(card.as_ref());
        }
    }
}
