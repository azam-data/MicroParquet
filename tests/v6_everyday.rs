//! The colourful palette and the everyday variations (smoothed, stepped and dot-free lines, round bar ends, pie, half donut) in every
//! output, and the numbers of the everyday designs. `EVERYDAY_WRITE=<folder>` keeps the drawings, files and scripts.

use micro_parquet::charts::calc::compute;
use micro_parquet::charts::colours::ColourPick;
use micro_parquet::charts::data::ChartData;
use micro_parquet::charts::layout::{layout_chart, ApproxMeasure, ChartLayout, LayoutOpts, Prim};
use micro_parquet::charts::looks::{self, ChartPalette, LineShape, RoundShape, COLOURFUL_DARK, COLOURFUL_LIGHT};
use micro_parquet::charts::spec::{ChartKind, ChartSpec, Stack, StylePreset};
use micro_parquet::charts::{echarts, python, xlsx};
use micro_parquet::dashboard::ItemData;
use micro_parquet::designs::{self, samples, DesignPick, DesignUse, OnlyRows};
use micro_parquet::pptx::{build_pptx, footnote, PptxPlan, PptxSlide};
use polars::prelude::*;
use std::io::{Cursor, Read};

const MONTHS: [&str; 6] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"];
const A: [f64; 6] = [100.0, 180.0, 120.0, 121.0, 260.0, 240.0];
const B: [f64; 6] = [60.0, 40.0, 90.0, 95.0, 70.0, 110.0];

fn table() -> LazyFrame {
    let (mut m, mut p, mut v) = (vec![], vec![], vec![]);
    for (name, q) in [("Savings", A), ("Term", B)] {
        for i in 0..6 {
            m.push(MONTHS[i]);
            p.push(name);
            v.push(q[i]);
        }
    }
    df!("Month" => m, "Product" => p, "Balance" => v).unwrap().lazy()
}

/// The chart, with two series when `split`; `preset` draws it as the Visuals page does.
fn chart(kind: ChartKind, split: bool, preset: bool, f: impl FnOnce(&mut ChartSpec)) -> ChartData {
    let mut s = ChartSpec { kind, category: "Month".into(), value: Some("Balance".into()), series: split.then(|| "Product".to_string()), style: preset.then(StylePreset::default), ..Default::default() };
    if kind == ChartKind::Donut {
        s.category = "Product".into();
    }
    f(&mut s);
    compute(table(), &s).unwrap()
}

fn drawn(d: &ChartData, dark: bool) -> ChartLayout {
    layout_chart(d, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(700.0, 420.0)), &LayoutOpts { dark, ..Default::default() }, &ApproxMeasure)
}

fn keep(name: &str, bytes: &[u8]) {
    if let Ok(d) = std::env::var("EVERYDAY_WRITE") {
        std::fs::write(std::path::Path::new(&d).join(name), bytes).unwrap();
    }
}

fn uses(l: &ChartLayout, hex: u32) -> bool {
    let c = egui::Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    // a treemap's tiles are a little see-through
    let tile = egui::Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), 230);
    l.prims.iter().any(|p| match p {
        Prim::Rect { fill, .. } | Prim::Circle { fill, .. } => *fill == c || *fill == tile,
        Prim::Line { col, .. } | Prim::Outline { col, .. } => *col == c,
        Prim::Tris { fill, .. } | Prim::Flat { fill, .. } => *fill == c,
        Prim::Image { .. } => false,
    })
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut z = ::zip::read::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    z.by_name(name).unwrap_or_else(|_| panic!("no {name}")).read_to_string(&mut s).unwrap();
    s
}

fn all_parts(bytes: &[u8]) -> String {
    let mut z = ::zip::read::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut out = String::new();
    for i in 0..z.len() {
        let mut s = String::new();
        if z.by_index(i).unwrap().read_to_string(&mut s).is_ok() {
            out.push_str(&s);
        }
    }
    out
}

fn excel(d: &ChartData, name: &str) -> (String, Vec<u8>) {
    let file = std::env::temp_dir().join(format!("everyday_{}_{name}.xlsx", std::process::id()));
    xlsx::write_chart_xlsx(&file, d, &LayoutOpts::default()).unwrap();
    let b = std::fs::read(&file).unwrap();
    let _ = std::fs::remove_file(&file);
    keep(&format!("{name}.xlsx"), &b);
    (part(&b, "xl/charts/chart1.xml"), b)
}

fn slides(d: &ChartData, name: &str) -> String {
    let slide = PptxSlide { title: "T".into(), data: ItemData::Chart(Box::new(d.clone())), scale: (1.0, 2, String::new()), kpi: None, footnote: footnote("30 Dec 2026", &[], &[]) };
    let b = build_pptx(&PptxPlan { title: "P".into(), slides: vec![slide], background: None }).unwrap();
    keep(&format!("{name}.pptx"), &b);
    part(&b, "ppt/charts/chart1.xml")
}

/// The curve meets every point and stays between the two it joins: no peak or dip that is not in the numbers.
#[test]
fn a_smoothed_line_never_goes_past_its_numbers() {
    let pts: Vec<egui::Pos2> = [0.0, 80.0, 20.0, 21.0, 160.0, 160.0, 140.0, -30.0].iter().enumerate().map(|(i, y)| egui::pos2(i as f32 * 37.0, *y)).collect();
    let c = looks::path(&pts, LineShape::Smooth);
    assert!(c.len() > pts.len() * 5, "it is a curve");
    for p in &pts {
        assert!(c.contains(p), "{p:?} is on it");
    }
    for q in &c {
        let i = pts.iter().rposition(|p| p.x <= q.x).unwrap().min(pts.len() - 2);
        let (a, b) = (pts[i].y.min(pts[i + 1].y), pts[i].y.max(pts[i + 1].y));
        assert!(q.y >= a - 1e-3 && q.y <= b + 1e-3, "{q:?} is not between {a} and {b}");
    }
    // nor is it cut off level at a peak: between two different numbers it always rises, or always falls
    for w in pts.windows(2).filter(|w| w[0].y != w[1].y) {
        let part: Vec<f32> = c.iter().filter(|q| q.x >= w[0].x && q.x <= w[1].x).map(|q| q.y).collect();
        assert!(part.windows(2).all(|y| (y[1] - y[0]) * (w[1].y - w[0].y) > 0.0), "{w:?}: {part:?}");
    }
    let s = looks::path(&pts, LineShape::Stepped);
    assert!(s.windows(2).all(|w| w[0].x == w[1].x || w[0].y == w[1].y), "a step goes along, then up or down");
    assert_eq!(looks::path(&pts, LineShape::Straight), pts);
}

#[test]
fn the_palette_is_in_every_output_and_only_where_it_is_picked() {
    let hex = |v: u32| format!("{v:06X}");
    for (kind, split, preset) in [(ChartKind::Bar, true, false), (ChartKind::Line, true, false), (ChartKind::Area, true, false), (ChartKind::Donut, false, false), (ChartKind::Bar, false, true), (ChartKind::Line, false, true), (ChartKind::Donut, false, true), (ChartKind::Treemap, false, true)] {
        let what = format!("{kind:?} split {split} preset {preset}");
        let plain = chart(kind, split, preset, |_| {});
        let bright = chart(kind, split, preset, |s| s.palette = ChartPalette::Colourful);
        for (dark, set) in [(false, COLOURFUL_LIGHT), (true, COLOURFUL_DARK)] {
            assert!(!uses(&drawn(&plain, dark), set[0]), "{what}: not by itself");
            assert!(uses(&drawn(&bright, dark), set[0]), "{what}, dark {dark}: the first colour");
            if split || kind == ChartKind::Donut {
                assert!(uses(&drawn(&bright, dark), set[1]), "{what}, dark {dark}: the second colour");
            }
        }
        // after a drawing nothing is left behind for the next chart
        assert!(looks::palette_now().is_app());
        let opts = LayoutOpts::default();
        let html = |d: &ChartData| echarts::chart_pair(d, &opts).unwrap().light.to_string().to_uppercase();
        assert!(html(&bright).contains(&hex(COLOURFUL_LIGHT[0])) && !html(&plain).contains(&hex(COLOURFUL_LIGHT[0])), "{what}: HTML");
        if kind != ChartKind::Treemap {
            assert!(excel(&bright, "palette").0.contains(&hex(COLOURFUL_LIGHT[0])) && !excel(&plain, "plain").0.contains(&hex(COLOURFUL_LIGHT[0])), "{what}: Excel");
            assert!(slides(&bright, "palette").to_uppercase().contains(&hex(COLOURFUL_LIGHT[0])), "{what}: PowerPoint");
            let py = |d: &ChartData| python::chart_to_python(d, &opts).unwrap().to_uppercase();
            assert!(py(&bright).contains(&hex(COLOURFUL_LIGHT[0])) && !py(&plain).contains(&hex(COLOURFUL_LIGHT[0])), "{what}: Python");
        }
    }
}

#[test]
fn a_colour_picked_by_hand_is_kept_in_the_colourful_palette() {
    let d = chart(ChartKind::Bar, true, false, |s| {
        s.palette = ChartPalette::Colourful;
        s.colour_map.set_pick("Savings", ColourPick::swatch(0, 1));
    });
    let l = drawn(&d, false);
    assert!(uses(&l, looks::with_palette(ChartPalette::App, || micro_parquet::charts::tokens::series_colour(0, false).unwrap())), "the hue the picker shows");
    assert_eq!(COLOURFUL_LIGHT.iter().filter(|c| uses(&l, **c)).count(), 1, "only the other one is in the palette");
}

/// A chart saved before this has neither field, and a chart that uses neither is written as it always was.
#[test]
fn a_chart_with_no_new_look_is_saved_as_before() {
    let s = serde_json::to_value(ChartSpec::default()).unwrap();
    assert!(s.get("palette").is_none() && s.get("marks").is_none());
    let mut c = ChartSpec { palette: ChartPalette::Colourful, ..Default::default() };
    c.marks.smooth = true;
    let back: ChartSpec = serde_json::from_value(serde_json::to_value(&c).unwrap()).unwrap();
    assert_eq!((back.palette, back.marks), (c.palette, c.marks));
}

#[test]
fn line_shapes_and_dots_are_drawn_and_exported() {
    for (split, preset) in [(true, false), (false, true)] {
        let of = |shape: LineShape, dots: bool| {
            chart(ChartKind::Line, split, preset, |s| {
                s.set_line_shape(shape);
                s.marks.no_dots = !dots;
            })
        };
        let lines = |d: &ChartData| drawn(d, false).prims.iter().filter(|p| matches!(p, Prim::Line { .. })).count();
        let dots = |d: &ChartData| drawn(d, false).prims.iter().filter(|p| matches!(p, Prim::Circle { .. })).count();
        let [straight, smooth, stepped] = LineShape::ALL.map(|s| of(s, true));
        assert!(lines(&smooth) > lines(&stepped) && lines(&stepped) > lines(&straight), "split {split}");
        assert!(dots(&of(LineShape::Smooth, false)) + 6 <= dots(&smooth), "split {split}: no dot at each point");
        for (d, name, on) in [(&straight, "straight", false), (&smooth, "smooth", true)] {
            assert_eq!(excel(d, name).0.contains("<c:smooth val=\"1\"/>"), on, "Excel {name}");
            assert_eq!(slides(d, name).contains("<c:smooth val=\"1\"/>"), on, "PowerPoint {name}");
            let s = echarts::chart_pair(d, &LayoutOpts::default()).unwrap().light["series"][0].clone();
            assert_eq!(s["smooth"].as_bool(), Some(on), "{s}");
            let py = python::chart_to_python(d, &LayoutOpts::default()).unwrap();
            assert_eq!(py.contains("def curve("), on, "Python {name}");
            keep(&format!("{name}-{split}.py"), py.as_bytes());
        }
        assert!(echarts::chart_pair(&stepped, &LayoutOpts::default()).unwrap().light["series"][0]["step"].is_string());
        assert!(all_parts(&excel(&stepped, "stepped").1).contains(xlsx::NOTE_STEPPED));
        let bare = of(LineShape::Smooth, false);
        assert!(excel(&bare, "bare").0.contains("<c:symbol val=\"none\"/>") && slides(&bare, "bare").contains("<c:symbol val=\"none\"/>"));
        keep(&format!("bare-{split}.py"), python::chart_to_python(&bare, &LayoutOpts::default()).unwrap().as_bytes());
    }
    let d = chart(ChartKind::Area, false, false, |s| s.set_line_shape(LineShape::Stepped));
    let py = python::chart_to_python(&d, &LayoutOpts::default()).unwrap();
    assert!(py.contains("step=\"post\""), "the area has the steps of its line");
    keep("step-area.py", py.as_bytes());
    for (name, stack) in [("area", Stack::Grouped), ("stacked-area", Stack::Stacked), ("percent-area", Stack::Percent)] {
        let d = chart(ChartKind::Area, true, false, |s| {
            s.stack = stack;
            s.marks.smooth = true;
        });
        let l = drawn(&d, false);
        assert!(l.message.is_none() && l.prims.iter().any(|p| matches!(p, Prim::Tris { .. } | Prim::Flat { .. })), "{name}");
        keep(&format!("{name}.py"), python::chart_to_python(&d, &LayoutOpts::default()).unwrap().as_bytes());
        keep(&format!("{name}.svg"), micro_parquet::charts::svg::layout_svg(&l, name).as_bytes());
        let py = python::chart_to_python(&d, &LayoutOpts::default()).unwrap();
        // found on the way: the script's 100% stacked area was an ordinary stacked one
        assert_eq!(py.contains("share of its own total"), stack == Stack::Percent, "{name}");
        assert!(py.contains("curve(x, "), "{name}");
        assert!(all_parts(&excel(&d, name).1).contains("Excel has no smoothed or stepped area"), "{name}");
    }
}

#[test]
fn a_pie_a_half_donut_and_round_bars_are_drawn_and_exported() {
    for preset in [false, true] {
        let of = |r: RoundShape| chart(ChartKind::Donut, false, preset, |s| s.marks.round = r);
        let slices = |d: &ChartData| drawn(d, false).marks.iter().filter_map(|m| m.slice).collect::<Vec<_>>();
        let pie = slices(&of(RoundShape::Pie));
        assert!(pie.len() == 2 && pie.iter().all(|s| s.r_in == 0.0), "a pie has no hole: {pie:?}");
        let half = slices(&of(RoundShape::HalfDonut));
        let turn: f32 = half.iter().map(|s| s.a1 - s.a0).sum();
        assert!(half.iter().all(|s| s.r_in > 0.0) && (turn - std::f32::consts::PI).abs() < 0.01, "half a turn: {turn}");
        // the parts keep their shares: 1021 and 465 of 1486
        assert!((half[0].a1 - half[0].a0 - std::f32::consts::PI * 1021.0 / 1486.0).abs() < 0.01, "{half:?}");
        for (r, name) in [(RoundShape::Donut, "donut"), (RoundShape::Pie, "pie"), (RoundShape::HalfDonut, "half")] {
            let d = of(r);
            let is_pie = r == RoundShape::Pie;
            for xml in [excel(&d, name).0, slides(&d, name)] {
                assert_eq!((xml.contains("<c:pieChart>"), xml.contains("<c:doughnutChart>")), (is_pie, !is_pie), "{name}");
                assert!(xml.contains("1021") && xml.contains("465"), "{name}: the numbers");
            }
            keep(&format!("{name}-{preset}.py"), python::chart_to_python(&d, &LayoutOpts::default()).unwrap().as_bytes());
            keep(&format!("{name}-{preset}.svg"), micro_parquet::charts::svg::layout_svg(&drawn(&d, false), name).as_bytes());
            keep(&format!("{name}-{preset}.html"), echarts::chart_html(&d, &LayoutOpts::default()).unwrap().as_bytes());
        }
        for lying in [false, true] {
            let d = chart(ChartKind::Bar, false, preset, |s| {
                s.horizontal = lying;
                s.marks.round_bars = true;
            });
            let l = drawn(&d, false);
            let ends = |p: &Prim| match p {
                Prim::Rect { rect, round, .. } => round.iter().filter(|r| (**r - rect.width().min(rect.height()) / 2.0).abs() < 0.6 && **r > 4.0).count() == 2 && round.iter().filter(|r| **r == 0.0).count() == 2,
                _ => false,
            };
            assert_eq!(l.prims.iter().filter(|p| ends(p)).count(), 6, "lying {lying} preset {preset}: a round end, and a square foot");
            assert!(all_parts(&excel(&d, "round").1).contains("Excel has no rounded bars"));
            keep(&format!("round-{lying}-{preset}.svg"), micro_parquet::charts::svg::layout_svg(&l, "round").as_bytes());
            keep(&format!("round-{lying}-{preset}.py"), python::chart_to_python(&d, &LayoutOpts::default()).unwrap().as_bytes());
        }
    }
}

fn said(id: &str, df: DataFrame) -> Result<(String, String), String> {
    use micro_parquet::charts::extended::{compute_closing, resolve, Drawing};
    let d = designs::find(id).unwrap();
    let u = DesignUse { id: id.into(), picks: d.roles.iter().map(|r| DesignPick { role: r.key.clone(), column: if df.column(&r.sample).is_ok() { r.sample.clone() } else if r.key == "g" { "Product".into() } else { "Balance".into() } }).collect(), only: d.only.clone().map(|(column, value)| OnlyRows { column, value }), ..Default::default() };
    let c = micro_parquet::project::SavedExtendedChart { kind: designs::KIND.into(), design: Some(u), ..Default::default() };
    let cols: Vec<(String, DataType)> = df.schema().iter().map(|(n, t)| (n.to_string(), t.clone())).collect();
    let c = resolve(&c, &cols, &Default::default(), None)?;
    match compute_closing(df.lazy(), &c, &Default::default()).map_err(|e| format!("{e:#}"))?.own {
        Some(Drawing::G(g)) => Ok((g.say.clone(), g.sub.clone())),
        _ => Err("no design".into()),
    }
}

/// `n` month-ends up to November 2026, two products: 100, 101, 102 … and a steady 50.
fn months(n: i32) -> DataFrame {
    let end = |back: i32| {
        let k = 2026 * 12 + 11 - back;
        chrono::NaiveDate::from_ymd_opt(k.div_euclid(12), k.rem_euclid(12) as u32 + 1, 1).unwrap().pred_opt().unwrap()
    };
    let (mut d, mut p, mut v) = (vec![], vec![], vec![]);
    for i in 0..n {
        for (name, x) in [("Term", 100.0 + i as f64), ("Savings", 50.0)] {
            d.push(end(n - 1 - i));
            p.push(name);
            v.push(x * 1e7);
        }
    }
    df!("Month_End" => d, "Product" => p, "Balance" => v).unwrap()
}

/// The headings, worked out by hand.
#[test]
fn the_everyday_designs_say_what_the_numbers_say() {
    // 150 to 174 over 24 months: 16.0%
    let (say, _) = said("e-smooth", months(25)).unwrap();
    assert!(say.starts_with("Balance grew 16.0% in 2 years"), "{say}");
    // the last month 174, a year before 162: 7.4%
    let (say, _) = said("e-years", months(25)).unwrap();
    assert_eq!(say, "Nov 2026 is 7.4% above Nov 2025");
    // 124 of 174 is 71%
    let (say, _) = said("e-mix", months(25)).unwrap();
    assert!(say.starts_with("Term is the largest part: 71% of"), "{say}");
    let (say, sub) = said("e-stack", months(13)).unwrap();
    assert!(say.starts_with("The total grew 8.0% in a year") && sub.starts_with("Term moved it the most"), "{say} {sub}");
    let (say, _) = said("e-lines", months(13)).unwrap();
    assert_eq!(say, "Term grew the most: +12.0% in a year");
    // too little to compare is refused in plain words
    let e = said("e-years", months(12)).unwrap_err();
    assert!(e.contains("does not go back far enough"), "{e}");
    let e = said("e-smooth", months(1)).unwrap_err();
    assert!(e.contains("one date only"), "{e}");
    // the shares of the sample, added up here
    let t = samples::table("accounts").unwrap().lazy().filter(col("Side").eq(lit("Deposits")));
    let g = t.group_by([col("Segment")]).agg([col("Balance").sum()]).sort(["Balance"], SortMultipleOptions::default().with_order_descending(true)).collect().unwrap();
    let v: Vec<f64> = g.column("Balance").unwrap().f64().unwrap().into_no_null_iter().collect();
    let first = g.column("Segment").unwrap().str().unwrap().get(0).unwrap().to_string();
    let (say, _) = said("e-donut", samples::table("accounts").unwrap()).unwrap();
    assert_eq!(say, format!("{first} is the largest part: {:.0}%", v[0] / v.iter().sum::<f64>() * 100.0));
}

/// A value inside a rounded bar starts where the round end is as wide as the value.
#[test]
fn a_value_inside_a_rounded_bar_stays_on_the_bar() {
    use micro_parquet::charts::looks::round_inset;
    assert!((round_inset(10.0, 10.0, 6.0) - 2.0).abs() < 1e-4, "8 below the middle of a round of 10, so 2 below its tip");
    assert_eq!(round_inset(10.0, 10.0, 12.0), 10.0, "a value wider than the bar waits for the straight part");
    assert_eq!(round_inset(4.0, 30.0, 20.0), 0.0, "a small corner is out of its way");
}
