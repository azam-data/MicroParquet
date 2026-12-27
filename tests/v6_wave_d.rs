//! The 11 charts of Wave D: each number is checked against one worked out here from the same rows, a table that cannot fill the form
//! is refused, and every output gets the chart. `WAVE_D_PICTURES=<folder>` also writes each drawing as an SVG file there, and keeps the Excel
//! and PDF files.

use micro_parquet::charts::extended::{compute_closing, compute_extended, extended_layout, resolve, table, uses_top_n, Cell, Drawing, ExtendedData, DASHBOARD_FORMS};
use micro_parquet::charts::layout::{ChartLayout, Prim};
use micro_parquet::charts::wave_d::FormD;
use micro_parquet::project::SavedExtendedChart;
use micro_parquet::treat_as::Roles;
use polars::prelude::*;
use std::collections::BTreeMap;

const FORMS: [&str; 11] = ["Spine", "Surplus and Deficit", "Lollipop", "Bump", "Dot Plot", "Dot Strip", "Beeswarm", "Fan Chart", "Marimekko", "Arc", "Flow Map"];
const PLACES: [&str; 10] = ["Dhaka", "Chittagong", "Sylhet", "Khulna", "Rajshahi", "Barishal", "Rangpur", "Mymensingh", "Cox's Bazar", "Bogura"];
const PRODUCTS: [&str; 4] = ["Savings", "Term", "Current", "Notice"];

#[derive(Clone)]
struct Row {
    from: &'static str,
    to: &'static str,
    product: &'static str,
    wing: &'static str,
    date: i32,
    balance: f64,
    rate: f64,
    net: f64,
}

fn day(y: i32, m: u32, d: u32) -> i32 {
    (chrono::NaiveDate::from_ymd_opt(y, m, d).unwrap() - chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap()).num_days() as i32
}

fn month_end(k: usize) -> i32 {
    let (y, m) = (2025 + (k as i32 + 1) / 12, (k as u32 + 1) % 12 + 1);
    day(y, m, 1) - 1
}

/// Every place and product at 20 month-ends from January 2025.
fn rows() -> Vec<Row> {
    let mut out = Vec::new();
    for k in 0..20 {
        for (i, from) in PLACES.into_iter().enumerate() {
            for (j, product) in PRODUCTS.into_iter().enumerate() {
                let wave = ((k * (i + 2) + j * 5) % 13) as f64;
                let size = 40.0 / (i + 1) as f64 + 6.0 * (4 - j) as f64;
                out.push(Row {
                    from,
                    to: PLACES[(i * 3 + j * 2 + 1) % 10],
                    product,
                    wing: if (i + j) % 3 == 0 { "Islamic" } else { "Conventional" },
                    date: month_end(k),
                    balance: (size + wave + k as f64 * (0.4 + 0.15 * (i % 4) as f64)) * 1e6,
                    rate: 3.0 + 0.5 * i as f64 + 1.25 * j as f64 + wave / 10.0,
                    net: ((k as f64 * 0.7 + i as f64).sin() * 9.0 + 1.5) * 1e6,
                });
            }
        }
    }
    out
}

fn frame_of(r: &[Row]) -> DataFrame {
    df!(
        "Branch" => r.iter().map(|x| x.from).collect::<Vec<_>>(),
        "Paid To" => r.iter().map(|x| x.to).collect::<Vec<_>>(),
        "Product" => r.iter().map(|x| x.product).collect::<Vec<_>>(),
        "Wing" => r.iter().map(|x| x.wing).collect::<Vec<_>>(),
        "Report Date" => Series::new("d".into(), r.iter().map(|x| x.date).collect::<Vec<_>>()).cast(&DataType::Date).unwrap(),
        "Balance" => r.iter().map(|x| x.balance).collect::<Vec<_>>(),
        "Interest Rate" => r.iter().map(|x| x.rate).collect::<Vec<_>>(),
        "Net Loss" => r.iter().map(|x| -x.balance).collect::<Vec<_>>(),
        "Net Flow" => r.iter().map(|x| x.net).collect::<Vec<_>>(),
    )
    .unwrap()
}

fn chart(kind: &str) -> SavedExtendedChart {
    let c = |s: &str| s.to_string();
    let base = SavedExtendedChart { id: c("c"), title: c(kind), kind: c(kind), cat_col: c("Branch"), val_col: c("Balance"), date_col: c("Report Date"), ..Default::default() };
    match kind {
        "Spine" => SavedExtendedChart { level2_col: c("Wing"), ..base },
        "Marimekko" => SavedExtendedChart { level2_col: c("Product"), ..base },
        "Flow Map" => SavedExtendedChart { level2_col: c("Paid To"), ..base },
        "Surplus and Deficit" => SavedExtendedChart { val_col: c("Net Flow"), ..base },
        "Dot Strip" => SavedExtendedChart { val_col: c("Interest Rate"), ..base },
        "Beeswarm" => SavedExtendedChart { val_col: c("Interest Rate"), val2_col: c("Balance"), ..base },
        _ => base,
    }
}

/// The chart the way the studio and the dashboard work it out: columns resolved, balances on their last date.
fn work(df: &DataFrame, c: SavedExtendedChart) -> Result<ExtendedData, String> {
    let cols: Vec<(String, DataType)> = df.get_columns().iter().map(|c| (c.name().to_string(), c.dtype().clone())).collect();
    let c = resolve(&c, &cols, &Roles::default(), None)?;
    compute_closing(df.clone().lazy(), &c, &Roles::default()).map_err(|e| format!("{e:#}"))
}

fn form(e: &ExtendedData) -> &FormD {
    let Some(Drawing::D(d)) = &e.own else { panic!("{:?}", e.own) };
    &d.form
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9 * b.abs().max(1.0), "{a} is not {b}");
}

fn last() -> Vec<Row> {
    rows().into_iter().filter(|r| r.date == month_end(19)).collect()
}

fn sum_by<'a>(r: &'a [Row], key: impl Fn(&'a Row) -> &'a str) -> BTreeMap<&'a str, f64> {
    let mut m = BTreeMap::new();
    for x in r {
        *m.entry(key(x)).or_insert(0.0) += x.balance;
    }
    m
}

fn wavg(r: &[Row], keep: impl Fn(&Row) -> bool) -> f64 {
    let (n, d) = r.iter().filter(|r| keep(r)).fold((0.0, 0.0), |(n, d), r| (n + r.balance * r.rate, d + r.balance));
    n / d
}

#[test]
fn lollipop_and_spine_show_the_last_balances_and_put_other_last() {
    let (df, end) = (frame_of(&rows()), last());
    let real = sum_by(&end, |r| r.from);
    let e = work(&df, chart("Lollipop")).unwrap();
    let FormD::Lollipop { items } = form(&e) else { panic!() };
    assert_eq!(items.len(), 10);
    assert!(items.windows(2).all(|w| w[0].1 >= w[1].1));
    items.iter().for_each(|i| close(i.1, real[i.0.as_str()]));
    assert!(e.notes.iter().any(|n| n.contains("closing balance on 31 Aug 2026")), "{:?}", e.notes);
    let e = work(&df, SavedExtendedChart { top_n: Some(2), ..chart("Lollipop") }).unwrap();
    let FormD::Lollipop { items } = form(&e) else { panic!() };
    assert_eq!(items[2].0, "Other");
    close(items.iter().map(|i| i.1).sum(), real.values().sum());
    assert!(items[2].1 > items[1].1, "Other stays last although it is larger");
    // a rate is the balance-weighted average, on the last date too
    let e = work(&df, SavedExtendedChart { val_col: "Interest Rate".into(), ..chart("Lollipop") }).unwrap();
    let FormD::Lollipop { items } = form(&e) else { panic!() };
    items.iter().for_each(|i| close(i.1, wavg(&end, |r| r.from == i.0)));

    let e = work(&df, chart("Spine")).unwrap();
    let FormD::Spine { left, right, items } = form(&e) else { panic!() };
    assert_eq!((left.as_str(), right.as_str()), ("Conventional", "Islamic"));
    for (name, a, b) in items {
        let side = |w: &str| end.iter().filter(|r| r.from == name && r.wing == w).map(|r| r.balance).sum::<f64>();
        close(*a, side("Conventional"));
        close(*b, side("Islamic"));
    }
    let why = work(&df, SavedExtendedChart { level2_col: "Product".into(), ..chart("Spine") }).unwrap_err();
    assert!(why.contains("4 different values") && why.contains("exactly two"), "{why}");
}

#[test]
fn surplus_reads_flows_over_time_and_its_fill_changes_side_where_the_line_crosses() {
    let df = frame_of(&rows());
    let e = work(&df, chart("Surplus and Deficit")).unwrap();
    let FormD::Surplus { periods, value, base, .. } = form(&e) else { panic!() };
    assert_eq!((periods.len(), periods[0].as_str()), (20, "31 Jan 2025"));
    for (k, v) in value.iter().enumerate() {
        close(v.unwrap(), rows().iter().filter(|r| r.date == month_end(k)).map(|r| r.net).sum());
        assert_eq!(base[k], Some(0.0));
    }
    let two = df!("Month" => ["2026-01", "2026-02", "2026-03"], "In" => [10.0, 30.0, 20.0], "Out" => [20.0, 20.0, 20.0]).unwrap();
    let c = SavedExtendedChart { date_col: "Month".into(), val_col: "In".into(), val2_col: "Out".into(), ..chart("Surplus and Deficit") };
    let l = draw(&work(&two, c).unwrap());
    // the line crosses halfway through January's 31 days, then falls to nothing over February's 28: above is 31/2 + 28 against 31/2
    let areas: Vec<f32> = l.prims.iter().filter_map(|p| if let Prim::Tris { tris, .. } = p { Some(tris.iter().map(|t| ((t[1] - t[0]).x * (t[2] - t[0]).y - (t[1] - t[0]).y * (t[2] - t[0]).x).abs() / 2.0).sum()) } else { None }).collect();
    assert_eq!(areas.len(), 2);
    assert!((areas[0] / areas[1] - 43.5 / 15.5).abs() < 0.01, "{areas:?}");
}

#[test]
fn bump_ranks_count_every_category_and_equal_values_share_one() {
    let df = frame_of(&rows());
    let e = work(&df, SavedExtendedChart { top_n: Some(3), ..chart("Bump") }).unwrap();
    let FormD::Bump { periods, lines } = form(&e) else { panic!() };
    assert_eq!((periods.len(), lines.len()), (20, 3));
    for (name, ranks) in lines {
        for (k, x) in ranks.iter().enumerate() {
            let at: Vec<Row> = rows().into_iter().filter(|r| r.date == month_end(k)).collect();
            let sums = sum_by(&at, |r| r.from);
            let (rank, v) = x.unwrap();
            close(v, sums[name.as_str()]);
            assert_eq!(rank, 1 + sums.values().filter(|s| **s > v + 1e-6).count());
        }
    }
    let ends: Vec<usize> = lines.iter().map(|l| l.1[19].unwrap().0).collect();
    assert_eq!(ends, [1, 2, 3], "the first three of the latest period");
    let t = df!("Name" => ["A", "B", "C", "A", "B"], "Year" => ["2025", "2025", "2025", "2026", "2026"], "Sales" => [5.0, 5.0, 1.0, 1.0, 2.0]).unwrap();
    let e = work(&t, SavedExtendedChart { cat_col: "Name".into(), date_col: "Year".into(), val_col: "Sales".into(), ..chart("Bump") }).unwrap();
    let FormD::Bump { lines, .. } = form(&e) else { panic!() };
    let ranks: Vec<(&str, Vec<Option<usize>>)> = lines.iter().map(|l| (l.0.as_str(), l.1.iter().map(|x| x.map(|x| x.0)).collect())).collect();
    assert_eq!(ranks, [("B", vec![Some(1), Some(1)]), ("A", vec![Some(1), Some(2)]), ("C", vec![Some(3), None])]);
}

#[test]
fn dots_are_real_rows_or_real_totals() {
    let (df, end) = (frame_of(&rows()), last());
    let e = work(&df, SavedExtendedChart { val_col: "Interest Rate".into(), ..chart("Dot Plot") }).unwrap();
    let FormD::DotPlot { range: true, items, .. } = form(&e) else { panic!() };
    for (name, lo, hi) in items {
        let r = || rows().into_iter().filter(|r| r.from == name).map(|r| r.rate);
        close(*lo, r().fold(f64::INFINITY, f64::min));
        close(*hi, r().fold(f64::NEG_INFINITY, f64::max));
    }
    let why = work(&df, SavedExtendedChart { val2_col: "Interest Rate".into(), ..chart("Dot Plot") }).unwrap_err();
    assert!(why.contains("can't share an axis"), "{why}");

    let e = work(&df, chart("Dot Strip")).unwrap();
    let FormD::Strip { lines } = form(&e) else { panic!() };
    assert_eq!(lines.iter().flat_map(|l| &l.1).map(|d| d.rows).sum::<usize>(), rows().len());
    for (name, dots) in lines {
        let real: Vec<f64> = rows().into_iter().filter(|r| r.from == name).map(|r| r.rate).collect();
        assert!(dots.iter().all(|d| real.contains(&d.lowest) && real.contains(&d.highest)));
    }
    let e = work(&df, SavedExtendedChart { top_n: Some(4), ..chart("Dot Strip") }).unwrap();
    let FormD::Strip { lines } = form(&e) else { panic!() };
    assert_eq!((lines.len(), lines[4].0.as_str()), (5, "Other"));
    assert_eq!(lines.iter().flat_map(|l| &l.1).map(|d| d.rows).sum::<usize>(), rows().len());

    let e = work(&df, chart("Beeswarm")).unwrap();
    let FormD::Beeswarm { dots, .. } = form(&e) else { panic!() };
    let sums = sum_by(&end, |r| r.from);
    assert_eq!(dots.len(), 10);
    for d in dots {
        close(d.value, wavg(&end, |r| r.from == d.name));
        close(d.size.unwrap(), sums[d.name.as_str()]);
    }
    let many = df!("Id" => (0..501).map(|i| format!("A{i}")).collect::<Vec<_>>(), "Amount" => (0..501).map(f64::from).collect::<Vec<_>>()).unwrap();
    let c = SavedExtendedChart { cat_col: "Id".into(), val_col: "Amount".into(), val2_col: String::new(), ..chart("Beeswarm") };
    assert!(work(&many, c.clone()).unwrap_err().contains("up to 500 dots"));
    let l = draw(&work(&many, SavedExtendedChart { top_n: Some(400), ..c }).unwrap());
    let dots: Vec<(egui::Pos2, f32)> = l.prims.iter().filter_map(|p| if let Prim::Circle { c, r, .. } = p { Some((*c, *r)) } else { None }).collect();
    assert_eq!(dots.len(), 400);
    for (i, a) in dots.iter().enumerate() {
        assert!(dots[..i].iter().all(|b| (a.0 - b.0).length() > a.1 + b.1 - 0.1), "no dot hides another");
    }
}

#[test]
fn the_fan_starts_from_real_months_and_widens() {
    let df = frame_of(&rows());
    let e = work(&df, SavedExtendedChart { months_ahead: Some(9), ..chart("Fan Chart") }).unwrap();
    let FormD::Fan { periods, actual, point, bands } = form(&e) else { panic!() };
    assert_eq!((actual.len(), point.len(), bands.len(), periods.len()), (20, 9, 9, 29));
    assert_eq!((periods[19].as_str(), periods[20].as_str()), ("Aug 2026", "Sep 2026"));
    for (k, v) in actual.iter().enumerate() {
        close(*v, rows().iter().filter(|r| r.date == month_end(k)).map(|r| r.balance).sum());
    }
    assert!(bands.windows(2).all(|w| w[1][3] - w[1][2] >= w[0][3] - w[0][2]));
    assert!(bands.iter().zip(point).all(|(b, p)| b[2] <= b[0] && b[0] <= *p && *p <= b[1] && b[1] <= b[3]));
    assert!(e.notes.iter().any(|n| n.contains("estimate")), "{:?}", e.notes);
    // several dates in a month: a balance is the one of the month's last date, a flow adds up
    let mut daily = rows();
    daily.extend(rows().into_iter().map(|r| Row { date: r.date - 10, balance: r.balance * 3.0, ..r }));
    let daily = frame_of(&daily);
    let FormD::Fan { actual: again, .. } = form(&work(&daily, chart("Fan Chart")).unwrap()).clone() else { panic!() };
    again.iter().zip(actual).for_each(|(a, b)| close(*a, *b));
    let FormD::Fan { actual: flow, .. } = form(&work(&daily, SavedExtendedChart { val_col: "Net Flow".into(), ..chart("Fan Chart") }).unwrap()).clone() else { panic!() };
    close(flow[3], 2.0 * rows().iter().filter(|r| r.date == month_end(3)).map(|r| r.net).sum::<f64>());
    // too short, or a month missing: refused
    let part = |keep: &dyn Fn(usize) -> bool| frame_of(&rows().into_iter().filter(|r| (0..20).any(|k| keep(k) && r.date == month_end(k))).collect::<Vec<_>>());
    assert!(work(&part(&|k| k < 5), chart("Fan Chart")).unwrap_err().contains("at least 6"));
    assert!(work(&part(&|k| k != 7), chart("Fan Chart")).unwrap_err().contains("no month between Jul 2025 and Sep 2025"));
}

#[test]
fn shares_add_up_to_the_total_and_refuse_what_has_no_share() {
    let (df, end) = (frame_of(&rows()), last());
    let total: f64 = end.iter().map(|r| r.balance).sum();
    let e = work(&df, SavedExtendedChart { top_n: Some(4), ..chart("Marimekko") }).unwrap();
    let FormD::Marimekko { parts, columns } = form(&e) else { panic!() };
    assert_eq!((parts.len(), columns.len(), columns[4].0.as_str()), (4, 5, "Other"));
    close(columns.iter().flat_map(|c| &c.1).sum(), total);
    for (name, v) in &columns[..4] {
        for (p, x) in parts.iter().zip(v) {
            close(*x, end.iter().filter(|r| r.from == name && r.product == p).map(|r| r.balance).sum());
        }
    }
    let e = work(&df, chart("Arc")).unwrap();
    let FormD::Arc { items } = form(&e) else { panic!() };
    assert_eq!((items.len(), items.iter().map(|i| i.2).sum::<usize>()), (8, 200));
    close(items.iter().map(|i| i.1).sum(), total);
    items.iter().for_each(|i| assert!((i.2 as f64 - i.1 / total * 200.0).abs() < 1.0));
    let seats = df!("Party" => ["A", "B", "C"], "Seats" => [151i64, 99, 50]).unwrap();
    let e = work(&seats, SavedExtendedChart { cat_col: "Party".into(), val_col: "Seats".into(), ..chart("Arc") }).unwrap();
    let FormD::Arc { items } = form(&e) else { panic!() };
    assert_eq!(items.iter().map(|i| i.2).collect::<Vec<_>>(), [151, 99, 50]);
    for kind in ["Spine", "Marimekko", "Arc", "Flow Map"] {
        let why = work(&df, SavedExtendedChart { val_col: "Interest Rate".into(), ..chart(kind) }).unwrap_err();
        assert!(why.contains("rates don't add up"), "{kind}: {why}");
        let why = work(&df, SavedExtendedChart { val_col: "Net Loss".into(), ..chart(kind) }).unwrap_err();
        assert!(why.contains("is negative for"), "{kind}: {why}");
    }
}

#[test]
fn the_flow_map_finds_its_map_by_the_names_and_says_what_it_leaves_out() {
    let end = last();
    let e = work(&frame_of(&rows()), chart("Flow Map")).unwrap();
    let FormD::FlowMap { map, places, flows, .. } = form(&e) else { panic!() };
    assert_eq!((map.as_str(), e.chart.map.as_str()), ("bangladesh_districts", "bangladesh_districts"));
    assert!(places.iter().any(|p| p.0 == "Chattogram"), "the old spelling is the same place");
    for f in flows {
        let old = |n: &str| if n == "Chattogram" { "Chittagong" } else { n }.to_string();
        let (a, b) = (old(&places[f.from].0), old(&places[f.to].0));
        close(f.value, end.iter().filter(|r| r.from == a && r.to == b).map(|r| r.balance).sum());
    }
    let t = df!("Sent from" => ["Saudi Arabia", "UAE", "Atlantis", "UK", "Qatar"], "To" => ["Bangladesh", "Bangladesh", "Bangladesh", "Bangladesh", "Qatar"], "Amount" => [40.0, 30.0, 20.0, 9.0, 1.0]).unwrap();
    let c = SavedExtendedChart { cat_col: "Sent from".into(), level2_col: "To".into(), val_col: "Amount".into(), ..chart("Flow Map") };
    let e = work(&t, c.clone()).unwrap();
    let FormD::FlowMap { map, flows, .. } = form(&e) else { panic!() };
    assert_eq!((map.as_str(), flows.len()), ("world_countries", 3));
    let notes = e.notes.join("|");
    assert!(notes.contains("1 not on the map, left out: Atlantis: 20 (20% of the total)") && notes.contains("1 (1% of the total) that stays in the same place"), "{notes}");
    save("Flow Map (world)", &draw(&e));
    let why = work(&t, SavedExtendedChart { map: "bangladesh_divisions".into(), ..c.clone() }).unwrap_err();
    assert!(why.contains("No place in"), "{why}");
    let why = work(&t, SavedExtendedChart { map: "moon".into(), ..c }).unwrap_err();
    assert!(why.contains("'moon' is not in the app's map_packs folder"), "{why}");
}

/// The fill of every region is as large as its outline, so no part of a map is missing or drawn twice.
#[test]
fn every_region_of_every_map_is_filled() {
    for p in micro_parquet::charts::maps::packs() {
        let geo = micro_parquet::charts::maps::load_geojson_file(&p.path).unwrap();
        let (mut all, mut filled) = (0.0, 0.0);
        for (ring, fill) in geo.features.iter().flat_map(|f| f.polygons.iter().zip(&f.fills)) {
            all += ring.windows(2).map(|w| w[0].0 * w[1].1 - w[1].0 * w[0].1).sum::<f64>().abs() / 2.0;
            filled += fill.iter().map(|t| { let [a, b, c] = t.map(|i| ring[i]); ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs() / 2.0 }).sum::<f64>();
        }
        assert!((filled / all - 1.0).abs() < 0.002, "{}: {filled} of {all}", p.id);
    }
}

fn draw(e: &ExtendedData) -> ChartLayout {
    extended_layout(e, &e.chart.title, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(760.0, 440.0)), false).unwrap()
}

fn save(name: &str, l: &ChartLayout) {
    if let Ok(dir) = std::env::var("WAVE_D_PICTURES") {
        std::fs::write(std::path::Path::new(&dir).join(format!("{name}.svg")), micro_parquet::charts::svg::layout_svg(l, name)).unwrap();
    }
}

#[test]
fn every_form_is_drawn_at_any_size_and_goes_into_every_file() {
    let df = frame_of(&rows());
    let dir = std::env::temp_dir().join(format!("wave_d_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for kind in FORMS {
        assert!(DASHBOARD_FORMS.contains(&kind));
        let e = work(&df, chart(kind)).unwrap_or_else(|m| panic!("{kind}: {m}"));
        save(kind, &draw(&e));
        assert!(e.notes.iter().all(|n| !n.contains("blank") && !n.contains("each date")), "{kind}: no row is blank, those of earlier dates are only not shown: {:?}", e.notes);
        for (w, h) in [(760.0, 440.0), (300.0, 200.0), (180.0, 520.0), (60.0, 40.0)] {
            for dark in [false, true] {
                let rect = egui::Rect::from_min_size(egui::pos2(30.0, 50.0), egui::vec2(w, h));
                let l = extended_layout(&e, "A title", rect, dark).unwrap();
                let room = rect.expand(3.0);
                let points = l.prims.iter().flat_map(|p| match p {
                    Prim::Rect { rect, .. } => vec![rect.min, rect.max],
                    Prim::Line { a, b, .. } => vec![*a, *b],
                    Prim::Tris { tris, .. } | Prim::Flat { tris, .. } => tris.iter().flatten().copied().collect(),
                    Prim::Circle { c, .. } | Prim::Outline { c, .. } => vec![*c],
                    Prim::Image { .. } => vec![],
                });
                points.for_each(|p| assert!(p.x.is_finite() && p.y.is_finite() && room.contains(p), "{kind} at {w} x {h}: {p:?} is outside"));
            }
        }
        // the numbers of the file are the numbers of the drawing
        let (head, body) = table(&e);
        assert!(!body.is_empty() && body.iter().all(|r| r.len() == head.len()), "{kind}: {head:?}");
        assert!(body.iter().flatten().any(|c| matches!(c, Cell::Number(Some(_)))));
        let x = dir.join(format!("{kind}.xlsx"));
        let info = micro_parquet::charts::xlsx::write_extended_xlsx(&x, &e).unwrap();
        let native = ["Surplus and Deficit", "Bump", "Fan Chart", "Lollipop", "Spine", "Marimekko"].contains(&kind);
        assert_eq!(info.charts, native as usize, "{kind}");
        assert!(info.note.is_some_and(|n| !n.is_empty()), "{kind} says what Excel shows");
        micro_parquet::charts::pdf::export_layout_pdf(kind, &draw(&e), &dir.join(format!("{kind}.pdf"))).unwrap();
        let page = micro_parquet::charts::svg::layout_page(&draw(&e), kind, &e.notes);
        assert!(page.contains("<svg") && page.contains("<title>") && !page.contains("http://cdn") && !page.contains("<script"));
        // a saved chart opens as it was
        let json = serde_json::to_string(&e).unwrap();
        assert_eq!(serde_json::from_str::<ExtendedData>(&json).unwrap().chart, e.chart);
    }
    if let Ok(keep) = std::env::var("WAVE_D_PICTURES") {
        for f in std::fs::read_dir(&dir).unwrap().flatten() {
            std::fs::copy(f.path(), std::path::Path::new(&keep).join(f.file_name())).unwrap();
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_blank_column_is_filled_in_but_an_optional_one_is_not() {
    let df = frame_of(&rows());
    let bare = |kind: &str| work(&df, SavedExtendedChart { id: "c".into(), title: kind.into(), kind: kind.into(), ..Default::default() });
    for kind in ["Surplus and Deficit", "Dot Plot", "Beeswarm"] {
        assert_eq!(bare(kind).unwrap().chart.val2_col, "", "{kind}");
    }
    assert!(!uses_top_n("Fan Chart") && uses_top_n("Arc"));
    let gone = SavedExtendedChart { cat_col: "Region".into(), ..chart("Lollipop") };
    assert!(compute_extended(df.lazy(), &gone).unwrap_err().to_string().contains("'Region'"));
}
