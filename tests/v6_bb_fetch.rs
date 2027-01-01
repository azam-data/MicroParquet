//! Bangladesh Bank reports: the readers on real PDFs of the bank, and a whole fetch from a made-up website (no network).
#![cfg(feature = "banking")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use chrono::NaiveDate;
use micro_parquet::bb_data::net::{check, Source, Unreachable, Want};
use micro_parquet::bb_data::run::{fetch, fetch_and_renew, Ask, Done, Report, CHANGES_FILE, NOTES_FILE};
use micro_parquet::bb_data::store::{load_auctions, load_figures, load_filed, merge_figures, save_filed, Filed};
use micro_parquet::bb_data::tables::{Figure, Reading, VALUE};
use micro_parquet::bb_data::period::{Period, Span, Status};
use micro_parquet::bb_data::{borrowing, master, mei, remit_pdf, suite, weekly};
use micro_parquet::jobs::JobCtx;
use micro_parquet::pdf_publications::extract_pdf_text_boxes;
use polars::prelude::{ParquetReader, SerReader};

const WEEKLY: &str = "22 november 2026.pdf";
const MAJOR: &str = "10.Oct2026.pdf";
const BORROWING: &str = "7.Jul26.pdf";
const REMIT: &str = "21Nov2026.pdf";

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}
fn pdf(name: &str) -> Vec<u8> {
    std::fs::read(Path::new("tests/fixtures/pdf").join(name)).unwrap()
}
fn get(f: &[Figure], indicator: &str, measure: &str, period: &str) -> f64 {
    let v: Vec<f64> = f.iter().filter(|f| f.indicator == indicator && f.measure == measure && f.period.label() == period).map(|f| f.value).collect();
    assert_eq!(v.len(), 1, "{indicator} / {measure} / {period}: {v:?}");
    v[0]
}
fn temp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("bb_fetch_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    p
}

// ---- the readers on the bank's own PDFs

fn read(name: &str, with: fn(&[micro_parquet::pdf_publications::PdfTextBox]) -> Result<Reading>) -> Reading {
    with(&extract_pdf_text_boxes(&pdf(name)).unwrap()).unwrap()
}

#[test]
fn bb_the_weekly_report_gives_its_printed_figures() {
    let r = read(WEEKLY, weekly::read);
    let tables: std::collections::BTreeSet<&str> = r.figures.iter().map(|f| f.table.as_str()).collect();
    assert_eq!(tables.len(), 16, "every item is read: {tables:?}\n{:?}", r.problems);
    for (indicator, measure, period, want) in [
        ("Foreign exchange reserve (BPM6)", VALUE, "29 Oct 2026", 31.46),
        ("Broad money (M2)", VALUE, "Sep 2026", 2474136.60),
        ("Current account balance", VALUE, "Jul-Sep FY27", -1331.79),
        ("Exports (f.o.b.)", "Yearly % change", "Sep 2026", 9.97),
        ("L/C, petroleum, opening", VALUE, "Jul-Sep FY27", 3.926),
        ("L/C, total, settlement", VALUE, "Jul-Sep FY26", 16.961),
        ("Inflation, point to point", VALUE, "Jun 2025", 8.48),
    ] {
        assert_eq!(get(&r.figures, indicator, measure, period), want, "{indicator} {period}");
    }
    // the report prints this one twice with two values: it is left out and said, not guessed
    assert!(r.problems.len() == 1 && r.problems[0].contains("printed twice, as 2.5 and 2.23"), "{:?}", r.problems);
    assert!(r.figures.iter().all(|f| f.issue == day(2026, 11, 22) && f.value.is_finite()));
}

#[test]
fn bb_the_major_indicators_give_their_printed_figures() {
    let r = read(MAJOR, mei::read);
    // the bank's own slip in one year's column
    assert!(r.problems.len() == 1 && r.problems[0].contains("FY23 does not add up"), "{:?}", r.problems);
    let tables: std::collections::BTreeSet<&str> = r.figures.iter().map(|f| f.table.as_str()).collect();
    assert_eq!((tables.len(), r.figures.len()), (33, 2077), "every table is read: {tables:?}");
    for (indicator, measure, period, want) in [
        ("Services", VALUE, "FY26", -5741.0),
        ("Services", VALUE, "Jul-Sep FY26", -1371.0),
        ("Demand deposits", VALUE, "Sep 2026", 221419.0),
        ("Demand deposits", "Yearly % change", "Sep 2026", 12.87),
        ("DSE broad index (DSEX)", VALUE, "Aug 2026", 5598.08),
        ("Exports, knitwear", VALUE, "Jul-Oct FY27", 7708.0),
        ("Exports, knitwear", "Yearly % change", "Jul-Oct FY27", 6.99),
        ("Imports, customs-based, intermediate goods: crude petroleum", VALUE, "Jul-Sep FY26", 234.0),
        ("Workers' remittances, Saudi Arabia", "% of total", "Jul-Oct FY27", 19.17),
        ("Tax revenue, NBR, customs duties", VALUE, "Jul-Sep FY27", 8860.0),
        ("Liquid assets, balance with Bangladesh Bank, foreign currency, all banks", VALUE, "Aug 2026", 17978.0),
        ("Liquid assets, total, all banks", VALUE, "Aug 2026", 781214.0),
    ] {
        assert_eq!(get(&r.figures, indicator, measure, period), want, "{indicator} {period}");
    }
    assert!(r.figures.len() > 800, "{}", r.figures.len());
}

#[test]
fn bb_the_borrowing_report_gives_its_annexes() {
    let r = read(BORROWING, borrowing::read);
    for (indicator, measure, period, want) in [
        ("Bangladesh Bank, devolvement: treasury bonds", VALUE, "Jul 2026", 67201.44),
        ("Banks, treasury bonds, 20-year", "Change in the period", "Jul 2026", 1734.6),
        ("3-month interest bearing savings certificate, sale", VALUE, "Jul 2026", 2882.8),
        ("3-month interest bearing savings certificate, net sale", VALUE, "Jul 2025", 614.9),
    ] {
        assert_eq!(get(&r.figures, indicator, measure, period), want, "{indicator} {period}");
    }
    // the bank printed two changes that do not fit their amounts: said, and left out
    assert!(r.problems.len() == 2 && r.problems.iter().all(|p| p.contains("does not fit its amounts")), "{:?}", r.problems);
}

// ---- the master file and the ready project

#[test]
fn bb_the_master_grows_and_the_project_over_it_works_until_it_is_the_users() {
    let dir = temp("suite");
    let old_bill = BILL.replace("28/12/2026", "30/11/2026").replace("BD0909127278", "BD0909126999").replace("|8.9602|", "|8.5000|");
    let site = Fake::default()
        .put(&format!("{LIST}5/27"), list(&[("22 November 2026", "w.pdf")]))
        .put("https://www.bb.org.bd/pub/w.pdf", pdf(WEEKLY))
        .put(AUCTIONS, auctions(&[BILL, BOND]))
        .put(&format!("{AUCTIONS}?November, 2026"), auctions(&[&old_bill]))
        .put(&format!("{AUCTIONS}?December, 2026"), auctions(&[BILL]));
    let ask = Ask { reports: vec![Report::Auctions, Report::Weekly], since: None, folder: dir.clone() };
    let go = |ask: &Ask| {
        let f = fetch_and_renew(&site, ask, day(2026, 12, 29), &JobCtx::inert()).unwrap();
        assert!(f.done.iter().all(|d| d.error.is_none()), "{:?}", f.done);
        f.analysis.expect("a project").expect("no error")
    };
    let path = go(&ask);

    // every figure of every report is in the master, the auctions too
    let all = load_filed(&dir.join(master::MASTER_FILE)).unwrap();
    assert_eq!(all.iter().filter(|f| f.report == Report::Weekly.name()).count(), 384);
    let yields: Vec<(&str, f64)> = all.iter().filter(|f| f.figure.measure == master::CUT_OFF).map(|f| (f.figure.indicator.as_str(), f.figure.value)).collect();
    assert_eq!(yields.iter().filter(|(n, _)| *n == "91-day bill").map(|(_, v)| *v).collect::<Vec<_>>(), [8.5, 8.9602]);
    let m2 = all.iter().find(|f| f.figure.indicator == "Broad money (M2)" && f.figure.measure == "Yearly % change" && f.figure.period.label() == "Sep 2026");
    assert!(m2.is_some(), "a change over the same month a year before has one name");
    let latest = master::latest(&all);
    let bill = latest.iter().find(|l| l.name == "91-day bill, cut-off yield").unwrap();
    assert_eq!((bill.now.map(|x| x.1), bill.before.map(|x| x.1)), (Some(8.9602), Some(8.5)));
    let reserves = latest.iter().find(|l| l.name == "Reserves (BPM6)").unwrap();
    assert!(reserves.now.is_some_and(|(_, v)| v > 20_000.0), "billions come to the millions the key figure is in: {reserves:?}");

    // every tab of the project can be worked out
    let p = micro_parquet::project::load_project(&path).unwrap();
    assert!(p.tabs.iter().any(|t| t.key == "a_bills") && p.tabs.iter().any(|t| t.key == "p_money"), "{:?}", p.tabs.iter().map(|t| &t.key).collect::<Vec<_>>());
    let keys: std::collections::HashSet<&str> = p.tabs.iter().map(|t| t.key.as_str()).collect();
    use micro_parquet::dashboard::DashItemKind as K;
    for i in p.dashboard.as_ref().unwrap().pages.iter().flat_map(|p| &p.items) {
        if let K::Chart(k) | K::Pivot(k) = &i.kind {
            assert!(keys.contains(k.as_str()), "the dashboard shows {k}, which is not there");
        }
    }
    let paths = micro_parquet::models::PortablePaths::init();
    let out = dir.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let files = micro_parquet::project::export_project_headless(&path, &out, &paths).unwrap();
    assert_eq!(files.len(), p.tabs.len());

    // a report whose table is gone keeps its rows
    std::fs::remove_file(dir.join(Report::Auctions.file())).unwrap();
    go(&Ask { reports: vec![Report::Weekly], ..ask.clone() });
    assert_eq!(load_filed(&dir.join(master::MASTER_FILE)).unwrap().len(), all.len());

    // saved in the app, the project is the user's: a fetch leaves it alone
    let mine = micro_parquet::project::Project { saved_at: "2027-01-02T10:00:00+06:00".into(), dashboard: None, ..p };
    micro_parquet::project::write_project(&path, &mine).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(go(&ask), path);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(path, suite::path_in(&dir));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bb_charts_of_one_table_show_the_short_names() {
    let dir = temp("names");
    std::fs::create_dir_all(&dir).unwrap();
    let end = day(2026, 11, 30);
    let figure = |table: &str, indicator: &str| Filed {
        report: Report::Major.name().into(),
        detail: String::new(),
        figure: Figure {
            table: table.into(), indicator: indicator.into(), measure: "Value".into(), period: Period { start: day(2026, 7, 1), end, span: Span::Months }, value: 1.0,
            unit: "million US$".into(), status: Status::Final, issue: end, decimals: None,
        },
    };
    let all = [
        figure("Workers' remittances by country", "Workers' remittances, Saudi Arabia"),
        figure("Workers' remittances by country", "Workers' remittances, other countries"),
        figure("Imports by category", "Imports, customs-based, food grains: rice"),
        figure("Exchange rates", "US dollar, month end"),
    ];
    save_filed(&dir.join(master::MASTER_FILE), &all, &JobCtx::inert()).unwrap();
    let df = ParquetReader::new(std::fs::File::open(dir.join(master::MASTER_FILE)).unwrap()).finish().unwrap();
    let names: Vec<&str> = df.column("Item").unwrap().str().unwrap().into_no_null_iter().collect();
    assert_eq!(names, ["Saudi Arabia", "Other countries", "Food grains: rice", "US dollar, month end"]);

    let p = micro_parquet::project::load_project(&suite::prepare(&dir).unwrap().unwrap()).unwrap();
    let chart = p.tabs.iter().find(|t| t.key == "c_remit_country").unwrap();
    assert!(matches!(&chart.recipe, micro_parquet::project::Recipe::Chart(c) if c.spec.category == "Item"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bb_the_remittance_report_adds_up() {
    let r = read(REMIT, remit_pdf::read);
    assert_eq!(r.problems, Vec::<String>::new());
    for (period, want) in [("Oct 2026", 2873.63), ("15-21 Nov 2026", 545.08), ("01-21 Nov 2026", 2237.15)] {
        assert_eq!(r.figures.iter().filter(|f| f.table == remit_pdf::BY_GROUP && f.indicator == "All banks" && f.period.label() == period).map(|f| f.value).collect::<Vec<_>>(), [want], "{period}");
    }
    assert_eq!(get(&r.figures, "Bangladesh Krishi Bank", VALUE, "Oct 2026"), 237.87);
    assert_eq!(get(&r.figures, remit_pdf::ALL_BANKS, VALUE, "FY26"), 35589.39);
}

#[test]
fn bb_a_report_is_refused_by_the_reader_of_another() {
    for (name, with) in [(MAJOR, weekly::read as fn(&_) -> _), (WEEKLY, mei::read), (WEEKLY, remit_pdf::read)] {
        let r: Result<Reading> = with(&extract_pdf_text_boxes(&pdf(name)).unwrap());
        assert!(r.is_err(), "{name}");
    }
}

// ---- a whole fetch

const LIST: &str = "/en/index.php/publication/publictn/";

/// The bank's website, made up: addresses and what they answer.
#[derive(Default)]
struct Fake(HashMap<String, Vec<u8>>, Option<&'static str>);

impl Fake {
    fn put(mut self, url: &str, data: impl Into<Vec<u8>>) -> Self {
        self.0.insert(url.to_string(), data.into());
        self
    }
}
impl Source for Fake {
    fn get(&self, url: &str, form: Option<(&str, &str)>, want: Want, stop: &dyn Fn() -> bool) -> Result<Vec<u8>> {
        if stop() {
            bail!("stopped");
        }
        if let Some(why) = self.1 {
            return Err(Unreachable(why.into()).into());
        }
        let key = form.map_or(url.to_string(), |(_, v)| format!("{url}?{v}"));
        let Some(d) = self.0.get(&key) else { bail!("no such page: {key}") };
        check(d, want)?;
        Ok(d.clone())
    }
}

fn list(rows: &[(&str, &str)]) -> String {
    let rows: String = rows.iter().map(|(name, file)| format!("<tr><td>{name}</td><td><a href='#' pdf-link='/pub/{file}'>PDF</a></td></tr>")).collect();
    format!("<html><table>{rows}</table></html>")
}

fn auctions(rows: &[&str]) -> String {
    let head = "<tr><th>Issue date *</th><th>ISIN Number</th><th>Remaining Maturity (aprx)</th><th>Tenor and name</th><th colspan=\"3\">Bids received</th><th colspan=\"7\">Bids accepted</th></tr>\
        <tr><th>No of bids</th><th>Face value (Cr.Tk.)</th><th>Range of yields (%)</th><th>No of bids</th><th>Face value (Cr.Tk.)</th><th>Sale value (Cr.Tk.)</th><th>Range of yields (%)</th>\
        <th>Weighted average Price (taka)</th><th>Cut off yield (%)</th><th>Standard/ Devolvement Yield (%)</th></tr>";
    let rows: String = rows.iter().map(|r| format!("<tr>{}</tr>", r.split('|').map(|c| format!("<td>{c}</td>")).collect::<String>())).collect();
    format!("<html><table>{head}{rows}</table></html>")
}
const BILL: &str = "28/12/2026|BD0909127278|91 days|91 days T.Bill|352|9113.57|8.6402-9.9996|291|3000.00|2935.21|8.6402-8.9602|97.8402|8.9602|";
const BOND: &str = "02/12/2026|BD0928101056 (Re-issuance: 1.78 Yr.)|2yr|5yr T.Bond|272|7009.93|8.2300-9.9000|180|2500.00|2532.88|8.2300-8.3499|101.3151|8.3499|8.35";
const AUCTIONS: &str = "/en/index.php/monetaryactivity/treasury";

fn run(site: &Fake, folder: &Path, reports: &[Report], since: Option<NaiveDate>) -> Vec<Done> {
    fetch(site, &Ask { reports: reports.to_vec(), since, folder: folder.to_path_buf() }, day(2026, 12, 30), &JobCtx::inert()).unwrap()
}

#[test]
fn bb_a_fetch_fills_the_tables_and_a_second_one_adds_nothing() {
    let dir = temp("whole");
    let site = Fake::default()
        .put(&format!("{LIST}5/27"), list(&[("22 November 2026", "w.pdf"), ("test", "t.pdf")]))
        .put("https://www.bb.org.bd/pub/w.pdf", pdf(WEEKLY))
        .put(AUCTIONS, auctions(&[BILL, BOND]))
        .put(&format!("{AUCTIONS}?November, 2026"), auctions(&["No data found"]))
        .put(&format!("{AUCTIONS}?December, 2026"), auctions(&[BILL]));
    let done = run(&site, &dir, &[Report::Auctions, Report::Weekly], None);
    assert!(done.iter().all(|d| d.error.is_none()), "{done:?}");
    assert_eq!((done[0].added, done[0].rows, done[0].newest.as_str()), (2, 2, "28 December 2026"));
    assert_eq!(done[1].added, 384);
    let saved = load_auctions(&dir.join(Report::Auctions.file())).unwrap();
    assert_eq!((saved[0].reissue_years, saved[0].cut_off_yield, saved[0].standard_yield), (Some(1.78), Some(8.3499), Some(8.35)));
    assert_eq!((saved[1].kind.as_str(), saved[1].accepted_low, saved[1].standard_yield), ("Treasury bill", Some(8.6402), None), "an empty cell is no figure, not zero");
    assert!(dir.join(NOTES_FILE).is_file() && !dir.join(CHANGES_FILE).exists());
    // the copy of the PDF kept next to the tables is used: the site no longer has it
    let mut site = site;
    site.0.remove("https://www.bb.org.bd/pub/w.pdf");
    let again = run(&site, &dir, &[Report::Auctions, Report::Weekly], None);
    assert!(again.iter().all(|d| d.error.is_none() && d.added == 0 && d.changed == 0), "{again:?}");
    // what was saved reads back the same
    let f = load_figures(&dir.join(Report::Weekly.file())).unwrap();
    assert_eq!(get(&f, "Broad money (M2)", VALUE, "Sep 2026"), 2474136.60);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bb_a_corrected_auction_is_listed_as_changed() {
    let dir = temp("changed");
    let page = |rows: &[&str]| Fake::default().put(AUCTIONS, auctions(rows)).put(&format!("{AUCTIONS}?November, 2026"), auctions(&[])).put(&format!("{AUCTIONS}?December, 2026"), auctions(&[]));
    run(&page(&[BILL]), &dir, &[Report::Auctions], None);
    let done = run(&page(&[&BILL.replace("|8.9602|", "|8.9702|")]), &dir, &[Report::Auctions], None);
    assert_eq!((done[0].added, done[0].changed), (0, 1));
    assert!(dir.join(CHANGES_FILE).is_file());
    assert_eq!(load_auctions(&dir.join(Report::Auctions.file())).unwrap()[0].cut_off_yield, Some(8.9702));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bb_a_misprinted_auction_keeps_its_good_figures() {
    use micro_parquet::bb_data::web;
    // as printed by the bank in May 2021, November 2018 and May 2024
    let garbled = "24/05/2021|BD0936446220||364 days T.Bill|60|5117.60|1.15-4.75|23|2000.00|1974.8675|1.15-1.1.42|98.7434|1.42|";
    let two_dashes = "12/11/2018|BD0918220197||182 days T.Bill|39|1479.0400|0.99-6.10|3|300.0000|298.0842|0.99--1.73|99.3614|1.7300|";
    let twice = "29/05/2024|BD0939371151 (Re-issuance: 14.83 Yr.)||15yr T.Bond|117|2994.99|12.60-15.20|79|1311.94|1297.19|12.60-12.65|96.7953|12.65|12.65";
    let again = twice.replace(" (Re-issuance: 14.83 Yr.)", "");
    let refused = "22/06/2020|BD0909170203||91 days T.Bill|85|3554.5300|6.75-8.25|No bid accepted|||||||";
    let bracketed = "11/01/2023|(BD0928261058)||5yr T.Bond|62|1975.48|8.29-9.91|24|144.21|144.21|8.29-8.29|100.0000|8.29|8.29";
    let years = "06/03/2019|BD0928331109(Re-issuance: 9.25 yr.)||10yr T.Bond|57|1554.0500|7.50-10.00|15|500.0000|508.013|7.50-7.60|99.7482|7.6000|";
    let nameless = again.replace("BD0939371151", "");
    let unknown = nameless.replace("|117|", "|99|");
    let bank = "||||||| Devolvement on Bangladesh Bank|1045.10|1,042.5269||||";
    let (a, left) = web::auctions(&auctions(&[garbled, bank, two_dashes, twice, &again, refused, bracketed, years, &nameless, &unknown])).unwrap();
    assert_eq!(a.len(), 6);
    assert_eq!((a[0].accepted_low, a[0].accepted_high, a[0].cut_off_yield, a[0].devolved_bb_crore), (None, None, Some(1.42), Some(1045.10)));
    assert!(left.len() == 2 && left[1].contains("29 May 2024 (15yr T.Bond) has no ISIN") && left[0].contains("BD0936446220") && left[0].contains("1.15-1.1.42"), "{left:?}");
    assert_eq!((a[1].accepted_low, a[1].accepted_high), (Some(0.99), Some(1.73)));
    assert_eq!(a[2].reissue_years, Some(14.83), "one row for an auction printed twice");
    assert_eq!((a[3].bids_received, a[3].bids_accepted, a[3].accepted_crore, a[3].cut_off_yield), (Some(85.0), Some(0.0), Some(0.0), None));
    assert_eq!((a[4].isin.as_str(), a[5].reissue_years), ("BD0928261058", Some(9.25)));
}

#[test]
fn bb_newer_issues_decide_and_rounding_is_no_change() {
    let base = read(WEEKLY, weekly::read).figures.into_iter().find(|f| f.indicator == "Broad money (M2)" && f.measure == VALUE).unwrap();
    let with = |value: f64, decimals: i32, d: u32| vec![Figure { value, decimals: Some(decimals), issue: day(2026, 12, d), ..base.clone() }];
    let mut saved = Vec::new();
    assert_eq!(merge_figures("r", &mut saved, with(5905.3, 1, 6)).added, 1);
    let m = merge_figures("r", &mut saved, with(5905.0, 0, 13));
    assert!(m.changes.is_empty() && saved[0].value == 5905.3 && saved[0].issue == day(2026, 12, 13), "printed shorter: the longer figure stays");
    let m = merge_figures("r", &mut saved, with(5905.0, 1, 14));
    assert_eq!((m.changes.len(), saved[0].value), (1, 5905.0), "printed as 5905.0 it is another figure");
    let m = merge_figures("r", &mut saved, with(4000.0, 1, 1));
    assert!(m.changes.is_empty() && m.added == 0 && saved[0].value == 5905.0, "an older issue never overrides a newer one");
}

#[test]
fn bb_a_refusal_or_a_dead_line_is_said_and_keeps_the_tables() {
    let dir = temp("refused");
    let good = Fake::default().put(AUCTIONS, auctions(&[BILL])).put(&format!("{AUCTIONS}?November, 2026"), auctions(&[])).put(&format!("{AUCTIONS}?December, 2026"), auctions(&[]));
    run(&good, &dir, &[Report::Auctions], None);
    let before = std::fs::read(dir.join(Report::Auctions.file())).unwrap();
    // the firewall answers with a small page, not with an error
    let refused = Fake::default().put(AUCTIONS, "<html><head><title>Request Rejected</title></head></html>");
    let d = run(&refused, &dir, &[Report::Auctions, Report::Weekly], None);
    assert!(d[0].error.as_deref().is_some_and(|e| e.contains("refused the request")), "{d:?}");
    assert!(d[1].error.as_deref().is_some_and(|e| e.contains("no such page")), "the next report is still tried");
    let d = run(&Fake(HashMap::new(), Some("the office network gave no answer")), &dir, &Report::ALL, None);
    assert!(d.len() == 5 && d.iter().all(|d| d.error.as_deref() == Some("the office network gave no answer")));
    assert_eq!(std::fs::read(dir.join(Report::Auctions.file())).unwrap(), before);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn bb_old_issues_are_not_fetched_and_a_late_report_gives_its_newest() {
    let dir = temp("old");
    let site = Fake::default()
        .put(&format!("{LIST}5/27"), list(&[("22 November 2026", "w.pdf"), ("25 January 2024", "never-asked.pdf")]))
        .put("https://www.bb.org.bd/pub/w.pdf", pdf(WEEKLY));
    let d = run(&site, &dir, &[Report::Weekly], Some(day(2024, 1, 1)));
    assert_eq!(d[0].issues, 1);
    assert!(d[0].problems.iter().any(|p| p.contains("before March 2026 are laid out differently")), "{:?}", d[0].problems);
    let d = run(&site, &dir, &[Report::Weekly], Some(day(2026, 12, 1)));
    assert!(d[0].error.is_none() && d[0].newest == "22 November 2026", "{d:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}
