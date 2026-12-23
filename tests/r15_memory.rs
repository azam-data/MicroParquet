//! R15: memory with a 1,000,000-row table and a 12-tile dashboard, and the studio's numbers against a copy of the table.
//! Slow in a debug build (about ten minutes), so it only runs when asked:
//! `cargo test --test r15_memory -- --ignored --nocapture`

use micro_parquet::charts::extended::pairs_of_lazy;
use micro_parquet::charts::spec::{ChartAgg, ChartKind, ChartSpec};
use micro_parquet::dashboard::{compute_item, ItemRequest, ItemSource};
use micro_parquet::engine::compile_tab_lazy;
use micro_parquet::models::*;
use micro_parquet::project::SavedExtendedChart;
use polars::prelude::*;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

const ROWS: usize = 1_000_000;

fn rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse::<f64>().ok())))
        .unwrap_or(0.0)
        / 1024.0
}

/// The highest resident memory (MB) seen while `f` runs, sampled every 10 ms.
fn peak_while<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let stop = Arc::new(AtomicBool::new(false));
    let peak = Arc::new(AtomicU64::new(0));
    let (s, p) = (stop.clone(), peak.clone());
    let h = std::thread::spawn(move || {
        while !s.load(Ordering::Relaxed) {
            p.fetch_max((rss_mb() * 10.0) as u64, Ordering::Relaxed);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    });
    let out = f();
    stop.store(true, Ordering::Relaxed);
    let _ = h.join();
    (out, peak.load(Ordering::Relaxed) as f64 / 10.0)
}

fn write_parquet(path: &std::path::Path) {
    let branches = ["Dhaka", "Chattogram", "Sylhet", "Khulna", "Rajshahi", "Barishal", "Rangpur", "Mymensingh", "Cumilla", "Bogura", "Gazipur", "Narayanganj"];
    let products = ["Savings", "Current", "FDR", "DPS"];
    let mut df = DataFrame::new(vec![
        Series::new("Branch".into(), (0..ROWS).map(|i| branches[i % 12]).collect::<Vec<_>>()),
        Series::new("Product".into(), (0..ROWS).map(|i| products[i % 4]).collect::<Vec<_>>()),
        Series::new("Account".into(), (0..ROWS).map(|i| format!("AC{:010}", i)).collect::<Vec<_>>()),
        Series::new("Customer".into(), (0..ROWS).map(|i| format!("Customer name {:07}", i % 90_000)).collect::<Vec<_>>()),
        Series::new("Balance".into(), (0..ROWS).map(|i| ((i * 7919) % 100_000) as f64 * 1000.0 + 0.25).collect::<Vec<_>>()),
        Series::new("Revenue".into(), (0..ROWS).map(|i| ((i * 37) % 5_000) as f64 + 0.5).collect::<Vec<_>>()),
        Series::new("Rate".into(), (0..ROWS).map(|i| 4.0 + ((i * 37) % 900) as f64 / 100.0).collect::<Vec<_>>()),
    ])
    .unwrap();
    ParquetWriter::new(std::fs::File::create(path).unwrap()).finish(&mut df).unwrap();
}

#[test]
#[ignore]
fn r15_a_million_rows_and_twelve_tiles_stay_under_two_gigabytes() {
    let d = std::env::temp_dir().join(format!("mp_r15_mem_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let path = d.join("million.parquet");
    write_parquet(&path);
    let src = TabSource::SingleFile { path: path.clone(), is_parquet: true, config: IngestionConfig::default() };
    let base = rss_mb();
    println!("RSS before the dashboard: {base:.0} MB");

    // the studio: the numbers worked out by Polars, against a copy of the whole table (what it kept before R15)
    let lf = compile_tab_lazy(&src, &[], &d).unwrap();
    let (pairs, studio_peak) = peak_while(|| pairs_of_lazy(lf.clone(), "Branch", "Balance", "Revenue", None).unwrap());
    assert_eq!(pairs.rows, ROWS);
    println!("peak RSS, studio numbers (group-by only): {studio_peak:.0} MB");
    let (copy, copy_peak) = peak_while(|| compile_tab_lazy(&src, &[], &d).unwrap().with_streaming(true).collect().unwrap());
    println!("peak RSS, studio before R15 (a copy of the table, {:.0} MB of columns): {copy_peak:.0} MB", copy.estimated_size() as f64 / 1_048_576.0);
    assert!(studio_peak <= copy_peak, "the studio's numbers need no more memory than a copy of the table");

    // 12 tiles at once: 4 extended charts, 4 charts, 2 pivots, and 2 more charts
    let ext = |kind: &str| SavedExtendedChart { id: "e".into(), title: kind.into(), kind: kind.into(), cat_col: "Branch".into(), val_col: "Balance".into(), val2_col: "Revenue".into(), top_n: None, tab: "t".into() };
    let bar = |k: ChartKind, cat: &str| ChartSpec { kind: k, category: cat.into(), value: Some("Balance".into()), agg: ChartAgg::Sum, top_n: 20, ..Default::default() };
    let pivot = |rows: &str| PivotSpec { rows: vec![rows.into()], values: vec![PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, weight_col: None, time: None, ..Default::default() }], ..Default::default() };
    let mut sources = Vec::new();
    for k in ["Combo", "Funnel", "Pareto", "Slope"] {
        sources.push(ItemSource::Extended { base: src.clone(), steps: Vec::new(), chart: ext(k) });
    }
    for (k, c) in [(ChartKind::Bar, "Branch"), (ChartKind::Line, "Product"), (ChartKind::Donut, "Product"), (ChartKind::Bar, "Customer"), (ChartKind::Bar, "Product"), (ChartKind::Donut, "Branch")] {
        sources.push(ItemSource::Chart { base: src.clone(), steps: Vec::new(), spec: bar(k, c) });
    }
    for r in ["Branch", "Product"] {
        sources.push(ItemSource::Pivot { base: src.clone(), steps: Vec::new(), spec: pivot(r) });
    }
    assert_eq!(sources.len(), 12);
    let (_, tiles_peak) = peak_while(|| {
        let handles: Vec<_> = sources
            .into_iter()
            .enumerate()
            .map(|(n, source)| {
                let dir = d.clone();
                std::thread::spawn(move || compute_item(&ItemRequest { item_id: format!("i{n}"), source, picks: Vec::new(), drill: Vec::new(), temp_dir: dir }).map(|_| ()))
            })
            .collect();
        for h in handles {
            h.join().unwrap().unwrap();
        }
    });
    println!("peak RSS, 12 tiles at once over {ROWS} rows: {tiles_peak:.0} MB");

    assert!(tiles_peak < 2048.0, "12 tiles over a million rows reached {tiles_peak:.0} MB");
    let _ = std::fs::remove_dir_all(&d);
}
