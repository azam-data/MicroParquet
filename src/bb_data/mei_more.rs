//! The tables of the Major Economic Indicators that are not one line per name or month: breakdowns by bank, item and country,
//! and those with a fiscal year over a block of columns. Read in the layout used since the August 2026 issue. Where the report
//! prints a sum or a change, it must fit, or the table (or the row) is left out and named.

use anyhow::{bail, Context, Result};
use chrono::NaiveDate;

use super::grid::{plain, Cell, Row};
use super::matrix::{change_fits, clean, named_period, place, zone, GridRow, Matrix, Printed, Zone};
use super::period::{heading, Heading, Period, Span};
use super::tables::{add_once, figure, find, line, without_serial, Line, Reading, VALUE, YEARLY};

const CRORE: &str = "BDT crore";
const MUSD: &str = "million US$";
const LMT: &str = "lakh tonnes";
const TARGET: &str = "Target";
const SHARE: &str = "% of total";

pub struct More {
    /// How its title starts (`|` between the ways it has been printed). `find_nth` says which of several with one title.
    pub title: &'static str,
    pub nth: usize,
    pub name: &'static str,
    pub read: fn(&str, &[Row], NaiveDate) -> Result<Reading>,
}

const fn more(title: &'static str, name: &'static str, read: fn(&str, &[Row], NaiveDate) -> Result<Reading>) -> More {
    More { title, nth: 0, name, read }
}

pub const MORE: &[More] = &[
    more("3.1. Bank Group-wise Liquid Assets|3.1 . Bank Group-wise Liquid Assets", "Liquid assets by bank group", liquid_assets),
    more("4.3. Sector-wise Interest Rate Spread", "Interest rate spread by sector", sector_spread),
    more("6. Public Finance", "Tax revenue", tax_revenue),
    more("6.2. National Savings Certificate", "National savings certificates", savings),
    more("8.1. Index of Industrial Production|8.2. Index of Industrial Production of Manufacturing", "Industrial production", production),
    more("9. Food Situations", "Food grains", food),
    more("10.1. Agricultural Credit", "Agricultural and rural credit", farm_credit),
    more("10.3. Overdue and Outstanding Agricultural", "Agricultural credit, overdue", farm_overdue),
    more("11.1. Industrial Term Loans", "Industrial term loans", term_loans),
    more("11.2. Cottage, Micro, Small", "CMSME loans", cmsme),
    more("12.2. Category-wise Exports|12.2. Category-wise Breakdown of Exports", "Exports by category", exports_by_category),
    more("13.2. Category-wise Breakdown", "Imports by category", imports_by_category),
    more("13.3. Item-wise Fresh Opening", "Import L/Cs by group", lc_groups),
    more("13.4. Projected Import LCs", "Projected import L/Cs", lc_projected),
    more("14.2. Remittance Inflow from Top Ten", "Workers' remittances by country", remit_countries),
    more("15.2. Gross Foreign Exchange Balance Held", "Commercial banks' foreign exchange", banks_fx),
    more("18. Foreign Aid", "Foreign aid", foreign_aid),
    more("Break-up of Fresh Opening and Settlement", "Import L/Cs by item", lc_items_1),
    More { title: "Break-up of Fresh Opening and Settlement", nth: 1, name: "Import L/Cs by item", read: lc_items_2 },
];

struct Out<'a> {
    table: &'a str,
    issue: NaiveDate,
    r: Reading,
}

impl Out<'_> {
    fn put(&mut self, name: &str, measure: &str, h: Heading, unit: &str, p: Option<&Printed>) {
        if let Some(p) = p {
            add_once(&mut self.r, figure(self.table, name, measure, h, p.value, unit, self.issue, &p.text));
        }
    }
    fn left(&mut self, what: String) {
        self.r.problems.push(format!("{}: {what}.", self.table));
    }
    fn done(mut self) -> Result<Reading> {
        self.r.figures.retain(|f| !f.value.is_nan());
        if self.r.figures.is_empty() {
            bail!("no figures were found in it");
        }
        Ok(self.r)
    }
}

fn out(table: &str, issue: NaiveDate) -> Out<'_> {
    Out { table, issue, r: Reading::default() }
}

/// The rows from the one that holds a piece starting with `word` (left out itself when `after`), and those before it.
fn split<'a>(rows: &'a [Row], word: &str, after: bool) -> Result<(&'a [Row], &'a [Row])> {
    let want = plain(word);
    let i = rows.iter().position(|r| r.cells.iter().any(|c| plain(&c.text).starts_with(&want))).with_context(|| format!("\"{word}\" was not found in it"))?;
    Ok((&rows[..i], &rows[i + usize::from(after)..]))
}

fn val(r: &GridRow, k: usize) -> Option<&Printed> {
    r.vals.get(k).and_then(Option::as_ref)
}
fn sub(r: &GridRow, k: usize) -> Option<&Printed> {
    r.under.get(k).and_then(Option::as_ref)
}
fn num(r: &GridRow, k: usize) -> f64 {
    val(r, k).map_or(0.0, |p| p.value)
}

/// Parts must add up to their sum, but for the rounding of each.
fn adds_up(parts: &[f64], sum: f64, what: &str) -> Result<()> {
    let have: f64 = parts.iter().sum();
    if (have - sum).abs() > 0.5 * (parts.len() as f64 + 1.0) {
        bail!("{what} does not add up ({have:.1} against the printed {sum})");
    }
    Ok(())
}

/// The rows of a table with the names they must have, in order.
fn named<'a>(m: &'a Matrix, lines: &'static [Line]) -> Result<Vec<(Line, &'a GridRow)>> {
    let mut next = 0;
    let mut v = Vec::new();
    for r in &m.rows {
        let Some(i) = find(&lines[next..], without_serial(&r.label)) else { bail!("the line \"{}\" is new or has moved", r.label) };
        if let Some(l) = lines[next..next + i].iter().find(|l| !l.optional) {
            bail!("the line \"{}\" is missing", l.name);
        }
        v.push((lines[next + i], r));
        next += i + 1;
    }
    match lines[next..].iter().find(|l| !l.optional) {
        Some(l) => bail!("the line \"{}\" is missing", l.name),
        None => Ok(v),
    }
}

fn row_period(r: &GridRow, year: Option<&Heading>) -> Result<Heading> {
    named_period(&r.label, year).with_context(|| format!("the row \"{}\" is not a month or a year this can read", r.label))
}

/// "As of end August 2026" in the first piece that starts so, between two places.
fn end_of(heads: &[Cell], from: f64, to: f64) -> Result<Heading> {
    let text: Vec<String> = heads.iter().filter(|c| c.mid() >= from && c.mid() <= to).map(|c| c.text.replace("As of", " ")).collect();
    let at = text.iter().position(|t| plain(t).starts_with("end")).context("its date was not found")?;
    let one = clean(&text[at]);
    // The year may stand on the next line.
    let two = text.get(at + 1).map(|t| format!("{one} {}", clean(t)));
    let h = heading(&one).or_else(|| two.and_then(|t| heading(&t))).with_context(|| format!("the heading \"{one}\" is not a date this can read"))?;
    Ok(h)
}

// ---- 3.1

const GROUPS: &[Line] = &[
    line("State-Owned", "state-owned banks", CRORE),
    line("Specialised", "specialised banks", CRORE),
    line("Private", "private banks (not Islamic)", CRORE),
    line("Islamic", "Islamic banks", CRORE),
    line("Foreign", "foreign banks", CRORE),
    line("Total", "all banks", CRORE),
];

fn liquid_assets(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    let m = place(rows, &zone(30.0, 120.0, 560.0, 8))?;
    m.check(&["Total Liquid", "Cash", "Local", "Foreign", "Total", "Securities", "Liquid", "Required"])?;
    let june = end_of(m.heads(), 120.0, 190.0)?;
    let now = end_of(m.heads(), 300.0, 440.0)?;
    let all = named(&m, GROUPS)?;
    for k in 0..8 {
        let parts: Vec<f64> = all[..5].iter().map(|(_, r)| num(r, k)).collect();
        adds_up(&parts, num(all[5].1, k), "a column")?;
    }
    let cols = [
        ("Liquid assets, total", june),
        ("Liquid assets, cash in tills and balance with Sonali Bank", now),
        ("Liquid assets, balance with Bangladesh Bank, local currency", now),
        ("Liquid assets, balance with Bangladesh Bank, foreign currency", now),
        ("Liquid assets, balance with Bangladesh Bank, total", now),
        ("Liquid assets, unencumbered approved securities", now),
        ("Liquid assets, total", now),
        ("Liquid assets, minimum required", now),
    ];
    let mut o = out(table, issue);
    for (l, r) in &all {
        adds_up(&[num(r, 2), num(r, 3)], num(r, 4), l.name)?;
        adds_up(&[num(r, 1), num(r, 4), num(r, 5)], num(r, 6), l.name)?;
        for (k, (c, h)) in cols.iter().enumerate() {
            o.put(&format!("{c}, {}", l.name), VALUE, *h, CRORE, val(r, k));
            if k > 0 && k < 6 {
                o.put(&format!("{c}, {}", l.name), "% of total liquid assets", *h, "%", sub(r, k));
            }
        }
    }
    o.done()
}

// ---- 4.3

fn sector_spread(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    let m = place(&months_with_years(rows, 100.0), &zone(30.0, 97.0, 580.0, 10))?;
    m.check(&["SME|Advances", "Spread", "All Other|Advances", "Spread", "Agriculture|Advances", "Spread", "Large|Advances", "Spread", "Services|Advances", "Spread"])?;
    let sectors = ["SME", "all other sectors", "agriculture", "large industries", "services"];
    let mut o = out(table, issue);
    for r in &m.rows {
        let h = row_period(r, None)?;
        for (i, s) in sectors.iter().enumerate() {
            o.put(&format!("Advance rate, {s}"), VALUE, h, "%", val(r, 2 * i));
            o.put(&format!("Interest rate spread, {s}"), VALUE, h, "%", val(r, 2 * i + 1));
        }
    }
    o.done()
}

/// Writes the year that stands on a line of its own ("FY27") into the names of the months under it.
fn months_with_years(rows: &[Row], values_from: f64) -> Vec<Row> {
    let mut year: Option<String> = None;
    let mut v = Vec::new();
    for r in rows {
        let mut r = r.clone();
        let alone = r.cells.iter().all(|c| c.x0 < values_from);
        if let (true, Some(c)) = (alone, r.cells.first()) {
            if heading(&clean(&c.text)).is_some_and(|h| h.period.span == Span::FiscalYear) {
                year = Some(r.cells.iter().map(|c| c.text.trim()).collect::<Vec<_>>().join(" "));
                continue;
            }
        }
        if let (Some(y), Some(c)) = (&year, r.cells.first_mut()) {
            if c.x0 < values_from && heading(&clean(&c.text)).is_none() {
                c.text = format!("{}, {y}", c.text.trim());
            }
        }
        v.push(r);
    }
    v
}

// ---- 6.1

fn tax_revenue(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    // The targets are printed in curly braces under what was collected.
    let mut rows = rows.to_vec();
    for c in rows.iter_mut().flat_map(|r| &mut r.cells) {
        if let Some(t) = c.text.trim().strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
            c.text = format!("({t})");
        }
    }
    let (top, rest) = split(&rows, "Customs", false)?;
    const KINDS: &[Line] = &[line("NBR Tax", "Tax revenue, NBR", CRORE), line("Non-NBR", "Tax revenue, non-NBR", CRORE), line("Total Tax", "Tax revenue, total", CRORE)];
    let mut o = out(table, issue);
    let m = place(top, &zone(30.0, 205.0, 560.0, 4))?;
    let years = m.years(&m.rows[0], 4)?;
    let all = named(&m, KINDS)?;
    for (k, y) in years.iter().enumerate() {
        if let Err(e) = adds_up(&[num(all[0].1, k), num(all[1].1, k)], num(all[2].1, k), &y.period.label()) {
            o.left(format!("{e}, so that year was left out"));
            continue;
        }
        for (l, r) in &all {
            o.put(l.name, VALUE, *y, CRORE, val(r, k));
            o.put(l.name, TARGET, *y, CRORE, sub(r, k));
        }
    }
    let m = place(rest, &zone(20.0, 112.0, 570.0, 7))?;
    m.check(&["Customs", "VAT", "Income", "Others", "Total", "Revenue", "Revenue"])?;
    let names = ["NBR, customs duties", "NBR, VAT", "NBR, income tax", "NBR, others", "NBR", "non-NBR", "total"];
    for r in &m.rows {
        let y = m.years(r, 1)?;
        let h = row_period(r, y.first())?;
        adds_up(&[num(r, 0), num(r, 1), num(r, 2), num(r, 3)], num(r, 4), &r.label)?;
        adds_up(&[num(r, 4), num(r, 5)], num(r, 6), &r.label)?;
        for (k, n) in names.iter().enumerate() {
            o.put(&format!("Tax revenue, {n}"), VALUE, h, CRORE, val(r, k));
            o.put(&format!("Tax revenue, {n}"), YEARLY, h, "%", sub(r, k));
        }
    }
    o.done()
}

// ---- 6.2

fn savings(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    const NAMES: [&str; 4] = ["National savings certificates, sale", "National savings certificates, repayment", "National savings certificates, net sale", "National savings certificates, outstanding"];
    let (top, rest) = split(rows, "Months", false)?;
    let mut o = out(table, issue);
    let m = place(top, &zone(95.0, 160.0, 535.0, 4))?;
    m.check(&["Sale", "Repayment", "Net Sale", "Outstanding"])?;
    for r in &m.rows {
        let h = row_period(r, None)?;
        adds_up(&[num(r, 0), -num(r, 1)], num(r, 2), &r.label)?;
        for (k, n) in NAMES.iter().enumerate() {
            o.put(n, VALUE, h, CRORE, val(r, k));
        }
    }
    let m = place(rest, &zone(30.0, 110.0, 565.0, 8))?;
    m.check(&["Sale", "Repayment", "Net Sale", "Outstanding", "Sale", "Repayment", "Net Sale"])?;
    for r in &m.rows {
        let years = m.years(r, 2)?;
        for (b, y) in years.iter().enumerate() {
            let h = row_period(r, Some(y))?;
            adds_up(&[num(r, 4 * b), -num(r, 4 * b + 1)], num(r, 4 * b + 2), &r.label)?;
            for (k, n) in NAMES.iter().enumerate() {
                // What is outstanding at the end of several months is the last month's, which has its own row.
                let h = if k == 3 && h.period.span != Span::Month { month_of_end(&h)? } else { h };
                // A whole year also stands in the table above, where its last decimal may differ.
                if !(h.period.span == Span::FiscalYear && o.r.figures.iter().any(|f| f.period == h.period && f.indicator == *n && f.measure == VALUE)) {
                    o.put(n, VALUE, h, CRORE, val(r, 4 * b + k));
                }
                o.put(n, YEARLY, h, "%", sub(r, 4 * b + k));
            }
        }
    }
    o.done()
}

fn month_of_end(h: &Heading) -> Result<Heading> {
    use chrono::Datelike;
    let p = Period::month(h.period.end.year(), h.period.end.month()).context("a month is not a date")?;
    Ok(Heading { period: p, ..*h })
}

// ---- 8

fn production(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    let mut o = out(table, issue);
    let unit = "Index, FY16 = 100";
    for (z, head, name) in [
        (zone(30.0, 112.0, 262.0, 2), ["Index", "Percentage"], "Industrial production, large-scale manufacturing"),
        (zone(262.0, 400.0, 560.0, 2), ["Average", "Percentage"], "Industrial production, large-scale manufacturing, average"),
    ] {
        let m = place(rows, &z)?;
        m.check(&head)?;
        for r in &m.rows {
            let h = row_period(r, None)?;
            o.put(name, VALUE, h, unit, val(r, 0));
            o.put(name, YEARLY, h, "%", val(r, 1));
        }
    }
    o.done()
}

// ---- 9

fn food(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    let (top, rest) = split(rows, "Particulars", false)?;
    let mut o = out(table, issue);
    let m = place(top, &zone(30.0, 72.0, 565.0, 9))?;
    m.check(&["Target", "Gross", "Net", "Public", "Private", "Total", "Procurement", "Distribution", "Stock"])?;
    let names = [
        ("Food grains, domestic production (gross)", TARGET),
        ("Food grains, domestic production (gross)", VALUE),
        ("Food grains, domestic production (net)", VALUE),
        ("Food grains, imports, public", VALUE),
        ("Food grains, imports, private", VALUE),
        ("Food grains, imports, total", VALUE),
        ("Food grains, public procurement", VALUE),
        ("Food grains, public distribution", VALUE),
        ("Food grains, public stock, end June", VALUE),
    ];
    for r in &m.rows {
        // "FY27 T": the whole row is the year's target.
        let (label, target) = match r.label.trim().strip_suffix('T') {
            Some(l) => (l.trim().to_string(), true),
            None => (r.label.clone(), false),
        };
        let h = named_period(&label, None).with_context(|| format!("the row \"{}\" is not a year this can read", r.label))?;
        if !target && (num(r, 3) + num(r, 4) - num(r, 5)).abs() > 0.025 {
            bail!("the imports of {} do not add up", h.period.label());
        }
        for (k, (n, measure)) in names.iter().enumerate() {
            o.put(n, if target { TARGET } else { measure }, h, LMT, val(r, k));
        }
    }
    const ITEMS: &[Line] = &[
        line("Production", "Food grains, domestic production (gross)", LMT),
        line("Imports", "Food grains, imports, total", LMT),
        line("Procurement", "Food grains, public procurement", LMT),
        line("Distribution", "Food grains, public distribution", LMT),
        line("Outstanding Food Stock", "Food grains, public stock", LMT),
    ];
    let m = place(rest, &zone(30.0, 220.0, 520.0, 2))?;
    let h = [m.period(0)?, m.period(1)?];
    for (l, r) in named(&m, ITEMS)? {
        for (k, h) in h.iter().enumerate() {
            let h = if l.name.ends_with("stock") { month_of_end(h)? } else { *h };
            o.put(l.name, VALUE, h, l.unit, val(r, k));
        }
    }
    o.done()
}

// ---- 10

fn farm_credit(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    let mut o = out(table, issue);
    for (z, name) in [(zone(30.0, 92.0, 295.0, 4), "Agricultural credit"), (zone(296.0, 355.0, 562.0, 4), "Non-farm rural credit")] {
        let m = place(rows, &z)?;
        m.check(&["Disbursement", "Recovery", "Disbursement", "Recovery"])?;
        for r in &m.rows {
            for (b, y) in m.years(r, 2)?.iter().enumerate() {
                let h = row_period(r, Some(y))?;
                for (k, n) in ["disbursement", "recovery"].iter().enumerate() {
                    o.put(&format!("{name}, {n}"), VALUE, h, CRORE, val(r, 2 * b + k));
                    o.put(&format!("{name}, {n}"), YEARLY, h, "%", sub(r, 2 * b + k));
                }
            }
        }
    }
    o.done()
}

fn farm_overdue(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    let m = place(rows, &zone(30.0, 110.0, 562.0, 6))?;
    m.check(&["Overdue", "Outstanding", "as %", "Overdue", "Outstanding", "as %"])?;
    let mut o = out(table, issue);
    for r in &m.rows {
        for (b, y) in m.years(r, 2)?.iter().enumerate() {
            let h = row_period(r, Some(y))?;
            let (due, all, pct) = (val(r, 3 * b), val(r, 3 * b + 1), val(r, 3 * b + 2));
            if let (Some(d), Some(a), Some(p)) = (due, all, pct) {
                if (d.value / a.value * 100.0 - p.value).abs() > 0.02 {
                    bail!("the overdue share for {} does not fit its figures", h.period.label());
                }
            }
            for (k, n) in ["overdue", "outstanding"].iter().enumerate() {
                o.put(&format!("Agricultural and rural credit, {n}"), VALUE, h, CRORE, val(r, 3 * b + k));
                o.put(&format!("Agricultural and rural credit, {n}"), YEARLY, h, "%", sub(r, 3 * b + k));
            }
            o.put("Agricultural and rural credit, overdue to outstanding", VALUE, h, "%", pct);
        }
    }
    o.done()
}

// ---- 11

const SIZES: [&str; 4] = ["large-scale", "medium-scale", "small-scale and cottage", "total"];

fn term_loans(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    let (top, rest) = split(rows, "Overdue", false)?;
    let mut o = out(table, issue);
    for (rows, names) in [(top, ["disbursement", "recovery"]), (rest, ["overdue", "outstanding"])] {
        let m = place(rows, &zone(30.0, 145.0, 560.0, 8))?;
        m.check(&["LSI", "MSI", "SSCI", "Total", "LSI", "MSI", "SSCI", "Total"])?;
        for r in &m.rows {
            // The quarters stand under the year they belong to.
            let years = m.years(r, 1).ok();
            let h = row_period(r, years.as_ref().and_then(|y| y.first()))?;
            for (b, n) in names.iter().enumerate() {
                adds_up(&[num(r, 4 * b), num(r, 4 * b + 1), num(r, 4 * b + 2)], num(r, 4 * b + 3), &r.label)?;
                for (k, s) in SIZES.iter().enumerate() {
                    o.put(&format!("Industrial term loans, {n}, {s}"), VALUE, h, CRORE, val(r, 4 * b + k));
                    o.put(&format!("Industrial term loans, {n}, {s}"), YEARLY, h, "%", sub(r, 4 * b + k));
                }
            }
        }
    }
    o.done()
}

fn cmsme(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    let m = place(rows, &Zone { lead_from: 30.0, label_from: 115.0, ..zone(30.0, 205.0, 560.0, 6) })?;
    m.check(&["State", "Private", "Foreign", "Specialised", "Financial", "Total"])?;
    let banks = ["state-owned banks", "private banks", "foreign banks", "specialised banks", "financial companies", "total"];
    let mut o = out(table, issue);
    let mut last: Option<Heading> = None;
    for r in &m.rows {
        let whole = plain(&format!("{} {}", r.lead, r.label));
        // The last three rows are about the newest period, and are named across both columns of names.
        let tail = if whole.contains("changesofdisbursement") {
            Some(("CMSME loans, disbursement", YEARLY))
        } else if whole.contains("changesofoutstanding") {
            Some(("CMSME loans, outstanding", YEARLY))
        } else if whole.contains("outstandingcmsmeloansasoftotal") {
            Some(("CMSME loans, outstanding", "% of total loans"))
        } else {
            None
        };
        if let Some((n, measure)) = tail {
            let h = last.context("its last rows have no period above them")?;
            for (k, b) in banks.iter().enumerate() {
                o.put(&format!("{n}, {b}"), measure, h, "%", val(r, k));
            }
            continue;
        }
        let h = named_period(&r.lead, None).with_context(|| format!("\"{}\" is not a period this can read", r.lead))?;
        last = Some(h);
        let n = match plain(&r.label).as_str() {
            "disbursement" => "CMSME loans, disbursement",
            "recovery" => "CMSME loans, recovery",
            "outstandingcmsmeloans" => "CMSME loans, outstanding",
            "totaloutstandingloans" => "All loans, outstanding",
            _ => bail!("the line \"{}\" is new or has moved", r.label),
        };
        adds_up(&[num(r, 0), num(r, 1), num(r, 2), num(r, 3), num(r, 4)], num(r, 5), &format!("{} {}", r.lead, r.label))?;
        for (k, b) in banks.iter().enumerate() {
            o.put(&format!("{n}, {b}"), VALUE, h, CRORE, val(r, k));
        }
    }
    o.done()
}

// ---- 12.2, 13.2: names, two periods and the change between them

fn two_periods(table: &str, rows: &[Row], issue: NaiveDate, z: &Zone, prefix: &str, lines: &'static [Line]) -> Result<Reading> {
    let m = place(rows, z)?;
    m.check(&["July", "July", "amount", "percent"])?;
    let h = [m.period(0)?, m.period(1)?];
    // The earlier period stands first since August 2026, and second before that.
    let (old, new) = if h[0].period.end <= h[1].period.end { (0, 1) } else { (1, 0) };
    let mut o = out(table, issue);
    let all = named(&m, lines)?;
    for (l, r) in &all {
        let name = format!("{prefix}, {}", l.name);
        if let (Some(a), Some(b), Some(p)) = (val(r, old), val(r, new), val(r, 3)) {
            if !change_fits(a, b, p) {
                o.left(format!("the printed change of \"{}\" does not fit its figures, so the line was left out", l.name));
                continue;
            }
        }
        o.put(&name, VALUE, h[0], l.unit, val(r, 0));
        o.put(&name, VALUE, h[1], l.unit, val(r, 1));
        o.put(&name, YEARLY, h[new], "%", val(r, 3));
    }
    for k in 0..2 {
        // The names of one letter's width to the right ("rice" under "food grains") are parts of the line above.
        let parts: Vec<f64> = all.iter().filter(|(l, _)| !l.yearly && l.name != "total").map(|(_, r)| num(r, k)).collect();
        let sum = all.iter().find(|(l, _)| l.name == "total").map_or(0.0, |(_, r)| num(r, k));
        adds_up(&parts, sum, "a column")?;
    }
    o.done()
}

/// A line that is part of the one above it, so not added to the sum.
const fn part(label: &'static str, name: &'static str, unit: &'static str) -> Line {
    Line { yearly: true, ..line(label, name, unit) }
}

fn exports_by_category(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    const L: &[Line] = &[
        line("Woven Garments", "woven garments", MUSD),
        line("Knitwear", "knitwear", MUSD),
        line("Home Textiles", "home textiles", MUSD),
        line("Agricultural Products", "agricultural products", MUSD),
        line("Jute and Jute Goods", "jute and jute goods", MUSD),
        line("Leather and Leather", "leather and leather products", MUSD),
        line("Frozen and Live Fish", "frozen and live fish", MUSD),
        line("Chemical Products", "chemical products", MUSD),
        line("Plastic Products", "plastic products", MUSD),
        line("Engineering Products", "engineering products", MUSD),
        line("Others", "others", MUSD),
        line("TOTAL", "total", MUSD),
    ];
    two_periods(table, rows, issue, &zone(30.0, 222.0, 560.0, 4), "Exports", L)
}

fn imports_by_category(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    const L: &[Line] = &[
        line("Food Grains", "food grains", MUSD),
        part("Rice", "food grains: rice", MUSD),
        part("Wheat", "food grains: wheat", MUSD),
        line("Consumer Goods", "consumer goods", MUSD),
        part("Edible Oil", "consumer goods: edible oil", MUSD),
        part("Sugar", "consumer goods: sugar", MUSD),
        part("Others", "consumer goods: others", MUSD),
        line("Intermediate Goods", "intermediate goods", MUSD),
        part("Crude Petroleum", "intermediate goods: crude petroleum", MUSD),
        part("Raw Cotton", "intermediate goods: raw cotton", MUSD),
        part("Textile and Articles", "intermediate goods: textile and articles", MUSD),
        part("Others", "intermediate goods: others", MUSD),
        line("Capital Goods", "capital goods", MUSD),
        part("Capital Machin", "capital goods: capital machinery", MUSD),
        part("Other Capital Goods", "capital goods: others", MUSD),
        line("Others", "others", MUSD),
        line("TOTAL", "total", MUSD),
    ];
    two_periods(table, rows, issue, &zone(30.0, 205.0, 560.0, 4), "Imports, customs-based", L)
}

// ---- 13.3 and the appendix: opening and settlement in two periods, and both changes

fn lcs(table: &str, rows: &[Row], issue: NaiveDate, z: &Zone, lines: &'static [Line]) -> Result<Reading> {
    let m = place(rows, z)?;
    m.check(&["Opening", "Settlement", "Opening", "Settlement", "Opening", "Settlement"])?;
    let h = match (m.period(0), m.period(2)) {
        (Ok(a), Ok(b)) => [a, b],
        // All the headings of a line may be one piece of text.
        (Err(e), _) | (_, Err(e)) => {
            let found: Vec<Heading> = m.over(0).iter().flat_map(|c| periods_in(&c.text)).collect();
            let [a, b] = found.as_slice() else { return Err(e) };
            [*a, *b]
        }
    };
    // The earlier period stands first since August 2026, and second before that.
    let (old, new) = if h[0].period.end <= h[1].period.end { (0, 1) } else { (1, 0) };
    let mut o = out(table, issue);
    for (l, r) in &named(&m, lines)? {
        for (k, side) in ["opening", "settlement"].iter().enumerate() {
            let name = format!("Import L/Cs, {side}, {}", l.name);
            if let (Some(a), Some(b), Some(p)) = (val(r, k + 2 * old), val(r, k + 2 * new), val(r, k + 4)) {
                if !change_fits(a, b, p) {
                    o.left(format!("the printed change of \"{}\", {side}, does not fit its figures, so it was left out", l.name));
                    continue;
                }
            }
            o.put(&name, VALUE, h[0], MUSD, val(r, k));
            o.put(&name, VALUE, h[1], MUSD, val(r, k + 2));
            o.put(&name, YEARLY, h[new], "%", val(r, k + 4));
        }
    }
    o.done()
}

/// Every period in a piece of text, in order.
fn periods_in(text: &str) -> Vec<Heading> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut v = Vec::new();
    let mut i = 0;
    while i < words.len() {
        match (1..=5.min(words.len() - i)).rev().find_map(|n| heading(&clean(&words[i..i + n].join(" "))).map(|h| (n, h))) {
            Some((n, h)) => {
                v.push(h);
                i += n;
            }
            None => i += 1,
        }
    }
    v
}

fn lc_groups(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    const L: &[Line] = &[
        line("A. Consumer Goods", "consumer goods", MUSD),
        line("B. Intermediate Goods", "intermediate goods", MUSD),
        line("C. Industrial Raw", "industrial raw materials", MUSD),
        line("D. Capital Machinery", "capital machinery", MUSD),
        line("E. Machinery for Misc", "machinery for miscellaneous industries", MUSD),
        line("F. Petroleum", "petroleum and petroleum products", MUSD),
        line("G. Others", "others", MUSD),
        line("Total", "total", MUSD),
        line("of which back to back", "of which back to back", MUSD),
    ];
    lcs(table, rows, issue, &zone(30.0, 185.0, 560.0, 6), L)
}

fn lc_items_1(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    const L: &[Line] = &[
        line("A. Consumer Goods", "consumer goods", MUSD),
        line("Rice and Wheat", "consumer goods: rice and wheat", MUSD),
        line("Sugar and Salt", "consumer goods: sugar and salt", MUSD),
        line("Milk Food", "consumer goods: milk food", MUSD),
        line("Edible Oil (Refined)", "consumer goods: edible oil, refined", MUSD),
        line("All Kinds of Fruits", "consumer goods: fruits", MUSD),
        line("Pulses", "consumer goods: pulses", MUSD),
        line("Onion", "consumer goods: onion", MUSD),
        line("Spices", "consumer goods: spices", MUSD),
        line("Second Hand Cloth", "consumer goods: second-hand clothing", MUSD),
        line("Drugs and Medicines", "consumer goods: medicines, finished", MUSD),
        line("Others", "consumer goods: others", MUSD),
        line("B. Intermediate Goods", "intermediate goods", MUSD),
        line("Coal", "intermediate goods: coal", MUSD),
        line("Cement", "intermediate goods: cement", MUSD),
        line("Clinker", "intermediate goods: clinker and limestone", MUSD),
        line("B. P. Sheet", "intermediate goods: B.P. sheet", MUSD),
        line("Tin Plate", "intermediate goods: tin plate", MUSD),
        line("Scrap Vessels", "intermediate goods: scrap vessels", MUSD),
        line("Iron and Steel Scrap", "intermediate goods: iron and steel scrap", MUSD),
        line("Non-ferrous Metal", "intermediate goods: non-ferrous metal", MUSD),
        line("Paper and Paper Board", "intermediate goods: paper and paper board", MUSD),
        line("Others", "intermediate goods: others", MUSD),
        line("C. Industrial Raw", "industrial raw materials", MUSD),
        line("Edible Oil (Crude)", "industrial raw materials: edible oil, crude", MUSD),
        line("Seeds", "industrial raw materials: seeds", MUSD),
        line("Textile Fabrics", "industrial raw materials: textile fabrics", MUSD),
        line("Pharmaceutical Raw", "industrial raw materials: pharmaceutical", MUSD),
        line("Raw Cotton", "industrial raw materials: raw cotton", MUSD),
        line("Cotton Yarn", "industrial raw materials: cotton yarn", MUSD),
        line("Copra", "industrial raw materials: copra", MUSD),
        line("Synthetic Fib", "industrial raw materials: synthetic fibre and yarn", MUSD),
        line("Chemicals", "industrial raw materials: chemicals", MUSD),
        line("Others", "industrial raw materials: others", MUSD),
    ];
    lcs(table, rows, issue, &zone(30.0, 198.0, 560.0, 6), L)
}

fn lc_items_2(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    const L: &[Line] = &[
        line("D. Capital Machinery", "capital machinery", MUSD),
        line("Textile Machinery", "capital machinery: textile", MUSD),
        line("Leather", "capital machinery: leather and tannery", MUSD),
        line("Jute Industry", "capital machinery: jute", MUSD),
        line("Garment Industry", "capital machinery: garment", MUSD),
        line("Pharmaceutical Industry", "capital machinery: pharmaceutical", MUSD),
        line("Packing Industry", "capital machinery: packing", MUSD),
        line("Other Industry", "capital machinery: other industries", MUSD),
        line("E. Machinery for Misc", "machinery for miscellaneous industries", MUSD),
        line("Other Machineries", "miscellaneous industries: other machinery", MUSD),
        line("Marine Diesel", "miscellaneous industries: marine diesel engines", MUSD),
        line("Computer", "miscellaneous industries: computers and accessories", MUSD),
        line("Motor Vehicle & Motorcycle", "miscellaneous industries: vehicle and motorcycle parts", MUSD),
        line("Bicycle Parts", "miscellaneous industries: bicycle parts", MUSD),
        line("Other Iron and Steel", "miscellaneous industries: other iron and steel products", MUSD),
        line("Motor Vehicles", "miscellaneous industries: motor vehicles", MUSD),
        line("Other Electronics", "miscellaneous industries: other electronic components", MUSD),
        line("Tractors", "miscellaneous industries: tractors and power tillers", MUSD),
        line("Others", "miscellaneous industries: others", MUSD),
        line("F. Petroleum", "petroleum and petroleum products", MUSD),
        line("Crude", "petroleum: crude", MUSD),
        line("Refined", "petroleum: refined", MUSD),
        line("Others", "petroleum: others", MUSD),
        line("G. Others", "others", MUSD),
        line("Commercial Sector", "others: commercial sector", MUSD),
        line("Industrial Sector", "others: industrial sector", MUSD),
        super::tables::optional("Rooppur", "others: Rooppur nuclear power plant", MUSD),
        line("Total", "total", MUSD),
        line("of which back to back", "of which back to back", MUSD),
    ];
    lcs(table, rows, issue, &zone(20.0, 205.0, 560.0, 6), L)
}

fn lc_projected(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    let m = place(rows, &zone(30.0, 160.0, 560.0, 2))?;
    m.check(&["Opening", "Liabilities"])?;
    let mut o = out(table, issue);
    let mut months: Vec<[f64; 2]> = Vec::new();
    for r in &m.rows {
        let h = row_period(r, None)?;
        // The last row, "Nov 26 - Jan 27", is the three months above it.
        if let (true, [a, b, c]) = (h.period.span == Span::Months, months.as_slice()) {
            for k in 0..2 {
                adds_up(&[a[k], b[k], c[k]], num(r, k), &r.label)?;
            }
        }
        months.push([num(r, 0), num(r, 1)]);
        o.put("Import L/Cs, opening, projected", VALUE, h, MUSD, val(r, 0));
        o.put("Back-to-back L/Cs, probable liabilities", VALUE, h, MUSD, val(r, 1));
    }
    o.done()
}

// ---- 14.2

fn remit_countries(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    let mut o = out(table, issue);
    for z in [zone(90.0, 170.0, 318.0, 2), zone(319.0, 400.0, 550.0, 2)] {
        let m = place(rows, &z)?;
        m.check(&["Million USD", "Share"])?;
        let all: Vec<&Cell> = rows.iter().flat_map(|r| &r.cells).collect();
        let h = all
            .iter()
            .filter(|c| c.mid() > z.label_from && c.mid() < z.values_to)
            .find_map(|c| heading(&clean(&c.text)))
            .context("the months over its columns were not found")?;
        let (last, parts) = m.rows.split_last().context("it has no rows")?;
        if plain(&last.label) != "total" {
            bail!("its total is not where it was");
        }
        adds_up(&parts.iter().map(|r| num(r, 0)).collect::<Vec<_>>(), num(last, 0), "the countries")?;
        for r in &m.rows {
            if r.label.is_empty() {
                bail!("a country has no name");
            }
            let who = match plain(&r.label).as_str() {
                "total" => "total".to_string(),
                "others" => "other countries".to_string(),
                "ksa" => "Saudi Arabia".into(),
                "uk" => "United Kingdom".into(),
                "uae" => "United Arab Emirates".into(),
                "usa" => "United States".into(),
                _ => r.label.trim().to_string(),
            };
            o.put(&format!("Workers' remittances, {who}"), VALUE, h, MUSD, val(r, 0));
            o.put(&format!("Workers' remittances, {who}"), SHARE, h, "%", val(r, 1));
        }
    }
    o.done()
}

// ---- 15.2

fn banks_fx(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    // The years over the months stand a little above the word "Month".
    let month = rows.iter().flat_map(|r| &r.cells).find(|c| plain(&c.text) == "month").context("\"Month\" was not found in it")?.y;
    let part = |above: bool| -> Vec<Row> {
        let keep = |r: &Row| Row { y: r.y, cells: r.cells.iter().filter(|c| (c.y > month + 11.0) == above).cloned().collect() };
        rows.iter().map(keep).filter(|r| !r.cells.is_empty()).collect()
    };
    let (top, rest) = (&part(true), &part(false));
    const NAME: &str = "Commercial banks' gross foreign exchange balance";
    let mut o = out(table, issue);
    let m = place(top, &zone(130.0, 142.0, 350.0, 3))?;
    for r in &m.rows {
        for (k, y) in m.years(r, 3)?.iter().enumerate() {
            o.put(NAME, VALUE, *y, MUSD, val(r, k));
            o.put(NAME, YEARLY, *y, "%", sub(r, k));
        }
    }
    let m = place(rest, &zone(134.0, 212.0, 350.0, 2))?;
    for r in &m.rows {
        for (k, y) in m.years(r, 2)?.iter().enumerate() {
            o.put(NAME, VALUE, row_period(r, Some(y))?, MUSD, val(r, k));
        }
    }
    o.done()
}

// ---- 18

fn foreign_aid(table: &str, rows: &[Row], issue: NaiveDate) -> Result<Reading> {
    let m = place(rows, &zone(30.0, 100.0, 560.0, 10))?;
    m.check(&["Food", "Project", "Total", "Repayment", "Net", "Food", "Project", "Total", "Repayment", "Net"])?;
    let names = ["food aid", "project aid", "total aid", "repayment of principal", "net foreign aid"];
    let mut o = out(table, issue);
    for r in &m.rows {
        for (b, y) in m.years(r, 2)?.iter().enumerate() {
            let h = row_period(r, Some(y))?;
            adds_up(&[num(r, 5 * b), num(r, 5 * b + 1)], num(r, 5 * b + 2), &r.label)?;
            adds_up(&[num(r, 5 * b + 2), -num(r, 5 * b + 3)], num(r, 5 * b + 4), &r.label)?;
            for (k, n) in names.iter().enumerate() {
                o.put(&format!("Foreign aid, {n}"), VALUE, h, MUSD, val(r, 5 * b + k));
                o.put(&format!("Foreign aid, {n}"), YEARLY, h, "%", sub(r, 5 * b + k));
            }
        }
    }
    o.done()
}
