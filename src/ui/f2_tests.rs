//! v6 F2: every edit goes through the one change path, which feeds Undo/Redo and writes the step log saved in the project.

use crate::ui::prelude::*;
use crate::ui::tests::{open_tab, parquet_source, settle, test_app};
use micro_parquet::shell6::Panel6;
use polars::prelude::{DataFrame, NamedFrom, Series};

fn app_with_tab(name: &str) -> MicroParquetApp {
    let mut app = test_app(name);
    let df = DataFrame::new(vec![
        Series::new("Branch".into(), &["DHK", "CTG", "SYL"]).into(),
        Series::new("Balance".into(), &[10.0f64, 20.0, 30.0]).into(),
    ])
    .expect("frame");
    let src = parquet_source(&app.paths.root_dir.clone(), "loans", df);
    open_tab(&mut app, src, vec![]);
    app
}

fn changes(app: &MicroParquetApp) -> Vec<(String, String)> {
    app.project.step_log.iter().map(|l| (l.page.clone(), l.change.clone())).collect()
}

fn wait_saved(app: &mut MicroParquetApp) {
    let start = std::time::Instant::now();
    while app.project.saving {
        assert!(start.elapsed() < std::time::Duration::from_secs(60), "the project was not saved: {}", app.status_message);
        settle(app);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn f2_a_data_step_its_undo_and_redo_each_write_one_log_line() {
    let mut app = app_with_tab("f2_data");
    let step = TransformStep::RenameColumn { old_name: "Branch".into(), new_name: "Branch name".into() };
    let label = format!("Add step: {}", step.short_label());
    app.push_step_to_active_tab(step, false);
    settle(&mut app);
    app.undo_steps();
    app.redo_steps();
    settle(&mut app);
    let want = |c: &str| ("Data".to_string(), format!("{c} (table 'Loans')"));
    let log = changes(&app);
    assert_eq!(log[0], want(&label));
    assert_eq!(log[1], ("Data".to_string(), format!("Undo: {label} (table 'Loans')")));
    assert_eq!(log[2], ("Data".to_string(), format!("Redo: {label} (table 'Loans')")));
    assert_eq!(log.len(), 3, "{log:?}");
    assert_eq!(app.tabs[app.active_tab].steps.len(), 1, "the redo put the step back");
    let line = &app.project.step_log[0];
    assert!(!line.who.is_empty() && line.at.len() == 19, "{line:?}");
}

#[test]
fn f2_a_change_that_changes_nothing_is_not_logged_or_undoable() {
    let mut app = app_with_tab("f2_nothing");
    let ctrl = app.tabs[app.active_tab].control_col.clone();
    assert!(!app.set_control_column(ctrl), "the same control column is no change");
    assert!(app.project.step_log.is_empty());
    assert!(!app.tabs[app.active_tab].history.can_undo());
}

#[test]
fn f2_screen_code_changes_are_applied_and_logged_in_the_same_frame() {
    let app = app_with_tab("f2_shelves");
    let (ctx, input) = crate::ui::render_tests::screen(1.25, 1536.0, 864.0);
    let mut rig = crate::ui::render_tests_p4::Rig { app, ctx, input, what: "f2".into() };
    rig.draw(2);
    let app = &mut rig.app;
    app.activate_panel6(Panel6::Visuals);
    app.shell6.propose_edit(Panel6::Visuals, "Add Balance to Values");
    app.shell6.shelf_vals.push("Balance".into());
    assert!(app.project.step_log.is_empty(), "not applied before the end of the frame");
    rig.draw(1);
    let app = &mut rig.app;
    assert!(app.shell6.proposed.is_empty());
    assert_eq!(changes(app), vec![("Visuals".to_string(), "Add Balance to Values".to_string())]);
    app.undo_across_panels();
    assert!(app.shell6.shelf_vals.is_empty(), "undo takes the field back");
    assert_eq!(changes(app)[1], ("Visuals".to_string(), "Undo: Add Balance to Values".to_string()));
}

#[test]
fn f2_measures_and_dashboard_changes_name_their_page() {
    let mut app = app_with_tab("f2_pages");
    let before = app.measures_state();
    app.apply_measures_change("Save measure [Total]".into(), before);
    let dash = micro_parquet::dashboard::Dashboard::default();
    app.apply_dashboard_change("Add tile", &dash);
    let log = changes(&app);
    assert_eq!(log[0], ("Measures".to_string(), "Save measure [Total]".to_string()));
    assert_eq!(log[1], ("Dashboard studio".to_string(), "Add tile".to_string()));
    assert_eq!(app.shell6.undo_stack.next_undo_label(), Some("Add tile"));
}

#[test]
fn f2_the_log_is_saved_in_the_project_and_comes_back_when_it_opens() {
    let mut app = app_with_tab("f2_save");
    app.push_step_to_active_tab(TransformStep::RenameColumn { old_name: "Branch".into(), new_name: "Where".into() }, false);
    settle(&mut app);
    let pfile = app.paths.root_dir.join("Log.mpproj");
    app.project.test_pick = Some(pfile.clone());
    app.project_save_as(None);
    wait_saved(&mut app);
    let saved = micro_parquet::project::load_project(&pfile).expect("the project reads");
    assert_eq!(saved.step_log, app.project.step_log, "the file holds the log");
    assert_eq!(saved.step_log.len(), 1);
    app.project_open_path(pfile);
    let draft = app.project.sources.take().expect("the Sources dialog");
    app.project_start_opening(draft);
    assert_eq!(app.project.step_log, saved.step_log, "the log is the one in the file");
    assert!(!app.shell6.undo_stack.can_undo(), "undo starts empty in an opened project");
}
