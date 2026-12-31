//! Chart recipes: what they are given, what they are refused, and where they can go.
//! `RECIPE_SHOTS=<folder>` also writes a picture of each recipe of the app, from which the ones in `assets/chart_recipes` are made.

use micro_parquet::charts::extended::{compute_closing, extended_layout, resolve, Drawing, ExtendedData};
use micro_parquet::project::SavedExtendedChart;
use micro_parquet::recipes::{library, read, RecipeInfo, RecipePick, KIND};
use micro_parquet::treat_as::{Roles, TreatAs};
use polars::prelude::*;

const BRANCHES: [&str; 6] = ["Motijheel", "Gulshan", "Agrabad", "Sylhet", "Khulna", "Uttara"];
const PRODUCTS: [&str; 4] = ["Savings", "Term", "Current", "Special notice"];
const LOANS: [&str; 3] = ["SME", "Corporate", "Retail"];

/// Twelve month-ends of six branches and four products.
fn table() -> DataFrame {
    let day = |m: u32| (chrono::NaiveDate::from_ymd_opt(2026 + (m / 12) as i32, m % 12 + 1, 1).unwrap() - chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap()).num_days() as i32 - 1;
    let (mut branch, mut product, mut loan, mut month, mut age) = (vec![], vec![], vec![], vec![], vec![]);
    let (mut deposits, mut loans, mut rate, mut low, mut high, mut size) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    for m in 1..=12u32 {
        for (i, b) in BRANCHES.into_iter().enumerate() {
            for (j, p) in PRODUCTS.into_iter().enumerate() {
                let (t, i_, j_) = (m as f64, i as f64, j as f64);
                let wave = ((t * 0.9 + i_ * 1.7 + j_ * 2.3).sin() + (t * 2.1 + i_ * 0.7 - j_).cos() * 0.6) * 0.5;
                branch.push(b);
                product.push(p);
                loan.push(LOANS[(i * 2 + j + m as usize) % 3]);
                month.push(day(m));
                age.push(18 + (i as i64 * 11 + j as i64 * 7 + m as i64 * 3) % 60);
                deposits.push(((8.0 - i_) * (4.0 - j_) * 4.0 + t * 1.5 + wave * 14.0 + 12.0).max(1.0) * 1e7);
                loans.push(((5.0 + i_) * (3.0 - j_ * 0.4) * 3.0 + t * 1.2 - wave * 10.0 + 10.0).max(1.0) * 1e7);
                rate.push(4.0 + j_ * 1.1 + i_ * 0.35 + wave * 1.4);
                low.push(3.0 + j_ * 0.9 + i_ * 0.2);
                high.push(5.5 + j_ * 1.2 + i_ * 0.45);
                size.push(200.0 + i_ * 90.0 + j_ * 30.0);
            }
        }
    }
    let month = Series::new("Month".into(), month).cast(&DataType::Date).unwrap();
    df!("Branch" => branch, "Product" => product, "Loan type" => loan, "Month" => month, "Age" => age, "Deposits" => deposits, "Loans" => loans, "Interest Rate" => rate, "Lowest" => low, "Highest" => high, "Customers" => size).unwrap()
}

fn made(df: DataFrame, info: &RecipeInfo, picks: &[(&str, bool)], roles: &Roles) -> Result<ExtendedData, String> {
    if let Some(why) = info.refused() {
        return Err(why);
    }
    let cols: Vec<(String, DataType)> = df.get_columns().iter().map(|c| (c.name().to_string(), c.dtype().clone())).collect();
    let mut r = info.as_use();
    r.picks = info.fields.iter().zip(picks).map(|(f, (c, total))| RecipePick { field: f.key.clone(), column: c.to_string(), total: *total }).collect();
    let chart = SavedExtendedChart { kind: KIND.into(), title: info.name.clone(), recipe: Some(r), ..Default::default() };
    let chart = resolve(&chart, &cols, roles, None)?;
    compute_closing(df.lazy(), &chart, roles).map_err(|e| format!("{e:#}"))
}

/// The columns each recipe of the app is shown with.
fn picks(name: &str) -> &'static [(&'static str, bool)] {
    match name {
        "sankey" => &[("Product", false), ("Loan type", false), ("Deposits", true)],
        "violin" | "barcode" | "box_and_points" => &[("Product", false), ("Interest Rate", false)],
        "running_share" => &[("Deposits", false), ("Product", false)],
        "heatmap" => &[("Product", false), ("Branch", false), ("Deposits", true)],
        "bubbles" => &[("Branch", false), ("Deposits", true), ("Loans", true), ("Customers", true)],
        "connected_scatter" => &[("Month", false), ("Deposits", true), ("Loans", true)],
        "parallel_coordinates" => &[("Product", false), ("Branch", false), ("Interest Rate", true)],
        "stream" | "shares_over_time" | "small_lines" => &[("Month", false), ("Product", false), ("Deposits", true)],
        "low_to_high" => &[("Product", false), ("Lowest", true), ("Highest", true)],
        "back_to_back_bars" => &[("Branch", false), ("Deposits", true), ("Loans", true)],
        "population_pyramid" => &[("Age", false), ("Deposits", true), ("Loans", true)],
        "proportional_symbols" => &[("Branch", false), ("Deposits", true)],
        _ => &[],
    }
}

fn bank() -> Roles {
    Roles::from_pairs([("Deposits", TreatAs::Balance), ("Loans", TreatAs::Balance), ("Lowest", TreatAs::Rate), ("Highest", TreatAs::Rate)].map(|(c, t)| (c.to_string(), t)))
}

fn layout(d: &ExtendedData, dark: bool) -> Result<micro_parquet::charts::layout::ChartLayout, String> {
    extended_layout(d, "", egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 380.0)), dark)
}

#[test]
fn every_recipe_of_the_app_draws() {
    let texts: Vec<_> = library::bundled_texts().collect();
    assert!(texts.len() >= 15, "{}", texts.len());
    assert_eq!(library::bundled().len(), texts.len(), "one of them can't be read");
    for (name, text) in texts {
        let info = read(text, name).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!info.name.is_empty() && !info.about.is_empty() && !info.author.is_empty(), "{name} says too little of itself");
        assert_eq!(info.fields.len(), picks(name).len(), "{name}");
        let d = made(table(), &info, picks(name), &bank()).unwrap_or_else(|e| panic!("{name}: {e}"));
        for dark in [false, true] {
            let l = layout(&d, dark).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(l.prims.len() > 4 && l.message.is_none(), "{name}: {:?}", l.message);
            if let (Ok(dir), false) = (std::env::var("RECIPE_SHOTS"), dark) {
                std::fs::create_dir_all(&dir).unwrap();
                std::fs::write(format!("{dir}/{name}.svg"), micro_parquet::charts::svg::layout_svg(&l, name).replacen("<svg ", "<svg width=\"640\" height=\"380\" ", 1)).unwrap();
                println!("{name}: {:?}", d.notes);
            }
        }
    }
}

fn lite(mark: &str, encoding: &str) -> RecipeInfo {
    read(&format!(r#"{{"$schema":"https://vega.github.io/schema/vega-lite/v6.json","data":{{"name":"dataset"}},"mark":"{mark}","encoding":{encoding}}}"#), "Test").unwrap()
}

fn numbers(d: &ExtendedData) -> Vec<Vec<String>> {
    let Some(Drawing::R(r)) = &d.own else { panic!("not a recipe") };
    r.table().1.into_iter().map(|row| row.into_iter().map(|c| format!("{c:?}")).collect()).collect()
}

/// Two branches on two dates: balances of 200 and 200, then 100 and 300, at 4% and 8%.
fn small() -> DataFrame {
    let d = Series::new("Date".into(), [20_000i32, 20_000, 20_031, 20_031]).cast(&DataType::Date).unwrap();
    df!("Date" => d, "Branch" => ["A", "B", "A", "B"], "Wing" => ["X", "X", "X", "X"], "Outstanding" => [200.0, 200.0, 100.0, 300.0], "Interest Rate" => [4.0, 8.0, 4.0, 8.0]).unwrap()
}

fn roles() -> Roles {
    Roles::from_pairs([("Outstanding".to_string(), TreatAs::Balance)])
}

#[test]
fn a_rate_is_weighted_and_a_balance_is_read_on_its_last_date() {
    let bar = lite("bar", r#"{"x":{"field":"Wing","type":"nominal"},"y":{"field":"Interest Rate","type":"quantitative"}}"#);
    let d = made(small(), &bar, &[("Wing", false), ("Interest Rate", true)], &Roles::default()).unwrap();
    // on the last date: (100×4 + 300×8) / 400
    let rows = numbers(&d);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0][1].contains("7.0"), "{rows:?}");
    let bar = lite("bar", r#"{"x":{"field":"Wing","type":"nominal"},"y":{"field":"Outstanding","type":"quantitative"}}"#);
    let d = made(small(), &bar, &[("Wing", false), ("Outstanding", true)], &roles()).unwrap();
    assert!(numbers(&d)[0][1].contains("400"), "{:?}", numbers(&d));
}

#[test]
fn a_recipe_that_adds_up_rates_itself_is_stopped() {
    let bar = lite("bar", r#"{"x":{"field":"Wing","type":"nominal"},"y":{"field":"Interest Rate","type":"quantitative","aggregate":"sum"}}"#);
    let mut every = bar.clone();
    every.every_row = true;
    let e = made(small(), &every, &[("Wing", false), ("Interest Rate", false)], &Roles::default()).unwrap_err();
    assert!(e.contains("Interest Rate"), "{e}");
    let mean = lite("bar", r#"{"x":{"field":"Wing","type":"nominal"},"y":{"field":"Interest Rate","type":"quantitative","aggregate":"mean"}}"#);
    let e = made(small(), &mean, &[("Wing", false), ("Interest Rate", false)], &Roles::default()).unwrap_err();
    assert!(e.contains("Interest Rate"), "{e}");
}

#[test]
fn what_is_missing_is_named_and_nothing_comes_from_outside() {
    let says = |text: &str| read(text, "Test").map(|i| i.refused().unwrap_or_default()).unwrap_or_else(|e| e);
    let map = says(r#"{"$schema":"https://vega.github.io/schema/vega-lite/v6.json","layer":[{"data":{"url":"https://example.com/a.json"},"mark":"bar","encoding":{"x":{"field":"a"}}},{"data":{"name":"dataset"},"mark":"bar","encoding":{"x":{"field":"b"}}}]}"#);
    assert!(map.contains("internet") || map.contains("example.com") || map.contains("table"), "{map}");
    let image = says(r#"{"$schema":"https://vega.github.io/schema/vega-lite/v6.json","data":{"name":"dataset"},"mark":{"type":"image","url":"https://example.com/a.png"},"encoding":{"x":{"field":"a"}}}"#);
    assert!(image.contains("picture"), "{image}");
    assert!(says("hello").contains("not a chart recipe"), "{}", says("hello"));
    assert!(says("{}").len() > 10);
    // an expression that reaches for the program around it does nothing
    let code = read(r#"{"$schema":"https://vega.github.io/schema/vega-lite/v6.json","data":{"name":"dataset"},"transform":[{"calculate":"datum.constructor.constructor('return 1')()","as":"b"}],"mark":"bar","encoding":{"x":{"field":"a","type":"nominal"},"y":{"field":"b","type":"quantitative"}}}"#, "Test");
    if let Ok(i) = code {
        let r = made(small(), &i, &[("Branch", false)], &Roles::default());
        assert!(r.is_err(), "{:?}", r.map(|d| d.notes));
    }
}

#[test]
fn a_recipe_without_end_is_stopped() {
    let started = std::time::Instant::now();
    let i = read(r#"{"$schema":"https://vega.github.io/schema/vega/v6.json","data":[{"name":"dataset"},{"name":"big","transform":[{"type":"sequence","start":0,"stop":1000000000}]}],"marks":[{"type":"rect","from":{"data":"dataset"},"encode":{"enter":{"x":{"field":"Outstanding"},"y":{"value":1},"width":{"value":5},"height":{"value":5}}}}]}"#, "Test").unwrap();
    assert!(made(small(), &i, &[("Outstanding", true)], &Roles::default()).is_err());
    assert!(started.elapsed().as_secs() < 60);
    // and the next one draws as if nothing had happened
    let bar = lite("bar", r#"{"x":{"field":"Branch","type":"nominal"},"y":{"field":"Outstanding","type":"quantitative"}}"#);
    made(small(), &bar, &[("Branch", false), ("Outstanding", true)], &Roles::default()).unwrap();
}

#[test]
fn too_many_rows_are_refused_and_never_sampled() {
    let n = 10_001;
    let df = df!("Id" => (0..n).map(|i| format!("n{i}")).collect::<Vec<_>>(), "Amount" => vec![1.0; n]).unwrap();
    let point = lite("point", r#"{"x":{"field":"Id","type":"nominal"},"y":{"field":"Amount","type":"quantitative"}}"#);
    let e = made(df, &point, &[("Id", false), ("Amount", true)], &Roles::default()).unwrap_err();
    assert!(e.contains("10,001") && e.contains("10,000"), "{e}");
}

#[test]
fn a_blank_column_and_a_wrong_one_are_said() {
    let bar = lite("bar", r#"{"x":{"field":"Wing","type":"nominal"},"y":{"field":"Outstanding","type":"quantitative"}}"#);
    let e = made(small(), &bar, &[("Wing", false), ("Branch", true)], &Roles::default()).unwrap_err();
    assert!(e.contains("numeric") && e.contains("Branch"), "{e}");
    // nothing picked: the first columns that fit
    let d = made(small(), &bar, &[], &Roles::default()).unwrap();
    assert!(!numbers(&d).is_empty());
}

#[test]
fn own_recipes_are_kept_listed_and_removed() {
    let dir = std::env::temp_dir().join(format!("pivotry-recipes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let bar = lite("bar", r#"{"x":{"field":"Wing","type":"nominal"},"y":{"field":"Outstanding","type":"quantitative"}}"#);
    let p = library::keep(&dir, &bar).unwrap();
    let own = library::own(&dir);
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].info.fields, bar.fields);
    library::remove(&dir, &p).unwrap();
    assert!(library::own(&dir).is_empty());
    // a file elsewhere is not this list's to delete
    let other = dir.with_extension("json");
    std::fs::write(&other, "{}").unwrap();
    assert!(library::remove(&dir, &other).is_err());
    assert!(other.exists());
    let _ = std::fs::remove_file(&other);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_recipe_goes_into_the_pdf_the_powerpoint_file_the_page_and_a_workbook() {
    use micro_parquet::dash_export::{export_pdf, export_pptx, prepare_html, ExportItemSrc, ExportPageSrc, ExportSrc};
    use micro_parquet::dashboard::{DashRect, ItemSource};
    use std::io::Read;
    let d = std::env::temp_dir().join(format!("pivotry-recipe-exports-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let csv = d.join("small.csv");
    std::fs::write(&csv, "Branch,Outstanding\nDhaka,100\nKhulna,300\nSylhet,200\n").unwrap();
    let base = micro_parquet::models::TabSource::SingleFile { config: micro_parquet::engine::auto_detect_smart_schema(&csv).unwrap(), path: csv, is_parquet: false };
    let bar = lite("bar", r#"{"x":{"field":"Branch","type":"nominal"},"y":{"field":"Outstanding","type":"quantitative"}}"#);
    let mut used = bar.as_use();
    used.picks = vec![RecipePick { field: "Branch".into(), column: "Branch".into(), total: false }, RecipePick { field: "Outstanding".into(), column: "Outstanding".into(), total: true }];
    let chart = SavedExtendedChart { id: "r".into(), kind: KIND.into(), title: "My bars".into(), tab: "small".into(), recipe: Some(used), ..Default::default() };
    let item = ExportItemSrc { id: "x".into(), title: "My bars".into(), source: ItemSource::Extended { base, steps: Vec::new(), chart }, data_tab: None, scale: (1.0, 2, String::new()), kpi: None, rect: DashRect { x: 20.0, y: 20.0, w: 460.0, h: 300.0 }, picks: Vec::new(), drill: Vec::new() };
    let page = ExportPageSrc { id: "p".into(), title: "Charts".into(), page_h: 400.0, items: vec![item], filters: Vec::new(), values: Vec::new(), filter_text: Vec::new(), fixed: Vec::new(), background: None };
    let export = ExportSrc { title: "R".into(), pages: vec![page], kpi_unit: micro_parquet::kpi::KpiUnit::Absolute, temp_dir: d.clone() };
    let (_, rep) = export_pdf(&export, &d.join("a.pdf")).unwrap();
    assert!(rep.placed.len() == 1 && rep.cut.is_empty());
    let html = prepare_html(&export).unwrap().html;
    assert!(!html.contains("not in this file yet") && html.contains("Sylhet") && html.matches("<svg xmlns").count() == 2);
    export_pptx(&export, false, &d.join("a.pptx")).unwrap();
    let mut zip = ::zip::read::ZipArchive::new(std::fs::File::open(d.join("a.pptx")).unwrap()).unwrap();
    let mut slides = String::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        if f.name().starts_with("ppt/slides/slide") || f.name().starts_with("ppt/charts/") {
            let _ = f.read_to_string(&mut slides);
        }
    }
    assert!(slides.contains("Sylhet") && slides.contains("300"), "the numbers are on the slide");
    let e = made(small(), &bar, &[("Branch", false), ("Outstanding", true)], &Roles::default()).unwrap();
    micro_parquet::charts::xlsx::write_extended_xlsx(&d.join("a.xlsx"), &e).unwrap();
    let _ = std::fs::remove_dir_all(&d);
}

/// Branch B has no row on the last date: its balance is 0, or the message names the date; never the 200 of the date before.
#[test]
fn a_branch_with_no_row_on_the_last_date_never_brings_back_an_earlier_balance() {
    let table = small().lazy().filter(col("Branch").eq(lit("A")).or(col("Date").lt(col("Date").max()))).collect().unwrap();
    let cols: Vec<(String, DataType)> = table.get_columns().iter().map(|c| (c.name().to_string(), c.dtype().clone())).collect();
    let bar = lite("bar", r#"{"x":{"field":"Branch","type":"nominal"},"y":{"field":"Outstanding","type":"quantitative"}}"#);
    let run = |every_row: bool, only_b: bool| {
        let mut r = bar.as_use();
        r.every_row = every_row;
        r.picks = bar.fields.iter().zip([("Branch", false), ("Outstanding", !every_row)]).map(|(f, (c, total))| RecipePick { field: f.key.clone(), column: c.into(), total }).collect();
        let chart = resolve(&SavedExtendedChart { kind: KIND.into(), title: "Bars".into(), recipe: Some(r), ..Default::default() }, &cols, &roles(), None).unwrap();
        let filter = micro_parquet::models::FilterCondition { column: "Branch".into(), op: micro_parquet::models::CondOp::InList, values: vec!["B".into()], ..Default::default() };
        let filters = if only_b { vec![filter] } else { vec![] };
        micro_parquet::charts::extended::compute_filtered(table.clone().lazy(), &filters, &chart, &roles()).map_err(|e| format!("{e:#}"))
    };
    let rows = numbers(&run(false, false).unwrap());
    assert!(rows.len() == 2 && rows[0][1].contains("100") && rows[1][1].contains("0.0") && !rows[1][1].contains("200"), "{rows:?}");
    let d = run(false, true).unwrap();
    assert!(numbers(&d).len() == 1 && !numbers(&d)[0][1].contains("200"), "{:?}", numbers(&d));
    assert!(d.notes.iter().any(|n| n.contains("no rows on the last date")), "{:?}", d.notes);
    let e = run(true, true).unwrap_err();
    assert!(e.contains("no rows on the last date"), "{e}");
}
