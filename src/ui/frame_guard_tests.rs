//! A fault while a screen is drawn (`frame_guard`).

use crate::ui::frame_guard::{words, IN_A_ROW};
use crate::ui::prelude::*;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[test]
fn a_fault_on_a_screen_keeps_the_app_and_its_tables() {
    let mut app = crate::ui::tests::test_app("frame_guard");
    let ctx = egui::Context::default();
    crate::ui::theme::load_fonts(&ctx);
    app.import_clipboard_text("Branch\tBalance\nA\t1\nB\t2", None).expect("a table");
    let frame = |app: &mut MicroParquetApp, broken: bool| {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))), ..Default::default() };
        let _ = ctx.run_ui(input, |ui| {
            app.guarded_frame(ui, |app, ui| {
                app.frame_ui(ui);
                assert!(!broken, "a fault for the test");
            })
        });
    };
    while app.tabs.is_empty() || app.jobs.any_busy() {
        frame(&mut app, false);
    }
    app.active_tool = ActiveToolModal::Parameters;
    frame(&mut app, true);
    assert!(app.active_tool == ActiveToolModal::None);
    assert_eq!(app.shell6.active_panel, micro_parquet::shell6::Panel6::Home);
    assert_eq!(app.status_message, words::FAULT);
    assert_eq!(app.tabs.len(), 1);
    // the next frames draw as always, and faults long apart do not add up
    for _ in 0..3 * IN_A_ROW {
        frame(&mut app, false);
        frame(&mut app, true);
    }
    // a screen that fails every time ends the app
    let ended = catch_unwind(AssertUnwindSafe(|| (0..=IN_A_ROW).for_each(|_| frame(&mut app, true))));
    assert!(ended.is_err());
}
