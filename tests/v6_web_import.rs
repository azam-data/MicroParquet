//! From web: the tables of a page, what their cells become, and an update that never loses or guesses anything. The pages are made up.

use anyhow::{bail, Result};
use chrono::{NaiveDate, NaiveDateTime};
use micro_parquet::jobs::JobCtx;
use micro_parquet::web_import::browser::{Browser, Installed};
use micro_parquet::web_import::columns::{Kind, Style};
use micro_parquet::web_import::html::{tables, Grid};
use micro_parquet::web_import::net::{Answer, Internet, Source};
use micro_parquet::web_import::page::{look, ready, How};
use micro_parquet::web_import::saved::{changes_path, create, key_problem, place_for, recipe, recipe_path, update, Keep, Saved, FETCHED_ON};
use polars::prelude::*;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

fn texts(g: &Grid) -> Vec<Vec<&str>> {
    g.rows.iter().map(|r| r.iter().map(|c| c.text.as_str()).collect()).collect()
}

fn names(df: &DataFrame) -> Vec<String> {
    df.get_column_names().iter().map(|n| n.to_string()).collect()
}

fn numbers(df: &DataFrame, c: &str) -> Vec<Option<f64>> {
    df.column(c).and_then(|c| c.f64().cloned()).unwrap_or_else(|e| panic!("{c}: {e}")).into_iter().collect()
}

fn words(df: &DataFrame, c: &str) -> Vec<String> {
    df.column(c).and_then(|c| c.str().cloned()).unwrap_or_else(|e| panic!("{c}: {e}")).into_iter().map(|v| v.unwrap_or("").to_string()).collect()
}

/// A page as a central bank lays out its exchange rates: a title row in the heading, then the headings.
fn rates(usd: &str, more: &str) -> String {
    format!(
        "<!doctype html><html><head><title>Exchange &amp; rates</title><script>document.write('<table><tr><td>no</td></tr></table>')</script></head><body>
         <!-- <table><tr><td>old</td></tr></table> --><h2>Rates of the day</h2>
         <table><thead><tr><th colspan=\"3\">A. Dollar</th></tr><tr><th>Currency</th><th>Bid</th><th>Ask</th></tr></thead><tbody><tr><td>USD</td><td>{usd}</td><td>125.52</td></tr></tbody></table>
         <table><thead><tr><th colspan=\"3\">B. Cross Rates</th></tr><tr><th>Currency</th><th>Bid</th><th>Ask</th></tr></thead>
         <tbody><tr><td>EUR</td><td>{usd}</td><td>133.40</td></tr><tr><td>JPY</td><td>0.77</td><td>0.78</td></tr>{more}</tbody></table></body></html>"
    )
}

#[test]
fn web_every_table_is_found_with_its_name_and_headings() {
    let t = tables(&rates("125.45", ""));
    assert_eq!(t.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["A. Dollar", "B. Cross Rates"]);
    let r = ready(&t[1], t[1].heads, false, None).expect("ready");
    assert_eq!(names(&r.frame), ["Currency", "Bid", "Ask"]);
    assert_eq!(words(&r.frame, "Currency"), ["EUR", "JPY"]);
    assert_eq!(numbers(&r.frame, "Bid"), [Some(125.45), Some(0.77)]);
}

#[test]
fn web_untidy_pages_are_read_as_a_browser_shows_them() {
    // closing tags left out, a hidden sort key, a footnote mark, an entity, ">" in an attribute, a stray end tag
    let g = tables("<table><caption>Banks</caption><tr><th>Name<th>Amount<tr><td title=\"a>b\">A&nbsp;&amp; B<td><span style=\"display: none\">0009</span>1,200<sup>[2]</sup></div><tr><td>C<br>D</td><td>(300)</table>");
    assert_eq!(g[0].name, "Banks");
    assert_eq!(texts(&g[0]), [["Name", "Amount"], ["A & B", "1,200"], ["C D", "(300)"]]);
    // a page laid out with a table holds the real one
    let g = tables("<table><tr><td>menu</td><td><table><tr><th>x</th></tr><tr><td>1</td></tr></table></td></tr></table>");
    assert_eq!(g.iter().map(texts).collect::<Vec<_>>(), [[["x"], ["1"]]]);
    // a table made of other elements, of which the page shows a part
    let g = tables("<div role='grid' aria-rowcount='900'><div role='row'><div role='columnheader'>Bank</div><div role='columnheader'>Rate</div></div><div role='row'><div role='gridcell'>A</div><div role='gridcell'>9.5%</div></div></div>");
    assert_eq!(texts(&g[0]), [["Bank", "Rate"], ["A", "9.5%"]]);
    assert!(g[0].notes.iter().any(|n| n.contains("only 1") && n.contains("900")), "{:?}", g[0].notes);
}

#[test]
fn web_cells_over_several_rows_or_columns_keep_every_figure_under_its_heading_once() {
    let g = tables(
        "<table><tr><th rowspan=2>Date</th><th colspan=2>Bids</th></tr><tr><th>No</th><th>Value</th></tr>
         <tr><td rowspan=2>1 Dec 2026</td><td>5</td><td rowspan=2>700</td></tr><tr><td>6</td></tr><tr><td colspan=3>Source: the bank</td></tr><tr><td>2 Dec 2026</td><td>7</td><td>80</td></tr></table>",
    );
    let r = ready(&g[0], g[0].heads, false, None).expect("ready");
    assert_eq!(names(&r.frame), ["Date", "Bids No", "Bids Value"]);
    assert_eq!(r.columns[0].kind, Kind::Date("%d %b %Y".into()));
    assert_eq!(numbers(&r.frame, "Bids No"), [Some(5.0), Some(6.0), Some(7.0)]);
    assert_eq!(numbers(&r.frame, "Bids Value"), [Some(700.0), None, Some(80.0)], "the 700 is not counted twice");
    assert_eq!(r.frame.column("Date").expect("date").null_count(), 0, "the date holds for both rows");
    assert!(r.notes.iter().any(|n| n.contains("Source: the bank")) && r.notes.iter().any(|n| n.contains("added up twice")), "{:?}", r.notes);
}

/// A row without cells uses up a row of the cell above it, and no cell reaches into the next part of the table, as in a browser.
#[test]
fn web_tall_cells_end_where_a_browser_ends_them() {
    let head = "<table><thead><tr><th>Bank</th><th>No</th><th>Value</th></tr></thead>";
    let g = tables(&format!("{head}<tr><td rowspan=2>A</td><td>1</td><td>10</td></tr><tr></tr><tr><td>B</td><td>2</td><td>20</td></tr></table>"));
    assert_eq!(texts(&g[0]), [["Bank", "No", "Value"], ["A", "1", "10"], ["B", "2", "20"]]);
    let g = tables(&format!("{head}<tbody><tr><td rowspan=5>A</td><td>1</td><td>10</td></tr></tbody><tbody><tr style='display:none'><td rowspan=0>B</td><td>2</td><td>20</td></tr><tr><td>3</td><td>30</td></tr></tbody><tfoot><tr><td>Total</td><td>6</td><td>60</td></tr></tfoot></table>"));
    assert_eq!(texts(&g[0]), [["Bank", "No", "Value"], ["A", "1", "10"], ["B", "2", "20"], ["B", "3", "30"], ["Total", "6", "60"]]);
    assert!(g[0].notes.iter().any(|n| n.contains("hides one row")), "{:?}", g[0].notes);
}

#[test]
fn web_lines_that_name_the_rows_under_them_can_be_a_column() {
    use micro_parquet::web_import::columns::has_groups;
    let g = tables("<table><tr><th>Period</th><th>Reserves</th></tr><tr><td>2026-2027</td><td></td></tr><tr><td>July</td><td>5</td></tr><tr><td colspan=2>2025-2026</td></tr><tr><td>July</td><td>4</td></tr><tr><td colspan=2>Source: the bank</td></tr></table>");
    assert!(has_groups(&g[0], 1));
    let r = ready(&g[0], 1, true, None).expect("ready");
    assert_eq!((names(&r.frame), words(&r.frame, "Group"), numbers(&r.frame, "Reserves")), (vec!["Group".to_string(), "Period".into(), "Reserves".into()], vec!["2026-2027".to_string(), "2025-2026".into()], vec![Some(5.0), Some(4.0)]));
    assert!(key_problem(&r.frame, &["Period".into()]).is_some() && key_problem(&r.frame, &["Group".into(), "Period".into()]).is_none());
    assert!(!has_groups(&tables(&rates("1", ""))[1], 2));
}

fn one(head: &str, cells: &[&str]) -> micro_parquet::web_import::page::Ready {
    let g = tables(&format!("<table><tr><th>k</th><th>{head}</th></tr>{}</table>", cells.iter().map(|c| format!("<tr><td>a</td><td>{c}</td></tr>")).collect::<String>()));
    ready(&g[0], g[0].heads, false, None).expect("ready")
}

#[test]
fn web_a_column_is_a_number_or_a_date_only_when_all_of_it_is() {
    let kind = |c: &[&str]| one("v", c).columns[1].kind.clone();
    assert_eq!(kind(&["9.5%", "10 %", "-"]), Kind::Number("%".into()));
    assert_eq!(one("v", &["9.5%"]).columns[1].name, "v (%)", "the sign stays in the name");
    assert_eq!(one("Rate %", &["9.5%"]).columns[1].name, "Rate %");
    assert_eq!(kind(&["$5", "\u{20ac}6"]), Kind::Text, "two currencies are never one column of figures");
    assert_eq!(kind(&["5%", "6"]), Kind::Text);
    assert_eq!(kind(&["00123", "00456"]), Kind::Text, "codes keep their zeros");
    assert_eq!(kind(&["31/12/2026", "01/11/2026"]), Kind::Date("%d/%m/%Y".into()));
    let r = one("v", &["01/02/2026", "03/04/2026"]);
    assert_eq!(r.columns[1].kind, Kind::Text);
    assert!(r.notes.iter().any(|n| n.contains("day first or month first")));
    let r = one("v", &["1", "2", "3 est."]);
    assert_eq!(r.columns[1].kind, Kind::Text);
    assert!(r.notes.iter().any(|n| n.contains("3 est.") && n.contains("row 3")), "{:?}", r.notes);
    // a page that writes 1.234,5
    let r = one("v", &["1.234,5", "2.000"]);
    assert_eq!((r.style, numbers(&r.frame, "v")), (Style::Comma, vec![Some(1234.5), Some(2000.0)]));
    assert!(one("v", &["1.234", "2.000"]).notes.iter().any(|n| n.contains("two ways")), "told when it can't be known");
}

/// A made-up website: the page now, and how often it was asked.
#[derive(Default)]
struct Site {
    page: RefCell<String>,
    kind: &'static str,
    built: Option<String>,
    opened: RefCell<usize>,
}

impl Source for Site {
    fn get(&self, url: &str, _: &JobCtx) -> Result<Answer> {
        if self.page.borrow().is_empty() {
            bail!("a.com could not be reached");
        }
        Ok(Answer { url: url.into(), kind: if self.kind.is_empty() { "text/html".into() } else { self.kind.into() }, data: self.page.borrow().clone().into_bytes() })
    }
}

impl Browser for Site {
    fn page(&self, _: &str, _: &JobCtx) -> Result<String> {
        *self.opened.borrow_mut() += 1;
        self.built.clone().ok_or_else(|| anyhow::anyhow!("no browser"))
    }
}

fn site(page: String) -> Site {
    Site { page: RefCell::new(page), ..Default::default() }
}

#[test]
fn web_a_page_built_by_scripts_is_read_through_the_browser_and_nothing_else_is() {
    let ctx = JobCtx::inert();
    let see = |s: &Site, how| look("a.com/x", how, s, s, &ctx).map_err(|e| format!("{e:#}"));
    let mut s = site("<html><script>build()</script><div id=app></div></html>".into());
    assert!(see(&s, How::Plain).is_err_and(|e| e.contains("scripts") && e.contains("no browser")));
    s.built = Some(rates("1", ""));
    let f = see(&s, How::Plain).expect("found");
    assert_eq!((f.how, f.tables.len()), (How::Browser, 2));
    // a page that has its tables is not opened in the browser, unless asked
    s.page.replace(rates("2", ""));
    s.opened.replace(0);
    assert_eq!(see(&s, How::Plain).map(|f| f.how), Ok(How::Plain));
    assert_eq!(*s.opened.borrow(), 0);
    assert_eq!(see(&s, How::Browser).map(|f| f.how), Ok(How::Browser));
    // a refusal is told and never tried another way
    s.opened.replace(0);
    s.page.replace("<html><head><title>Request Rejected</title></head><script></script></html>".into());
    assert!(see(&s, How::Plain).is_err_and(|e| e.contains("refused")));
    assert_eq!(*s.opened.borrow(), 0);
}

#[test]
fn web_a_csv_or_json_address_is_a_table_too() {
    let ctx = JobCtx::inert();
    let get = |page: &str, kind: &'static str| {
        let s = Site { page: RefCell::new(page.into()), kind, ..Default::default() };
        look("https://a.com/files/rates.csv?x=1", How::Plain, &s, &s, &ctx).map(|f| f.tables).map_err(|e| format!("{e:#}"))
    };
    let t = get("Bank,Amount\n\"A, B\",\"1,200\"\nC,5\n", "text/csv").expect("csv");
    assert_eq!((t[0].name.as_str(), texts(&t[0])), ("rates", vec![vec!["Bank", "Amount"], vec!["A, B", "1,200"], vec!["C", "5"]]));
    let t = get("\n,\nBank,Amount\nA,1\n", "text/csv").expect("csv");
    assert_eq!(texts(&t[0]), [["Bank", "Amount"], ["A", "1"]], "blank lines at the top are not the headings");
    let t = get("{\"ok\":true,\"data\":{\"rows\":[{\"id\":\"007\",\"v\":1.5},{\"id\":\"008\",\"v\":null}]}}", "application/json").expect("json");
    assert_eq!(t[0].name, "data rows");
    let r = ready(&t[0], 1, false, None).expect("ready");
    assert_eq!((words(&r.frame, "id"), numbers(&r.frame, "v")), (vec!["007".to_string(), "008".into()], vec![Some(1.5), None]));
    assert!(get("%PDF-1.7", "application/pdf").is_err_and(|e| e.contains("PDF publication")));
}

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("web_import_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn at(day: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2027, 1, day).and_then(|d| d.and_hms_opt(9, 30, 0)).expect("day")
}

/// The cross rates of the made-up page, kept in the way given.
fn kept(name: &str, s: &Site, keep: Keep) -> PathBuf {
    let ctx = JobCtx::inert();
    let f = look("https://a.com/rates", How::Plain, s, s, &ctx).expect("page");
    let g = &f.tables[1];
    let r = ready(g, g.heads, false, None).expect("ready");
    let table = place_for(&folder(name), "Cross rates").expect("place");
    let saved = Saved { format: 1, url: f.url, how: f.how, table: g.name.clone(), place: 1, heads: g.heads, groups: false, style: r.style, columns: r.columns, keep, keys: vec!["Currency".into()], updated: at(1) };
    create(&table, &saved, r.frame, &ctx).expect("created");
    table
}

fn open(p: &Path) -> DataFrame {
    ParquetReader::new(std::fs::File::open(p).expect("file")).finish().expect("table")
}

fn again(p: &Path, s: &Site, day: u32) -> Result<micro_parquet::web_import::saved::Outcome, String> {
    update(p, s, s, at(day), &JobCtx::inert()).map_err(|e| format!("{e:#}"))
}

#[test]
fn web_update_with_the_newest_shows_what_the_page_shows() {
    let s = site(rates("125.45", ""));
    let p = kept("newest", &s, Keep::Newest);
    assert!(place_for(p.parent().expect("dir"), "Cross rates").is_err(), "a table is never written over by a new one");
    s.page.replace(rates("126", "<tr><td>GBP</td><td>159</td><td>160</td></tr>"));
    let o = again(&p, &s, 2).expect("updated");
    assert_eq!((o.before, o.after), (2, 3));
    assert_eq!(numbers(&open(&p), "Bid"), [Some(126.0), Some(0.77), Some(159.0)]);
    assert_eq!(recipe(&p).expect("recipe").expect("there").updated, at(2));
}

#[test]
fn web_update_by_rows_adds_new_ones_takes_changed_values_and_keeps_the_rest() {
    let s = site(rates("125.45", ""));
    let p = kept("rows", &s, Keep::Rows);
    // EUR is revised, JPY has left the page, GBP is new
    s.page.replace(rates("126", "<tr><td>GBP</td><td>159</td><td>160</td></tr>").replace("<tr><td>JPY</td><td>0.77</td><td>0.78</td></tr>", ""));
    let o = again(&p, &s, 2).expect("updated");
    assert_eq!((o.before, o.after, o.added, o.changed), (2, 3, 1, 1));
    let df = open(&p);
    assert_eq!((words(&df, "Currency"), numbers(&df, "Bid")), (vec!["EUR".to_string(), "JPY".into(), "GBP".into()], vec![Some(126.0), Some(0.77), Some(159.0)]));
    let c = open(&changes_path(&p));
    assert_eq!((words(&c, "Row"), words(&c, "Column"), words(&c, "Old value"), words(&c, "New value")), (vec!["EUR".to_string()], vec!["Bid".to_string()], vec!["125.45".to_string()], vec!["126.0".to_string()]));
    // nothing new: nothing is listed again
    let o = again(&p, &s, 3).expect("updated");
    assert_eq!((o.added, o.changed, open(&changes_path(&p)).height()), (0, 0, 1));
    // two rows with one key can't be matched
    let before = std::fs::read(&p).expect("file");
    s.page.replace(rates("127", "<tr><td>EUR</td><td>1</td><td>1</td></tr>"));
    assert!(again(&p, &s, 4).is_err_and(|e| e.contains("more than one row")));
    assert_eq!(std::fs::read(&p).expect("file"), before);
}

#[test]
fn web_update_by_days_keeps_every_day_once() {
    let s = site(rates("125.45", ""));
    let p = kept("days", &s, Keep::Days);
    s.page.replace(rates("126", ""));
    again(&p, &s, 2).expect("day 2");
    s.page.replace(rates("127", ""));
    let o = again(&p, &s, 2).expect("day 2 again");
    assert_eq!((o.before, o.after), (4, 4));
    let df = open(&p);
    assert_eq!(df.get_column_names()[0].as_str(), FETCHED_ON);
    assert_eq!(numbers(&df, "Bid"), [Some(125.45), Some(0.77), Some(127.0), Some(0.77)]);
}

#[test]
fn web_an_update_that_does_not_fit_changes_nothing() {
    let s = site(rates("125.45", ""));
    let p = kept("stops", &s, Keep::Newest);
    let before = (std::fs::read(&p).expect("file"), std::fs::read(recipe_path(&p)).expect("recipe"));
    for (page, says) in [
        (String::new(), "could not be reached"),
        ("<html><body>Closed today</body></html>".into(), "no table"),
        (rates("125.45", "").replace("<th>Ask</th>", "<th>Offer</th>"), "Missing: \"Ask\""),
        (rates("see note", ""), "see note"),
        (rates("125.45", "").replace("B. Cross", "C. Cross").replace("A. Dollar", "B. Dollar").replace("<h2>", "<table><tr><th>z</th></tr><tr><td>1</td></tr></table><table><tr><th>z</th></tr><tr><td>1</td></tr></table><h2>"), "several tables fit"),
    ] {
        s.page.replace(page);
        let e = again(&p, &s, 2).expect_err(says);
        assert!(e.contains(says), "{says}: {e}");
        assert_eq!((std::fs::read(&p).expect("file"), std::fs::read(recipe_path(&p)).expect("recipe")), before, "{says}");
    }
    // the table moved down the page under its own name: it is found
    s.page.replace(rates("130", "").replace("<h2>", "<table><tr><th>Currency</th><th>Bid</th><th>Ask</th></tr><tr><td>XXX</td><td>1</td><td>1</td></tr></table><h2>"));
    again(&p, &s, 2).expect("found by name");
    assert_eq!(words(&open(&p), "Currency"), ["EUR", "JPY"]);
}

#[test]
fn web_keys_must_tell_every_row_apart() {
    let g = tables("<table><tr><th>Day</th><th>Bank</th><th>v</th></tr><tr><td>Mon</td><td>A</td><td>1</td></tr><tr><td>Mon</td><td>B</td><td>1</td></tr></table>");
    let f = ready(&g[0], 1, false, None).expect("ready").frame;
    assert!(key_problem(&f, &[]).is_some());
    assert!(key_problem(&f, &["Day".into()]).is_some_and(|p| p.contains("Mon")));
    assert_eq!(key_problem(&f, &["Day".into(), "Bank".into()]), None);
}

/// Needs the internet, and a browser for the second part: `cargo test --test v6_web_import -- --ignored --nocapture`.
#[test]
#[ignore]
fn web_live() {
    let ctx = JobCtx::inert();
    let url = std::env::var("WEB_URL").unwrap_or_else(|_| "https://www.bb.org.bd/en/index.php/econdata/exchangerate".into());
    for how in [How::Plain, How::Browser] {
        let t = std::time::Instant::now();
        let f = look(&url, how, &Internet, &Installed(std::env::var_os("WEB_BROWSER").map(PathBuf::from)), &ctx).unwrap_or_else(|e| panic!("{how:?}: {e:#}"));
        println!("{how:?} {:?} {} tables, {} ms", f.title, f.tables.len(), t.elapsed().as_millis());
        for g in &f.tables {
            let r = ready(g, g.heads, false, None).expect("ready");
            println!("{:?} {:?}\n{}", g.name, r.notes, r.frame);
        }
    }
    assert!(look("http://bb.org.bd.invalid/", How::Plain, &Internet, &Installed(None), &ctx).is_err());
}
