//! The numbers of a slide's items, as a slide shows them: made once from the dashboard's own results (`dashboard::compute_item`), and
//! kept in the project when a deck is frozen. A table is shortened here too: the largest rows with the rest added up, or part by part.

use super::{spec, LongTable, SlideItem};
use crate::charts::axis::fit_text;
use crate::charts::data::ChartData;
use crate::charts::extended::ExtendedData;
use crate::dashboard::{cell_scale, heading_with_unit, CellKind, ImageSpec, ItemData, ItemUnit, TableData};
use crate::kpi::{KpiCompare, KpiSpec, KpiUnit, ThresholdColour};
use crate::models::format_with_commas;
use crate::pivot_table::{BLANK_LABEL, GRAND_TOTAL_LABEL};
use polars::prelude::DataType;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The numbers of a deck by key (`SlideItem::id`, `rest_key`, `live_key`). A key that is missing is still being worked out.
pub type Numbers = BTreeMap<String, SlideData>;

pub mod words {
    pub const WORKING: &str = "Working\u{2026}";
    pub const FREEZE_AGAIN: &str = "This table needs another \"Other\" line than the one that was frozen. Switch the deck to Live, then freeze it again.";
    pub const VS_LAST_MONTH: &str = "vs last month";
    pub const VS_LAST_YEAR: &str = "vs same period last year";
    pub const NEW_IN_FROZEN: &str = "This was added after the deck was frozen. Switch the deck to Live, then freeze it again.";
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum SlideData {
    Chart {
        data: Box<ChartData>,
        /// Divisor, decimals and short name of the money unit.
        scale: (f64, usize, String),
    },
    Extended(Box<ExtendedData>),
    Table(Box<TableText>),
    Kpi(KpiText),
    Image(Box<ImageSpec>),
    Problem(String),
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct KpiText {
    pub title: String,
    pub value: String,
    /// "+2.4% vs last month", the period, or why there is no number.
    pub line: String,
    pub dot: Option<ThresholdColour>,
    /// The number could not be worked out.
    pub blank: bool,
}

/// One line of a table, as text and as numbers.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Line {
    pub cells: Vec<String>,
    /// The value cells, unrounded.
    pub nums: Vec<Option<f64>>,
    pub level: usize,
    pub bold: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct TableText {
    pub head: Vec<String>,
    /// The value columns by their name in the pivot, without the unit.
    pub names: Vec<String>,
    pub kinds: Vec<CellKind>,
    /// How many of the columns are labels.
    pub labels: usize,
    pub lines: Vec<Line>,
    /// The Grand total line, when the pivot has one.
    pub total: Option<Line>,
    pub unit: Option<ItemUnit>,
    /// Rows fields, and what `dashboard::TableShape` says of the value columns.
    pub fields: Vec<String>,
    pub rank: Vec<usize>,
    pub adds_up: Vec<bool>,
    pub additive: Vec<bool>,
    pub measure: String,
    pub rate: Option<usize>,
    pub dated: bool,
    pub notes: Vec<String>,
    /// The lines this table adds up, when it is the "Other" of another table.
    pub of: Vec<String>,
}

fn cell_text(kind: CellKind, unit: ItemUnit, v: f64) -> String {
    let (div, dec) = cell_scale(kind, unit);
    format_with_commas(v / div, dec)
}

impl TableText {
    pub fn of_table(t: &TableData, unit: Option<ItemUnit>) -> Result<TableText, String> {
        let u = unit.unwrap_or_default();
        let numbers = |c: &polars::prelude::Series| -> Result<Vec<Option<f64>>, String> {
            let f = c.cast(&DataType::Float64).map_err(|e| format!("The numbers of '{}' could not be read: {e}", c.name()))?;
            let f = f.f64().map_err(|e| format!("The numbers of '{}' could not be read: {e}", c.name()))?;
            Ok(f.into_iter().collect())
        };
        let words = |c: &polars::prelude::Series| -> Result<Vec<String>, String> {
            let s = c.cast(&DataType::String).map_err(|e| format!("The labels of '{}' could not be read: {e}", c.name()))?;
            let s = s.str().map_err(|e| format!("The labels of '{}' could not be read: {e}", c.name()))?;
            Ok(s.into_iter().map(|x| x.unwrap_or_default().to_string()).collect())
        };
        // the labels (level, bold) of each line, then its numbers
        let (labels, heads, values): (Vec<(Vec<String>, usize, bool)>, Vec<String>, Vec<&polars::prelude::Series>) = match &t.nested {
            Some(n) => (
                n.rows.iter().map(|r| (vec![r.label.clone()], r.level, r.is_subtotal() || r.is_grand_total())).collect(),
                vec![n.label_header.clone()],
                n.values.get_columns().iter().collect(),
            ),
            None => {
                let cols = t.df.get_columns();
                let (l, v) = cols.split_at(t.label_columns.min(cols.len()));
                let texts: Vec<Vec<String>> = l.iter().map(words).collect::<Result<_, _>>()?;
                let lines = (0..t.df.height())
                    .map(|i| {
                        let row: Vec<String> = texts.iter().map(|c| c.get(i).cloned().unwrap_or_default()).collect();
                        // a subtotal leaves the last label empty; a blank value is written "(blank)"
                        let bold = row.len() > 1 && row.last().is_some_and(|x| x.is_empty());
                        (row, 0, bold)
                    })
                    .collect();
                (lines, l.iter().map(|c| c.name().to_string()).collect(), v.iter().collect())
            }
        };
        let nums: Vec<Vec<Option<f64>>> = values.iter().map(|c| numbers(c)).collect::<Result<_, _>>()?;
        let kinds: Vec<CellKind> = (0..values.len()).map(|k| t.kind_of(k)).collect();
        let names: Vec<String> = values.iter().map(|c| c.name().to_string()).collect();
        let mut out = TableText {
            head: heads.iter().cloned().chain(names.iter().zip(&kinds).enumerate().map(|(i, (n, k))| heading_with_unit(&t.value_head(i, n), *k, u))).collect(),
            labels: heads.len(),
            names,
            unit,
            fields: t.shape.rows.clone(),
            rank: t.shape.rank.clone(),
            adds_up: t.shape.adds_up.clone(),
            additive: t.shape.additive.clone(),
            measure: t.shape.measure.clone(),
            rate: t.shape.rate,
            dated: t.shape.dated,
            notes: t.notes.clone(),
            ..TableText::default()
        };
        for (i, (row, level, bold)) in labels.into_iter().enumerate() {
            if row.iter().all(|x| x.is_empty()) {
                continue;
            }
            let vals: Vec<Option<f64>> = nums.iter().map(|c| c.get(i).copied().flatten().filter(|x| x.is_finite())).collect();
            let total = row.first().is_some_and(|x| x == GRAND_TOTAL_LABEL) && row.iter().skip(1).all(|x| x.is_empty());
            let cells = row.into_iter().chain(vals.iter().zip(&kinds).map(|(v, k)| v.map(|v| cell_text(*k, u, v)).unwrap_or_default())).collect();
            let line = Line { cells, nums: vals, level, bold: bold || total };
            if total {
                out.total = Some(line);
            } else {
                out.lines.push(line);
            }
        }
        out.kinds = kinds;
        Ok(out)
    }

    /// Why the smaller rows of this table can't be added up as "Other"; `None` when they can.
    pub fn no_other(&self) -> Option<&'static str> {
        if self.fields.len() != 1 || self.labels != 1 {
            Some("A table with groups inside groups can't be shortened. It goes on over the next slides.")
        } else if self.rank.is_empty() {
            Some("This table has no value to order its rows by. It goes on over the next slides.")
        } else {
            None
        }
    }

    /// What the table does when it is too long: the item's choice, or going on when it can't be shortened.
    pub fn long(&self, wish: LongTable) -> LongTable {
        if self.no_other().is_some() { LongTable::Next } else { wish }
    }

    /// How large a line is: its first value over all Columns.
    fn size(&self, l: &Line) -> f64 {
        self.rank.iter().filter_map(|k| l.nums.get(*k).copied().flatten()).sum()
    }

    /// The lines, largest first (a blank or the same size keeps the table's order).
    fn by_size(&self) -> Vec<&Line> {
        let mut v: Vec<&Line> = self.lines.iter().collect();
        v.sort_by(|a, b| self.size(b).total_cmp(&self.size(a)));
        v
    }

    /// The labels of the lines that go into "Other" when only `n` lines fit, "Other" among them.
    pub fn rest_labels(&self, n: usize) -> Vec<String> {
        if self.lines.len() <= n || self.no_other().is_some() {
            return Vec::new();
        }
        self.by_size().iter().skip(n.saturating_sub(1)).map(|l| l.cells.first().cloned().unwrap_or_default()).collect()
    }

    /// The "Other" line: the engine's own total over just those rows (so an average is a true one); a share is the sum of the
    /// shares, because its base is the whole table.
    fn other_line(&self, rest: &TableText, labels: &[String]) -> Line {
        let from = rest.total.as_ref().or(rest.lines.first());
        let inside: Vec<&Line> = self.lines.iter().filter(|l| l.cells.first().is_some_and(|c| labels.contains(c))).collect();
        let nums: Vec<Option<f64>> = self
            .names
            .iter()
            .enumerate()
            .map(|(k, name)| {
                if self.adds_up.get(k).copied().unwrap_or(false) {
                    let v: Vec<f64> = inside.iter().filter_map(|l| l.nums.get(k).copied().flatten()).collect();
                    (!v.is_empty()).then(|| v.iter().sum())
                } else {
                    rest.names.iter().position(|n| n == name).and_then(|j| from.and_then(|l| l.nums.get(j).copied().flatten()))
                }
            })
            .collect();
        Line { cells: std::iter::once(other_name(labels.len())).chain(nums.iter().zip(&self.kinds).map(|(v, k)| v.map(|v| cell_text(*k, self.unit.unwrap_or_default(), v)).unwrap_or_default())).collect(), nums, level: 0, bold: false }
    }
}

fn other_name(n: usize) -> String {
    format!("Other ({n})")
}

/// The pivot whose total is the "Other" line: the same pivot over just those rows of its one Rows field.
pub fn rest_pivot(p: &crate::models::PivotSpec, labels: &[String]) -> Option<crate::models::PivotSpec> {
    let [field] = p.rows.as_slice() else { return None };
    let mut s = p.clone();
    let mut values: Vec<Option<String>> = labels.iter().map(|l| Some(l.clone())).collect();
    // a blank of the table and a blank of a linked table are told apart by the engine, not by their label
    if labels.iter().any(|l| l == BLANK_LABEL) {
        values.push(None);
    }
    s.filters.retain(|f| &f.field != field);
    s.filters.push(crate::models::PivotFilter { field: field.clone(), values });
    s.column_totals = true;
    s.layout = Default::default();
    Some(s)
}

/// An item's result as a slide shows it. `kpi` is a card's settings and the dashboard's usual unit.
pub fn slide_data(data: &ItemData, scale: &(f64, usize, String), unit: Option<ItemUnit>, kpi: Option<(&KpiSpec, KpiUnit)>) -> SlideData {
    match data {
        ItemData::Chart(c) => {
            let mut data = c.clone();
            // worked out for the calculation only and never saved, so a frozen chart reads back the same
            data.spec.closing.clear();
            SlideData::Chart { data, scale: scale.clone() }
        }
        ItemData::Extended(e) => SlideData::Extended(e.clone()),
        ItemData::Table(t) => TableText::of_table(t, unit).map_or_else(SlideData::Problem, |t| SlideData::Table(Box::new(t))),
        ItemData::Kpi(k) => match kpi {
            Some((spec, usual)) => SlideData::Kpi(kpi_text(k, spec, usual)),
            None => SlideData::Problem("This card has no settings.".into()),
        },
        ItemData::Image(i) => SlideData::Image(i.clone()),
        ItemData::Text(t) => SlideData::Problem(t.text.clone()),
        ItemData::Problem(m) => SlideData::Problem(m.clone()),
    }
}

fn kpi_text(k: &crate::kpi::KpiValue, spec: &KpiSpec, usual: KpiUnit) -> KpiText {
    let v = crate::kpi::view(spec, k, usual);
    let against = match spec.compare {
        KpiCompare::PriorPeriod => words::VS_LAST_MONTH,
        KpiCompare::Sply => words::VS_LAST_YEAR,
        KpiCompare::None => "",
    };
    let line = match &v.reason {
        Some(r) => r.clone(),
        None if !v.change_text.is_empty() => format!("{} {}", v.change_text, against).trim_end().to_string(),
        None => k.period.clone(),
    };
    KpiText { title: spec.title.clone(), value: v.value_text, line, dot: v.threshold, blank: k.current.is_none() }
}

// ------------------------------------------------------------------------------------------------ a table on its space

/// The width of a text in PowerPoint, in points: a careful guess, a little wide, because PowerPoint draws in its own font. The
/// screen and the PDF use the same plan, so all three break a table at the same row.
pub fn wide(text: &str, pt: f32, bold: bool) -> f32 {
    crate::pptx::text_w(text, pt, bold) / 12_700.0
}

const SIZES: [f32; 4] = [spec::TABLE_PT, 11.0, 10.0, 9.0];
/// The height of a second and third line of a heading.
const HEAD_LINE_H: f32 = 14.0;
/// The indent of one level.
pub const LEVEL_W: f32 = 12.0;

/// The part of a table that is on one slide.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TablePlan {
    pub pt: f32,
    pub widths: Vec<f32>,
    /// Each heading in lines.
    pub head: Vec<Vec<String>>,
    pub head_h: f32,
    /// How many of the columns are labels.
    pub labels: usize,
    pub lines: Vec<Line>,
    pub total: Option<Line>,
    pub note: String,
    /// The slides the whole table takes.
    pub parts: usize,
    /// The rows that fit between the heading and the total.
    pub fit: usize,
    /// The "Other" line is still being worked out.
    pub pending: bool,
    /// The labels in "Other"; empty when the table is not shortened.
    pub rest: Vec<String>,
}

/// Lays table `t` into `room`: part `part` of it. `rest` is the "Other" of it, when it has been worked out.
pub fn plan(t: &TableText, rest: Option<&TableText>, wish: LongTable, room: egui::Vec2, part: usize) -> TablePlan {
    // the columns in groups: the labels, and as many values as fit
    let long = t.long(wish);
    let mut groups: Vec<(Vec<usize>, crate::table_fit::Fit)> = Vec::new();
    let rows: Vec<&Line> = t.lines.iter().chain(t.total.as_ref()).collect();
    let mut from = t.labels;
    loop {
        let cols: Vec<usize> = (0..t.labels).chain(from..t.head.len()).collect();
        let pick = |c: &[String]| -> Vec<String> { cols.iter().map(|k| c.get(*k).cloned().unwrap_or_default()).collect() };
        let head = pick(&t.head);
        let body: Vec<Vec<String>> = rows.iter().map(|l| pick(&l.cells)).collect();
        let mut fit = crate::table_fit::fit(&head, &body, room.x, &SIZES, 2.0 * spec::CELL_PAD, &wide);
        // at least one value beside the labels, however narrow
        let n = fit.widths.len().max((t.labels + 1).min(cols.len()));
        while fit.widths.len() < n {
            fit.head.push(vec![head[fit.widths.len()].clone()]);
            fit.widths.push(room.x / n as f32);
        }
        let sum: f32 = fit.widths.iter().sum();
        if sum > room.x {
            fit.widths.iter_mut().for_each(|w| *w *= room.x / sum);
        } else {
            let spare = (room.x - sum) / n.max(1) as f32;
            fit.widths.iter_mut().for_each(|w| *w += spare);
        }
        from += n.saturating_sub(t.labels).max(1);
        groups.push((cols.into_iter().take(n).collect(), fit));
        if from >= t.head.len() {
            break;
        }
    }
    let head_h = spec::TABLE_HEAD_H + HEAD_LINE_H * (groups.iter().map(|g| g.1.head_lines()).max().unwrap_or(1) - 1) as f32;
    let total_h = if t.total.is_some() { spec::TABLE_ROW_H } else { 0.0 };
    let fit = (((room.y - head_h - total_h - spec::TABLE_NOTE_H) / spec::TABLE_ROW_H).floor().max(1.0)) as usize;
    let many = t.lines.len() > fit;
    let row_parts = if many && long == LongTable::Next { t.lines.len().div_ceil(fit) } else { 1 };
    let parts = row_parts * groups.len();
    let part = part.min(parts - 1);
    let (g, p) = (part / row_parts, part % row_parts);
    let (cols, f) = &groups[g.min(groups.len() - 1)];
    let mut note = String::new();
    let mut pending = false;
    let mut left_over = Vec::new();
    let lines: Vec<Line> = if !many {
        t.lines.clone()
    } else if long == LongTable::Next {
        let (a, b) = (p * fit, t.lines.len().min((p + 1) * fit));
        note = format!("Rows {} to {} of {}", a + 1, b, t.lines.len());
        t.lines[a..b].to_vec()
    } else {
        left_over = t.rest_labels(fit);
        let mut kept: Vec<Line> = t.by_size().into_iter().take(fit - 1).cloned().collect();
        kept.push(match rest.filter(|r| r.of == left_over) {
            Some(r) => t.other_line(r, &left_over),
            None => {
                pending = true;
                Line { cells: std::iter::once(other_name(left_over.len())).chain(t.names.iter().map(|_| "\u{2026}".to_string())).collect(), ..Line::default() }
            }
        });
        note = format!("Largest {} of {}, the rest added up as Other", fit - 1, t.lines.len());
        kept
    };
    if groups.len() > 1 {
        note = format!("{}{}Columns part {} of {}", note, if note.is_empty() { "" } else { " \u{b7} " }, g + 1, groups.len());
    }
    let cut = |l: Line| -> Line {
        let cells = cols
            .iter()
            .enumerate()
            .map(|(i, k)| {
                let text = l.cells.get(*k).cloned().unwrap_or_default();
                let room = f.widths[i] - 2.0 * spec::CELL_PAD - if i == 0 { l.level as f32 * LEVEL_W } else { 0.0 };
                if i < t.labels { fit_text(&text, room, &|s| wide(s, f.pt, l.bold)) } else { text }
            })
            .collect();
        Line { cells, ..l }
    };
    TablePlan { pt: f.pt, widths: f.widths.clone(), head: f.head.clone(), head_h, labels: t.labels, lines: lines.into_iter().map(cut).collect(), total: t.total.clone().map(cut), note, parts, fit, pending, rest: left_over }
}

/// The room a table has inside its space: under its name, when it shows it.
pub fn table_room(item: &SlideItem, space: egui::Vec2) -> egui::Vec2 {
    egui::vec2(space.x, space.y - if item.head { spec::HEAD_H } else { 0.0 })
}

/// The table of an item on its space, with its "Other" from `numbers`; `None` for an item that is no table, or not worked out yet.
pub fn plan_of(item: &SlideItem, numbers: &Numbers, space: egui::Vec2, part: usize) -> Option<TablePlan> {
    let Some(SlideData::Table(t)) = numbers.get(&item.id) else { return None };
    let rest = match numbers.get(&item.rest_key()) {
        Some(SlideData::Table(r)) => Some(r.as_ref()),
        _ => None,
    };
    Some(plan(t, rest, item.long, table_room(item, space), part))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn line(name: &str, bal: f64, rate: f64, share: f64) -> Line {
        Line { cells: vec![name.into(), format_with_commas(bal, 2), format_with_commas(rate, 2), format_with_commas(share, 2)], nums: vec![Some(bal), Some(rate), Some(share)], level: 0, bold: false }
    }

    /// `n` depositors with balances 1 to n (the largest last), a rate, and their share.
    pub(crate) fn depositors(n: usize) -> TableText {
        let sum = (n * (n + 1) / 2) as f64;
        TableText {
            head: vec!["Depositor".into(), "Balance".into(), "Rate (%)".into(), "Share (%)".into()],
            names: vec!["Balance".into(), "Rate".into(), "Share".into()],
            kinds: vec![CellKind::Plain, CellKind::Share, CellKind::Share],
            labels: 1,
            lines: (1..=n).map(|i| line(&format!("Name {i}"), i as f64, i as f64 / 10.0, i as f64 / sum * 100.0)).collect(),
            total: Some(Line { bold: true, ..line(GRAND_TOTAL_LABEL, sum, 5.5, 100.0) }),
            fields: vec!["Depositor".into()],
            rank: vec![0],
            adds_up: vec![false, false, true],
            additive: vec![true, false, false],
            measure: "Balance".into(),
            rate: Some(1),
            ..Default::default()
        }
    }

    #[test]
    fn a_short_table_is_whole() {
        let p = plan(&depositors(5), None, LongTable::Top, egui::vec2(872.0, 408.0), 0);
        assert_eq!((p.parts, p.lines.len(), p.note.as_str(), p.pending, p.pt), (1, 5, "", false, 12.0));
        // the design's rule: (408 - 24 - 23 - 18) / 23 rows between the heading and the total
        assert_eq!(p.fit, 14);
        assert!((p.widths.iter().sum::<f32>() - 872.0).abs() < 0.01);
    }

    #[test]
    fn a_long_one_keeps_the_largest_and_takes_other_from_the_engine() {
        let t = depositors(20);
        let room = egui::vec2(872.0, 408.0);
        let p = plan(&t, None, LongTable::Top, room, 0);
        assert!(p.pending, "Other is not guessed while the engine has not answered");
        assert_eq!((p.lines.len(), p.rest.len()), (14, 7));
        // the engine's total over the seven smallest: 1 + ... + 7 = 28, and its own weighted rate
        let rest = TableText { of: p.rest.clone(), total: Some(line(GRAND_TOTAL_LABEL, 28.0, 0.5, 100.0)), ..depositors(1) };
        let p = plan(&t, Some(&rest), LongTable::Top, room, 0);
        let other = p.lines.last().unwrap();
        assert_eq!((p.lines[0].cells[0].as_str(), other.cells[0].as_str()), ("Name 20", "Other (7)"));
        assert_eq!((other.nums[0], other.nums[1]), (Some(28.0), Some(0.5)));
        // a share is of the whole table, so it is the sum of the seven shares, not the 100% of the smaller table
        assert!((other.nums[2].unwrap() - 28.0 / 210.0 * 100.0).abs() < 1e-9);
        assert_eq!(p.note, "Largest 13 of 20, the rest added up as Other");
        // an "Other" for other rows is not used
        assert!(plan(&t, Some(&TableText { of: vec!["Name 1".into()], ..rest }), LongTable::Top, room, 0).pending);
    }

    #[test]
    fn it_can_go_on_over_the_next_slides_and_loses_no_row() {
        let t = depositors(30);
        let room = egui::vec2(872.0, 408.0);
        let parts = plan(&t, None, LongTable::Next, room, 0).parts;
        assert_eq!(parts, 3);
        let names: Vec<String> = (0..parts).flat_map(|p| plan(&t, None, LongTable::Next, room, p).lines).map(|l| l.cells[0].clone()).collect();
        assert_eq!(names, t.lines.iter().map(|l| l.cells[0].clone()).collect::<Vec<_>>());
        assert_eq!(plan(&t, None, LongTable::Next, room, 2).note, "Rows 29 to 30 of 30");
        // groups inside groups can't be shortened
        let nested = TableText { fields: vec!["A".into(), "B".into()], ..t };
        assert_eq!(plan(&nested, None, LongTable::Top, room, 0).parts, 3);
    }

    #[test]
    fn a_wide_table_gets_smaller_text_then_goes_on_with_its_next_columns() {
        let mut t = depositors(3);
        let n = 24;
        t.head = std::iter::once("Depositor".to_string()).chain((0..n).map(|i| format!("Month {i}"))).collect();
        t.names = t.head[1..].to_vec();
        t.kinds = vec![CellKind::Plain; n];
        for l in t.lines.iter_mut().chain(t.total.as_mut()) {
            l.cells = std::iter::once(l.cells[0].clone()).chain((0..n).map(|_| "123,456.78".to_string())).collect();
        }
        let room = egui::vec2(872.0, 408.0);
        let p = plan(&t, None, LongTable::Top, room, 0);
        assert_eq!(p.pt, 9.0);
        assert!(p.parts > 1);
        let shown: usize = (0..p.parts).map(|i| plan(&t, None, LongTable::Top, room, i).widths.len() - 1).sum();
        assert_eq!(shown, n, "every column is on one of the slides");
        assert!(p.note.starts_with("Columns part 1 of "));
    }

    #[test]
    fn other_filters_the_one_rows_field_and_keeps_the_rest_of_the_pivot() {
        let p = crate::models::PivotSpec { rows: vec!["Branch".into()], filters: vec![crate::models::PivotFilter { field: "Wing".into(), values: vec![Some("Islami".into())] }], ..Default::default() };
        let r = rest_pivot(&p, &["A".into(), BLANK_LABEL.into()]).unwrap();
        assert_eq!(r.filters.len(), 2);
        assert_eq!(r.filters[1].values, vec![Some("A".into()), Some(BLANK_LABEL.into()), None]);
        assert!(r.column_totals);
        assert!(rest_pivot(&crate::models::PivotSpec { rows: vec!["A".into(), "B".into()], ..Default::default() }, &[]).is_none());
    }
}
