//! R6: the new shell. Every one of the pages (nine from v6 S1), at the owner's laptop (1536 × 864 at 125%) and at a small window
//! (800 × 560): the prototype's top bar and no old menu bar, the side panel only in Data, nothing overlapping, and every
//! command still reachable without the old menus. `R6_WRITE_SHOTS=1` writes the pictures (light and dark) to
//! `target/r6-shots/<edition>/`.

use crate::ui::ds0_harness::{build_12_tile_dashboard, canonical_frame, python_bin};
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_r::dump_output;
use crate::ui::tests::{open_tab, parquet_source, settle, test_app};
use micro_parquet::shell6::{AppMode, Panel6, RAIL_COLLAPSED_W, RAIL_EXPANDED_W};
use micro_parquet::workspace::View;
use std::path::PathBuf;

/// (pixels per point, logical width, logical height, name)
const SIZES: [(f32, f32, f32, &str); 2] = [(1.25, 1536.0 / 1.25, 864.0 / 1.25, "1536x864@125"), (1.0, 800.0, 560.0, "800x560")];

/// What the new top bar holds; everything else in `bar_rects` is the panel's toolbar.
const TOP_BAR_ITEMS: [&str; 15] = ["Mark", "Name", "Project", "Saved", "Projects", "Save", "Undo", "Redo", "Search", "Mode", "Theme", "Settings", "Minimise", "Maximise", "Close"];

/// What only the old menu bar had.
const OLD_MENUS: [&str; 2] = ["File", "Help"];

struct Shot {
    app: MicroParquetApp,
    ctx: egui::Context,
    input: egui::RawInput,
    what: String,
}

impl Shot {
    fn draw(&mut self, n: usize) -> egui::FullOutput {
        let mut last = None;
        for _ in 0..n {
            settle(&mut self.app);
            last = Some(self.ctx.run(self.input.clone(), |c| self.app.frame_ui(c)));
        }
        settle(&mut self.app);
        last.expect("a frame")
    }
}

fn shot(panel: Panel6, size: (f32, f32, f32, &str), dark: bool) -> Shot {
    let (ppp, w, h, name) = size;
    let mut app = test_app(&format!("r6_{panel:?}_{name}_{dark}"));
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    let src = parquet_source(&app.paths.root_dir.clone(), if micro_parquet::edition::HAS_BANKING { "loans" } else { "sales" }, canonical_frame());
    open_tab(&mut app, src.clone(), vec![]);
    app.show_steps_sidebar = true;
    if panel == Panel6::DashboardStudio {
        build_12_tile_dashboard(&mut app, &src);
    }
    let (ctx, input) = screen(ppp, w, h);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut s = Shot { app, ctx, input, what: format!("{panel:?} at {name}{}", if dark { " dark" } else { "" }) };
    s.draw(2);
    s.app.activate_panel6(panel);
    if panel == Panel6::DashboardStudio {
        s.app.ws.view = View::Dashboard;
        s.app.dashboard_ui.open = true;
    }
    s
}

fn overlap(a: egui::Rect, b: egui::Rect) -> bool {
    a.intersect(b).width() > 0.5 && a.intersect(b).height() > 0.5
}

fn check(s: &mut Shot) {
    s.draw(4);
    let what = s.what.clone();
    let screen = s.ctx.screen_rect();
    let bar = s.app.ws.bar_rects.clone();
    let names: Vec<&str> = bar.iter().map(|(n, _)| n.as_str()).collect();
    for old in OLD_MENUS {
        assert!(!names.contains(&old), "{what}: the old menu {old} is gone: {names:?}");
    }
    for need in ["Mark", "Name", "Search", "Mode", "Theme", "Settings"] {
        assert!(names.contains(&need), "{what}: the top bar has {need}: {names:?}");
    }
    let (top, tools): (Vec<_>, Vec<_>) = bar.iter().cloned().partition(|(n, _)| TOP_BAR_ITEMS.contains(&n.as_str()));
    for (n, r) in &top {
        assert!(r.top() >= -0.5 && r.bottom() <= theme::SHELL_TOP_BAR_H + 0.5, "{what}: {n} is in the top bar: {r:?}");
        assert!(r.left() >= -0.5 && r.right() <= screen.right() + 0.5, "{what}: {n} is inside the window: {r:?}");
    }
    for group in [&top, &tools] {
        for (i, (na, ra)) in group.iter().enumerate() {
            for (nb, rb) in group.iter().skip(i + 1) {
                assert!(!overlap(*ra, *rb), "{what}: {na} {ra:?} and {nb} {rb:?} overlap");
            }
        }
    }
    for (n, r) in &tools {
        assert!(r.top() >= theme::SHELL_TOP_BAR_H - 0.5 && r.right() <= screen.right() + 0.5, "{what}: toolbar item {n} is inside the window, under the top bar: {r:?}");
    }
    // the side panel (or its show arrow) is drawn in Data only
    let panel = s.app.shell6.active_panel;
    assert_eq!(s.app.ws.panel_toggle_rect.is_some(), panel == Panel6::Data, "{what}: the side panel is shown in Data and nowhere else");
    // the rail is 212 px (56 folded) and its buttons are inside it
    let rail_w = if s.app.shell6.rail_collapsed || s.app.shell6.rail_narrow { RAIL_COLLAPSED_W } else { RAIL_EXPANDED_W };
    for (v, r) in &s.app.ws.rail_rects {
        assert!(r.right() <= rail_w + 0.5 && r.top() >= theme::SHELL_TOP_BAR_H - 0.5, "{what}: the rail button {v:?} is inside the rail: {r:?}");
    }
}

#[test]
fn r6_every_panel_has_the_new_top_bar_no_old_menus_and_the_side_panel_only_in_data() {
    let write = std::env::var("R6_WRITE_SHOTS").is_ok();
    let py = if write { Some(python_bin().expect("R6_WRITE_SHOTS=1 needs python3 with numpy and Pillow")) } else { None };
    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/r6-shots").join(micro_parquet::edition::EDITION_ID);
    if write {
        std::fs::create_dir_all(&out_dir).expect("shots dir");
    }
    for size in SIZES {
        for (i, panel) in Panel6::ALL.into_iter().enumerate() {
            for dark in [false, true] {
                if dark && !write {
                    continue;
                }
                let mut s = shot(panel, size, dark);
                check(&mut s);
                if let Some(py) = py {
                    let out = s.draw(1);
                    let json = std::env::temp_dir().join(format!("r6_{}_{i}_{dark}.json", std::process::id()));
                    dump_output(&s.ctx, out, &json, dark);
                    let png = out_dir.join(format!("{}_{}_{:?}{}.png", size.3, i + 1, panel, if dark { "-dark" } else { "" }));
                    let r = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
                    let _ = std::fs::remove_file(&json);
                    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
                }
            }
        }
    }
}

#[test]
fn r6_the_rail_folds_to_56_px_and_nothing_overlaps() {
    for size in SIZES {
        let mut s = shot(Panel6::Visuals, size, false);
        s.app.shell6.rail_collapsed = true;
        check(&mut s);
        let rail = s.ctx.used_rect();
        assert!(rail.width() > 0.0);
    }
}

#[test]
fn r6_viewer_mode_from_the_top_bar_leaves_author_panels_for_the_dashboard() {
    let mut s = shot(Panel6::Data, SIZES[0], false);
    s.draw(2);
    s.app.set_shell_mode(AppMode::Viewer);
    s.draw(2);
    assert_eq!(s.app.shell6.active_panel, Panel6::DashboardStudio, "Viewer mode shows the dashboard");
    assert!(s.app.ws.panel_toggle_rect.is_none(), "no side panel in Viewer mode");
}

#[test]
fn r6_side_panel_tabs_take_you_to_data_and_analytics_is_one_of_them() {
    use crate::ui::steps::RightTab;
    let mut s = shot(Panel6::Visuals, SIZES[0], false);
    s.draw(2);
    s.app.toggle_analytics();
    s.draw(3);
    assert_eq!(s.app.shell6.active_panel, Panel6::Data, "Analytics opens in the Data panel");
    assert_eq!(s.app.right_tab, RightTab::Analytics);
    assert!(s.app.ws.panel_toggle_rect.is_some(), "the side panel shows");
    s.app.activate_panel6(Panel6::Home);
    s.draw(3);
    assert!(s.app.ws.panel_toggle_rect.is_none(), "Home has no side panel");
}

#[test]
fn r6_every_command_is_reachable_without_the_old_menus() {
    // the search (Ctrl+K, and the box in the top bar) lists every command; the panel toolbars hold those of their panel
    let mut s = shot(Panel6::Data, SIZES[0], false);
    s.draw(2);
    s.app.open_command_palette();
    let listed: Vec<micro_parquet::commands::CommandId> = s.app.palette_command_ids();
    for c in micro_parquet::commands::COMMANDS {
        assert!(listed.contains(&c.id), "{:?} is in the search", c.id);
    }
    // the dashboard without a project says what to do instead of showing the data table
    let mut s = shot(Panel6::Data, SIZES[0], false);
    s.app.project.active = false;
    s.app.project.dashboard = None;
    s.app.activate_panel6(Panel6::DashboardStudio);
    s.draw(3);
    assert_eq!(s.app.shell6.active_panel, Panel6::DashboardStudio);
    assert!(s.app.ws.hint_rects.iter().any(|(n, _)| n.starts_with("Save project")), "the hint offers to save a project: {:?}", s.app.ws.hint_rects);
}

// ------------------------------------------------------------------------------------------------- R7

#[test]
fn r7_every_command_is_in_the_search_and_in_a_place_of_the_new_shell() {
    let mut s = shot(Panel6::Data, SIZES[0], false);
    s.draw(2);
    s.app.open_command_palette();
    let listed = s.app.palette_command_ids();
    let places = micro_parquet::workspace::shell_reachable_commands();
    for c in micro_parquet::commands::COMMANDS {
        assert!(listed.contains(&c.id), "{:?} is in the search", c.id);
        assert!(places.contains(&c.id), "{:?} ({}) is in no toolbar, menu or the Settings dialog of the new shell", c.id, c.title);
    }
}

#[test]
fn s1_the_projects_menu_is_in_the_top_bar_and_no_longer_in_the_page_toolbars() {
    for panel in [Panel6::Data, Panel6::Visuals, Panel6::Model] {
        for size in SIZES {
            let mut s = shot(panel, size, false);
            s.draw(4);
            let items = s.app.panel_toolbar_items().expect("the panel has a toolbar");
            assert!(!items.iter().any(|(i, _)| matches!(i, micro_parquet::workspace::BarItem::Menu(micro_parquet::workspace::MenuKind::Project))), "{}: no Projects menu in the page toolbar", s.what);
            let bar = s.app.ws.bar_rects.clone();
            let projects = bar.iter().filter(|(n, _)| n == "Projects").map(|(_, r)| *r).collect::<Vec<_>>();
            assert_eq!(projects.len(), 1, "{}: one Projects menu: {:?}", s.what, bar.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>());
            assert!(projects[0].bottom() <= theme::SHELL_TOP_BAR_H + 0.5, "{}: it is in the top bar: {:?}", s.what, projects[0]);
        }
    }
}

#[test]
fn r7_the_rail_is_70_percent_of_r6_and_starts_folded_and_the_dashboard_sidebar_is_60_percent() {
    assert!((RAIL_EXPANDED_W - 212.0 * 0.7).abs() < 0.5, "expanded rail {RAIL_EXPANDED_W}");
    assert!((RAIL_COLLAPSED_W - 56.0 * 0.7).abs() < 0.5, "folded rail {RAIL_COLLAPSED_W}");
    assert!((theme::DASH_LEFT_W - 200.0 * 0.6).abs() < 0.5, "dashboard sidebar {}", theme::DASH_LEFT_W);
    let s = shot(Panel6::Data, SIZES[0], false);
    assert!(s.app.shell6.rail_collapsed, "a new session starts with the rail folded");
    // folded: the icons are inside the 39 px rail; unfolded: the labels are inside the 148 px rail
    for fold in [true, false] {
        let mut s = shot(Panel6::Data, SIZES[0], false);
        s.app.shell6.rail_collapsed = fold;
        s.draw(4);
        let w = if fold { RAIL_COLLAPSED_W } else { RAIL_EXPANDED_W };
        assert!(!s.app.ws.rail_rects.is_empty());
        for (v, r) in &s.app.ws.rail_rects {
            assert!(r.left() >= -0.5 && r.right() <= w + 0.5, "folded={fold}: {v:?} {r:?} is inside the {w} px rail");
            assert!(r.width() >= 30.0 && r.height() >= 30.0, "folded={fold}: {v:?} stays a usable target: {r:?}");
        }
    }
}

// ---- R8: Home as the project overview, the column separators, Pivotry's chart colour

/// The width the plan names for Home (no card may be cut off there).
const SIZE_1291: (f32, f32, f32, &str) = (1.0, 1291.0, 800.0, "1291x800");

#[test]
fn r8_home_cards_wrap_and_none_is_cut_off_at_1291_px_or_in_a_small_window() {
    for size in [SIZE_1291, SIZES[0], SIZES[1]] {
        for fold in [true, false] {
            let mut s = shot(Panel6::Home, size, false);
            s.app.shell6.rail_collapsed = fold;
            s.draw(4);
            let what = format!("{} folded={fold}", s.what);
            let screen = s.ctx.screen_rect();
            let rail_w = if s.app.shell6.rail_collapsed || s.app.shell6.rail_narrow { RAIL_COLLAPSED_W } else { RAIL_EXPANDED_W };
            let rects = s.app.shell6.home_rects.clone();
            let names: Vec<&str> = rects.iter().map(|(n, _)| n.as_str()).collect();
            for need in ["Open", "Recent projects", "More ways"] {
                assert!(names.contains(&need), "{what}: Home has the {need} card: {names:?}");
            }
            assert_eq!(names.iter().filter(|n| n.starts_with("Start ")).count(), 4, "{what}: four quick starts: {names:?}");
            assert_eq!(names.iter().filter(|n| n.starts_with("Sample ")).count(), micro_parquet::samples::SampleDataset::ALL.len(), "{what}: every sample: {names:?}");
            for (n, r) in &rects {
                assert!(r.left() >= rail_w - 0.5, "{what}: {n} starts right of the rail: {r:?}");
                assert!(r.right() <= screen.right() + 0.5, "{what}: {n} is not cut off at the right: {r:?} in {screen:?}");
                assert!(r.width() >= 150.0, "{what}: {n} keeps a readable width: {r:?}");
            }
            for (i, (na, ra)) in rects.iter().enumerate() {
                for (nb, rb) in rects.iter().skip(i + 1) {
                    assert!(!overlap(*ra, *rb), "{what}: {na} {ra:?} and {nb} {rb:?} overlap");
                }
            }
        }
    }
}

#[test]
fn r8_home_lists_the_dashboard_pages_the_report_the_visuals_and_the_recent_projects() {
    let mut s = shot(Panel6::DashboardStudio, SIZES[0], false);
    let recent = s.app.paths.root_dir.join("Deposit review.mpproj").display().to_string();
    s.app.settings.recent_projects = vec![recent.clone()];
    let home = s.app.home_overview();
    let pages = s.app.project.dashboard.as_ref().map(|d| d.pages.len()).unwrap_or(0);
    assert!(pages >= 1, "the dashboard has a page");
    assert_eq!(home.dashboard_pages.len(), pages, "every dashboard page is in the Open list");
    assert_eq!(home.tables.len(), s.app.tabs.len());
    assert_eq!(home.report_title, format!("{} Executive Report", micro_parquet::edition::APP_NAME), "a report with no title shows the app's report name");
    assert_eq!(home.recent, vec![("Deposit review".to_string(), recent)], "recent projects, by name");
    // and Home draws them in its Open card
    s.app.activate_panel6(Panel6::Home);
    s.draw(3);
    assert!(s.app.shell6.home_rects.iter().any(|(n, _)| n == "Open"));
}

#[test]
fn r8_the_rail_and_dashboard_column_have_a_divider_that_stands_out_in_both_themes() {
    fn lum(c: egui::Color32) -> f32 {
        let f = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }
    fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }
    for dark in [false, true] {
        let tk = theme::active_tokens(dark);
        let div = theme::panel_divider(dark);
        assert!(contrast(div, tk.surface) > contrast(tk.border, tk.surface), "dark={dark}: the divider is stronger than the subtle border");
        assert!(contrast(div, tk.bg) >= 1.6, "dark={dark}: the divider shows against the canvas: {}", contrast(div, tk.bg));
    }
    // and it is drawn: the rail and the dashboard pages column each end in a divider-coloured line
    for dark in [false, true] {
        let mut s = shot(Panel6::DashboardStudio, SIZES[0], dark);
        let out = s.draw(1);
        let div = theme::panel_divider(dark);
        let lines = out
            .shapes
            .iter()
            .filter(|c| matches!(&c.shape, egui::Shape::LineSegment { points, stroke } if stroke.color == egui::epaint::ColorMode::Solid(div) && (points[0].x - points[1].x).abs() < 0.1))
            .count();
        assert!(lines >= 2, "dark={dark}: the rail and the pages column each have a divider line ({lines} found)");
    }
}

#[test]
fn r8_pivotry_charts_start_in_the_brand_colour_and_microparquet_keeps_its_palette() {
    let spec = micro_parquet::design::ThemeSpec::default();
    let (light, _) = micro_parquet::design::derive_palette(&spec, false);
    let slot0 = micro_parquet::charts::tokens::series_colour(0, false).expect("slot 0");
    if micro_parquet::edition::HAS_BANKING {
        if !micro_parquet::design::is_custom_theme_active() {
            assert_eq!(slot0, micro_parquet::charts::tokens::SERIES_LIGHT[0], "MicroParquet keeps the validated palette");
        }
    } else {
        // (another test may have picked a theme; the first series is that theme's brand colour either way)
        assert_eq!(slot0, micro_parquet::design::active_palette(false).brand.brand.u32_rgb(), "Pivotry's first series is its brand colour");
        if !micro_parquet::design::is_custom_theme_active() {
            assert_eq!(slot0, light.brand.brand.u32_rgb(), "teal by default");
            assert_eq!(micro_parquet::design::default_edition_preset(), micro_parquet::design::ThemePreset::Teal);
        }
    }
}

/// `R8_WRITE_SHOTS=1`: Home and the Dashboard, light and dark, at the owner's laptop size and at 1291 px, to `target/r8-shots/<edition>/`.
#[test]
fn r8_write_shots() {
    if std::env::var("R8_WRITE_SHOTS").is_err() {
        return;
    }
    let py = python_bin().expect("R8_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/r8-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("shots dir");
    for size in [SIZES[0], SIZE_1291] {
        for panel in [Panel6::Home, Panel6::DashboardStudio] {
            for dark in [false, true] {
                let mut s = shot(panel, size, dark);
                s.app.shell6.rail_collapsed = false;
                s.draw(3);
                let out = s.draw(1);
                let json = std::env::temp_dir().join(format!("r8_{}_{panel:?}_{dark}.json", std::process::id()));
                dump_output(&s.ctx, out, &json, dark);
                let png = out_dir.join(format!("{}_{:?}{}.png", size.3, panel, if dark { "-dark" } else { "" }));
                let r = std::process::Command::new(&py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
                let _ = std::fs::remove_file(&json);
                assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
            }
        }
    }
}

// ---- R9: the rail icons are centred; Viewer mode refuses every edit; dashboard and report edits can be undone

#[test]
fn r9_rail_icons_have_the_same_room_on_the_left_and_the_right() {
    for fold in [true, false] {
        for size in SIZES {
            let mut s = shot(Panel6::Data, size, false);
            s.app.shell6.rail_collapsed = fold;
            s.draw(4);
            let w = if fold || s.app.shell6.rail_narrow { RAIL_COLLAPSED_W } else { RAIL_EXPANDED_W };
            assert!(!s.app.ws.rail_rects.is_empty());
            for (v, r) in &s.app.ws.rail_rects {
                // the 1 px divider is drawn on the rail's right edge
                let (left, right) = (r.left(), w - 1.0 - r.right());
                assert!(left >= 1.0 && right >= 1.0, "{} folded={fold}: {v:?} keeps room on both sides ({left} / {right}): {r:?}", size.3);
                assert!((left - right).abs() <= 1.5, "{} folded={fold}: {v:?} is centred in the {w} px rail ({left} left, {right} right)", size.3);
            }
        }
    }
}

fn dash_of(s: &Shot) -> micro_parquet::dashboard::Dashboard {
    s.app.project.dashboard.clone().expect("the dashboard")
}

#[test]
fn r9_viewer_mode_refuses_every_dashboard_report_measure_and_command_edit() {
    use micro_parquet::dashboard::*;
    let mut s = shot(Panel6::DashboardStudio, SIZES[1], false);
    let base = dash_of(&s);
    assert!(!base.pages[0].items.is_empty());
    s.app.set_shell_mode(AppMode::Viewer);
    // the dashboard: each edit the toolbar, the tile menu, the page list and the drag handles can make
    let edits: Vec<(&str, Box<dyn Fn(&mut Dashboard)>)> = vec![
        ("add a tile", Box::new(|d| d.pages[0].items.push(DashItem { id: "zz".into(), kind: DashItemKind::Text(TextSpec { text: "x".into(), ..Default::default() }), ..Default::default() }))),
        ("move a tile", Box::new(|d| d.pages[0].items[0].rect = Some(DashRect { x: 7.0, y: 9.0, w: 100.0, h: 60.0 }))),
        ("remove a tile", Box::new(|d| { d.pages[0].items.remove(0); })),
        ("reorder tiles", Box::new(|d| d.pages[0].items.swap(0, 1))),
        ("rename a page", Box::new(|d| d.pages[0].title = "Renamed".into())),
        ("add a page", Box::new(|d| d.pages.push(DashPage { id: "px".into(), title: "New".into(), ..Default::default() }))),
        ("delete a page", Box::new(|d| { d.pages.remove(0); })),
        ("add a filter", Box::new(|d| d.pages[0].filters.push(PageFilter { id: "f1".into(), field: "Branch".into(), ..Default::default() }))),
        ("rename the dashboard", Box::new(|d| d.title = "Other".into())),
    ];
    for (what, edit) in &edits {
        let mut after = base.clone();
        edit(&mut after);
        assert_ne!(after, base, "{what}: the test really changes something");
        s.app.project.dashboard = Some(base.clone());
        let kept = s.app.settle_dashboard_edit(base.clone(), after, false);
        assert!(!kept, "{what} is refused in Viewer mode");
        assert_eq!(dash_of(&s), base, "{what}: the dashboard is as it was");
        assert!(s.app.dashboard_ui.notice.contains("Viewer mode is read-only"), "{what}: the refusal says why: {}", s.app.dashboard_ui.notice);
        assert!(!s.app.shell6.undo_stack.can_undo(), "{what}: a refused edit leaves nothing to undo");
    }
    // a template put straight on the project's dashboard counts as an edit too
    let mut direct = base.clone();
    direct.pages.push(DashPage { id: "tpl".into(), title: "Template".into(), ..Default::default() });
    s.app.project.dashboard = Some(direct);
    assert!(!s.app.settle_dashboard_edit(base.clone(), base.clone(), false));
    assert_eq!(dash_of(&s), base, "a template page is taken off again");
    // a viewer's own pick on a chart is not an edit and stays
    let mut picked = base.clone();
    picked.pages[0].state.drill.insert(base.pages[0].items[0].id.clone(), vec!["East".into()]);
    s.app.project.dashboard = Some(base.clone());
    assert!(s.app.settle_dashboard_edit(base.clone(), picked.clone(), false), "a drill-down is allowed");
    assert_eq!(dash_of(&s), picked);
    // the report's title, narrative and page shape
    let pre = s.app.shell6.capture_undo_snapshot();
    let r0 = s.app.shell6.report.clone();
    s.app.shell6.report.title = "Changed".into();
    assert!(!s.app.shell6.settle_report_edit(pre, false));
    assert_eq!(s.app.shell6.report, r0);
    for field in 0..2 {
        let pre = s.app.shell6.capture_undo_snapshot();
        if field == 0 { s.app.shell6.report.add(micro_parquet::report_studio::DesignBlockKind::Text { template: "more".into() }, None); } else { s.app.shell6.report.orientation = micro_parquet::report_studio::Orientation::Landscape; }
        assert!(!s.app.shell6.settle_report_edit(pre, false));
        assert_eq!(s.app.shell6.report, r0);
    }
    // a chart studio chart onto the dashboard, a pivot from the shelves, Ctrl+Z / Ctrl+Y, and every command that changes something
    assert!(s.app.add_extended_chart_to_dashboard(Default::default()).unwrap_err().contains("Viewer mode"));
    s.app.shell6.shelf_rows = vec!["a".into()];
    s.app.shelf_apply_to_pivot();
    assert!(s.app.status_message.contains("Viewer mode"), "{}", s.app.status_message);
    s.app.undo_across_panels();
    assert!(s.app.status_message.contains("Viewer mode"));
    s.app.redo_across_panels();
    assert!(s.app.status_message.contains("Viewer mode"));
    use micro_parquet::commands::CommandId as C;
    for id in [C::ProjectSave, C::ProjectSaveAs, C::Undo, C::Redo, C::Filter, C::Sort, C::Columns, C::CalcColumn, C::Pivot, C::Conditional, C::Normaliser, C::SplitDate, C::CleanBreaks, C::JoinTabs, C::LoadMacro, C::Stack, C::ModelSetup, C::ModelLinks, C::ModelCalendar, C::ModelAsOf, C::ModelMeasures, C::SaveMacro] {
        let why = s.app.command_unavailable(id);
        assert!(why.is_some_and(|w| w.contains("Viewer mode")), "{id:?} is refused in Viewer mode");
    }
    // and back in Author mode the same edit is kept
    s.app.set_shell_mode(AppMode::Author);
    let mut after = base.clone();
    after.pages[0].title = "Renamed".into();
    s.app.project.dashboard = Some(base.clone());
    assert!(s.app.settle_dashboard_edit(base.clone(), after, false));
}

#[test]
fn r9_moving_adding_and_removing_a_tile_and_editing_the_report_can_each_be_undone() {
    use micro_parquet::dashboard::*;
    let mut s = shot(Panel6::DashboardStudio, SIZES[1], false);
    let base = dash_of(&s);
    let steps: Vec<(&str, Box<dyn Fn(&mut Dashboard)>)> = vec![
        ("Add tile", Box::new(|d| d.pages[0].items.push(DashItem { id: "zz".into(), kind: DashItemKind::Text(TextSpec { text: "x".into(), ..Default::default() }), ..Default::default() }))),
        ("Move tile", Box::new(|d| d.pages[0].items[0].rect = Some(DashRect { x: 7.0, y: 9.0, w: 100.0, h: 60.0 }))),
        ("Remove tile", Box::new(|d| { d.pages[0].items.remove(0); })),
    ];
    for (label, edit) in &steps {
        s.app.project.dashboard = Some(base.clone());
        let mut after = base.clone();
        edit(&mut after);
        assert!(s.app.settle_dashboard_edit(base.clone(), after.clone(), false));
        assert_eq!(dash_of(&s), after);
        assert_eq!(s.app.shell6.undo_stack.next_undo_label(), Some(*label));
        s.app.undo_across_panels();
        assert_eq!(dash_of(&s), base, "{label}: undone");
        s.app.redo_across_panels();
        assert_eq!(dash_of(&s), after, "{label}: redone");
        s.app.undo_across_panels();
        assert_eq!(dash_of(&s), base);
    }
    // one drag is one step: the pointer stays down while the tile is dragged over many frames
    s.app.project.dashboard = Some(base.clone());
    let mut cur = base.clone();
    for k in 1..=5 {
        let mut next = cur.clone();
        next.pages[0].items[0].rect = Some(DashRect { x: 10.0 * k as f64, y: 5.0, w: 100.0, h: 60.0 });
        assert!(s.app.settle_dashboard_edit(cur.clone(), next.clone(), true));
        cur = next;
    }
    s.app.undo_across_panels();
    assert_eq!(dash_of(&s), base, "a whole drag is undone in one step");
    assert!(!s.app.shell6.undo_stack.can_undo() || s.app.shell6.undo_stack.next_undo_label() != Some("Move tile"));
    // the report: the title, typed over several frames, is one step
    let r0 = s.app.shell6.report.clone();
    for word in ["Q", "Q3", "Q3 pack"] {
        let pre = s.app.shell6.capture_undo_snapshot();
        s.app.shell6.report.title = word.into();
        assert!(s.app.shell6.settle_report_edit(pre, true));
    }
    assert_eq!(s.app.shell6.report.title, "Q3 pack");
    s.app.undo_across_panels();
    assert_eq!(s.app.shell6.report, r0, "the typed title is undone in one step");
    s.app.redo_across_panels();
    assert_eq!(s.app.shell6.report.title, "Q3 pack");
}

fn text_centres(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
    match shape {
        egui::Shape::Text(t) => out.push(t.galley.rect.translate(t.pos.to_vec2())),
        egui::Shape::Vec(v) => v.iter().for_each(|s| text_centres(s, out)),
        _ => {}
    }
}

#[test]
fn r9_each_folded_rail_icon_is_drawn_at_the_centre_of_its_square() {
    for size in SIZES {
        let mut s = shot(Panel6::Data, size, false);
        s.app.shell6.rail_collapsed = true;
        let out = s.draw(4);
        let mut texts = Vec::new();
        for cs in &out.shapes {
            text_centres(&cs.shape, &mut texts);
        }
        assert!(!s.app.ws.rail_rects.is_empty());
        for (v, r) in &s.app.ws.rail_rects {
            let inside: Vec<&egui::Rect> = texts.iter().filter(|t| r.contains(t.center())).collect();
            assert_eq!(inside.len(), 1, "{}: {v:?} has one icon in its square: {r:?}", size.3);
            let (dx, dy) = (inside[0].center().x - r.center().x, inside[0].center().y - r.center().y);
            assert!(dx.abs() <= 1.0, "{}: the {v:?} icon is centred sideways in its square (off by {dx})", size.3);
            assert!(dy.abs() <= 3.0, "{}: the {v:?} icon is centred up and down (off by {dy})", size.3);
        }
    }
}
