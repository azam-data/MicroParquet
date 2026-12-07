//! R6: the new shell. Every one of the seven panels, at the owner's laptop (1536 × 864 at 125%) and at a small window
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
const TOP_BAR_ITEMS: [&str; 7] = ["Mark", "Name", "Project", "Search", "Mode", "Theme", "Settings"];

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
        assert!(r.top() >= -0.5 && r.bottom() <= theme::SHELL_TOP_BAR_H + 0.5, "{what}: {n} is in the 48 px bar: {r:?}");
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
fn r7_the_project_menu_is_the_first_item_of_every_panel_toolbar() {
    for panel in [Panel6::Data, Panel6::Visuals, Panel6::Model] {
        for size in SIZES {
            let mut s = shot(panel, size, false);
            s.draw(4);
            let items = s.app.panel_toolbar_items().expect("the panel has a toolbar");
            assert!(matches!(items[0].0, micro_parquet::workspace::BarItem::Menu(micro_parquet::workspace::MenuKind::Project)), "{}: Project comes first", s.what);
            let bar = s.app.ws.bar_rects.clone();
            assert!(bar.iter().any(|(n, _)| n == "Projects"), "{}: the Projects menu is drawn: {:?}", s.what, bar.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>());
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
