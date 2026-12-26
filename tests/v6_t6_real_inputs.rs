//! v6 T6: every chart under "More charts and maps" reads real columns. Each number is checked against one worked out here from the
//! same rows, and a table that cannot fill the form is refused.

use micro_parquet::charts::extended::{compute_extended, drawing, extended_layout, number_table, resolve, Drawing, ExtendedData, DASHBOARD_FORMS};
use micro_parquet::charts::wave_a::WaveAChart;
use micro_parquet::charts::wave_b::WaveBChart;
use micro_parquet::project::SavedExtendedChart;
use micro_parquet::treat_as::Roles;
use polars::prelude::*;

const BRANCHES: [&str; 3] = ["Dhaka", "Khulna", "Sylhet"];

fn day(y: i32, m: u32, d: u32) -> i32 {
    (chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap() - chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap()).num_days() as i32
}

struct Row(&'static str, &'static str, i32, f64, f64, f64);

/// Every branch and product on 10 dates in Jan and Feb 2026 and one of 2025: branch, product, date, balance, rate, limit.
fn rows() -> Vec<Row> {
    let mut out = Vec::new();
    let days: Vec<i32> = std::iter::once(day(2025, 12, 31)).chain((0..10).map(|i| day(2026, 1, 4) + i * 4)).collect();
    for (b, branch) in BRANCHES.into_iter().enumerate() {
        for (p, product) in ["Savings", "Term"].into_iter().enumerate() {
            for (i, d) in days.iter().enumerate() {
                let balance = 100.0 * (b + 1) as f64 + 40.0 * p as f64 + ((i * 7 + b * 3) % 11) as f64;
                out.push(Row(branch, product, *d, balance, 4.0 + b as f64 + 3.0 * p as f64, balance * 1.2));
            }
        }
    }
    out
}

fn frame() -> DataFrame {
    let r = rows();
    let d = |f: &dyn Fn(&Row) -> i32| r.iter().map(f).collect::<Vec<i32>>();
    df!(
        "Branch" => r.iter().map(|x| x.0).collect::<Vec<_>>(),
        "Product" => r.iter().map(|x| x.1).collect::<Vec<_>>(),
        "Report Date" => Series::new("d".into(), d(&|x| x.2)).cast(&DataType::Date).unwrap(),
        "Closed" => Series::new("e".into(), d(&|x| x.2 + 9)).cast(&DataType::Date).unwrap(),
        "Balance" => r.iter().map(|x| x.3).collect::<Vec<_>>(),
        "Interest Rate" => r.iter().map(|x| x.4).collect::<Vec<_>>(),
        "Limit" => r.iter().map(|x| x.5).collect::<Vec<_>>(),
    )
    .unwrap()
}

fn cols(df: &DataFrame) -> Vec<(String, DataType)> {
    df.get_columns().iter().map(|c| (c.name().to_string(), c.dtype().clone())).collect()
}

fn work(df: &DataFrame, c: SavedExtendedChart) -> Result<ExtendedData, String> {
    let c = resolve(&c, &cols(df), &Roles::default(), None)?;
    compute_extended(df.clone().lazy(), &c).map_err(|e| format!("{e:#}"))
}

fn chart(kind: &str) -> SavedExtendedChart {
    SavedExtendedChart { id: "c".into(), title: kind.into(), kind: kind.into(), ..Default::default() }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9 * b.abs().max(1.0), "{a} is not {b}");
}

fn wavg(keep: impl Fn(&Row) -> bool) -> f64 {
    let (n, d) = rows().iter().filter(|r| keep(r)).fold((0.0, 0.0), |(n, d), r| (n + r.3 * r.4, d + r.3));
    n / d
}

#[test]
fn t6_a_gauge_shows_the_whole_table_against_the_target_column_or_the_typed_target() {
    let df = frame();
    let sum = |f: &dyn Fn(&Row) -> f64| rows().iter().map(f).sum::<f64>();
    let e = work(&df, SavedExtendedChart { val_col: "Balance".into(), target_col: "Limit".into(), ..chart("Gauge") }).unwrap();
    let Some(Drawing::A(WaveAChart::Gauge { value, target, target_label, max, .. })) = &e.own else { panic!("{:?}", e.own) };
    close(*value, sum(&|r| r.3));
    close(*target, sum(&|r| r.5));
    assert!(target_label == "Limit" && max > target);
    // a rate is the balance-weighted average, against a typed target
    let e = work(&df, SavedExtendedChart { val_col: "Interest Rate".into(), target: Some(7.5), ..chart("Gauge") }).unwrap();
    let Some(Drawing::A(WaveAChart::Gauge { value, target, unit, .. })) = &e.own else { panic!() };
    close(*value, wavg(|_| true));
    assert_eq!((*target, unit.as_str()), (7.5, "%"));
    assert_eq!(e.chart.weight_col, "Balance");
    // no target, or one in another unit: refused, never made up
    assert!(work(&df, chart("Gauge")).unwrap_err().contains("needs a target"));
    let e = work(&df, SavedExtendedChart { val_col: "Balance".into(), target_col: "Interest Rate".into(), ..chart("Gauge") }).unwrap_err();
    assert!(e.contains("one is a rate"), "{e}");
}

#[test]
fn t6_small_multiples_draws_each_category_over_the_real_dates() {
    let df = frame();
    let e = work(&df, SavedExtendedChart { val_col: "Interest Rate".into(), ..chart("Small Multiples") }).unwrap();
    assert_eq!((e.chart.cat_col.as_str(), e.chart.date_col.as_str()), ("Branch", "Report Date"));
    let Some(Drawing::A(WaveAChart::SmallMultiples { periods, at, panels, .. })) = &e.own else { panic!() };
    assert_eq!((periods.len(), periods[0].as_str(), periods[10].as_str()), (11, "31 Dec 2025", "09 Feb 2026"));
    close(at[1], 4.0 / 40.0);
    for (name, v) in panels {
        assert_eq!(v.len(), 11);
        close(v[3].unwrap(), wavg(|r| r.0 == name && r.2 == day(2026, 1, 12)));
    }
    // a period a category has no rows in is a gap; Top N keeps the rest in Other
    let part = df.clone().lazy().filter(col("Branch").neq(lit("Sylhet")).or(col("Report Date").gt(lit(day(2026, 1, 12)).cast(DataType::Date)))).collect().unwrap();
    let e = work(&part, SavedExtendedChart { val_col: "Balance".into(), top_n: Some(1), ..chart("Small Multiples") }).unwrap();
    let Some(Drawing::A(WaveAChart::SmallMultiples { panels, .. })) = &e.own else { panic!() };
    assert_eq!(panels.iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["Sylhet", "Other"]);
    assert_eq!((panels[0].1[0], panels[0].1[3]), (None, None));
    close(panels[1].1[10].unwrap(), rows().iter().filter(|r| r.0 != "Sylhet" && r.2 == day(2026, 2, 9)).map(|r| r.3).sum());
    // a table without a date asks for the period
    let none = df.drop_many(["Report Date", "Closed"]);
    assert_eq!(work(&none, chart("Small Multiples")).unwrap_err(), "Pick a column for Period");
    // month names are put in calendar order
    let m = df!("Branch" => ["A", "A", "A"], "Month" => ["Mar-2026", "Jan-2026", "Feb-2026"], "Balance" => [3.0, 1.0, 2.0]).unwrap();
    let e = work(&m, SavedExtendedChart { date_col: "Month".into(), ..chart("Small Multiples") }).unwrap();
    let Some(Drawing::A(WaveAChart::SmallMultiples { panels, .. })) = &e.own else { panic!() };
    assert_eq!(panels[0].1, [Some(1.0), Some(2.0), Some(3.0)]);
}

#[test]
fn t6_the_rings_the_calendar_the_candles_and_the_timeline_read_real_columns() {
    let df = frame();
    let e = work(&df, SavedExtendedChart { val_col: "Balance".into(), ..chart("Sunburst") }).unwrap();
    let Some(Drawing::B(WaveBChart::Sunburst { roots, .. })) = &e.own else { panic!() };
    assert_eq!((roots.len(), e.chart.level2_col.as_str()), (3, "Product"));
    for r in roots {
        for k in &r.children {
            close(k.value.unwrap(), rows().iter().filter(|x| x.0 == r.name && x.1 == k.name).map(|x| x.3).sum());
        }
    }
    assert!(work(&df, SavedExtendedChart { val_col: "Interest Rate".into(), ..chart("Sunburst") }).unwrap_err().contains("rates don't add up"));

    let on = |d: i32| rows().iter().filter(|r| r.2 == d).map(|r| r.3).sum::<f64>();
    let e = work(&df, SavedExtendedChart { val_col: "Balance".into(), ..chart("Calendar") }).unwrap();
    let Some(Drawing::B(WaveBChart::CalendarHeatmap { year, entries, .. })) = &e.own else { panic!() };
    assert_eq!((*year, entries.len(), entries[0].0.as_str()), (2026, 10, "2026-01-04"));
    close(entries[0].1, on(day(2026, 1, 4)));
    assert!(e.notes[0].contains("1 earlier dates"), "{:?}", e.notes);

    let e = work(&df, SavedExtendedChart { val_col: "Balance".into(), ..chart("Candlestick") }).unwrap();
    let Some(Drawing::B(WaveBChart::Candlestick { points, .. })) = &e.own else { panic!() };
    let jan: Vec<f64> = (0..7).map(|i| on(day(2026, 1, 4) + i * 4)).collect();
    // a week holds one or two dates here, so the candles are weeks or months, whichever has two dates in most
    let c = points.iter().find(|p| p.label == "Jan 2026").unwrap_or_else(|| panic!("{points:?}"));
    close(c.open, jan[0]);
    close(c.close, jan[6]);
    close(c.high, jan.iter().copied().fold(f64::MIN, f64::max));
    close(c.low, jan.iter().copied().fold(f64::MAX, f64::min));

    let e = work(&df, SavedExtendedChart { cat_col: "Branch".into(), ..chart("Gantt") }).unwrap();
    let Some(Drawing::B(WaveBChart::GanttTimeline { first_day, tasks, .. })) = &e.own else { panic!() };
    assert_eq!((first_day.as_str(), tasks[0].start_day, tasks[0].end_day), ("2025-12-31", 0, 49));
    let back = work(&df, SavedExtendedChart { cat_col: "Branch".into(), date_col: "Closed".into(), end_col: "Report Date".into(), ..chart("Gantt") }).unwrap_err();
    assert!(back.contains("on or after"), "{back}");
}

#[test]
fn t6_a_rate_is_weighted_in_every_category_form_and_in_other() {
    let df = frame();
    let c = SavedExtendedChart { cat_col: "Branch".into(), val_col: "Balance".into(), val2_col: "Interest Rate".into(), top_n: Some(1), ..chart("Combo") };
    let e = work(&df, c.clone()).unwrap();
    assert_eq!(e.pairs.cats, ["Sylhet", "Other"]);
    close(e.pairs.v2[0], wavg(|r| r.0 == "Sylhet"));
    close(e.pairs.v2[1], wavg(|r| r.0 != "Sylhet"));
    let none = df.drop_many(["Balance"]);
    let e = work(&none, SavedExtendedChart { val_col: "Limit".into(), ..c }).unwrap_err();
    assert!(e.contains("weighted by a balance"), "{e}");
}

#[test]
fn t6_every_form_is_drawn_and_goes_into_excel_with_its_own_numbers() {
    let df = frame();
    let shots = std::env::var("V6T6_WRITE_SHOTS").ok().map(std::path::PathBuf::from);
    let d = std::env::temp_dir().join(format!("mp_t6_{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    // Wave D has its own test, tests/v6_wave_d.rs
    for kind in DASHBOARD_FORMS.into_iter().take(11) {
        let c = SavedExtendedChart { target: Some(8000.0), val_col: if kind == "Gantt" { String::new() } else { "Balance".into() }, ..chart(kind) };
        let e = work(&df, c).unwrap_or_else(|x| panic!("{kind}: {x}"));
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(720.0, 400.0));
        for dark in [false, true] {
            let l = extended_layout(&e, kind, rect, dark).unwrap();
            assert!(!l.prims.is_empty() && l.texts.len() > 2, "{kind}");
            for t in &l.texts {
                assert!(t.rect.min.x >= -1.0 && t.rect.max.x <= 760.0 && t.rect.max.y <= 402.0, "{kind}: '{}' {:?}", t.text, t.rect);
            }
            if let Some(p) = &shots {
                let look = if dark { "dark" } else { "light" };
                std::fs::write(p.join(format!("{}-{look}.svg", kind.to_lowercase().replace(' ', "-"))), micro_parquet::charts::svg::layout_svg(&l, kind)).unwrap();
            }
        }
        let option = drawing(&e, kind).unwrap().echarts(false, &e.notes);
        assert!(option["series"].as_array().is_some_and(|s| !s.is_empty()), "{kind}");
        if let Some(p) = &shots {
            std::fs::write(p.join(format!("{}.html", kind.to_lowercase().replace(' ', "-"))), micro_parquet::charts::echarts::render_standalone_echarts_html(kind, &option, None)).unwrap();
        }
        let (head, rows) = number_table(&e);
        assert!(!rows.is_empty() && rows.iter().all(|r| r.len() == head.len()), "{kind}: {head:?}");
        let info = micro_parquet::charts::xlsx::write_extended_xlsx(&d.join(format!("{kind}.xlsx")), &e).unwrap();
        let native = !["Gauge", "Sunburst", "Calendar", "Candlestick", "Gantt"].contains(&kind);
        assert_eq!(info.charts, native as usize, "{kind}");
        assert!(native || info.note.is_some_and(|n| n.contains("holds its numbers")), "{kind} says that Excel shows numbers only");
    }
}
