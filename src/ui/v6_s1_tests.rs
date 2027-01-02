//! v6 S1: the new shell. The top bar (project, Saved / Unsaved, Projects, Save, Undo / Redo, search, Author / Viewer, theme,
//! settings), the rail's nine pages, the status bar's units menu, and tab rename / close and settings through the change path.

use crate::ui::ds0_harness::{build_12_tile_dashboard, canonical_frame};
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::tests::{open_tab, parquet_source, settle, test_app};
use crate::ui::v6::top_bar::SaveState;
use micro_parquet::commands::CommandId;
use micro_parquet::shell6::{AppMode, Panel6, RailGroup};

/// (pixels per point, logical width, logical height): the owner's laptop and a small window.
const SIZES: [(f32, f32, f32); 2] = [(1.25, 1536.0 / 1.25, 864.0 / 1.25), (1.0, 800.0, 560.0)];

struct Rig {
    app: MicroParquetApp,
    ctx: egui::Context,
    input: egui::RawInput,
}

impl Rig {
    fn new(name: &str, size: (f32, f32, f32), dashboard: bool) -> Self {
        let mut app = test_app(name);
        let src = parquet_source(&app.paths.root_dir.clone(), "loans", canonical_frame());
        open_tab(&mut app, src.clone(), vec![]);
        if dashboard {
            build_12_tile_dashboard(&mut app, &src);
        }
        let (ctx, input) = screen(size.0, size.1, size.2);
        theme::apply_ui_theme(&ctx, false, 1.0);
        let mut r = Rig { app, ctx, input };
        r.draw(2);
        r
    }

    fn draw(&mut self, n: usize) {
        for _ in 0..n {
            settle(&mut self.app);
            let _ = self.ctx.run_ui(self.input.clone(), |c| self.app.frame_ui(c));
        }
        settle(&mut self.app);
    }

    fn bar(&self, name: &str) -> Option<egui::Rect> {
        self.app.ws.bar_rects.iter().find(|(n, _)| n == name).map(|(_, r)| *r)
    }

    fn log(&self) -> Vec<(String, String)> {
        self.app.project.step_log.iter().map(|l| (l.page.clone(), l.change.clone())).collect()
    }
}

#[test]
fn s1_the_rail_has_ten_pages_in_three_groups_and_viewer_keeps_dashboard_kpis_report_and_slides() {
    let labels: Vec<&str> = Panel6::ALL.iter().map(|p| p.label()).collect();
    assert_eq!(labels, ["Home", "Data", "Model", "Measures", "Pivots", "Visuals", "KPIs", "Dashboard", "Report", "Slides"]);
    let analyse: Vec<Panel6> = Panel6::ALL.into_iter().filter(|p| p.group() == RailGroup::Analyse).collect();
    assert_eq!(analyse, [Panel6::Pivots, Panel6::Visuals, Panel6::Kpis]);
    let viewer: Vec<Panel6> = Panel6::ALL.into_iter().filter(|p| p.visible_in(AppMode::Viewer)).collect();
    assert_eq!(viewer, [Panel6::Kpis, Panel6::DashboardStudio, Panel6::ReportStudio, Panel6::Slides]);
}

#[test]
fn s1_the_top_bar_holds_the_project_items_without_overlap_at_both_sizes() {
    for size in SIZES {
        let mut rig = Rig::new(&format!("s1_bar_{}", size.1), size, false);
        for panel in Panel6::ALL {
            rig.app.activate_panel6(panel);
            rig.draw(3);
            let what = format!("{panel:?} at {}", size.1);
            // (a narrow window drops the app's name beside the logo, the prototype's last item to give way)
            let wide = rig.ctx.content_rect().width() > 1000.0;
            let names: Vec<&str> = ["Mark", "Name", "Project", "Saved", "Projects", "Save", "Undo", "Redo", "Refresh", "Refresh all", "Search", "Mode", "Theme", "Settings", "Minimise", "Maximise", "Close"].into_iter().filter(|n| wide || *n != "Name").collect();
            let rects: Vec<(&str, egui::Rect)> = names.iter().map(|n| (*n, rig.bar(n).unwrap_or_else(|| panic!("{what}: the top bar has {n}")))).collect();
            let screen = rig.ctx.content_rect();
            for (i, (na, ra)) in rects.iter().enumerate() {
                assert!(ra.left() >= -0.5 && ra.right() <= screen.right() + 0.5 && ra.bottom() <= theme::SHELL_TOP_BAR_H + 0.5, "{what}: {na} is in the bar: {ra:?}");
                for (nb, rb) in rects.iter().skip(i + 1) {
                    let o = ra.intersect(*rb);
                    assert!(o.width() <= 0.5 || o.height() <= 0.5, "{what}: {na} {ra:?} and {nb} {rb:?} overlap");
                }
            }
            // left to right as the prototype: the dot, Projects, Save, Undo, Redo, then the search beside Author / Viewer
            let x = |n: &str| rects.iter().find(|(m, _)| *m == n).map(|(_, r)| r.left()).unwrap_or_default();
            assert!(x("Saved") < x("Projects") && x("Projects") < x("Save") && x("Save") < x("Undo") && x("Undo") < x("Redo") && x("Redo") < x("Refresh") && x("Refresh") < x("Refresh all") && x("Refresh all") < x("Search") && x("Search") < x("Mode"), "{what}: order");
            assert!(x("Settings") < x("Minimise") && x("Minimise") < x("Maximise") && x("Maximise") < x("Close"), "{what}: the window buttons come after Settings");
            let close = rects.iter().find(|(m, _)| *m == "Close").map(|(_, r)| *r).unwrap_or(egui::Rect::NOTHING);
            assert!((close.right() - screen.right()).abs() < 0.5, "{what}: Close is at the window's right edge: {close:?}");
            // the project's items follow its name (the owner's ask, 19 Dec), not the search
            let after_name = rig.bar("Project").or(rig.bar("Name")).map_or(0.0, |r| r.right());
            assert!(x("Saved") - after_name <= theme::SHELL_GAP + 1.0, "{what}: the dot sits right after the project name ({after_name} -> {})", x("Saved"));
        }
    }
}

#[test]
fn s1_viewer_mode_hides_projects_save_and_undo() {
    let mut rig = Rig::new("s1_viewer", SIZES[0], true);
    rig.app.set_shell_mode(AppMode::Viewer);
    rig.draw(3);
    for n in ["Projects", "Save", "Undo", "Redo"] {
        assert!(rig.bar(n).is_none(), "Viewer mode has no {n}");
    }
    assert!(rig.bar("Mode").is_some() && rig.bar("Search").is_some());
    assert!(!rig.app.can_undo_or_redo(false), "nothing to undo in Viewer mode");
}

#[test]
fn s1_the_dot_says_not_saved_saved_or_unsaved() {
    let mut app = test_app("s1_dot");
    assert_eq!(app.save_state(), None, "nothing open");
    let src = parquet_source(&app.paths.root_dir.clone(), "loans", canonical_frame());
    open_tab(&mut app, src, vec![]);
    assert_eq!(app.save_state(), Some(SaveState::NotSaved));
    app.project.active = true;
    assert_eq!(app.save_state(), Some(SaveState::Saved));
    app.project.dirty = true;
    assert_eq!(app.save_state(), Some(SaveState::Unsaved));
    assert_eq!(SaveState::Unsaved.label(), "Unsaved");
}

#[test]
fn s1_the_top_bar_undo_follows_the_page() {
    let mut rig = Rig::new("s1_undo", SIZES[0], false);
    let app = &mut rig.app;
    app.activate_panel6(Panel6::Data);
    assert!(!app.can_undo_or_redo(false));
    app.push_step_to_active_tab(TransformStep::RenameColumn { old_name: canonical_frame().get_column_names()[0].to_string(), new_name: "First".into() }, false);
    settle(app);
    assert!(app.can_undo_or_redo(false), "the step can be undone on Data");
    app.activate_panel6(Panel6::Visuals);
    assert!(!app.can_undo_or_redo(false), "Visuals has its own undo, which is empty");
    app.activate_panel6(Panel6::Data);
    app.undo_or_redo(false);
    settle(app);
    assert!(app.tabs[app.active_tab].steps.is_empty(), "the step is undone");
    assert!(app.can_undo_or_redo(true), "and can be redone");
}

#[test]
fn s1_the_units_menu_is_in_the_status_bar_and_a_unit_change_is_logged() {
    let mut rig = Rig::new("s1_units", SIZES[0], false);
    rig.draw(2);
    let rep = crate::ui::status::status_report(&rig.ctx).expect("status bar drawn");
    assert!(rep.units.width() > 0.0 && rep.bar.contains_rect(rep.units), "the units menu is in the bar: {:?} {:?}", rep.units, rep.bar);
    let apart = |a: egui::Rect, b: egui::Rect| !a.is_positive() || !b.is_positive() || !a.intersects(b) || a.intersect(b).area() < 1.0;
    assert!(apart(rep.units, rep.zoom) && apart(rep.units, rep.messages), "it does not cover the zoom or Messages: {:?} {:?} {:?}", rep.units, rep.zoom, rep.messages);
    let app = &mut rig.app;
    app.set_units(NumberDisplayFormat::BdtLakh);
    app.set_units(NumberDisplayFormat::BdtLakh);
    let ctx = rig.ctx.clone();
    app.run_command(&ctx, CommandId::ScaleCrore);
    app.run_command(&ctx, CommandId::DecimalsUp);
    let log: Vec<String> = rig.log().into_iter().map(|(_, c)| c).collect();
    assert_eq!(log, ["Set units to Lakh", "Set units to Crore", "Set decimal places to 3"], "the same unit twice is one line");
    assert_eq!(crate::ui::status::units_button_text(NumberDisplayFormat::BdtCrore), "Units: Crore \u{25be}".to_string());
}

#[test]
fn s1_each_changed_setting_is_one_log_line_and_an_open_dialog_alone_writes_none() {
    let mut rig = Rig::new("s1_settings", SIZES[0], false);
    let a = rig.app.logged_settings();
    let mut b = a.clone();
    b.summary_row = !a.summary_row;
    let lines = a.lines(&b);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].ends_with("the summary row"), "{lines:?}");
    assert!(a.lines(&a).is_empty());
    rig.app.ws.settings_open = true;
    rig.draw(3);
    assert!(rig.log().is_empty(), "opening the dialog changes nothing: {:?}", rig.log());
    rig.app.show_summary_row = !rig.app.show_summary_row;
    rig.draw(1);
    assert!(rig.log().is_empty(), "a change made outside the dialog's frame is not the dialog's");
}

/// The settings file of a version that still had the Classic layout: its toolbar list is passed over, the rest is read.
#[test]
fn settings_of_a_version_with_the_classic_toolbar_still_load() {
    let root = crate::ui::tests::temp_root("s1_old_settings");
    std::fs::write(micro_parquet::settings::settings_path(&root), r#"{"toolbar_hidden":["Chart"],"pdf_title":"Pack"}"#).expect("settings.json");
    let (s, note) = micro_parquet::settings::Settings::load(&root);
    assert_eq!((s.pdf_title.as_str(), note), ("Pack", None));
}

#[test]
fn s1_rename_is_undone_with_the_tab_and_close_is_logged() {
    let mut rig = Rig::new("s1_tabs", SIZES[0], false);
    let app = &mut rig.app;
    let id = app.tabs[0].id;
    let old = app.tabs[0].title.clone();
    assert!(!app.rename_tab(id, "  "), "an empty name is no change");
    assert!(!app.rename_tab(id, &old), "the same name is no change");
    assert!(app.rename_tab(id, "Deposits"));
    assert_eq!(app.tabs[0].title, "Deposits");
    app.undo_steps();
    assert_eq!(app.tabs[0].title, old, "Undo takes the old name back");
    app.redo_steps();
    assert_eq!(app.tabs[0].title, "Deposits");
    app.close_tab_by_user(0);
    assert!(app.tabs.is_empty());
    let log: Vec<String> = rig.log().into_iter().map(|(_, c)| c).collect();
    assert_eq!(log[0], format!("Rename tab from '{old}' (table 'Deposits')"));
    assert!(log[1].starts_with("Undo: ") && log[2].starts_with("Redo: "), "{log:?}");
    assert_eq!(log[3], "Close tab 'Deposits'");
    assert_eq!(log.len(), 4);
}

#[test]
fn s1_the_pivots_and_kpis_pages_list_what_the_project_has() {
    let mut rig = Rig::new("s1_pages", SIZES[0], true);
    let pivots = rig.app.pivot_entries();
    assert!(!pivots.is_empty(), "the dashboard rig has a pivot tab");
    let dash = rig.app.project.dashboard.clone().expect("dashboard");
    let kpis = crate::ui::v6::kpis::kpi_entries(&dash);
    assert!(!kpis.is_empty(), "the dashboard rig has KPI cards");

    rig.app.activate_panel6(Panel6::Pivots);
    rig.draw(3);
    let first = format!("Pivot {}", pivots[0].title);
    assert!(rig.app.ws.hint_rects.iter().any(|(n, _)| *n == first), "the pivot is listed: {:?}", rig.app.ws.hint_rects);
    assert!(rig.app.ws.hint_rects.iter().any(|(n, _)| n == crate::ui::v6::pivots::words::NEW_PIVOT));
    assert!(rig.app.tab_is_pivot(rig.app.active_tab), "the page shows a pivot");

    rig.app.activate_panel6(Panel6::Kpis);
    rig.draw(3);
    let card = format!("KPI {}", kpis[0].title);
    assert!(rig.app.ws.hint_rects.iter().any(|(n, _)| *n == card), "the card is listed: {:?}", rig.app.ws.hint_rects);
    rig.app.open_kpi_on_dashboard(Some(&kpis[0]));
    assert_eq!(rig.app.shell6.active_panel, Panel6::DashboardStudio);
    assert_eq!(rig.app.dashboard_ui.selected.as_deref(), Some(kpis[0].item_id.as_str()));
}

#[test]
fn s1_kpis_without_a_project_says_how_to_get_one() {
    let mut rig = Rig::new("s1_kpis_none", SIZES[1], false);
    rig.app.activate_panel6(Panel6::Kpis);
    rig.draw(3);
    assert!(!rig.app.ws.hint_rects.iter().any(|(n, _)| n.starts_with("KPI ")), "no cards without a project");
    assert!(!rig.app.project.active);
}
