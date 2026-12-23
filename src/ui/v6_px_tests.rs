//! Every window pixel is painted by the app (owner's Windows screenshot, 22 Dec: a black strip right of the grid with the
//! side panel folded, and grey lines under the top bar and the ribbon at App 125%). The GPU clears the window before the
//! app paints, so any pixel the panels leave partly bare shows the clear colour. Checked on all nine pages, the Data
//! page's side panel folded and open, light and dark, at App 100%, 105%, 125% and 150%, and on a 125% Windows screen.

use super::pixel_cover_tests::uncovered;
use crate::ui::prelude::*;
use super::v6_d6_tests::data_rig;
use crate::theme;
use micro_parquet::shell6::Panel6;

const PAGES: [Panel6; 9] = [
    Panel6::Home,
    Panel6::Data,
    Panel6::Model,
    Panel6::Measures,
    Panel6::Pivots,
    Panel6::Visuals,
    Panel6::Kpis,
    Panel6::DashboardStudio,
    Panel6::ReportStudio,
];

/// The owner's maximised window: 1920 x 1040 pixels on a screen of scale `native`, at App zoom `zoom`. (The test context
/// has no screen scale of its own, so the two are applied together as one zoom: the pixels are the same.)
fn check(native: f32, zoom: f32, dark: bool, pages: &[Panel6], fails: &mut Vec<String>) {
    for folded in [false, true] {
        let mut r = data_rig("px_cover", 1.0, 1920.0, 1040.0, dark);
        theme::apply_ui_theme(&r.ctx, dark, native * zoom);
        r.app.ui_zoom = native * zoom;
        r.input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1040.0) / (native * zoom)));
        r.app.show_steps_sidebar = !folded;
        for &page in pages {
            if folded && page != Panel6::Data {
                continue; // the side panel belongs to the Data page only
            }
            r.app.activate_panel6(page);
            r.draw(3);
            crate::ui::tests::settle(&mut r.app);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let u = uncovered(&r.ctx, out);
            assert_eq!(u.size, (1920, 1040), "the window is the owner's 1920 x 1040 pixels");
            if u.count > 0 {
                fails.push(format!("{page:?} (screen {native}, App {zoom}, {}, side panel {}): {u}", if dark { "dark" } else { "light" }, if folded { "folded" } else { "open" }));
            }
        }
    }
}

#[test]
fn every_window_pixel_is_painted_light() {
    let mut fails = Vec::new();
    for zoom in [1.0, 1.05, 1.25, 1.5] {
        check(1.0, zoom, false, &PAGES, &mut fails);
    }
    // Windows at 125% picks App 105% on first start
    check(1.25, 1.05, false, &PAGES, &mut fails);
    assert!(fails.is_empty(), "unpainted window pixels:\n{}", fails.join("\n"));
}

#[test]
fn every_window_pixel_is_painted_dark() {
    let mut fails = Vec::new();
    for zoom in [1.0, 1.25] {
        check(1.0, zoom, true, &PAGES, &mut fails);
    }
    assert!(fails.is_empty(), "unpainted window pixels:\n{}", fails.join("\n"));
}

/// MicroParquet's Classic layout (kept for this release) at App 100% and 125%.
#[cfg(feature = "banking")]
#[test]
fn every_window_pixel_is_painted_in_the_classic_layout() {
    let mut fails = Vec::new();
    for zoom in [1.0, 1.25] {
        let mut r = data_rig("px_classic", 1.0, 1920.0, 1040.0, false);
        r.app.use_shell6_rail = false;
        theme::apply_ui_theme(&r.ctx, false, zoom);
        r.app.ui_zoom = zoom;
        r.input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1040.0) / zoom));
        r.draw(3);
        crate::ui::tests::settle(&mut r.app);
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let u = uncovered(&r.ctx, out);
        if u.count > 0 {
            fails.push(format!("Classic layout at App {zoom}: {u}"));
        }
    }
    assert!(fails.is_empty(), "unpainted window pixels:\n{}", fails.join("\n"));
}

/// Whatever is left bare shows the theme's page colour, never eframe's near-black default.
#[test]
fn the_window_is_cleared_with_the_page_colour() {
    for dark in [false, true] {
        let want = theme::active_tokens(dark).bg;
        assert_eq!(theme::window_clear(dark), want);
    }
}

/// The owner's screen for a side-by-side with their Windows screenshot: `PX_OWNER_CSV=<file> PX_OUT=<png>` opens the file
/// on the Data page at App 125% in a 1920 x 1040 window, side panel folded, and writes the picture.
#[test]
fn px_write_owner_screen() {
    let (Ok(csv), Ok(png)) = (std::env::var("PX_OWNER_CSV"), std::env::var("PX_OUT")) else {
        return;
    };
    let mut app = crate::ui::tests::test_app("px_owner");
    app.use_shell6_rail = true;
    app.num_format = micro_parquet::edition::default_number_format();
    let src = TabSource::SingleFile { path: csv.clone().into(), is_parquet: false, config: Default::default() };
    let i = crate::ui::tests::open_tab(&mut app, src, vec![]);
    if let Some(t) = app.tabs.get_mut(i) {
        t.title = std::path::Path::new(&csv).file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
    }
    app.activate_panel6(Panel6::Data);
    app.show_steps_sidebar = false;
    let zoom = 1.25;
    let (ctx, mut input) = crate::ui::render_tests::screen(1.0, 1920.0, 1040.0);
    theme::apply_ui_theme(&ctx, false, zoom);
    app.ui_zoom = zoom;
    input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1040.0) / zoom));
    let mut r = crate::ui::render_tests_p4::Rig { app, ctx, input, what: "px_owner".into() };
    r.draw(6);
    super::v6_d6_tests::write_png(&mut r, std::path::Path::new(&png));
}
