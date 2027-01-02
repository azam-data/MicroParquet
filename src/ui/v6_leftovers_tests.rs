//! The seven points the owner added to the third release (2 Jan 2027, docs/v6-prerelease-check-decisions.md), on the screen.
//! `LO_WRITE_SHOTS=1` writes pictures to `target/v6-leftovers-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests_p4::Rig;
use crate::ui::render_tests_p8::pump_until;
use crate::ui::tests::settle;
use crate::ui::v6::slides::words::SEND;
use crate::ui::v6::{recovery, refresh};
use micro_parquet::commands::CommandId;
use micro_parquet::measures::MeasureKind;
use micro_parquet::shell6::{AppMode, Panel6};
use micro_parquet::slides::What;
use std::path::PathBuf;

fn keep(n: f64) -> TransformStep {
    TransformStep::FormulaColumn { new_col: "Twice".into(), formula: format!("Balance * {n}") }
}

fn idle(r: &mut Rig) {
    r.draw(2);
    pump_until(r, "the jobs", &|r| !r.app.jobs.any_busy());
    r.draw(2);
}

fn run(r: &mut Rig, id: CommandId) {
    let ctx = r.ctx.clone();
    r.app.run_command(&ctx, id);
    idle(r);
}

fn rig(name: &str) -> Rig {
    let mut r = crate::ui::v6_rs_tests::rig(name, false);
    r.input.time = Some(1.0);
    r.app.project.active = true;
    r.app.project.name = "Month end".into();
    r
}

fn add(r: &mut Rig, title: &str, source: TabSource) -> u64 {
    let id = r.app.create_tab_from_source_with(title.into(), source, vec![], HashMap::new(), None);
    settle(&mut r.app);
    idle(r);
    id
}

/// The first `Twice` of tab `id` as it is on the screen.
fn twice(r: &Rig, id: u64) -> f64 {
    let t = r.app.tabs.iter().find(|t| t.id == id).expect("open");
    t.cached_slice.column("Twice").expect("the column").f64().expect("numbers").get(0).expect("a value")
}

fn shot(r: &mut Rig, name: &str) {
    if std::env::var_os("LO_WRITE_SHOTS").is_none() {
        return;
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-leftovers-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&dir).expect("folder");
    for dark in [false, true] {
        r.app.dark_mode = dark;
        theme::apply_ui_theme(&r.ctx, dark, 1.0);
        for _ in 0..8 {
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.1);
            r.draw(1);
        }
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("leftovers_{}_{name}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = dir.join(format!("{name}-{}.png", if dark { "dark" } else { "light" }));
        let py = crate::ui::ds0_harness::python_bin().expect("python3 with numpy and Pillow");
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        let _ = std::fs::remove_file(&json);
    }
    r.app.dark_mode = false;
    theme::apply_ui_theme(&r.ctx, false, 1.0);
}

/// "Twice" on the deposits, the table under itself (Append), and a tool's result on that: a chain of two.
fn chain(name: &str) -> (Rig, u64, u64) {
    let mut r = rig(name);
    r.app.push_step_to_active_tab(keep(2.0), false);
    settle(&mut r.app);
    let (s, steps) = (r.app.tabs[0].source.clone(), r.app.tabs[0].steps.clone());
    let both = TabSource::JoinedTabs { left_source: Box::new(s.clone()), left_steps: steps.clone(), right_source: Box::new(s), right_steps: steps, join_kind: SqlJoinKind::Append, join_keys: vec![], right_cols_to_keep: vec![], keep_first_duplicate_right: false };
    let a = add(&mut r, "Both", both.clone());
    let more = TabSource::JoinedTabs { left_source: Box::new(both.clone()), left_steps: vec![], right_source: Box::new(both), right_steps: vec![], join_kind: SqlJoinKind::Append, join_keys: vec![], right_cols_to_keep: vec![], keep_first_duplicate_right: false };
    let b = add(&mut r, "Both twice", more);
    r.input.time = Some(10.0);
    idle(&mut r);
    (r, a, b)
}

fn change_first(r: &mut Rig, n: f64) {
    r.app.active_tab = 0;
    r.app.replace_step_in_active_tab(0, keep(n), "");
    settle(&mut r.app);
    r.input.time = Some(r.input.time.unwrap_or(0.0) + 10.0);
    idle(r);
}

#[test]
fn lo_tables_made_from_other_tables_follow_their_steps_when_refresh_is_pressed() {
    let (mut r, a, b) = chain("lo_chain");
    assert!(r.app.refresh_tip().is_none(), "{:?}", r.app.refresh_tip());
    let (was_a, was_b) = (twice(&r, a), twice(&r, b));
    change_first(&mut r, 3.0);
    assert!(r.app.refresh_tip().is_some_and(|t| t.contains("'Both'")), "{:?}", r.app.refresh_tip());
    assert_eq!((twice(&r, a), twice(&r, b)), (was_a, was_b), "nothing changes before Refresh");

    // on the Data page, for the table that is open: what it is made from comes first
    r.app.activate_panel6(Panel6::Data);
    r.app.active_tab = r.app.tab_position(b).expect("open");
    run(&mut r, CommandId::RefreshData);
    assert_eq!((twice(&r, a), twice(&r, b)), (was_a * 1.5, was_b * 1.5), "{}", r.app.status_message);
    r.input.time = Some(40.0);
    idle(&mut r);
    assert!(r.app.refresh_tip().is_none());

    // Refresh all does it for every table
    change_first(&mut r, 5.0);
    run(&mut r, CommandId::RefreshAll);
    assert_eq!((twice(&r, a), twice(&r, b)), (was_a * 2.5, was_b * 2.5), "{}", r.app.status_message);
    assert!(r.app.shell6.refresh.not_done.is_empty(), "{:?}", r.app.shell6.refresh.not_done);

    // a table whose steps can't run is not taken over in part: the others keep what they had, and the window says why
    r.app.active_tab = 0;
    r.app.replace_step_in_active_tab(0, TransformStep::FormulaColumn { new_col: "Twice".into(), formula: "Gone * 2".into() }, "");
    settle(&mut r.app);
    assert!(!r.app.tabs[0].issues.is_empty());
    run(&mut r, CommandId::RefreshAll);
    let not = r.app.shell6.refresh.not_done.join(" ");
    assert!(not.contains("'Both'") && not.contains("step 1"), "{not}");
    assert_eq!(twice(&r, a), was_a * 2.5);
}

#[test]
fn lo_a_pivot_on_an_appended_table_and_a_project_saved_before_refresh_lose_nothing() {
    let (mut r, a, b) = chain("lo_pivot");
    r.app.activate_panel6(Panel6::Pivots);
    r.app.active_tab = r.app.tab_position(a).expect("open");
    assert!(r.app.new_pivot(), "{}", r.app.status_message);
    settle(&mut r.app);
    use crate::ui::{pivot_builder::Area, v6::pivots_inspector::InspectorAct};
    r.app.apply_inspector_act(InspectorAct::Add(Area::Values, "Twice".into()));
    settle(&mut r.app);
    idle(&mut r);
    let p = r.app.tabs[r.app.active_tab].id;
    let total = |r: &Rig| {
        let d = &r.app.tabs.iter().find(|t| t.id == p).expect("the pivot").cached_slice;
        d.get_columns().last().and_then(|c| c.f64().ok()?.get(0)).expect("a total")
    };
    let was = total(&r);
    change_first(&mut r, 4.0);
    // saved now: the tables go in by what they were made from, and none is left out
    let file = r.app.paths.root_dir.join(format!("behind.{}", micro_parquet::edition::PROJECT_EXT));
    r.app.project_write_with(file.clone(), None, None);
    idle(&mut r);
    assert!(r.app.project.save.is_none(), "a tab was left out: {:?}", r.app.project.save.as_ref().map(|s| s.excluded.clone()));
    let saved = micro_parquet::project::load_project(&file).expect("the project");
    assert_eq!(saved.tabs.len(), 4);

    r.app.activate_panel6(Panel6::DashboardStudio);
    run(&mut r, CommandId::RefreshData);
    assert!((total(&r) - was * 2.0).abs() < 1e-6 * was.abs(), "{} against {was}: {}", total(&r), r.app.status_message);
    assert_eq!(r.app.status_message.contains("2 tables and 1 pivot brought up to date"), true, "{}", r.app.status_message);
    let _ = b;
}

#[test]
fn lo_the_selected_kpi_card_goes_to_slides() {
    let mut r = rig("lo_kpi");
    r.app.activate_panel6(Panel6::Kpis);
    r.draw(3);
    press_send(&mut r);
    assert_eq!(r.app.status_message, crate::ui::v6::slides::words::NO_CARDS);
    for c in ["Balance", "Rate_Pct"] {
        r.app.active_tab = 0;
        r.app.open_quick_kpi();
        let mut d = r.app.shell6.kpis_page.quick.take().expect("the card's dialog");
        r.app.quick_pick_column(&mut d, Some(c.to_string()));
        r.app.quick_add(&d).expect("the card");
    }
    idle(&mut r);
    shot(&mut r, "kpis");
    let titles = |r: &Rig| -> Vec<String> {
        let items = r.app.shell6.slides.decks.iter().flat_map(|d| &d.slides).flat_map(|s| s.items.iter().flatten());
        items.filter_map(|i| match &i.what { What::Item(micro_parquet::dashboard::DashItemKind::Kpi(k)) => Some(k.title.clone()), _ => None }).collect()
    };
    let id = r.app.project.dashboard.as_ref().expect("cards").pages[0].items[1].id.clone();
    r.app.shell6.kpis_page.selected = Some(id);
    press_send(&mut r);
    assert_eq!(titles(&r), ["Rate_Pct (weighted by Balance)"], "{}", r.app.status_message);
    idle(&mut r);
    r.app.activate_panel6(Panel6::Slides);
    idle(&mut r);
    shot(&mut r, "kpi-slides");
    run(&mut r, CommandId::Undo);
    assert!(titles(&r).is_empty(), "one step back: {}", r.app.status_message);
    r.app.shell6.mode = AppMode::Viewer;
    r.app.activate_panel6(Panel6::Kpis);
    r.app.shell6.kpis_page.rects.clear();
    idle(&mut r);
    assert!(!r.app.shell6.kpis_page.rects.iter().any(|(n, _)| n == SEND), "not in Viewer mode");
}

#[test]
fn lo_a_weighted_rate_is_not_called_a_stock() {
    use crate::ui::v6::measures::words as w;
    let mut r = rig("lo_rate");
    r.app.activate_panel6(Panel6::Measures);
    idle(&mut r);
    let texts = |r: &mut Rig, f: &str| {
        r.app.shell6.formula_input = f.into();
        r.draw(3);
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        crate::ui::layout_tests::collect_painted(&out.shapes).texts.into_iter().map(|t| t.0).collect::<Vec<_>>().join("|")
    };
    let rate = texts(&mut r, "WAVG(Rate_Pct, Balance)");
    assert!(rate.contains(w::RATE_LAST) && rate.contains(w::RATE_ALL) && !rate.contains(w::ACROSS) && !rate.contains(MeasureKind::Flow.label()), "{rate}");
    shot(&mut r, "measure-rate");
    let sum = texts(&mut r, "SUM(Balance)");
    assert!(!sum.contains(w::RATE_LAST) && !sum.contains(w::RATE_ALL) && sum.contains(MeasureKind::Flow.label()), "{sum}");
}

fn press_send(r: &mut Rig) {
    r.draw(2);
    let at = r.app.shell6.kpis_page.rects.iter().rev().find(|(n, _)| n == SEND).expect("the button").1.center();
    r.step(vec![egui::Event::PointerMoved(at)]);
    r.click_later(at);
    r.draw(2);
}

#[test]
fn lo_a_table_from_the_web_is_fetched_in_a_project_that_has_its_data_inside() {
    use crate::ui::v6_web_import_tests::Page;
    use micro_parquet::web_import::{page, saved};
    let mut r = rig("lo_web");
    let ctx = micro_parquet::jobs::JobCtx::inert();
    let found = page::look("https://www.example.com/rates", page::How::Plain, &Page("133.27"), &Page(""), &ctx).expect("the page");
    let g = &found.tables[1];
    let ready = page::ready(g, 1, false, None).expect("the table");
    let s = saved::Saved { format: 1, url: found.url.clone(), how: found.how, table: g.name.clone(), place: 1, heads: 1, groups: false, style: ready.style, columns: ready.columns.clone(), keep: saved::Keep::Newest, keys: Vec::new(), updated: chrono::Local::now().naive_local() };
    let file = r.app.paths.root_dir.join("Rates.parquet");
    saved::create(&file, &s, ready.frame, &ctx).expect("kept");
    r.app.open_data_file(file.clone(), false);
    idle(&mut r);
    let password = crate::ui::v6::viewer_file_page::PasswordBox("long enough 1".into());
    let whole = r.app.paths.root_dir.join(format!("whole.{}", micro_parquet::project_data::ending()));
    r.app.project_write_with(whole.clone(), None, Some(crate::ui::project::DataSave { password: password.clone(), copy: true }));
    idle(&mut r);
    assert!(whole.is_file(), "{}", r.app.status_message);

    // opened elsewhere: the original table is not there
    std::fs::remove_file(saved::recipe_path(&file)).expect("deleted");
    std::fs::remove_file(&file).expect("deleted");
    let open = |r: &mut Rig| {
        r.app.project_open_path(whole.clone());
        r.draw(2);
        r.app.shell6.viewer_ask.as_mut().expect("the password window").password = password.clone();
        let (temp, path) = (r.app.paths.temp_dir.clone(), whole.clone());
        let o = micro_parquet::project_data::open(&path, "long enough 1", &temp, &micro_parquet::jobs::JobCtx::inert()).expect("opens");
        r.app.apply_project_data_opened(o);
        idle(r);
    };
    let rows = |r: &Rig| r.app.tabs.iter().find(|t| t.title.starts_with("Rates")).map(|t| t.total_rows);
    open(&mut r);
    assert_eq!((rows(&r), r.app.project_unsaved()), (Some(2), false), "{}", r.app.status_message);
    r.app.shell6.web.made = Some(|| (Box::new(Page("126.5")), Box::new(Page(""))));
    run(&mut r, CommandId::RefreshAll);
    assert_eq!(rows(&r), Some(3), "{}", r.app.status_message);
    assert!(r.app.status_message.contains(refresh::words::SAVE_TO_KEEP.trim()), "{}", r.app.status_message);
    assert!(r.app.project_unsaved(), "new data inside is a change to save");
    run(&mut r, CommandId::ProjectSave);
    assert!(!r.app.project_unsaved(), "{}", r.app.status_message);
    open(&mut r);
    assert_eq!(rows(&r), Some(3), "the new rows are in the file");
}

fn copied(r: &mut Rig) {
    let ctx = r.ctx.clone();
    r.app.recovery_write(&ctx);
    pump_until(r, "the recovery copy", &|r| r.app.shell6.recovery.copied.is_some());
}

/// The app again after a crash: the same folder, and the lock of the run before is free.
fn after_crash(old: Rig, name: &str) -> Rig {
    let paths = old.app.paths.clone();
    drop(old);
    let mut r = crate::ui::v6_viewer_tests::reader(name, false);
    r.app.paths = paths;
    r.app.shell6.recovery = Default::default();
    r.draw(3);
    r
}

#[test]
fn lo_unsaved_work_comes_back_after_a_crash_and_not_after_a_save_or_a_clean_close() {
    let mut r = rig("lo_recover");
    let file = r.app.paths.root_dir.join(format!("Month end.{}", micro_parquet::edition::PROJECT_EXT));
    r.app.project_write_with(file.clone(), None, None);
    idle(&mut r);
    let on_disk = std::fs::read(&file).expect("saved");
    r.app.push_step_to_active_tab(keep(2.0), false);
    settle(&mut r.app);
    r.input.time = Some(5.0);
    idle(&mut r);
    assert!(r.app.project.dirty);
    copied(&mut r);

    let mut r = after_crash(r, "lo_recover_2");
    assert_eq!(r.app.shell6.recovery.left.len(), 1);
    assert_eq!(r.app.shell6.recovery.left[0].about.name, "Month end");
    crate::ui::render_tests::assert_dialog_fits(&r.ctx, recovery::words::TITLE, "one copy");
    shot(&mut r, "recovery");
    let at = r.app.shell6.recovery.rects.iter().find(|(n, _)| n == "Open").expect("the button").1.center();
    r.step(vec![egui::Event::PointerMoved(at)]);
    r.click_later(at);
    idle(&mut r);
    assert_eq!(r.app.tabs.len(), 1, "{}", r.app.status_message);
    assert_eq!(r.app.tabs[0].steps.len(), 1, "the step that was not saved");
    assert!(r.app.project.path.is_none() && r.app.project_unsaved() && r.app.project.name == "Month end");
    assert!(!r.app.settings.recent_projects.iter().any(|p| p.to_string().contains("work.")), "not among the recent projects");
    assert_eq!(std::fs::read(&file).expect("there"), on_disk, "the person's own file is not touched");

    // it crashes again before the next copy: still there
    let mut r = after_crash(r, "lo_recover_3");
    assert_eq!(r.app.shell6.recovery.left.len(), 1);
    r.app.recovery_open();
    idle(&mut r);
    copied(&mut r);
    r.draw(2);
    // saved: the copy goes
    r.app.project_write_with(file.clone(), None, None);
    r.input.time = Some(30.0);
    idle(&mut r);
    assert!(!r.app.project.dirty);
    let copies = |r: &Rig| std::fs::read_dir(r.app.paths.root_dir.join("recovery")).map(|d| d.count()).unwrap_or(0);
    assert_eq!(copies(&r), 0);

    // "Don't save" and the app closes: nothing is offered next time
    r.app.push_step_to_active_tab(keep(3.0), false);
    settle(&mut r.app);
    r.input.time = Some(60.0);
    idle(&mut r);
    copied(&mut r);
    assert_eq!(copies(&r), 1);
    r.app.project.close_confirmed = true;
    r.app.recovery_close();
    assert_eq!(copies(&r), 0);
}
