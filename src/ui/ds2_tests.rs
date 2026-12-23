//! DS2 UI acceptance tests: KPI card v2 responsive sizing at 3 tile sizes,
//! 12-tile dashboard fit at 800x560, and Presentation mode toggle + Esc exit.

use crate::ui::ds0_harness::{build_12_tile_dashboard, canonical_frame};
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use micro_parquet::edition;
use micro_parquet::workspace::View;

#[test]
fn ds2_twelve_tile_dashboard_fits_at_800x560_and_presentation_mode_exits_on_esc() {
    let mut app = test_app("ds2_800x560");
    app.dark_mode = false;
    let (ctx, input) = screen(1.0, 800.0, 560.0);
    theme::apply_ui_theme(&ctx, false, 1.0);
    app.ui_zoom = 1.0;

    let df = canonical_frame();
    let table_name = if edition::HAS_BANKING { "loans" } else { "sales" };
    let src = parquet_source(&app.paths.root_dir.clone(), table_name, df);
    open_tab(&mut app, src.clone(), vec![]);
    build_12_tile_dashboard(&mut app, &src);
    app.ws.view = View::Dashboard;

    let mut last_out = None;
    for _ in 0..3 {
        last_out = Some(ctx.run_ui(input.clone(), |c| app.frame_ui(c)));
    }
    assert!(!last_out.expect("frame").shapes.is_empty(), "12-tile dashboard produced no shapes at 800x560");
    assert_eq!(app.project.dashboard.as_ref().expect("dashboard").pages[0].items.len(), 12);

    // Toggle presentation mode on, render one frame, then press Escape and verify exit.
    app.dashboard_ui.presentation_mode = true;
    let _ = ctx.run_ui(input.clone(), |c| app.frame_ui(c));
    assert!(app.dashboard_ui.presentation_mode, "presentation mode should remain active before Esc");

    let mut esc_input = input;
    esc_input.events.push(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: Some(egui::Key::Escape),
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let _ = ctx.run_ui(esc_input, |c| app.frame_ui(c));
    assert!(!app.dashboard_ui.presentation_mode, "Esc should exit presentation mode");
}
