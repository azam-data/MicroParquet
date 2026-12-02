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
    eng.define("Margin", "[Revenue] - [Cost]").unwrap();
    eng.define("MarginPct", "DIVIDE([Margin], [Revenue])").unwrap();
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
        let margin = eng.eval_str(&df, "[Margin]", &ctx).unwrap().as_number().unwrap();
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
        .eval_str(&df, "DIVIDE([Margin], [Revenue], -1)", &zctx)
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
