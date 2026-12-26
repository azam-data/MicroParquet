//! v6 Q2: pivots are made and built on the Pivots page. "+ New Pivot" (and Group By, Ctrl+K) makes "Pivot N" there instead of
//! opening the old dialog; the chips open the prototype's boxes; a pivot is not a Data page table; a pivot is renamed and
//! deleted from its own tab bar, and a dashboard card keeps finding it after a rename and after the project is saved and reopened.
//! Every test presses the real buttons. `Q2_WRITE_SHOTS=1` writes pictures to `target/v6-q2-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, test_app};
use micro_parquet::commands::CommandId;
use micro_parquet::models::PivotAgg;
use micro_parquet::shell6::Panel6;
use micro_parquet::workspace::View;
use polars::prelude::df;

fn deposits() -> DataFrame {
    let n = 36usize;
    df!(
        "Account_ID" => (0..n).map(|i| format!("AC{:05}", i + 1)).collect::<Vec<_>>(),
        "Region" => (0..n).map(|i| ["Dhaka", "Chattogram", "Rajshahi"][i % 3]).collect::<Vec<_>>(),
        "Segment" => (0..n).map(|i| ["Retail", "Corporate"][i % 2]).collect::<Vec<_>>(),
        "Rate_Pct" => (0..n).map(|i| 6.5 + (i % 7) as f64 * 0.25).collect::<Vec<f64>>(),
        "Balance" => (0..n).map(|i| 1_000_000.0 + i as f64 * 57_375_000.0).collect::<Vec<f64>>()
    )
    .expect("deposits")
}

fn pump(r: &mut Rig, what: &str, done: &dyn Fn(&Rig) -> bool) {
    for _ in 0..800 {
        if done(r) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        r.draw(1);
    }
    panic!("{}: timed out waiting for {what} ({})", r.what, r.app.status_message);
}

/// The deposits table open in a project, the new shell on the Pivots page with no pivot yet.
fn rig(name: &str, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.dark_mode = dark;
    app.shell6.rail_collapsed = true;
    app.num_format = NumberDisplayFormat::BdtMillion;
    let (ctx, input) = screen(1.0, 1536.0, 864.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "deposits", deposits());
    let t = open_tab(&mut app, src, vec![]);
    app.tabs[t].title = "Deposits".into();
    app.project.active = true;
    app.activate_panel6(Panel6::Pivots);
    let mut r = Rig { app, ctx, input, what: name.to_string() };
    r.input.time = Some(1.0);
    r.draw(4);
    r
}

fn rect(r: &Rig, name: &str) -> egui::Rect {
    let rs = &r.app.ws.hint_rects;
    rs.iter().find(|(n, _)| n == name).map(|(_, x)| *x).unwrap_or_else(|| panic!("{}: no '{name}' in {:?}", r.what, rs.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()))
}

fn spec(r: &Rig) -> PivotSpec {
    r.app.active_pivot().expect("a pivot").1
}

/// Presses "+ New Pivot", waits for the (blank) pivot, and puts Segment in Rows and Balance in Values.
fn new_pivot(r: &mut Rig) {
    let n = r.app.pivot_entries().len();
    let b = rect(r, crate::ui::v6::pivots::words::NEW_PIVOT);
    r.click_later(b.center());
    pump(r, "the new pivot", &|r| r.app.pivot_entries().len() == n + 1 && r.app.tab_is_pivot(r.app.active_tab) && r.app.tabs[r.app.active_tab].cached_slice.height() > 0);
    super::v6_u2_tests::fill_pivot(&mut r.app, "Segment", "Balance");
    pump(r, "its numbers", &|r| r.app.tabs[r.app.active_tab].cached_slice.height() > 1);
    r.draw(3);
}

/// Points at a field of the list (its R C F V show on hover), then presses one of them.
fn press_pill(r: &mut Rig, letter: char, field: &str) {
    let row = rect(r, &format!("Field {field}"));
    r.step(vec![egui::Event::PointerMoved(row.center())]);
    r.draw(2);
    let pill = rect(r, &format!("{letter} {field}"));
    r.step(vec![egui::Event::PointerMoved(pill.center())]);
    r.click_later(pill.center());
}

#[test]
fn q2_new_pivot_makes_a_pivot_on_the_page_not_the_old_dialog() {
    let mut r = rig("q2_new", false);
    new_pivot(&mut r);
    assert_eq!(r.app.active_tool, ActiveToolModal::None, "the old pivot dialog does not open");
    assert!(!r.app.pivot_builder.open);
    assert_eq!(r.app.shell6.active_panel, Panel6::Pivots);
    let t = &r.app.tabs[r.app.active_tab];
    assert_eq!(t.title, "Pivot 1", "the prototype's name");
    let s = spec(&r);
    assert_eq!(s.rows, vec!["Segment"], "the field that was added");
    assert_eq!((s.values.len(), s.values[0].field.as_str(), s.values[0].agg), (1, "Balance", PivotAgg::Sum), "a number that is not a rate");
    assert!(r.app.project.step_log.iter().any(|l| l.change.starts_with("New pivot 'Pivot 1' from 'Deposits'")), "{:?}", r.app.project.step_log);
    // the inspector is the place to build it: the field list is drawn
    assert!(r.app.ws.hint_rects.iter().any(|(n, _)| n == "Field Region"), "the side panel lists the fields");
    // a second one from the page (the active tab is now a pivot: its data tab is used)
    new_pivot(&mut r);
    assert_eq!(r.app.tabs[r.app.active_tab].title, "Pivot 2");
    // Group By on the Data ribbon and Ctrl+K run the same command: a pivot on the Pivots page, never the dialog
    r.app.activate_panel6(Panel6::Data);
    r.draw(3);
    r.app.run_command(&r.ctx, CommandId::Pivot);
    pump(&mut r, "the third pivot", &|r| r.app.pivot_entries().len() == 3);
    assert_eq!((r.app.active_tool, r.app.shell6.active_panel), (ActiveToolModal::None, Panel6::Pivots));
}

#[test]
fn q2_a_pivot_is_not_a_data_table_and_its_cross_deletes_it() {
    let mut r = rig("q2_data", false);
    new_pivot(&mut r);
    let id = r.app.tabs[r.app.active_tab].id;
    let data: Vec<u64> = r.app.visible_tab_indexes(View::Data).iter().map(|i| r.app.tabs[*i].id).collect();
    assert!(!data.contains(&id), "the Data page lists only tables: {data:?}");
    // on the Data page the table is shown, not the pivot
    r.app.activate_panel6(Panel6::Data);
    r.draw(4);
    assert!(!r.app.tab_is_pivot(r.app.active_tab), "the Data page shows a table");
    assert!(r.app.shell6.data.source_rects.iter().all(|(i, _)| *i == usize::MAX || !r.app.tab_is_pivot(*i)), "Queries & Sources lists no pivot");
    // back on Pivots: the only pivot has its cross, and it deletes the pivot
    r.app.activate_panel6(Panel6::Pivots);
    r.draw(3);
    let x = rect(&r, "Close Pivot 1");
    r.click_later(x.center());
    assert!(r.app.pivot_entries().is_empty(), "deleted");
    assert_eq!(r.app.tabs.len(), 1, "the table stays");
}

#[test]
fn q2_a_values_chip_opens_value_settings_and_a_choice_changes_the_pivot_with_undo() {
    let mut r = rig("q2_value", false);
    new_pivot(&mut r);
    let chip = r.app.shell6.pivots_page.chips.iter().find(|c| c.area == crate::ui::pivot_builder::Area::Values).expect("a values chip").rect;
    r.click_later(chip.center());
    assert!(matches!(r.app.shell6.pivots_page.popover, Some(crate::ui::v6::pivots_popovers::PivPopover::Value(0))), "{:?}", r.app.shell6.pivots_page.popover);
    let pop = r.app.shell6.pivots_page.popover_rect.expect("drawn");
    assert!((pop.width() - theme::PIV_POP_W).abs() < 1.0, "w-[255px]: {pop:?}");
    // Calculation ▸ Average
    let combo = rect(&r, "Calculation");
    r.click_later(combo.center());
    let avg = rect(&r, &format!("Agg {}", PivotAgg::Average.label()));
    r.click_later(avg.center());
    pump(&mut r, "the average", &|r| r.app.active_pivot().is_some_and(|(_, s)| s.values[0].agg == PivotAgg::Average));
    assert!(r.app.project.step_log.iter().any(|l| l.change.starts_with("Edit step")), "one change path");
    r.app.undo_steps();
    r.draw(2);
    assert_eq!(spec(&r).values[0].agg, PivotAgg::Sum, "undo");
    // Esc closes the box
    r.step(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    r.draw(2);
    assert!(r.app.shell6.pivots_page.popover.is_none());
}

#[test]
fn q2_options_order_and_filters_are_in_the_side_panel() {
    let mut r = rig("q2_options", false);
    new_pivot(&mut r);
    // Options ▸ Subtotals
    let sub = rect(&r, "Option Subtotals");
    r.click_later(sub.center());
    pump(&mut r, "subtotals", &|r| r.app.active_pivot().is_some_and(|(_, s)| s.subtotals));
    // a rate goes to Values weighted by the balance (owner rule), from its V
    press_pill(&mut r, 'V', "Rate_Pct");
    pump(&mut r, "two values", &|r| r.app.active_pivot().is_some_and(|(_, s)| s.values.len() == 2));
    assert_eq!((spec(&r).values[1].agg, spec(&r).values[1].weight_col.as_deref()), (PivotAgg::WeightedAvg, Some("Balance")));
    // a Rows chip opens its order: rows by Sum of Balance, high to low
    let chip = r.app.shell6.pivots_page.chips.iter().find(|c| c.area == crate::ui::pivot_builder::Area::Rows).expect("a rows chip").rect;
    r.click_later(chip.center());
    let label = format!("Order {} (high to low)", spec(&r).values[0].label());
    let by = rect(&r, &label);
    r.click_later(by.center());
    pump(&mut r, "sorted by value", &|r| r.app.active_pivot().is_some_and(|(_, s)| s.sort_by_value.is_some_and(|b| b.value_index == 0 && b.descending)));
    r.app.close_pivot_popover();
    r.draw(2);
    // F on Region: the filter is added and its checklist opens; unticking Dhaka keeps the other two
    press_pill(&mut r, 'F', "Region");
    pump(&mut r, "the filter and its values", &|r| {
        r.app.active_pivot().is_some_and(|(_, s)| s.filters.iter().any(|f| f.field == "Region")) && r.app.pivot_bar.popup.as_ref().is_some_and(|p| matches!(p.values, Some(Ok(_)))) && r.app.ws.hint_rects.iter().any(|(n, _)| n == "Value Dhaka")
    });
    let dhaka = rect(&r, "Value Dhaka");
    r.click_later(dhaka.center());
    pump(&mut r, "Dhaka out", &|r| r.app.active_pivot().is_some_and(|(_, s)| s.filters.iter().any(|f| f.field == "Region" && f.values.len() == 2 && !f.values.contains(&Some("Dhaka".into())))));
}

#[test]
fn q2_a_pivot_is_renamed_on_its_tab_and_its_dashboard_card_still_finds_it_after_reopening() {
    let mut r = rig("q2_rename", false);
    new_pivot(&mut r);
    let id = r.app.tabs[r.app.active_tab].id;
    // Send to Dashboard: the card names the pivot by its project key
    let send = rect(&r, crate::ui::v6::pivots::words::TO_DASHBOARD);
    r.click_later(send.center());
    r.draw(3);
    let key = r.app.project.keys.get(&id).cloned().expect("a key");
    let card_key = |r: &Rig| {
        r.app.project.dashboard.as_ref().and_then(|d| d.pages.iter().flat_map(|p| p.items.iter()).find_map(|i| match &i.kind {
            micro_parquet::dashboard::DashItemKind::Pivot(k) => Some(k.clone()),
            _ => None,
        }))
    };
    assert_eq!(card_key(&r).as_deref(), Some(key.as_str()), "{}", r.app.status_message);
    // double-click the tab, type a name, Enter
    r.app.activate_panel6(Panel6::Pivots);
    r.draw(3);
    let tab = rect(&r, "Pivot Pivot 1");
    r.step(vec![egui::Event::PointerMoved(tab.center())]);
    r.click(tab.center());
    r.click(tab.center());
    assert!(r.app.renaming_tab(id), "a double-click starts the rename");
    r.step(vec![egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }]);
    r.step(vec![egui::Event::Text("Deposit mix".into())]);
    r.step(vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    r.draw(3);
    let t = r.app.tabs.iter().find(|t| t.id == id).expect("the pivot");
    assert_eq!(t.title, "Deposit mix");
    assert!(r.app.project.step_log.iter().any(|l| l.change.contains("Rename tab from 'Pivot 1'")), "{:?}", r.app.project.step_log);
    assert_eq!(card_key(&r).as_deref(), Some(key.as_str()), "the card still names the same tab");
    // the right-click menu has Rename too
    let tab = rect(&r, "Pivot Deposit mix");
    let press = egui::Event::PointerButton { pos: tab.center(), button: egui::PointerButton::Secondary, pressed: true, modifiers: egui::Modifiers::NONE };
    let release = egui::Event::PointerButton { pos: tab.center(), button: egui::PointerButton::Secondary, pressed: false, modifiers: egui::Modifiers::NONE };
    r.step(vec![egui::Event::PointerMoved(tab.center()), press]);
    r.step(vec![release]);
    r.draw(2);
    // save, reopen: the pivot is back on the Pivots page (not in Data) and the card finds it by its key
    r.app.close_pivot_popover();
    let pfile = r.app.paths.root_dir.join("Q2.mpproj");
    r.app.project.test_pick = Some(pfile.clone());
    r.app.project_save_as(None);
    pump(&mut r, "the project is saved", &|r| !r.app.project.saving);
    r.app.project_open_path(pfile);
    let draft = r.app.project.sources.take().expect("the Sources dialog");
    r.app.project_start_opening(draft);
    r.app.active_tool = ActiveToolModal::None;
    pump(&mut r, "the project opens", &|r| r.app.project.opening.is_none() && r.app.tabs.len() == 2 && !r.app.jobs.any_busy());
    let (i, t) = r.app.tabs.iter().enumerate().find(|(_, t)| t.title == "Deposit mix").expect("the renamed pivot reopens");
    assert!(r.app.tab_is_pivot(i) && !r.app.visible_tab_indexes(View::Data).contains(&i), "a pivot, on the Pivots page only");
    let new_key = r.app.project.keys.get(&t.id).cloned().expect("its key");
    assert_eq!(card_key(&r), Some(new_key), "the dashboard card finds the pivot after reopening");
}

/// What only the old tab strip offered: a pivot's tab gives a nickname, a copy, its tool again and Save run.
#[test]
fn q2_a_pivot_tabs_menu_duplicates_saves_and_re_runs_the_pivot() {
    use crate::ui::tabs::words as tw;
    let mut r = rig("q2_menu", false);
    new_pivot(&mut r);
    let pick = |r: &mut Rig, tab: &str, item: &str| {
        r.draw(3);
        let at = rect(r, tab);
        let p = crate::ui::render_tests_p8::right_click(r, at.center());
        for n in [crate::ui::v6::nicknames::words::MENU, tw::DUPLICATE, tw::RERUN, tw::SAVE_RUN] {
            assert!(p.boxes.iter().any(|(t, _)| t == n), "the menu lists '{n}'");
        }
        let b = p.boxes.iter().rev().find(|(t, _)| t == item).map(|(_, b)| *b).expect("the entry");
        crate::ui::render_tests_p8::click_rect(r, b);
    };
    let n = r.app.tabs.len();
    pick(&mut r, "Pivot Pivot 1", tw::DUPLICATE);
    pump(&mut r, "the copy", &|r| r.app.tabs.len() == n + 1 && !r.app.jobs.any_busy());
    assert!(r.app.tab_is_pivot(r.app.active_tab) && r.app.shell6.active_panel == Panel6::Pivots, "the copy is a pivot on the Pivots page");
    let first = r.app.tabs.iter().position(|t| t.title == "Pivot 1").expect("the first pivot");
    r.app.active_tab = first;
    pick(&mut r, "Pivot Pivot 1", tw::SAVE_RUN);
    assert_eq!(r.app.active_tool, ActiveToolModal::SaveRun);
    r.app.active_tool = ActiveToolModal::None;
    // Re-run with changes: the pivot dialog, filled; what it makes opens on the Pivots page
    pick(&mut r, "Pivot Pivot 1", tw::RERUN);
    assert_eq!(r.app.active_tool, ActiveToolModal::PivotBuilder, "{}", r.app.status_message);
    r.draw(6);
    assert_eq!(r.app.pivot_builder.spec.rows, ["Segment"]);
    let create = r.app.pivot_builder.rects.buttons.iter().find(|(n, _)| n == "Create pivot tab").map(|(_, b)| *b).expect("the dialog's button");
    crate::ui::render_tests_p8::click_rect(&mut r, create);
    pump(&mut r, "the new pivot", &|r| r.app.tabs.len() == n + 2 && !r.app.jobs.any_busy());
    r.draw(3);
    assert!(r.app.tab_is_pivot(r.app.active_tab), "the new pivot is in view");
    assert_eq!(r.app.shell6.active_panel, Panel6::Pivots, "on the Pivots page");
}

#[test]
fn q2_viewer_mode_cannot_make_rename_or_delete_a_pivot() {
    let mut r = rig("q2_viewer", false);
    new_pivot(&mut r);
    r.app.shell6.mode = micro_parquet::shell6::AppMode::Viewer;
    r.draw(3);
    assert!(!r.app.ws.hint_rects.iter().any(|(n, _)| n.starts_with("Close ")), "no cross in Viewer mode");
    let tab = rect(&r, "Pivot Pivot 1");
    r.click(tab.center());
    r.click(tab.center());
    assert!(r.app.tab_rename.is_none(), "no rename");
    assert!(!r.app.new_pivot(), "no new pivot");
    assert_eq!(r.app.pivot_entries().len(), 1);
}

#[test]
fn q2_promote_to_chart_makes_a_visual_and_a_double_clicked_cell_shows_its_rows_on_the_data_page() {
    use crate::ui::render_tests_p8::{double_click, value_cell_of_row};
    let mut r = rig("q2_promote", false);
    new_pivot(&mut r);
    let pivot_id = r.app.tabs[r.app.active_tab].id;
    let n = r.app.tabs.len();
    let b = rect(&r, crate::ui::v6::pivots::words::PROMOTE);
    r.click_later(b.center());
    pump(&mut r, "the chart", &|r| r.app.chart_tabs.len() == 1 && r.app.tabs.len() == n + 1 && !r.app.jobs.any_busy());
    assert_eq!(r.app.shell6.active_panel, Panel6::Visuals, "the prototype shows the new visual");
    let chart = r.app.tabs.iter().find(|t| r.app.chart_tabs.contains_key(&t.id)).expect("the chart tab");
    assert_eq!(chart.title, "Pivot 1 Chart");
    let info = &r.app.chart_tabs[&chart.id];
    let m = info.data.spec.measure_list();
    assert_eq!((info.data.spec.category.as_str(), m[0].column.as_deref(), m[0].agg), ("Segment", Some("Balance"), micro_parquet::charts::spec::ChartAgg::Sum), "the pivot's own rows and value");
    // back on the pivot: a double-clicked value cell opens its rows, shown on the Data page
    r.app.activate_panel6(Panel6::Pivots);
    r.app.active_tab = r.app.tab_position(pivot_id).expect("the pivot");
    let p = r.draw(4);
    let cell = value_cell_of_row(&p, "Retail", &r.what);
    double_click(&mut r, cell.center());
    pump(&mut r, "the rows on the Data page", &|r| r.app.tabs.len() == n + 2 && r.app.shell6.active_panel == Panel6::Data && !r.app.jobs.any_busy());
    let t = &r.app.tabs[r.app.active_tab];
    assert_eq!(t.title, "Rows: Segment = Retail", "{}", r.app.status_message);
}

#[test]
fn q2_write_the_pictures() {
    if std::env::var("Q2_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("Q2_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-q2-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        let mut r = rig(if dark { "q2_shot_dark" } else { "q2_shot" }, dark);
        new_pivot(&mut r);
        let chip = r.app.shell6.pivots_page.chips.iter().find(|c| c.area == crate::ui::pivot_builder::Area::Values).expect("chip").rect;
        r.click_later(chip.center());
        r.draw(4);
        crate::ui::tests::settle(&mut r.app);
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("q2_{}_{dark}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("Pivots-value-settings{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}
