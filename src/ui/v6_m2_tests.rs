//! v6 M2: the Measures page against the prototype (Pivotry-v6.html, `renderMeasuresWorkspace`), the average balance across dates,
//! the value formats, and fields and measures in Ctrl+K. `M2_WRITE_SHOTS=1` writes the pictures to `target/v6-m2-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::shell6::MeasuresAction;
use crate::ui::tests::{settle, test_app};
use micro_parquet::formula_measures::{eval_measure, EvalValue, FormulaEngine, MeasureRun};
use micro_parquet::measures::{format_measure_value, AcrossDates, MeasureKind, MeasureMeta, RagBand, ScaleUnit, TimePreset, ValueFormat};
use micro_parquet::model::SavedFormulaMeasure;
use micro_parquet::shell6::Panel6;
use polars::prelude::{col, df, DataType, IntoLazy};
use std::collections::BTreeMap;

fn days(d: u32) -> i32 {
    let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).expect("epoch");
    (chrono::NaiveDate::from_ymd_opt(2026, 12, d).expect("day") - epoch).num_days() as i32
}

/// Three days of balances: Dhaka every day, Chattogram from the second day (so the first day it has no row, a balance of 0).
fn daily() -> DataFrame {
    let d = df!(
        "Report Date" => [days(1), days(2), days(2), days(3), days(3)],
        "Branch" => ["Dhaka", "Dhaka", "Ctg", "Dhaka", "Ctg"],
        "Balance" => [100.0, 110.0, 50.0, 120.0, 70.0],
        "Rate" => [9.0, 9.5, 8.0, 10.0, 7.5]
    )
    .expect("frame");
    d.lazy().with_column(col("Report Date").cast(DataType::Date)).collect().expect("date")
}

fn stock(across: AcrossDates) -> MeasureMeta {
    MeasureMeta { kind: MeasureKind::Stock, across_dates: across, ..Default::default() }
}

fn engine_of(list: &[(&str, &str)]) -> FormulaEngine {
    let mut e = FormulaEngine::new();
    for (n, f) in list {
        e.define(n.to_string(), f).expect("formula");
    }
    e
}

fn number(v: EvalValue) -> f64 {
    v.as_number().unwrap_or_else(|| panic!("a number, not {v:?}"))
}

// ------------------------------------------------------------------------------------------------ the engine

#[test]
fn m2_an_average_balance_is_the_daily_balances_added_up_over_the_number_of_dates() {
    let df = daily();
    let mut engine = engine_of(&[("Avg", "SUM(Balance)"), ("Close", "SUM(Balance)"), ("Dhaka avg", "CALCULATE(SUM(Balance), Branch = \"Dhaka\")"), ("Ctg avg", "CALCULATE(SUM(Balance), Branch = \"Ctg\")")]);
    let metas: BTreeMap<String, MeasureMeta> = [("Avg", stock(AcrossDates::Average)), ("Close", stock(AcrossDates::Closing)), ("Dhaka avg", stock(AcrossDates::Average)), ("Ctg avg", stock(AcrossDates::Average))].into_iter().map(|(n, m)| (n.to_string(), m)).collect();
    // daily totals 100, 160, 190: average 150, closing 190
    let (v, cut) = eval_measure(&mut engine, &df, "Avg", &metas).expect("average");
    assert_eq!(number(v), 150.0);
    let cut = cut.expect("a stock reads dates");
    assert_eq!(cut.average_of, Some(3));
    assert!(cut.words().contains("divided by its 3 dates"), "{}", cut.words());
    assert_eq!(number(eval_measure(&mut engine, &df, "Close", &metas).expect("closing").0), 190.0);
    // Chattogram had no row on the first day: that day counts as 0, so (0 + 50 + 70) / 3
    assert_eq!(number(eval_measure(&mut engine, &df, "Dhaka avg", &metas).expect("dhaka").0), 110.0);
    assert_eq!(number(eval_measure(&mut engine, &df, "Ctg avg", &metas).expect("ctg").0), 40.0);
}

#[test]
fn m2_the_pivot_and_kpi_path_gives_the_same_average_as_the_measures_page() {
    let df = daily();
    let list = vec![SavedFormulaMeasure { name: "Avg".into(), formula: "SUM(Balance)".into(), meta: stock(AcrossDates::Average) }];
    micro_parquet::formula_measures::with_measures_scope(Some(std::sync::Arc::new(list)), || {
        let mut run = MeasureRun::new("Avg", df.clone(), "").expect("run");
        assert_eq!(number(run.at(&micro_parquet::formula_measures::FilterContext::new()).expect("whole")), 150.0);
        let mut ctx = micro_parquet::formula_measures::FilterContext::new();
        ctx.insert("Branch".into(), "Ctg".into());
        assert_eq!(number(run.at(&ctx).expect("Ctg cell")), 40.0, "a pivot cell is the cell's daily balances over every date");
    });
}

#[test]
fn m2_an_average_of_a_formula_that_does_not_add_up_is_refused_never_averaged_wrongly() {
    let df = daily();
    let mut engine = engine_of(&[("Rate avg", "WAVG(Rate, Balance)"), ("Share", "DIVIDE(SUM(Balance), 2)"), ("Ratio", "DIVIDE(SUM(Balance), SUM(Rate))"), ("Twice", "SUM(Balance) * 2 - COUNT(Branch)"), ("Uses close", "[Close] + 0 * SUM(Balance)"), ("Close", "SUM(Balance)")]);
    let mut metas: BTreeMap<String, MeasureMeta> = ["Rate avg", "Share", "Ratio", "Twice", "Uses close"].iter().map(|n| (n.to_string(), stock(AcrossDates::Average))).collect();
    metas.insert("Close".into(), stock(AcrossDates::Closing));
    let err = eval_measure(&mut engine, &df, "Rate avg", &metas).expect_err("a weighted rate");
    assert!(format!("{err:#}").contains("works only for a formula that adds up"), "{err:#}");
    assert!(eval_measure(&mut engine, &df, "Ratio", &metas).is_err(), "a ratio of two sums");
    // a number times or over a sum still adds up
    assert_eq!(number(eval_measure(&mut engine, &df, "Share", &metas).expect("sum / 2").0), 75.0);
    // daily (2 × total − rows): 200 − 1, 320 − 2, 380 − 2 → 895 / 3
    assert!((number(eval_measure(&mut engine, &df, "Twice", &metas).expect("adds up").0) - 895.0 / 3.0).abs() < 1e-9);
    let err = eval_measure(&mut engine, &df, "Uses close", &metas).expect_err("mixed");
    assert!(format!("{err:#}").contains("Set both to the same choice under Across dates"), "{err:#}");
}

#[test]
fn m2_values_show_in_the_measures_format_decimals_and_unit() {
    let m = |format, decimals, scale| MeasureMeta { format, decimals, scale, ..Default::default() };
    let million = Some(micro_parquet::numfmt::SCALE_MILLION);
    assert_eq!(format_measure_value(2_099_558_191.43, &m(ValueFormat::Currency, 2, ScaleUnit::Auto), million), "2,099.56 M");
    assert_eq!(format_measure_value(2_099_558_191.43, &m(ValueFormat::Currency, 2, ScaleUnit::None), million), "2,099,558,191.43");
    assert_eq!(format_measure_value(2_099_558_191.43, &m(ValueFormat::Currency, 2, ScaleUnit::Auto), None), "2,099,558,191.43", "plain numbers in the app");
    // a rate is stored in percent: never multiplied by 100
    assert_eq!(format_measure_value(7.904, &m(ValueFormat::Percent, 2, ScaleUnit::None), million), "7.90%");
    assert_eq!(format_measure_value(36.4, &m(ValueFormat::Integer, 2, ScaleUnit::None), million), "36");
    assert_eq!(format_measure_value(92.456, &m(ValueFormat::Number, 0, ScaleUnit::Auto), million), "92", "a number is never scaled");
    assert_eq!(format_measure_value(f64::NAN, &m(ValueFormat::Number, 2, ScaleUnit::None), None), micro_parquet::numfmt::NO_NUMBER);
    assert_eq!(MeasureMeta::default().decimals, 2, "a new measure shows 2 decimals, as the prototype's");
}

// ------------------------------------------------------------------------------------------------ the page in the app

fn parquet(app: &MicroParquetApp, name: &str, mut df: DataFrame) -> TabSource {
    let path = app.paths.temp_dir.join(format!("{name}.parquet"));
    std::fs::create_dir_all(&app.paths.temp_dir).expect("temp");
    polars::prelude::ParquetWriter::new(std::fs::File::create(&path).expect("file")).finish(&mut df).expect("parquet");
    TabSource::SingleFile { path, is_parquet: true, config: IngestionConfig::default() }
}

/// The prototype's 36 deposit accounts on one date (balances 1,000,000 + i × 57,375,000, rates 6.5 to 8%).
fn deposits() -> DataFrame {
    let n = 36usize;
    let d = df!(
        "Account_ID" => (0..n).map(|i| format!("AC{:05}", i + 1)).collect::<Vec<_>>(),
        "As_Of_Date" => vec![days(18); n],
        "Branch_Code" => (0..n).map(|i| format!("B0{}", i % 8 + 1)).collect::<Vec<_>>(),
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

/// The prototype's measures over the deposits, the Measures page open, the list's values worked out.
fn rig(name: &str, size: (f32, f32, f32), dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    app.shell6.rail_collapsed = true;
    app.num_format = NumberDisplayFormat::BdtMillion;
    let (ctx, input) = screen(size.0, size.1, size.2);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let src = parquet(&app, "alco_deposits", deposits());
    app.create_tab_from_source("alco_deposits".into(), src, Vec::new(), std::collections::HashMap::new());
    let mut r = Rig { app, ctx, input, what: format!("{name} {}x{}", size.1, size.2) };
    pump(&mut r, "the table", &|r| r.app.tabs.first().is_some_and(|t| t.cached_slice.height() > 0));
    r.app.project.active = true;
    let band = RagBand { red_threshold: 1_750_000_000.0, green_threshold: 2_000_000_000.0, higher_is_better: true };
    r.app.project.model.formula_measures = vec![
        SavedFormulaMeasure {
            name: "Total_Balance".into(),
            formula: "SUM(Balance)".into(),
            meta: MeasureMeta { folder: Some("Deposits".into()), kind: MeasureKind::Stock, format: ValueFormat::Currency, scale: ScaleUnit::Auto, time_presets: vec![TimePreset::Mtd, TimePreset::Qtd, TimePreset::Ytd], target_band: Some(band), ..Default::default() },
        },
        SavedFormulaMeasure {
            name: "WAVG_Rate_Pct".into(),
            formula: "WAVG(Rate_Pct, Balance)".into(),
            meta: MeasureMeta { folder: Some("Pricing".into()), kind: MeasureKind::Ratio, format: ValueFormat::Percent, time_presets: vec![TimePreset::Mtd, TimePreset::Sply], ..Default::default() },
        },
        SavedFormulaMeasure {
            name: "Account_Count".into(),
            formula: "COUNT(Account_ID)".into(),
            meta: MeasureMeta { folder: Some("Deposits".into()), kind: MeasureKind::Stock, format: ValueFormat::Integer, decimals: 0, time_presets: vec![TimePreset::Mtd], ..Default::default() },
        },
    ];
    r.app.activate_panel6(Panel6::Measures);
    // the prototype opens Total_Balance
    let list = r.app.project.model.measure_list();
    r.app.shell6.load_measure_draft(list.iter().find(|e| e.name == "Total_Balance"));
    r.draw(2);
    pump(&mut r, "the list's values", &|r| r.app.shell6.measures_page.values.len() == 3);
    r.draw(3);
    r
}

fn rect(r: &Rig, name: &str) -> egui::Rect {
    let rs = &r.app.shell6.measures_page.rects;
    rs.iter().find(|(n, _)| n == name).map(|(_, x)| *x).unwrap_or_else(|| panic!("{}: no '{name}' in {:?}", r.what, rs.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()))
}

fn near(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn m2_the_page_has_the_prototypes_list_and_card_sizes() {
    // measured in the prototype at 1536 × 864 (html 12.5 px): list 290 px from x 48, items 52.9 px, card 780 px at x 547, inputs 30.1 px
    let r = rig("m2_layout", (1.0, 1536.0, 864.0), false);
    let w = &r.what;
    let list = rect(&r, "List");
    assert!(near(list.width(), 290.0, 0.5), "{w}: {list:?}");
    // by folder, then name: Account_Count, Total_Balance (Deposits), WAVG_Rate_Pct (Pricing)
    let item = rect(&r, "Item Account_Count");
    assert!(near(item.height(), 52.9, 0.3) && near(item.width(), 277.5, 1.2), "{w}: {item:?}");
    assert!(near(item.top() - list.top(), 119.0 - 38.0, 1.0), "{w}: the first item under the head: {item:?}");
    let next = rect(&r, "Item Total_Balance");
    assert!(near(next.top() - item.bottom(), 3.125, 0.3), "{w}: items 3.125 px apart");
    assert!(near(rect(&r, "New").height(), 22.5, 0.6), "{w}: pv-btn-xs");
    assert!(near(rect(&r, "Search").height(), 26.25, 0.3), "{w}");
    let card = rect(&r, "Card");
    assert!(near(card.width(), 780.0, 0.5), "{w}: {card:?}");
    assert!(near(card.left() - list.right(), (1536.0 - list.right() - 780.0) / 2.0, 1.0), "{w}: the card is centred");
    assert!(near(rect(&r, "Name").height(), 30.125, 0.3) && near(rect(&r, "Format").height(), 30.125, 0.3), "{w}");
    assert!(near(rect(&r, "Formula").height(), 102.0, 0.3) && near(rect(&r, "Formula").width(), 740.5, 1.2), "{w}");
    assert!(near(rect(&r, "Test live").height(), 22.5, 0.6), "{w}");
    assert!(near(rect(&r, "Name").top() - card.top(), 96.1 - 56.8, 1.0), "{w}: the name box sits under its label");
    for name in ["Kind Stock", "Kind Flow", "Kind Ratio", "Across dates", "Preset MTD", "Preset Rolling 12M", "Targets", "Green Target", "Amber Warning", "Save measure", "How is this worked out?"] {
        rect(&r, name);
    }
    // at the office laptop's size nothing runs off the window
    let r = rig("m2_small", (1.25, 1229.0, 820.0), false);
    let screen = r.ctx.screen_rect();
    assert!(rect(&r, "Card").right() <= screen.right() && rect(&r, "Live value").right() <= screen.right(), "{}", r.what);
}

#[test]
fn m2_the_list_shows_each_measures_value_folder_and_presets_and_the_search_keeps_name_or_folder() {
    let mut r = rig("m2_list", (1.0, 1536.0, 864.0), false);
    let p = &r.app.shell6.measures_page;
    let total: f64 = (0..36).map(|i| 1_000_000.0 + i as f64 * 57_375_000.0).sum();
    assert_eq!(p.values.get("Total_Balance").copied(), Some(total), "the engine's sum of every row");
    assert_eq!(p.values.get("Account_Count").copied(), Some(36.0));
    let list = r.app.project.model.measure_list();
    let tb = list.iter().find(|e| e.name == "Total_Balance").expect("listed");
    assert_eq!(crate::ui::v6::measures::item_line(tb), "Deposits \u{b7} MTD, QTD, YTD");
    assert_eq!(format_measure_value(total, &tb.meta, NumberDisplayFormat::BdtMillion.scale()), "36,182.25 M");
    r.app.shell6.load_measure_draft(None);
    r.app.shell6.measures_page.new_draft = false;
    r.draw(2);
    assert_eq!(r.app.shell6.measure_selected.as_deref(), Some(list[0].name.as_str()), "with nothing open, the first measure is, as in the prototype");
    let names = |q: &str| crate::ui::v6::measures::filtered(&list, q).iter().map(|e| e.name.clone()).collect::<Vec<_>>();
    assert_eq!(names("pricing"), vec!["WAVG_Rate_Pct".to_string()], "the folder");
    assert_eq!(names("COUNT"), vec!["Account_Count".to_string()], "the name, any case");
    // ＋ New opens an empty measure and keeps it open
    let b = rect(&r, "New");
    r.click_later(b.center());
    assert_eq!(r.app.shell6.measure_selected, None);
    assert!(r.app.shell6.formula_name.is_empty() && r.app.shell6.measures_page.new_draft);
    r.draw(2);
    assert_eq!(r.app.shell6.measure_selected, None, "the first measure is not picked again by itself");
}

#[test]
fn m2_picking_average_balance_and_saving_goes_through_the_change_path_and_undoes() {
    let mut r = rig("m2_save", (1.0, 1536.0, 864.0), false);
    let list = r.app.project.model.measure_list();
    let tb = list.iter().find(|e| e.name == "Total_Balance").expect("listed").clone();
    r.app.shell6.load_measure_draft(Some(&tb));
    r.draw(2);
    // the Across dates list, then "Average balance"
    let a = rect(&r, "Across dates");
    r.click_later(a.center());
    let shapes = r.draw(2);
    let pos = shapes.boxes.iter().filter(|(t, _)| t == "Average balance").map(|(_, b)| b.center()).last().expect("the list is open");
    r.click_later(pos);
    assert_eq!(r.app.shell6.draft_measure.across_dates, AcrossDates::Average);
    r.app.shell6.measures_page.decimals_text = "1".into();
    let s = rect(&r, "Save measure");
    r.click_later(s.center());
    let saved = r.app.project.model.formula_measures.iter().find(|f| f.name == "Total_Balance").expect("saved").meta.clone();
    assert_eq!((saved.across_dates, saved.decimals), (AcrossDates::Average, 1));
    let log: Vec<String> = r.app.project.step_log.iter().map(|l| l.change.clone()).collect();
    assert!(log.iter().any(|l| l.contains("Save measure [Total_Balance]")), "logged: {log:?}");
    r.app.undo_or_redo(false);
    let back = r.app.project.model.formula_measures.iter().find(|f| f.name == "Total_Balance").expect("there").meta.clone();
    assert_eq!(back.across_dates, AcrossDates::Closing, "undo puts the closing balance back");
}

#[test]
fn m2_the_explanation_of_an_average_balance_says_it_divides_by_the_dates() {
    let mut r = rig("m2_explain", (1.0, 1536.0, 864.0), false);
    let src = parquet(&r.app, "daily", daily());
    r.app.create_tab_from_source("daily".into(), src, Vec::new(), std::collections::HashMap::new());
    pump(&mut r, "the second table", &|r| r.app.tabs.len() == 2 && r.app.tabs[1].cached_slice.height() > 0);
    r.app.active_tab = 1;
    r.app.project.model.formula_measures.push(SavedFormulaMeasure { name: "Avg balance".into(), formula: "SUM(Balance)".into(), meta: stock(AcrossDates::Average) });
    r.app.shell6.explain_for = "Avg balance".into();
    r.app.apply_measures_action(MeasuresAction::Explain("Avg balance".into())).expect("starts");
    pump(&mut r, "the explanation", &|r| r.app.shell6.measure_explain.is_some());
    let x = r.app.shell6.measure_explain.clone().expect("done").expect("worked out");
    assert_eq!(x.value.as_number(), Some(150.0));
    let last = x.lines.last().expect("a line");
    assert!(last.text.starts_with("Divided by the 3 dates") && last.value == "150.00", "{last:?}");
}

#[test]
fn m2_fields_and_measures_are_found_with_ctrl_k_and_open_where_they_live() {
    let mut r = rig("m2_palette", (1.0, 1536.0, 864.0), false);
    let src = parquet(&r.app, "branch_master", df!("Branch_Code" => ["B01"], "Region" => ["Dhaka"]).expect("frame"));
    r.app.create_tab_from_source("branch_master".into(), src, Vec::new(), std::collections::HashMap::new());
    pump(&mut r, "the second table", &|r| r.app.tabs.len() == 2 && r.app.tabs[1].cached_slice.height() > 0);
    r.app.active_tab = 0;
    let rows = r.app.palette_rows();
    let has = |g: &str, l: &str| rows.iter().any(|(gg, ll)| gg == g && ll == l);
    assert!(has("Measure", "Total_Balance") && has("Measure", "WAVG_Rate_Pct"), "every measure");
    assert!(has("Field", "branch_master \u{b7} Region"), "the fields of the other tables");
    assert!(has("Column", "Column: Balance"), "the open table's columns, as before");
    r.app.activate_panel6(Panel6::Home);
    r.app.open_palette_measure("WAVG_Rate_Pct");
    assert_eq!(r.app.shell6.active_panel, Panel6::Measures);
    assert_eq!(r.app.shell6.measure_selected.as_deref(), Some("WAVG_Rate_Pct"));
    r.app.open_palette_field(r.app.tabs[1].id, "Region");
    assert_eq!((r.app.shell6.active_panel, r.app.active_tab), (Panel6::Data, 1));
    assert_eq!(r.app.selected_column.as_deref(), Some("Region"));
}

// ------------------------------------------------------------------------------------------------ pictures

#[test]
fn m2_write_the_pictures() {
    if std::env::var("M2_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("M2_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-m2-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    let write = |r: &mut Rig, name: &str, dark: bool| {
        settle(&mut r.app);
        let out = r.ctx.run(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("m2_{}_{name}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    };
    for dark in [false, true] {
        let mut r = rig("m2_shot", (1.0, 1536.0, 864.0), dark);
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
        r.draw(3);
        write(&mut r, "Measures", dark);
        let s = rect(&r, "How is this worked out?");
        r.click_later(s.center());
        pump(&mut r, "the explanation", &|r| r.app.shell6.measure_explain.is_some());
        r.draw(3);
        write(&mut r, "Measures-explain", dark);
    }
}

// ------------------------------------------------------------------------------------------------ "Treat as" (from D2)

#[test]
fn m2_treat_as_decides_rate_and_balance_in_pivots_kpi_cards_shelves_and_measures() {
    use micro_parquet::kpi::{quick_default, quick_measure};
    use micro_parquet::models::{ColumnSchemaConfig, PivotAgg};
    use micro_parquet::shell6::{shelf_default_value, ShelfField};
    use micro_parquet::treat_as::{Roles, TreatAs};
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
    let numeric = s(&["Pricing", "Exposure", "Balance Fc", "Crirte"]);
    let dates = s(&["Report Date"]);
    let none = Roles::default();
    let roles = Roles::from_pairs([("Pricing".into(), TreatAs::Rate), ("Exposure".into(), TreatAs::Balance), ("Balance Fc".into(), TreatAs::Plain), ("Crirte".into(), TreatAs::Plain)]);
    let how = |v: micro_parquet::models::PivotValue| (v.agg, v.weight_col);

    // KPI card: with no choice the name decides, as before; with a choice the choice decides
    assert_eq!(how(quick_default("Pricing", true, &numeric, &none)), (PivotAgg::Sum, None));
    assert_eq!(how(quick_default("Crirte", true, &numeric, &none)), (PivotAgg::WeightedAvg, Some("Balance Fc".into())));
    assert_eq!(how(quick_default("Pricing", true, &numeric, &roles)), (PivotAgg::WeightedAvg, Some("Exposure".into())), "Rate % = weighted by the column marked Balance");
    assert_eq!(how(quick_default("Crirte", true, &numeric, &roles)), (PivotAgg::Sum, None), "a rate-like name marked Plain adds up");
    let exposure = quick_default("Exposure", true, &numeric, &roles);
    assert_eq!(quick_measure(exposure.clone(), &dates, &roles).expect("balance").closing_on.as_deref(), Some("Report Date"), "a column marked Balance closes on the last date");
    assert_eq!(quick_measure(exposure, &dates, &none).expect("plain").closing_on, None);

    // shelves
    let weight = micro_parquet::measures::rate_weight_column(&numeric, None, "Pricing", &roles);
    let pricing = ShelfField { name: "Pricing".into(), number: true, weight, chosen: roles.chosen("Pricing"), ..Default::default() };
    assert_eq!(how(shelf_default_value(&pricing)), (PivotAgg::WeightedAvg, Some("Exposure".into())));
    let crirte = ShelfField { name: "Crirte".into(), number: true, weight: Some("Exposure".into()), chosen: Some(TreatAs::Plain), ..Default::default() };
    assert_eq!(how(shelf_default_value(&crirte)), (PivotAgg::Sum, None));
    let marked_plain = ShelfField { name: "Balance Fc".into(), number: true, chosen: Some(TreatAs::Plain), ..Default::default() };
    assert!(!marked_plain.looks_like_balance(), "a balance-like name marked Plain is not a balance");

    // the choices come from the tab's schema (a dropped column has none; a renamed one goes by its new name)
    let col = |name: &str, rename: Option<&str>, t: TreatAs, drop: bool| ColumnSchemaConfig { name: name.into(), rename_to: rename.map(Into::into), treat_as: Some(t), drop, ..Default::default() };
    let config = IngestionConfig { columns: vec![col("crt", Some("Pricing"), TreatAs::Rate, false), col("Old", None, TreatAs::Balance, true)], ..Default::default() };
    let from = Roles::of_source(&TabSource::SingleFile { path: "x.csv".into(), is_parquet: false, config: config.clone() });
    assert_eq!((from.chosen("Pricing"), from.chosen("crt"), from.chosen("Old")), (Some(TreatAs::Rate), None, None));

    // measures: the notes under "How is this worked out?" follow the choice
    let frame = df!("Pricing" => [7.0, 9.0], "Exposure" => [100.0, 300.0], "Crirte" => [1.0, 2.0]).expect("frame");
    let mut engine = engine_of(&[("Avg Pricing", "AVG(Pricing)"), ("Avg Crirte", "AVG(Crirte)")]);
    let notes = |e: &mut FormulaEngine, name: &str, r: &Roles| micro_parquet::formula_measures::explain_measure(e, &frame, name, None, &BTreeMap::new(), r).expect("explains").notes;
    assert!(notes(&mut engine, "Avg Pricing", &roles).iter().any(|n| n.starts_with("AVG(Pricing) is a plain average of a rate")));
    assert!(notes(&mut engine, "Avg Pricing", &none).is_empty());
    assert!(notes(&mut engine, "Avg Crirte", &roles).is_empty(), "marked Plain: no rate note");

    // pivot: a field marked Rate % gets the weighted average by the column marked Balance
    let mut app = test_app("m2_treat_as_pivot");
    let src = parquet(&app, "treat", df!("Branch" => ["A", "B"], "Pricing" => [7.0, 9.0], "Exposure" => [100.0, 300.0]).expect("frame"));
    crate::ui::tests::open_tab(&mut app, src, vec![]);
    app.open_pivot_builder(None, false);
    assert_eq!(how(app.default_value_for("Pricing")), (PivotAgg::Sum, None), "no choice: the name decides");
    if let TabSource::SingleFile { config, .. } = &mut app.tabs[0].source {
        config.columns = vec![col("Pricing", None, TreatAs::Rate, false), col("Exposure", None, TreatAs::Balance, false)];
    }
    assert_eq!(how(app.default_value_for("Pricing")), (PivotAgg::WeightedAvg, Some("Exposure".into())));
}
