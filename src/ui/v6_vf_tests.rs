//! The Filters box of the Visuals inspector (docs/v6-chart-filters-decisions.md): "+ Add", the funnels on the X and Y fields, tick
//! lists, limits, the chips and their ×, Undo, and the filters the right-click menu writes. The tests press and type as a person
//! does. `VF_WRITE_SHOTS=1` writes pictures to `target/v6-vf-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::visuals::VisAct;
use crate::ui::v6::visuals_filters::{words, FilterPop};
use micro_parquet::charts::data::MarkRef;
use micro_parquet::models::CondOp;
use micro_parquet::shell6::Panel6;

use super::v6_v1_tests::{act, pump, ready, rig};

const DESK: (f32, f32, f32) = (1.0, 1536.0, 864.0);
/// 125% scaling on a full HD screen.
const LAPTOP: (f32, f32, f32) = (1.25, 1536.0, 816.0);

fn balance(i: usize) -> f64 {
    1_000_000.0 + i as f64 * 57_375_000.0
}

fn find(r: &Rig, name: &str) -> Option<egui::Rect> {
    r.app.ws.hint_rects.iter().find(|(n, _)| n == name).map(|(_, x)| *x)
}

fn press_at(r: &mut Rig, at: egui::Pos2) {
    r.click_later(at);
    r.draw(3);
}

fn press(r: &mut Rig, name: &str) {
    // the panel may still be scrolling to a new filter
    for _ in 0..8 {
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.2);
        r.draw(1);
    }
    let at = find(r, name).unwrap_or_else(|| panic!("{}: no '{name}' in {:?}", r.what, r.app.ws.hint_rects.iter().map(|(n, _)| n).collect::<Vec<_>>())).center();
    press_at(r, at);
}

/// Presses the line of the tick list, or its All / None.
fn tick(r: &mut Rig, value: &str) {
    pump(r, "the list of values", &|r| r.app.chart.filters_ui.panel.full.is_some());
    r.draw(3);
    let p = r.app.chart.filters_ui.panel.rects.clone();
    let at = match value {
        "All" => p.select_all,
        "None" => p.clear,
        v => p.boxes.iter().find(|(n, _)| n == v).map(|(_, b)| *b),
    };
    let at = at.unwrap_or_else(|| panic!("no '{value}' in {:?}", p.rows)).center();
    press_at(r, at);
    pump(r, "the numbers", &settled);
}

fn settled(r: &Rig) -> bool {
    r.app.chart_tabs.values().all(|i| i.next_spec.is_none() && i.pending_sig.is_none())
}

/// A pick in the open select, by its words.
fn choose(r: &mut Rig, select: &str, item: &str) {
    press(r, select);
    let painted = r.draw(2);
    let at = painted.boxes.iter().rev().find(|(t, _)| t.trim() == item).unwrap_or_else(|| panic!("no '{item}' in the list")).1.center();
    press_at(r, at);
}

fn type_in(r: &mut Rig, name: &str, text: &str) {
    press(r, name);
    r.step(vec![egui::Event::Text(text.to_string())]);
    r.draw(2);
}

fn total(r: &Rig, id: u64) -> f64 {
    r.app.chart_tabs[&id].data.values.iter().flatten().flatten().sum()
}

fn filters(r: &Rig, id: u64) -> Vec<micro_parquet::models::FilterCondition> {
    r.app.visual_spec(id).expect("the visual").filters
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1.0
}

#[test]
fn vf_the_x_field_is_filtered_from_its_funnel_and_a_chip_takes_it_off() {
    for size in [DESK, LAPTOP] {
        let (mut r, id) = rig("vf_x", size, false);
        let rows = |keep: &dyn Fn(usize) -> bool| (0..36).filter(|i| keep(*i)).map(balance).sum::<f64>();
        assert!(near(total(&r, id), rows(&|_| true)));
        press(&mut r, "Filter Region");
        tick(&mut r, "Khulna");
        assert_eq!(filters(&r, id).len(), 1, "unticking one value is a filter at once");
        assert!(near(total(&r, id), rows(&|i| i % 6 != 4)), "{}", r.what);
        assert_eq!(r.app.chart_tabs[&id].data.categories.len(), 5);
        // None changes nothing until a value is ticked: the chart is never emptied
        tick(&mut r, "None");
        assert!(near(total(&r, id), rows(&|i| i % 6 != 4)));
        tick(&mut r, "Dhaka");
        assert!(near(total(&r, id), rows(&|i| i % 6 == 0)));
        // the other way round shows the same rows, and next month's new regions would come in
        choose(&mut r, "Filter what", words::LEAVE);
        pump(&mut r, "the numbers", &settled);
        let f = filters(&r, id);
        assert_eq!((f.len(), f[0].op, f[0].values.len()), (1, CondOp::NotInList, 5));
        assert!(near(total(&r, id), rows(&|i| i % 6 == 0)));
        // the table is as it was; the box closes on Esc
        assert!(r.app.tabs[0].steps.is_empty());
        r.step(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }]);
        r.draw(2);
        assert!(r.app.shell6.visuals_page.filter.is_none());
        press(&mut r, "Filter chip 0 remove");
        pump(&mut r, "the numbers", &settled);
        assert!(filters(&r, id).is_empty() && near(total(&r, id), rows(&|_| true)));
        r.app.undo_or_redo(false);
        pump(&mut r, "undo", &settled);
        assert_eq!(filters(&r, id).len(), 1, "Undo brings the filter back");
    }
}

#[test]
fn vf_the_y_field_is_filtered_row_by_row_with_a_full_figure() {
    let (mut r, id) = rig("vf_y", DESK, false);
    press(&mut r, "Filter value 0");
    let painted = r.draw(1);
    assert!(painted.texts.iter().any(|t| t.0.contains("before the rows are added up")), "the box says it is not a test of the totals");
    type_in(&mut r, "Limit 0", "1 Cr");
    press(&mut r, "Filter Apply");
    assert!(filters(&r, id).is_empty(), "a unit is refused, never guessed");
    r.app.shell6.visuals_page.filter = None;
    r.draw(2);
    press(&mut r, "Filter value 0");
    type_in(&mut r, "Limit 0", "1,000,000,000");
    press(&mut r, "Filter Apply");
    pump(&mut r, "the numbers", &settled);
    let f = filters(&r, id);
    assert_eq!((f.len(), f[0].op, f[0].value.as_str()), (1, CondOp::Gte, "1000000000"));
    let want: f64 = (0..36).map(balance).filter(|b| *b >= 1e9).sum();
    assert!(near(total(&r, id), want), "{} is not {want}", total(&r, id));
    assert!(r.app.shell6.visuals_page.filter.is_none(), "Apply closes the box");
    // its chip opens it again, with what was typed
    press(&mut r, "Filter chip 0");
    assert!(matches!(&r.app.shell6.visuals_page.filter, Some(FilterPop::One(d)) if d.value == "1,000,000,000" && d.op == CondOp::Gte));
    press(&mut r, words::REMOVE);
    pump(&mut r, "the numbers", &settled);
    assert!(filters(&r, id).is_empty());
}

#[test]
fn vf_any_column_can_be_added_and_the_right_click_filters_are_listed() {
    let (mut r, id) = rig("vf_add", DESK, false);
    press(&mut r, "Filters + Add");
    press(&mut r, "Filter field Segment");
    tick(&mut r, "Corporate");
    let retail: f64 = (0..36).step_by(2).map(balance).sum();
    assert!(near(total(&r, id), retail), "Segment is on no axis: {}", total(&r, id));
    act(&mut r, id, VisAct::Chart(crate::ui::chart_render::ChartAction::Exclude(MarkRef { category: "Dhaka".into(), ..Default::default() })));
    pump(&mut r, "the numbers", &settled);
    r.draw(2);
    assert_eq!(filters(&r, id).len(), 2);
    press(&mut r, "Filter chip 1");
    assert!(matches!(&r.app.shell6.visuals_page.filter, Some(FilterPop::One(d)) if d.op == CondOp::NotInList && d.ticks == ["Dhaka"]));
    press(&mut r, "Filter chip 1 remove");
    pump(&mut r, "the numbers", &settled);
    assert!(near(total(&r, id), retail) && ready(&r));
    // a date: by its month, then a limit
    press(&mut r, "Filters + Add");
    press(&mut r, "Filter field As_Of_Date");
    choose(&mut r, "Filter what", "On or after (\u{2265})");
    type_in(&mut r, "Limit 0", "2026-12-01");
    press(&mut r, "Filter Apply");
    pump(&mut r, "the numbers", &settled);
    assert_eq!((filters(&r, id).len(), near(total(&r, id), retail)), (2, true));
}

#[test]
fn vf_a_linked_field_is_filtered_and_a_viewer_has_no_box() {
    let mut r = super::v6_t4_tests::rig("vf_linked", Panel6::Visuals, false);
    let id = super::v6_t4_tests::new_visual(&mut r);
    super::v6_u2_tests::fill_visual(&mut r.app, id, "Product_Code", "Balance");
    pump(&mut r, "the numbers", &settled);
    r.draw(2);
    let before = total(&r, id);
    press(&mut r, "Filters + Add");
    type_in(&mut r, "Filter search", "product_group");
    press(&mut r, "Filter field product_master \u{b7} Product_Group");
    pump(&mut r, "the list", &|r| r.app.chart.filters_ui.panel.full.is_some());
    r.draw(2);
    let first = r.app.chart.filters_ui.panel.rects.rows[0].0.clone();
    tick(&mut r, &first);
    let f = filters(&r, id);
    assert!(f.len() == 1 && f[0].lookup.is_some());
    assert!(total(&r, id) > 0.0 && total(&r, id) < before);
    r.app.shell6.mode = micro_parquet::shell6::AppMode::Viewer;
    r.draw(3);
    assert!(r.app.shell6.visuals_page.filter.is_none() && find(&r, "Filter box").is_none());
}

#[test]
fn vf_pictures() {
    if std::env::var("VF_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("VF_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-vf-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        let shot = |r: &mut Rig, name: &str| {
            r.draw(3);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("vf_{}_{name}_{dark}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        };
        let (mut r, _) = rig("vf_shots", LAPTOP, dark);
        press(&mut r, "Filter Region");
        tick(&mut r, "Khulna");
        shot(&mut r, "x-field-tick-list");
        press(&mut r, "Filter value 0");
        r.draw(2);
        if r.app.shell6.visuals_page.filter.is_none() {
            press(&mut r, "Filter value 0");
        }
        shot(&mut r, "y-field-limit");
        type_in(&mut r, "Limit 0", "1,000,000,000");
        press(&mut r, "Filter Apply");
        pump(&mut r, "the numbers", &settled);
        press(&mut r, "Filters + Add");
        shot(&mut r, "add-a-field");
        press(&mut r, "Filter chip 1");
        shot(&mut r, "chips");
    }
}
