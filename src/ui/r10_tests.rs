//! R10: one measure system. The Measures panel lists every measure (formula measures and the model's column, ratio and plan
//! measures) with folders, kinds and targets; "How is this worked out?" gives the same number as the measure, from the whole table;
//! a Stock measure is never added across dates; and a KPI card can be made from a column of a plain file.

use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::shell6::MeasuresAction;
use micro_parquet::formula_measures::EvalValue;
use micro_parquet::measures::{MeasureKind, MeasureMeta, MeasureSource, RagBand};
use micro_parquet::model::{Model, SavedFormulaMeasure};
use micro_parquet::shell6::Panel6;
use polars::prelude::{col, lit, DataFrame, DataType, IntoLazy, IntoSeries, NamedFrom, Series};

const BRANCHES: [&str; 4] = ["Dhaka", "Chattogram", "Sylhet", "Khulna"];

/// 1,200 accounts on 3 month-ends: Branch, Report Date, Balance, Interest, Rate.
fn accounts() -> DataFrame {
    let n = 1_200usize;
    let days: Vec<i32> = (0..n).map(|i| 20_696 + 30 * (i % 3) as i32).collect();
    DataFrame::new(vec![
        Series::new("Branch".into(), (0..n).map(|i| BRANCHES[(i / 3) % 4]).collect::<Vec<_>>()).into(),
        Series::new("Report Date".into(), days).cast(&DataType::Date).expect("dates").into_series().into(),
        Series::new("Balance".into(), (0..n).map(|i| ((i * 7_919) % 100_000) as f64 * 100.0).collect::<Vec<f64>>()).into(),
        Series::new("Interest".into(), (0..n).map(|i| ((i * 31) % 1_000) as f64).collect::<Vec<f64>>()).into(),
        Series::new("Rate".into(), (0..n).map(|i| 4.0 + ((i * 37) % 900) as f64 / 100.0).collect::<Vec<f64>>()).into(),
    ])
    .expect("frame")
}

fn rig(name: &str) -> Rig {
    let mut app = crate::ui::tests::test_app(name);
    app.use_shell6_rail = true;
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "accounts", accounts());
    crate::ui::tests::open_tab(&mut app, src, vec![]);
    let (ctx, input) = screen(1.25, 1536.0, 864.0);
    let mut rig = Rig { app, ctx, input, what: name.to_string() };
    rig.draw(2);
    rig.app.activate_panel6(Panel6::Measures);
    rig
}

fn formula(name: &str, f: &str, kind: MeasureKind) -> SavedFormulaMeasure {
    SavedFormulaMeasure { name: name.into(), formula: f.into(), meta: MeasureMeta { kind, ..Default::default() } }
}

fn sum_where(df: &DataFrame, pred: polars::prelude::Expr, column: &str) -> f64 {
    df.clone().lazy().filter(pred).select([col(column).sum()]).collect().expect("sum").column(column).expect("col").f64().expect("f64").get(0).expect("a value")
}

fn explain(rig: &mut Rig, name: &str) -> micro_parquet::formula_measures::Explanation {
    let a = MeasuresAction::Explain(name.to_string());
    rig.app.shell6.explain_for = name.to_string();
    rig.app.shell6.measure_explain = None;
    rig.app.apply_measures_action(a).expect("explain starts");
    crate::ui::tests::settle(&mut rig.app);
    match rig.app.shell6.measure_explain.clone() {
        Some(Ok(x)) => x,
        other => panic!("{name}: {other:?}"),
    }
}

#[test]
fn r10_an_old_project_with_both_kinds_of_measure_opens_and_lists_every_measure() {
    // a project saved before R10: a model measure (closing balance) and two formula measures, one without any settings
    let json = r#"{
        "measures": [{"kind": "Base", "name": "Deposits", "tab": "t1", "column": "Balance", "aggregation": "ClosingBalance"},
                     {"kind": "Base", "name": "Interest paid", "tab": "t1", "column": "Interest", "aggregation": "TotalFlow"}],
        "formula_measures": [
            {"name": "Net", "formula": "SUM(Interest) - SUM(Balance) * 0", "meta": {"folder": "Income", "kind": "Flow", "time_presets": ["Ytd"], "target_band": {"red_threshold": 1.0, "green_threshold": 2.0, "higher_is_better": true}}},
            {"name": "Plain", "formula": "COUNT(Branch)"}
        ]
    }"#;
    let model: Model = serde_json::from_str(json).expect("an old model opens");
    let list = model.measure_list();
    let names: Vec<&str> = list.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, vec!["Net", "Deposits", "Interest paid", "Plain"], "folders first (Income), then no folder, each by name");
    let by = |n: &str| list.iter().find(|e| e.name == n).expect("listed").clone();
    assert_eq!(by("Deposits").kind, MeasureKind::Stock, "a closing balance is a Stock");
    assert_eq!(by("Deposits").source, MeasureSource::Column);
    assert_eq!(by("Interest paid").kind, MeasureKind::Flow);
    assert_eq!(by("Net").source, MeasureSource::Formula);
    assert_eq!(by("Net").folder(), "Income");
    assert_eq!(by("Net").meta.target_band.map(|b| b.words()).as_deref(), Some("Green at 2 or more, red below 1"));
    assert_eq!(by("Plain").kind, MeasureKind::Flow, "a formula measure saved with no settings keeps the old default");
    assert!(list.iter().all(|e| !e.clash));
    // saved again, nothing new is written for measures that have no folder or target
    let back = serde_json::to_string(&model).expect("saves");
    assert!(!back.contains("measure_meta"), "{back}");
    assert!(!back.contains("date_column"), "{back}");
    let again: Model = serde_json::from_str(&back).expect("opens again");
    assert_eq!(again, model);

    // an old project can hold a formula and a model measure of one name: both are listed, each marked
    let mut clash = model.clone();
    clash.formula_measures.push(formula("deposits", "SUM(Balance)", MeasureKind::Flow));
    assert_eq!(clash.measure_list().iter().filter(|e| e.clash).count(), 2);
}

#[test]
fn r10_formula_measures_give_the_old_numbers_and_explain_matches_the_value() {
    let mut rig = rig("r10_explain");
    let df = accounts();
    rig.app.project.model.formula_measures = vec![
        formula("All balances", "SUM(Balance)", MeasureKind::Flow),
        formula("Dhaka share", "DIVIDE(CALCULATE(SUM(Balance), Branch = \"Dhaka\"), CALCULATE(SUM(Balance), ALL(Branch)))", MeasureKind::Ratio),
        formula("Dhaka interest", "CALCULATE([Interest], Branch = \"Dhaka\")", MeasureKind::Flow),
        formula("Interest", "SUM(Interest)", MeasureKind::Flow),
    ];
    // the numbers before R10: the formula engine on the whole table, no filter
    let (mut engine, bad) = rig.app.project.model.formula_engine();
    assert!(bad.is_empty());
    for name in ["All balances", "Dhaka share", "Dhaka interest"] {
        let old = engine.eval_str(&df, &format!("[{name}]"), &Default::default()).expect("old value").as_number().expect("a number");
        let x = explain(&mut rig, name);
        let now = x.value.as_number().expect("a number");
        assert!((now - old).abs() < 1e-9 * old.abs().max(1.0), "{name}: {now} vs {old}");
        assert_eq!(x.rows_read, 1_200, "{name}: the whole table, not the rows on screen");
        assert_eq!(x.value_text, micro_parquet::models::format_with_commas(old, 2), "{name}: the value shown is the number");
    }
    // the parts are worked out on the same rows as the value: Dhaka's balance over all balances
    let dhaka = sum_where(&df, col("Branch").eq(lit("Dhaka")), "Balance");
    let all = sum_where(&df, lit(true), "Balance");
    let x = explain(&mut rig, "Dhaka share");
    assert!((x.value.as_number().unwrap() - dhaka / all).abs() < 1e-12);
    assert!(x.filters.contains(&"only rows where Branch is Dhaka".to_string()), "{:?}", x.filters);
    assert!(x.filters.iter().any(|f| f.contains("filter on Branch is taken off")), "{:?}", x.filters);
    let dhaka_rows = df.column("Branch").unwrap().str().unwrap().into_iter().filter(|b| *b == Some("Dhaka")).count();
    let part = x.lines.iter().find(|l| l.text.starts_with("Sum of Balance over") && l.text.contains("Dhaka")).expect("Dhaka's part");
    assert_eq!(part.text, format!("Sum of Balance over {} rows where Branch is Dhaka", dhaka_rows));
    assert_eq!(part.value, micro_parquet::models::format_with_commas(dhaka, 2));
    assert_eq!(x.sample_columns, vec!["Branch".to_string(), "Balance".to_string()]);
    assert_eq!(x.sample.len(), micro_parquet::formula_measures::EXPLAIN_SAMPLE_ROWS);
    // a measure used inside another is shown with its own value
    let x = explain(&mut rig, "Dhaka interest");
    assert!(x.lines.iter().any(|l| l.text == "[Interest] where Branch is Dhaka" && l.value == x.value_text), "{:?}", x.lines);

    // the report shows the same numbers (one code path)
    rig.app.shell6.report_live_sig.clear();
    rig.app.activate_panel6(Panel6::ReportStudio);
    rig.draw(3);
    let shown = rig.app.shell6.report_live_values.get("Dhaka share").cloned();
    assert_eq!(shown, Some(format!("{:.2}", dhaka / all)));

    // the panel draws the list, the editor and the explanation without a fault
    rig.app.activate_panel6(Panel6::Measures);
    rig.app.shell6.explain_for = "Dhaka share".into();
    let _ = explain(&mut rig, "Dhaka share");
    rig.draw(2);
}

#[test]
fn r10_a_stock_measure_is_read_on_the_last_date_and_never_added_across_dates() {
    let mut rig = rig("r10_stock");
    let df = accounts();
    rig.app.project.model.formula_measures = vec![
        formula("Deposits", "SUM(Balance)", MeasureKind::Stock),
        formula("Deposits plus interest", "[Deposits] + SUM(Interest)", MeasureKind::Flow),
        formula("Summed balance", "SUM(Balance)", MeasureKind::Flow),
    ];
    let last = 20_696 + 60;
    let at_last = sum_where(&df, col("Report Date").cast(DataType::Int32).eq(lit(last)), "Balance");
    let x = explain(&mut rig, "Deposits");
    assert!((x.value.as_number().unwrap() - at_last).abs() < 1e-6, "the balances of the last date only");
    assert_eq!(x.rows_read, 400);
    let note = x.stock_note.clone().expect("says which date");
    assert!(note.contains("the last date in Report Date") && note.contains("400 of 1,200 rows"), "{note}");

    // a flow that uses a balance over three dates is refused, with what to do
    rig.app.shell6.explain_for = "Deposits plus interest".into();
    rig.app.apply_measures_action(MeasuresAction::Explain("Deposits plus interest".into())).expect("starts");
    crate::ui::tests::settle(&mut rig.app);
    let err = match rig.app.shell6.measure_explain.clone() {
        Some(Err(e)) => e,
        other => panic!("{other:?}"),
    };
    assert!(err.contains("would add balances across dates") && err.contains("Mark [Deposits plus interest] as Stock"), "{err}");

    // a Flow SUM of a balance column over several dates is worked out, and Explain says so
    let x = explain(&mut rig, "Summed balance");
    assert!(x.notes.iter().any(|n| n.contains("adds a balance over 3 dates of Report Date")), "{:?}", x.notes);

    // a table with two date columns, none named as the balance date: the measure asks for one
    let mut two = accounts();
    let open = two.column("Report Date").unwrap().clone().with_name("Open Date".into());
    two.with_column(open).unwrap();
    two.rename("Report Date", "Value Date".into()).unwrap();
    let metas = rig.app.project.model.formula_metas();
    let (mut engine, _) = rig.app.project.model.formula_engine();
    let err = micro_parquet::formula_measures::eval_measure(&mut engine, &two, "Deposits", &metas).expect_err("asks for the date");
    assert!(err.to_string().contains("several date columns (Value Date, Open Date)"), "{err}");
    let mut picked = metas.clone();
    picked.get_mut("Deposits").unwrap().date_column = Some("Value Date".into());
    let (v, cut) = micro_parquet::formula_measures::eval_measure(&mut engine, &two, "Deposits", &picked).expect("picked");
    assert_eq!(v, EvalValue::Number(at_last));
    assert_eq!(cut.map(|c| c.column), Some("Value Date".to_string()));
}

#[test]
fn r10_saving_renaming_deleting_and_undo_of_measures() {
    let mut rig = rig("r10_edit");
    rig.app.project.active = true;
    rig.app.project.model.measures.push(micro_parquet::measures::NamedMeasure::Base {
        name: "Deposits".into(),
        tab: "t1".into(),
        column: "Balance".into(),
        aggregation: micro_parquet::models::TimeAgg::ClosingBalance,
        filters: vec![],
        sign: Default::default(),
        weight: None,
    });
    let save = |name: &str, f: &str, original: Option<&str>| MeasuresAction::SaveFormula { original: original.map(str::to_string), name: name.into(), formula: f.into(), meta: MeasureMeta::default() };
    // one list: a formula can't take a model measure's name
    let err = rig.app.apply_measures_action(save("deposits", "SUM(Balance)", None)).expect_err("name taken");
    assert!(err.contains("already a measure called 'deposits'"), "{err}");
    let err = rig.app.apply_measures_action(save("Bad", "SUM(Balance", None)).expect_err("syntax");
    assert!(err.starts_with("Syntax error"), "{err}");
    let err = rig.app.apply_measures_action(save("Loop", "[Loop] + 1", None)).expect_err("itself");
    assert!(err.contains("uses itself"), "{err}");
    let err = rig.app.apply_measures_action(save("Uses model", "[Deposits] * 2", None)).expect_err("model measure");
    assert!(err.contains("can't use yet"), "{err}");
    rig.app.apply_measures_action(save("Interest", "SUM(Interest)", None)).expect("saves");
    rig.app.apply_measures_action(save("Double", "[Interest] * 2", None)).expect("saves");
    assert_eq!(rig.app.project.model.formula_measures.len(), 2);
    // a rename carries into the formulas that use it
    rig.app.apply_measures_action(save("Interest paid", "SUM(Interest)", Some("Interest"))).expect("renames");
    assert_eq!(rig.app.project.model.formula_measures[1].formula, "[Interest paid] * 2");
    // a measure in use can't be deleted
    let err = rig.app.apply_measures_action(MeasuresAction::DeleteFormula("Interest paid".into())).expect_err("in use");
    assert!(err.contains("is used by [Double]"), "{err}");
    // the folder and target of a model measure are kept by name
    let band = RagBand { red_threshold: 100.0, green_threshold: 200.0, higher_is_better: true };
    rig.app.apply_measures_action(MeasuresAction::SaveMeta { name: "Deposits".into(), meta: MeasureMeta { folder: Some("Balances".into()), target_band: Some(band), ..Default::default() } }).expect("saves");
    let e = rig.app.project.model.measure_list().into_iter().find(|e| e.name == "Deposits").unwrap();
    assert_eq!((e.folder(), e.meta.target_band, e.kind), ("Balances", Some(band), MeasureKind::Stock));
    // undo walks back through each step; redo comes forward again
    rig.app.undo_across_panels();
    assert!(rig.app.project.model.measure_meta.is_empty());
    rig.app.undo_across_panels();
    assert_eq!(rig.app.project.model.formula_measures[0].name, "Interest");
    rig.app.redo_across_panels();
    assert_eq!(rig.app.project.model.formula_measures[0].name, "Interest paid");
    // Viewer mode refuses every change
    rig.app.shell6.mode = micro_parquet::shell6::AppMode::Viewer;
    let err = rig.app.apply_measures_action(MeasuresAction::DeleteFormula("Double".into())).expect_err("viewer");
    assert!(err.contains("Viewer mode"), "{err}");
    // a target the wrong way round is refused, not dropped
    rig.app.shell6.draft_rag_enabled = true;
    // M2: the prototype's Green Target and Amber Warning: an amber limit above green means lower is better
    rig.app.shell6.draft_rag_red = "9".into();
    rig.app.shell6.draft_rag_green = "5".into();
    let band = rig.app.shell6.build_draft_meta().expect("reads").target_band.expect("band");
    assert!(!band.higher_is_better && band.red_threshold == 9.0 && band.green_threshold == 5.0);
    rig.app.shell6.draft_rag_green = "1x".into();
    assert!(rig.app.shell6.build_draft_meta().expect_err("not a number").contains("'1x' is not a number"));
}

#[test]
fn r10_a_kpi_card_can_be_a_quick_measure_of_a_column_on_a_plain_file() {
    use micro_parquet::kpi::*;
    use micro_parquet::models::PivotAgg;
    let df = accounts();
    let numeric: Vec<String> = ["Balance", "Interest", "Rate"].iter().map(|s| s.to_string()).collect();
    let dates = vec!["Report Date".to_string()];
    // a rate is weighted by its balance; a balance closes on the report date; a text column is counted
    let rate = quick_default("Rate", true, &numeric, &Default::default());
    assert_eq!((rate.agg, rate.weight_col.as_deref()), (PivotAgg::WeightedAvg, Some("Balance")));
    assert_eq!(quick_default("Branch", false, &numeric, &Default::default()).agg, PivotAgg::Count);
    let bal = quick_measure(quick_default("Balance", true, &numeric, &Default::default()), &dates, &Default::default()).expect("a balance");
    assert_eq!((bal.value.agg, bal.closing_on.as_deref(), bal.title.as_str()), (PivotAgg::Sum, Some("Report Date"), "Total Balance"));
    let int = quick_measure(quick_default("Interest", true, &numeric, &Default::default()), &dates, &Default::default()).expect("a flow");
    assert_eq!(int.closing_on, None, "a flow adds up over every date");
    let err = quick_measure(quick_default("Balance", true, &numeric, &Default::default()), &["Open Date".into(), "Maturity".into()], &Default::default()).expect_err("which date?");
    assert!(err.contains("several date columns (Open Date, Maturity)"), "{err}");

    // the card's number, from the whole table by the engine
    let mut app = crate::ui::tests::test_app("r10_quick");
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "accounts", df.clone());
    crate::ui::tests::open_tab(&mut app, src.clone(), vec![]);
    let card = |m: QuickMeasure| KpiSpec { title: m.title, source: KpiSource::Value { tab: "t1".into(), value: m.value }, table_stat: Some(TableStat::Value), closing_on: m.closing_on, ..Default::default() };
    let req = |spec: KpiSpec| KpiRequest { spec, tab_key: "t1".into(), base: src.clone(), steps: vec![], picks: vec![], temp_dir: app.paths.temp_dir.clone() };
    let last = col("Report Date").cast(DataType::Int32).eq(lit(20_696 + 60));
    let v = compute_kpi(&req(card(bal))).expect("works out");
    assert!((v.current.unwrap() - sum_where(&df, last.clone(), "Balance")).abs() < 1e-6);
    assert!(v.period.starts_with("Balances on ") && v.period.contains("400 rows"), "{}", v.period);
    let r = compute_kpi(&req(card(quick_measure(rate, &dates, &Default::default()).expect("rate")))).expect("works out");
    let cut = df.clone().lazy().filter(last).collect().unwrap();
    let w = cut.column("Balance").unwrap().f64().unwrap();
    let x = cut.column("Rate").unwrap().f64().unwrap();
    let want: f64 = x.into_iter().zip(w.into_iter()).map(|(a, b)| a.unwrap() * b.unwrap()).sum::<f64>() / w.into_iter().map(|b| b.unwrap()).sum::<f64>();
    assert!((r.current.unwrap() - want).abs() < 1e-9, "a rate weighted by the balance of the last date");

    // the dashboard's "+ KPI" card on a plain file: the settings offer the quick measure, and it draws a number
    let (ctx, input) = screen(1.25, 1536.0, 864.0);
    let mut rig = Rig { app, ctx, input, what: "r10 quick".into() };
    rig.app.use_shell6_rail = true;
    rig.app.dashboard_ui.quick.tab = Some(rig.app.tabs[0].id);
    rig.app.dashboard_ui.quick.column = "Balance".into();
    rig.app.dashboard_ui.quick.how = Some(quick_default("Balance", true, &numeric, &Default::default()));
    let mut spec = KpiSpec { title: "New KPI".into(), ..Default::default() };
    let applied = quick_measure(rig.app.dashboard_ui.quick.how.clone().unwrap(), &dates, &Default::default()).expect("quick");
    let key = rig.app.model_ensure_key(rig.app.tabs[0].id);
    spec.source = KpiSource::Value { tab: key, value: applied.value };
    spec.table_stat = Some(TableStat::Value);
    spec.closing_on = applied.closing_on;
    rig.app.project.active = true;
    let mut dash = micro_parquet::dashboard::Dashboard::default();
    dash.pages.push(micro_parquet::dashboard::DashPage { id: "page_1".into(), title: "Overview".into(), ..Default::default() });
    rig.app.project.dashboard = Some(dash);
    let mut d = rig.app.project.dashboard.take().unwrap();
    rig.app.dash_add_item(&mut d, 0, micro_parquet::dashboard::DashItemKind::Kpi(spec));
    rig.app.project.dashboard = Some(d);
    rig.app.activate_panel6(Panel6::DashboardStudio);
    let start = std::time::Instant::now();
    loop {
        rig.draw(1);
        let errs: Vec<String> = rig.app.dashboard_ui.items.values().filter_map(|v| v.error.clone()).collect();
        assert!(errs.is_empty(), "{errs:?}");
        let got = rig.app.dashboard_ui.items.values().find_map(|v| match &v.data {
            Some(micro_parquet::dashboard::ItemData::Kpi(k)) => k.current,
            _ => None,
        });
        if let Some(n) = got {
            assert!((n - sum_where(&df, col("Report Date").cast(DataType::Int32).eq(lit(20_696 + 60)), "Balance")).abs() < 1e-6);
            break;
        }
        assert!(start.elapsed() < std::time::Duration::from_secs(60), "the card never got its number");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// `R10_WRITE_SHOTS=1`: the Measures panel (list, editor, "How is this worked out?"), light and dark, at 1536 × 864 at 125 %, to
/// `target/r10-shots/<edition>/`.
#[test]
fn r10_write_shots() {
    if std::env::var("R10_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("R10_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/r10-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("shots dir");
    for dark in [false, true] {
        let mut rig = rig(&format!("r10_shot_{dark}"));
        rig.app.dark_mode = dark;
        crate::ui::theme::apply_ui_theme(&rig.ctx, dark, 1.0);
        let band = RagBand { red_threshold: 20.0, green_threshold: 25.0, higher_is_better: true };
        rig.app.project.model.formula_measures = vec![
            SavedFormulaMeasure { name: "Deposits".into(), formula: "SUM(Balance)".into(), meta: MeasureMeta { kind: MeasureKind::Stock, folder: Some("Balances".into()), ..Default::default() } },
            SavedFormulaMeasure { name: "Dhaka share".into(), formula: "DIVIDE(CALCULATE(SUM(Balance), Branch = \"Dhaka\"), CALCULATE(SUM(Balance), ALL(Branch)))".into(), meta: MeasureMeta { kind: MeasureKind::Ratio, folder: Some("Balances".into()), target_band: Some(band), ..Default::default() } },
            formula("Interest", "SUM(Interest)", MeasureKind::Flow),
        ];
        let _ = explain(&mut rig, "Dhaka share");
        rig.draw(3);
        let out = rig.ctx.run(rig.input.clone(), |c| rig.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("r10_{}_{dark}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&rig.ctx, out, &json, dark);
        let png = out_dir.join(format!("measures{}.png", if dark { "-dark" } else { "" }));
        let r = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }
}
