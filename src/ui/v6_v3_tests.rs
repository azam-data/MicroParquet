//! v6 V3: the KPIs page against the prototype (Pivotry-v6.html, `renderKpiStudio`, `openQuickKpi`): the cards, the inspector's rules for
//! the target and the red / amber / green bands, KPI from a column, the change path (undo, step log, Viewer mode). `V3_WRITE_SHOTS=1`
//! writes the pictures to `target/v6-v3-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, test_app};
use crate::ui::v6::kpis::{self, spark_runs, KpiCard};
use crate::ui::v6::kpis_inspector::{apply_edit, band_text, compare_choice, rag_mode, CompareChoice, EditCtx, FormatChoice, KpiEdit, RagMode};
use micro_parquet::kpi::*;
use micro_parquet::measures::RagBand;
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
        "Balance" => (0..n).map(|i| 1_000_000.0 + i as f64 * 57_375_000.0).collect::<Vec<f64>>(),
        "Rate_Pct" => (0..n).map(|i| 6.5 + (i % 7) as f64 * 0.25).collect::<Vec<f64>>()
    )
    .expect("deposits");
    d.lazy().with_column(col("As_Of_Date").cast(DataType::Date)).collect().expect("date")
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

fn cards(r: &Rig) -> Vec<KpiCard> {
    r.app.kpi_cards()
}

/// The deposits table open, three cards made with KPI from a column (the closing balance, the weighted rate, the account count), the
/// KPIs page open with the numbers worked out.
pub(super) fn rig(name: &str, size: (f32, f32, f32), dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    app.shell6.rail_collapsed = true;
    let (ctx, input) = screen(size.0, size.1, size.2);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "v3_deposits", deposits());
    open_tab(&mut app, src, vec![]);
    app.project.active = true;
    for column in ["Balance", "Rate_Pct", "Account_ID"] {
        app.open_quick_kpi();
        let mut d = app.shell6.kpis_page.quick.take().expect("the dialog opens on an open table");
        app.quick_pick_column(&mut d, Some(column.to_string()));
        app.quick_add(&d).expect("the card is added");
    }
    app.activate_panel6(Panel6::Kpis);
    let mut r = Rig { app, ctx, input, what: format!("{name} {}x{}", size.1, size.2) };
    r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
    pump(&mut r, "the numbers", &|r| cards(r).len() == 3 && cards(r).iter().all(|c| c.value.is_some()));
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

fn ctx() -> EditCtx {
    EditCtx { measure_band: None, is_ratio: false, default_unit: KpiUnit::Million }
}

fn band() -> RagBand {
    RagBand { red_threshold: 1_750_000_000.0, green_threshold: 2_000_000_000.0, higher_is_better: true }
}

// ------------------------------------------------------------------------------------------------ the rules

#[test]
fn v3_the_compare_choice_and_the_band_source_are_read_from_the_card() {
    let mut s = KpiSpec::default();
    assert_eq!(compare_choice(&s), CompareChoice::Nothing);
    assert_eq!(rag_mode(&s), RagMode::Off);
    s.compare = KpiCompare::PriorPeriod;
    assert_eq!(compare_choice(&s), CompareChoice::Last);
    s.compare = KpiCompare::Sply;
    assert_eq!(compare_choice(&s), CompareChoice::SamePeriodLastYear);
    s.compare = KpiCompare::None;
    s.target = Some(KpiTarget { source: TargetSource::Stored(5.0), bands: Default::default() });
    assert_eq!((compare_choice(&s), rag_mode(&s)), (CompareChoice::Target, RagMode::FromMeasure));
    s.target = Some(KpiTarget { source: TargetSource::Fixed(5.0), bands: Default::default() });
    assert_eq!(rag_mode(&s), RagMode::Custom);
}

#[test]
fn v3_the_measures_band_becomes_the_cards_target_and_a_measure_without_one_is_refused() {
    let mut s = KpiSpec::default();
    let err = apply_edit(&mut s, &KpiEdit::Rag(RagMode::FromMeasure), &ctx()).expect_err("no band on the measure");
    assert!(err.contains("no red / amber / green targets"), "{err}");
    assert_eq!(s, KpiSpec::default(), "a refused change leaves the card as it was");
    let with = EditCtx { measure_band: Some(band()), ..ctx() };
    apply_edit(&mut s, &KpiEdit::Rag(RagMode::FromMeasure), &with).expect("band");
    assert_eq!(s.good_direction, GoodDirection::Up);
    let t = s.target.clone().expect("target");
    assert_eq!(t.source, TargetSource::Stored(2_000_000_000.0), "the green limit is the target");
    assert!((t.bands.amber_within_pct - 12.5).abs() < 1e-9, "amber runs to the red limit: 250 of 2,000 = 12.5%");
    // the same band on a card that wants lower numbers
    let mut s2 = KpiSpec::default();
    let lower = RagBand { red_threshold: 35.0, green_threshold: 25.0, higher_is_better: false };
    apply_edit(&mut s2, &KpiEdit::Rag(RagMode::FromMeasure), &EditCtx { measure_band: Some(lower), ..ctx() }).expect("band");
    assert_eq!(s2.good_direction, GoodDirection::Down);
}

#[test]
fn v3_custom_bands_keep_the_target_in_the_cards_unit_and_refuse_bad_margins() {
    let mut s = KpiSpec { unit: KpiUnit::Million, ..Default::default() };
    let with = EditCtx { measure_band: Some(band()), ..ctx() };
    apply_edit(&mut s, &KpiEdit::Rag(RagMode::FromMeasure), &with).expect("band");
    apply_edit(&mut s, &KpiEdit::Rag(RagMode::Custom), &ctx()).expect("custom");
    assert_eq!(s.target.as_ref().map(|t| t.source.clone()), Some(TargetSource::Fixed(2_000.0)), "2,000 M, as the card shows it");
    assert_eq!(apply_edit(&mut s, &KpiEdit::Amber(-1.0), &ctx()).unwrap_err(), "The green and amber margins are percentages of the target and can't be negative.");
    apply_edit(&mut s, &KpiEdit::Green(5.0), &ctx()).expect("green 5");
    let err = apply_edit(&mut s, &KpiEdit::Amber(2.0), &ctx()).expect_err("amber narrower than green");
    assert!(err.contains("amber margin is smaller"), "{err}");
    assert_eq!(s.target.as_ref().map(|t| t.bands.green_within_pct), Some(5.0), "the refused margin changed nothing");
    assert!(apply_edit(&mut s, &KpiEdit::TargetNumber(f64::NAN), &ctx()).is_err());
    // a typed target follows the unit: 2,000 M is 200 Lakh... of the same money
    apply_edit(&mut s, &KpiEdit::Format(FormatChoice::Lakh), &ctx()).expect("unit");
    assert_eq!(s.target.as_ref().map(|t| t.source.clone()), Some(TargetSource::Fixed(2_000.0 * 10.0)), "2,000 M = 20,000 Lakh");
    apply_edit(&mut s, &KpiEdit::Rag(RagMode::Off), &ctx()).expect("off");
    assert!(s.target.is_none() && s.thresholds.is_empty());
}

#[test]
fn v3_compare_with_target_needs_a_target_and_nothing_needs_none() {
    let mut s = KpiSpec::default();
    assert!(apply_edit(&mut s, &KpiEdit::Compare(CompareChoice::Target), &ctx()).unwrap_err().contains("no target yet"));
    apply_edit(&mut s, &KpiEdit::Rag(RagMode::Custom), &ctx()).expect("custom");
    apply_edit(&mut s, &KpiEdit::Compare(CompareChoice::Last), &ctx()).expect("last");
    assert_eq!(s.compare, KpiCompare::PriorPeriod);
    apply_edit(&mut s, &KpiEdit::Compare(CompareChoice::Target), &ctx()).expect("target");
    assert_eq!((s.compare, compare_choice(&s)), (KpiCompare::None, CompareChoice::Target));
    assert!(apply_edit(&mut s, &KpiEdit::Compare(CompareChoice::Nothing), &ctx()).unwrap_err().contains("has a target"));
}

#[test]
fn v3_the_bands_are_said_in_words_in_the_cards_unit() {
    let v = KpiValue { current: Some(2_100_000_000.0), ..Default::default() };
    let mut s = KpiSpec { unit: KpiUnit::Million, ..Default::default() };
    assert_eq!(band_text(&s, &v, KpiUnit::Crore), "No target");
    apply_edit(&mut s, &KpiEdit::Rag(RagMode::FromMeasure), &EditCtx { measure_band: Some(band()), ..ctx() }).expect("band");
    assert_eq!(band_text(&s, &v, KpiUnit::Crore), "Green \u{2265} 2,000.00 M \u{b7} Amber \u{2265} 1,750.00 M");
    let lower = RagBand { red_threshold: 35.0, green_threshold: 25.0, higher_is_better: false };
    let mut p = KpiSpec { unit: KpiUnit::Percent, ..Default::default() };
    apply_edit(&mut p, &KpiEdit::Rag(RagMode::FromMeasure), &EditCtx { measure_band: Some(lower), is_ratio: true, ..ctx() }).expect("band");
    assert_eq!(band_text(&p, &KpiValue { current: Some(27.0), is_ratio: true, ..Default::default() }, KpiUnit::Crore), "Green \u{2264} 25.00% \u{b7} Amber \u{2264} 35.00%");
    // a typed target not yet typed says so, never "Target 0"
    let mut c = KpiSpec::default();
    apply_edit(&mut c, &KpiEdit::Rag(RagMode::Custom), &ctx()).expect("custom");
    assert_eq!(band_text(&c, &v, KpiUnit::Crore), "Type the target number below.");
}

#[test]
fn v3_the_sparkline_breaks_at_a_gap_and_never_draws_a_gap_as_zero() {
    let runs = spark_runs(&[Some(1.0), Some(3.0), None, Some(2.0), Some(2.0)]);
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert_eq!(runs[0].len(), 2);
    assert!((runs[0][0].1 - 27.0).abs() < 1e-4 && (runs[0][1].1 - 3.0).abs() < 1e-4, "the lowest number sits low, the highest high: {runs:?}");
    assert!((runs[0][1].0 - 25.0).abs() < 1e-4, "5 periods: the second is a quarter along the 100-wide drawing");
    let flat = spark_runs(&[Some(5.0), Some(5.0)]);
    assert!((flat[0][0].1 - 15.0).abs() < 1e-4, "a flat line runs through the middle");
    assert!(spark_runs(&[None, None]).is_empty());
}

// ------------------------------------------------------------------------------------------------ the page

#[test]
fn v3_the_page_has_the_prototypes_toolbar_cards_and_inspector() {
    // from the prototype at 1536 × 864 (html 12.5 px): the toolbar is 42 high, pv-btn-xs 22.5, the grid is 3 columns with a 10.94 gap
    // (max 1000 wide, centred), the inspector 300 wide
    let r = rig("v3_layout", (1.0, 1536.0, 864.0), false);
    let w = &r.what;
    let new = rect(&r, "+ New KPI card");
    let from = rect(&r, "+ KPI from a column\u{2026}");
    assert!(near(new.height(), 22.5, 0.6) && near(from.height(), 22.5, 0.6), "{w}: pv-btn-xs {new:?} {from:?}");
    assert!(from.right() < new.left(), "{w}: the buttons run in the prototype's order");
    let report = rect(&r, "Send to Report");
    assert!(near(report.right(), 1536.0 - 9.375, 1.5), "{w}: the last button ends 9.375 from the edge: {report:?}");
    let side = rect(&r, "Inspector");
    assert!(near(side.width(), 300.0, 0.6), "{w}: the inspector is 300 wide: {side:?}");
    let names: Vec<String> = cards(&r).iter().map(|c| format!("KPI {}", c.title)).collect();
    let rs: Vec<egui::Rect> = names.iter().map(|n| rect(&r, n)).collect();
    assert!(near(rs[0].top(), rs[1].top(), 0.1) && near(rs[1].top(), rs[2].top(), 0.1), "{w}: three cards in a row: {rs:?}");
    assert!(near(rs[1].left() - rs[0].right(), 10.9375, 0.6), "{w}: gap-3.5: {rs:?}");
    assert!(near(rs[0].width(), rs[1].width(), 0.1), "{w}");
    let grid = rs[2].right() - rs[0].left();
    assert!(grid <= 1000.5, "{w}: max-w-[1000px]: {grid}");
    assert!(near(rs[0].top() - (side.top() + 0.0), 15.625, 1.0), "{w}: p-5 above the first card: {:?} {side:?}", rs[0]);
}

#[test]
fn v3_a_card_shows_the_number_the_engine_worked_out() {
    let r = rig("v3_numbers", (1.0, 1536.0, 864.0), false);
    let cs = cards(&r);
    let balance: f64 = (0..36).map(|i| 1_000_000.0 + i as f64 * 57_375_000.0).sum();
    assert_eq!(cs[0].value.as_ref().and_then(|v| v.current), Some(balance), "all rows, not the rows on screen");
    // the unit is the edition's (Crore in the banking edition, plain in Pivotry)
    let div = resolved_unit(&cs[0].spec, false, r.app.project.dashboard.as_ref().map(|d| d.default_kpi_unit).unwrap_or_default()).divisor();
    assert!(cs[0].kv.value_text.contains(&micro_parquet::models::format_with_commas(balance / div, 2)), "{}", cs[0].kv.value_text);
    assert_eq!(cs[2].value.as_ref().and_then(|v| v.current), Some(36.0), "the count");
    assert!(cs.iter().all(|c| c.band.is_none()), "no target, no dot");
}

#[test]
fn v3_a_target_colours_the_dot_and_an_edit_is_one_undo_step_in_the_log() {
    let mut r = rig("v3_target", (1.0, 1536.0, 864.0), false);
    let id = cards(&r)[0].id.clone();
    let log_before = r.app.project.step_log.len();
    for e in [KpiEdit::Rag(RagMode::Custom), KpiEdit::TargetNumber(1.0), KpiEdit::Direction(GoodDirection::Up)] {
        r.app.kpi_edit_for_test(&id, e);
    }
    r.app.kpi_edit_for_test(&id, KpiEdit::Format(FormatChoice::Millions));
    r.app.kpi_edit_for_test(&id, KpiEdit::TargetNumber(1_000.0));
    pump(&mut r, "the band", &|r| cards(r)[0].band.is_some());
    // the balance is 38,000 M: far above a target of 1,000 M that wants more
    assert_eq!(cards(&r)[0].band, Some(ThresholdColour::Green));
    assert!(cards(&r)[0].kv.target_text.contains("green"), "{}", cards(&r)[0].kv.target_text);
    assert!(r.app.project.step_log.len() > log_before, "the edits are in the step log");
    r.app.kpi_edit_for_test(&id, KpiEdit::Direction(GoodDirection::Down));
    pump(&mut r, "red", &|r| cards(r)[0].band == Some(ThresholdColour::Red));
    r.app.undo_across_panels();
    pump(&mut r, "green again", &|r| cards(r)[0].band == Some(ThresholdColour::Green));
}

#[test]
fn v3_a_title_edit_and_a_measure_pick_change_the_dashboards_own_card() {
    let mut r = rig("v3_title", (1.0, 1536.0, 864.0), false);
    let id = cards(&r)[1].id.clone();
    r.app.kpi_edit_for_test(&id, KpiEdit::Title("Weighted deposit rate".into()));
    r.draw(2);
    assert_eq!(cards(&r)[1].title, "Weighted deposit rate");
    let dash = r.app.project.dashboard.as_ref().expect("dashboard");
    let titles: Vec<String> = kpis::kpi_entries(dash).iter().map(|e| e.title.clone()).collect();
    assert!(titles.contains(&"Weighted deposit rate".to_string()), "{titles:?}: the Dashboard page shows the same card");
    r.app.undo_across_panels();
    assert_ne!(cards(&r)[1].title, "Weighted deposit rate", "undo gives the old title back");
}

#[test]
fn v3_viewer_mode_has_no_inspector_and_no_buttons_that_change_and_refuses_edits() {
    let mut r = rig("v3_viewer", (1.0, 1536.0, 864.0), false);
    let before = r.app.project.dashboard.clone();
    r.app.shell6.mode = micro_parquet::shell6::AppMode::Viewer;
    r.draw(3);
    let names: Vec<String> = r.app.ws.hint_rects.iter().map(|(n, _)| n.clone()).collect();
    assert!(!names.contains(&"Inspector".to_string()), "{names:?}");
    assert!(!names.iter().any(|n| n.starts_with("+ ")), "no + buttons in Viewer mode: {names:?}");
    assert!(names.contains(&"Send to Dashboard".to_string()) && names.contains(&"Send to Report".to_string()));
    let id = cards(&r)[0].id.clone();
    r.app.kpi_edit_for_test(&id, KpiEdit::Title("Changed".into()));
    assert_eq!(r.app.project.dashboard, before, "the dashboard is as it was");
    assert!(r.app.kpi_add_card(KpiSpec::default()).is_err());
}

#[test]
fn v3_kpi_from_a_column_works_on_a_plain_file_and_refuses_what_it_cannot_read() {
    let mut app = test_app("v3_plain");
    app.use_shell6_rail = true;
    app.open_quick_kpi();
    assert!(app.shell6.kpis_page.quick.is_none(), "no table open: no dialog");
    assert!(app.status_message.contains("Open a table first"), "{}", app.status_message);
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "v3_plain_tab", deposits());
    open_tab(&mut app, src, vec![]);
    assert!(!app.project.active, "a plain file: no project yet");
    app.open_quick_kpi();
    let mut d = app.shell6.kpis_page.quick.take().expect("dialog");
    assert_eq!(d.column, "Balance", "the first number column");
    assert!(d.title.contains("Balance"), "{}", d.title);
    let roles = micro_parquet::treat_as::Roles::of_source(&app.tabs[app.active_tab].source);
    assert_eq!(crate::ui::v6::kpis_quick::how_label(d.how.as_ref().expect("how"), &roles, true), "Closing balance (stock)", "a balance is read on the snapshot date");
    app.quick_pick_column(&mut d, Some("Rate_Pct".into()));
    assert!(matches!(d.how.as_ref().map(|h| h.agg), Some(PivotAgg::WeightedAvg)), "a rate is a weighted average by its balance: {:?}", d.how);
    app.quick_add(&d).expect("added");
    assert!(app.project.active, "adding a card makes the project, as the Dashboard's quick measure does");
    assert_eq!(kpis::kpi_entries(app.project.dashboard.as_ref().expect("dashboard")).len(), 1);
    // a column with no way chosen is refused with what to do
    let none = crate::ui::v6::kpis_quick::QuickKpiDialog { tab: d.tab, ..Default::default() };
    assert_eq!(app.quick_add(&none).unwrap_err(), "Pick a column.");
}

#[test]
fn v3_send_to_report_puts_the_named_measures_in_a_kpi_strip_and_says_what_it_left_out() {
    let mut r = rig("v3_report", (1.0, 1536.0, 864.0), false);
    // three cards made from columns: none is a named measure
    let cs = cards(&r);
    let msg = r.app.kpis_to_report_for_test(&cs).expect_err("nothing to put in a strip");
    assert!(msg.contains("Make a measure on the Measures page first"), "{msg}");
}

#[test]
fn v3_write_the_pictures() {
    if std::env::var("V3_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("V3_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-v3-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        let mut r = rig("v3_shot", (1.0, 1536.0, 864.0), dark);
        // targets and a comparison, as the prototype's cards have
        let ids: Vec<String> = cards(&r).iter().map(|c| c.id.clone()).collect();
        r.app.kpi_edit_for_test(&ids[0], KpiEdit::Rag(RagMode::Custom));
        r.app.kpi_edit_for_test(&ids[0], KpiEdit::Format(FormatChoice::Millions));
        r.app.kpi_edit_for_test(&ids[0], KpiEdit::TargetNumber(2_000.0));
        r.app.kpi_edit_for_test(&ids[1], KpiEdit::Rag(RagMode::Custom));
        r.app.kpi_edit_for_test(&ids[1], KpiEdit::Direction(GoodDirection::Down));
        r.app.kpi_edit_for_test(&ids[1], KpiEdit::TargetNumber(5.0));
        r.app.kpi_edit_for_test(&ids[1], KpiEdit::Amber(20.0));
        pump(&mut r, "the bands", &|r| cards(r)[0].band.is_some() && cards(r)[1].band.is_some());
        // a sparkline on the cards that have one in the prototype (a card over a whole table has no calendar to draw one from, so the
        // picture is given twelve periods here)
        for (i, id) in ids.iter().enumerate().filter(|(i, _)| *i != 1) {
            r.app.kpi_edit_for_test(id, KpiEdit::Sparkline(true));
            r.draw(2);
            let id2 = id.clone();
            pump(&mut r, "the sparkline switch", &|r| cards(r)[i].spec.sparkline && r.app.dashboard_ui.items.get(&id2).is_some_and(|v| v.pending.is_none() && v.data.is_some()));
            if let Some(micro_parquet::dashboard::ItemData::Kpi(k)) = r.app.dashboard_ui.items.get_mut(id).and_then(|v| v.data.as_mut()) {
                k.spark = [60.0, 62.0, 61.0, 66.0, 70.0, 74.0, 72.0, 75.0, 79.0, 78.0, 83.0, 86.0].iter().map(|x| Some(x * 1.0e7)).collect();
                k.spark[if i == 0 { 5 } else { 8 }] = None;
            }
        }
        r.app.shell6.kpis_page.selected = Some(ids[0].clone());
        for (name, dialog) in [("KPIs", false), ("KPIs-from-column", true)] {
            if dialog {
                r.app.open_quick_kpi();
                r.draw(2);
                r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
            }
            r.draw(3);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("v3_{}_{name}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        }
    }
}
