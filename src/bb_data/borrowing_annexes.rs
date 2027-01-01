//! The two annexes of the Government Domestic Borrowing report: every instrument the government borrows with from the banking
//! system (Annex 1), and savings schemes, bills and bonds held outside the banks (Annex 2). A line whose printed change does not
//! fit its amounts is left out and named.

use anyhow::{bail, Context, Result};
use chrono::{Datelike, Months, NaiveDate};

use super::grid::{find_line, plain, rows, Cell, Row};
use super::matrix::{place, zone, GridRow, Printed, Zone};
use super::period::{Heading, Period, Status};
use super::tables::{figure, find, line, optional, without_serial, Line, Reading, FLOW, VALUE};
use crate::pdf_publications::PdfTextBox;

const CRORE: &str = "BDT crore";
const BANKS: &str = "Borrowing from the banking system (Annex 1)";
const OTHERS: &str = "Borrowing from non-bank sources (Annex 2)";

const BANK_LINES: &[Line] = &[
    line("Ways and Means", "Bangladesh Bank, ways and means advances", CRORE),
    line("Overdraft Block", "Bangladesh Bank, overdraft block", CRORE),
    line("Devolvement", "Bangladesh Bank, devolvement", CRORE),
    line("a) Treasury Bills", "Bangladesh Bank, devolvement: treasury bills", CRORE),
    line("b) Treasury Bonds", "Bangladesh Bank, devolvement: treasury bonds", CRORE),
    line("c) Other Bonds", "Bangladesh Bank, devolvement: other bonds and sukuk", CRORE),
    line("Government Currency", "Bangladesh Bank, government currency liabilities", CRORE),
    line("Advances to Govt. against RFI", "Bangladesh Bank, advances against RFI from the IMF", CRORE),
    line("Advances to Autonomous", "Bangladesh Bank, advances to autonomous bodies", CRORE),
    line("Accured Interest|Accrued Interest", "Bangladesh Bank, accrued interest", CRORE),
    line("Government Deposits", "Bangladesh Bank, government deposits (-)", CRORE),
    line("Balances of GIIB", "Bangladesh Bank, balances of the GIIB fund (-)", CRORE),
    line("Govt. Lending Fund", "Bangladesh Bank, government lending fund (-)", CRORE),
    line("A. Total", "Bangladesh Bank, total", CRORE),
    line("Government Treasury Bills", "Banks, treasury bills", CRORE),
    line("i) Treasury Bills", "Banks, treasury bills, less than 1 year", CRORE),
    line("Bangladesh Govt. Treasury Bonds (BGTB)", "Banks, treasury bonds (BGTB)", CRORE),
    line("i) 2-years", "Banks, treasury bonds, 2-year", CRORE),
    line("ii) 3-years(FRTB)", "Banks, treasury bonds, 3-year floating rate", CRORE),
    line("iii) 5-years", "Banks, treasury bonds, 5-year", CRORE),
    line("iv) 10-years", "Banks, treasury bonds, 10-year", CRORE),
    line("v) 15-years", "Banks, treasury bonds, 15-year", CRORE),
    line("vi) 20-years", "Banks, treasury bonds, 20-year", CRORE),
    line("Others Treasury Bonds|Other Treasury Bonds", "Banks, special purpose bonds", CRORE),
    line("a) 1 Year and above", "Banks, special purpose bonds, 1 to 5 years", CRORE),
    optional("i) 3-years interest free", "Banks, special purpose bonds: BKB, 3-year", CRORE),
    line("b) 5 Years and above", "Banks, special purpose bonds, 5 years and above", CRORE),
    optional("i) 13-years BJMC", "Banks, special purpose bonds: BJMC, 13-year", CRORE),
    line("ii) 07-years SPTB-2026 Hanif|07-years SPTB-2026 Hanif|ii) Agrani", "Banks, special purpose bonds: Hanif Flyover, 5% interest", CRORE),
    line("iii) Fertilizer", "Banks, special purpose bonds: fertiliser", CRORE),
    line("iv) Electricity", "Banks, special purpose bonds: electricity", CRORE),
    line("v) 07-years SPTB-2026 Hanif|07-years SPTB-2026 Hanif|v) (Janata", "Banks, special purpose bonds: Hanif Flyover, interest free", CRORE),
    line("Bangladesh Govt. Investment Sukuk", "Banks, government investment sukuk (BGIS)", CRORE),
    line("05 Years Bangladesh Govt. Investment Sukuk|Years Bangladesh Govt. Investment Sukuk", "Banks, government investment sukuk, 5-year ijarah", CRORE),
    line("Sub-Total", "Banks, government securities, total", CRORE),
    line("Prize Bond", "Banks, prize bonds", CRORE),
    line("Advances to Food", "Banks, advances to the food ministry", CRORE),
    line("Advances to Other Ministries", "Banks, advances to other ministries", CRORE),
    line("Advances to Auto", "Banks, advances to autonomous bodies", CRORE),
    line("Accrued Interest|Accured Interest", "Banks, accrued interest", CRORE),
    line("Deposits of Ministries", "Banks, deposits of ministries and departments (-)", CRORE),
    line("Deposits of Auto", "Banks, deposits of autonomous bodies (-)", CRORE),
    line("SBs's Balances of GIIB", "Banks, balances of the GIIB fund", CRORE),
    line("i) Investment to GIIB", "Banks, investment in the GIIB fund", CRORE),
    line("ii) Borrowing from GIIB", "Banks, borrowing from the GIIB fund (-)", CRORE),
    line("Borrowing from Govt. on Lending", "Banks, borrowing from government on-lending (-)", CRORE),
    line("Borrowing from Govt. Financial", "Banks, borrowing from the financial stimulus fund (-)", CRORE),
    line("B. Total", "Banks, total", CRORE),
    line("Grand Total", "Banking system, total", CRORE),
];

/// The same line without the overdraft one: "Overdraft" also starts "Overdraft Block", so it is matched whole.
const OVERDRAFT: Line = line("Overdraft", "Bangladesh Bank, overdraft", CRORE);

const SCHEMES: &[Line] = &[
    line("Defence Savings", "Defence savings certificate", CRORE),
    line("5-year Bangladesh Savings", "5-year Bangladesh savings certificate", CRORE),
    line("3-year Savings", "3-year savings certificate", CRORE),
    line("Bonus Savings", "Bonus savings certificate", CRORE),
    line("6-month interest", "6-month interest bearing savings certificate", CRORE),
    line("Family Savings", "Family savings certificate", CRORE),
    line("3-month interest", "3-month interest bearing savings certificate", CRORE),
    line("Jamanat Savings", "Jamanat savings certificate", CRORE),
    line("Pensioner Savings", "Pensioner savings certificate", CRORE),
    line("Post Office Savings", "Post office savings bank", CRORE),
    line("a) General", "Post office savings bank, general account", CRORE),
    line("b) Fixed", "Post office savings bank, fixed account", CRORE),
    line("c) Bonus", "Post office savings bank, bonus account", CRORE),
    line("Postal Life", "Postal life insurance", CRORE),
    line("Prize Bond", "Prize bonds", CRORE),
    line("Wage Earners", "Wage earners' development bond", CRORE),
    line("3-year National Investment", "3-year national investment bond", CRORE),
    line("US $ Premium", "US$ premium bond", CRORE),
    line("US $ Investment", "US$ investment bond", CRORE),
    line("Flow total of NSS", "National savings schemes, total", CRORE),
];

const HELD: &[Line] = &[
    line("i) Government Treasury Bills", "Treasury bills held outside banks", CRORE),
    line("ii) Bangladesh Govt. Treasury Bonds", "Treasury bonds held outside banks", CRORE),
    line("a) 2-year", "Treasury bonds held outside banks, 2-year", CRORE),
    line("b) 3-year(FRTB)", "Treasury bonds held outside banks, 3-year floating rate", CRORE),
    line("c) 5-year", "Treasury bonds held outside banks, 5-year", CRORE),
    line("d) 10-year", "Treasury bonds held outside banks, 10-year", CRORE),
    line("e) 15-year", "Treasury bonds held outside banks, 15-year", CRORE),
    line("f) 20-year", "Treasury bonds held outside banks, 20-year", CRORE),
    line("iii) Bangladesh Government Investment Sukuk", "Government investment sukuk held outside banks", CRORE),
    line("a) 05 Years", "Government investment sukuk held outside banks, 5-year ijarah", CRORE),
];

fn plain_heading(period: Period) -> Heading {
    Heading { period, over: None, status: Status::Final }
}

fn month(d: NaiveDate) -> Result<Heading> {
    Period::month(d.year(), d.month()).map(plain_heading).context("the month on the cover is not a date")
}

/// July to this month of its fiscal year.
fn so_far(d: NaiveDate) -> Result<Heading> {
    let fy = if d.month() >= 7 { d.year() + 1 } else { d.year() };
    if d.month() == 7 { month(d) } else { Period::months_of_fy(fy, 7, d.month()).map(plain_heading).context("the month on the cover is not a date") }
}

fn june_before(d: NaiveDate) -> Result<Heading> {
    let y = if d.month() >= 7 { d.year() } else { d.year() - 1 };
    Period::month(y, 6).map(plain_heading).context("the month on the cover is not a date")
}

fn val(r: &GridRow, k: usize) -> Option<&Printed> {
    r.vals.get(k).and_then(Option::as_ref)
}

/// True when `new - old` is the printed change, but for rounding. A figure that is not printed cannot be checked.
fn change(old: Option<&Printed>, new: Option<&Printed>, by: Option<&Printed>) -> bool {
    let (Some(a), Some(b), Some(c)) = (old, new, by) else { return true };
    (b.value - a.value - c.value).abs() <= 0.16
}

struct Put<'a> {
    table: &'a str,
    issue: NaiveDate,
    out: Reading,
}

impl Put<'_> {
    fn put(&mut self, name: &str, measure: &str, h: Heading, p: Option<&Printed>) {
        if let Some(p) = p {
            self.out.figures.push(figure(self.table, name, measure, h, p.value, CRORE, self.issue, &p.text));
        }
    }
    fn misfit(&mut self, name: &str) {
        self.out.problems.push(format!("{}: the printed change of \"{name}\" does not fit its amounts, so the line was left out.", self.table));
    }
}

pub fn read(boxes: &[PdfTextBox], issue: NaiveDate) -> Reading {
    let mut all = Reading::default();
    for (name, r) in [(BANKS, annex_1(boxes, issue)), (OTHERS, annex_2(boxes, issue))] {
        match r {
            Ok(r) => {
                all.figures.extend(r.figures);
                all.problems.extend(r.problems);
            }
            Err(e) => all.problems.push(format!("{name}: {e}.")),
        }
    }
    all
}

fn annex_1(boxes: &[PdfTextBox], issue: NaiveDate) -> Result<Reading> {
    let (page, top) = find_line(boxes, "Table I : Government Domestic Borrowing from the Banking System in", 5, 3.0).context("it was not found")?;
    let mut all: Vec<Row> = rows(boxes, page, top - 3.0, 0.0, 2.0).into_iter().take_while(|r| !r.cells.iter().any(|c| c.text.starts_with("Source"))).collect();
    for r in &mut all {
        // Issue dates and objectives stand between the names and the figures.
        r.cells.retain(|c| (c.x0 < 150.0 || c.x1 > 335.0) && !["scheduledbankssbs", "bangladeshbank", "a", "b"].contains(&plain(&c.text).as_str()));
    }
    // In July the month is the whole year so far, so its change is printed once.
    let n = if issue.month() == 7 { 3 } else { 5 };
    let m = place(&all, &Zone { tol: 3.6, reach: 7.8, ..zone(60.0, 314.0, 548.0, n) })?;
    let before = issue.checked_sub_months(Months::new(1)).context("the month on the cover is not a date")?;
    let (june, prev, now, year) = (june_before(issue)?, month(before)?, month(issue)?, so_far(issue)?);
    let want = if n == 3 { vec![june, now] } else { vec![june, prev, now] };
    for (k, w) in want.iter().enumerate() {
        let h = m.period(k)?;
        if h.period.end != w.period.end {
            bail!("the column for {} is headed {}", w.period.label(), h.period.label());
        }
    }
    let mut o = Put { table: BANKS, issue, out: Reading::default() };
    let mut next = 0;
    let mut misfits: Vec<&str> = Vec::new();
    for r in &m.rows {
        let label = without_serial(&r.label);
        let l = if plain(label) == "overdraft" {
            OVERDRAFT
        } else {
            let Some(i) = find(&BANK_LINES[next..], label) else { bail!("the line \"{}\" is new or has moved", r.label) };
            if let Some(l) = BANK_LINES[next..next + i].iter().find(|l| !l.optional) {
                bail!("the line \"{}\" is missing", l.name);
            }
            next += i + 1;
            BANK_LINES[next - 1]
        };
        // A change that does not fit takes the older amount with it: the other change vouches for the rest.
        let (by_month, by_year) = if n == 3 {
            let y = change(val(r, 0), val(r, 1), val(r, 2));
            (y, y)
        } else {
            (change(val(r, 1), val(r, 2), val(r, 3)), change(val(r, 0), val(r, 2), val(r, 4)))
        };
        if !by_month || !by_year {
            misfits.push(l.name);
        }
        if !by_month && !by_year {
            continue;
        }
        if by_year {
            o.put(l.name, VALUE, june, val(r, 0));
        }
        o.put(l.name, VALUE, now, val(r, if n == 3 { 1 } else { 2 }));
        if n == 3 {
            o.put(l.name, FLOW, now, val(r, 2));
            continue;
        }
        // In August the month before is July, and in the other months it is never June, so nothing is put twice.
        if by_month {
            o.put(l.name, VALUE, prev, val(r, 1));
            o.put(l.name, FLOW, now, val(r, 3));
        }
        if by_year {
            o.put(l.name, FLOW, year, val(r, 4));
        }
    }
    if !misfits.is_empty() {
        let (few, n) = (misfits.iter().take(3).copied().collect::<Vec<_>>().join("; "), misfits.len());
        let more = if n > 3 { format!("; and {} more", n - 3) } else { String::new() };
        o.out.problems.push(format!("{BANKS}: in {n} line(s) a printed change does not fit its amounts, so that change and the older amount were left out ({few}{more})."));
    }
    if next != BANK_LINES.len() {
        bail!("its last lines are missing");
    }
    Ok(o.out)
}

fn annex_2(boxes: &[PdfTextBox], issue: NaiveDate) -> Result<Reading> {
    let (page, top) = find_line(boxes, "Table-II: Government Domestic Borrowing from Other than Bank in", 5, 3.0).context("it was not found")?;
    let all: Vec<Cell> = rows(boxes, page, top + 2.0, 0.0, 2.0).into_iter().flat_map(|r| r.cells).collect();
    let last_year = issue.checked_sub_months(Months::new(12)).context("the month on the cover is not a date")?;
    let years = [last_year, issue];
    // The title must be about this month; the columns have the same months of the year before.
    let title: String = all.iter().filter(|c| c.y > top - 2.0).map(|c| c.text.as_str()).collect::<Vec<_>>().join(" ");
    let named = title.rsplit_once(" in ").and_then(|(_, t)| super::period::heading(t.trim()));
    if named.map(|h| h.period) != Some(so_far(issue)?.period) {
        bail!("its title is not about {}", so_far(issue)?.period.label());
    }
    let y_of = |label: &str| all.iter().find(|c| c.x0 < 240.0 && plain(&c.text).starts_with(&plain(label))).map(|c| c.y).with_context(|| format!("the line \"{label}\" was not found"));
    let part = |from: f64, to: f64| vec![Row { y: from, cells: all.iter().filter(|c| c.y <= from && c.y > to).cloned().collect() }];
    let (y18, y19h, yi, y20, y21) = (y_of("18. Outstanding total")?, y_of("Govt. Treasury Bills/Bonds")?, y_of("i) Government Treasury Bills")?, y_of("20. Flow total")?, y_of("21. Outstanding of")?);
    let end = y_of("Sources").or_else(|_| y_of("Source"))?;
    let at = |cols| Zone { tol: 3.6, reach: 5.0, ..zone(40.0, 241.0, 740.0, cols) };
    let mut o = Put { table: OTHERS, issue, out: Reading::default() };

    let m = place(&part(top - 3.0, y18 + 8.0), &at(8))?;
    m.check(&["", "Principal", "Interest", "Net", "", "Principal", "Interest", "Net"])?;
    if m.rows.len() != SCHEMES.len() {
        bail!("it has {} savings schemes, not the {} this app knows", m.rows.len(), SCHEMES.len());
    }
    for (r, l) in m.rows.iter().zip(SCHEMES) {
        if find(std::slice::from_ref(l), without_serial(&r.label)).is_none() {
            bail!("the line \"{}\" is new or has moved", r.label);
        }
        for (b, d) in years.iter().enumerate() {
            let h = so_far(*d)?;
            let v = |k: usize| val(r, 4 * b + k);
            if !change(v(1), v(0), v(3)) {
                o.misfit(l.name);
                continue;
            }
            for (k, what) in ["sale", "repayment", "interest", "net sale"].iter().enumerate() {
                o.put(&format!("{}, {what}", l.name), VALUE, h, v(k));
            }
        }
    }
    // What is outstanding: at the end of June, at the end of this month, and (once) the change between them.
    for (rows, cols, name) in [
        (part(y18 + 3.0, y19h + 3.0), 4, "National savings schemes, outstanding"),
        (part(y19h - 3.0, yi + 4.0), 6, "Bills, bonds and sukuk held outside banks"),
        (part(y21 + 3.0, end + 4.0), 4, "Non-bank sources, outstanding"),
    ] {
        let m = place(&rows, &Zone { reach: 11.0, ..at(cols) })?;
        let [r] = m.rows.as_slice() else { bail!("the figures of \"{name}\" are not where they were") };
        let size = cols / 2;
        for (b, d) in years.iter().enumerate() {
            let v = |k: usize| val(r, size * b + k);
            if size == 3 && !change(v(0), v(1), v(2)) {
                o.misfit(name);
                continue;
            }
            o.put(name, VALUE, june_before(*d)?, v(0));
            o.put(name, VALUE, month(*d)?, v(1));
            if size == 3 {
                o.put(name, FLOW, so_far(*d)?, v(2));
            }
        }
    }
    let m = place(&part(yi + 4.0, y20 + 4.0), &at(4))?;
    if m.rows.len() != HELD.len() {
        bail!("it has {} lines of bills and bonds, not the {} this app knows", m.rows.len(), HELD.len());
    }
    for (r, l) in m.rows.iter().zip(HELD) {
        // The name of the sukuk line stands nearer to the line above in some issues, so only names that are there are checked.
        if !r.label.is_empty() && find(std::slice::from_ref(l), &r.label).is_none() {
            bail!("the line \"{}\" is new or has moved", r.label);
        }
        for (b, d) in years.iter().enumerate() {
            o.put(l.name, VALUE, month(*d)?, val(r, 2 * b));
            o.put(l.name, FLOW, so_far(*d)?, val(r, 2 * b + 1));
        }
    }
    let m = place(&part(y20 + 4.0, y20 - 4.0), &at(2))?;
    for r in &m.rows {
        for (b, d) in years.iter().enumerate() {
            o.put("Non-bank sources, net borrowing", VALUE, so_far(*d)?, val(r, b));
        }
    }
    Ok(o.out)
}
