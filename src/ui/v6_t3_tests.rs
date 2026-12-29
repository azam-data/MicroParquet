//! v6 T3: the Pivots page's Outline layout, total at top or bottom, folding, Repeat Labels, data bars, heatmap, sparklines and
//! per-value "Show Values As", scale and decimals. The numbers are checked against the engine's own; the screen by pressing it.
//! `V6T3_WRITE_SHOTS=1` writes pictures to `target/v6-t3-shots/<edition>/`.

use crate::ui::table::nested_grid::{nested_grid_report, NestedGridReport};
use crate::ui::pivot_builder::Area;
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, test_app};
use crate::ui::v6::pivots;
use crate::ui::v6::pivots_inspector::InspectorAct;
use micro_parquet::models::{PivotDisplay, PivotShowAs, ValueLook};
use micro_parquet::pivot_view::{build_nested, build_page, number_at, NestedKind};
use micro_parquet::shell6::Panel6;
use polars::prelude::{IntoLazy, NamedFrom, Series};

use super::v6_v1_tests::{deposits, pump};

fn spec_of(layout: PivotLayout) -> PivotSpec {
    let value = |field: &str, agg: PivotAgg, weight: Option<&str>| PivotValue { field: field.into(), agg, weight_col: weight.map(str::to_string), time: None, look: Default::default() };
    PivotSpec { rows: vec!["Region".into(), "Segment".into()], values: vec![value("Balance", PivotAgg::Sum, None), value("Rate_Pct", PivotAgg::WeightedAvg, Some("Balance"))], row_totals: true, column_totals: true, layout, ..Default::default() }
}

/// Balance and the balance-weighted rate of the rows `keep` picks, worked out here by hand.
fn by_hand(keep: impl Fn(&str, &str) -> bool) -> (f64, f64) {
    let df = deposits();
    let (mut sum, mut weighted) = (0.0, 0.0);
    for i in 0..df.height() {
        let text = |c: &str| df.column(c).expect("column").str().expect("text").get(i).expect("a value").to_string();
        let num = |c: &str| df.column(c).expect("column").f64().expect("number").get(i).expect("a value");
        if keep(&text("Region"), &text("Segment")) {
            sum += num("Balance");
            weighted += num("Balance") * num("Rate_Pct");
        }
    }
    (sum, weighted / sum)
}

#[test]
fn t3_outline_folding_totals_and_sparklines_keep_the_engines_numbers() {
    let mut spec = spec_of(PivotLayout::Outline);
    spec.display = PivotDisplay { hide_repeats: true, sparklines: true, spark_field: "Segment".into(), ..Default::default() };
    spec.rows = vec!["Region".into()];
    let v = build_page(deposits().lazy(), &spec).expect("view");
    // a sparkline across Segment: each region's balance for each segment, in order
    let at = v.rows.iter().position(|r| r.label == "Dhaka").expect("Dhaka");
    assert_eq!(v.spark_field, "Segment");
    assert_eq!(v.sparks[at], vec![Some(by_hand(|r, s| r == "Dhaka" && s == "Corporate").0).filter(|x| *x > 0.0), Some(by_hand(|r, s| r == "Dhaka" && s == "Retail").0).filter(|x| *x > 0.0)]);

    let mut spec = spec_of(PivotLayout::Outline);
    spec.display.hide_repeats = true;
    let v = build_page(deposits().lazy(), &spec).expect("view");
    assert_eq!(v.label_headers, ["Region", "Segment"]);
    let dhaka = v.rows.iter().position(|r| r.kind == NestedKind::Parent && r.label == "Dhaka").expect("Dhaka's line");
    assert_eq!(v.rows[dhaka].labels, ["Dhaka", ""]);
    assert_eq!(v.rows[dhaka + 1].labels[0], "", "the group's label is written once");
    let cols = v.values.get_columns();
    let (sum, rate) = by_hand(|r, _| r == "Dhaka");
    assert_eq!(number_at(&cols[0], dhaka), Some(sum));
    assert!((number_at(&cols[1], dhaka).expect("rate") - rate).abs() < 1e-9, "a group's rate is balance-weighted over its own rows");
    let largest = ["Dhaka", "Chattogram", "Rajshahi", "Sylhet", "Khulna", "Barishal"].iter().map(|x| by_hand(|r, _| r == *x).0).fold(0.0, f64::max);
    assert_eq!(v.bar_max, largest, "data bars are measured against the largest group");

    // Repeat Labels writes the region on its rows too
    spec.display.hide_repeats = false;
    let v = build_page(deposits().lazy(), &spec).expect("view");
    assert_eq!(v.rows[dhaka + 1].labels[0], "Dhaka");

    // Tabular: the group's line says Subtotal beside its label
    spec.layout = PivotLayout::SideBySide;
    let v = build_page(deposits().lazy(), &spec).expect("view");
    assert_eq!(v.rows[dhaka].labels, ["Dhaka", "Subtotal"]);

    // folded, with the total at the top: the group's line keeps its numbers, its rows are not listed
    spec.layout = PivotLayout::Outline;
    let all = v.rows.len();
    spec.display = PivotDisplay { totals_top: true, collapsed: vec![vec![Some("Dhaka".into())]], ..Default::default() };
    let v = build_page(deposits().lazy(), &spec).expect("view");
    assert_eq!(v.rows.first().map(|r| r.kind), Some(NestedKind::GrandTotal));
    let dhaka = v.rows.iter().position(|r| r.label == "Dhaka").expect("Dhaka");
    assert_eq!(v.rows[dhaka].folded, Some(true));
    assert!(v.rows.get(dhaka + 1).is_none_or(|r| r.level == 0), "nothing under a folded group");
    assert!(v.rows.len() < all);
    assert_eq!(number_at(&v.values.get_columns()[0], dhaka), Some(sum));
    // a file is written with every group open
    let file = build_nested(deposits().lazy(), &spec).expect("file view");
    assert_eq!(file.rows.len(), all);
}

#[test]
fn t3_each_value_has_its_own_show_values_as() {
    let mut spec = spec_of(PivotLayout::Outline);
    spec.values.push(PivotValue { look: ValueLook { show_as: PivotShowAs::PctOfGrandTotal, ..Default::default() }, ..spec.values[0].clone() });
    let v = build_page(deposits().lazy(), &spec).expect("view");
    let names: Vec<&str> = v.values.get_column_names().iter().map(|s| s.as_str()).collect();
    assert_eq!(names, ["Sum of Balance", "W.Avg of Rate_Pct by Balance", "Sum of Balance (% of grand total)"]);
    assert_eq!(v.heads[2].1, "Balance (%GT)");
    let dhaka = v.rows.iter().position(|r| r.label == "Dhaka").expect("Dhaka");
    let cols = v.values.get_columns();
    let share = by_hand(|r, _| r == "Dhaka").0 / by_hand(|_, _| true).0 * 100.0;
    assert!((number_at(&cols[2], dhaka).expect("share") - share).abs() < 1e-9);
    assert_eq!(number_at(&cols[0], dhaka), Some(by_hand(|r, _| r == "Dhaka").0), "the other value stays as it is");
}

/// The deposits with a bucket column, so the pictures' sparklines have something to run across beside two Rows fields.
fn book() -> DataFrame {
    let mut df = deposits();
    let buckets: Vec<&str> = (0..df.height()).map(|i| ["0-30D", "31-90D", "91-180D", "181-365D"][(i * 7 / 3) % 4]).collect();
    df.with_column(Series::new("Bucket".into(), buckets)).expect("bucket");
    df
}

fn rig(name: &str, width: f32, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.dark_mode = dark;
    app.shell6.rail_collapsed = true;
    app.num_format = NumberDisplayFormat::BdtMillion;
    let (ctx, input) = screen(1.0, width, 864.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "deposits", book());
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
    r.app.ws.hint_rects.iter().find(|(n, _)| n == name).map(|(_, x)| *x).unwrap_or_else(|| panic!("{}: no '{name}' in {:?}", r.what, r.app.ws.hint_rects.iter().map(|(n, _)| n).collect::<Vec<_>>()))
}

fn press(r: &mut Rig, name: &str) {
    let at = rect(r, name).center();
    r.click_later(at);
    r.draw(3);
}

/// Presses the last part of the layout switch (the switch is reported as one box, named by its first part).
fn tabular(r: &mut Rig) {
    let b = rect(r, "Compact");
    r.click_later(egui::pos2(b.right() - 20.0, b.center().y));
    r.draw(3);
}

fn spec(r: &Rig) -> PivotSpec {
    r.app.active_pivot().expect("a pivot").1
}

fn report(r: &Rig) -> NestedGridReport {
    nested_grid_report(&r.ctx, r.app.tabs[r.app.active_tab].id).expect("the matrix was drawn")
}

/// Waits until the matrix drawn is the one for the pivot's settings now.
fn settled(r: &mut Rig, what: &str, ready: impl Fn(&NestedGridReport) -> bool) {
    pump(r, what, &|r| r.app.nested_for_display(&r.app.tabs[r.app.active_tab]).is_some_and(|(_, fresh)| fresh));
    r.draw(4);
    let g = report(r);
    assert!(ready(&g), "{what}: {:?}", g.lines.iter().map(|l| l.labels.clone()).collect::<Vec<_>>());
}

fn built(name: &str, width: f32, dark: bool) -> Rig {
    let mut r = rig(name, width, dark);
    let n = r.app.pivot_entries().len();
    press(&mut r, pivots::words::NEW_PIVOT);
    pump(&mut r, "the new pivot", &|r| r.app.pivot_entries().len() == n + 1 && r.app.tabs[r.app.active_tab].cached_slice.height() > 0);
    for (area, field) in [(Area::Rows, "Region"), (Area::Rows, "Segment"), (Area::Values, "Balance"), (Area::Values, "Rate_Pct")] {
        r.app.apply_inspector_act(InspectorAct::Add(area, field.into()));
        crate::ui::tests::settle(&mut r.app);
    }
    settled(&mut r, "the matrix", |g| g.lines.len() > 6);
    r
}

#[test]
fn t3_the_toolbar_buttons_change_what_is_drawn() {
    let mut r = built("t3_toolbar", 1920.0, false);
    // as the prototype starts a new pivot: Outline, labels once, data bars on
    let s = spec(&r);
    assert_eq!((s.layout, s.display.data_bars, s.display.hide_repeats, s.display.heatmap, s.display.sparklines), (PivotLayout::Outline, true, true, false, false));
    let g = report(&r);
    let all = g.lines.len();
    assert_eq!(g.header[0].0, "Region");
    assert_eq!(g.header[1].0, "Segment");
    assert!(g.lines.iter().any(|l| l.bars.iter().any(|(_, share)| (*share - 1.0).abs() < 1e-6)), "the largest group's bar fills its cell");

    // ▾ folds one group; Expand / Collapse All opens it again, then folds every group
    let fold = g.lines[0].fold.expect("a group line");
    r.click_later(fold.center());
    settled(&mut r, "one group folded", |g| g.lines.len() < all);
    press(&mut r, pivots::words::FOLD_ALL);
    settled(&mut r, "all open", |g| g.lines.len() == all);
    press(&mut r, pivots::words::FOLD_ALL);
    settled(&mut r, "all folded", |g| g.lines.len() == 7);
    r.app.undo_steps();
    settled(&mut r, "undo opens them", |g| g.lines.len() == all);

    press(&mut r, pivots::words::TOTALS_BOTTOM);
    settled(&mut r, "total at the top", |g| g.lines[0].labels[0] == "Grand total");
    press(&mut r, pivots::words::REPEAT);
    settled(&mut r, "labels repeated", |g| g.lines[2].labels[0] == g.lines[1].labels[0] && !g.lines[2].labels[0].is_empty());
    press(&mut r, pivots::words::HEAT);
    press(&mut r, pivots::words::BARS);
    settled(&mut r, "no bars", |g| g.lines.iter().all(|l| l.bars.is_empty()));
    assert!(spec(&r).display.heatmap);
    r.app.apply_inspector_act(InspectorAct::Remove(Area::Rows, 1));
    settled(&mut r, "one rows field", |g| g.lines.len() == 7);
    press(&mut r, pivots::words::SPARKS);
    assert_eq!(spec(&r).display.spark_field, "Segment", "a field with a few values is chosen for the line");
    settled(&mut r, "sparklines", |g| g.lines.iter().any(|l| l.spark.len() > 1));

    r.app.apply_inspector_act(InspectorAct::Add(Area::Rows, "Segment".into()));
    settled(&mut r, "two rows fields again", |g| g.lines.len() == all);
    tabular(&mut r);
    settled(&mut r, "tabular", |g| g.lines.iter().any(|l| l.labels.get(1).is_some_and(|x| x == "Subtotal")));
    assert!(rect(&r, "Option Row totals").is_positive(), "the totals switches stay under Options");
}

#[test]
fn t3_value_settings_are_that_values_own_and_a_twin_comes_in_as_a_share() {
    let mut r = built("t3_values", 1920.0, false);
    r.app.apply_inspector_act(InspectorAct::Add(Area::Values, "Balance".into()));
    pump(&mut r, "the twin", &|r| spec(r).values.len() == 3);
    let v = spec(&r).values;
    assert_eq!((v[0].look.show_as, v[2].look.show_as), (PivotShowAs::NoCalculation, PivotShowAs::PctOfGrandTotal));
    settled(&mut r, "three values", |g| g.header.iter().any(|h| h.0 == "Sum of Balance (% of grand total)"));
}

#[test]
fn t3_shots() {
    if std::env::var("V6T3_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("V6T3_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-t3-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&dir).expect("dir");
    for dark in [false, true] {
        let shot = |r: &mut Rig, name: &str| {
            r.draw(3);
            crate::ui::tests::settle(&mut r.app);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("t3_{}_{name}_{dark}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        };
        let mut r = built(&format!("t3_shot_{dark}"), 1920.0, dark);
        r.app.apply_inspector_act(InspectorAct::Add(Area::Values, "Balance".into()));
        pump(&mut r, "the twin", &|r| spec(r).values.len() == 3);
        press(&mut r, pivots::words::SPARKS);
        settled(&mut r, "sparklines", |g| g.lines.iter().any(|l| l.spark.len() > 1));
        shot(&mut r, "outline");
        tabular(&mut r);
        press(&mut r, pivots::words::HEAT);
        settled(&mut r, "tabular", |g| g.lines.iter().any(|l| l.labels.get(1).is_some_and(|x| x == "Subtotal")));
        shot(&mut r, "tabular");
    }
}

/// Tenors down, banks across, one balance: the owner's pivot of 29 Dec 2026, in a window of 1280 x 670 points.
fn banks(name: &str, rows: &[&str], layout: PivotLayout, dark: bool) -> Rig {
    let mut df = deposits();
    let n = df.height();
    df.with_column(Series::new("Term Period".into(), (0..n).map(|i| ["1M", "3M", "6M", "1Y", "100D", "2Y"][i % 6]).collect::<Vec<_>>())).expect("term");
    df.with_column(Series::new("Bank".into(), (0..n).map(|i| ["Conventional", "Islamic", "Offshore"][(i / 6) % 3]).collect::<Vec<_>>())).expect("bank");
    // as long a heading as "Balance (Closing balance)"
    df.rename("Balance", "Balance of deposits".into()).expect("rename");
    let mut app = test_app(name);
    app.dark_mode = dark;
    app.shell6.rail_collapsed = true;
    app.num_format = NumberDisplayFormat::BdtCrore;
    let (ctx, input) = screen(1.5, 1280.0, 670.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "fdr", df);
    let spec = PivotSpec {
        rows: rows.iter().map(|s| s.to_string()).collect(),
        columns: vec!["Bank".into()],
        values: vec![PivotValue { field: "Balance of deposits".into(), agg: PivotAgg::Sum, ..Default::default() }],
        row_totals: true,
        column_totals: true,
        layout,
        display: PivotDisplay { data_bars: true, hide_repeats: true, ..Default::default() },
        ..Default::default()
    };
    let t = open_tab(&mut app, src, vec![TransformStep::from_pivot_spec(spec)]);
    app.tabs[t].title = "Pivot 1".into();
    app.active_tab = t;
    app.project.active = true;
    app.activate_panel6(Panel6::Pivots);
    let mut r = Rig { app, ctx, input, what: name.to_string() };
    r.input.time = Some(1.0);
    settled(&mut r, "the matrix", |g| g.lines.len() > 5);
    r
}

fn compact() -> PivotLayout {
    PivotLayout::Nested { blank_line_after_group: false }
}

/// The matrix's outer width and what each line's labels say.
fn shape(r: &Rig) -> (f32, Vec<Vec<String>>) {
    let g = report(r);
    let right = g.header.last().expect("headings").1.right();
    (right - g.header[0].1.left(), g.lines.iter().map(|l| l.labels.clone()).collect())
}

#[test]
fn t3_columns_fit_their_contents_so_every_bank_shows_at_once() {
    for layout in [compact(), PivotLayout::Outline, PivotLayout::SideBySide] {
        let r = banks("t3_fit", &["Term Period"], layout, false);
        let g = report(&r);
        let card = rect(&r, "Pivot matrix");
        assert_eq!(g.header.len(), 5, "the tenor, three banks and the total");
        let last = g.header.last().expect("headings").1;
        assert!(last.right() <= card.right(), "{layout:?}: the last column {last:?} is inside the card {card:?}");
        // "Balance of deposits (Sum)" is about 120 points at the heading's size, the padding 19
        for (name, cell) in &g.header[1..] {
            assert!(cell.width() < 150.0, "{layout:?}: {name} is {} wide", cell.width());
        }
        let frame = g.frame.expect("the frame");
        assert!((frame.right() - last.right()).abs() < 4.0, "{layout:?}: the frame ends with the last column: {frame:?} {last:?}");
        // and nothing is cut: every number ends inside its padding and starts after the cell does
        for l in &g.lines {
            for ((name, text), (_, cell)) in l.cells.iter().zip(&g.header[1..]) {
                assert!(text.left() >= cell.left() + theme::PIV_CELL_PAD - 1.0 && text.right() <= cell.right(), "{layout:?}: {name} {text:?} in {cell:?}");
            }
        }
    }
}

#[test]
fn t3_a_total_far_down_the_pivot_is_never_cut() {
    let n = 160usize;
    let df = polars::prelude::df!("Account" => (0..n).map(|i| format!("A{i:03}")).collect::<Vec<_>>(), "Bal" => (0..n).map(|i| 90_000_000.0 + i as f64).collect::<Vec<f64>>()).expect("accounts");
    let mut app = test_app("t3_long");
    app.num_format = NumberDisplayFormat::Raw;
    let (ctx, input) = screen(1.0, 1280.0, 670.0);
    theme::apply_ui_theme(&ctx, false, 1.0);
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "accounts", df);
    let value = PivotValue { field: "Bal".into(), agg: PivotAgg::Sum, ..Default::default() };
    let spec = PivotSpec { rows: vec!["Account".into()], values: vec![value], column_totals: true, layout: compact(), ..Default::default() };
    app.active_tab = open_tab(&mut app, src, vec![TransformStep::from_pivot_spec(spec)]);
    app.project.active = true;
    app.activate_panel6(Panel6::Pivots);
    let mut r = Rig { app, ctx, input, what: "t3_long".into() };
    r.input.time = Some(1.0);
    settled(&mut r, "the matrix", |g| g.lines.len() > 5);
    let tab = &r.app.tabs[r.app.active_tab];
    let (view, _) = r.app.nested_for_display(tab).expect("the view");
    assert_eq!(view.rows.len(), n + 1);
    let total = micro_parquet::models::grid_cell_text(&view.values.get_columns()[0], n, &tab.col_formats, r.app.num_format, r.app.global_decimals).expect("the total");
    let need = r.ctx.fonts_mut(|f| f.layout_no_wrap(total.clone(), egui::FontId::new(theme::PIV_TEXT, theme::family_mono_semibold()), egui::Color32::WHITE).size().x);
    let cell = report(&r).header[1].1;
    assert!(cell.width() >= need + 2.0 * theme::PIV_CELL_PAD, "'{total}' needs {need}, the column is {}", cell.width());
}

#[test]
fn t3_the_layouts_differ_with_two_rows_fields_and_widths_follow_a_change() {
    let rows = ["Term Period", "Segment"];
    let mut r = banks("t3_layouts", &rows, PivotLayout::Outline, false);
    let (outline_w, outline) = shape(&r);
    r.app.set_pivot_layout(compact());
    settled(&mut r, "compact", |g| g.lines[0].labels.len() == 1);
    let (compact_w, compact_labels) = shape(&r);
    assert!(compact_w < outline_w - 40.0, "one label column, not two: {compact_w} against {outline_w}");
    assert_eq!(compact_labels.len(), outline.len(), "the same lines");
    tabular(&mut r);
    settled(&mut r, "tabular", |g| g.lines[0].labels == ["1M", "Subtotal"] || g.lines[0].labels.get(1).is_some_and(|x| x == "Subtotal"));
    // a shorter heading makes its column narrower again; egui remembers a table's widths
    let before = report(&r).header[2].1.width();
    r.app.apply_inspector_act(InspectorAct::Remove(Area::Values, 0));
    crate::ui::tests::settle(&mut r.app);
    r.app.apply_inspector_act(InspectorAct::Add(Area::Values, "Rate_Pct".into()));
    settled(&mut r, "a rate", |g| g.header.len() == 6);
    let after = report(&r).header[2].1.width();
    assert!(after < before - 10.0, "{before} then {after}");
}

#[test]
fn t3_fit_shots() {
    if std::env::var("V6T3_WRITE_SHOTS").is_err() {
        return;
    }
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-t3-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&dir).expect("dir");
    let py = crate::ui::ds0_harness::python_bin().expect("V6T3_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let cases: [(&str, &[&str]); 2] = [("one", &["Term Period"]), ("two", &["Term Period", "Segment"])];
    for dark in [false, true] {
        for (fields, rows) in cases {
            for (name, layout) in [("compact", compact()), ("outline", PivotLayout::Outline), ("tabular", PivotLayout::SideBySide)] {
                let mut r = banks("t3_fit_shot", rows, layout, dark);
                let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
                let json = std::env::temp_dir().join(format!("t3fit_{}.json", std::process::id()));
                crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
                let png = dir.join(format!("fit-{fields}-{name}{}.png", if dark { "-dark" } else { "" }));
                let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
                let _ = std::fs::remove_file(&json);
                assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
            }
        }
    }
}
