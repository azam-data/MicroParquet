//! U3: the chart dialog. Everything that starts or edits a chart (the Chart button, a gallery card or suggestion, Chart this
//! result, a saved chart, Edit on a chart tab) opens the chart studio in a dialog of its own, as wide as the pivot builder,
//! with the controls on the left and the chart on the right. It no longer sends the user to the Data side panel.

use crate::ui::prelude::*;

/// The dialog's title (the render tests find the dialog by it).
pub(crate) fn chart_builder_title() -> String {
    format!("{}  Chart", theme::ph::CHART_BAR)
}

/// What the dialog drew (the render tests read it).
#[derive(Clone, Debug, Default)]
pub struct ChartBuilderRects {
    pub window: Option<egui::Rect>,
    pub create: Option<egui::Rect>,
    pub forms: Option<egui::Rect>,
    pub pop: Option<egui::Rect>,
    pub close: Option<egui::Rect>,
}

impl MicroParquetApp {
    /// Opens the chart dialog as soon as no other dialog is open (the gallery closes itself first). While the chart is in its
    /// own window (Pop out) that window is the studio, so no dialog opens.
    pub(crate) fn open_chart_builder(&mut self) {
        if !self.chart_popped {
            self.chart_builder_next = true;
        }
    }

    /// Called before and after the dialogs are drawn: a pending chart dialog takes the place of a dialog that has closed.
    pub(crate) fn take_chart_builder_request(&mut self) {
        if self.chart_builder_next && self.active_tool == ActiveToolModal::None {
            self.chart_builder_next = false;
            self.active_tool = ActiveToolModal::ChartBuilder;
        }
    }

    /// The Chart button: opens the dialog on the open tab, or closes it when it is open.
    pub(crate) fn toggle_chart_builder(&mut self) {
        if self.active_tool == ActiveToolModal::ChartBuilder {
            self.active_tool = ActiveToolModal::None;
            self.chart_builder_next = false;
        } else if self.chart_popped {
            self.status_message = "The chart is in its own window. Close that window to bring it back here.".to_string();
        } else if self.tabs.is_empty() {
            self.status_message = "Open a file first, then make a chart of it.".to_string();
        } else {
            self.chart_attach_tab_pub();
            self.open_chart_builder();
        }
    }

    /// The chart studio in a dialog: the tab it charts and "Chart forms…" / "Pop out" at the top, the controls beside the chart
    /// in the middle (Save chart… is among the controls), and "Open as chart tab" and "Close" at the bottom. Esc closes it.
    pub(crate) fn render_chart_builder(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        if self.tabs.is_empty() {
            return ModalOutcome { close: true, step: None };
        }
        let tk = *theme::tokens(self.dark_mode);
        // Esc closes the dialog, unless a text box or a drop-down list has it (they close first)
        let esc_busy = ctx.wants_keyboard_input() || ctx.memory(|m| m.any_popup_open());
        let mut close = !self.command_open && !esc_busy && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let can_pop = !ctx.embed_viewports();
        let tab_title = self.tabs.iter().find(|t| Some(t.id) == self.chart.tab_id).or_else(|| self.tabs.get(self.active_tab)).map(|t| t.title.clone()).unwrap_or_default();
        let editing = self.chart.editing.is_some();
        let has_data = self.chart.data.is_some();
        let mut rects = ChartBuilderRects::default();
        let (mut forms, mut pop, mut create) = (false, false, false);
        let title = chart_builder_title();
        let out = theme::modal(&title)
            .default_width(theme::DIALOG_W_PIVOT_BUILDER_OPEN)
            .min_width(theme::DIALOG_MIN_W_PIVOT_BUILDER)
            .fill_height()
            .show(ctx, |d| {
                d.header(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("Data: {tab_title}")).color(tk.ink2));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if can_pop {
                                let b = ui.button(format!("{} Pop out", egui_phosphor::regular::ARROW_SQUARE_OUT)).on_hover_text("Show the chart in its own window, which you can move to another monitor or make bigger");
                                rects.pop = Some(b.rect);
                                pop = b.clicked();
                            }
                            let b = ui.button("Chart forms\u{2026}").on_hover_text("Pick a chart by the question it answers, or let the app suggest one");
                            rects.forms = Some(b.rect);
                            forms = b.clicked();
                        });
                    });
                });
                let h = d.body_max_h();
                d.body(|ui| {
                    let w = ui.available_width();
                    ui.allocate_ui_with_layout(egui::vec2(w, h), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_min_size(egui::vec2(w, h));
                        self.render_chart_studio(ui, true);
                    });
                });
                d.footer(|ui| {
                    ui.horizontal(|ui| {
                        if !editing {
                            let b = ui.add_enabled_ui(has_data, |ui| theme::primary_button(ui, "Open as chart tab")).inner.on_hover_text("Put this chart on a tab of its own, which dashboards and the report can use");
                            rects.create = Some(b.rect);
                            create = b.clicked();
                        }
                        let b = ui.button("Close");
                        rects.close = Some(b.rect);
                        if b.clicked() {
                            close = true;
                        }
                    });
                });
            });
        rects.window = out.map(|o| o.response.rect);
        self.chart_builder_rects = rects;
        // Save chart… or Open saved chart… among the controls opened its own dialog: the chart dialog comes back after it
        if self.active_tool != ActiveToolModal::ChartBuilder {
            self.chart_builder_next = true;
            return ModalOutcome { close: false, step: None };
        }
        if create {
            self.chart_open_as_chart_tab();
            close = true;
        }
        if forms {
            // Close on the gallery comes back here; a card changes the chart and comes back here too
            self.open_chart_gallery();
            self.chart_builder_next = true;
            return ModalOutcome { close: false, step: None };
        }
        if pop {
            self.chart_popped = true;
            self.chart_pop_requests += 1;
            close = true;
        }
        // an edit of a chart tab that was updated or given up ends the dialog too
        if editing && self.chart.editing.is_none() {
            close = true;
        }
        ModalOutcome { close, step: None }
    }
}
