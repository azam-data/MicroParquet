//! R11: formula measures follow the model's links. A measure over two linked tables gives the numbers of a Polars left join and
//! group-by (the pass check), a key with no lookup row is "(no match)", and a lookup whose key repeats is refused. Formula measures
//! show in pivots and on KPI cards, WAVG weights a rate by its balance, and "Send to" puts a measure's target band on a card.
//!
//! The tables are written here (a fixed pattern), so every expected number is worked out again by Polars. No user file is read.

use micro_parquet::formula_measures::*;
use micro_parquet::kpi::{compute_kpi, KpiRequest};
use micro_parquet::measures::{MeasureKind, MeasureMeta, RagBand, RagStatus};
use micro_parquet::model::*;
use micro_parquet::models::*;
use micro_parquet::pivot_table::build_pivot;
use polars::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const ROWS: usize = 2000;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_r11_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

/// Accounts: 2,000 rows over branches B0..B6. B6 is not in the branch master (no match).
fn accounts() -> DataFrame {
    let branch: Vec<String> = (0..ROWS).map(|i| format!("B{}", i % 7)).collect();
    let balance: Vec<f64> = (0..ROWS).map(|i| ((i * 37) % 1000) as f64 * 1000.0 + 0.5).collect();
    let rate: Vec<f64> = (0..ROWS).map(|i| 5.0 + (i % 9) as f64 * 0.5).collect();
    let product: Vec<String> = (0..ROWS).map(|i| if i % 3 == 0 { "FD".to_string() } else { "SB".to_string() }).collect();
    DataFrame::new(vec![
        Series::new("Branch".into(), branch),
        Series::new("Product".into(), product),
        Series::new("Balance".into(), balance),
        Series::new("Rate".into(), rate),
    ])
    .expect("accounts")
}

/// Branch master: B0..B5 over three regions (B6 is missing). `dup`: B1 twice.
fn master(dup: bool) -> DataFrame {
    let mut code = vec!["B0", "B1", "B2", "B3", "B4", "B5"];
    let mut region = vec!["Dhaka", "Dhaka", "Khulna", "Chattogram", "Khulna", "Dhaka"];
    if dup {
        code.push("B1");
        region.push("Sylhet");
    }
    DataFrame::new(vec![Series::new("Code".into(), code), Series::new("Region".into(), region)]).expect("master")
}

fn write(d: &Path, name: &str, df: &DataFrame) -> TabSource {
    let path = d.join(format!("{name}.parquet"));
    let mut df = df.clone();
    ParquetWriter::new(std::fs::File::create(&path).expect("file")).finish(&mut df).expect("write");
    TabSource::SingleFile { path, is_parquet: true, config: IngestionConfig::default() }
}

fn link() -> Link {
    Link { data_tab: "t1".into(), lookup_tab: "t2".into(), keys: vec![KeyPair { data: "Branch".into(), lookup: "Code".into() }], unmatched_value: None }
}

struct Fx {
    d: PathBuf,
    data: TabSource,
    scope: Option<Arc<ModelContext>>,
}

fn fx(name: &str, dup: bool) -> Fx {
    let d = dir(name);
    let data = write(&d, "accounts", &accounts());
    let lookup = ModelTab { key: "t2".into(), title: "Branch master".into(), nickname: None, source: write(&d, "master", &master(dup)), steps: vec![] };
    let scope = Some(Arc::new(ModelContext { links: vec![ScopeLink { link: link(), lookup: Some(lookup), refusal: None }], temp_dir: d.clone(), ..Default::default() }));
    Fx { d, data, scope }
}

fn measures(list: &[(&str, &str, MeasureKind)]) -> Option<Arc<Vec<SavedFormulaMeasure>>> {
    Some(Arc::new(list.iter().map(|(n, f, k)| SavedFormulaMeasure { name: n.to_string(), formula: f.to_string(), meta: MeasureMeta { kind: *k, ..Default::default() } }).collect()))
}

/// What Polars gives for each region: (sum of Balance, weighted rate), from a left join of the two tables and a group-by.
fn polars_by_region() -> Vec<(String, f64, f64)> {
    let joined = accounts()
        .lazy()
        .join(master(false).lazy(), [col("Branch")], [col("Code")], JoinArgs::new(JoinType::Left))
        .with_column(col("Region").fill_null(lit(NO_MATCH_LABEL)))
        .group_by([col("Region")])
        .agg([col("Balance").sum().alias("bal"), ((col("Rate") * col("Balance")).sum() / col("Balance").sum()).alias("wr")])
        .sort(["Region"], Default::default())
        .collect()
        .expect("join");
    let r = joined.column("Region").unwrap().str().unwrap().clone();
    let b = joined.column("bal").unwrap().f64().unwrap().clone();
    let w = joined.column("wr").unwrap().f64().unwrap().clone();
    (0..joined.height()).map(|i| (r.get(i).unwrap().to_string(), b.get(i).unwrap(), w.get(i).unwrap())).collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

fn run_in(f: &Fx, list: &Option<Arc<Vec<SavedFormulaMeasure>>>, name: &str) -> anyhow::Result<MeasureRun> {
    let region = vec![field_name("Branch master", "Region")];
    with_measures_scope(list.clone(), || with_scope(f.scope.clone(), || MeasureRun::new_for(name, accounts(), "t1", &region)))
}

#[test]
fn r11_parser_reads_linked_columns_and_wavg() {
    let e = parse_formula("CALCULATE(SUM(Balance), 'Branch master'[Region] = \"Dhaka\")").expect("parses");
    assert_eq!(expr_text(&e), "CALCULATE(SUM(Balance), 'Branch master'[Region] = \"Dhaka\")");
    let e = parse_formula("SUM(Branches[Limit])").expect("parses");
    assert_eq!(e, FormulaExpr::Agg { func: AggFn::Sum, column: "Branches \u{b7} Limit".into() });
    let e = parse_formula("WAVG(Rate, Balance)").expect("parses");
    assert_eq!(e, FormulaExpr::WAvg { column: "Rate".into(), weight: "Balance".into() });
    assert!(parse_formula("WAVG(Rate)").expect_err("needs a weight").to_string().contains("WAVG(Rate, Balance)"));
    // a measure reference and a plain column are as before
    assert_eq!(parse_formula("SUM([Balance])").unwrap(), FormulaExpr::Agg { func: AggFn::Sum, column: "Balance".into() });
    assert_eq!(parse_formula("[Deposits]").unwrap(), FormulaExpr::MeasureRef("Deposits".into()));
}

/// The pass check: a measure over two linked tables equals a Polars join + group-by, region by region, "(no match)" included.
#[test]
fn r11_measure_over_two_linked_tables_equals_polars_join_group_by() {
    let f = fx("pass", false);
    let list = measures(&[
        ("Total balance", "SUM(Balance)", MeasureKind::Flow),
        ("Dhaka balance", "CALCULATE(SUM(Balance), 'Branch master'[Region] = \"Dhaka\")", MeasureKind::Flow),
        ("Weighted rate", "WAVG(Rate, Balance)", MeasureKind::Ratio),
    ]);
    let want = polars_by_region();
    assert_eq!(want.len(), 4, "three regions and (no match)");
    assert!(want.iter().any(|w| w.0 == NO_MATCH_LABEL));

    // CALCULATE with a fixed filter on the lookup's column
    let mut run = run_in(&f, &list, "Dhaka balance").expect("runs");
    let dhaka = want.iter().find(|w| w.0 == "Dhaka").unwrap().1;
    assert!(close(run.at(&FilterContext::new()).unwrap().as_number().unwrap(), dhaka));

    // each region as a filter context, as a pivot cell has it
    for name in ["Total balance", "Weighted rate"] {
        let mut run = run_in(&f, &list, name).expect("runs");
        for (region, bal, wr) in &want {
            let ctx: FilterContext = [(field_name("Branch master", "Region"), region.clone())].into_iter().collect();
            let got = run.at(&ctx).unwrap().as_number().expect("a number");
            let exp = if name == "Total balance" { *bal } else { *wr };
            assert!(close(got, exp), "{name} in {region}: {got} vs {exp}");
        }
    }

    // a pivot with the lookup's Region in Rows and the formula measures in Values gives the same numbers
    let field = ModelFieldRef::new(&link(), "Accounts \u{2192} Branch master", "Branch master", "Region");
    let spec = PivotSpec {
        rows: vec![field.name.clone()],
        values: vec![
            PivotValue { field: "Total balance".into(), agg: PivotAgg::Formula, ..Default::default() },
            PivotValue { field: "Weighted rate".into(), agg: PivotAgg::Formula, ..Default::default() },
            PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, ..Default::default() },
        ],
        model_fields: vec![field],
        data_tab: "t1".into(),
        row_totals: true,
        column_totals: true,
        ..Default::default()
    };
    let lf = micro_parquet::engine::compile_tab_lazy(&f.data, &[], &f.d).expect("reads");
    let build = with_measures_scope(list.clone(), || with_scope(f.scope.clone(), || build_pivot(lf, &spec))).expect("pivot");
    let df = &build.df;
    let labels = df.column(df.get_column_names()[0].as_str()).unwrap().str().unwrap().clone();
    let tot = df.column("Total balance").unwrap().f64().unwrap().clone();
    let wr = df.column("Weighted rate").unwrap().f64().unwrap().clone();
    let plain = df.column("Sum of Balance").unwrap().f64().unwrap().clone();
    let mut seen = 0;
    for i in 0..df.height() {
        let Some(l) = labels.get(i) else { continue };
        if let Some(w) = want.iter().find(|w| w.0 == l) {
            assert!(close(tot.get(i).unwrap(), w.1), "pivot total in {l}");
            assert!(close(wr.get(i).unwrap(), w.2), "pivot weighted rate in {l}");
            assert!(close(plain.get(i).unwrap(), w.1), "the measure agrees with Sum of Balance in {l}");
            seen += 1;
        }
    }
    assert_eq!(seen, 4);
    // the grand total row: every row, and the rate weighted over all of them
    let all_bal: f64 = want.iter().map(|w| w.1).sum();
    let last = df.height() - 1;
    assert!(close(tot.get(last).unwrap(), all_bal), "grand total: {df}");
    let all_wr = accounts().lazy().select([((col("Rate") * col("Balance")).sum() / col("Balance").sum()).alias("w")]).collect().unwrap();
    assert!(close(wr.get(last).unwrap(), all_wr.column("w").unwrap().f64().unwrap().get(0).unwrap()));
}

#[test]
fn r11_duplicate_lookup_key_is_refused() {
    let f = fx("dup", true);
    let list = measures(&[("Dhaka balance", "CALCULATE(SUM(Balance), 'Branch master'[Region] = \"Dhaka\")", MeasureKind::Flow)]);
    let err = run_in(&f, &list, "Dhaka balance").err().expect("refused");
    let msg = format!("{err:#}");
    assert!(msg.contains("duplicate key"), "{msg}");
    assert!(msg.contains("Branch master"), "{msg}");
}

#[test]
fn r11_unlinked_table_and_no_project_are_refused_in_plain_words() {
    let f = fx("unlinked", false);
    let list = measures(&[("Limits", "SUM('Product master'[Limit])", MeasureKind::Flow)]);
    let msg = format!("{:#}", run_in(&f, &list, "Limits").err().expect("refused"));
    assert!(msg.contains("not linked to 'Product master'") && msg.contains("'Branch master'"), "{msg}");
    // outside a project there is no model to follow
    let list = measures(&[("Dhaka balance", "CALCULATE(SUM(Balance), 'Branch master'[Region] = \"Dhaka\")", MeasureKind::Flow)]);
    let no_project = Fx { d: f.d.clone(), data: f.data.clone(), scope: None };
    let msg = format!("{:#}", run_in(&no_project, &list, "Dhaka balance").err().expect("refused"));
    assert!(msg.contains("project"), "{msg}");
    // a measure that is not saved any more
    let msg = format!("{:#}", run_in(&f, &list, "Gone").err().expect("refused"));
    assert!(msg.contains("not in the project"), "{msg}");
}

#[test]
fn r11_wavg_refuses_mixed_sign_weights() {
    let df = DataFrame::new(vec![Series::new("Rate".into(), vec![5.0, 7.0]), Series::new("Balance".into(), vec![1000.0, -999.0])]).unwrap();
    let mut e = FormulaEngine::new();
    let v = e.eval_str(&df, "WAVG(Rate, Balance)", &FilterContext::new()).unwrap();
    assert!(v.reason().is_some_and(|r| r.contains("both signs")), "{v:?}");
    let df = DataFrame::new(vec![Series::new("Rate".into(), vec![5.0, 7.0]), Series::new("Balance".into(), vec![1000.0, 3000.0])]).unwrap();
    let v = e.eval_str(&df, "WAVG(Rate, Balance)", &FilterContext::new()).unwrap();
    assert!(close(v.as_number().unwrap(), 6.5));
}

/// "Send to ▸ Dashboard KPI card": the card works the measure out over the tab, and its colour follows the measure's band.
#[test]
fn r11_send_to_kpi_card_keeps_the_target_band() {
    for (red, green, up) in [(8.0, 12.0, true), (8.0, 5.0, false), (-5.0, 10.0, true)] {
        let band = RagBand { red_threshold: red, green_threshold: green, higher_is_better: up };
        let (t, dir) = band_as_kpi_target(band).expect("a target");
        let dir = if dir == micro_parquet::kpi::GoodDirection::Up { micro_parquet::target::Direction::Up } else { micro_parquet::target::Direction::Down };
        let stored = match t.source {
            micro_parquet::kpi::TargetSource::Stored(x) => x,
            other => panic!("{other:?}"),
        };
        for k in -40..=60 {
            let x = k as f64 * 0.5;
            let want = match band.evaluate(x) {
                RagStatus::Green => micro_parquet::target::Rag::Green,
                RagStatus::Amber => micro_parquet::target::Rag::Amber,
                RagStatus::Red => micro_parquet::target::Rag::Red,
            };
            assert_eq!(micro_parquet::target::status(x, stored, dir, &t.bands), want, "band {band:?} at {x}");
        }
    }
    assert!(band_as_kpi_target(RagBand { red_threshold: -2.0, green_threshold: 0.0, higher_is_better: true }).is_err());

    let f = fx("kpi", false);
    let list = measures(&[("Dhaka balance", "CALCULATE(SUM(Balance), 'Branch master'[Region] = \"Dhaka\")", MeasureKind::Flow)]);
    let meta = MeasureMeta { target_band: Some(RagBand { red_threshold: 1.0, green_threshold: 2.0, higher_is_better: true }), ..Default::default() };
    let spec = kpi_card_for("Dhaka balance", "t1", &meta).expect("card");
    assert!(spec.target.is_some());
    let req = KpiRequest { spec: spec.clone(), tab_key: "t1".into(), base: f.data.clone(), steps: vec![], picks: vec![], temp_dir: f.d.clone() };
    let v = with_measures_scope(list.clone(), || with_scope(f.scope.clone(), || compute_kpi(&req))).expect("card value");
    let dhaka = polars_by_region().into_iter().find(|w| w.0 == "Dhaka").unwrap().1;
    assert!(close(v.current.unwrap(), dhaka));
    let view = micro_parquet::kpi::view(&spec, &v, micro_parquet::kpi::KpiUnit::Auto);
    assert!(!view.target_text.is_empty(), "the card shows its target");
}

#[test]
fn r11_send_to_report_text_has_value_and_band() {
    let meta = MeasureMeta { target_band: Some(RagBand { red_threshold: 8.0, green_threshold: 12.0, higher_is_better: true }), ..Default::default() };
    assert_eq!(report_snippet("NIM", &meta), "[NIM]: {{NIM}}, {{NIM band}}.");
    assert_eq!(report_snippet("NIM", &MeasureMeta::default()), "[NIM]: {{NIM}}.");
    assert_eq!(band_text(&EvalValue::Number(13.0), meta.target_band.unwrap()), "Green (green at 12 or more, red below 8)");
    assert_eq!(band_text(&EvalValue::Number(9.0), meta.target_band.unwrap()), "Amber (green at 12 or more, red below 8)");
    assert!(band_text(&EvalValue::Blank { reason: "x".into() }, meta.target_band.unwrap()).starts_with("no colour"));
}
