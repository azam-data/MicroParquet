//! The design gallery: the numbers each ready-made design is given, what it says about them, and what it refuses.

use micro_parquet::charts::extended::{compute_closing, extended_layout, ExtendedData};
use micro_parquet::designs::{self, samples, DesignUse, OnlyRows};
use micro_parquet::project::SavedExtendedChart;
use micro_parquet::treat_as::Roles;
use polars::prelude::*;

fn roles() -> Roles {
    Roles::default()
}

/// The design on its own sample, with the columns the sample is made for.
fn sample_use(id: &str) -> DesignUse {
    let d = designs::find(id).unwrap_or_else(|| panic!("no design {id}"));
    let picks = d.roles.iter().map(|r| designs::DesignPick { role: r.key.clone(), column: r.sample.clone() }).collect();
    let only = d.only.clone().map(|(column, value)| OnlyRows { column, value });
    DesignUse { id: id.into(), picks, only, ..Default::default() }
}

fn chart(u: DesignUse) -> SavedExtendedChart {
    SavedExtendedChart { kind: designs::KIND.into(), title: "A design".into(), design: Some(u), ..Default::default() }
}

fn run(df: DataFrame, u: DesignUse) -> Result<ExtendedData, String> {
    let cols: Vec<(String, DataType)> = df.schema().iter().map(|(n, t)| (n.to_string(), t.clone())).collect();
    let c = micro_parquet::charts::extended::resolve(&chart(u), &cols, &roles(), None)?;
    compute_closing(df.lazy(), &c, &roles()).map_err(|e| format!("{e:#}"))
}

fn words(d: &ExtendedData) -> (String, String) {
    match &d.own {
        Some(micro_parquet::charts::extended::Drawing::G(g)) => (g.say.clone(), g.sub.clone()),
        _ => panic!("no design in the answer"),
    }
}

fn said(id: &str) -> (String, String) {
    let d = designs::find(id).unwrap();
    words(&run(samples::table(&d.table).unwrap(), sample_use(id)).unwrap_or_else(|e| panic!("{id}: {e}")))
}

/// Every design draws its own sample, in both looks and at three sizes, with its words.
#[test]
fn every_design_draws_its_sample() {
    assert_eq!((designs::all().len(), designs::pages().len()), (50, 8));
    let out = std::env::var("DESIGNS_WRITE_SVG").ok();
    std::thread::scope(|s| {
        for part in designs::all().chunks(10) {
            let out = out.clone();
            s.spawn(move || {
                for d in part {
                    let mut data = run(samples::table(&d.table).unwrap(), sample_use(&d.id)).unwrap_or_else(|e| panic!("{}: {e}", d.id));
                    let (say, _) = words(&data);
                    assert!(!say.is_empty(), "{}", d.id);
                    for (look, dark) in [(designs::LookKind::App, false), (designs::LookKind::App, true), (designs::LookKind::Blue, false), (designs::LookKind::Colourful, false), (designs::LookKind::Colourful, true)] {
                        if let Some(micro_parquet::charts::extended::Drawing::G(g)) = &mut data.own {
                            g.look = look;
                        }
                        for (w, h) in [(484.0, 380.0), (200.0, 130.0), (1000.0, 560.0)] {
                            let l = extended_layout(&data, "", egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h)), dark).unwrap_or_else(|e| panic!("{}: {e}", d.id));
                            assert!(l.message.is_none(), "{}: {:?}", d.id, l.message);
                            assert!(!l.prims.is_empty(), "{}: nothing drawn", d.id);
                            if w == 484.0 && d.id != "share" {
                                assert!(!l.marks.is_empty(), "{}: nothing under the pointer", d.id);
                            }
                            if let Some(dir) = &out {
                                std::fs::write(format!("{dir}/{}-{look:?}-{dark}-{w}.svg", d.id), micro_parquet::charts::svg::layout_svg(&l, &d.id)).unwrap();
                            }
                        }
                    }
                }
            });
        }
    });
}

/// The figures of the whole pages, worked out by hand from the sample tables.
#[test]
fn the_pages_figures_add_up() {
    let accounts = samples::table("accounts").unwrap().lazy();
    let one = |side: &str, e: Expr| -> f64 { accounts.clone().filter(col("Side").eq(lit(side))).select([e.cast(DataType::Float64).alias("x")]).collect().unwrap().column("x").unwrap().f64().unwrap().get(0).unwrap() };
    let rate = |side: &str| one(side, (col("Balance") * col("Interest_Rate")).sum()) / one(side, col("Balance").sum());
    let unit = |v: f64| if micro_parquet::edition::HAS_BANKING { format!("{} Cr", micro_parquet::models::format_with_commas((v / 1e7).round(), 0)) } else { format!("{}B", (v / 1e8).round() / 10.0) };
    let has = |id: &str, want: String| {
        let (say, sub) = said(id);
        assert!(sub.starts_with(&want), "{id} ({say}): {sub}, not {want}");
    };
    has("f-dep", format!("{}, {} rows", unit(one("Deposits", col("Balance").sum())), one("Deposits", col("Balance").count())));
    has("f-loan", unit(one("Loans", col("Balance").sum())));
    has("f-cost", format!("{:.2}%", rate("Deposits")));
    has("f-yield", format!("{:.2}%", rate("Loans")));
    has("f-spread", format!("{:.2} points, loans less deposits", rate("Loans") - rate("Deposits")));
    for p in designs::pages() {
        assert_eq!((p.figures.len(), p.tiles.len()), (4, 4), "{}", p.name());
        for f in &p.figures {
            println!("{f}: {:?}", said(f));
        }
    }
}

/// Four rows added up by hand: 100 out and 20 in, then 50 in, then 60 in and 10 out.
#[test]
fn the_maturity_wall_says_the_deepest_running_gap() {
    let df = df!(
        "Bucket" => ["0-1M", "0-1M", "1-3M", "3-12M", "3-12M"],
        "Side" => ["Deposits", "Loans", "Loans", "Loans", "Deposits"],
        "Balance" => [100.0e7, 20.0e7, 50.0e7, 60.0e7, 10.0e7]
    )
    .unwrap();
    let d = designs::find("wall").unwrap();
    let u = designs::fit::pick(d, &designs::fit::profile(df.clone().lazy()).unwrap(), &roles()).expect("the columns fit");
    assert_eq!(u.columns(), ["Bucket", "Side", "Balance"]);
    let (say, _) = words(&run(df, u).unwrap());
    assert!(say.contains("0-1M") && say.contains(if micro_parquet::edition::HAS_BANKING { "80.0 Cr" } else { "0.8B" }), "{say}");
}

#[test]
fn columns_are_picked_by_what_they_hold_and_a_missing_one_is_named() {
    let d = designs::find("ridges").unwrap();
    let df = df!("Ref" => ["a", "b", "c"], "Product" => ["Term", "Savings", "Term"], "Interest_Rate" => [9.5, 4.0, 10.0], "Outstanding" => [10.0e7, 20.0e7, 30.0e7]).unwrap();
    let u = designs::fit::pick(d, &designs::fit::profile(df.lazy()).unwrap(), &roles()).expect("fits");
    assert_eq!((u.column("r"), u.column("v")), (Some("Interest_Rate"), Some("Outstanding")), "{u:?}");
    let bare = df!("Product" => ["Term", "Savings", "Term"]).unwrap();
    let lack = designs::fit::pick(d, &designs::fit::profile(bare.lazy()).unwrap(), &roles()).expect_err("no numbers");
    assert!(!lack.is_empty() && lack.iter().all(|l| !l.is_empty()), "{lack:?}");
    // a design whose column is gone says which
    let gone = run(df!("Bucket" => ["0-1M"]).unwrap(), sample_use("wall")).expect_err("refused");
    assert!(gone.contains("has no column"), "{gone}");
}

/// Two rows for one tenor and day, and no amount: an average would be a guess.
#[test]
fn a_rate_with_nothing_to_weigh_it_by_is_refused() {
    let df = df!("Tenor" => ["91 days", "91 days", "1 year", "1 year"], "Yield" => [9.0, 11.0, 10.0, 12.0], "Curve_Date" => ["2026-01-31", "2026-01-31", "2026-01-31", "2026-02-28"]).unwrap();
    let df = df.lazy().with_column(col("Curve_Date").str().to_date(StrptimeOptions::default())).collect().unwrap();
    let u = DesignUse { id: "curves".into(), picks: designs::find("curves").unwrap().roles.iter().map(|r| designs::DesignPick { role: r.key.clone(), column: r.sample.clone() }).collect(), ..Default::default() };
    let e = run(df, u).expect_err("refused");
    assert!(e.contains("rate") && e.contains("weigh"), "{e}");
}

#[test]
fn a_design_of_mine_is_kept_read_and_deleted_and_a_damaged_file_is_passed_over() {
    use micro_parquet::designs::gallery::{forget, keep, mine};
    let dir = std::env::temp_dir().join(format!("designs-mine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let u = DesignUse { look: designs::LookKind::Blue, ..sample_use("packed") };
    let a = keep(&dir, "My balls", &u).unwrap();
    assert_eq!(keep(&dir, "My balls", &u).unwrap(), a, "the same design is kept once");
    let b = keep(&dir, "My balls", &sample_use("wall")).unwrap();
    assert_eq!(b.name, "My balls (2)", "another one is not written over");
    std::fs::write(dir.join("bad.json"), "{").unwrap();
    assert_eq!(mine(&dir).iter().map(|m| &m.design).collect::<Vec<_>>(), [&a.design, &b.design]);
    assert_eq!(a.design, u);
    forget(&dir, &a.file).unwrap();
    assert_eq!(mine(&dir).len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The sample with other numbers: each name, and each row, has its own size, so that any group can be the tallest or the smallest.
fn uneven(df: &DataFrame, id: &str, seed: u64) -> DataFrame {
    use std::hash::{Hash, Hasher};
    let size = |what: &str| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (seed, what).hash(&mut h);
        (h.finish() % 1000) as f64 / 1000.0
    };
    let names: Vec<Vec<String>> = df.get_columns().iter().filter(|c| c.dtype().is_string()).map(|c| c.str().unwrap().iter().map(|v| v.unwrap_or_default().to_string()).collect()).collect();
    // a floor stays under its ceiling, and the lowest under the highest
    let together = matches!(id, "corridor" | "market");
    let mut columns = df
        .get_columns()
        .iter()
        .map(|c| {
            // hours, days and steps stay whole numbers
            if !c.dtype().is_float() || c.f64().unwrap().iter().flatten().all(|v| v.fract() == 0.0 && v.abs() <= 400.0) {
                return c.clone();
            }
            let name = if together { "" } else { c.name().as_str() };
            let of = |i: usize| names.iter().map(|n| 30.0_f64.powf(size(&format!("{} {}", name, n[i])) - 0.5)).product::<f64>().clamp(0.05, 20.0) * (0.7 + 0.6 * size(&format!("{name} {i}")));
            // a rate stays a rate; in every third set all of them are nearly the same
            let most = c.f64().unwrap().max().unwrap_or(0.0);
            let v: Vec<Option<f64>> = c.f64().unwrap().iter().enumerate().map(|(i, v)| v.map(|v| if most >= 100.0 { v * of(i) } else if seed % 3 == 2 { most * (0.5 + 0.001 * of(i)) } else { v * of(i).clamp(0.3, 3.0) })).collect();
            Series::new(c.name().clone(), v)
        })
        .collect::<Vec<Series>>();
    if id == "bridge" {
        // the last row is what the others come to
        let mut v: Vec<f64> = columns[1].f64().unwrap().into_no_null_iter().collect();
        let n = v.len() - 1;
        v[n] = v[..n].iter().sum();
        columns[1] = Series::new(columns[1].name().clone(), v);
    }
    DataFrame::new(columns).unwrap()
}

/// How far a drawing reaches past its room, and what does.
fn past(l: &micro_parquet::charts::layout::ChartLayout, room: egui::Rect) -> (f32, String) {
    use micro_parquet::charts::layout::Prim;
    let mut worst = (0.0_f32, String::new());
    let mut see = |r: egui::Rect, what: &dyn Fn() -> String| {
        let by = (room.left() - r.left()).max(room.top() - r.top()).max(r.right() - room.right()).max(r.bottom() - room.bottom());
        if by > worst.0 {
            worst = (by, what());
        }
    };
    for p in &l.prims {
        let r = match p {
            Prim::Rect { rect, .. } | Prim::Image { rect, .. } => *rect,
            Prim::Line { a, b, .. } => egui::Rect::from_two_pos(*a, *b),
            Prim::Tris { tris, .. } | Prim::Flat { tris, .. } => egui::Rect::from_points(&tris.iter().flatten().copied().collect::<Vec<_>>()),
            Prim::Circle { c, r, .. } | Prim::Outline { c, r, .. } => egui::Rect::from_center_size(*c, egui::Vec2::splat(2.0 * r)),
        };
        if r.is_finite() {
            see(r, &|| format!("{p:?}").chars().take(60).collect());
        }
    }
    for t in &l.texts {
        see(t.rect, &|| t.text.clone());
    }
    worst
}

/// The owner's find (27 Dec 2026): the tallest ridge had no top. Whatever the numbers are, a design keeps inside its room.
#[test]
fn no_design_is_cut_off_whatever_its_numbers_are() {
    let bad = std::sync::Mutex::new(std::collections::BTreeMap::new());
    std::thread::scope(|s| {
        for part in designs::all().chunks(10) {
            let bad = &bad;
            s.spawn(move || {
                for d in part {
                    let df = samples::table(&d.table).unwrap();
                    for seed in 0..9 {
                        // numbers that a design refuses (a bridge that does not add up) are not drawn at all
                        let numbers = if seed == 0 { df.clone() } else { uneven(&df, &d.id, seed) };
                        let Ok(data) = run(numbers, sample_use(&d.id)) else { continue };
                        let Some(micro_parquet::charts::extended::Drawing::G(g)) = &data.own else { panic!("no design") };
                        for (w, h) in [(484.0, 330.0), (1300.0, 600.0), (700.0, 700.0)] {
                            let room = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
                            let l = g.body(room, false);
                            assert!(l.message.is_none() && !l.prims.is_empty(), "{}: {:?}", d.id, l.message);
                            let (mut by, mut what) = past(&l, room);
                            if let Some(cut) = g.past(room.size()).filter(|c| *c > by) {
                                (by, what) = (cut, "a shape".to_string());
                            }
                            let mut b = bad.lock().unwrap();
                            let now: &mut (f32, String) = b.entry(d.id.clone()).or_default();
                            if by > now.0 {
                                *now = (by, format!("{what} at {w} by {h}, numbers {seed}"));
                            }
                        }
                    }
                }
            });
        }
    });
    let bad: Vec<_> = bad.into_inner().unwrap().into_iter().filter(|(_, (by, _))| *by > 2.0).collect();
    assert!(bad.is_empty(), "cut off: {bad:#?}");
}

/// The most money in the far north: its spike needs the room over the map.
#[test]
fn a_tall_spike_in_the_north_is_whole() {
    let df = df!("District" => ["Panchagarh", "Dhaka", "Rangpur"], "Balance" => [90.0e7, 20.0e7, 80.0e7]).unwrap();
    let u = designs::fit::pick(designs::find("map").unwrap(), &designs::fit::profile(df.clone().lazy()).unwrap(), &roles()).expect("fits");
    let data = run(df, u).unwrap();
    let Some(micro_parquet::charts::extended::Drawing::G(g)) = &data.own else { panic!("no design") };
    for (w, h) in [(484.0, 330.0), (1300.0, 600.0), (500.0, 800.0)] {
        let cut = g.past(egui::vec2(w, h)).expect("drawn");
        assert!(cut < 1.0, "{cut} points cut at {w} by {h}");
    }
}

/// A name that left before the table's last date: a design with a balance never shows the one of an earlier date. It draws 0, or names the
/// date it has no row for.
#[test]
fn a_name_with_no_row_on_the_last_date_never_brings_back_an_earlier_balance() {
    use micro_parquet::charts::{closing, extended::compute_filtered};
    let mut met = 0;
    for d in designs::all() {
        let df = samples::table(&d.table).unwrap();
        if closing::date_of(&df.schema()).is_some() {
            continue;
        }
        let Some(name) = d.roles.iter().map(|r| r.sample.clone()).find(|c| df.column(c).is_ok_and(|c| c.dtype().is_string())) else { continue };
        let Some(gone) = df.column(&name).unwrap().str().unwrap().get(0).map(str::to_string) else { continue };
        // the sample on two dates, the name only on the first
        let on = |day: i32| df.clone().lazy().with_column(lit(day).cast(DataType::Date).alias("Report Date"));
        let df = concat([on(20_787), on(20_805).filter(col(name.as_str()).neq(lit(gone.clone())))], UnionArgs::default()).unwrap().collect().unwrap();
        let cols: Vec<(String, DataType)> = df.schema().iter().map(|(n, t)| (n.to_string(), t.clone())).collect();
        let c = micro_parquet::charts::extended::resolve(&chart(DesignUse { only: None, ..sample_use(&d.id) }), &cols, &roles(), None).unwrap();
        let filter = micro_parquet::models::FilterCondition { column: name.clone(), op: micro_parquet::models::CondOp::InList, values: vec![gone.clone()], ..Default::default() };
        let whole = compute_filtered(df.clone().lazy(), &[], &c, &roles()).map(|e| e.notes).unwrap_or_default();
        if !whole.iter().any(|n| n.contains("closing balance on") && !n.contains("each month")) {
            continue; // no balance, or each date shows its own
        }
        met += 1;
        match compute_filtered(df.lazy(), &[filter], &c, &roles()) {
            Ok(e) => assert!(e.notes.iter().any(|n| n.contains("no rows on the last date")), "{}: {:?}", d.id, e.notes),
            Err(e) => assert!(format!("{e:#}").contains("no rows on the last date"), "{}: {e:#}", d.id),
        }
        println!("{}", d.id);
    }
    assert!(met > 0, "no design of a balance was met");
}
