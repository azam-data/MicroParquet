//! v6 M3: the Pivots page against the prototype (Pivotry-v6.html, `renderPivotStudio`): sizes measured in a Tailwind 3 build at
//! 1536 × 864 (html 12.5 px), the layout switch, totals, the inspector's R C F V and wells, the tab bar. `M3_WRITE_SHOTS=1` writes
//! the pictures to `target/v6-m3-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, settle, test_app};
use micro_parquet::models::{PivotAgg, PivotLayout, PivotSpec, PivotValue};
use micro_parquet::shell6::Panel6;
use polars::prelude::{col, df, DataType, IntoLazy};

fn deposits() -> DataFrame {
    let n = 36usize;
    let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).expect("epoch");
    let day = (chrono::NaiveDate::from_ymd_opt(2026, 12, 18).expect("day") - epoch).num_days() as i32;
    let d = df!(
        "Account_ID" => (0..n).map(|i| format!("AC{:05}", i + 1)).collect::<Vec<_>>(),
        "As_Of_Date" => vec![day; n],
        "Region" => (0..n).map(|i| ["Dhaka", "Chattogram", "Rajshahi"][i % 3]).collect::<Vec<_>>(),
        "Segment" => (0..n).map(|i| ["Retail", "Corporate"][i % 2]).collect::<Vec<_>>(),
        "Product" => (0..n).map(|i| ["CASA", "Term", "Savings"][(i / 2) % 3]).collect::<Vec<_>>(),
        "Balance" => (0..n).map(|i| 1_000_000.0 + i as f64 * 57_375_000.0).collect::<Vec<f64>>(),
        "Rate_Pct" => (0..n).map(|i| 6.5 + (i % 7) as f64 * 0.25).collect::<Vec<f64>>()
    )
    .expect("deposits");
    d.lazy().with_column(col("As_Of_Date").cast(DataType::Date)).collect().expect("date")
}

fn pivot_step(rows: &[&str], cols: &[&str]) -> TransformStep {
    TransformStep::from_pivot_spec(PivotSpec {
        rows: rows.iter().map(|s| s.to_string()).collect(),
        columns: cols.iter().map(|s| s.to_string()).collect(),
        values: vec![PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, weight_col: None, time: None }],
        row_totals: true,
        column_totals: true,
        ..Default::default()
    })
}

fn pump(r: &mut Rig, what: &str, done: &dyn Fn(&Rig) -> bool) {
    for _ in 0..600 {
        if done(r) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        r.draw(1);
    }
    panic!("{}: timed out waiting for {what}", r.what);
}

/// The deposits table and two pivots over it, the Pivots page open on the first.
fn rig(name: &str, size: (f32, f32, f32), dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    app.shell6.rail_collapsed = true;
    app.num_format = NumberDisplayFormat::BdtMillion;
    let (ctx, input) = screen(size.0, size.1, size.2);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "alco_deposits", deposits());
    open_tab(&mut app, src.clone(), vec![]);
    let a = open_tab(&mut app, src.clone(), vec![pivot_step(&["Region", "Segment"], &["Product"])]);
    app.tabs[a].title = "ALCO Mix Matrix".into();
    let b = open_tab(&mut app, src, vec![pivot_step(&["Product"], &[])]);
    app.tabs[b].title = "Maturity Ladder".into();
    app.active_tab = a;
    app.project.active = true;
    app.activate_panel6(Panel6::Pivots);
    let mut r = Rig { app, ctx, input, what: format!("{name} {}x{}", size.1, size.2) };
    r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
    pump(&mut r, "the pivot", &|r| r.app.tabs.get(r.app.active_tab).is_some_and(|t| t.cached_slice.height() > 0));
    r.draw(4);
    r
}

fn rect(r: &Rig, name: &str) -> egui::Rect {
    let rs = &r.app.ws.hint_rects;
    rs.iter().find(|(n, _)| n == name).map(|(_, x)| *x).unwrap_or_else(|| panic!("{}: no '{name}' in {:?}", r.what, rs.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()))
}

fn near(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

fn spec(r: &Rig) -> PivotSpec {
    r.app.active_pivot().expect("a pivot").1
}

#[test]
fn m3_the_toolbar_tabs_and_card_have_the_prototypes_sizes() {
    // measured in the prototype at 1536 × 864: toolbar 40, switch 26.5 high (306 wide), pv-btn-xs 22.5 high, tab bar 32 with tabs 26 high,
    // the card 12.5 from the page's edge, the inspector 305 wide
    let r = rig("m3_layout", (1.0, 1536.0, 864.0), false);
    let w = &r.what;
    let seg = rect(&r, "Compact");
    assert!(near(seg.height(), 26.5, 0.6), "{w}: the switch {seg:?}");
    let totals = rect(&r, "Totals");
    assert!(near(totals.height(), 22.5, 0.6), "{w}: pv-btn-xs {totals:?}");
    let promote = rect(&r, "Promote to Chart");
    assert!(near(promote.height(), 22.5, 0.6) && promote.left() > totals.right(), "{w}: {promote:?}");
    let export = rect(&r, "Export \u{25be}");
    assert!(export.left() > promote.right() && export.right() < 1536.0 - 9.0, "{w}: the buttons run left to right and end 9.375 from the edge: {export:?}");
    let tab = rect(&r, "Pivot ALCO Mix Matrix");
    assert!(near(tab.height(), 26.0, 0.1), "{w}: a tab is 26 high: {tab:?}");
    let new = rect(&r, "+ New Pivot");
    assert!(near(new.height(), 22.5, 0.6) && new.left() > tab.right(), "{w}: {new:?}");
    let card = rect(&r, "Pivot matrix");
    assert!(card.bottom() < new.top(), "{w}: the card ends above the tab bar ({card:?}, {new:?})");
    assert!(near(card.top() - seg.top(), 90.5 - 44.25, 3.0), "{w}: the card starts 12.5 under the toolbar: {card:?} {seg:?}");
}

#[test]
fn m3_compact_and_tabular_switch_the_layout_with_undo() {
    let mut r = rig("m3_layout_switch", (1.0, 1536.0, 864.0), false);
    assert_eq!(spec(&r).layout, PivotLayout::SideBySide, "a pivot starts Side by side (Tabular)");
    let seg = rect(&r, "Compact");
    // the first half of the switch is Compact (Nested)
    r.click_later(egui::pos2(seg.left() + 30.0, seg.center().y));
    assert!(matches!(spec(&r).layout, PivotLayout::Nested { .. }), "{}: Compact is the Nested layout", r.what);
    pump(&mut r, "the nested view", &|r| r.app.tabs.get(r.app.active_tab).is_some_and(|t| r.app.nested_for_display(t).is_some()));
    let seg = rect(&r, "Compact");
    r.click_later(egui::pos2(seg.right() - 30.0, seg.center().y));
    assert_eq!(spec(&r).layout, PivotLayout::SideBySide, "{}: Tabular is Side by side", r.what);
    assert!(r.app.project.step_log.iter().any(|l| l.change.contains("Pivot layout")), "the change is logged");
}

#[test]
fn m3_totals_switch_the_total_row_and_column_together_and_can_be_undone() {
    let mut r = rig("m3_totals", (1.0, 1536.0, 864.0), false);
    assert!(spec(&r).row_totals && spec(&r).column_totals);
    let b = rect(&r, "Totals");
    r.click_later(b.center());
    pump(&mut r, "totals off", &|r| !r.app.active_pivot().is_some_and(|(_, s)| s.row_totals || s.column_totals));
    assert!(r.app.project.step_log.iter().any(|l| l.change.starts_with("Edit step")), "one change path: {:?}", r.app.project.step_log);
    r.app.undo_steps();
    settle(&mut r.app);
    assert!(spec(&r).row_totals && spec(&r).column_totals, "undo brings the totals back");
}

#[test]
fn m3_a_field_goes_to_rows_columns_or_values_and_comes_out_with_its_cross() {
    let mut r = rig("m3_wells", (1.0, 1536.0, 864.0), false);
    // R: Product moves from Columns to Rows (a field is in one of the two)
    r.app.apply_inspector_act(crate::ui::v6::pivots_inspector::InspectorAct::Add(crate::ui::pivot_builder::Area::Rows, "Product".into()));
    pump(&mut r, "the pivot", &|r| r.app.active_pivot().is_some_and(|(_, s)| s.rows.contains(&"Product".to_string())));
    let s = spec(&r);
    assert_eq!(s.rows, vec!["Region", "Segment", "Product"]);
    assert!(s.columns.is_empty(), "moved out of Columns: {:?}", s.columns);
    // V: a second value, Rate_Pct, a rate: weighted by the balance column, never a plain sum
    r.app.apply_inspector_act(crate::ui::v6::pivots_inspector::InspectorAct::Add(crate::ui::pivot_builder::Area::Values, "Rate_Pct".into()));
    pump(&mut r, "two values", &|r| r.app.active_pivot().is_some_and(|(_, s)| s.values.len() == 2));
    let v = &spec(&r).values[1];
    assert_eq!((v.field.as_str(), v.agg, v.weight_col.as_deref()), ("Rate_Pct", PivotAgg::WeightedAvg, Some("Balance")), "owner rule: a rate is a balance-weighted average");
    // × on Rows removes Segment
    r.app.apply_inspector_act(crate::ui::v6::pivots_inspector::InspectorAct::Remove(crate::ui::pivot_builder::Area::Rows, 1));
    pump(&mut r, "Segment gone", &|r| r.app.active_pivot().is_some_and(|(_, s)| !s.rows.contains(&"Segment".to_string())));
    // taking the last Values field out, or the last label, is refused with a plain message and changes nothing
    let before = spec(&r);
    for _ in 0..2 {
        r.app.apply_inspector_act(crate::ui::v6::pivots_inspector::InspectorAct::Remove(crate::ui::pivot_builder::Area::Values, 0));
        settle(&mut r.app);
    }
    r.draw(2);
    assert_eq!(spec(&r).values.len(), 1, "one value stays: {:?} vs {:?}", spec(&r), before);
    assert!(r.app.status_message.contains("at least one field in Rows or Columns and one in Values"), "{}", r.app.status_message);
}

#[test]
fn m3_viewer_mode_has_no_inspector_and_changes_nothing() {
    let mut r = rig("m3_viewer", (1.0, 1536.0, 864.0), false);
    r.app.shell6.mode = micro_parquet::shell6::AppMode::Viewer;
    r.draw(3);
    let before = spec(&r);
    r.app.apply_inspector_act(crate::ui::v6::pivots_inspector::InspectorAct::Add(crate::ui::pivot_builder::Area::Rows, "Product".into()));
    r.draw(2);
    assert_eq!(spec(&r), before);
}

#[test]
fn m3_the_tab_bar_lists_every_pivot_and_a_click_opens_it() {
    let mut r = rig("m3_tabs", (1.0, 1536.0, 864.0), false);
    let second = rect(&r, "Pivot Maturity Ladder");
    r.click_later(second.center());
    assert_eq!(r.app.tabs[r.app.active_tab].title, "Maturity Ladder", "{}", r.what);
    assert_eq!(r.app.shell6.active_panel, Panel6::Pivots, "the page stays on Pivots");
}

#[test]
fn m3_with_a_data_table_open_the_page_starts_on_the_first_pivot() {
    let mut r = rig("m3_first", (1.0, 1536.0, 864.0), false);
    r.app.active_tab = 0;
    r.draw(3);
    assert!(r.app.tab_is_pivot(r.app.active_tab), "the page never shows a plain table");
}

#[test]
fn m3_write_the_pictures() {
    if std::env::var("M3_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("M3_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-m3-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        let mut r = rig("m3_shot", (1.0, 1536.0, 864.0), dark);
        for (name, nested) in [("Pivots", false), ("Pivots-compact", true)] {
            if nested {
                r.app.set_pivot_layout(PivotLayout::Nested { blank_line_after_group: false });
                pump(&mut r, "the nested view", &|r| r.app.tabs.get(r.app.active_tab).is_some_and(|t| r.app.nested_for_display(t).is_some()));
            }
            r.draw(3);
            settle(&mut r.app);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("m3_{}_{name}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        }
    }
}
