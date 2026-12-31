//! The protected viewer file: every level and every pick gives the author's own number, nothing of the author's rows, files or steps is
//! in it, and only the password opens it.

use micro_parquet::charts::spec::{ChartAgg, ChartKind, ChartSpec, DrillLevel, MeasureSpec};
use micro_parquet::dashboard::*;
use micro_parquet::dates::{CalendarSettings, DateFieldRef, DatePart, Weekday};
use micro_parquet::jobs::JobCtx;
use micro_parquet::kpi::{KpiCompare, KpiSource, KpiSpec, TableStat};
use micro_parquet::measures::{MeasureKind, MeasureMeta, NamedMeasure, Sign, Term};
use micro_parquet::model::*;
use micro_parquet::model_calendar::date_link;
use micro_parquet::models::*;
use micro_parquet::project::SavedExtendedChart;
use micro_parquet::viewer_file::build::{build, Built, ItemPlan, Plan};
use micro_parquet::viewer_file::compare::same;
use micro_parquet::viewer_file::file::{self, key, Pack, Shown};
use micro_parquet::viewer_file::held::Way;
use polars::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

type Picks = Vec<(PageFilter, Vec<String>)>;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join("mp_viewer_file").join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a folder");
    d
}

fn parquet(d: &Path, name: &str, df: &DataFrame) -> TabSource {
    let path = d.join(format!("{name}_secret_source.parquet"));
    ParquetWriter::new(std::fs::File::create(&path).expect("a file")).finish(&mut df.clone()).expect("written");
    TabSource::SingleFile { path, is_parquet: true, config: IngestionConfig::default() }
}

const DIVISIONS: [&str; 3] = ["Dhaka", "Khulna", "Sylhet"];
const PRODUCTS: [&str; 4] = ["Savings", "Current", "Fixed", "Loan"];

/// 1,260 accounts-on-a-date: 3 divisions, 9 branches, 4 products and 105 customers on 12 dates. Branch BR-9 has no row on the last date,
/// BR-8 is not in the branch master, some branches, rates and balances are blank and some balances negative.
fn data() -> DataFrame {
    let day = |t: &str| micro_parquet::dates::days_from_date(chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d").expect("a date"));
    let days: Vec<i32> = ["2026-07-31", "2026-08-31", "2026-09-30", "2026-10-31", "2026-11-15", "2026-11-30", "2026-12-01", "2026-12-05", "2026-12-08", "2026-12-12", "2026-12-15", "2026-12-18"].iter().map(|t| day(t)).collect();
    let (mut div, mut br, mut pr, mut cu, mut dt, mut bal, mut int, mut rate, mut open) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    for (t, d) in days.iter().enumerate() {
        for c in 0..105usize {
            let b = c % 9 + 1;
            if b == 9 && t == days.len() - 1 {
                continue;
            }
            let x = ((c * 7919 + t * 104_729) % 100_003) as f64;
            div.push(Some(DIVISIONS[(b - 1) / 3].to_string()));
            br.push((c != 40).then(|| format!("BR-{b}")));
            pr.push(PRODUCTS[(c / 9 + t % 2) % 4].to_string());
            cu.push(format!("Customer Rahman {c:03}"));
            dt.push(*d);
            bal.push((c % 23 != 5).then_some(if c % 17 == 3 { -x } else { x * 10.25 }));
            int.push(x / 7.0);
            rate.push((c % 19 != 2).then_some(3.0 + (c % 11) as f64 * 0.37));
            open.push(day("2024-01-10") + (c * 13) as i32);
        }
    }
    let date = |n: &str, v: Vec<i32>| Series::new(n.into(), v).cast(&DataType::Date).expect("dates");
    DataFrame::new(vec![Series::new("Division".into(), div), Series::new("Branch".into(), br), Series::new("Product".into(), pr), Series::new("Customer Name".into(), cu), date("Process Date", dt), Series::new("Balance".into(), bal), Series::new("Interest".into(), int), Series::new("Rate".into(), rate), date("Open Date", open)]).expect("data")
}

fn master() -> DataFrame {
    let v: Vec<usize> = (1..10).filter(|b| *b != 8).collect();
    DataFrame::new(vec![Series::new("Code".into(), v.iter().map(|b| format!("BR-{b}")).collect::<Vec<_>>()), Series::new("Zone".into(), v.iter().map(|b| if b % 2 == 0 { "East" } else { "West" }).collect::<Vec<_>>()), Series::new("Manager".into(), v.iter().map(|b| format!("Manager {b}")).collect::<Vec<_>>())]).expect("master")
}

fn branch_link() -> Link {
    Link { data_tab: "t1".into(), lookup_tab: "t3".into(), keys: vec![KeyPair { data: "Branch".into(), lookup: "Code".into() }], unmatched_value: None }
}

fn zone() -> ModelFieldRef {
    ModelFieldRef::new(&branch_link(), "Accounts \u{2192} Branches", "Branches", "Zone")
}

fn cal(column: &str) -> ModelFieldRef {
    ModelFieldRef::new(&date_link("t1", "Process Date", "t2"), "Accounts \u{2192} Calendar", "Calendar", column)
}

fn condition(column: &str, values: &[&str]) -> FilterCondition {
    FilterCondition { column: column.into(), op: CondOp::InList, values: values.iter().map(|v| v.to_string()).collect(), ..Default::default() }
}

struct Rig {
    d: PathBuf,
    base: TabSource,
    model: Option<Arc<ModelContext>>,
    formulas: Arc<Vec<SavedFormulaMeasure>>,
}

impl Rig {
    fn new(name: &str) -> Rig {
        let d = dir(name);
        let base = parquet(&d, "accounts", &data());
        let settings = CalendarSettings { fy_start_month: 7, week_start: Weekday::Sat };
        let tab = |key: &str, title: &str, source| Some(ModelTab { key: key.into(), title: title.into(), nickname: None, source, steps: vec![] });
        let of = |name: &str, column: &str, aggregation, filters| NamedMeasure::Base { name: name.into(), tab: "t1".into(), column: column.into(), aggregation, filters, sign: Sign::Plus, weight: None };
        let model = ModelContext {
            links: vec![
                ScopeLink { link: date_link("t1", "Process Date", "t2"), lookup: tab("t2", "Calendar", TabSource::Calendar { settings, first_year: 2025, last_year: 2027 }), refusal: None },
                ScopeLink { link: branch_link(), lookup: tab("t3", "Branches", parquet(&d, "branches", &master())), refusal: None },
            ],
            temp_dir: d.clone(),
            calendar: Some(CalendarScope { settings, tab: "t2".into(), date_links: vec![DateLink { data_tab: "t1".into(), column: "Process Date".into() }], as_of: chrono::NaiveDate::from_ymd_opt(2026, 12, 18), titles: vec![("t1".into(), "Accounts".into()), ("t9".into(), "Secret other table".into())] }),
            measures: vec![
                of("Closing", "Balance", TimeAgg::ClosingBalance, vec![]),
                of("Loans", "Balance", TimeAgg::ClosingBalance, vec![condition("Product", &["Loan"])]),
                NamedMeasure::Ratio { name: "Loan share".into(), tab: "t1".into(), numerator: vec![Term { measure: "Loans".into(), sign: Sign::Plus }], denominator: vec![Term { measure: "Closing".into(), sign: Sign::Plus }], annualise: None, format: Default::default() },
                of("Unused secret measure", "Interest", TimeAgg::TotalFlow, vec![]),
            ],
            ..Default::default()
        };
        let f = |name: &str, formula: &str, kind| SavedFormulaMeasure { name: name.into(), formula: formula.into(), meta: MeasureMeta { kind, date_column: Some("Process Date".into()), ..Default::default() } };
        let formulas = vec![f("Stock", "SUM(Balance)", MeasureKind::Stock), f("Yield", "DIVIDE(SUM(Interest), SUM(Balance)) * 100", MeasureKind::Flow), f("Share of all", "DIVIDE(SUM(Interest), CALCULATE(SUM(Interest), ALL(Branch)))", MeasureKind::Flow)];
        Rig { d, base, model: Some(Arc::new(model)), formulas: Arc::new(formulas) }
    }

    fn inside<R>(&self, f: impl FnOnce() -> R) -> R {
        micro_parquet::formula_measures::with_measures_scope(Some(self.formulas.clone()), || micro_parquet::formula_measures::with_table_titles_scope(Some(Arc::new(vec![("t1".into(), "Accounts".into())])), || with_scope(self.model.clone(), f)))
    }

    /// The number of the author's own page, from the author's file.
    fn author(&self, source: &ItemSource, picks: &Picks, drill: &[String]) -> Result<ItemData, String> {
        let req = ItemRequest { item_id: "i".into(), source: source.clone(), picks: picks.clone(), drill: drill.to_vec(), temp_dir: self.d.clone() };
        self.inside(|| compute_item(&req)).map_err(|e| format!("{e:#}"))
    }

    fn chart(&self, spec: ChartSpec) -> ItemSource {
        ItemSource::Chart { base: self.base.clone(), steps: vec![], spec }
    }
    fn pivot(&self, spec: PivotSpec) -> ItemSource {
        ItemSource::Pivot { base: self.base.clone(), steps: vec![], spec: PivotSpec { data_tab: "t1".into(), row_totals: true, column_totals: true, ..spec } }
    }
    fn card(&self, spec: KpiSpec) -> ItemSource {
        ItemSource::Kpi { spec, tab_key: "t1".into(), base: self.base.clone(), steps: vec![] }
    }
    fn more(&self, chart: SavedExtendedChart) -> ItemSource {
        ItemSource::Extended { base: self.base.clone(), steps: vec![], chart: SavedExtendedChart { tab: "t1".into(), ..chart } }
    }
}

fn filter(id: &str, field: &str, model: Option<ModelFieldRef>, multi: bool) -> PageFilter {
    PageFilter { id: id.into(), label: field.into(), tab: "t1".into(), field: model.as_ref().map(|m| m.name.clone()).unwrap_or_else(|| field.to_string()), model, multi, ..Default::default() }
}

fn drilled(measure: MeasureSpec) -> ChartSpec {
    ChartSpec { kind: ChartKind::Bar, category: "Division".into(), value: measure.column.clone(), agg: measure.agg, weight: measure.weight.clone(), drill: vec![DrillLevel::column("Division"), DrillLevel::column("Branch"), DrillLevel::column("Product")], ..Default::default() }
}

fn measure(column: &str, agg: ChartAgg, weight: Option<&str>) -> MeasureSpec {
    MeasureSpec { column: Some(column.into()), agg, weight: weight.map(String::from), ..Default::default() }
}

fn value(field: &str, agg: PivotAgg, weight: Option<&str>) -> PivotValue {
    PivotValue { field: field.into(), agg, weight_col: weight.map(String::from), ..Default::default() }
}

fn timed(field: &str, agg: TimeAgg) -> PivotValue {
    PivotValue { field: field.into(), agg: PivotAgg::Sum, time: Some(TimeValue::of(agg)), ..Default::default() }
}

fn card_of(v: PivotValue, stat: TableStat) -> KpiSpec {
    KpiSpec { source: KpiSource::Value { tab: "t1".into(), value: v }, table_stat: Some(stat), ..Default::default() }
}

fn rows(fields: &[&str]) -> Vec<String> {
    fields.iter().map(|f| f.to_string()).collect()
}

/// Every kind of number that can be added up from totals.
fn adding(r: &Rig) -> Vec<(&'static str, ItemSource)> {
    let month = DateFieldRef { name: "Open Date \u{b7} Quarter".into(), column: "Open Date".into(), part: DatePart::Quarter, calendar: CalendarSettings { fy_start_month: 7, week_start: Weekday::Sat } };
    vec![
        ("closing balance, three levels", r.chart(drilled(measure("Balance", ChartAgg::Sum, None)))),
        ("weighted rate, three levels", r.chart(drilled(measure("Rate", ChartAgg::WeightedAvg, Some("Balance"))))),
        ("average, three levels", r.chart(drilled(measure("Interest", ChartAgg::Average, None)))),
        ("lowest", r.chart(drilled(measure("Interest", ChartAgg::Min, None)))),
        ("rows", r.chart(ChartSpec { agg: ChartAgg::Count, value: None, ..drilled(measure("Interest", ChartAgg::Count, None)) })),
        ("series and own filter", r.chart(ChartSpec { series: Some("Product".into()), drill: vec![], category: "Branch".into(), filters: vec![condition("Customer Name", &["Customer Rahman 001", "Customer Rahman 002", "Customer Rahman 012", "Customer Rahman 100"])], ..drilled(measure("Balance", ChartAgg::Sum, None)) })),
        ("part of a date", r.chart(ChartSpec { category: month.name.clone(), category_part: Some(month.clone()), drill: vec![], ..drilled(measure("Interest", ChartAgg::Sum, None)) })),
        ("lookup", r.chart(ChartSpec { category: zone().name, category_model: Some(zone()), drill: vec![], ..drilled(measure("Balance", ChartAgg::Sum, None)) })),
        ("pivot of plain values", r.pivot(PivotSpec { rows: rows(&["Division", "Branch"]), columns: rows(&["Product"]), values: vec![value("Balance", PivotAgg::Sum, None), value("Balance", PivotAgg::Average, None), value("Balance", PivotAgg::Count, None)], ..Default::default() })),
        ("pivot of a rate", r.pivot(PivotSpec { rows: rows(&["Division", "Branch"]), values: vec![value("Rate", PivotAgg::WeightedAvg, Some("Balance"))], ..Default::default() })),
        ("pivot over time", r.pivot(PivotSpec { rows: vec!["Branch".into()], columns: vec![cal("Month-Year").name], model_fields: vec![cal("Month-Year")], values: vec![timed("Balance", TimeAgg::ClosingBalance), timed("Balance", TimeAgg::AverageBalance), timed("Interest", TimeAgg::TotalFlow)], ..Default::default() })),
        ("pivot of measures", r.pivot(PivotSpec { rows: vec!["Division".into()], values: vec![timed("Loan share", TimeAgg::Measure), timed("Loans", TimeAgg::Measure)], filters: vec![PivotFilter { field: "Product".into(), values: vec![Some("Loan".into()), Some("Savings".into())] }], ..Default::default() })),
        ("pivot of formulas", r.pivot(PivotSpec { rows: rows(&["Division", "Branch"]), values: vec![value("Stock", PivotAgg::Formula, None), value("Yield", PivotAgg::Formula, None), value("Share of all", PivotAgg::Formula, None)], ..Default::default() })),
        ("card of a measure", r.card(KpiSpec { source: KpiSource::Measure("Loan share".into()), compare: KpiCompare::PriorPeriod, sparkline: true, ..Default::default() })),
        ("card of a total", r.card(KpiSpec { closing_on: Some("Process Date".into()), ..card_of(value("Balance", PivotAgg::Sum, None), TableStat::Value) })),
        ("card of rows", r.card(card_of(value("Balance", PivotAgg::Count, None), TableStat::Rows))),
        ("card of a share", r.card(card_of(value("Interest", PivotAgg::Sum, None), TableStat::TopShare { dim: "Branch".into(), k: 3 }))),
        ("pareto", r.more(SavedExtendedChart { kind: "Pareto".into(), cat_col: "Branch".into(), val_col: "Balance".into(), ..Default::default() })),
        ("combo with a rate", r.more(SavedExtendedChart { kind: "Combo".into(), cat_col: "Branch".into(), val_col: "Balance".into(), val2_col: "Rate".into(), rate_cols: vec!["Rate".into()], weight_col: "Balance".into(), ..Default::default() })),
        ("bump", r.more(SavedExtendedChart { kind: "Bump".into(), cat_col: "Branch".into(), date_col: "Process Date".into(), val_col: "Balance".into(), ..Default::default() })),
    ]
}

/// Numbers that can't be.
fn counting(r: &Rig) -> Vec<(&'static str, ItemSource)> {
    vec![
        ("customers", r.pivot(PivotSpec { rows: rows(&["Division", "Product"]), values: vec![value("Customer Name", PivotAgg::CountDistinct, None)], ..Default::default() })),
        ("customers at closing", r.pivot(PivotSpec { rows: vec!["Division".into()], values: vec![timed("Customer Name", TimeAgg::DistinctCountAtClosing)], ..Default::default() })),
        ("card of customers", r.card(card_of(value("Customer Name", PivotAgg::CountDistinct, None), TableStat::Value))),
        ("rates of the rows", r.chart(ChartSpec { kind: ChartKind::BoxPlot, drill: vec![], ..drilled(measure("Rate", ChartAgg::Average, None)) })),
    ]
}

fn page_filters() -> Vec<PageFilter> {
    vec![filter("f1", "Product", None, true), filter("f2", "Zone", Some(zone()), true), filter("f3", "Month", Some(cal("Month-Year")), false)]
}

fn plan(r: &Rig, items: &[(&'static str, ItemSource)], filters: &[PageFilter], carried: &[&str], exports: bool) -> Plan {
    let page = DashPage { id: "p1".into(), title: "Deposits".into(), items: items.iter().enumerate().map(|(i, _)| DashItem { id: format!("i{i}"), kind: DashItemKind::Chart(format!("c{i}")), rect: None, title_override: None, slot: None, unit: None, span: None, immune: false }).collect(), filters: filters.to_vec(), ..Default::default() };
    let made = items.iter().enumerate().map(|(i, (title, s))| (key("p1", &format!("i{i}")), Ok(ItemPlan { source: s.clone(), data_tab: Some("t1".into()), table_title: "Accounts".into(), scale: None, title: title.to_string(), label: title.to_string() }))).collect();
    Plan { title: "ALCO".into(), dashboard: Dashboard { pages: vec![page.clone()], ..Default::default() }, pages: vec![page], filters: carried.iter().map(|f| key("p1", f)).collect::<BTreeSet<_>>(), items: made, exports, shown: Shown { currency: "BDT".into(), decimals: 2 }, temp_dir: r.d.clone() }
}

fn made(r: &Rig, p: &Plan) -> (Built, Pack) {
    std::env::set_var("MP_VIEWER_FILE_LOG", "1");
    let b = r.inside(|| build(p, &JobCtx::inert())).unwrap_or_else(|e| panic!("{e:#}"));
    let pack = Pack::from_bytes(&b.bytes).expect("reads back");
    (b, pack)
}

/// Every value of every filter alone, pairs of them, several ticks, with every way down.
fn states(pack: &Pack, filters: &[PageFilter], several: bool) -> Vec<Picks> {
    let values: Vec<(PageFilter, Vec<String>)> = filters.iter().map(|f| (f.clone(), pack.manifest.filters.get(&key("p1", &f.id)).expect("its values").values.clone())).collect();
    let mut out: Vec<Picks> = vec![vec![]];
    for (i, (f, v)) in values.iter().enumerate() {
        out.extend(v.iter().map(|x| vec![(f.clone(), vec![x.clone()])]));
        for (g, w) in values.iter().skip(i + 1) {
            let ends = |v: &[String]| -> Vec<String> { v.first().into_iter().chain(v.last()).cloned().collect() };
            out.extend(ends(v).iter().flat_map(|x| ends(w).iter().map(|y| vec![(f.clone(), vec![x.clone()]), (g.clone(), vec![y.clone()])]).collect::<Vec<_>>()));
        }
        if several && f.multi && v.len() > 1 {
            out.push(vec![(f.clone(), v[..2].to_vec())]);
        }
    }
    out
}

/// The paths down from the top: every division, and every branch of it.
fn paths(d: &ItemData) -> Vec<Vec<String>> {
    let ItemData::Chart(c) = d else { return vec![vec![]] };
    if !c.spec.has_drill() {
        return vec![vec![]];
    }
    let mut out = vec![vec![]];
    for (i, v) in DIVISIONS.iter().enumerate() {
        out.push(vec![v.to_string()]);
        out.extend((1..4).map(|b| vec![v.to_string(), format!("BR-{}", i * 3 + b)]));
    }
    out
}

/// Every state of the items, the author's number beside the file's. Returns how many were compared.
fn compare_all(r: &Rig, items: &[(&'static str, ItemSource)], pack: &Pack, several: bool) -> usize {
    let held = pack.items();
    let states = states(pack, &page_filters(), several);
    let one = |i: usize| -> usize {
        let (title, source) = &items[i];
        let item = held[&key("p1", &format!("i{i}"))].as_ref().unwrap_or_else(|e| panic!("{title}: {e}"));
        let top = r.author(source, &vec![], &[]).unwrap_or_else(|e| panic!("{title}: {e}"));
        let mut n = 0;
        for path in paths(&top) {
            // the deeper the level, the fewer the picks
            for p in states.iter().filter(|p| path.is_empty() || p.len() < 2).step_by(if path.is_empty() { 1 } else { 3 }) {
                match (r.author(source, p, &path), item.compute(p, &path)) {
                    (Ok(a), Ok(b)) => same(&a, &b).unwrap_or_else(|e| panic!("{title}, {p:?}, {path:?}: {e}")),
                    (Err(_), Err(_)) | (Err(_), Ok(ItemData::Problem(_))) => {}
                    (a, b) => panic!("{title}, {p:?}, {path:?}: {a:?} and {b:?}"),
                }
                n += 1;
            }
        }
        n
    };
    let one = &one;
    std::thread::scope(|s| {
        let runs: Vec<_> = (0..4).map(|w| s.spawn(move || (w..items.len()).step_by(4).map(one).sum::<usize>())).collect();
        runs.into_iter().map(|t| t.join().expect("the numbers agree")).sum()
    })
}

#[test]
fn every_level_and_pick_gives_the_authors_number_from_totals() {
    let r = Rig::new("adding");
    let items = adding(&r);
    let (_, pack) = made(&r, &plan(&r, &items, &page_filters(), &["f1", "f2", "f3"], true));
    for (i, (title, _)) in items.iter().enumerate() {
        match &pack.manifest.items[&key("p1", &format!("i{i}"))] {
            Ok(s) => assert!(matches!(s.way, Way::Totals(_)), "'{title}' keeps ready answers"),
            Err(e) => panic!("'{title}': {e}"),
        }
    }
    let n = compare_all(&r, &items, &pack, true);
    assert!(n > 700, "{n} states");
}

#[test]
fn counts_of_different_values_are_right_one_pick_at_a_time_and_never_guessed() {
    let r = Rig::new("counting");
    let items = counting(&r);
    let (b, pack) = made(&r, &plan(&r, &items, &page_filters(), &["f1", "f2", "f3"], true));
    compare_all(&r, &items, &pack, false);
    let item = pack.items()[&key("p1", "i0")].clone().expect("the item");
    let two: Picks = vec![(page_filters()[0].clone(), vec!["Loan".into(), "Savings".into()])];
    let said = item.compute(&two, &[]).expect_err("two ticks are not in the file").to_string();
    assert!(said.contains("no numbers for this choice"), "{said}");
    assert!(b.limits.iter().any(|l| l.contains("'customers'") && l.contains("not several ticks")), "{:?}", b.limits);
}

/// The text of everything in the file once it is unlocked: its settings, the names of the columns, and every text in its tables.
fn everything(b: &Built, pack: &Pack) -> String {
    let mut out = serde_json::to_string(&pack.manifest).expect("json");
    assert!(b.bytes.windows(7).any(|w| w == b"parquet"), "the tables are in it");
    for (name, t) in &pack.tables {
        out.push_str(name);
        for c in t.get_columns() {
            out.push_str(&format!(" {} ", c.name()));
            for v in c.cast(&DataType::String).expect("text").str().expect("text").into_iter().flatten() {
                out.push_str(v);
                out.push(' ');
            }
        }
    }
    out
}

#[test]
fn a_filter_left_out_stays_as_it_was_set_and_nothing_of_the_author_is_in_the_file() {
    let r = Rig::new("settled");
    let items: Vec<_> = adding(&r).into_iter().filter(|(t, _)| !matches!(*t, "lowest" | "rows" | "part of a date" | "combo with a rate")).collect();
    let mut p = plan(&r, &items, &page_filters(), &["f2"], false);
    p.pages[0].state.filter_picks[0] = Some(vec!["Loan".to_string(), "Fixed".to_string()]);
    p.pages[0].state.filter_picks[2] = Some(vec!["Nov 2026".to_string()]);
    let (b, pack) = made(&r, &p);
    assert_eq!(pack.manifest.dashboard.pages[0].filters.len(), 1, "one filter for the reader");
    let set: Picks = vec![(page_filters()[0].clone(), vec!["Loan".into(), "Fixed".into()]), (page_filters()[2].clone(), vec!["Nov 2026".into()])];
    for (i, (title, source)) in items.iter().enumerate() {
        let item = pack.items()[&key("p1", &format!("i{i}"))].clone().unwrap_or_else(|e| panic!("{title}: {e}"));
        for zone in [None, Some("East"), Some("(no match)")] {
            let mine: Picks = zone.map(|z| (page_filters()[1].clone(), vec![z.to_string()])).into_iter().collect();
            let all: Picks = mine.iter().chain(&set).cloned().collect();
            match (r.author(source, &all, &[]), item.compute(&mine, &[])) {
                (Ok(a), Ok(b)) => same(&a, &b).unwrap_or_else(|e| panic!("{title}, {zone:?}: {e}")),
                (Err(_), Err(_)) => {}
                (a, b) => panic!("{title}, {zone:?}: {a:?} and {b:?}"),
            }
        }
    }
    let text = everything(&b, &pack);
    for hidden in ["Rahman", "Customer Name", "secret", "mp_viewer_file", "Manager", "Savings", ".parquet", "SELECT"] {
        // "Savings" is a value the left-out filter dropped, still named by a measure pivot's own filter only as a rule
        assert!(!text.contains(hidden), "'{hidden}' is in the file: {}", text.find(hidden).map(|i| text[i.saturating_sub(120)..(i + 80).min(text.len())].to_string()).unwrap_or_default());
    }
    assert!(b.warnings.iter().all(|w| !w.contains("single customers")), "{:?}", b.warnings);
}

/// Slicers: a range of dates is the reader's to move, and moves the day of a balance as on the author's page; a range of amounts would need
/// every single amount in the file, so it stays as it is set.
#[test]
fn a_range_of_dates_gives_the_authors_number_and_a_range_of_amounts_stays_as_set() {
    use micro_parquet::slicers::SlicerKind;
    let r = Rig::new("ranges");
    let mut items: Vec<_> = adding(&r).into_iter().filter(|(t, _)| !matches!(*t, "lowest" | "rows" | "part of a date" | "combo with a rate")).collect();
    items.push(counting(&r).remove(0));
    let mut dates = filter("d", "Process Date", None, false);
    dates.kind = SlicerKind::DateRange;
    let mut amounts = filter("a", "Balance", None, false);
    amounts.kind = SlicerKind::NumberRange;
    let product = page_filters().remove(0);
    let mut p = plan(&r, &items, &[product.clone(), dates.clone(), amounts.clone()], &["f1", "d", "a"], false);
    let (days, _) = r.inside(|| micro_parquet::dashboard::field_values(&r.base, &[], &dates, &r.d)).expect("the dates");
    let (sizes, _) = r.inside(|| micro_parquet::dashboard::field_values(&r.base, &[], &amounts, &r.d)).expect("the amounts");
    let at = |k, v: &[String], t| micro_parquet::slicers::slider_value(k, &v[0], &v[1], t).expect("a place");
    let set: Picks = vec![(amounts.clone(), vec![at(SlicerKind::NumberRange, &sizes, 0.2), String::new()])];
    p.pages[0].state.filter_picks[2] = Some(set[0].1.clone());
    let (b, pack) = made(&r, &p);
    let kept: Vec<&str> = pack.manifest.dashboard.pages[0].filters.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(kept, ["f1", "d"], "the amounts are not the reader's");
    let day = |t| at(SlicerKind::DateRange, &days, t);
    let ranges = [None, Some(vec![String::new(), day(0.4)]), Some(vec![day(0.6), String::new()]), Some(vec![day(0.2), day(0.75)]), Some(vec!["1999-01-01".to_string(), "1999-12-31".to_string()])];
    let mut n = 0;
    for (i, (title, source)) in items.iter().enumerate() {
        let item = pack.items()[&key("p1", &format!("i{i}"))].clone().unwrap_or_else(|e| panic!("{title}: {e}"));
        let answers = matches!(item.saved.way, Way::Answers(_));
        assert_eq!(answers, *title == "customers", "{title}");
        for range in &ranges {
            for pick in [None, Some("Loan")] {
                let mine: Picks = range.iter().map(|v| (dates.clone(), v.clone())).chain(pick.map(|v| (product.clone(), vec![v.to_string()]))).collect();
                let all: Picks = mine.iter().chain(&set).cloned().collect();
                match (r.author(source, &all, &[]), item.compute(&mine, &[])) {
                    (_, Err(e)) if answers && range.is_some() => assert!(e.to_string().contains("no numbers for this choice"), "{e}"),
                    (Ok(a), Ok(b)) => same(&a, &b).unwrap_or_else(|e| panic!("{title}, {mine:?}: {e}")),
                    (Err(_), Err(_)) => {}
                    (a, b) => panic!("{title}, {mine:?}: {a:?} and {b:?}"),
                }
                n += 1;
            }
        }
    }
    assert!(n > 100, "{n} states");
    assert!(b.limits.iter().any(|l| l.contains("'customers'") && l.contains("dates")), "{:?}", b.limits);
}

/// Ready answers keep the range that is set now, with and without the other filters.
#[test]
fn ready_answers_keep_the_dates_as_they_are_set() {
    let r = Rig::new("ranges_ready");
    let items = vec![counting(&r).remove(0)];
    let mut dates = filter("d", "Process Date", None, false);
    dates.kind = micro_parquet::slicers::SlicerKind::DateRange;
    let product = page_filters().remove(0);
    let mut p = plan(&r, &items, &[product.clone(), dates.clone()], &["f1", "d"], false);
    let set = vec!["2026-10-01".to_string(), String::new()];
    p.pages[0].state.filter_picks[1] = Some(set.clone());
    let (_, pack) = made(&r, &p);
    let item = pack.items()[&key("p1", "i0")].clone().expect("the item");
    for picks in [vec![], vec![(dates.clone(), set.clone())], vec![(product.clone(), vec!["Loan".to_string()])], vec![(product, vec!["Loan".to_string()]), (dates.clone(), set)]] {
        same(&r.author(&items[0].1, &picks, &[]).expect("the author's"), &item.compute(&picks, &[]).expect("the file's")).unwrap_or_else(|e| panic!("{picks:?}: {e}"));
    }
    assert!(item.compute(&vec![(dates, vec![String::new(), "2026-10-01".to_string()])], &[]).is_err(), "from a day is not up to it");
}

#[test]
fn a_level_of_customers_is_warned_of_before_saving() {
    let r = Rig::new("people");
    let items = vec![("by customer", r.pivot(PivotSpec { rows: vec!["Customer Name".into()], values: vec![value("Balance", PivotAgg::Sum, None)], ..Default::default() }))];
    let (b, _) = made(&r, &plan(&r, &items, &page_filters(), &["f1"], false));
    assert!(b.warnings.iter().any(|w| w.contains("'by customer'") && w.contains("Customer Name")), "{:?}", b.warnings);
}

#[test]
fn the_file_opens_with_its_password_only_and_a_newer_one_asks_for_an_update() {
    let r = Rig::new("locked");
    let items = vec![("rows", r.card(card_of(value("Balance", PivotAgg::Count, None), TableStat::Rows)))];
    let (b, pack) = made(&r, &plan(&r, &items, &page_filters(), &["f1"], false));
    let to = r.d.join("ALCO.mpview");
    file::save(&to, &b.bytes, "a long password", &JobCtx::inert()).expect("saved");
    let raw = std::fs::read(&to).expect("the file");
    assert!(!raw.windows(8).any(|w| w == b"manifest") && !raw.windows(4).any(|w| w == b"ALCO"), "it can be read without the password");
    let back = file::open(&to, "a long password").expect("opens");
    assert_eq!((back.manifest.title.as_str(), back.manifest.exports, back.manifest.shown.currency.as_str()), ("ALCO", false, "BDT"));
    let wrong = file::open(&to, "a wrong password").expect_err("refused");
    assert_eq!(wrong.downcast_ref::<micro_parquet::viewer_file::crypt::LockError>(), Some(&micro_parquet::viewer_file::crypt::LockError::WrongPassword));
    let mut newer = pack;
    newer.manifest.format = file::FORMAT + 1;
    let said = Pack::from_bytes(&newer.to_bytes().expect("bytes")).expect_err("newer").to_string();
    assert!(said.contains("Update the app"), "{said}");
    std::fs::write(&to, b"PK not a viewer file").expect("written");
    assert!(file::open(&to, "a long password").expect_err("damaged").to_string().contains("damaged"));
}

#[test]
fn every_design_of_the_gallery_keeps_its_numbers() {
    use micro_parquet::designs;
    let r = Rig::new("designs");
    let mut items: Vec<(&'static str, ItemSource)> = Vec::new();
    let mut ways = Vec::new();
    for d in designs::all() {
        let df = designs::samples::table(&d.table).expect("its sample");
        let base = parquet(&r.d, &d.id, &df);
        let cols: Vec<(String, DataType)> = df.schema().iter().map(|(n, t)| (n.to_string(), t.clone())).collect();
        let chart = micro_parquet::charts::extended::resolve(&designs::gallery::as_chart(designs::gallery::sample_use(d), "t1".into()), &cols, &Default::default(), None).expect("its columns");
        items.push((d.id.as_str(), ItemSource::Extended { base, steps: vec![], chart }));
    }
    let (_, pack) = made(&r, &plan(&r, &items, &[], &[], false));
    for (i, (id, source)) in items.iter().enumerate() {
        match &pack.items()[&key("p1", &format!("i{i}"))] {
            Ok(item) => {
                same(&r.author(source, &vec![], &[]).expect("the author's"), &item.compute(&[], &[]).expect("the file's")).unwrap_or_else(|e| panic!("{id}: {e}"));
                if let Way::Answers(_) = item.saved.way {
                    ways.push(*id);
                }
            }
            Err(e) => panic!("{id}: {e}"),
        }
    }
    eprintln!("designs with ready answers: {ways:?}");
}
