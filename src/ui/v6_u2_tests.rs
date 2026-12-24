//! v6 U2: a new pivot and a new visual start blank, every field can be taken out, the field lists can be searched and their fields
//! dragged onto the wells, a pivot's columns are as wide as what they hold, and the bar colours fold. The tests press, type and
//! drag as a person does. `V6U2_WRITE_SHOTS=1` writes pictures to `target/v6-u2-shots/<edition>/`.

use crate::ui::pivot_builder::Area;
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, test_app};
use crate::ui::v6::pivots_inspector::InspectorAct;
use crate::ui::v6::visuals::VisAct;
use crate::ui::v6::visuals_inspector::InsAct;
use crate::ui::v6::{field_list, pivots, visuals, visuals_inspector as vi};
use micro_parquet::charts::spec::{ChartAgg, DrillLevel};
use micro_parquet::charts::visual::{self as vis, VisualType};
use micro_parquet::models::PivotAgg;
use micro_parquet::shell6::Panel6;

use super::v6_v1_tests::{deposits, pump};

/// Fills a blank visual without a step in the undo list: the bars other tests look at.
pub(super) fn fill_visual(app: &mut MicroParquetApp, id: u64, x: &str, value: &str) {
    let mut spec = app.visual_spec(id).expect("the visual");
    vis::add_x(&mut spec, DrillLevel::column(x));
    vis::set_value(&mut spec, 0, vis::measure_for(value, false, None).expect("a value")).expect("set");
    app.visual_put_spec(id, spec);
}

/// Puts a field in Rows and one in Values of the pivot on screen, as the R and V pills do.
/// A new pivot over the deposits table, open on the Pivots page.
pub(super) fn pivot_rig(name: &str) -> Rig {
    let mut r = rig(name, Panel6::Pivots, false);
    r.app.new_pivot();
    crate::ui::tests::settle(&mut r.app);
    r.draw(4);
    r
}

pub(super) fn fill_pivot(app: &mut MicroParquetApp, row: &str, value: &str) {
    app.apply_inspector_act(InspectorAct::Add(Area::Rows, row.into()));
    crate::ui::tests::settle(app);
    app.apply_inspector_act(InspectorAct::Add(Area::Values, value.into()));
    crate::ui::tests::settle(app);
}

fn rig(name: &str, page: Panel6, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    app.shell6.rail_collapsed = true;
    app.num_format = NumberDisplayFormat::BdtMillion;
    let (ctx, input) = screen(1.0, 1536.0, 864.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "deposits", deposits());
    let t = open_tab(&mut app, src, vec![]);
    app.tabs[t].title = "Deposits".into();
    app.project.active = true;
    app.activate_panel6(page);
    let mut r = Rig { app, ctx, input, what: name.to_string() };
    r.input.time = Some(1.0);
    r.draw(4);
    r
}

fn find(r: &Rig, name: &str) -> Option<egui::Rect> {
    r.app.ws.hint_rects.iter().find(|(n, _)| n == name).map(|(_, x)| *x)
}

fn rect(r: &Rig, name: &str) -> egui::Rect {
    find(r, name).unwrap_or_else(|| panic!("{}: no '{name}' in {:?}", r.what, r.app.ws.hint_rects.iter().map(|(n, _)| n).collect::<Vec<_>>()))
}

fn press(r: &mut Rig, name: &str) {
    let at = rect(r, name).center();
    r.click_later(at);
    r.draw(3);
}

fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }
}

/// Presses on `from`, moves to `to` in steps and lets go there.
fn drag(r: &mut Rig, from: &str, to: &str) {
    let (a, b) = (rect(r, from).left_center() + egui::vec2(24.0, 0.0), rect(r, to).center());
    r.step(vec![egui::Event::PointerMoved(a)]);
    r.step(vec![button(a, true)]);
    for k in 1..=6 {
        r.step(vec![egui::Event::PointerMoved(a + (b - a) * (k as f32 / 6.0))]);
    }
    r.step(vec![button(b, false)]);
    r.draw(4);
}

fn spec(r: &Rig) -> PivotSpec {
    r.app.active_pivot().expect("a pivot").1
}

fn new_pivot(r: &mut Rig) {
    let n = r.app.pivot_entries().len();
    press(r, pivots::words::NEW_PIVOT);
    pump(r, "the new pivot", &|r| r.app.pivot_entries().len() == n + 1 && r.app.tabs[r.app.active_tab].cached_slice.height() > 0);
    r.draw(3);
}

fn new_visual(r: &mut Rig) -> u64 {
    r.app.new_visual();
    pump(r, "the visual", &|r| !r.app.visual_entries().is_empty());
    r.draw(3);
    r.app.visual_entries().last().expect("a visual").id
}

fn vspec(r: &Rig, id: u64) -> micro_parquet::charts::spec::ChartSpec {
    r.app.visual_spec(id).expect("the visual")
}

fn ins(r: &mut Rig, id: u64, a: InsAct) {
    let ctx = r.ctx.clone();
    r.app.apply_visual_act(&ctx, Some(id), VisAct::Inspector(a));
    r.draw(3);
}

fn drawn(r: &Rig, id: u64) -> bool {
    r.app.chart_tabs.get(&id).is_some_and(|i| i.next_spec.is_none() && i.pending_sig.is_none() && !i.data.categories.is_empty())
}

#[test]
fn u2_a_new_pivot_is_blank_and_its_last_field_can_go() {
    let mut r = rig("u2_blank_pivot", Panel6::Pivots, false);
    new_pivot(&mut r);
    assert!(spec(&r).is_blank(), "no field of the app's own choice: {:?}", spec(&r));
    assert!(find(&r, pivots::words::BLANK_HEAD).is_some() && find(&r, "Field Balance").is_some(), "the canvas says it is blank, the side panel is there");
    // one value only: the grand total; it comes out again with nothing else in the pivot
    r.app.apply_inspector_act(InspectorAct::Add(Area::Values, "Balance".into()));
    pump(&mut r, "one value", &|r| spec(r).values.len() == 1);
    assert_eq!(spec(&r).values[0].agg, PivotAgg::Sum);
    pump(&mut r, "the total", &|r| r.app.tabs[r.app.active_tab].cached_slice.get_column_names().iter().any(|c| c.contains("Balance")));
    assert!(find(&r, pivots::words::BLANK_HEAD).is_none());
    r.app.apply_inspector_act(InspectorAct::Remove(Area::Values, 0));
    pump(&mut r, "blank again", &|r| spec(r).is_blank());
    r.draw(3);
    assert!(find(&r, pivots::words::BLANK_HEAD).is_some());
    r.app.undo_steps();
    pump(&mut r, "undo", &|r| spec(r).values.len() == 1);
}

#[test]
fn u2_fields_and_chips_are_dragged_onto_the_pivots_wells() {
    let mut r = rig("u2_drag_pivot", Panel6::Pivots, false);
    new_pivot(&mut r);
    drag(&mut r, "Field Region", "Well Rows");
    pump(&mut r, "Region in Rows", &|r| spec(r).rows == ["Region"]);
    r.draw(3);
    drag(&mut r, "Field Segment", "Well Columns");
    pump(&mut r, "Segment in Columns", &|r| spec(r).columns == ["Segment"]);
    r.draw(3);
    drag(&mut r, "Field Rate_Pct", "Well Values (Multi-Field)");
    pump(&mut r, "the rate in Values", &|r| spec(r).values.len() == 1);
    let v = spec(&r).values[0].clone();
    assert_eq!((v.agg, v.weight_col.as_deref()), (PivotAgg::WeightedAvg, Some("Balance")), "a dropped rate is a balance-weighted average too");
    r.draw(3);
    // a chip moves from one well to another
    let chip = r.app.shell6.pivots_page.chips.iter().find(|c| c.area == Area::Columns).expect("the Segment chip").rect;
    r.app.ws.hint_rects.push(("the chip".into(), chip.translate(egui::vec2(-12.0, 0.0))));
    drag(&mut r, "the chip", "Well Rows");
    pump(&mut r, "Segment in Rows", &|r| spec(r).columns.is_empty() && spec(r).rows.len() == 2);
    // letting go outside the wells changes nothing
    r.draw(3);
    let before = spec(&r);
    drag(&mut r, "Field Balance", "Field Region");
    assert_eq!(spec(&r), before);
}

#[test]
fn u2_the_search_keeps_the_fields_that_match() {
    let mut r = rig("u2_search", Panel6::Pivots, false);
    new_pivot(&mut r);
    press(&mut r, field_list::words::SEARCH);
    r.step(vec![egui::Event::Text("bal".into())]);
    r.draw(3);
    assert!(find(&r, "Field Balance").is_some() && find(&r, "Field Region").is_none(), "{:?}", r.app.ws.hint_rects);
    drag(&mut r, "Field Balance", "Well Values (Multi-Field)");
    pump(&mut r, "a found field is dragged", &|r| spec(r).values.len() == 1);
    r.app.shell6.pivots_page.search = "nothing has this name".into();
    r.draw(3);
    assert!(!r.app.ws.hint_rects.iter().any(|(n, _)| n.starts_with("Field ")));
    // Visuals has the same box, with its own text
    r.app.activate_panel6(Panel6::Visuals);
    new_visual(&mut r);
    r.app.shell6.visuals_page.search = "seg".into();
    r.draw(3);
    assert!(find(&r, "Field Segment").is_some() && find(&r, "Field Region").is_none(), "{:?}", r.app.ws.hint_rects);
}

#[test]
fn u2_a_pivot_of_two_columns_is_not_stretched_over_the_canvas() {
    let mut r = rig("u2_widths", Panel6::Pivots, false);
    new_pivot(&mut r);
    fill_pivot(&mut r.app, "Region", "Balance");
    pump(&mut r, "the pivot", &|r| r.app.tabs[r.app.active_tab].cached_slice.height() == 7);
    r.draw(4);
    let p = r.draw(1);
    let head = |t: &str| p.boxes.iter().filter(|(x, b)| x.starts_with(t) && b.top() > 150.0 && b.left() < 1200.0).map(|(_, b)| *b).next();
    let total = head("Grand total").expect("the total row");
    let value = p.boxes.iter().filter(|(_, b)| (b.center().y - total.center().y).abs() < 3.0 && b.left() > total.right() && b.left() < 1200.0).map(|(_, b)| b.right()).fold(0.0f32, f32::max);
    assert!(value > total.right() && value - total.left() < 420.0, "label and number sit side by side: {total:?} to {value}");
}

#[test]
fn u2_the_value_chip_names_how_the_value_is_worked_out() {
    use micro_parquet::models::{PivotValue, TimeAgg, TimeValue};
    let v = PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, ..Default::default() };
    assert_eq!(v.chip(), "Balance (Sum)");
    let v = PivotValue { time: Some(TimeValue::of(TimeAgg::ClosingBalance)), ..v };
    assert_eq!(v.chip(), "Balance (Closing balance)", "the heading says closing balance, so the chip does too");
}

#[test]
fn u2_a_new_visual_is_blank_and_every_field_can_go() {
    let mut r = rig("u2_blank_visual", Panel6::Visuals, false);
    let id = new_visual(&mut r);
    assert_eq!(vis::missing(&vspec(&r, id)), Some(vis::Missing::All), "{:?}", vspec(&r, id));
    let p = r.draw(2);
    assert!(p.boxes.iter().any(|(t, _)| t == visuals::words::BLANK_HEAD), "the canvas says it is blank");
    // dragged onto the axes
    drag(&mut r, "Field Region", vi::words::X_WELL);
    assert_eq!(vis::missing(&vspec(&r, id)), Some(vis::Missing::LeftY));
    let p = r.draw(2);
    assert!(p.boxes.iter().any(|(t, _)| t == visuals::words::WAIT_LEFT), "it says what it waits for");
    drag(&mut r, "Field Balance", vi::words::LEFT_WELL);
    pump(&mut r, "the chart", &|r| drawn(r, id));
    let s = vspec(&r, id);
    assert_eq!((s.category.as_str(), s.by_value, vis::value_of(&s, 0).map(|m| (m.column, m.agg))), ("Region", true, Some((Some("Balance".to_string()), ChartAgg::Sum))));
    // and out again with their crosses, the last one too
    press(&mut r, "Remove Region");
    assert_eq!(vis::missing(&vspec(&r, id)), Some(vis::Missing::X));
    press(&mut r, "Remove Balance");
    assert_eq!(vis::missing(&vspec(&r, id)), Some(vis::Missing::All));
    pump(&mut r, "the empty chart", &|r| r.app.chart_tabs.get(&id).is_some_and(|i| i.next_spec.is_none() && i.pending_sig.is_none()));
    assert!(r.app.chart_tabs[&id].error.is_none(), "blank is not an error: {:?}", r.app.chart_tabs[&id].error);
}

#[test]
fn u2_a_blank_combo_waits_for_its_fields_and_a_rate_is_weighted() {
    let mut r = rig("u2_combo", Panel6::Visuals, false);
    let id = new_visual(&mut r);
    ins(&mut r, id, InsAct::Type(VisualType::Combo));
    assert!(vis::value_of(&vspec(&r, id), 0).is_none(), "no field was added");
    drag(&mut r, "Field Region", vi::words::X_WELL);
    drag(&mut r, "Field Balance", vi::words::LEFT_WELL);
    assert_eq!(vis::missing(&vspec(&r, id)), Some(vis::Missing::RightY), "{:?}", vspec(&r, id));
    drag(&mut r, "Field Rate_Pct", vi::words::RIGHT_WELL);
    pump(&mut r, "the chart", &|r| drawn(r, id));
    let right = vis::value_of(&vspec(&r, id), 1).expect("the right axis");
    assert_eq!((right.column.as_deref(), right.agg), (Some("Rate_Pct"), ChartAgg::WeightedAvg));
}

#[test]
fn u2_the_bar_colours_fold() {
    let mut r = rig("u2_colours", Panel6::Visuals, false);
    let id = new_visual(&mut r);
    fill_visual(&mut r.app, id, "Region", "Balance");
    pump(&mut r, "the chart", &|r| drawn(r, id));
    ins(&mut r, id, InsAct::Tab(vi::InspectorTab::Format));
    let bars = |r: &mut Rig| r.draw(2).boxes.iter().filter(|(t, b)| t.starts_with('#') && b.left() > 1100.0).count();
    assert_eq!(bars(&mut r), 0, "folded at first, as More options is");
    press(&mut r, vi::words::COLOURS);
    assert!(bars(&mut r) >= 1, "open: the colour codes are listed");
    press(&mut r, vi::words::COLOURS);
    assert_eq!(bars(&mut r), 0);
}

#[test]
fn u2_a_blank_pivot_and_visual_save_reopen_and_say_so_on_a_dashboard() {
    let mut r = rig("u2_reopen", Panel6::Pivots, false);
    new_pivot(&mut r);
    // blank: sending it is off, and says why
    press(&mut r, pivots::words::TO_DASHBOARD);
    assert!(r.app.project.dashboard.as_ref().is_none_or(|d| d.pages.iter().all(|p| p.items.is_empty())));
    // a card of a pivot whose fields were all taken out later
    r.app.apply_inspector_act(InspectorAct::Add(Area::Rows, "Region".into()));
    pump(&mut r, "a row", &|r| spec(r).rows.len() == 1);
    r.draw(3);
    press(&mut r, pivots::words::TO_DASHBOARD);
    r.app.activate_panel6(Panel6::Pivots);
    r.draw(3);
    r.app.apply_inspector_act(InspectorAct::Remove(Area::Rows, 0));
    pump(&mut r, "blank", &|r| spec(r).is_blank());
    r.app.activate_panel6(Panel6::DashboardStudio);
    r.app.ws.view = micro_parquet::workspace::View::Dashboard;
    let p = r.draw(4);
    assert!(p.boxes.iter().any(|(t, _)| t.contains("is a blank pivot")), "the card says what to do");
    r.app.activate_panel6(Panel6::Visuals);
    r.app.active_tab = 0;
    new_visual(&mut r);
    let pfile = r.app.paths.root_dir.join("U2.mpproj");
    r.app.project.test_pick = Some(pfile.clone());
    r.app.project_save_as(None);
    pump(&mut r, "the project is saved", &|r| !r.app.project.saving);
    r.app.project_open_path(pfile);
    let draft = r.app.project.sources.take().expect("the Sources dialog");
    r.app.project_start_opening(draft);
    r.app.active_tool = ActiveToolModal::None;
    pump(&mut r, "the project opens", &|r| r.app.project.opening.is_none() && r.app.tabs.len() == 3 && !r.app.jobs.any_busy());
    let i = r.app.pivot_entries()[0].tab_idx;
    r.app.active_tab = i;
    assert!(spec(&r).is_blank(), "the pivot is still blank");
    let id = r.app.visual_entries()[0].id;
    assert_eq!(vis::missing(&vspec(&r, id)), Some(vis::Missing::All), "the visual is still blank");
    r.app.activate_panel6(Panel6::Pivots);
    r.draw(4);
    r.app.activate_panel6(Panel6::Visuals);
    r.draw(4);
}

#[test]
fn u2_write_the_pictures() {
    if std::env::var("V6U2_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("V6U2_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-u2-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        let shot = |r: &mut Rig, name: &str| {
            r.draw(3);
            crate::ui::tests::settle(&mut r.app);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("u2_{}_{name}_{dark}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        };
        let mut r = rig("u2_shots", Panel6::Pivots, dark);
        new_pivot(&mut r);
        shot(&mut r, "pivot-blank");
        fill_pivot(&mut r.app, "Region", "Balance");
        pump(&mut r, "the pivot", &|r| r.app.tabs[r.app.active_tab].cached_slice.height() == 7);
        shot(&mut r, "pivot-two-columns");
        // mid-drag, with a search
        r.app.shell6.pivots_page.search = "seg".into();
        r.draw(3);
        let (a, b) = (rect(&r, "Field Segment").left_center() + egui::vec2(24.0, 0.0), rect(&r, "Well Columns").center());
        r.step(vec![egui::Event::PointerMoved(a)]);
        r.step(vec![button(a, true)]);
        for k in 1..=6 {
            r.step(vec![egui::Event::PointerMoved(a + (b - a) * (k as f32 / 6.0))]);
        }
        shot(&mut r, "pivot-search-drag");
        r.step(vec![button(b, false)]);
        r.app.activate_panel6(Panel6::Visuals);
        r.app.active_tab = 0;
        let id = new_visual(&mut r);
        shot(&mut r, "visual-blank");
        fill_visual(&mut r.app, id, "Region", "Balance");
        pump(&mut r, "the chart", &|r| drawn(r, id));
        shot(&mut r, "visual-filled");
        ins(&mut r, id, InsAct::Tab(vi::InspectorTab::Format));
        shot(&mut r, "visual-colours-folded");
        press(&mut r, vi::words::COLOURS);
        shot(&mut r, "visual-colours-open");
    }
}
