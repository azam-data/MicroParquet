//! The rows behind the pivots on screen, kept so that only the first pivot of a table reads its file.
//!
//! The first pivot writes one Parquet copy of the table (after its steps) in the temp folder. Every later change reads from that
//! copy only the columns it has not used yet, and keeps them in memory in a compact form: a label column as numbers with a list of
//! its different values, a number column as numbers. `fast_group` adds them up. The labels and their order come from the same
//! expressions as before (`pivot_table::key_text_expr`), run on the different values instead of on every row.
//!
//! Only the screen's own jobs use this (`on_screen`); exports, packs and batch runs read the files as they always did.

use crate::fast_group::{joined, parts, QuickMap};
use crate::models::*;
use anyhow::{bail, Context, Result};
use polars::prelude::*;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// Tables whose files are smaller than this are kept whole in memory; no copy is written.
pub const SMALL_FILES: u64 = 32 << 20;
/// The limit in force; the tests lower it to write a copy of a small table.
#[doc(hidden)]
pub static SMALL_FILES_NOW: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(SMALL_FILES);
/// The most memory the kept columns take, over all tables. The pivot being worked out may need more; the rest then goes.
const MEMORY_MAX: usize = 768 << 20;
/// The most tables kept in memory, and copies kept on disk.
const TABLES_MAX: usize = 3;
const COPIES_MAX: usize = 4;
/// The most finished pivots kept (the same pivot is asked for by the table, its notes, its totals and Undo).
const PIVOTS_MAX: usize = 8;
const PIVOTS_BYTES: usize = 128 << 20;
const COPY: &str = "pivotrows_";
/// Raise it when the same settings start to give other rows: copies written before are then not read again.
const COPY_VERSION: u32 = 1;
const KEEP_FOR: Duration = Duration::from_secs(7 * 24 * 3600);

// ------------------------------------------------------------------------------------------------------- the kept columns

/// A column as labels: `labels[codes[row]]` is the text the pivot shows, `None` being a blank.
pub struct Coded {
    pub codes: Arc<Vec<u32>>,
    pub labels: Vec<Option<String>>,
    /// Where a number or a date stands in its order.
    pub orders: Vec<Option<f64>>,
    pub blank: Option<u32>,
}

/// A number column; `known` is `None` when no value is missing.
pub struct Nums {
    pub values: Vec<f64>,
    pub known: Option<Vec<bool>>,
}

impl Nums {
    #[inline(always)]
    pub fn has(&self, row: usize) -> bool {
        match &self.known {
            Some(k) => k[row],
            None => true,
        }
    }
}

/// The rows sorted by their label: those of label `c` are `rows[starts[c]..starts[c + 1]]`.
pub struct RowOrder {
    pub rows: Vec<u32>,
    pub starts: Vec<u32>,
}

/// A column as numbers with its different values, in the type the table has.
struct Raw {
    codes: Arc<Vec<u32>>,
    values: Series,
}

#[derive(Clone)]
enum Held {
    Raw(Arc<Raw>),
    Coded(Arc<Coded>),
    Nums(Arc<Nums>),
    Order(Arc<RowOrder>),
    Keep(Arc<Vec<bool>>),
}

impl Held {
    fn bytes(&self) -> usize {
        match self {
            Held::Raw(r) => r.codes.len() * 4 + r.values.estimated_size(),
            Held::Coded(c) => c.codes.len() * 4 + c.labels.iter().map(|l| 40 + l.as_ref().map_or(0, |t| t.len())).sum::<usize>(),
            Held::Nums(n) => n.values.len() * 8 + n.known.as_ref().map_or(0, |k| k.len()),
            Held::Order(o) => (o.rows.len() + o.starts.len()) * 4,
            Held::Keep(k) => k.len(),
        }
    }
}

struct Slot {
    held: Held,
    bytes: usize,
    used: u64,
}

/// Where a kept table's rows are read from: always the same rows in the same order, whichever columns are asked for.
enum Base {
    /// The copy in the temp folder.
    Copy(PathBuf),
    /// A small table, whole.
    Memory(DataFrame),
    /// Parquet files as they are: reading a column of them is as fast as reading a copy.
    Files(LazyFrame),
}

/// One table (a source and the steps before the pivot).
pub struct KeptTable {
    key: String,
    base: Base,
    rows: usize,
    held: Mutex<HashMap<String, Slot>>,
}

/// What a pivot is built from.
#[derive(Clone)]
pub enum InputRows {
    Lazy(LazyFrame),
    Kept(Arc<KeptTable>),
}

impl From<LazyFrame> for InputRows {
    fn from(lf: LazyFrame) -> Self {
        InputRows::Lazy(lf)
    }
}

impl InputRows {
    /// The rows as a query, whichever way they are kept.
    pub fn lazy(&self) -> Result<LazyFrame> {
        match self {
            InputRows::Lazy(lf) => Ok(lf.clone()),
            InputRows::Kept(t) => t.lazy(),
        }
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn tick() -> u64 {
    static NOW: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NOW.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl KeptTable {
    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn lazy(&self) -> Result<LazyFrame> {
        match &self.base {
            Base::Copy(p) => LazyFrame::scan_parquet(p, ScanArgsParquet::default()).with_context(|| format!("The pivot's copy of the table ({}) could not be read. Press Refresh", p.display())),
            Base::Memory(df) => Ok(df.clone().lazy()),
            Base::Files(lf) => Ok(lf.clone()),
        }
    }

    fn get(&self, key: &str) -> Option<Held> {
        let mut held = lock(&self.held);
        let slot = held.get_mut(key)?;
        slot.used = tick();
        Some(slot.held.clone())
    }

    fn put(&self, key: String, v: Held) {
        let bytes = v.bytes();
        lock(&self.held).insert(key, Slot { held: v, bytes, used: tick() });
    }

    /// Reads columns of the table in one go (the ones this pivot needs and no pivot has used yet). `numbers` are read as numbers.
    pub fn load(&self, labels: &[String], numbers: &[String]) -> Result<()> {
        let mut lf = self.lazy()?;
        let schema = lf.collect_schema().context("Could not read the column types for this pivot")?;
        let missing = |kind: &str, names: &[String]| -> Vec<String> {
            let mut out: Vec<String> = Vec::new();
            for n in names {
                if schema.get(n.as_str()).is_some() && !out.contains(n) && self.get(&format!("{kind}|{n}")).is_none() {
                    out.push(n.clone());
                }
            }
            out
        };
        let (labels, numbers) = (missing("raw", labels), missing("nums", numbers));
        if labels.is_empty() && numbers.is_empty() {
            return Ok(());
        }
        let mut exprs: Vec<Expr> = labels.iter().enumerate().map(|(i, n)| col(n.as_str()).alias(format!("__l{i}"))).collect();
        exprs.extend(numbers.iter().enumerate().map(|(i, n)| col(n.as_str()).cast(DataType::Float64).alias(format!("__n{i}"))));
        let mut df = lf.select(exprs).collect().context("Could not read the columns of this pivot")?;
        if df.height() != self.rows {
            bail!("The table has changed since its first pivot ({} rows then, {} now). Press Refresh to read it again.", self.rows, df.height());
        }
        // each column is let go as soon as its compact form is made
        for (i, n) in numbers.iter().enumerate() {
            let s = df.drop_in_place(&format!("__n{i}"))?;
            self.put(format!("nums|{n}"), Held::Nums(Arc::new(nums_of(&s)?)));
        }
        for (i, n) in labels.iter().enumerate() {
            let s = df.drop_in_place(&format!("__l{i}"))?;
            self.put(format!("raw|{n}"), Held::Raw(Arc::new(raw_of(s.with_name(n.as_str().into()))?)));
        }
        Ok(())
    }

    fn raw(&self, name: &str) -> Result<Arc<Raw>> {
        let key = format!("raw|{name}");
        for _ in 0..2 {
            if let Some(Held::Raw(r)) = self.get(&key) {
                return Ok(r);
            }
            self.load(&[name.to_string()], &[])?;
        }
        bail!("Pivot: column '{}' was not found.", name)
    }

    /// A field the pivot makes (a date part, a field of a linked table) for each different value of the column it comes from.
    /// `None` when it comes from several columns.
    fn made_from(&self, name: &str, spec: &PivotSpec) -> Result<Option<(Arc<Raw>, Series)>> {
        let column = match (spec.date_fields.iter().find(|f| f.name == name), spec.model_fields.iter().find(|f| f.name == name)) {
            (Some(d), _) => Some(d.column.clone()),
            (None, Some(m)) => crate::model::scope().and_then(|c| {
                let link = c.links.iter().find(|l| l.link.data_tab == m.data_tab && l.link.lookup_tab == m.lookup_tab)?;
                (link.link.keys.len() == 1).then(|| link.link.keys[0].data.clone())
            }),
            _ => None,
        };
        let Some(column) = column else { return Ok(None) };
        let raw = self.raw(&column)?;
        let few = DataFrame::new(vec![raw.values.clone()]).context("Could not read the values of a pivot field")?;
        let made = crate::pivot_table::pivot_input(few.lazy(), &only(spec, name))?.select([col(name)]).collect().with_context(|| format!("Pivot: '{name}' could not be worked out"))?;
        let made = made.column(name)?.clone();
        if made.len() != raw.values.len() {
            bail!("Pivot: '{}' gives more than one value for a key. Check the link in the model.", name);
        }
        Ok(Some((raw, made)))
    }

    /// The labels of a field of the pivot: a column of the table, a date part or a field of a linked table.
    pub fn coded(&self, name: &str, spec: &PivotSpec, schema: &Schema) -> Result<Arc<Coded>> {
        let key = format!("coded|{}", field_key(name, spec));
        if let Some(Held::Coded(c)) = self.get(&key) {
            return Ok(c);
        }
        let dt = schema.get(name).cloned().unwrap_or(DataType::String);
        let coded = if !is_made(name, spec) {
            let raw = self.raw(name)?;
            labels_of(&raw.codes, &raw.values, name, &dt)?
        } else if let Some((raw, values)) = self.made_from(name, spec)? {
            labels_of(&raw.codes, &values, name, &dt)?
        } else {
            let raw = raw_of(self.made(name, spec)?)?;
            labels_of(&raw.codes, &raw.values, name, &dt)?
        };
        let coded = Arc::new(coded);
        self.put(key, Held::Coded(coded.clone()));
        Ok(coded)
    }

    /// A field made from several columns, row by row.
    fn made(&self, name: &str, spec: &PivotSpec) -> Result<Series> {
        let df = crate::pivot_table::pivot_input(self.lazy()?, &only(spec, name))?.select([col(name)]).collect().with_context(|| format!("Pivot: '{name}' could not be worked out"))?;
        if df.height() != self.rows {
            bail!("Pivot: '{}' gives more than one value for a key. Check the link in the model.", name);
        }
        Ok(df.column(name)?.clone())
    }

    /// A field of the pivot as numbers.
    pub fn nums(&self, name: &str, spec: &PivotSpec) -> Result<Arc<Nums>> {
        let made = is_made(name, spec);
        let key = if made { format!("nums|{}", field_key(name, spec)) } else { format!("nums|{name}") };
        for _ in 0..2 {
            if let Some(Held::Nums(n)) = self.get(&key) {
                return Ok(n);
            }
            if !made {
                self.load(&[], &[name.to_string()])?;
                continue;
            }
            let nums = match self.made_from(name, spec)? {
                Some((raw, values)) => {
                    let few = nums_of(&values.cast(&DataType::Float64)?)?;
                    let known = few.known.as_ref().map(|k| raw.codes.iter().map(|&c| k[c as usize]).collect());
                    Nums { values: raw.codes.iter().map(|&c| few.values[c as usize]).collect(), known }
                }
                None => nums_of(&self.made(name, spec)?.cast(&DataType::Float64)?)?,
            };
            self.put(key.clone(), Held::Nums(Arc::new(nums)));
        }
        bail!("Pivot: column '{}' was not found.", name)
    }

    /// The rows by the label of a field (for distinct counts).
    pub fn order(&self, name: &str, spec: &PivotSpec, coded: &Coded) -> Arc<RowOrder> {
        let key = format!("order|{}", field_key(name, spec));
        if let Some(Held::Order(o)) = self.get(&key) {
            return o;
        }
        let mut starts = vec![0u32; coded.labels.len() + 1];
        for &c in coded.codes.iter() {
            starts[c as usize + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let mut next = starts.clone();
        let mut rows = vec![0u32; coded.codes.len()];
        for (r, &c) in coded.codes.iter().enumerate() {
            rows[next[c as usize] as usize] = r as u32;
            next[c as usize] += 1;
        }
        let o = Arc::new(RowOrder { rows, starts });
        self.put(key, Held::Order(o.clone()));
        o
    }

    /// The day of each row (`None` = no date), as labels whose order is the day number.
    pub fn days(&self, column: &str) -> Result<Arc<Coded>> {
        let key = format!("days|{column}");
        if let Some(Held::Coded(c)) = self.get(&key) {
            return Ok(c);
        }
        let raw = self.raw(column)?;
        let days = raw.values.cast(&DataType::Date).with_context(|| format!("'{column}' could not be read as dates"))?;
        let coded = Arc::new(labels_of(&raw.codes, &days, column, &DataType::Date)?);
        self.put(key, Held::Coded(coded.clone()));
        Ok(coded)
    }

    /// The dates of a column with their number of rows, in order; only the rows of `keep` when it is given.
    pub fn day_counts(&self, column: &str, keep: Option<&[bool]>) -> Result<Vec<(chrono::NaiveDate, usize)>> {
        let days = self.days(column)?;
        let mut n = vec![0usize; days.labels.len()];
        for (r, &c) in days.codes.iter().enumerate() {
            n[c as usize] += usize::from(keep.is_none_or(|k| k[r]));
        }
        let mut out: Vec<_> = days.orders.iter().zip(n).filter(|(_, n)| *n > 0).filter_map(|(d, n)| Some((crate::dates::date_from_days((*d)? as i32)?, n))).collect();
        out.sort();
        Ok(out)
    }

    /// The different values of a column as a table of their own (a date column's days, to work out its labels once each).
    pub fn values_of(&self, column: &str) -> Result<DataFrame> {
        DataFrame::new(vec![self.raw(column)?.values.clone()]).context("Could not read the values of a column")
    }

    /// The rows the pivot's Filters keep; `None` when nothing is filtered.
    pub fn filtered(&self, spec: &PivotSpec, schema: &Schema) -> Result<Option<Arc<Vec<bool>>>> {
        let mut tests: Vec<(Arc<Coded>, Vec<bool>)> = Vec::new();
        for f in spec.filters.iter().filter(|f| !f.values.is_empty() && schema.get(f.field.as_str()).is_some()) {
            let coded = self.coded(&f.field, spec, schema)?;
            let wanted: std::collections::HashSet<&Option<String>> = f.values.iter().collect();
            let pass = coded.labels.iter().map(|l| wanted.contains(l)).collect();
            tests.push((coded, pass));
        }
        if tests.is_empty() {
            return Ok(None);
        }
        let mut keep = vec![true; self.rows];
        for (coded, pass) in &tests {
            for (k, &c) in keep.iter_mut().zip(coded.codes.iter()) {
                *k &= pass[c as usize];
            }
        }
        Ok(Some(Arc::new(keep)))
    }

    /// The rows that meet the conditions of a named measure, read by the Filter step itself.
    pub fn meeting(&self, conditions: &[FilterCondition], spec: &PivotSpec) -> Result<Arc<Vec<bool>>> {
        let key = format!("keep|{conditions:?}|{:?}|{:?}|{}", spec.date_fields, spec.model_fields, scope_stamp());
        if let Some(Held::Keep(k)) = self.get(&key) {
            return Ok(k);
        }
        const ROW: &str = "__fast_row";
        let lf = crate::pivot_table::pivot_input(self.lazy()?, spec)?.with_row_index(ROW, None);
        let df = crate::engine::filter_by_conditions(lf, conditions)?.select([col(ROW).cast(DataType::UInt32)]).collect()?;
        let mut keep = vec![false; self.rows];
        for r in df.column(ROW)?.u32()?.into_iter().flatten() {
            keep[r as usize] = true;
        }
        let keep = Arc::new(keep);
        self.put(key, Held::Keep(keep.clone()));
        Ok(keep)
    }
}

/// True for a field the pivot makes itself (a date part or a field of a linked table).
fn is_made(name: &str, spec: &PivotSpec) -> bool {
    spec.date_fields.iter().any(|f| f.name == name) || spec.model_fields.iter().any(|f| f.name == name)
}

/// The pivot's settings for one made field: how a linked field is read (as a label or a number) stays as the whole pivot has it.
fn only(spec: &PivotSpec, name: &str) -> PivotSpec {
    let mut s = PivotSpec {
        date_fields: spec.date_fields.iter().filter(|f| f.name == name).cloned().collect(),
        model_fields: spec.model_fields.iter().filter(|f| f.name == name).cloned().collect(),
        ..Default::default()
    };
    if spec.labels_with(name) {
        s.rows = vec![name.to_string()];
    } else {
        s.values = vec![PivotValue { field: name.to_string(), ..Default::default() }];
    }
    s
}

/// What a field's kept labels depend on: a made field also on its settings and on the model.
fn field_key(name: &str, spec: &PivotSpec) -> String {
    if !is_made(name, spec) {
        return name.to_string();
    }
    let linked = spec.model_fields.iter().any(|f| f.name == name);
    let o = only(spec, name);
    format!("{name}|{:?}|{:?}|{}|{}", o.date_fields, o.model_fields, o.rows.len(), if linked { scope_stamp() } else { 0 })
}

fn nums_of(s: &Series) -> Result<Nums> {
    let ca = s.f64()?;
    if ca.null_count() == 0 {
        return Ok(Nums { values: ca.into_no_null_iter().collect(), known: None });
    }
    Ok(Nums { values: ca.into_iter().map(|v| v.unwrap_or(0.0)).collect(), known: Some(ca.into_iter().map(|v| v.is_some()).collect()) })
}

/// Numbers the different values of a column. The rows are read in parts at the same time and the parts' numbers put together.
fn raw_of(s: Series) -> Result<Raw> {
    // a type without a number form (a decimal, a list) is told apart by its text
    let bits = match s.dtype() {
        DataType::String => s.clone(),
        DataType::Float64 => s.clone(),
        DataType::Float32 => s.cast(&DataType::Float64)?,
        DataType::Boolean | DataType::Date | DataType::Datetime(..) | DataType::Time | DataType::Duration(_) => s.to_physical_repr().cast(&DataType::Int64)?,
        t if t.is_integer() && *t != DataType::UInt64 => s.cast(&DataType::Int64)?,
        _ => s.cast(&DataType::String)?,
    };
    let (codes, first) = match bits.dtype() {
        DataType::String => {
            let ca = bits.str()?;
            number_values(ca.len(), |from, len| ca.slice(from as i64, len))
        }
        DataType::Float64 => {
            let ca = bits.f64()?;
            number_values(ca.len(), |from, len| ca.slice(from as i64, len).into_iter().map(|v| v.map(f64::to_bits)).collect::<Vec<_>>())
        }
        _ => {
            let ca = bits.i64()?;
            number_values(ca.len(), |from, len| ca.slice(from as i64, len).into_iter().collect::<Vec<_>>())
        }
    };
    let first = IdxCa::from_vec("row".into(), first);
    let values = s.take(&first).context("Could not read the values of a column")?;
    Ok(Raw { codes: Arc::new(codes), values })
}

/// The values of a part of a column, one by one.
trait Part: Send + Sync {
    type Key: Hash + Eq + Copy + Send;
    fn each(&self, f: impl FnMut(Option<Self::Key>));
}

impl<K: Hash + Eq + Copy + Send + Sync> Part for Vec<Option<K>> {
    type Key = K;
    fn each(&self, mut f: impl FnMut(Option<K>)) {
        self.iter().for_each(|v| f(*v));
    }
}

/// A text by its fingerprint: 128 bits, so two different texts never meet in practice.
impl Part for StringChunked {
    type Key = u128;
    fn each(&self, mut f: impl FnMut(Option<u128>)) {
        self.into_iter().for_each(|v| f(v.map(fingerprint)));
    }
}

/// Texts of up to 15 bytes are their own fingerprint; longer ones are hashed (BLAKE3).
fn fingerprint(t: &str) -> u128 {
    let b = t.as_bytes();
    let mut a = [0u8; 16];
    if b.len() < 16 {
        a[..b.len()].copy_from_slice(b);
        a[15] = b.len() as u8;
    } else {
        a.copy_from_slice(&blake3::hash(b).as_bytes()[..16]);
        a[15] |= 0x80;
    }
    u128::from_le_bytes(a)
}

fn number_values<P: Part>(rows: usize, part: impl Fn(usize, usize) -> P + Sync) -> (Vec<u32>, Vec<IdxSize>) {
    struct Found<K> {
        codes: Vec<u32>,
        keys: Vec<(Option<K>, IdxSize)>,
    }
    let read = |span: std::ops::Range<usize>| -> Found<P::Key> {
        let mut number: QuickMap<Option<P::Key>, u32> = QuickMap::default();
        let mut found = Found { codes: Vec::with_capacity(span.len()), keys: Vec::new() };
        let mut row = span.start;
        let mut last: Option<(Option<P::Key>, u32)> = None;
        part(span.start, span.len()).each(|v| {
            let code = match last {
                Some((l, c)) if l == v => c,
                _ => *number.entry(v).or_insert_with(|| {
                    found.keys.push((v, row as IdxSize));
                    (found.keys.len() - 1) as u32
                }),
            };
            last = Some((v, code));
            found.codes.push(code);
            row += 1;
        });
        found
    };
    let mut found: Vec<Found<P::Key>> = std::thread::scope(|s| {
        let read = &read;
        let jobs: Vec<_> = parts(rows).into_iter().map(|p| s.spawn(move || read(p))).collect();
        jobs.into_iter().map(joined).collect()
    });
    let mut number: QuickMap<Option<P::Key>, u32> = QuickMap::default();
    let mut first: Vec<IdxSize> = Vec::new();
    let renumber: Vec<Vec<u32>> = found
        .iter()
        .map(|f| {
            f.keys
                .iter()
                .map(|(k, row)| {
                    *number.entry(*k).or_insert_with(|| {
                        first.push(*row);
                        (first.len() - 1) as u32
                    })
                })
                .collect()
        })
        .collect();
    drop(number);
    std::thread::scope(|s| {
        for (f, to) in found.iter_mut().zip(&renumber) {
            s.spawn(move || f.codes.iter_mut().for_each(|c| *c = to[*c as usize]));
        }
    });
    let mut codes = Vec::with_capacity(rows);
    for f in found {
        codes.extend_from_slice(&f.codes);
    }
    (codes, first)
}

/// The labels of a column from its different values: two values with the same text (an empty text and a missing one) are one label.
fn labels_of(codes: &Arc<Vec<u32>>, values: &Series, name: &str, dt: &DataType) -> Result<Coded> {
    let few = DataFrame::new(vec![values.clone().with_name(name.into())]).context("Could not read the values of a pivot field")?;
    let order = crate::pivot_table::key_order_expr(name, dt).unwrap_or(lit(NULL).cast(DataType::Float64));
    let df = few.lazy().select([crate::pivot_table::key_text_expr(name, dt).alias("__k"), order.alias("__o")]).collect().with_context(|| format!("Pivot: the labels of '{name}' could not be read"))?;
    let (texts, places) = (df.column("__k")?.str()?.clone(), df.column("__o")?.f64()?.clone());
    let mut number: QuickMap<Option<&str>, u32> = QuickMap::default();
    let (mut labels, mut orders, mut to) = (Vec::new(), Vec::new(), Vec::with_capacity(values.len()));
    for (t, o) in texts.into_iter().zip(&places) {
        to.push(*number.entry(t).or_insert_with(|| {
            labels.push(t.map(str::to_string));
            orders.push(o);
            (labels.len() - 1) as u32
        }));
    }
    let same = to.iter().enumerate().all(|(i, t)| i as u32 == *t);
    let codes = if same { codes.clone() } else { Arc::new(codes.iter().map(|&c| to[c as usize]).collect()) };
    let blank = labels.iter().position(|l| l.is_none()).map(|p| p as u32);
    Ok(Coded { codes, labels, orders, blank })
}

// -------------------------------------------------------------------------------------------------------- which table it is

thread_local! {
    static ON_SCREEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Held by a job of the screen: until it is dropped, the pivots this thread builds use the kept rows.
#[must_use]
pub struct OnScreen(bool);

impl Drop for OnScreen {
    fn drop(&mut self) {
        ON_SCREEN.with(|c| c.set(self.0));
    }
}

pub fn on_screen() -> OnScreen {
    OnScreen(ON_SCREEN.with(|c| c.replace(true)))
}

pub fn is_on_screen() -> bool {
    ON_SCREEN.with(|c| c.get())
}

/// Steps that make each row from that row alone (or drop it): running them again for other columns gives the same rows.
fn row_by_row(s: &TransformStep) -> bool {
    use TransformStep as T;
    matches!(s, T::Skipped { .. } | T::SelectAndReorderColumns { .. } | T::RenameColumn { .. } | T::ConvertToNumber { .. } | T::FilterRows { .. } | T::MathFormula { .. } | T::RoundColumn { .. } | T::ChangeCase { .. } | T::TrimText { .. })
}

/// Steps that read nothing but their table and their own settings: no rule file, no curve, no other table.
fn needs_only_its_table(s: &TransformStep) -> bool {
    use TransformStep as T;
    row_by_row(s)
        || matches!(
            s,
            T::SortRows { .. }
                | T::CleanLineBreaks { .. }
                | T::SplitDate { .. }
                | T::RemoveBlankRows { .. }
                | T::RemoveDuplicateRows { .. }
                | T::KeepRows { .. }
                | T::PromoteHeaders { .. }
                | T::Unpivot { .. }
                | T::FillDown { .. }
                | T::ConvertToDate { .. }
                | T::ChangeType { .. }
                | T::SplitColumn { .. }
                | T::BinColumn { .. }
                | T::IndexColumn { .. }
                | T::DuplicateColumn { .. }
                | T::WindowColumn { .. }
        )
}

fn source_is_plain(source: &TabSource) -> bool {
    match source {
        TabSource::SingleFile { .. } | TabSource::VerticalStack { .. } | TabSource::Calendar { .. } => true,
        TabSource::JoinedTabs { left_source, left_steps, right_source, right_steps, .. } => {
            source_is_plain(left_source) && source_is_plain(right_source) && left_steps.iter().chain(right_steps).all(needs_only_its_table)
        }
        TabSource::SplitTable { base, steps, .. } => source_is_plain(base) && steps.iter().all(needs_only_its_table),
        _ => false,
    }
}

fn stamp_file(p: &Path, h: &mut impl Hasher) {
    p.hash(h);
    if let Ok(m) = std::fs::metadata(p) {
        m.len().hash(h);
        m.modified().ok().hash(h);
    }
}

/// The model, the measures and the files of its tables, as this thread sees them.
pub fn scope_stamp() -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let Some(c) = crate::model::scope() {
        format!("{c:?}").hash(&mut h);
        let tables = c.links.iter().filter_map(|l| l.lookup.as_ref()).chain(c.plans.iter().filter_map(|p| p.table.as_ref())).chain(&c.tables);
        for t in tables {
            for f in t.source.files() {
                stamp_file(&f, &mut h);
            }
        }
    }
    format!("{:?}|{:?}", crate::formula_measures::measures_scope(), crate::formula_measures::table_titles_scope()).hash(&mut h);
    h.finish()
}

/// The rule, curve, beta and parameter files of the data folder.
fn stamp_rules(dir: &Path, depth: u8, h: &mut impl Hasher) {
    const NOT_RULES: [&str; 14] = ["temp_scratch", "temp", "projects", "runs", "packs", "assistant", "python", "themes", "charts", "chart_recipes", "my_designs", "map_packs", "macros", "schemas"];
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        if p.is_dir() {
            if depth > 0 && !NOT_RULES.contains(&name.as_str()) {
                stamp_rules(&p, depth - 1, h);
            }
        } else if name != crate::settings::SETTINGS_FILE && (name.ends_with(".json") || name.ends_with(".csv")) {
            stamp_file(&p, h);
        }
    }
}

/// Names a table: the source with its settings, the steps, the files' sizes and times, and whatever else they read.
fn key_of(source: &TabSource, steps: &[TransformStep]) -> Result<String> {
    let mut h = blake3::Hasher::new();
    h.update(format!("{COPY_VERSION}|{source:?}|{steps:?}|{}", crate::steps_edit::pipeline_hash(source, steps)).as_bytes());
    for f in source.files() {
        let m = std::fs::metadata(&f).with_context(|| format!("The file {} could not be read", f.display()))?;
        h.update(format!("|{}|{}|{:?}", f.display(), m.len(), m.modified().ok()).as_bytes());
    }
    if crate::engine::source_masks_pii(source) {
        // masked columns come out differently under another key
        if let Some(k) = crate::engine::read_pii_key(&crate::engine::pii_key_path())? {
            h.update(crate::engine::pii_key_fingerprint(&k).as_bytes());
        }
    }
    if !source_is_plain(source) || !steps.iter().all(needs_only_its_table) {
        let mut s = std::collections::hash_map::DefaultHasher::new();
        stamp_rules(&crate::paths::data_dir(), 3, &mut s);
        #[cfg(feature = "banking")]
        for d in [crate::curves::curves_dir(), crate::betas::betas_dir()] {
            stamp_rules(&d, 3, &mut s);
        }
        h.update(format!("|{}|{}|{}", scope_stamp(), s.finish(), chrono::Local::now().date_naive()).as_bytes());
    }
    Ok(h.finalize().to_hex().chars().take(32).collect())
}

// ------------------------------------------------------------------------------------------------------- the kept tables

#[derive(Default)]
struct Store {
    /// The last used is last.
    tables: Vec<Arc<KeptTable>>,
    pivots: Vec<(String, Arc<crate::pivot_table::PivotBuild>, usize)>,
    /// Tables whose copy could not be written: they are read the usual way.
    failed: Vec<String>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);
/// One table is prepared at a time: two jobs that need the same table must not both write its copy.
static PREPARING: Mutex<()> = Mutex::new(());

fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    f(lock(&STORE).get_or_insert_with(Store::default))
}

/// Forgets every kept table and pivot. The copies in the temp folder stay until they are old.
pub fn forget_all() {
    *lock(&STORE) = None;
}

fn find(key: &str) -> Option<Arc<KeptTable>> {
    with_store(|s| {
        let at = s.tables.iter().position(|t| t.key == key)?;
        let t = s.tables.remove(at);
        s.tables.push(t.clone());
        Some(t)
    })
}

/// The rows a pivot after `steps` reads: kept when the screen asks, else a plain query.
pub fn rows_for(source: &TabSource, steps: &[TransformStep], temp_dir: &Path) -> Result<InputRows> {
    if is_on_screen() {
        if let Some(t) = kept(source, steps, temp_dir)? {
            return Ok(InputRows::Kept(t));
        }
    }
    Ok(InputRows::Lazy(crate::engine::compile_tab_lazy(source, steps, temp_dir)?))
}

/// The different values of a column of a kept table as a table of their own, to list them for a filter. `None` when the table is not
/// kept, or the field is one of a linked table.
pub fn values_for(source: &TabSource, steps: &[TransformStep], field: &str, linked: bool, temp_dir: &Path) -> Result<Option<LazyFrame>> {
    if linked {
        return Ok(None);
    }
    let InputRows::Kept(t) = rows_for(source, steps, temp_dir)? else { return Ok(None) };
    if t.lazy()?.collect_schema()?.get(field).is_none() {
        return Ok(None);
    }
    Ok(Some(t.values_of(field)?.lazy()))
}

/// The number of rows of a table that is kept already.
pub fn known_rows(source: &TabSource, steps: &[TransformStep]) -> Option<usize> {
    if !is_on_screen() || with_store(|s| s.tables.is_empty()) {
        return None;
    }
    find(&key_of(source, steps).ok()?).map(|t| t.rows)
}

fn kept(source: &TabSource, steps: &[TransformStep], temp_dir: &Path) -> Result<Option<Arc<KeptTable>>> {
    let Ok(key) = key_of(source, steps) else { return Ok(None) };
    if let Some(t) = find(&key) {
        // the copy may have been cleaned away by hand
        if !matches!(&t.base, Base::Copy(p) if !p.is_file()) {
            return Ok(Some(t));
        }
        with_store(|s| s.tables.retain(|t| t.key != key));
    }
    if with_store(|s| s.failed.contains(&key)) {
        return Ok(None);
    }
    let base = match base_of(source, steps, temp_dir, &key)? {
        Some(b) => b,
        None => {
            with_store(|s| s.failed.push(key));
            return Ok(None);
        }
    };
    let mut table = KeptTable { key: key.clone(), base, rows: 0, held: Mutex::default() };
    let n = table.lazy()?.select([len().cast(DataType::UInt64).alias("n")]).collect().context("The rows of the table could not be counted")?;
    table.rows = n.column("n")?.u64()?.get(0).unwrap_or(0) as usize;
    if table.rows >= u32::MAX as usize {
        with_store(|s| s.failed.push(key));
        return Ok(None);
    }
    let table = Arc::new(table);
    with_store(|s| {
        s.tables.retain(|t| t.key != table.key);
        s.tables.push(table.clone());
        if s.tables.len() > TABLES_MAX {
            s.tables.remove(0);
        }
    });
    Ok(Some(table))
}

/// Reads or writes what the columns come from. `None` when the copy could not be written (a full disk): the pivot is then built from
/// the files as before, only slower.
fn base_of(source: &TabSource, steps: &[TransformStep], temp_dir: &Path, key: &str) -> Result<Option<Base>> {
    let copy = temp_dir.join(format!("{COPY}{key}.parquet"));
    if copy.is_file() {
        // the time says when it was last read
        let _ = std::fs::File::options().append(true).open(&copy).and_then(|f| f.set_modified(std::time::SystemTime::now()));
        return Ok(Some(Base::Copy(copy)));
    }
    let lf = crate::engine::compile_tab_lazy(source, steps, temp_dir)?;
    let all_parquet = match source {
        TabSource::SingleFile { is_parquet, .. } => *is_parquet,
        TabSource::VerticalStack { files, .. } => files.iter().all(|f| f.1),
        _ => false,
    };
    if all_parquet && steps.iter().all(row_by_row) {
        return Ok(Some(Base::Files(lf)));
    }
    let size: u64 = source.files().iter().filter_map(|f| std::fs::metadata(f).ok()).map(|m| m.len()).sum();
    if size < SMALL_FILES_NOW.load(std::sync::atomic::Ordering::Relaxed) {
        // a table that cannot be read whole is read the usual way, column by column, and says what is wrong
        return Ok(lf.collect().ok().map(Base::Memory));
    }
    let _one = lock(&PREPARING);
    if copy.is_file() {
        return Ok(Some(Base::Copy(copy)));
    }
    clean_copies(temp_dir, COPIES_MAX - 1);
    let part = copy.with_extension(format!("part{}", std::process::id()));
    let written = crate::engine::export_to_parquet(lf, &part, ParquetDialect::PowerBiSnappy, crate::engine::ExportMode::Auto).and_then(|_| std::fs::rename(&part, &copy).context("The copy could not be named"));
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
        return Ok(None);
    }
    Ok(Some(Base::Copy(copy)))
}

/// At start-up: deletes the copies no pivot has read for a week.
pub fn clean_old_copies(temp_dir: &Path) {
    clean_copies(temp_dir, COPIES_MAX);
}

/// Keeps the `most` copies read last, none older than a week. A copy in use cannot be deleted on Windows; it stays.
fn clean_copies(temp_dir: &Path, most: usize) {
    let Ok(rd) = std::fs::read_dir(temp_dir) else { return };
    let mut copies: Vec<(Duration, PathBuf)> = rd
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(COPY))
        .map(|e| (e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).unwrap_or_default(), e.path()))
        .collect();
    copies.sort();
    for (i, (age, p)) in copies.iter().enumerate() {
        // a part file is a copy being written now, or one a closed app left behind
        let part = p.extension().is_some_and(|e| e != "parquet");
        if *age > KEEP_FOR || (!part && i >= most) || (part && *age > Duration::from_secs(3600)) {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Lets the columns go that were used longest ago, until the rest fits. What this pivot has just used goes last.
fn trim_memory() {
    let tables = with_store(|s| s.tables.clone());
    let mut all: Vec<(u64, usize, usize, String)> = Vec::new();
    for (i, t) in tables.iter().enumerate() {
        all.extend(lock(&t.held).iter().map(|(k, s)| (s.used, s.bytes, i, k.clone())));
    }
    let mut total: usize = all.iter().map(|a| a.1).sum();
    all.sort();
    for (_, bytes, i, k) in all {
        if total <= MEMORY_MAX {
            break;
        }
        lock(&tables[i].held).remove(&k);
        total -= bytes;
    }
}

/// The pivot `spec` of the table, built once: the grid, its notes, its totals and Undo ask for the same one.
pub fn pivot_of(source: &TabSource, steps: &[TransformStep], spec: &PivotSpec, temp_dir: &Path) -> Result<Arc<crate::pivot_table::PivotBuild>> {
    let rows = rows_for(source, steps, temp_dir)?;
    build(&rows, spec)
}

/// Builds a pivot, or gives the one just built from the same rows, settings and model.
pub fn build(rows: &InputRows, spec: &PivotSpec) -> Result<Arc<crate::pivot_table::PivotBuild>> {
    let InputRows::Kept(t) = rows else {
        return Ok(Arc::new(crate::pivot_table::build_pivot(rows.clone(), spec)?));
    };
    // how the numbers are drawn does not change them
    let mut plain = spec.clone();
    plain.display = Default::default();
    let key = format!("{}|{}|{:?}", t.key, scope_stamp(), plain);
    let hit = with_store(|s| {
        let at = s.pivots.iter().position(|p| p.0 == key)?;
        let p = s.pivots.remove(at);
        s.pivots.push(p.clone());
        Some(p.1)
    });
    if let Some(b) = hit {
        return Ok(b);
    }
    let built = crate::pivot_table::build_pivot(rows.clone(), spec);
    trim_memory();
    let built = Arc::new(built?);
    let bytes = built.df.estimated_size() * 2;
    with_store(|s| {
        s.pivots.push((key, built.clone(), bytes));
        while s.pivots.len() > PIVOTS_MAX || (s.pivots.len() > 1 && s.pivots.iter().map(|p| p.2).sum::<usize>() > PIVOTS_BYTES) {
            s.pivots.remove(0);
        }
    });
    Ok(built)
}
