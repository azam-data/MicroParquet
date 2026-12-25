//! The Slides page's files: a deck worked out by the engine from a table written here, saved as PowerPoint and PDF. The numbers are
//! worked out again from the rows. `SLIDES_OUT=<folder>` keeps the files to look at. No user file is read.

use micro_parquet::charts::spec::{ChartAgg, ChartKind, ChartSpec, MeasureSpec, StylePreset};
use micro_parquet::charts::visual::{set_type, VisualType};
use micro_parquet::dashboard::{compute_item, DashItemKind, ImageSpec, ItemData, ItemRequest, ItemSource, ItemUnit, PageFilter};
use micro_parquet::kpi::{KpiSource, KpiSpec, KpiUnit, TableStat};
use micro_parquet::models::*;
use micro_parquet::slides::content::{rest_pivot, slide_data, Numbers, SlideData};
use micro_parquet::slides::scene::Ctx;
use micro_parquet::slides::{checks, pdf, pptx, LayoutKind, LongTable, SlideBook, SlideItem, TitleFrom, What, WordSize};
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};

const PRODUCTS: [&str; 5] = ["Fixed deposit", "Savings", "Current", "Short notice", "Deposit scheme"];

struct Row {
    who: String,
    product: &'static str,
    segment: &'static str,
    balance: f64,
    rate: f64,
}

fn rows() -> Vec<Row> {
    (0..400)
        .map(|i| Row {
            who: format!("Depositor {:02}", i % 32),
            product: PRODUCTS[(i / 2) % 5],
            segment: ["Corporate", "Retail", "SME"][i % 3],
            balance: ((i * 7_919) % 9_000 + 100) as f64 * 100_000.0,
            rate: 3.0 + ((i * 37) % 700) as f64 / 100.0,
        })
        .collect()
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_slides_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn source(d: &Path) -> TabSource {
    let mut s = String::from("Depositor,Product,Segment,Balance,Interest Rate\n");
    for r in rows() {
        s += &format!("{},{},{},{},{}\n", r.who, r.product, r.segment, r.balance, r.rate);
    }
    let p = d.join("book.csv");
    std::fs::write(&p, s).unwrap();
    let config = micro_parquet::engine::auto_detect_smart_schema(&p).unwrap();
    TabSource::SingleFile { path: p, is_parquet: false, config }
}

fn run(source: ItemSource, picks: Vec<(PageFilter, Vec<String>)>, d: &Path) -> ItemData {
    compute_item(&ItemRequest { item_id: "i".into(), source, picks, drill: vec![], temp_dir: d.to_path_buf() }).unwrap_or_else(|e| panic!("{e:#}"))
}

fn visual(t: VisualType, cat: &str) -> ChartSpec {
    let m = |c: &str, agg, weight: Option<&str>| MeasureSpec { column: Some(c.into()), agg, weight: weight.map(|w| w.into()), ..Default::default() };
    let rate = m("Interest Rate", ChartAgg::WeightedAvg, Some("Balance"));
    let mut s = ChartSpec { category: cat.into(), by_value: true, top_n: 100, style: Some(StylePreset::default()), measures: vec![m("Balance", ChartAgg::Sum, None)], ..Default::default() };
    set_type(&mut s, t, (t == VisualType::Combo).then_some(rate)).unwrap();
    s
}

fn pivot(rows: &[&str]) -> PivotSpec {
    let v = |f: &str, agg, w: Option<&str>, show_as| PivotValue { field: f.into(), agg, weight_col: w.map(|w| w.into()), look: ValueLook { show_as, ..Default::default() }, ..Default::default() };
    PivotSpec {
        rows: rows.iter().map(|r| r.to_string()).collect(),
        values: vec![
            v("Balance", PivotAgg::Sum, None, PivotShowAs::NoCalculation),
            v("Interest Rate", PivotAgg::WeightedAvg, Some("Balance"), PivotShowAs::NoCalculation),
            v("Balance", PivotAgg::Sum, None, PivotShowAs::PctOfGrandTotal),
            v("Balance", PivotAgg::Count, None, PivotShowAs::NoCalculation),
        ],
        row_totals: true,
        column_totals: true,
        ..Default::default()
    }
}

fn card(title: &str, agg: PivotAgg, field: &str) -> KpiSpec {
    KpiSpec {
        title: title.into(),
        source: KpiSource::Value { tab: "t".into(), value: PivotValue { field: field.into(), agg, weight_col: (agg == PivotAgg::WeightedAvg).then(|| "Balance".into()), ..Default::default() } },
        table_stat: Some(TableStat::Value),
        decimals: if agg == PivotAgg::Count { 0 } else { 2 },
        unit: match agg {
            PivotAgg::Count => KpiUnit::AsIs,
            PivotAgg::WeightedAvg => KpiUnit::Percent,
            _ => KpiUnit::Auto,
        },
        ..Default::default()
    }
}

/// A 2x1 picture as a logo.
fn logo() -> ImageSpec {
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_fn(120, 40, |x, _| if x < 60 { image::Rgba([31, 95, 173, 255]) } else { image::Rgba([14, 58, 110, 255]) }).write_to(&mut png, image::ImageFormat::Png).unwrap();
    ImageSpec::from_bytes("logo.png", png.get_ref()).unwrap()
}

struct Made {
    book: SlideBook,
    numbers: Numbers,
    names: HashMap<String, String>,
}

impl Made {
    fn with<R>(&self, f: impl FnOnce(&Ctx) -> R) -> R {
        let name = |i: &SlideItem| i.name.clone().or_else(|| self.names.get(&i.id).cloned()).unwrap_or_default();
        f(&Ctx { deck: self.book.deck().unwrap(), numbers: &self.numbers, as_of: "18 Dec 2026", name_of: &name })
    }
}

/// A deck with every layout and every kind of item, its numbers from the engine.
fn made(d: &Path) -> Made {
    let src = source(d);
    let unit = Some(ItemUnit::Crore);
    let scale = (10_000_000.0, 2, "Cr".to_string());
    let mut book = SlideBook::default();
    book.add_deck("Monthly ALCO deck");
    {
        let deck = book.deck_mut().unwrap();
        deck.logo = Some(logo());
        deck.footer = "Treasury \u{b7} Internal".into();
    }
    let mut numbers = Numbers::new();
    let mut names = HashMap::new();
    let mut put = |book: &mut SlideBook, names: &mut HashMap<String, String>, name: &str, what: DashItemKind, src_: ItemSource| -> SlideItem {
        let it = book.new_item(What::Item(what.clone()));
        let data = run(src_, vec![], d);
        let kpi = match &what {
            DashItemKind::Kpi(k) => Some((k, KpiUnit::Crore)),
            _ => None,
        };
        numbers.insert(it.id.clone(), slide_data(&data, &scale, unit, kpi));
        names.insert(it.id.clone(), name.to_string());
        it
    };
    let chart = |t, cat: &str| ItemSource::Chart { base: src.clone(), steps: vec![], spec: visual(t, cat) };
    let table = |r: &[&str]| ItemSource::Pivot { base: src.clone(), steps: vec![], spec: pivot(r) };
    let kpi = |k: &KpiSpec| ItemSource::Kpi { spec: k.clone(), tab_key: "t".into(), base: src.clone(), steps: vec![] };
    let cards = [card("Total balance", PivotAgg::Sum, "Balance"), card("Average rate", PivotAgg::WeightedAvg, "Interest Rate"), card("Accounts", PivotAgg::Count, "Balance"), card("Largest account", PivotAgg::Max, "Balance")];

    let mut slides = vec![];
    let mut s = book.new_slide(LayoutKind::Title, "Deposit book and pricing review");
    s.sub = "ALCO meeting \u{b7} position as of 18 Dec 2026".into();
    slides.push(s);
    let mut s = book.new_slide(LayoutKind::Cards2, "Deposit position at a glance");
    s.items = cards.iter().map(|k| Some(put(&mut book, &mut names, &k.title, DashItemKind::Kpi(k.clone()), kpi(k)))).collect();
    s.items.push(Some(put(&mut book, &mut names, "Balance and rate by product", DashItemKind::Chart("c1".into()), chart(VisualType::Combo, "Product"))));
    s.items.push(Some(put(&mut book, &mut names, "Balance by segment", DashItemKind::Chart("c2".into()), chart(VisualType::Donut, "Segment"))));
    s.notes = "Start with the total & the rate.\nThen <the top five>.".into();
    slides.push(s);
    let mut s = book.new_slide(LayoutKind::Two, "");
    s.split = 62;
    s.title_from = TitleFrom::Idea(1);
    let mut a = put(&mut book, &mut names, "By product", DashItemKind::Chart("c3".into()), chart(VisualType::Column, "Product"));
    a.head = false;
    let words = book.new_item(What::Words { text: "- Total deposits are **{{Total}}** over many accounts.\n- The rate is {{Rate}}, weighted by balance.\nA line without a bullet.".into(), size: WordSize::Medium });
    s.items = vec![Some(a), Some(words.clone())];
    slides.push(s);
    let mut s = book.new_slide(LayoutKind::One, "Largest depositors");
    s.sub = "Balance, rate and share of the book".into();
    let mut t = put(&mut book, &mut names, "Depositors", DashItemKind::Pivot("p".into()), table(&["Depositor"]));
    t.head = false;
    t.long = LongTable::Next;
    s.items = vec![Some(t)];
    slides.push(s);
    let mut s = book.new_slide(LayoutKind::Three, "One large and two");
    let top = put(&mut book, &mut names, "Depositors", DashItemKind::Pivot("p".into()), table(&["Depositor"]));
    s.items = vec![
        Some(top.clone()),
        Some(put(&mut book, &mut names, "Segments", DashItemKind::Chart("c4".into()), chart(VisualType::Bar, "Segment"))),
        Some(put(&mut book, &mut names, "Treemap (as shapes)", DashItemKind::Chart("c5".into()), chart(VisualType::Treemap, "Product"))),
    ];
    slides.push(s);
    let mut s = book.new_slide(LayoutKind::Four, "Key figures");
    s.items = cards.iter().map(|k| Some(put(&mut book, &mut names, &k.title, DashItemKind::Kpi(k.clone()), kpi(k)))).collect();
    slides.push(s);
    let mut s = book.new_slide(LayoutKind::Closing, "Decisions for today");
    s.sub = "1. Renewal rates for 6 and 12 month deposits\n2. Limit for the top five depositors".into();
    slides.push(s);
    book.insert(None, slides);
    // the live numbers of the text box, and the "Other" of the short table
    let value = |n: &Numbers, k: &str| n.get(k).cloned().unwrap();
    let ids: Vec<String> = book.deck().unwrap().slides[1].items().map(|(_, i)| i.id.clone()).collect();
    let (total, rate) = (value(&numbers, &ids[0]), value(&numbers, &ids[1]));
    numbers.insert(words.live_key(0), total);
    numbers.insert(words.live_key(1), rate);
    let mut m = Made { book, numbers, names };
    let room = m.book.deck().unwrap().slides[4].rects(Default::default())[0].rect.size();
    let rest = micro_parquet::slides::content::plan_of(&top, &m.numbers, room, 0).unwrap().rest;
    assert!(!rest.is_empty());
    let data = run(ItemSource::Pivot { base: src.clone(), steps: vec![], spec: rest_pivot(&pivot(&["Depositor"]), &rest).unwrap() }, vec![], d);
    let SlideData::Table(mut t) = slide_data(&data, &scale, unit, None) else { panic!("a table") };
    t.of = rest;
    m.numbers.insert(top.rest_key(), SlideData::Table(t));
    m
}

fn parts_of(bytes: &[u8]) -> BTreeMap<String, String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..z.len())
        .map(|i| {
            let mut f = z.by_index(i).unwrap();
            let mut b = Vec::new();
            f.read_to_end(&mut b).unwrap();
            (f.name().to_string(), String::from_utf8_lossy(&b).to_string())
        })
        .collect()
}

#[test]
fn other_is_the_true_rest_of_the_book() {
    let d = dir("other");
    let m = made(&d);
    let top = m.book.deck().unwrap().slides[4].item(0).unwrap().clone();
    let room = m.book.deck().unwrap().slides[4].rects(Default::default())[0].rect.size();
    let p = micro_parquet::slides::content::plan_of(&top, &m.numbers, room, 0).unwrap();
    assert!(!p.pending);
    let other = p.lines.last().unwrap();
    assert_eq!(other.cells[0], format!("Other ({})", p.rest.len()));
    let (all, rest): (Vec<Row>, Vec<Row>) = (rows(), rows().into_iter().filter(|r| p.rest.contains(&r.who)).collect());
    let sum = |v: &[Row]| v.iter().map(|r| r.balance).sum::<f64>();
    let near = |a: Option<f64>, b: f64| assert!((a.unwrap() - b).abs() < 1e-6 * b.abs().max(1.0), "{a:?} is not {b}");
    near(other.nums[0], sum(&rest));
    // the rate of "Other" is weighted by balance over its own rows, never an average of averages
    near(other.nums[1], rest.iter().map(|r| r.balance * r.rate).sum::<f64>() / sum(&rest));
    near(other.nums[2], sum(&rest) / sum(&all) * 100.0);
    near(other.nums[3], rest.len() as f64);
    // the kept lines are the largest
    let mut by: HashMap<String, f64> = HashMap::new();
    rows().iter().for_each(|r| *by.entry(r.who.clone()).or_default() += r.balance);
    let smallest_kept = p.lines[..p.lines.len() - 1].iter().map(|l| by[&l.cells[0]]).fold(f64::MAX, f64::min);
    assert!(p.rest.iter().all(|r| by[r] <= smallest_kept));
    assert_eq!(m.with(checks::tables_add_up), Some(true));
}

#[test]
fn the_powerpoint_file_holds_real_charts_tables_and_notes() {
    let d = dir("pptx");
    let mut m = made(&d);
    let bytes = m.with(|c| pptx::build(c, &pptx::Options { title: "ALCO".into(), notes: true })).unwrap();
    if let Ok(out) = std::env::var("SLIDES_OUT") {
        std::fs::write(Path::new(&out).join("deck.pptx"), &bytes).unwrap();
        std::fs::write(Path::new(&out).join("deck.pdf"), m.with(|c| pdf::build(c, "ALCO")).unwrap()).unwrap();
    }
    let p = parts_of(&bytes);
    let n = m.with(|c| c.out().len());
    assert_eq!(n, 9, "32 depositors take three slides");
    // a share of the total is a percent, never divided by a crore
    assert!(p.values().any(|x| x.contains(">Sum of Balance (% of grand total)<") && x.contains(">100.00<")));
    assert_eq!(p.keys().filter(|k| k.starts_with("ppt/slides/slide")).count(), n);
    // combo, donut, column, bar: each with its own numbers behind it; the treemap is shapes
    assert_eq!(p.keys().filter(|k| k.starts_with("ppt/charts/chart")).count(), 4);
    assert_eq!(p.keys().filter(|k| k.starts_with("ppt/embeddings/")).count(), 4);
    let s2 = &p["ppt/slides/slide2.xml"];
    assert_eq!(s2.matches("<c:chart ").count(), 2);
    assert_eq!(s2.matches("name=\"KPI card").count(), 4);
    // every link of every slide goes to a part that is in the file, and every id on a slide is used once
    for i in 1..=n {
        let r = &p[&format!("ppt/slides/_rels/slide{i}.xml.rels")];
        for t in r.split("Target=\"../").skip(1).filter_map(|x| x.split('"').next()) {
            assert!(p.contains_key(&format!("ppt/{t}")), "slide {i} links to {t}");
        }
        let s = &p[&format!("ppt/slides/slide{i}.xml")];
        for rel in s.split("r:embed=\"").skip(1).chain(s.split("r:id=\"").skip(1)).filter_map(|x| x.split('"').next()) {
            assert!(r.contains(&format!("Id=\"{rel}\"")), "slide {i} uses {rel}");
        }
        let mut ids: Vec<&str> = s.split("<p:cNvPr id=\"").skip(1).filter_map(|x| x.split('"').next()).collect();
        let k = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), k, "slide {i}");
        assert!(s.contains("type=\"title\""), "slide {i} has a title PowerPoint knows");
    }
    // the logo is in the file once
    assert_eq!(p.keys().filter(|k| k.starts_with("ppt/media/")).count(), 1);
    assert!(p["ppt/notesSlides/notesSlide2.xml"].contains("Start with the total &amp; the rate.") && p["ppt/notesSlides/notesSlide2.xml"].contains("&lt;the top five&gt;"));
    assert!(p["ppt/theme/theme1.xml"].contains("1F5FAD"));
    // the title written from the numbers
    assert!(p["ppt/slides/slide3.xml"].contains("% of Balance"), "{}", &p["ppt/slides/slide3.xml"][..1500]);
    // without notes no notes parts; at 4:3 another size and the deck's font
    {
        let deck = m.book.deck_mut().unwrap();
        deck.size = micro_parquet::slides::SlideSize::Narrow;
        deck.font = "Calibri".into();
    }
    let e = m.with(|c| pptx::build(c, &pptx::Options { title: "ALCO".into(), notes: false })).unwrap_err();
    assert!(format!("{e:#}").contains("still being worked out"), "another size keeps other rows, so \"Other\" is asked again: {e:#}");
    m.book.deck_mut().unwrap().slides.remove(4);
    let p = parts_of(&m.with(|c| pptx::build(c, &pptx::Options { title: "ALCO".into(), notes: false })).unwrap());
    assert!(!p.keys().any(|k| k.contains("notes")));
    assert!(p["ppt/presentation.xml"].contains("cx=\"9144000\" cy=\"6858000\"") && p["ppt/theme/theme1.xml"].contains("Calibri"));
}

#[test]
fn the_pdf_has_a_page_for_every_slide() {
    let d = dir("pdf");
    let m = made(&d);
    let b = m.with(|c| pdf::build(c, "ALCO")).unwrap();
    let doc = lopdf::Document::load_mem(&b).unwrap();
    assert_eq!(doc.get_pages().len(), 9);
}

#[test]
fn a_frozen_deck_reads_back_the_same() {
    let d = dir("frozen");
    let m = made(&d);
    let text = serde_json::to_string(&m.numbers).unwrap();
    let back: Numbers = serde_json::from_str(&text).unwrap();
    // every word as it was, every number to the last digit a file can hold
    fn same(a: &serde_json::Value, b: &serde_json::Value) -> bool {
        use serde_json::Value::*;
        match (a, b) {
            (Number(x), Number(y)) => {
                let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
                x == y || (x - y).abs() <= x.abs() * 1e-15 * 2.0
            }
            (Array(x), Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (Object(x), Object(y)) => x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q))),
            _ => a == b,
        }
    }
    let (a, b) = (serde_json::to_value(&m.numbers).unwrap(), serde_json::to_value(&back).unwrap());
    assert!(!m.numbers.is_empty() && same(&a, &b), "every number of the deck comes back as it was");
}

#[test]
fn a_new_kind_of_mark_is_a_shape() {
    let d = dir("shapes");
    let m = made(&d);
    let p = parts_of(&m.with(|c| pptx::build(c, &pptx::Options { title: "x".into(), notes: false })).unwrap());
    let s = p.values().find(|x| x.contains("Treemap (as shapes)") && x.contains("<p:grpSp>")).expect("the treemap slide");
    assert!(s.contains("<a:custGeom>") && s.contains("Fixed deposit"));
    let _ = ChartKind::Treemap;
}
