//! The order of a field (docs/v6-field-order-decisions.md): the menu of an X field on the Visuals page and of a Rows or Columns field
//! on the Pivots page. The table has 27 term periods and a custom sort list, as the owner's file does. The tests press the real
//! buttons. `ORD_WRITE_SHOTS=1` writes pictures to `target/v6-ord-shots/<edition>/`.

use crate::ui::pivot_builder::Area;
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, test_app};
use micro_parquet::models::PivotSortByValue;
use micro_parquet::shell6::Panel6;
use micro_parquet::sort_lists::SortList;
use polars::prelude::df;

use super::v6_v1_tests::{pump, ready};

/// The terms in the order the bank reads them: neither A to Z nor by length.
const TERMS: [&str; 27] = [
    "On demand", "7 Days", "14 Days", "1 Month", "45 Days", "2 Months", "3 Months", "100 Days", "4 Months", "5 Months", "6 Months", "200 Days", "9 Months", "300 Days", "1 Year", "400 Days", "15 Months", "18 Months", "2 Years",
    "30 Months", "3 Years", "4 Years", "5 Years", "7 Years", "10 Years", "15 Years", "Perpetual",
];

fn terms() -> Vec<String> {
    TERMS.iter().map(|t| t.to_string()).collect()
}

fn turned(mut v: Vec<String>) -> Vec<String> {
    v.reverse();
    v
}

/// Balance of term `i`: no two alike, and in an order of their own.
fn balance(i: usize) -> f64 {
    1_000_000.0 * ((i * 11) % 27 + 1) as f64
}

/// The terms by their balance, smallest first.
fn by_balance() -> Vec<String> {
    let mut v: Vec<usize> = (0..27).collect();
    v.sort_by(|a, b| balance(*a).total_cmp(&balance(*b)));
    v.into_iter().map(|i| TERMS[i].to_string()).collect()
}

fn rig(name: &str, page: Panel6, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.dark_mode = dark;
    app.shell6.rail_collapsed = true;
    app.num_format = NumberDisplayFormat::BdtMillion;
    let (ctx, input) = screen(1.25, 1536.0, 816.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let d = df!(
        "Term_Period" => (0..27).map(|i| TERMS[(i * 5) % 27]).collect::<Vec<_>>(),
        "Wing" => (0..27).map(|i| ["Conventional", "Islamic", "Offshore"][i % 3]).collect::<Vec<_>>(),
        "Balance" => (0..27).map(|i| balance((i * 5) % 27)).collect::<Vec<f64>>()
    )
    .expect("deposits");
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "fdr", d);
    let t = open_tab(&mut app, src, vec![]);
    app.tabs[t].title = "FDR".into();
    app.sort_lists.lists = vec![SortList { name: "FDR terms".into(), values: terms(), case_insensitive: true, apply_to_columns: vec![] }];
    app.project.active = true;
    app.activate_panel6(page);
    let mut r = Rig { app, ctx, input, what: name.to_string() };
    r.input.time = Some(1.0);
    r.draw(4);
    r
}

fn rect(r: &Rig, name: &str) -> egui::Rect {
    r.app.ws.hint_rects.iter().rev().find(|(n, _)| n == name).map(|(_, x)| *x).unwrap_or_else(|| panic!("{}: no '{name}' in {:?}", r.what, r.app.ws.hint_rects.iter().map(|(n, _)| n).collect::<Vec<_>>()))
}

fn press(r: &mut Rig, name: &str) {
    r.draw(2);
    let at = rect(r, name).center();
    r.click_later(at);
    r.draw(3);
}

fn visual(r: &mut Rig) -> u64 {
    r.app.new_visual();
    pump(r, "the visual's tab", &|r| !r.app.visual_entries().is_empty());
    let id = r.app.visual_entries()[0].id;
    super::v6_u2_tests::fill_visual(&mut r.app, id, "Term_Period", "Balance");
    pump(r, "the visual's numbers", &ready);
    r.draw(3);
    id
}

fn bars(r: &mut Rig, id: u64) -> Vec<String> {
    pump(r, "the bars", &ready);
    r.app.chart_tabs[&id].data.categories.clone()
}

#[test]
fn ord_the_x_field_opens_its_order_and_every_choice_moves_the_bars() {
    let mut r = rig("ord_x", Panel6::Visuals, false);
    let id = visual(&mut r);
    assert_eq!(bars(&mut r, id), turned(by_balance()), "a text field starts largest first");
    press(&mut r, "Order of Term_Period");
    press(&mut r, "Order FDR terms");
    assert_eq!(bars(&mut r, id), terms(), "the list, all 27 of them");
    press(&mut r, "Descending");
    assert_eq!(bars(&mut r, id), turned(terms()));
    // back to the field's own order, with no Undo: numbers inside the names go by size
    press(&mut r, "Order Name");
    let names = bars(&mut r, id);
    assert_eq!((names[0].as_str(), names[1].as_str(), names[26].as_str()), ("1 Month", "1 Year", "Perpetual"), "{names:?}");
    press(&mut r, "Descending");
    assert_eq!(bars(&mut r, id), turned(names.clone()));
    press(&mut r, "Order Sum of Balance");
    assert_eq!(bars(&mut r, id), turned(by_balance()), "a value starts largest first");
    press(&mut r, "Ascending");
    assert_eq!(bars(&mut r, id), by_balance());
    // each choice is one change that Undo takes back
    r.app.undo_or_redo(false);
    r.app.undo_or_redo(false);
    assert_eq!(bars(&mut r, id), turned(names));
    // the chip closes the box it opened
    press(&mut r, "Order of Term_Period");
    assert!(r.app.shell6.visuals_page.filter.is_none());
}

#[test]
fn ord_an_edited_or_deleted_list_says_so_and_the_chart_keeps_its_copy() {
    let mut r = rig("ord_edit", Panel6::Visuals, false);
    let id = visual(&mut r);
    press(&mut r, "Order of Term_Period");
    press(&mut r, "Order FDR terms");
    assert_eq!(bars(&mut r, id), terms());
    r.app.sort_lists.lists[0].values.reverse();
    let said = |r: &mut Rig| r.draw(2).texts.iter().any(|t| t.0.contains("changed since"));
    assert!(said(&mut r));
    assert_eq!(bars(&mut r, id), terms(), "nothing moves by itself");
    press(&mut r, "Order FDR terms");
    assert_eq!(bars(&mut r, id), turned(terms()), "pressed again, the list as it is now");
    assert!(!said(&mut r));
    r.app.sort_lists.lists.clear();
    r.draw(2);
    let _ = rect(&r, "Order FDR terms");
}

fn chip(r: &Rig, area: Area) -> egui::Pos2 {
    r.app.shell6.pivots_page.chips.iter().find(|c| c.area == area).expect("a chip").rect.center()
}

/// The labels of the first column, as the grid has them.
fn rows(r: &Rig) -> Vec<String> {
    let t = &r.app.tabs[r.app.active_tab].cached_slice;
    let all: Vec<String> = t.get_columns()[0].str().expect("text").into_iter().flatten().map(str::to_string).collect();
    all.into_iter().filter(|l| TERMS.contains(&l.as_str())).collect()
}

fn pivot(r: &mut Rig) {
    press(r, crate::ui::v6::pivots::words::NEW_PIVOT);
    pump(r, "the new pivot", &|r| r.app.pivot_entries().len() == 1 && r.app.tab_is_pivot(r.app.active_tab) && r.app.tabs[r.app.active_tab].cached_slice.height() > 0);
    super::v6_u2_tests::fill_pivot(&mut r.app, "Term_Period", "Balance");
    pump(r, "its rows", &|r| rows(r).len() == 27);
    r.draw(3);
}

#[test]
fn ord_a_pivots_field_goes_up_or_down_by_name_list_or_value() {
    let mut r = rig("ord_pivot", Panel6::Pivots, false);
    pivot(&mut r);
    let names = rows(&r);
    assert_eq!(names[0], "1 Month");
    let at = chip(&r, Area::Rows);
    r.click_later(at);
    r.draw(3);
    let up = rect(&r, "Ascending");
    assert!(up.top() < rect(&r, "Order Name").top(), "the direction is at the top of the box");
    for (what, want) in [
        ("Descending", turned(names.clone())),
        ("Order FDR terms", terms()),
        ("Descending", turned(terms())),
        ("Order Sum of Balance", turned(by_balance())),
        ("Ascending", by_balance()),
        ("Order Name", names.clone()),
    ] {
        press(&mut r, what);
        let w = want.clone();
        pump(&mut r, what, &move |r| rows(r) == w);
    }
    assert!(r.app.active_pivot().expect("a pivot").1.field_orders.is_empty(), "the plain order leaves nothing behind");
    r.app.undo_steps();
    r.draw(2);
    assert_eq!(r.app.active_pivot().expect("a pivot").1.sort_by_value, Some(PivotSortByValue { value_index: 0, descending: false }), "Undo");
}

#[test]
fn ord_a_pivots_columns_field_turns_round_and_offers_no_value() {
    let mut r = rig("ord_cols", Panel6::Pivots, false);
    pivot(&mut r);
    let (_, mut s) = r.app.active_pivot().expect("a pivot");
    s.columns = vec!["Wing".into()];
    r.app.set_active_pivot_spec(s, "Wing across");
    let heads = |r: &Rig| -> Vec<String> { r.app.tabs[r.app.active_tab].cached_slice.get_column_names().iter().map(|n| n.to_string()).filter(|n| ["Conventional", "Islamic", "Offshore"].iter().any(|w| n.starts_with(w))).collect() };
    pump(&mut r, "the wings", &|r| heads(r).len() == 3);
    r.draw(3);
    let at = chip(&r, Area::Columns);
    r.click_later(at);
    r.draw(3);
    assert!(!r.app.ws.hint_rects.iter().any(|(n, _)| n == "Order Sum of Balance"));
    press(&mut r, "Descending");
    pump(&mut r, "the wings turned round", &|r| heads(r).first().is_some_and(|h| h.starts_with("Offshore")) && heads(r).last().is_some_and(|h| h.starts_with("Conventional")));
}

#[test]
fn ord_write_the_pictures() {
    if std::env::var("ORD_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("ORD_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-ord-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        let shot = |r: &mut Rig, name: &str| {
            r.draw(3);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("ord_{}_{name}_{dark}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        };
        let mut r = rig("ord_shot_x", Panel6::Visuals, dark);
        let id = visual(&mut r);
        press(&mut r, "Order of Term_Period");
        press(&mut r, "Order FDR terms");
        assert_eq!(bars(&mut r, id), terms());
        shot(&mut r, "chart-order");
        let mut r = rig("ord_shot_p", Panel6::Pivots, dark);
        pivot(&mut r);
        let at = chip(&r, Area::Rows);
        r.click_later(at);
        press(&mut r, "Order FDR terms");
        press(&mut r, "Descending");
        pump(&mut r, "the list turned round", &|r| rows(r) == turned(terms()));
        shot(&mut r, "pivot-order");
    }
}
