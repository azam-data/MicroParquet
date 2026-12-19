//! v6 S1: the Pivots page. It lists the pivots of the open tables and starts a new one with the existing pivot builder.
//! The full page (Compact and Tabular layouts, sort lists, export) is session M3.

use super::words as w;
use crate::ui::prelude::*;
use micro_parquet::commands::CommandId;
use micro_parquet::shell6::Panel6;
use micro_parquet::workspace::View;

/// One pivot the page lists: its tab and title.
#[derive(Clone, Debug, PartialEq)]
pub struct PivotEntry {
    pub tab_idx: usize,
    pub title: String,
}

impl MicroParquetApp {
    /// The pivot tabs, in tab order.
    pub(crate) fn pivot_entries(&self) -> Vec<PivotEntry> {
        (0..self.tabs.len())
            .filter(|i| self.tab_is_pivot(*i))
            .filter_map(|i| self.tabs.get(i).map(|t| PivotEntry { tab_idx: i, title: t.title.clone() }))
            .collect()
    }

    /// The first tab that is a table (not a pivot, not a chart).
    fn first_plain_table(&self) -> Option<usize> {
        self.tabs.iter().enumerate().position(|(i, t)| !self.tab_is_pivot(i) && !self.chart_tabs.contains_key(&t.id))
    }

    /// Opens the pivot of tab `idx` where it is listed: the Visuals page when it was sent there, else Data.
    pub(crate) fn open_pivot_entry(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        let panel = if self.tab_visible_in(View::Report, idx) { Panel6::Visuals } else { Panel6::Data };
        self.activate_panel6(panel);
        self.active_tab = idx;
        self.selected_column = None;
        self.init_tool_defaults_from_active_tab();
    }

    pub(crate) fn render_pivots_page(&mut self, ui: &mut egui::Ui) {
        let tk = theme::active_tokens(self.dark_mode);
        let entries = self.pivot_entries();
        let has_table = self.first_plain_table().is_some();
        let mut open: Option<usize> = None;
        let mut new_pivot = false;
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        egui::Frame::none().inner_margin(egui::Margin::same(theme::SPACE_L)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = theme::SPACE_S;
            ui.label(theme::semibold(w::PIVOTS_TITLE).size(theme::TEXT_HINT_TITLE).color(tk.ink));
            ui.label(egui::RichText::new(w::PIVOTS_LINE).color(tk.muted));
            if !self.shell6.mode.is_read_only() {
                let b = ui
                    .add_enabled(has_table, egui::Button::new(format!("{}  {}", theme::ph::PLUS, w::PIVOTS_NEW)))
                    .on_hover_text(w::PIVOTS_NEW_TIP)
                    .on_disabled_hover_text(w::PIVOTS_NEED_TABLE);
                rects.push((w::PIVOTS_NEW.to_string(), b.rect));
                new_pivot = b.clicked();
            }
            ui.add_space(theme::SPACE_S);
            if entries.is_empty() {
                let text = if has_table { w::PIVOTS_NONE } else { w::PIVOTS_NEED_TABLE };
                ui.label(egui::RichText::new(text).color(tk.muted));
            }
            for e in &entries {
                let r = ui.add(egui::Button::new(format!("{}  {}", theme::ph::GRID_NINE, e.title)).frame(false));
                rects.push((format!("Pivot {}", e.title), r.rect));
                if r.clicked() {
                    open = Some(e.tab_idx);
                }
            }
        });
        self.ws.hint_rects = rects;
        if new_pivot {
            let ctx = ui.ctx().clone();
            // the builder reads the active tab: a table, never a pivot
            let active_ok = self.tabs.get(self.active_tab).is_some_and(|t| !self.tab_is_pivot(self.active_tab) && !self.chart_tabs.contains_key(&t.id));
            if !active_ok {
                if let Some(i) = self.first_plain_table() {
                    self.active_tab = i;
                }
            }
            self.run_command(&ctx, CommandId::Pivot);
        }
        if let Some(i) = open {
            self.open_pivot_entry(i);
        }
    }
}
