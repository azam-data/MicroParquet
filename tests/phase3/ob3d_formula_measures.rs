//! OB3d — DAX-Style Formula Measures Tests Against Hand-Worked Numbers.

use polars::prelude::*;

use micro_parquet::formula_measures::{
    test_formula_live, EvalValue, FilterContext, FormulaEngine,
};

fn sample_sales_df() -> DataFrame {
    df![
        "Region"  => ["Dhaka", "Dhaka", "Dhaka", "Chattogram", "Chattogram", "Sylhet", "ZeroZone"],
        "Month"   => ["2026-01", "2026-02", "2026-03", "2026-01", "2026-02", "2026-01", "2026-01"],
        "revenue" => [100.0, 150.0, 250.0, 200.0, 100.0, 200.0, 0.0],
        "cost"    => [60.0,  90.0,  150.0, 140.0, 70.0,  120.0, 0.0],
    ]
    .unwrap()
}

#[test]
fn ob3d_arithmetic_fixed_filter_all_share_and_memoization_match_hand_worked_numbers() {
    let df = sample_sales_df();
    let mut eng = FormulaEngine::new();
    eng.define("Revenue", "SUM(revenue)").unwrap();
    eng.define("Cost", "SUM(cost)").unwrap();
    eng.define("MarginF32", "[Revenue] - [Cost]").unwrap();
    eng.define("MarginPct", "DIVIDE([MarginF32], [Revenue])").unwrap();
    eng.define("DhakaRev", "CALCULATE([Revenue], Region = \"Dhaka\")").unwrap();
    eng.define("AllRegionRev", "CALCULATE([Revenue], ALL(Region))").unwrap();
    eng.define("RevShare", "DIVIDE([Revenue], CALCULATE([Revenue], ALL(Region)))").unwrap();

    // Hand-worked totals:
    // Dhaka: rev=500, cost=300, margin=200, pct=0.40
    // Chattogram: rev=300, cost=210, margin=90, pct=0.30
    // Sylhet: rev=200, cost=120, margin=80, pct=0.40
    // ZeroZone: rev=0, cost=0
    // Grand total rev = 1000.0
    let mut share_sum = 0.0;
    for (region, exp_rev, exp_margin, exp_share) in [
        ("Dhaka", 500.0, 200.0, 0.50),
        ("Chattogram", 300.0, 90.0, 0.30),
        ("Sylhet", 200.0, 80.0, 0.20),
    ] {
        let mut ctx = FilterContext::new();
        ctx.insert("Region".into(), region.into());

        let rev = eng.eval_str(&df, "[Revenue]", &ctx).unwrap().as_number().unwrap();
        let margin = eng.eval_str(&df, "[MarginF32]", &ctx).unwrap().as_number().unwrap();
        let dhaka_fixed = eng.eval_str(&df, "[DhakaRev]", &ctx).unwrap().as_number().unwrap();
        let all_rev = eng.eval_str(&df, "[AllRegionRev]", &ctx).unwrap().as_number().unwrap();
        let share = eng.eval_str(&df, "[RevShare]", &ctx).unwrap().as_number().unwrap();

        assert!((rev - exp_rev).abs() < 1e-9, "{region} rev");
        assert!((margin - exp_margin).abs() < 1e-9, "{region} margin");
        assert!((dhaka_fixed - 500.0).abs() < 1e-9, "{region} fixed Dhaka filter");
        assert!((all_rev - 1000.0).abs() < 1e-9, "{region} ALL(Region) total");
        assert!((share - exp_share).abs() < 1e-9, "{region} share");
        share_sum += share;
    }
    assert!((share_sum - 1.0).abs() < 1e-9, "shares across regions sum to 1.0");
    assert!(
        eng.cache_hits > 0,
        "memoized FormulaEngine must reuse cached ALL(Region) & sub-expressions across cells"
    );

    // Safe DIVIDE on ZeroZone explains divide-by-zero loudly (never silently 0.0)
    let mut zctx = FilterContext::new();
    zctx.insert("Region".into(), "ZeroZone".into());
    let zero_pct = eng.eval_str(&df, "[MarginPct]", &zctx).unwrap();
    assert!(
        matches!(&zero_pct, EvalValue::Blank { reason } if reason.contains("denominator is 0")),
        "expected loud divide-by-zero explanation, got {:?}",
        zero_pct
    );
    // Explicit fallback in DIVIDE(num, den, -1)
    let fallback = eng
        .eval_str(&df, "DIVIDE([MarginF32], [Revenue], -1)", &zctx)
        .unwrap()
        .as_number()
        .unwrap();
    assert!((fallback - (-1.0)).abs() < 1e-9);
}

#[test]
fn ob3d_rank_running_total_cycle_detection_and_live_editor_preview() {
    let df = sample_sales_df();
    let mut eng = FormulaEngine::new();
    eng.define("Revenue", "SUM(revenue)").unwrap();
    eng.define("RevRank", "RANK([Revenue], Region)").unwrap();
    eng.define("CumRev", "RUNNING_TOTAL([Revenue], Month)").unwrap();

    // Rank across Region: Dhaka (500)=1, Chattogram (300)=2, Sylhet (200)=3, ZeroZone (0)=4
    for (region, exp_rank) in [
        ("Dhaka", 1.0),
        ("Chattogram", 2.0),
        ("Sylhet", 3.0),
        ("ZeroZone", 4.0),
    ] {
        let mut ctx = FilterContext::new();
        ctx.insert("Region".into(), region.into());
        let r = eng.eval_str(&df, "[RevRank]", &ctx).unwrap().as_number().unwrap();
        assert!((r - exp_rank).abs() < 1e-9, "rank for {region}: got {r}, want {exp_rank}");
    }

    // Running total across Month for Dhaka: 2026-01=100, 2026-02=250, 2026-03=500
    for (month, exp_cum) in [("2026-01", 100.0), ("2026-02", 250.0), ("2026-03", 500.0)] {
        let mut ctx = FilterContext::new();
        ctx.insert("Region".into(), "Dhaka".into());
        ctx.insert("Month".into(), month.into());
        let cum = eng.eval_str(&df, "[CumRev]", &ctx).unwrap().as_number().unwrap();
        assert!((cum - exp_cum).abs() < 1e-9, "running total for {month}: got {cum}, want {exp_cum}");
    }

    // Circular reference detection
    eng.define("A", "[B] + 1").unwrap();
    eng.define("B", "[A] + 1").unwrap();
    let err = eng
        .eval_str(&df, "[A]", &FilterContext::new())
        .expect_err("circular measure reference must fail loudly");
    assert!(err.to_string().contains("Circular"));

    // Live formula editor preview helper
    let bad = test_formula_live(&mut eng, &df, "SUM(", &FilterContext::new());
    assert!(!bad.syntax_ok && bad.error.is_some());
    let good = test_formula_live(&mut eng, &df, "SUM(revenue) / 2", &FilterContext::new());
    assert!(good.syntax_ok);
    assert!((good.value.unwrap().as_number().unwrap() - 500.0).abs() < 1e-9);
}

#[test]
fn ob3d_dax_blank_arithmetic_and_numeric_date_running_total_order() {
    // 1. DAX BLANK + 5 = 5, 5 - BLANK = 5, BLANK - 5 = -5
    let df_blank = df![
        "Region"  => ["Dhaka"],
        "revenue" => [100.0],
    ]
    .unwrap();
    let mut eng = FormulaEngine::new();
    eng.define("Rev", "SUM(revenue)").unwrap();
    let mut missing_ctx = FilterContext::new();
    missing_ctx.insert("Region".into(), "NoSuchRegion".into());
    let add_res = eng.eval_str(&df_blank, "[Rev] + 5", &missing_ctx).unwrap().as_number().unwrap();
    assert!((add_res - 5.0).abs() < 1e-9, "BLANK + 5 must equal 5");
    let sub_res = eng.eval_str(&df_blank, "5 - [Rev]", &missing_ctx).unwrap().as_number().unwrap();
    assert!((sub_res - 5.0).abs() < 1e-9, "5 - BLANK must equal 5");

    // 2. Numeric RUNNING_TOTAL: 9 comes BEFORE 10 (not lexicographical "10" < "9")
    let df_num = df![
        "Day" => ["9", "10", "2"],
        "amt" => [30.0, 40.0, 10.0],
    ]
    .unwrap();
    let mut eng_num = FormulaEngine::new();
    eng_num.define("Amt", "SUM(amt)").unwrap();
    eng_num.define("CumAmt", "RUNNING_TOTAL([Amt], Day)").unwrap();
    let mut c9 = FilterContext::new();
    c9.insert("Day".into(), "9".into());
    assert!((eng_num.eval_str(&df_num, "[CumAmt]", &c9).unwrap().as_number().unwrap() - 40.0).abs() < 1e-9);
    let mut c10 = FilterContext::new();
    c10.insert("Day".into(), "10".into());
    assert!((eng_num.eval_str(&df_num, "[CumAmt]", &c10).unwrap().as_number().unwrap() - 80.0).abs() < 1e-9);

    // 3. D/M/Y date RUNNING_TOTAL: 15/01/2026 comes BEFORE 02/02/2026
    let df_dmy = df![
        "Date" => ["15/01/2026", "02/02/2026"],
        "amt"  => [100.0, 250.0],
    ]
    .unwrap();
    let mut eng_dmy = FormulaEngine::new();
    eng_dmy.define("Amt", "SUM(amt)").unwrap();
    eng_dmy.define("CumAmt", "RUNNING_TOTAL([Amt], Date)").unwrap();
    let mut c_jan = FilterContext::new();
    c_jan.insert("Date".into(), "15/01/2026".into());
    assert!((eng_dmy.eval_str(&df_dmy, "[CumAmt]", &c_jan).unwrap().as_number().unwrap() - 100.0).abs() < 1e-9);
    let mut c_feb = FilterContext::new();
    c_feb.insert("Date".into(), "02/02/2026".into());
    assert!((eng_dmy.eval_str(&df_dmy, "[CumAmt]", &c_feb).unwrap().as_number().unwrap() - 350.0).abs() < 1e-9);
}

#[test]
fn group_a_rank_1000_categories_on_1m_rows_under_5s() {
    let n: usize = 1_000_000;
    let k: usize = 1_000;
    let cats: Vec<String> = (0..n).map(|i| format!("Cat_{:04}", i % k)).collect();
    // Category c appears 1,000 times with value (c + 1), so total(Cat_c) = 1000 * (c + 1).
    // Highest total is Cat_0999 (rank 1), lowest is Cat_0000 (rank 1000).
    let vals: Vec<f64> = (0..n).map(|i| ((i % k) + 1) as f64).collect();
    let df = DataFrame::new(vec![
        Series::new("Category".into(), cats),
        Series::new("Amount".into(), vals),
    ])
    .expect("build 1M df");

    let mut eng = FormulaEngine::new();
    eng.define("Total", "SUM(Amount)").unwrap();
    eng.define("CatRank", "RANK([Total], Category)").unwrap();

    let t0 = std::time::Instant::now();
    for c in 0..k {
        let mut ctx = FilterContext::new();
        ctx.insert("Category".into(), format!("Cat_{c:04}"));
        let r = eng
            .eval_str(&df, "[CatRank]", &ctx)
            .expect("eval rank")
            .as_number()
            .expect("numeric rank");
        let expected_rank = (k - c) as f64;
        assert!(
            (r - expected_rank).abs() < 1e-9,
            "Cat_{c:04}: got rank {r}, expected {expected_rank}"
        );
    }
    let elapsed = t0.elapsed();
    // In release builds this runs in < 0.2s; allow generous headroom in unoptimized debug mode
    // while strictly enforcing < 5s in release mode.
    #[cfg(not(debug_assertions))]
    assert!(
        elapsed.as_secs_f64() < 5.0,
        "RANK over 1,000 categories on 1M rows took {:.2}s (limit 5s)",
        elapsed.as_secs_f64()
    );
    #[cfg(debug_assertions)]
    assert!(
        elapsed.as_secs_f64() < 15.0,
        "RANK over 1,000 categories on 1M rows took {:.2}s in debug mode",
        elapsed.as_secs_f64()
    );
}

#[test]
fn group_g_running_total_month_names_and_mixed_keys_error() {
    // 1. Short month names Jan..Dec sort in calendar order, NOT alphabetically (Apr, Dec, Feb, Jan, Mar)
    let df_short = df![
        "Month" => ["Apr", "Jan", "Dec", "Mar", "Feb"],
        "amt"   => [40.0, 10.0, 120.0, 30.0, 20.0],
    ]
    .unwrap();
    let mut eng = FormulaEngine::new();
    eng.define("Amt", "SUM(amt)").unwrap();
    eng.define("Cum", "RUNNING_TOTAL([Amt], Month)").unwrap();
    for (m, expected) in [("Jan", 10.0), ("Feb", 30.0), ("Mar", 60.0), ("Apr", 100.0), ("Dec", 220.0)] {
        let mut ctx = FilterContext::new();
        ctx.insert("Month".into(), m.into());
        let got = eng.eval_str(&df_short, "[Cum]", &ctx).unwrap().as_number().unwrap();
        assert!((got - expected).abs() < 1e-9, "short month {m}: expected {expected}, got {got}");
    }

    // 2. Full month names January..December sort in calendar order
    let df_full = df![
        "Month" => ["October", "January", "September", "February"],
        "amt"   => [100.0, 10.0, 90.0, 20.0],
    ]
    .unwrap();
    let mut eng_full = FormulaEngine::new();
    eng_full.define("Amt", "SUM(amt)").unwrap();
    eng_full.define("Cum", "RUNNING_TOTAL([Amt], Month)").unwrap();
    for (m, expected) in [("January", 10.0), ("February", 30.0), ("September", 120.0), ("October", 220.0)] {
        let mut ctx = FilterContext::new();
        ctx.insert("Month".into(), m.into());
        let got = eng_full.eval_str(&df_full, "[Cum]", &ctx).unwrap().as_number().unwrap();
        assert!((got - expected).abs() < 1e-9, "full month {m}: expected {expected}, got {got}");
    }

    // 3. Mixing dates and non-date text returns an explicit error instead of inconsistent sorting
    let df_mixed = df![
        "Period" => ["2026-01-31", "Total", "2026-02-28"],
        "amt"    => [100.0, 300.0, 200.0],
    ]
    .unwrap();
    let mut eng_mixed = FormulaEngine::new();
    eng_mixed.define("Amt", "SUM(amt)").unwrap();
    eng_mixed.define("Cum", "RUNNING_TOTAL([Amt], Period)").unwrap();
    let mut ctx = FilterContext::new();
    ctx.insert("Period".into(), "2026-01-31".into());
    let err = eng_mixed
        .eval_str(&df_mixed, "[Cum]", &ctx)
        .expect_err("mixed date and non-date text must return an explicit error");
    assert!(
        err.to_string().contains("mix dates/months"),
        "expected mixed-key error message, got: {err}"
    );
}


