//! DS6 acceptance tests:
//! - 5 fixture tables (deposit, advances, trial balance, plain BI, bad column)
//! - Each produces 6..=12 tiles with 0 Notice tiles except bad_column
//! - Deterministic: identical DataFrame produces byte-for-byte identical JSON
//! - Reconciliation: every KPI and grouped bar/donut sum equals the DataFrame column sum
//! - Converts cleanly into an editable `DashPage`

use micro_parquet::explore::{
    explore_table, ExploreTileKind, TableShape, MAX_EXPLORE_TILES,
};
use polars::prelude::*;


/// The Explore pages' items as one list (R3 splits them into a summary page and a charts page).
fn one_page(plan: &micro_parquet::explore::ExplorePlan, key: &str) -> micro_parquet::dashboard::DashPage {
    let pages = micro_parquet::explore::explore_plan_to_dashboard_pages(plan, key);
    micro_parquet::dashboard::DashPage { items: pages.into_iter().flat_map(|p| p.items).collect(), ..Default::default() }
}

fn deposit_fixture() -> DataFrame {
    df!(
        "as_of_date" => &["2026-08-31", "2026-08-31", "2026-09-30", "2026-09-30", "2026-10-31", "2026-10-31"],
        "branch" => &["Dhaka", "Chattogram", "Dhaka", "Sylhet", "Chattogram", "Sylhet"],
        "deposit_product" => &["CASA", "FDR", "CASA", "Savings", "FDR", "Savings"],
        "segment" => &["Retail", "Corporate", "Retail", "SME", "Corporate", "SME"],
        "deposit_balance" => &[120.0, 340.0, 135.0, 85.0, 360.0, 92.0],
        "interest_rate" => &[4.2, 8.5, 4.3, 5.1, 8.6, 5.2],
    )
    .expect("deposit df")
}

fn advances_fixture() -> DataFrame {
    df!(
        "report_date" => &["2026-09-30", "2026-09-30", "2026-10-31", "2026-10-31", "2026-10-31", "2026-10-31"],
        "branch" => &["Main", "Gulshan", "Motijheel", "Main", "Gulshan", "Motijheel"],
        "cl_status" => &["UC", "SMA", "SS", "UC", "DF", "BL"],
        "sector" => &["RMG", "Trade", "Retail", "RMG", "Trade", "SME"],
        "loan_balance" => &[500.0, 220.0, 95.0, 520.0, 60.0, 45.0],
        "provision_amt" => &[5.0, 4.4, 19.0, 5.2, 30.0, 45.0],
        "yield_rate" => &[11.2, 12.0, 12.5, 11.4, 13.0, 13.5],
    )
    .expect("advances df")
}

fn trial_balance_fixture() -> DataFrame {
    df!(
        "as_of_date" => &["2026-10-31", "2026-10-31", "2026-10-31", "2026-10-31", "2026-10-31", "2026-10-31"],
        "gl_code" => &["1010", "1020", "2010", "2020", "3010", "4010"],
        "gl_head" => &["Cash", "Investments", "Deposits", "Borrowings", "Equity", "Income"],
        "wing" => &["Treasury", "Treasury", "Retail", "Treasury", "Finance", "Finance"],
        "debit" => &[100.0, 400.0, 0.0, 0.0, 0.0, 0.0],
        "credit" => &[0.0, 0.0, 350.0, 80.0, 50.0, 20.0],
        "closing_balance" => &[100.0, 400.0, -350.0, -80.0, -50.0, -20.0],
    )
    .expect("tb df")
}

fn plain_sales_fixture() -> DataFrame {
    df!(
        "order_date" => &["2026-08-01", "2026-08-15", "2026-09-01", "2026-09-15", "2026-10-01", "2026-10-15"],
        "region" => &["North", "South", "East", "West", "North", "East"],
        "category" => &["Hardware", "Software", "Services", "Hardware", "Software", "Services"],
        "channel" => &["Direct", "Partner", "Online", "Direct", "Partner", "Online"],
        "revenue" => &[1400.0, 2200.0, 950.0, 1650.0, 2400.0, 1100.0],
        "margin_pct" => &[28.0, 62.0, 45.0, 30.0, 64.0, 48.0],
    )
    .expect("sales df")
}

fn bad_column_fixture() -> DataFrame {
    df!(
        "order_date" => &["2026-09-01", "2026-09-15", "2026-10-01", "2026-10-15", "2026-10-20", "2026-10-25"],
        "region" => &["North", "South", "East", "North", "South", "East"],
        "category" => &["A", "B", "C", "A", "B", "C"],
        "amount" => &[100.0, 200.0, 150.0, 120.0, 220.0, 180.0],
        "messy_col" => &["100", "250.5", "N/A", "TBD", "300", "unknown"],
    )
    .expect("bad df")
}

/// The dates as the app loads them (R3: a trend is drawn over a Date column, never over text).
fn as_loaded(df: DataFrame) -> DataFrame {
    let dates: Vec<String> = df.get_column_names().iter().filter(|n| n.contains("date")).map(|n| n.to_string()).collect();
    df.lazy().with_columns(dates.iter().map(|c| col(c.as_str()).cast(DataType::Date)).collect::<Vec<_>>()).collect().expect("dates")
}

#[test]
fn ds6_five_fixtures_produce_reconciled_deterministic_plans() {
    let fixtures = [
        ("deposits", deposit_fixture(), TableShape::Deposit, false),
        ("advances", advances_fixture(), TableShape::Advances, false),
        ("trial_balance", trial_balance_fixture(), TableShape::TrialBalance, false),
        ("sales", plain_sales_fixture(), TableShape::Generic, false),
        ("bad_table", bad_column_fixture(), TableShape::Generic, true),
    ];

    for (name, df, expected_shape, expect_notice) in fixtures {
        let df = as_loaded(df);
        let plan1 = explore_table(&df, name);
        let plan2 = explore_table(&df, name);

        // Determinism: identical JSON
        assert_eq!(
            serde_json::to_string(&plan1).unwrap(),
            serde_json::to_string(&plan2).unwrap(),
            "{name}: explore_table must be 100% deterministic"
        );

        assert_eq!(plan1.shape, expected_shape, "{name}: wrong detected shape");
        assert!(
            (6..=MAX_EXPLORE_TILES).contains(&plan1.tiles.len()),
            "{name}: expected 6..=12 tiles, got {}",
            plan1.tiles.len()
        );
        // R3: a trend needs two dates; the trial balance has one, and the banner says so
        assert!(
            plan1.dropped_tiles.iter().all(|d| name == "trial_balance" && d == "Trend dropped: 'as_of_date' has 1 date, so there is no trend to draw."),
            "{name}: unexpected dropped tiles: {:?}",
            plan1.dropped_tiles
        );

        let notice_count = plan1
            .tiles
            .iter()
            .filter(|t| matches!(t.kind, ExploreTileKind::Notice { .. }))
            .count();
        if expect_notice {
            assert!(notice_count >= 1, "{name}: expected at least one Notice tile for mixed-type column");
        } else {
            assert_eq!(notice_count, 0, "{name}: clean table must produce 0 Notice tiles");
        }

        // Verify reconciliation of every KPI sum & bar/donut sum to DataFrame column sum
        if let (Some(m), Some(expected_tot)) = (&plan1.main_measure, plan1.table_total) {
            let df_sum = df.column(m).unwrap().cast(&DataType::Float64).unwrap().f64().unwrap().sum().unwrap();
            assert!((expected_tot - df_sum).abs() < 1e-6, "{name}: table_total mismatch");
            for tile in &plan1.tiles {
                match &tile.kind {
                    ExploreTileKind::KpiSum { field, total } if field == m => {
                        assert!((total - df_sum).abs() < 1e-6, "{name}: KPI sum mismatch");
                    }
                    ExploreTileKind::TopBar { reconciled_sum, .. } | ExploreTileKind::Donut { reconciled_sum, .. } => {
                        assert!((reconciled_sum - df_sum).abs() < 1e-4, "{name}: chart sum mismatch");
                    }
                    _ => {}
                }
            }
        }

        // Converts cleanly into a DashPage
        let page = one_page(&plan1, "tab_1");
        assert_eq!(page.items.len(), plan1.tiles.len());
        let pages = micro_parquet::explore::explore_plan_to_dashboard_pages(&plan1, "tab_1");
        assert!(pages.iter().all(|p| !p.title.is_empty()));
    }
}
