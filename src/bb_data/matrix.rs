//! A printed grid whose rows and columns do not follow one line each: names that run over two lines beside their figures, a
//! fiscal year over a block of columns, percentages in brackets under their row. It only places what is printed; what a row or a
//! column means is the reader's own list.

use anyhow::{bail, Result};

use super::grid::{number, plain, Cell, Num, Row};
use super::period::{heading, Heading, Span, Status};
use super::tables::{in_year, is_status, is_year, year_of};

/// Where the parts of a grid stand, in points from the left.
#[derive(Debug, Clone, Copy)]
pub struct Zone {
    /// The name of a block of rows ("Jan-Mar, FY26"), before the names of its rows. The same as `label_from`: there is none.
    pub lead_from: f64,
    pub label_from: f64,
    pub values_from: f64,
    pub values_to: f64,
    pub cols: usize,
    /// Figures this close in height are on one row.
    pub tol: f64,
    /// How far above or below its figures a name may stand.
    pub reach: f64,
}

pub const fn zone(label_from: f64, values_from: f64, values_to: f64, cols: usize) -> Zone {
    Zone { lead_from: label_from, label_from, values_from, values_to, cols, tol: 5.0, reach: 10.5 }
}

/// A figure as read and as printed.
#[derive(Debug, Clone, PartialEq)]
pub struct Printed {
    pub value: f64,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct GridRow {
    pub y: f64,
    /// The name of its block, carried down from the row that has it.
    pub lead: String,
    pub label: String,
    pub vals: Vec<Option<Printed>>,
    /// What is printed in brackets under each figure.
    pub under: Vec<Option<Printed>>,
    /// The headings that hold for this row.
    pub heads: Vec<Cell>,
}

#[derive(Debug, Clone)]
pub struct Matrix {
    pub mids: Vec<f64>,
    pub rows: Vec<GridRow>,
}

impl Matrix {
    /// The headings over the first row.
    pub fn heads(&self) -> &[Cell] {
        self.rows.first().map_or(&[], |r| &r.heads)
    }

    /// The words over a column, top first.
    pub fn over(&self, k: usize) -> Vec<&Cell> {
        over(self.heads(), self.mids[k])
    }

    /// The columns must still be the known ones: each has all its words (`|` between them) over it.
    pub fn check(&self, words: &[&str]) -> Result<()> {
        for (k, want) in words.iter().enumerate() {
            let text: String = self.over(k).iter().map(|c| plain(&c.text)).collect();
            if let Some(w) = want.split('|').find(|w| !text.contains(&plain(w))) {
                bail!("the column \"{w}\" is not where it was (\"{}\" stands there)", self.over(k).iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" "));
            }
        }
        Ok(())
    }

    /// The period over a column, on one line or two ("July-October," over "FY26").
    pub fn period(&self, k: usize) -> Result<Heading> {
        let pieces = self.over(k);
        for n in (1..=pieces.len().min(3)).rev() {
            for w in pieces.windows(n) {
                let text = w.iter().map(|c| clean(&c.text)).collect::<Vec<_>>().join(" ");
                if let Some(mut h) = heading(&text) {
                    if let Some(s) = w.iter().find_map(|c| mark_after(self.heads(), c)) {
                        h.status = s;
                    }
                    return Ok(h);
                }
            }
        }
        bail!("the heading \"{}\" is not a date this can read", pieces.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" "))
    }

    /// The fiscal years over `n` blocks of columns of one size, for one row.
    pub fn years(&self, row: &GridRow, n: usize) -> Result<Vec<Heading>> {
        let mut found: Vec<(&Cell, Heading)> = row
            .heads
            .iter()
            .filter_map(|c| heading(&clean(&c.text)).filter(|h| h.period.span == Span::FiscalYear && h.over.is_none()).map(|h| (c, h)))
            .collect();
        found.sort_by(|a, b| a.0.x0.total_cmp(&b.0.x0));
        let size = self.mids.len() / n.max(1);
        let fits = found.len() == n && found.iter().enumerate().all(|(i, (c, _))| {
            let (a, b) = (self.mids[i * size], self.mids[i * size + size - 1]);
            c.mid() >= a - 30.0 && c.mid() <= b + 30.0
        });
        if !fits {
            bail!("the years over its columns are not where they were");
        }
        Ok(found
            .into_iter()
            .map(|(c, mut h)| {
                if let Some(s) = mark_after(&row.heads, c) {
                    h.status = s;
                }
                h
            })
            .collect())
    }
}

fn over(heads: &[Cell], mid: f64) -> Vec<&Cell> {
    heads.iter().filter(|h| !is_status(&h.text) && mid >= h.x0 - 14.0 && mid <= h.x1 + 14.0).collect()
}

/// A small raised P or R right after a heading.
fn mark_after(heads: &[Cell], c: &Cell) -> Option<Status> {
    let m = heads.iter().find(|m| is_status(&m.text) && m.x0 >= c.x1 - 2.0 && m.x0 <= c.x1 + 8.0 && (m.y - c.y).abs() <= 9.0)?;
    Some(if m.text.trim().to_uppercase().starts_with('P') { Status::Provisional } else { Status::Revised })
}

/// A heading or a row's name without what is no part of its date: "June-26(R)", "Oct-Dec of FY23".
pub fn clean(text: &str) -> String {
    text.replace(['(', ')', '*', '#'], " ").replace(" of ", " ").trim().to_string()
}

/// The period a row's name gives: a date of its own ("FY25", "Jul-26(P)"), or months of the year over it.
pub fn named_period(label: &str, year: Option<&Heading>) -> Option<Heading> {
    let t = clean(label);
    if let Some(y) = year {
        if let Some(p) = in_year(&t, year_of(&y.period)) {
            return Some(Heading { period: p, over: None, status: y.status });
        }
    }
    heading(&t).filter(|h| h.over.is_none())
}

/// A raised note mark beside a figure ("#", "@", "3/").
fn is_note(text: &str) -> bool {
    let t = text.trim();
    t.chars().count() <= 2 && !is_status(t) && number(t).is_none()
}

/// The row of column numbers under the headings ("1 2 3 4=2-3").
fn is_numbering(row: &[&Cell]) -> bool {
    row.iter().any(|c| c.text.contains('=') && c.text.chars().next().is_some_and(|c| c.is_ascii_digit()))
}

/// Places the cells of a table. `rows` holds only the table, without its title.
pub fn place(rows: &[Row], z: &Zone) -> Result<Matrix> {
    let mut cells: Vec<&Cell> = rows.iter().flat_map(|r| &r.cells).filter(|c| c.x0 >= z.lead_from - 0.5 && c.x0 <= z.values_to).collect();
    cells.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.x0.total_cmp(&b.x0)));
    let right: Vec<&Cell> = cells.iter().copied().filter(|c| c.x0 >= z.values_from).collect();
    // The first row of figures: a year on a heading line above it is a word.
    let figures = |g: &[&Cell]| g.iter().filter(|c| matches!(number(&c.text), Some(Num::Value(_) | Num::Blank))).count();
    let first = group(&right, z.tol).iter().filter(|g| !is_numbering(g)).find(|g| figures(g) == z.cols).map_or(f64::MAX, |g| g[0].y);
    // Figures by height; words between them are headings.
    let mut lines: Vec<(f64, Vec<(&Cell, Num)>)> = Vec::new();
    let mut words: Vec<&Cell> = Vec::new();
    let numbering: Vec<f64> = group(&right, z.tol).into_iter().filter(|g| is_numbering(g)).map(|g| g[0].y).collect();
    for c in right {
        if numbering.iter().any(|y| (y - c.y).abs() <= z.tol) {
            continue;
        }
        match number(&c.text).filter(|_| c.y <= first + 1.0 || !is_year(&c.text)) {
            Some(n) => match lines.last_mut() {
                Some((y, l)) if *y - c.y <= z.tol => l.push((c, n)),
                _ => lines.push((c.y, vec![(c, n)])),
            },
            None if is_note(&c.text) => {}
            None => words.push(c),
        }
    }
    // A wide heading may begin over the names.
    words.extend(cells.iter().filter(|c| c.x0 < z.values_from && c.x1 > z.values_from + 2.0));
    words.sort_by(|a, b| b.y.total_cmp(&a.y).then(a.x0.total_cmp(&b.x0)));
    if !lines.iter().any(|(_, l)| l.len() == z.cols && !l.iter().any(|(_, n)| matches!(n, Num::Bracket(_)))) {
        let most = lines.iter().map(|(_, l)| l.len()).max().unwrap_or(0);
        bail!("it has {most} columns, not the {} this app knows", z.cols);
    }
    // Each column stands where the middle one of its figures is: figures printed to the right edge have their middles elsewhere.
    let mut full: Vec<Vec<f64>> = lines
        .iter()
        .filter(|(_, l)| l.len() == z.cols && !l.iter().any(|(_, n)| matches!(n, Num::Bracket(_))))
        .map(|(_, l)| {
            let mut m: Vec<f64> = l.iter().map(|(c, _)| c.mid()).collect();
            m.sort_by(f64::total_cmp);
            m
        })
        .collect();
    full.truncate(25);
    let mids: Vec<f64> = (0..z.cols)
        .map(|k| {
            let mut m: Vec<f64> = full.iter().map(|r| r[k]).collect();
            m.sort_by(f64::total_cmp);
            m[m.len() / 2]
        })
        .collect();
    // Where columns stand far apart, a figure may be printed further from the middle of its own.
    let far = mids.windows(2).map(|w| 0.4 * (w[1] - w[0])).fold(f64::MAX, f64::min).clamp(16.0, 24.0);
    let mut out: Vec<GridRow> = Vec::new();
    let mut heads: Vec<Cell> = Vec::new();
    let mut w = words.iter().peekable();
    for (y, line) in &lines {
        // New headings take the place of the old ones.
        let mut fresh: Vec<Cell> = Vec::new();
        while let Some(c) = w.next_if(|c| c.y > *y + 1.0) {
            fresh.push((*c).clone());
        }
        if !fresh.is_empty() {
            heads = fresh;
        }
        let brackets = line.iter().any(|(_, n)| matches!(n, Num::Bracket(_)));
        let mut vals: Vec<Option<Printed>> = vec![None; z.cols];
        let mut taken = vec![false; z.cols];
        for (c, n) in line {
            let Some((k, d)) = mids.iter().enumerate().map(|(k, m)| (k, (m - c.mid()).abs())).min_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
            if d > far {
                bail!("the figure {} is not under a known column", c.text);
            }
            if taken[k] {
                bail!("the figures {} and another fall in one column", c.text);
            }
            taken[k] = true;
            match (n, brackets) {
                (Num::Bracket(v), _) | (Num::Value(v), false) => vals[k] = Some(Printed { value: *v, text: c.text.clone() }),
                // A change printed without its brackets cannot be told from a figure.
                (Num::Value(_), true) | (Num::Blank, _) => {}
            }
        }
        if brackets {
            if let Some(r) = out.last_mut() {
                r.under = vals;
            }
        } else {
            out.push(GridRow { y: *y, lead: String::new(), label: String::new(), vals, under: vec![None; z.cols], heads: heads.clone() });
        }
    }
    // Each name goes to the nearest row, its lines in the order they are printed.
    for c in group(&cells.iter().copied().filter(|c| c.x0 < z.values_from && c.text.chars().any(char::is_alphanumeric)).collect::<Vec<_>>(), 5.0).into_iter().flat_map(|mut g| {
        g.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        g
    }) {
        let Some(r) = out.iter_mut().min_by(|a, b| (a.y - c.y).abs().total_cmp(&(b.y - c.y).abs())) else { continue };
        if (r.y - c.y).abs() > z.reach {
            continue;
        }
        let part = if c.x0 < z.label_from { &mut r.lead } else { &mut r.label };
        if !part.is_empty() {
            part.push(' ');
        }
        part.push_str(c.text.trim());
    }
    let mut lead = String::new();
    for r in &mut out {
        if r.lead.is_empty() {
            r.lead.clone_from(&lead);
        } else {
            lead.clone_from(&r.lead);
        }
    }
    Ok(Matrix { mids, rows: out })
}

fn group<'a>(cells: &[&'a Cell], tol: f64) -> Vec<Vec<&'a Cell>> {
    let mut out: Vec<Vec<&Cell>> = Vec::new();
    for c in cells {
        match out.last_mut() {
            Some(g) if g[0].y - c.y <= tol => g.push(c),
            _ => out.push(vec![c]),
        }
    }
    out
}

/// True when a printed yearly change fits the two figures, as far as their rounding tells.
pub fn change_fits(old: &Printed, new: &Printed, pct: &Printed) -> bool {
    let half = |p: &Printed| 0.5 * 10f64.powi(-(p.text.rsplit_once('.').map_or(0, |(_, d)| d.len()) as i32));
    let (o, n) = (old.value, new.value);
    let (eo, en) = (half(old), half(new));
    if o - eo <= 0.0 {
        return true;
    }
    let all = [(n - en) / (o - eo), (n - en) / (o + eo), (n + en) / (o - eo), (n + en) / (o + eo)].map(|r| (r - 1.0) * 100.0);
    let lo = all.iter().copied().fold(f64::MAX, f64::min) - half(pct) * 1.01;
    let hi = all.iter().copied().fold(f64::MIN, f64::max) + half(pct) * 1.01;
    pct.value >= lo && pct.value <= hi
}
