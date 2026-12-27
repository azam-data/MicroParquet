//! Phase 11 F3: the Forecast card of the Analytics pane. It edits the `forecast` of the chart in the Chart tab (the studio's spec);
//! the chart is calculated again by the usual worker and shows the forecast, its bands and the back-test notes. HTML, PDF, PowerPoint,
//! Excel and the dashboard read the chart tab's data, so they show the forecast too once the chart tab is updated.

use crate::ui::prelude::*;
use micro_parquet::charts::spec::ChartKind;
use micro_parquet::forecast::MONTHS;
use micro_parquet::forecast_chart::{parse_month, ForecastShow, ForecastSpec, ModelPick, OverlaySpec};

/// BDT per Crore: adjustments are typed in Crore and kept in BDT, the unit of the numbers.
const CRORE: f64 = theme::FORECAST_CRORE;

impl MicroParquetApp {
    pub(crate) fn render_forecast_card(&mut self, ui: &mut egui::Ui) {
        let tk = *theme::tokens(self.dark_mode);
        if self.tabs.is_empty() {
            ui.add(egui::Label::new(egui::RichText::new("Open a table and draw a line chart by month to forecast it.").color(tk.muted)).wrap());
            return;
        }
        self.chart_attach_tab_pub();
        self.chart_tick();
        egui::Frame::NONE.fill(tk.surface).stroke(theme::line(tk.border)).corner_radius(egui::epaint::CornerRadiusF32::same(theme::RADIUS_PANEL)).inner_margin(egui::epaint::MarginF32::same(theme::SPACE_S)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::semibold("Forecast"));
            ui.add(egui::Label::new(egui::RichText::new("Extends the line chart in the Chart tab by 3 to 12 months, with 80% and 95% bands. It is an estimate, never a result.").color(tk.muted)).wrap());
            let mut on = self.chart.spec.forecast.is_some();
            let before = on;
            crate::ui::kit::controls::checkbox(ui, &mut on, "Add a forecast to this chart");
            if on != before {
                self.chart.spec.forecast = on.then(ForecastSpec::default);
            }
            let kind = self.chart.spec.kind;
            let Some(mut f) = self.chart.spec.forecast.clone() else {
                return;
            };
            if kind != ChartKind::Line {
                ui.colored_label(theme::warning(ui), "A forecast is drawn on a line chart.");
                if ui.button("Make it a line chart").clicked() {
                    self.chart.spec.kind = ChartKind::Line;
                }
            }
            egui::Grid::new("forecast_grid").num_columns(2).spacing(egui::vec2(theme::SPACE_M, theme::SPACE_XS)).show(ui, |ui| {
                ui.label("Months ahead");
                ui.add(egui::DragValue::new(&mut f.horizon).range(3..=12));
                ui.end_row();
                ui.label("Model");
                crate::ui::kit::controls::combo::from_id_salt("forecast_model").selected_text(f.model.label()).show_ui(ui, |ui| {
                    for m in ModelPick::ALL {
                        ui.selectable_value(&mut f.model, m, m.label());
                    }
                });
                ui.end_row();
                if self.chart.spec.series.is_some() {
                    ui.label("Series");
                    crate::ui::kit::controls::combo::from_id_salt("forecast_show").selected_text(if f.show == ForecastShow::Total { "Forecast each, show the total" } else { "Forecast and show each" }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut f.show, ForecastShow::Total, "Forecast each, show the total");
                        ui.selectable_value(&mut f.show, ForecastShow::EachSeries, "Forecast and show each");
                    });
                    ui.end_row();
                }
            });
            crate::ui::kit::controls::checkbox(ui, &mut f.clean_outliers, "Set unusual months aside before fitting").on_hover_text("A month far from its neighbours (and from its usual calendar-month pattern) is flagged below and replaced by what its neighbours say, for the fit only. The chart still shows the real value.");
            // manual adjustments: "+200 Cr in March"
            ui.label(theme::semibold("Adjustments").color(tk.muted));
            let (y0, m0) = self.chart.data.as_ref().and_then(|d| d.categories.last().and_then(|c| parse_month(c))).map(|(y, m)| if m == 12 { (y + 1, 1) } else { (y, m + 1) }).unwrap_or((2027, 1));
            let mut remove: Option<usize> = None;
            let names: Vec<String> = self.chart.data.as_ref().map(|d| d.kept_series.clone()).unwrap_or_default();
            for (i, o) in f.overlays.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    crate::ui::kit::controls::combo::from_id_salt(("forecast_ov_m", i)).width(theme::FORECAST_MONTH_W).selected_text(MONTHS[(o.month.clamp(1, 12) - 1) as usize]).show_ui(ui, |ui| {
                        for (k, m) in MONTHS.iter().enumerate() {
                            ui.selectable_value(&mut o.month, k as u32 + 1, *m);
                        }
                    });
                    ui.add(egui::DragValue::new(&mut o.year).range(2000..=2100));
                    let mut cr = o.amount / CRORE;
                    if ui.add(egui::DragValue::new(&mut cr).speed(1.0).suffix(" Cr")).changed() {
                        o.amount = cr * CRORE;
                    }
                    crate::ui::kit::controls::checkbox(ui, &mut o.from_here, "and after");
                    if ui.small_button("Remove").clicked() {
                        remove = Some(i);
                    }
                });
            }
            if let Some(i) = remove {
                f.overlays.remove(i);
            }
            if ui.button("Add an adjustment").on_hover_text("For example +200 Cr in March: a known inflow or outflow the history cannot show.").clicked() {
                f.overlays.push(OverlaySpec { year: y0, month: m0, amount: 0.0, from_here: false, series: String::new() });
            }
            let _ = names;
            if self.chart.spec.forecast.as_ref() != Some(&f) {
                self.chart.spec.forecast = Some(f);
            }
            ui.add_space(theme::SPACE_XS);
            if self.chart.busy {
                ui.label(egui::RichText::new("Calculating\u{2026}").color(tk.muted));
            }
            if let Some(e) = &self.chart.error {
                ui.add(egui::Label::new(egui::RichText::new(e).color(theme::danger(ui))).wrap());
            } else if let Some(d) = &self.chart.data {
                for n in d.notes.iter() {
                    ui.add(egui::Label::new(egui::RichText::new(n).size(theme::TEXT_LABEL).color(tk.muted)).wrap());
                }
            }
            ui.add(egui::Label::new(egui::RichText::new("To keep it: Update the chart tab (Chart tab, Update). Dashboards, PowerPoint, PDF, HTML and Excel then show the forecast.").size(theme::TEXT_LABEL).color(tk.muted)).wrap());
        });
    }
}

impl MicroParquetApp {
    /// Phase 12 T3: the Target card. A target line and red/amber/green zones on the chart being edited.
    pub(crate) fn render_target_card(&mut self, ui: &mut egui::Ui) {
        use micro_parquet::charts::spec::ChartTarget;
        use micro_parquet::kpi::KpiUnit;
        use micro_parquet::target::Direction;
        let tk = *theme::tokens(self.dark_mode);
        if self.tabs.is_empty() {
            return;
        }
        egui::Frame::NONE.fill(tk.surface).stroke(theme::line(tk.border)).corner_radius(egui::epaint::CornerRadiusF32::same(theme::RADIUS_PANEL)).inner_margin(egui::epaint::MarginF32::same(theme::SPACE_S)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::semibold("Target and bands"));
            ui.add(egui::Label::new(egui::RichText::new("Draws a target line on a column, bar, line or area chart, with red, amber and green zones behind it.").color(tk.muted)).wrap());
            let mut on = self.chart.spec.target.is_some();
            let before = on;
            crate::ui::kit::controls::checkbox(ui, &mut on, "Add a target to this chart");
            if on != before {
                self.chart.spec.target = on.then(ChartTarget::default);
            }
            let Some(mut t) = self.chart.spec.target.clone() else {
                return;
            };
            egui::Grid::new("target_grid").num_columns(2).spacing(egui::vec2(theme::SPACE_M, theme::SPACE_XS)).show(ui, |ui| {
                ui.label("Target");
                ui.horizontal(|ui| {
                    ui.add(egui::DragValue::new(&mut t.value).speed(1.0));
                    crate::ui::kit::controls::combo::from_id_salt("target_unit").width(theme::ANALYTICS_UNIT_W).selected_text(t.unit.label()).show_ui(ui, |ui| {
                        for u in [KpiUnit::Crore, KpiUnit::Lakh, KpiUnit::Million, KpiUnit::Absolute, KpiUnit::Percent, KpiUnit::Thousand, KpiUnit::Billion] {
                            ui.selectable_value(&mut t.unit, u, u.label());
                        }
                    });
                });
                ui.end_row();
                ui.label("Good is");
                crate::ui::kit::controls::combo::from_id_salt("target_dir").selected_text(if t.direction == Direction::Up { "Up (income, deposits)" } else { "Down (cost, NPL)" }).show_ui(ui, |ui| {
                    ui.selectable_value(&mut t.direction, Direction::Up, "Up (income, deposits)");
                    ui.selectable_value(&mut t.direction, Direction::Down, "Down (cost, NPL)");
                });
                ui.end_row();
                ui.label("Green within");
                ui.add(egui::DragValue::new(&mut t.bands.green_within_pct).range(0.0..=theme::PCT_MAX).speed(0.5).suffix("%"));
                ui.end_row();
                ui.label("Amber within");
                ui.add(egui::DragValue::new(&mut t.bands.amber_within_pct).range(0.0..=theme::PCT_MAX).speed(0.5).suffix("%"));
                ui.end_row();
                ui.label("Line label");
                ui.add(egui::TextEdit::singleline(&mut t.label).hint_text("Target").desired_width(theme::ANALYTICS_TEXT_W));
                ui.end_row();
            });
            crate::ui::kit::controls::checkbox(ui, &mut t.show_bands, "Show the red, amber and green zones");
            if self.chart.spec.target.as_ref() != Some(&t) {
                self.chart.spec.target = Some(t);
            }
            ui.add(egui::Label::new(egui::RichText::new("The zones are percentages of the target: green at or on the good side of it, amber up to the amber margin, red beyond. Each zone is named in words as well as colour.").size(theme::TEXT_LABEL).color(tk.muted)).wrap());
        });
    }
}

impl MicroParquetApp {
    /// Phase 12 W4: the What-if card. Scenarios (name, rate shift in bp, growth %), the active one, and which measures it moves.
    pub(crate) fn render_whatif_card(&mut self, ui: &mut egui::Ui) {
        use micro_parquet::whatif::{check_role, parallel_shock_bp, Role, Scenario, WhatIf};
        let tk = *theme::tokens(self.dark_mode);
        if self.tabs.is_empty() {
            return;
        }
        let mut w = self.project.model.what_if.clone();
        let as_of = self.model_as_of().map(|(d, _)| d);
        let measures: Vec<(String, Result<(), String>, Result<(), String>)> = self.project.model.measures.iter().map(|m| (m.name().to_string(), check_role(m, Role::Volume), check_role(m, Role::Rate))).collect();
        let mut note = String::new();
        egui::Frame::NONE.fill(tk.surface).stroke(theme::line(tk.border)).corner_radius(egui::epaint::CornerRadiusF32::same(theme::RADIUS_PANEL)).inner_margin(egui::epaint::MarginF32::same(theme::SPACE_S)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(theme::semibold("What-if"));
            ui.add(egui::Label::new(egui::RichText::new("A rate shift and a growth % change the measures you mark, from the as-of month on. Past months stay actual. Every changed number is labelled as a scenario.").color(tk.muted)).wrap());
            if w.scenarios.is_empty() {
                if ui.button("Start with Base, Optimistic and Stressed").clicked() {
                    w.scenarios = WhatIf::starter();
                    w.active = "Base".into();
                }
            } else {
                let shown = if w.active.is_empty() { "None (actuals)".to_string() } else { w.active.clone() };
                ui.horizontal_wrapped(|ui| {
                    ui.label("Scenario");
                    crate::ui::kit::controls::combo::from_id_salt("whatif_active").selected_text(shown).show_ui(ui, |ui| {
                        ui.selectable_value(&mut w.active, String::new(), "None (actuals)");
                        for s in w.scenarios.iter() {
                            ui.selectable_value(&mut w.active, s.name.clone(), s.name.clone());
                        }
                    });
                    if ui.small_button("Add").clicked() {
                        let mut n = w.scenarios.len() + 1;
                        while w.scenarios.iter().any(|s| s.name == format!("Scenario {n}")) {
                            n += 1;
                        }
                        w.scenarios.push(Scenario { name: format!("Scenario {n}"), ..Default::default() });
                        w.active = format!("Scenario {n}");
                    }
                    if ui.small_button("Delete").clicked() {
                        let a = w.active.clone();
                        w.scenarios.retain(|s| s.name != a);
                        w.active.clear();
                    }
                });
                let active = w.active.clone();
                if let Some(i) = w.scenarios.iter().position(|s| s.name == active) {
                    let old = w.scenarios[i].name.clone();
                    let mut name = old.clone();
                    egui::Grid::new("whatif_grid").num_columns(2).spacing(egui::vec2(theme::SPACE_M, theme::SPACE_XS)).show(ui, |ui| {
                        ui.label("Name");
                        ui.add(egui::TextEdit::singleline(&mut name).desired_width(theme::ANALYTICS_TEXT_W));
                        ui.end_row();
                        ui.label("Rate shift");
                        ui.add(egui::Slider::new(&mut w.scenarios[i].rate_shift_bp, -theme::WHATIF_RATE_MAX_BP..=theme::WHATIF_RATE_MAX_BP).suffix(" bp"));
                        ui.end_row();
                        ui.label("Growth");
                        ui.add(egui::Slider::new(&mut w.scenarios[i].growth_pct, -theme::WHATIF_GROWTH_MAX_PCT..=theme::WHATIF_GROWTH_MAX_PCT).suffix(" %"));
                        ui.end_row();
                    });
                    if name != old && !name.trim().is_empty() {
                        w.scenarios[i].name = name.clone();
                        w.active = name;
                    }
                    if ui.button("Copy the IRRBB parallel shock").on_hover_text("Reads the size from the IRRBB shock rule file in force at the as-of date.").clicked() {
                        match as_of {
                            None => note = "Set the as-of date in Model first.".into(),
                            Some(d) => match parallel_shock_bp(d, "BDT") {
                                Ok(bp) => w.scenarios[i].rate_shift_bp = bp,
                                Err(e) => note = e.to_string(),
                            },
                        }
                    }
                }
            }
            ui.label(theme::semibold("Measures it moves").color(tk.muted));
            if measures.is_empty() {
                ui.add(egui::Label::new(egui::RichText::new("Add measures with Ctrl+K \u{25b8} Model measures first.").color(tk.muted)).wrap());
            }
            for (name, vol, rate) in measures.iter() {
                let cur = w.role_of(name);
                let mut pick = cur;
                ui.horizontal(|ui| {
                    ui.label(name);
                    crate::ui::kit::controls::combo::from_id_salt(("whatif_role", name)).selected_text(match pick { None => "Not changed", Some(Role::Volume) => "Volume", Some(Role::Rate) => "Rate" }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut pick, None, "Not changed");
                        if vol.is_ok() {
                            ui.selectable_value(&mut pick, Some(Role::Volume), "Volume");
                        }
                        if rate.is_ok() {
                            ui.selectable_value(&mut pick, Some(Role::Rate), "Rate");
                        }
                    });
                });
                if pick != cur {
                    w.marked.retain(|m| &m.measure != name);
                    if let Some(r) = pick {
                        w.marked.push(micro_parquet::whatif::Marked { measure: name.clone(), role: r });
                    }
                }
            }
            if let Err(e) = w.check() {
                ui.add(egui::Label::new(egui::RichText::new(e).color(theme::danger(ui))).wrap());
            }
            if !note.is_empty() {
                ui.add(egui::Label::new(egui::RichText::new(&note).color(theme::danger(ui))).wrap());
            }
        });
        if w != self.project.model.what_if && w.check().is_ok() {
            self.project.model.what_if = w;
        }
    }
}
