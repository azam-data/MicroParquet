//! OB3a UI acceptance tests:
//! - Renders the shared 6-panel rail (expanded 168 px & collapsed 48 px), Author & Viewer modes,
//!   Measures panel, Visuals shelf bar (with 5 Rows fields), and Report studio panel in light & dark
//!   at 800x560 and 1320x740.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::shell6::{
    render_measures_panel, render_rail6, render_report_studio_panel, render_visuals_shelf_bar,
    Shell6Ui,
};
use micro_parquet::shell6::{AppMode, Panel6};

#[test]
fn ob3a_six_panel_shell_renders_in_light_and_dark_at_two_sizes() {
    for (w, h) in [(800.0_f32, 560.0_f32), (1320.0, 740.0)] {
        for dark in [false, true] {
            let (ctx, input) = screen(1.0, w, h);
            theme::apply_ui_theme(&ctx, dark, 1.0);
            let mut state = Shell6Ui::default();

            for panel in Panel6::ALL {
                state.active_panel = panel;
                let out = ctx.run(input.clone(), |c| {
                    egui::SidePanel::left("ob3a_rail").show(c, |ui| {
                        render_rail6(ui, &mut state);
                    });
                    egui::CentralPanel::default().show(c, |ui| match state.active_panel {
                        Panel6::Measures => {
                            render_measures_panel(ui, &mut state, &["Total Revenue".into(), "Net Margin %".into()]);
                        }
                        Panel6::Visuals => {
                            render_visuals_shelf_bar(
                                ui,
                                &mut state,
                                &["Region", "Country", "Branch", "Product", "Channel"],
                                &["Quarter"],
                                &["Total Revenue"],
                            );
                        }
                        Panel6::ReportStudio => {
                            render_report_studio_panel(ui, &mut state, "Monthly Executive Pack");
                        }
                        _ => {
                            ui.label(panel.label());
                        }
                    });
                });
                assert!(
                    !out.shapes.is_empty(),
                    "panel {:?} produced no shapes at {w}x{h} dark={dark}",
                    panel
                );
            }

            // Collapsed 48 px rail + Viewer mode
            state.rail_collapsed = true;
            state.mode = AppMode::Viewer;
            let out = ctx.run(input.clone(), |c| {
                egui::SidePanel::left("ob3a_rail_v").show(c, |ui| {
                    render_rail6(ui, &mut state);
                });
                egui::CentralPanel::default().show(c, |ui| {
                    render_report_studio_panel(ui, &mut state, "Viewer Report");
                });
            });
            assert!(!out.shapes.is_empty());
        }
    }
}
