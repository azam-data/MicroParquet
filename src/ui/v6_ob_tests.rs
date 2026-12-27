//! The four older builder windows on the window guide (docs/v6-old-builders-decisions.md): each stands in the centre at every screen
//! size, its preview shows what the button then saves, and a step that would do nothing or fail cannot be saved.
//! `OB_WRITE_SHOTS=<folder>` writes their pictures, light and dark.

use super::v6_walk_tests::Walk;
use crate::ui::layout_tests::Painted;
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;

const OPEN: &str = "pick $D/alco_deposits.csv\ntap CSV / Parquet\ntap Lock schema & open\n";

fn table(name: &str, dark: bool) -> Walk {
    let mut w = Walk::new(name, dark, std::env::temp_dir());
    w.run(OPEN).expect("a table opens");
    w
}

fn money(alias: &str) -> AggSpec {
    AggSpec { target_col: "Balance".into(), func: AggFunc::Sum, weight_col: None, alias: alias.into(), format_spec: ColumnFormatSpec { fmt_type: MetricFormatType::Auto, decimals: 2 } }
}

fn average_rate() -> AggSpec {
    AggSpec { target_col: "Rate_Pct".into(), func: AggFunc::WeightedAvg, weight_col: Some("Balance".into()), ..money("Average rate") }
}

fn group_step() -> TransformStep {
    TransformStep::GroupByPivot { group_cols: vec!["Product_Code".into()], pivot_col: None, aggs: vec![money("Total"), average_rate()], sort_by_col: None, top_n: None }
}

fn calc_step() -> TransformStep {
    TransformStep::MathFormula { new_col: "Balance half".into(), left_col: "Balance".into(), op: MathOp::Div, right_is_col: false, right_val_or_col: "2".into() }
}

/// The table with an old step, its window open.
fn old_step(w: &mut Walk, step: TransformStep) {
    w.r.app.push_step_to_active_tab(step, false);
    w.run("wait 50\n").expect("the step");
    let i = w.r.app.tabs[w.r.app.active_tab].steps.len() - 1;
    assert!(w.r.app.open_step_editor(i), "the step opens its window");
    w.run("wait 50\nwait 400\nwait 50\n").expect("the preview");
}

fn shows(p: &Painted, text: &str) -> bool {
    p.boxes.iter().any(|(t, _)| t.contains(text))
}

/// The four windows, by the name of their picture.
const WINDOWS: [&str; 5] = ["Chart", "PivotBuilder", "GroupAndSummarise", "ConvertToNewPivot", "CalculatedColumn"];

fn open(w: &mut Walk, name: &str) {
    match name {
        "Chart" => {
            w.r.app.toggle_chart_builder();
            w.r.app.take_chart_builder_request();
        }
        "PivotBuilder" => {
            crate::ui::tests::open_pivot_dialog(&mut w.r.app);
            w.r.draw(2);
            w.r.app.add_pivot_field("Product_Code", crate::ui::pivot_builder::Area::Rows);
            w.r.app.add_pivot_field("Balance", crate::ui::pivot_builder::Area::Values);
        }
        "CalculatedColumn" => old_step(w, calc_step()),
        _ => old_step(w, group_step()),
    }
    w.run("wait 50\nwait 400\nwait 50\n").expect("the window");
    if name == "ConvertToNewPivot" {
        w.act("tap", "Convert to new pivot\u{2026}").expect("the button");
        w.run("wait 50\nwait 400\n").expect("the question");
    }
}

#[test]
fn ob_each_old_builder_stands_in_the_centre_and_inside_the_screen_at_each_size() {
    for name in WINDOWS {
        let mut w = table(&format!("ob_{name}"), false);
        open(&mut w, name);
        for (scale, width, height) in [(1.0, 1920.0, 1040.0), (1.25, 1536.0 / 1.25, 691.0), (1.0, 1024.0, 700.0)] {
            let (ctx, input) = screen(scale, width, height);
            theme::apply_ui_theme(&ctx, false, 1.0);
            (w.r.ctx, w.r.input) = (ctx.clone(), input);
            w.r.draw(6);
            theme::clear_dialog_log(&ctx);
            w.r.draw(1);
            let log = theme::dialog_log(&ctx);
            let (title, d) = log.last().unwrap_or_else(|| panic!("{name} is open"));
            let off = d.window.center() - d.bounds.center();
            assert!(off.length() < 3.0 && d.bounds.expand(1.0).contains_rect(d.window), "{width}x{height} '{title}': {:?} in {:?}", d.window, d.bounds);
            assert!(d.window.width() <= theme::AC_MAX_W + 1.0 && d.window.height() <= theme::AC_MAX_H + 1.0, "{name}: no larger than the guide's large window: {:?}", d.window);
        }
    }
}

#[test]
fn ob_the_calculated_column_preview_is_what_save_makes_and_dividing_by_nothing_is_stopped() {
    let mut w = table("ob_calc", false);
    old_step(&mut w, calc_step());
    let steps = w.r.app.tabs[w.r.app.active_tab].steps.len();
    w.r.app.calc.right_val = "0".into();
    let p = w.r.draw(4);
    assert!(shows(&p, "cannot be divided by 0"), "the window says why");
    w.run("tap Save step\n").expect("a greyed button");
    assert_eq!(w.r.app.active_tool, ActiveToolModal::MathFormula, "the greyed button saves nothing");
    w.r.app.calc.right_val = "10".into();
    w.run("wait 50\nwait 400\nwait 50\nsee 1 new column\ntap Save step\nwait 100\n").expect("the preview, then the button");
    let tab = &w.r.app.tabs[w.r.app.active_tab];
    assert_eq!(tab.steps.len(), steps, "the step is changed, not added: {:?}", tab.steps);
    assert!(matches!(tab.steps[steps - 1].inner(), TransformStep::MathFormula { right_val_or_col, .. } if right_val_or_col == "10"));
}

#[test]
fn ob_group_and_summarise_needs_a_group_and_a_value_and_removes_one_value_at_a_time() {
    let mut w = table("ob_group", false);
    old_step(&mut w, group_step());
    // the preview has the rows the step makes
    let steps = w.r.app.tabs[w.r.app.active_tab].steps.len();
    let products = w.r.app.tabs[w.r.app.active_tab].total_rows;
    let p = w.r.draw(2);
    assert!(shows(&p, "Average rate") && shows(&p, "PREVIEW OF THE RESULT"));
    w.run("tap Remove#1\n").expect("the second value's button");
    assert_eq!(w.r.app.pivot.aggs.iter().map(|a| a.alias.as_str()).collect::<Vec<_>>(), ["Total"], "only the second value is gone");
    // a column that is gone from the table is named, in words
    w.r.app.pivot.group_cols.push(("Zone".into(), true));
    let p = w.r.draw(3);
    assert!(shows(&p, "The table has no column 'Zone'"), "a missing column is named");
    for (_, on) in &mut w.r.app.pivot.group_cols {
        *on = false;
    }
    let p = w.r.draw(3);
    assert!(shows(&p, "Tick at least one column"), "no group: the window says so");
    w.run("tap Save step\n").expect("a greyed button");
    assert_eq!(w.r.app.active_tool, ActiveToolModal::GroupByPivot, "and saves nothing");
    for (c, on) in &mut w.r.app.pivot.group_cols {
        *on = c == "Product_Code";
    }
    w.run("wait 50\nwait 400\nwait 50\ntap Save step\nwait 100\n").expect("the button");
    let tab = &w.r.app.tabs[w.r.app.active_tab];
    assert_eq!((tab.steps.len(), tab.total_rows), (steps, products), "the step is changed, not added: {:?}", tab.steps);
    assert!(matches!(tab.steps[steps - 1].inner(), TransformStep::GroupByPivot { aggs, .. } if aggs.len() == 1));
}

#[test]
fn ob_pictures() {
    let Ok(folder) = std::env::var("OB_WRITE_SHOTS") else { return };
    for (dark, sub) in [(false, "light"), (true, "dark")] {
        for name in WINDOWS {
            let mut w = table(&format!("obshot_{name}_{sub}"), dark);
            w.out = PathBuf::from(&folder).join(sub);
            open(&mut w, name);
            // a window fades in
            w.r.input.time = Some(w.r.input.time.unwrap_or(0.0) + 1.0);
            w.r.draw(3);
            w.act("shot", name).expect("the picture");
        }
    }
}
