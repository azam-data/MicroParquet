//! R2: Auto-Explore reads the whole table through the data engine, and its cards work on a plain opened file.
//!
//! The table is a CSV written here (2,500 rows, more than the ~100 rows on screen), with a fixed pattern, so every expected
//! number is worked out again by Polars in the test. No user file is read.

use micro_parquet::dashboard::{compute_item, DashItemKind, ItemData, ItemRequest, ItemSource, PageFilter};
use micro_parquet::engine::compile_tab_lazy;
use micro_parquet::explore::{explore_lazy, ExploreTileKind};
use micro_parquet::kpi::{KpiSpec, TableStat};
use micro_parquet::models::*;
use polars::prelude::*;
use std::path::{Path, PathBuf};


/// The Explore pages' items as one list (R3 splits them into a summary page and a charts page).
fn one_page(plan: &micro_parquet::explore::ExplorePlan, key: &str) -> micro_parquet::dashboard::DashPage {
    let pages = micro_parquet::explore::explore_plan_to_dashboard_pages(plan, key);
    micro_parquet::dashboard::DashPage { items: pages.into_iter().flat_map(|p| p.items).collect(), ..Default::default() }
}

const ROWS: usize = 2_500;
const BRANCHES: [&str; 7] = ["Dhaka", "Chattogram", "Sylhet", "Khulna", "Rajshahi", "Barishal", "Rangpur"];
const PRODUCTS: [&str; 4] = ["Savings", "Current", "FDR", "DPS"];

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_r2_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A plain CSV: Branch, Product, Report Date, Balance, Interest Rate, Group Name (always blank), Note (blank on every 9th row).
fn write_csv(d: &Path) -> TabSource {
    let mut s = String::from("Branch,Product,Report Date,Balance,Interest Rate,Group Name,Note\n");
    for i in 0..ROWS {
        let branch = BRANCHES[(i * i + 3 * i) % BRANCHES.len()];
        let product = PRODUCTS[i % PRODUCTS.len()];
        let day = 1 + (i % 28);
        let month = 1 + (i / 28) % 12;
        let balance = ((i * 7_919) % 100_000) as f64 * 1_000.0 + 0.25;
        let rate = 4.0 + ((i * 37) % 900) as f64 / 100.0;
        let note = if i % 9 == 0 { String::new() } else { format!("n{}", i % 13) };
        s.push_str(&format!("{branch},{product},2026-{month:02}-{day:02},{balance},{rate},,{note}\n"));
    }
    let p = d.join("deposits.csv");
    std::fs::write(&p, s).unwrap();
    // the types the app detects when the file is opened
    let config = micro_parquet::engine::auto_detect_smart_schema(&p).unwrap();
    TabSource::SingleFile { path: p, is_parquet: false, config }
}

/// R10: the rows of the last Report Date (a balance card reads these only).
fn last_date(df: &DataFrame) -> DataFrame {
    df.clone().lazy().filter(col("Report Date").eq(col("Report Date").max())).collect().unwrap()
}

fn polars_df(src: &TabSource, steps: &[TransformStep], d: &Path) -> DataFrame {
    compile_tab_lazy(src, steps, d).unwrap().collect().unwrap()
}

fn card(spec: &KpiSpec, src: &TabSource, steps: &[TransformStep], picks: Vec<(PageFilter, Vec<String>)>, d: &Path) -> micro_parquet::kpi::KpiValue {
    let req = ItemRequest {
        item_id: "c".into(),
        source: ItemSource::Kpi { spec: spec.clone(), tab_key: "deposits".into(), base: src.clone(), steps: steps.to_vec() },
        picks,
        drill: Vec::new(),
        temp_dir: d.to_path_buf(),
    };
    match compute_item(&req) {
        Ok(ItemData::Kpi(v)) => *v,
        Ok(_) => panic!("{}: not a card", spec.title),
        Err(e) => panic!("{}: {e:#}", spec.title),
    }
}

fn cards(src: &TabSource, d: &Path) -> Vec<KpiSpec> {
    let plan = explore_lazy(compile_tab_lazy(src, &[], d).unwrap(), "deposits").unwrap();
    let page = one_page(&plan, "deposits");
    page.items
        .iter()
        .filter_map(|i| match &i.kind {
            DashItemKind::Kpi(k) => Some(k.clone()),
            _ => None,
        })
        .collect()
}

fn find<'a>(cards: &'a [KpiSpec], f: impl Fn(&KpiSpec) -> bool, what: &str) -> &'a KpiSpec {
    cards.iter().find(|k| f(k)).unwrap_or_else(|| panic!("no {what} card"))
}

fn sum_of(df: &DataFrame, c: &str) -> f64 {
    df.column(c).unwrap().cast(&DataType::Float64).unwrap().f64().unwrap().sum().unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

#[test]
fn r2_explore_profiles_every_row_not_the_rows_on_screen() {
    let d = dir("plan");
    let src = write_csv(&d);
    let df = polars_df(&src, &[], &d);
    let plan = explore_lazy(compile_tab_lazy(&src, &[], &d).unwrap(), "deposits").unwrap();
    assert_eq!(plan.total_rows, ROWS);
    let group = plan.profiles.iter().find(|p| p.name == "Group Name").unwrap();
    assert_eq!(group.null_count, ROWS, "nulls are counted over the whole table");
    let note = plan.profiles.iter().find(|p| p.name == "Note").unwrap();
    assert_eq!(note.null_count, df.column("Note").unwrap().null_count());
    let notice = plan.tiles.iter().find_map(|t| match &t.kind {
        ExploreTileKind::Notice { message } if message.contains("Group Name") => Some(message.clone()),
        _ => None,
    });
    assert_eq!(notice.as_deref(), Some("Column 'Group Name' is 100% null (2,500 rows)"));
    assert_eq!(plan.table_total.unwrap(), sum_of(&df, "Balance"));
}

#[test]
fn r2_explore_cards_work_on_a_plain_file_and_equal_polars() {
    let d = dir("cards");
    let src = write_csv(&d);
    let df = polars_df(&src, &[], &d);
    let cards = cards(&src, &d);
    assert!(cards.iter().all(|k| k.table_stat.is_some()), "every Auto-Explore card is a whole-table card");

    // Total Balance: no project, no model, no calendar, and still a number (the bug was "uses the model of a project")
    let total = find(&cards, |k| k.title == "Total Balance", "Total Balance");
    // R10: a balance is never added across dates: the card reads the last Report Date only
    assert_eq!(total.closing_on.as_deref(), Some("Report Date"));
    let last = last_date(&df);
    assert!(last.height() > 0 && last.height() < ROWS);
    let v = card(total, &src, &[], Vec::new(), &d);
    assert!(close(v.current.unwrap(), sum_of(&last, "Balance")), "{:?}", v);
    assert_eq!(v.period, format!("Balances on 28 Dec 2026 (last date in Report Date) \u{b7} {} rows", last.height()));

    // R4 (owner, 7 Dec 2026): a rate is weighted by the balance, as in MicroParquet (R10: of the last date)
    let rate = find(&cards, |k| k.title == "Interest Rate (weighted by Balance)", "Interest Rate (weighted by Balance)");
    assert_eq!(rate.closing_on.as_deref(), Some("Report Date"));
    let w = last.clone().lazy().select([((col("Interest Rate") * col("Balance")).sum() / col("Balance").sum()).alias("w")]).collect().unwrap();
    let want = w.column("w").unwrap().f64().unwrap().get(0).unwrap();
    assert!(close(card(rate, &src, &[], Vec::new(), &d).current.unwrap(), want));
    assert_eq!(rate.unit, micro_parquet::kpi::KpiUnit::Percent, "a rate is shown as stored (percent), never in Crore");

    let rows = find(&cards, |k| k.table_stat == Some(TableStat::Rows), "row count");
    assert_eq!(card(rows, &src, &[], Vec::new(), &d).current, Some(ROWS as f64));

    let blanks = find(&cards, |k| k.table_stat == Some(TableStat::BlankCells), "data quality");
    let bv = card(blanks, &src, &[], Vec::new(), &d);
    let expected_blanks: usize = df.get_columns().iter().map(|c| c.null_count()).sum();
    assert_eq!(bv.current, Some(expected_blanks as f64));
    assert_eq!(bv.notes.first().map(String::as_str), Some("Group Name: 2,500 of 2,500 blank"));

    // top-3 share, worked out again by a plain Polars group-by
    let share = find(&cards, |k| matches!(k.table_stat, Some(TableStat::TopShare { .. })), "top-3 share");
    let Some(TableStat::TopShare { dim, k }) = &share.table_stat else { unreachable!() };
    let g = last
        .clone()
        .lazy()
        .group_by([col(dim.as_str())])
        .agg([col("Balance").sum().abs().alias("s")])
        .sort(["s"], SortMultipleOptions::default().with_order_descending(true))
        .collect()
        .unwrap();
    let s = g.column("s").unwrap().f64().unwrap();
    let all: f64 = s.into_iter().flatten().sum();
    let top: f64 = s.into_iter().flatten().take(*k).sum();
    let sv = card(share, &src, &[], Vec::new(), &d);
    assert!(close(sv.current.unwrap(), top / all * 100.0), "{:?} vs {}", sv.current, top / all * 100.0);
    assert!(sv.is_ratio);
}

#[test]
fn r2_a_filter_step_and_a_page_filter_change_the_cards() {
    let d = dir("filter");
    let src = write_csv(&d);
    let cards = cards(&src, &d);
    let rows = find(&cards, |k| k.table_stat == Some(TableStat::Rows), "row count");
    let total = find(&cards, |k| k.title == "Total Balance", "Total Balance");

    let step = TransformStep::FilterRows { column: "Branch".into(), operator: FilterOp::Eq, value: "Dhaka".into(), keep_matching: true };
    let dhaka = polars_df(&src, std::slice::from_ref(&step), &d);
    assert!(dhaka.height() > 0 && dhaka.height() < ROWS);
    assert_eq!(card(rows, &src, std::slice::from_ref(&step), Vec::new(), &d).current, Some(dhaka.height() as f64));
    assert!(close(card(total, &src, std::slice::from_ref(&step), Vec::new(), &d).current.unwrap(), sum_of(&last_date(&dhaka), "Balance")));

    // a page filter (what the Explore page's Branch and Product filters send)
    let f = PageFilter { id: "f".into(), tab: "deposits".into(), field: "Product".into(), label: "Product".into(), multi: true, model: None, ..Default::default() };
    let all = polars_df(&src, &[], &d);
    let fdr = all.clone().lazy().filter(col("Product").eq(lit("FDR"))).collect().unwrap();
    let picks = vec![(f, vec!["FDR".to_string()])];
    assert_eq!(card(rows, &src, &[], picks.clone(), &d).current, Some(fdr.height() as f64));
    // the balances are on the table's last date, whatever rows the filter leaves (as on a pivot)
    let on_last = sum_of(&last_date(&all).lazy().filter(col("Product").eq(lit("FDR"))).collect().unwrap(), "Balance");
    assert!(close(card(total, &src, &[], picks, &d).current.unwrap(), on_last));
}

#[test]
fn r2_a_card_saved_before_r2_still_loads_as_a_period_card() {
    let old = r#"{"title":"Deposits","source":{"Measure":"Deposits"},"unit":"Crore","decimals":2}"#;
    let k: KpiSpec = serde_json::from_str(old).unwrap();
    assert_eq!(k.table_stat, None);
    let new: KpiSpec = serde_json::from_str(&serde_json::to_string(&KpiSpec { table_stat: Some(TableStat::Rows), ..Default::default() }).unwrap()).unwrap();
    assert_eq!(new.table_stat, Some(TableStat::Rows));
}

/// The plan's speed check: 1,000,000 rows explored within 3 seconds. Run it in a release build:
/// `cargo test --release --test r2_explore_engine -- --ignored`
#[test]
#[ignore]
fn r2_explore_a_million_rows_within_three_seconds() {
    let d = dir("million");
    let n = 1_000_000usize;
    let branch: Vec<&str> = (0..n).map(|i| BRANCHES[(i * 31) % BRANCHES.len()]).collect();
    let product: Vec<&str> = (0..n).map(|i| PRODUCTS[i % PRODUCTS.len()]).collect();
    let bal: Vec<Option<f64>> = (0..n).map(|i| if i % 97 == 0 { None } else { Some(((i * 7_919) % 100_000) as f64 * 10.0) }).collect();
    let rate: Vec<f64> = (0..n).map(|i| 4.0 + ((i * 37) % 900) as f64 / 100.0).collect();
    let mut df = DataFrame::new(vec![
        Series::new("Branch".into(), branch).into(),
        Series::new("Product".into(), product).into(),
        Series::new("Balance".into(), bal).into(),
        Series::new("Interest Rate".into(), rate).into(),
    ])
    .unwrap();
    let p = d.join("million.parquet");
    ParquetWriter::new(std::fs::File::create(&p).unwrap()).finish(&mut df).unwrap();
    let src = TabSource::SingleFile { path: p, is_parquet: true, config: IngestionConfig::default() };
    let t = std::time::Instant::now();
    let plan = explore_lazy(compile_tab_lazy(&src, &[], &d).unwrap(), "million").unwrap();
    let secs = t.elapsed().as_secs_f64();
    assert_eq!(plan.total_rows, n);
    assert_eq!(plan.profiles.iter().find(|p| p.name == "Balance").unwrap().null_count, df.column("Balance").unwrap().null_count());
    eprintln!("explored 1,000,000 rows in {secs:.2}s");
    assert!(secs < 3.0, "explore took {secs:.2}s");
}

/// A CBS file names the interest rate "Crirte": it is a rate (a weighted average), never a column to add up.
#[test]
fn crirte_is_a_rate_and_is_never_summed() {
    use micro_parquet::explore::{explore_table, ExploreTileKind};
    use polars::prelude::*;
    let df = df!(
        "Branch" => &["Dhaka", "Sylhet", "Dhaka", "Sylhet", "Dhaka", "Sylhet"],
        "Balance" => &[100.0, 300.0, 200.0, 50.0, 400.0, 150.0],
        "Matamt" => &[10.0, 30.0, 20.0, 5.0, 40.0, 15.0],
        "Crirte" => &[5.0, 9.0, 6.0, 7.5, 8.0, 10.0],
    )
    .expect("df");
    let plan = explore_table(&df, "deposits");
    assert!(!plan.tiles.iter().any(|t| matches!(&t.kind, ExploreTileKind::KpiSum { field, .. } if field == "Crirte")), "Crirte has no 'Total' card");
    let mean = plan.tiles.iter().find_map(|t| match &t.kind {
        ExploreTileKind::KpiMean { field, weight, .. } if field == "Crirte" => Some(weight.clone()),
        _ => None,
    });
    assert_eq!(mean, Some(Some("Balance".to_string())), "Crirte is a rate card weighted by Balance");
    // the same rule as the rest of the app
    assert!(micro_parquet::summary::is_rate_like_name("Crirte"));
}
