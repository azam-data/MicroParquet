//! Adds up the rows of a pivot from numbered labels (`fast_rows`) instead of texts: each row is put in its cell once, each value is
//! read once, and every total (subtotals, row, column and grand totals) is made of the same running sums. The sums carry their
//! rounding error along (Neumaier), so a total does not depend on the order of the rows or on how many threads read them.

use crate::fast_rows::{Coded, Nums, RowOrder};
use std::collections::HashMap;
use std::sync::Arc;

/// A row that no cell takes: a filter leaves it out, or its date is blank.
const OUT: u32 = u32::MAX;
/// The most possible cells that are counted in a plain table; above it only the cells that exist get a number.
const TABLE_MAX: u64 = 1 << 22;

/// What is worked out for each cell.
pub enum Want {
    Sum(Arc<Nums>),
    Average(Arc<Nums>),
    Min(Arc<Nums>),
    Max(Arc<Nums>),
    /// The rows with a label that is not blank.
    Count(Arc<Coded>),
    Distinct(Arc<Coded>, Arc<RowOrder>),
    /// The sum of value x weight over the rows that have both.
    SumProduct(Arc<Nums>, Arc<Nums>),
    /// The weighted average, and whether its weights mix positive and negative.
    Weighted(Arc<Nums>, Arc<Nums>),
    /// The number of rows.
    Rows,
}

/// One result column: a number for each group.
pub struct Column {
    pub values: Vec<Option<f64>>,
    /// Weighted averages only.
    pub mixed: Vec<bool>,
}

/// The groups of one level: `codes[k][g]` is the label of key `level[k]` in group `g`.
pub struct Level {
    pub codes: Vec<Vec<u32>>,
    pub columns: Vec<Column>,
    pub groups: usize,
}

pub(crate) fn threads() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).clamp(1, 8)
}

/// The row ranges the threads take.
pub(crate) fn parts(rows: usize) -> Vec<std::ops::Range<usize>> {
    let n = if rows < 50_000 { 1 } else { threads() };
    let size = rows.div_ceil(n).max(1);
    (0..n).map(|i| (i * size).min(rows)..((i + 1) * size).min(rows)).collect()
}

/// A thread's result. A thread that stopped on a fault stops the caller too: a part of the rows is never left out quietly.
pub(crate) fn joined<T>(job: std::thread::ScopedJoinHandle<'_, T>) -> T {
    job.join().unwrap_or_else(|e| std::panic::resume_unwind(e))
}

/// A fast hash for numbers and short texts. The keys come from the table, never from a stranger who wants them to clash.
#[derive(Default, Clone, Copy)]
pub(crate) struct QuickHash(u64);

impl std::hash::Hasher for QuickHash {
    fn finish(&self) -> u64 {
        let h = self.0;
        (h ^ (h >> 32)).wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }
    fn write(&mut self, bytes: &[u8]) {
        for c in bytes.chunks(8) {
            let mut b = [0u8; 8];
            b[..c.len()].copy_from_slice(c);
            self.write_u64(u64::from_le_bytes(b));
        }
    }
    fn write_u8(&mut self, v: u8) {
        self.write_u64(v as u64);
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(23) ^ v).wrapping_mul(0xA24B_AED4_963E_E407);
        self.0 ^= self.0 >> 29;
    }
}

pub(crate) type QuickMap<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<QuickHash>>;

/// A sum with the part that rounding lost.
#[derive(Clone, Copy, Default)]
struct Sum {
    total: f64,
    lost: f64,
}

impl Sum {
    #[inline(always)]
    fn add(&mut self, x: f64) {
        let t = self.total + x;
        self.lost += if self.total.abs() >= x.abs() { (self.total - t) + x } else { (x - t) + self.total };
        self.total = t;
    }
    fn join(&mut self, o: Sum) {
        self.add(o.total);
        self.lost += o.lost;
    }
    fn value(self) -> f64 {
        // a total that overflowed or read a value that is not a number has no lost part to give back
        if self.total.is_finite() { self.total + self.lost } else { self.total }
    }
}

/// The running figures of one group for one value.
#[derive(Clone, Copy)]
struct Run {
    sum: Sum,
    weight: Sum,
    /// The rows counted (with a value, with both value and weight, with a label).
    n: u64,
    above: bool,
    below: bool,
    low: f64,
    high: f64,
}

impl Default for Run {
    fn default() -> Self {
        Run { sum: Sum::default(), weight: Sum::default(), n: 0, above: false, below: false, low: f64::NAN, high: f64::NAN }
    }
}

impl Run {
    fn join(&mut self, o: &Run) {
        self.sum.join(o.sum);
        self.weight.join(o.weight);
        self.n += o.n;
        self.above |= o.above;
        self.below |= o.below;
        self.low = self.low.min(o.low);
        self.high = self.high.max(o.high);
    }
}

/// Which cell each row is in.
struct Cells {
    of_row: Vec<u32>,
    /// The label of each key, by cell.
    codes: Vec<Vec<u32>>,
    groups: usize,
}

/// `None` when the keys have more combinations than a number can hold: the caller then groups the usual way.
fn cells_of(rows: usize, keys: &[Arc<Coded>], keep: Option<&[bool]>) -> Option<Cells> {
    let mut steps: Vec<u64> = Vec::new();
    let mut all: u64 = 1;
    for k in keys {
        steps.push(all);
        all = all.checked_mul(k.labels.len().max(1) as u64)?;
    }
    let place = |r: usize| -> u64 { keys.iter().zip(&steps).map(|(k, s)| k.codes[r] as u64 * s).sum() };
    let kept = |r: usize| keep.is_none_or(|k| k[r]);
    let mut of_row = vec![OUT; rows];
    let mut found: Vec<u64> = Vec::new();
    if all <= TABLE_MAX {
        // each thread notes the place of its rows, then the places in use are numbered
        let seen: Vec<Vec<bool>> = std::thread::scope(|s| {
            let mut left: &mut [u32] = &mut of_row;
            let mut jobs = Vec::new();
            for part in parts(rows) {
                let (mine, rest) = std::mem::take(&mut left).split_at_mut(part.len());
                left = rest;
                let (place, kept) = (&place, &kept);
                jobs.push(s.spawn(move || {
                    let mut seen = vec![false; all as usize];
                    for (slot, r) in mine.iter_mut().zip(part) {
                        if kept(r) {
                            let p = place(r);
                            seen[p as usize] = true;
                            *slot = p as u32;
                        }
                    }
                    seen
                }));
            }
            jobs.into_iter().map(joined).collect()
        });
        let mut number = vec![OUT; all as usize];
        for p in 0..all as usize {
            if seen.iter().any(|s| s[p]) {
                number[p] = found.len() as u32;
                found.push(p as u64);
            }
        }
        std::thread::scope(|s| {
            let mut left: &mut [u32] = &mut of_row;
            for part in parts(rows) {
                let (mine, rest) = std::mem::take(&mut left).split_at_mut(part.len());
                left = rest;
                let number = &number;
                s.spawn(move || {
                    for slot in mine.iter_mut().filter(|s| **s != OUT) {
                        *slot = number[*slot as usize];
                    }
                });
            }
        });
    } else {
        let mut number: QuickMap<u64, u32> = QuickMap::default();
        for (r, slot) in of_row.iter_mut().enumerate() {
            if kept(r) {
                let p = place(r);
                *slot = *number.entry(p).or_insert_with(|| {
                    found.push(p);
                    (found.len() - 1) as u32
                });
            }
        }
    }
    let codes = keys.iter().zip(&steps).map(|(k, s)| found.iter().map(|p| (p / s % k.labels.len().max(1) as u64) as u32).collect()).collect();
    Some(Cells { of_row, codes, groups: found.len() })
}

/// The running figures of every cell for one value.
fn run_cells(cells: &Cells, want: &Want) -> Vec<Run> {
    let rows = cells.of_row.len();
    // the figures of the cells `of` over the rows `part`
    let read = |part: std::ops::Range<usize>, of: std::ops::Range<usize>| -> Vec<Run> {
        let mut runs = vec![Run::default(); of.len()];
        let start = of.start as u32;
        let of_row = &cells.of_row[..];
        match want {
            Want::Sum(v) | Want::Average(v) => {
                for r in part {
                    if let Some(run) = runs.get_mut(of_row[r].wrapping_sub(start) as usize).filter(|_| v.has(r)) {
                        run.sum.add(v.values[r]);
                        run.n += 1;
                    }
                }
            }
            Want::Min(v) | Want::Max(v) => {
                for r in part {
                    if let Some(run) = runs.get_mut(of_row[r].wrapping_sub(start) as usize).filter(|_| v.has(r)) {
                        run.low = run.low.min(v.values[r]);
                        run.high = run.high.max(v.values[r]);
                    }
                }
            }
            Want::Count(k) => {
                for r in part {
                    if let Some(run) = runs.get_mut(of_row[r].wrapping_sub(start) as usize).filter(|_| Some(k.codes[r]) != k.blank) {
                        run.n += 1;
                    }
                }
            }
            Want::Rows => {
                for r in part {
                    if let Some(run) = runs.get_mut(of_row[r].wrapping_sub(start) as usize) {
                        run.n += 1;
                    }
                }
            }
            Want::SumProduct(v, w) | Want::Weighted(v, w) => {
                for r in part {
                    if let Some(run) = runs.get_mut(of_row[r].wrapping_sub(start) as usize).filter(|_| v.has(r) && w.has(r)) {
                        let x = w.values[r];
                        run.sum.add(v.values[r] * x);
                        run.weight.add(x);
                        run.above |= x > 0.0;
                        run.below |= x < 0.0;
                    }
                }
            }
            Want::Distinct(..) => {}
        }
        runs
    };
    // many cells: each thread takes its share of the cells, as a copy of all of them for each thread would cost more than it saves
    if cells.groups > rows / 64 {
        let share = cells.groups.div_ceil(parts(rows).len()).max(1);
        return std::thread::scope(|s| {
            let read = &read;
            let jobs: Vec<_> = (0..cells.groups).step_by(share).map(|from| s.spawn(move || read(0..rows, from..(from + share).min(cells.groups)))).collect();
            jobs.into_iter().flat_map(joined).collect()
        });
    }
    let mut all = std::thread::scope(|s| {
        let read = &read;
        let jobs: Vec<_> = parts(rows).into_iter().map(|p| s.spawn(move || read(p, 0..cells.groups))).collect();
        jobs.into_iter().map(joined).collect::<Vec<_>>()
    })
    .into_iter();
    let mut first = all.next().unwrap_or_default();
    for other in all {
        for (a, b) in first.iter_mut().zip(&other) {
            a.join(b);
        }
    }
    first
}

/// The distinct labels of each group: the rows are read label by label, and a group counts a label the first time it meets it.
fn distinct(cells: &Cells, group_of: &[u32], groups: usize, k: &Coded, order: &RowOrder) -> Vec<Option<f64>> {
    let mut last = vec![OUT; groups];
    let mut n = vec![0u32; groups];
    for (code, span) in order.starts.windows(2).enumerate() {
        if Some(code as u32) == k.blank {
            continue;
        }
        for &r in &order.rows[span[0] as usize..span[1] as usize] {
            let c = cells.of_row[r as usize];
            if c != OUT {
                let g = group_of[c as usize] as usize;
                if last[g] != code as u32 {
                    last[g] = code as u32;
                    n[g] += 1;
                }
            }
        }
    }
    n.into_iter().map(|x| Some(x as f64)).collect()
}

/// The group of each cell at a level with only some of the keys, the labels of those groups, and how many there are.
fn roll(cells: &Cells, keys: &[Arc<Coded>], level: &[usize]) -> (Vec<u32>, Vec<Vec<u32>>, usize) {
    if level.is_empty() {
        return (vec![0; cells.groups], Vec::new(), 1);
    }
    let mut place = vec![0u64; cells.groups];
    for &k in level {
        let size = keys[k].labels.len().max(1) as u64;
        // `cells_of` made sure that all the keys together fit in the number
        place.iter_mut().zip(&cells.codes[k]).for_each(|(p, c)| *p = *p * size + *c as u64);
    }
    let mut number: QuickMap<u64, u32> = QuickMap::default();
    let mut first: Vec<usize> = Vec::new();
    let of_cell = place
        .iter()
        .enumerate()
        .map(|(c, p)| {
            *number.entry(*p).or_insert_with(|| {
                first.push(c);
                (first.len() - 1) as u32
            })
        })
        .collect();
    let codes = level.iter().map(|&k| first.iter().map(|&c| cells.codes[k][c]).collect()).collect();
    (of_cell, codes, first.len())
}

/// Groups `rows` rows by `keys` once and gives every level (each a list of keys, by position) its groups and figures. A level with
/// no keys is the whole table: always one group, also when no row is left. `None` when the keys are too many to number.
pub fn group(rows: usize, keys: &[Arc<Coded>], keep: Option<&[bool]>, wants: &[Want], levels: &[Vec<usize>]) -> Option<Vec<Level>> {
    let cells = cells_of(rows, keys, keep)?;
    let runs: Vec<Vec<Run>> = wants.iter().map(|w| run_cells(&cells, w)).collect();
    // each level's group of each cell
    let maps: Vec<(Vec<u32>, Vec<Vec<u32>>, usize)> = std::thread::scope(|s| {
        let (cells, keys) = (&cells, keys);
        let jobs: Vec<_> = levels.iter().map(|level| s.spawn(move || roll(cells, keys, level))).collect();
        jobs.into_iter().map(joined).collect()
    });
    let distincts: HashMap<(usize, usize), Vec<Option<f64>>> = std::thread::scope(|s| {
        let mut jobs = Vec::new();
        for (l, (of_cell, _, groups)) in maps.iter().enumerate() {
            for (w, want) in wants.iter().enumerate() {
                if let Want::Distinct(k, order) = want {
                    let cells = &cells;
                    jobs.push(((l, w), s.spawn(move || distinct(cells, of_cell, *groups, k, order))));
                }
            }
        }
        jobs.into_iter().map(|(at, j)| (at, joined(j))).collect()
    });
    let mut distincts = distincts;
    let mut out = Vec::with_capacity(levels.len());
    for (l, (of_cell, codes, groups)) in maps.into_iter().enumerate() {
        let mut columns = Vec::with_capacity(wants.len());
        for (w, want) in wants.iter().enumerate() {
            if let Want::Distinct(..) = want {
                columns.push(Column { values: distincts.remove(&(l, w))?, mixed: Vec::new() });
                continue;
            }
            let mut sums = vec![Run::default(); groups];
            for (c, run) in runs[w].iter().enumerate() {
                sums[of_cell[c] as usize].join(run);
            }
            columns.push(finish(want, &sums));
        }
        out.push(Level { codes, columns, groups });
    }
    Some(out)
}

fn finish(want: &Want, sums: &[Run]) -> Column {
    let some = |x: f64| (!x.is_nan()).then_some(x);
    let mut mixed = Vec::new();
    let values = match want {
        Want::Sum(_) | Want::SumProduct(..) => sums.iter().map(|s| Some(s.sum.value())).collect(),
        Want::Average(_) => sums.iter().map(|s| (s.n > 0).then(|| s.sum.value() / s.n as f64)).collect(),
        Want::Min(_) => sums.iter().map(|s| some(s.low)).collect(),
        Want::Max(_) => sums.iter().map(|s| some(s.high)).collect(),
        Want::Count(_) | Want::Rows => sums.iter().map(|s| Some(s.n as f64)).collect(),
        Want::Weighted(..) => {
            mixed = sums.iter().map(|s| s.above && s.below).collect();
            sums.iter()
                .map(|s| {
                    let w = s.weight.value();
                    (!(s.above && s.below) && w != 0.0).then(|| s.sum.value() / w)
                })
                .collect()
        }
        Want::Distinct(..) => Vec::new(),
    };
    Column { values, mixed }
}
