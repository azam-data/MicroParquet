//! "Split into master tables": one wide file read as a slim main table and one master table per ID (branch, GL, customer,
//! product...), so names and addresses are kept once.
//!
//! The split keeps its own copy of how the file is read (the files, their column types and the steps), so it does not need the
//! full table to stay open, and "Sources and next month" builds it again from next month's file.
//!
//! The rows are read once and kept as one Parquet copy in the app's temporary folder. The main table is that copy without the
//! columns that moved; a master is worked out from it. A copy is named after the file, its size and time, the column types and the
//! steps, so a changed file always gets a new one.
//!
//! An ID with two names is never settled silently: the value on most rows is used, and the "Split check" table lists the others.

use crate::engine::{compile_tab_lazy, export_to_parquet, ExportMode};
use crate::models::{ParquetDialect, TabSource, TransformStep};
use anyhow::{bail, Context, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The most ID columns of one master: the most a link of the model can have.
pub const MAX_KEYS: usize = crate::model::MAX_KEY_PAIRS;
/// The title of the table that lists what the split had to decide.
pub const CHECK_TITLE: &str = "Split check";
/// What the main table's title gets after the full table's.
pub const MAIN_SUFFIX: &str = "main";
/// The folders of the copies start with this.
const FOLDER: &str = "split_";
/// A copy no table has read for this long is deleted.
const KEEP_FOR: Duration = Duration::from_secs(7 * 24 * 3600);
/// Raised when the files in a copy change, so an older copy is not read.
const COPY_VERSION: u32 = 1;

/// One master: its ID columns and the columns that belong to them.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct MasterSpec {
    pub name: String,
    pub keys: Vec<String>,
    pub columns: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SplitSpec {
    pub masters: Vec<MasterSpec>,
}

/// Which table of the split a tab shows.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SplitPart {
    #[default]
    Main,
    /// The master at this place of `SplitSpec::masters`.
    Master(usize),
    Check,
}

/// What was found in the rows.
pub mod found {
    pub const TWO_VALUES: &str = "One ID, different values";
    pub const BLANK_ID: &str = "Blank ID";
    pub const FILLED: &str = "Blank filled in";
    pub const LOOK_ALIKE: &str = "IDs that look alike";
}

/// The columns of the "Split check" table.
pub mod heads {
    pub const MASTER: &str = "Master table";
    pub const FOUND: &str = "Found";
    pub const ID: &str = "ID";
    pub const COLUMN: &str = "Column";
    pub const USED: &str = "Value used";
    pub const OTHER: &str = "Other value";
    pub const ROWS: &str = "Rows";
}

impl MasterSpec {
    fn check(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            bail!("Give every master table a name.");
        }
        if self.keys.is_empty() || self.keys.iter().any(|k| k.trim().is_empty()) {
            bail!("'{}': choose its ID column.", self.name);
        }
        if self.keys.len() > MAX_KEYS {
            bail!("'{}': a master table has at most {} ID columns.", self.name, MAX_KEYS);
        }
        if self.keys.iter().enumerate().any(|(i, k)| self.keys[..i].contains(k)) {
            bail!("'{}': the same ID column is chosen twice.", self.name);
        }
        if self.columns.is_empty() {
            bail!("'{}': tick at least one column that belongs to {}.", self.name, self.keys.join(" + "));
        }
        Ok(())
    }
}

impl SplitSpec {
    /// The first thing that is wrong with the choices, in words.
    pub fn check(&self) -> Result<()> {
        if self.masters.is_empty() {
            bail!("Add at least one master table.");
        }
        for (i, m) in self.masters.iter().enumerate() {
            m.check()?;
            if self.masters[..i].iter().any(|o| o.name.trim().eq_ignore_ascii_case(m.name.trim())) {
                bail!("Two master tables are called '{}'. Give each its own name.", m.name);
            }
            for c in &m.columns {
                if let Some(o) = self.masters[..i].iter().find(|o| o.columns.contains(c)) {
                    bail!("'{}' is ticked in both '{}' and '{}'. A column can move to one master table only.", c, o.name, m.name);
                }
                if let Some(o) = self.masters.iter().find(|o| o.keys.contains(c)) {
                    bail!("'{}' is the ID of '{}', so it must stay in the main table. Untick it in '{}'.", c, o.name, m.name);
                }
            }
        }
        Ok(())
    }

    /// Whether `column` leaves the main table.
    pub fn moves(&self, column: &str) -> bool {
        self.masters.iter().any(|m| m.columns.iter().any(|c| c == column))
    }
}

/// Why this table cannot be split, in words. The split is made again from the file each month, so it needs a file, and steps that
/// look at nothing but the table itself.
pub fn refusal(source: &TabSource, steps: &[TransformStep], temp_dir: &Path) -> Option<String> {
    match source {
        TabSource::SingleFile { .. } | TabSource::VerticalStack { .. } => {}
        TabSource::SplitTable { .. } => return Some("This table was made by a split. Open the full table to split it again.".to_string()),
        _ => return Some("Only a table opened from a file can be split. Export this one as Parquet, open that file and split it.".to_string()),
    }
    if source.files().iter().any(|f| f.starts_with(temp_dir)) {
        return Some("This table has no CSV or Parquet file behind it (it came from Excel, the clipboard or another tool), so it could not be split again next month. Export it as Parquet, open that file and split it.".to_string());
    }
    steps.iter().find(|s| needs_more_than_the_table(s)).map(|s| format!("The step '{}' can't be part of a split. Turn it off, split the table, then add it to the new main table.", s.short_label()))
}

/// The source whose file lines the rows are compared with: a split's main table has the full table's rows.
pub fn file_behind(source: &TabSource) -> &TabSource {
    match source {
        TabSource::SplitTable { base, part: SplitPart::Main, .. } => base,
        s => s,
    }
}

/// Steps that change the table into a summary, or read something besides it: other tables, scripts, rule and rate files.
fn needs_more_than_the_table(step: &TransformStep) -> bool {
    if matches!(step, TransformStep::Skipped { .. }) {
        return false;
    }
    if !crate::model::step_links(step).is_empty() {
        return true;
    }
    match step {
        TransformStep::GroupByPivot { .. } | TransformStep::PivotTable { .. } | TransformStep::SqlQuery { .. } | TransformStep::PythonScript { .. } | TransformStep::Unavailable { .. } => true,
        #[cfg(feature = "banking")]
        TransformStep::MaturityBucket { .. }
        | TransformStep::RateBand { .. }
        | TransformStep::RateShockSim { .. }
        | TransformStep::FtpCurveMap { .. }
        | TransformStep::BankingHygieneAudit { .. }
        | TransformStep::DurationAnalysis { .. }
        | TransformStep::LoanClassificationProvision { .. }
        | TransformStep::LoanLimitUtilization { .. }
        | TransformStep::IfrsEcl { .. }
        | TransformStep::ClassifyOverdue { .. } => true,
        _ => false,
    }
}

// ------------------------------------------------------------------------------------------------------------ the first guess

const ID_WORDS: [&str; 7] = ["id", "code", "no", "number", "num", "key", "cd"];

fn words_of(name: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut last_lower = false;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            last_lower = false;
            out.push(String::new());
            continue;
        }
        // "BranchName" is two words, "GLID" is one
        if out.is_empty() || (c.is_uppercase() && last_lower) {
            out.push(String::new());
        }
        last_lower = c.is_lowercase();
        if let Some(w) = out.last_mut() {
            w.extend(c.to_lowercase());
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

/// What an ID column is the ID of: "Branch ID" gives `["branch"]`; `None` for a column that is not named as an ID.
fn id_of(name: &str) -> Option<Vec<String>> {
    let mut w = words_of(name);
    if w.len() > 1 && ID_WORDS.contains(&w.last()?.as_str()) {
        w.pop();
        return Some(w);
    }
    None
}

/// Masters guessed from the column names: "Branch ID" with "Branch Name" and "Branch Address". Only text columns are offered: an
/// amount never belongs to a master by its name alone. The person confirms or changes every choice.
pub fn suggest(columns: &[(String, DataType)]) -> Vec<MasterSpec> {
    let ids: Vec<(&String, Vec<String>)> = columns.iter().filter(|(_, t)| key_type_ok(t)).filter_map(|(n, _)| id_of(n).map(|s| (n, s))).collect();
    let mut out: Vec<MasterSpec> = Vec::new();
    for (key, stem) in &ids {
        let mine: Vec<String> = columns
            .iter()
            .filter(|(n, t)| *t == DataType::String && !ids.iter().any(|(k, _)| *k == n))
            .filter(|(n, _)| {
                let w = words_of(n);
                let fits = |s: &[String]| w.len() > s.len() && w.starts_with(s);
                // the longest ID name wins: "Customer Group Name" goes with "Customer Group ID", not "Customer ID"
                fits(stem) && !ids.iter().any(|(_, s)| s.len() > stem.len() && fits(s)) && !out.iter().any(|m| m.columns.contains(n))
            })
            .map(|(n, _)| n.clone())
            .collect();
        if !mine.is_empty() {
            out.push(MasterSpec { name: master_name(&stem.join(" ")), keys: vec![(*key).clone()], columns: mine });
        }
    }
    out
}

/// "branch" gives "Branch master"; a short word such as "gl" is written in capitals.
pub fn master_name(what: &str) -> String {
    let mut c = what.chars();
    let what = if what.len() <= 3 { what.to_uppercase() } else { c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() };
    format!("{what} master")
}

/// The name of a master of these ID columns.
pub fn name_for(keys: &[String]) -> String {
    keys.first().map(|k| master_name(&id_of(k).unwrap_or_else(|| words_of(k)).join(" "))).unwrap_or_default()
}

/// A number with decimals is no ID: the same ID could be stored as two slightly different numbers.
pub fn key_type_ok(t: &DataType) -> bool {
    matches!(t, DataType::String | DataType::Boolean | DataType::Date) || t.is_integer()
}

// ------------------------------------------------------------------------------------------------------------ the kept copy

/// One copy is written at a time: the tables of a split open together and must not each write it.
static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn folder_of(base: &TabSource, steps: &[TransformStep], temp_dir: &Path) -> Result<PathBuf> {
    let mut h = blake3::Hasher::new();
    h.update(format!("{COPY_VERSION}|{base:?}|{steps:?}").as_bytes());
    for f in base.files() {
        let m = std::fs::metadata(&f).with_context(|| format!("The file {} could not be read", f.display()))?;
        let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
        h.update(format!("|{}|{}|{}", f.display(), m.len(), at).as_bytes());
    }
    // masked columns come out differently under another key
    if crate::engine::source_masks_pii(base) {
        if let Some(k) = crate::engine::read_pii_key(&crate::engine::pii_key_path())? {
            h.update(crate::engine::pii_key_fingerprint(&k).as_bytes());
        }
    }
    let name: String = h.finalize().to_hex().chars().take(32).collect();
    Ok(temp_dir.join(format!("{FOLDER}{name}")))
}

/// Writes a file of the copy under another name first, so a half-written one is never read.
fn write_part(lf: LazyFrame, to: &Path) -> Result<()> {
    let part = to.with_extension(format!("part{}", std::process::id()));
    let done = export_to_parquet(lf, &part, ParquetDialect::PowerBiSnappy, ExportMode::Auto).and_then(|_| std::fs::rename(&part, to).context("The copy could not be named"));
    if let Err(e) = done {
        let _ = std::fs::remove_file(&part);
        return Err(e.context(format!("The split keeps a copy of the table in {}, and it could not be written. Check the free disk space", to.parent().unwrap_or(to).display())));
    }
    Ok(())
}

fn scan(path: &Path) -> Result<LazyFrame> {
    LazyFrame::scan_parquet(path, ScanArgsParquet::default()).with_context(|| format!("The split's copy {} could not be read", path.display()))
}

/// Deletes the copies no table has read for a week, except `keep`. A copy in use cannot be deleted on Windows; it stays.
pub fn clean_old_copies(temp_dir: &Path, keep: Option<&Path>) {
    let Ok(rd) = std::fs::read_dir(temp_dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() || Some(p.as_path()) == keep || !e.file_name().to_string_lossy().starts_with(FOLDER) {
            continue;
        }
        let read = std::fs::metadata(p.join("read")).or_else(|_| std::fs::metadata(&p)).and_then(|m| m.modified());
        if read.ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > KEEP_FOR) {
            let _ = std::fs::remove_dir_all(&p);
        }
    }
}

/// The folder with the Parquet copy of the whole table, written now when there is none.
fn copy_of(base: &TabSource, steps: &[TransformStep], temp_dir: &Path) -> Result<PathBuf> {
    let dir = folder_of(base, steps, temp_dir)?;
    let all = dir.join("all.parquet");
    if !all.is_file() {
        clean_old_copies(temp_dir, Some(&dir));
        std::fs::create_dir_all(&dir).with_context(|| format!("The folder {} could not be made", dir.display()))?;
        write_part(compile_tab_lazy(base, steps, temp_dir)?, &all)?;
    }
    let _ = std::fs::write(dir.join("read"), b"");
    Ok(dir)
}

/// The rows of one table of the split.
pub fn table(base: &TabSource, steps: &[TransformStep], spec: &SplitSpec, part: SplitPart, temp_dir: &Path) -> Result<LazyFrame> {
    spec.check()?;
    let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let dir = copy_of(base, steps, temp_dir)?;
    let mut all = scan(&dir.join("all.parquet"))?;
    let schema = all.collect_schema().context("The columns of the full table could not be read")?;
    match part {
        SplitPart::Main => {
            for m in &spec.masters {
                need_columns(&schema, m)?;
            }
            let stay: Vec<Expr> = schema.iter_names().filter(|n| !spec.moves(n)).map(|n| col(n.clone())).collect();
            Ok(all.select(stay))
        }
        SplitPart::Master(i) => {
            let m = spec.masters.get(i).context("This master table is not in the split any more.")?;
            scan(&master_files(&all, &schema, m, &dir)?.0)
        }
        SplitPart::Check => {
            let checks = spec.masters.iter().map(|m| scan(&master_files(&all, &schema, m, &dir)?.1)).collect::<Result<Vec<_>>>()?;
            concat(checks, UnionArgs::default()).context("The split check could not be put together")
        }
    }
}

fn need_columns(schema: &Schema, m: &MasterSpec) -> Result<()> {
    for c in m.keys.iter().chain(&m.columns) {
        let t = schema.get(c.as_str()).with_context(|| format!("'{}': the table has no column '{}'.", m.name, c))?;
        if m.keys.contains(c) && !key_type_ok(t) {
            bail!("'{}': the ID '{}' is a number with decimals. Set it to Text in Columns & types first.", m.name, c);
        }
    }
    Ok(())
}

/// The master and its part of the split check, worked out now when the copy does not have them.
fn master_files(all: &LazyFrame, schema: &Schema, m: &MasterSpec, dir: &Path) -> Result<(PathBuf, PathBuf)> {
    need_columns(schema, m)?;
    let name: String = blake3::hash(format!("{m:?}").as_bytes()).to_hex().chars().take(16).collect();
    let (table, check) = (dir.join(format!("master_{name}.parquet")), dir.join(format!("check_{name}.parquet")));
    if !table.is_file() || !check.is_file() {
        let made = build_master(all.clone(), schema, m).with_context(|| format!("'{}' could not be worked out", m.name))?;
        write_part(made.check.lazy(), &check)?;
        write_part(made.table.lazy(), &table)?;
    }
    Ok((table, check))
}

// ------------------------------------------------------------------------------------------------------------ one master

const N: &str = "__sp_rows";
const AT: &str = "__sp_first";
const USED: &str = "__sp_used";
const BLANK: &str = "__sp_blank";
const ID: &str = "__sp_id";

struct Built {
    table: DataFrame,
    check: DataFrame,
}

/// A text cell that is empty or only spaces is blank, as the links of the model read it. Every other value stays as written.
fn blank_to_null(name: &str, t: &DataType) -> Expr {
    let c = col(name);
    if *t == DataType::String {
        when(c.clone().str().strip_chars(lit(NULL)).eq(lit(""))).then(lit(NULL)).otherwise(c).alias(name)
    } else {
        c
    }
}

fn build_master(all: LazyFrame, schema: &Schema, m: &MasterSpec) -> Result<Built> {
    let type_of = |c: &str| schema.get(c).cloned().unwrap_or(DataType::String);
    let keys = || m.keys.iter().map(|k| col(k.as_str())).collect::<Vec<_>>();
    let every: Vec<Expr> = m.keys.iter().chain(&m.columns).map(|c| blank_to_null(c, &type_of(c))).collect();
    let by: Vec<Expr> = m.keys.iter().chain(&m.columns).map(|c| col(c.as_str())).collect();
    // each different line once, with how many rows have it and where it was first seen
    let lines = all
        .select(every)
        .with_row_index(AT, None)
        .group_by(by)
        .agg([len().alias(N), col(AT).min()])
        .with_streaming(true)
        .collect()
        .context("The IDs could not be counted")?
        .lazy();
    let no_id = m.keys.iter().map(|k| col(k.as_str()).is_null()).reduce(|a, b| a.or(b)).unwrap_or(lit(false));
    let id_text = concat_str(m.keys.iter().map(|k| col(k.as_str()).cast(DataType::String)).collect::<Vec<_>>(), " | ", false);
    let known = lines.clone().filter(no_id.clone().not());
    let mut table = known.clone().select(keys()).unique(None, UniqueKeepStrategy::Any);
    let mut found: Vec<LazyFrame> = Vec::new();
    let line = |lf: LazyFrame, what: &str, id: Expr, column: &str, used: Expr, other: Expr| {
        lf.select([
            lit(m.name.clone()).alias(heads::MASTER),
            lit(what.to_string()).alias(heads::FOUND),
            id.cast(DataType::String).alias(heads::ID),
            lit(column.to_string()).alias(heads::COLUMN),
            used.cast(DataType::String).alias(heads::USED),
            other.cast(DataType::String).alias(heads::OTHER),
            col(N).cast(DataType::Int64).alias(heads::ROWS),
        ])
    };
    let mut two_values = Vec::new();
    let (mut without, mut filled) = (Vec::new(), Vec::new());
    for c in &m.columns {
        let value = col(c.as_str());
        let mut by = keys();
        by.push(value.clone());
        // the value on most rows; when two are on as many, the one that comes first in the file
        let counted = known.clone().filter(value.clone().is_not_null()).group_by(by).agg([col(N).sum(), col(AT).min()]);
        let used = counted
            .clone()
            .sort([N, AT], SortMultipleOptions::default().with_order_descending_multi([true, false]))
            .unique_stable(Some(m.keys.iter().map(|k| k.as_str().into()).collect()), UniqueKeepStrategy::First)
            .select(m.keys.iter().map(|k| col(k.as_str())).chain([value.clone().alias(USED)]).collect::<Vec<_>>());
        let beside = |lf: LazyFrame| lf.join(used.clone(), keys(), keys(), JoinArgs::new(JoinType::Inner));
        two_values.push(line(beside(counted).filter(value.clone().neq(col(USED))).sort([N, AT], SortMultipleOptions::default().with_order_descending_multi([true, false])), found::TWO_VALUES, id_text.clone(), c, col(USED), value.clone()));
        let total = |lf: LazyFrame| lf.select([col(N).sum()]).filter(col(N).gt(lit(0)));
        filled.push(line(total(beside(known.clone().filter(value.clone().is_null()))), found::FILLED, lit(NULL), c, lit(NULL), lit(NULL)));
        // a row with no ID keeps its amounts in the main table, but nothing links it to its name any more
        let lost = lines.clone().filter(no_id.clone()).group_by([value.clone()]).agg([col(N).sum(), col(AT).min()]).filter(value.clone().is_not_null());
        without.push(line(lost.sort([N, AT], SortMultipleOptions::default().with_order_descending_multi([true, false])), found::BLANK_ID, lit(NULL), c, lit(NULL), value.clone()));
        table = table.join(used.select(m.keys.iter().map(|k| col(k.as_str())).chain([col(USED).alias(c.as_str())]).collect::<Vec<_>>()), keys(), keys(), JoinArgs::new(JoinType::Left));
    }
    found.extend(two_values);
    found.extend(without);
    if m.keys.iter().all(|k| type_of(k) == DataType::String) {
        // "007" and "7", "b01" and "B01 ": two IDs to the app, perhaps one to the bank. They stay two, and are listed.
        let plain = concat_str(m.keys.iter().map(|k| col(k.as_str()).str().strip_chars(lit(NULL)).str().to_uppercase().str().strip_chars_start(lit("0"))).collect::<Vec<_>>(), " | ", false).alias(BLANK);
        let ids = known.clone().group_by(keys()).agg([col(N).sum(), col(AT).min()]).with_columns([plain, id_text.clone().alias(ID)]);
        let alike = ids.sort([N, AT], SortMultipleOptions::default().with_order_descending_multi([true, false])).with_columns([col(ID).first().over([col(BLANK)]).alias(USED)]).filter(col(ID).neq(col(USED)));
        found.push(line(alike, found::LOOK_ALIKE, col(USED), &m.keys.join(" + "), col(USED), col(ID)));
    }
    found.extend(filled);
    let table = table.sort_by_exprs(keys(), SortMultipleOptions::default()).collect().context("The master's rows could not be made")?;
    let check = concat(found, UnionArgs::default())?.collect().context("The check could not be made")?;
    Ok(Built { table, check })
}

// ------------------------------------------------------------------------------------------------------------ for the window

/// What one master would be: its first rows, or the values that differ when there are any.
#[derive(Clone, Debug)]
pub struct Findings {
    pub ids: usize,
    pub rows: usize,
    /// IDs with two or more different values in some column.
    pub ids_with_two_values: usize,
    /// Rows with a blank ID that had a name or another value of this master.
    pub blank_id_rows: usize,
    pub look_alike_ids: usize,
    /// The rows of the split check for the first kinds; empty when every ID has one value.
    pub check: DataFrame,
    pub table: DataFrame,
}

/// Works out the master at `at`: exactly what the split makes, from the same copy.
pub fn findings(base: &TabSource, steps: &[TransformStep], spec: &SplitSpec, at: usize, temp_dir: &Path, first: IdxSize) -> Result<Findings> {
    let count = |lf: LazyFrame| -> Result<usize> { Ok(lf.select([len()]).collect()?.get_columns().first().and_then(|c| c.get(0).ok()).and_then(|v| v.extract::<u64>()).unwrap_or(0) as usize) };
    let one = SplitSpec { masters: spec.masters.get(at).cloned().into_iter().collect() };
    let table_lf = table(base, steps, &one, SplitPart::Master(0), temp_dir)?;
    let check = table(base, steps, &one, SplitPart::Check, temp_dir)?;
    let of = |what: &str| check.clone().filter(col(heads::FOUND).eq(lit(what.to_string())));
    let blank = of(found::BLANK_ID).group_by([col(heads::COLUMN)]).agg([col(heads::ROWS).sum()]).select([col(heads::ROWS).max()]).collect()?;
    Ok(Findings {
        ids: count(table_lf.clone())?,
        rows: count(table(base, steps, &one, SplitPart::Main, temp_dir)?)?,
        ids_with_two_values: count(of(found::TWO_VALUES).select([col(heads::ID)]).unique(None, UniqueKeepStrategy::Any))?,
        blank_id_rows: blank.column(heads::ROWS)?.get(0).ok().and_then(|v| v.extract::<i64>()).unwrap_or(0) as usize,
        look_alike_ids: count(of(found::LOOK_ALIKE))?,
        check: check.filter(col(heads::FOUND).neq(lit(found::FILLED))).limit(first).collect()?,
        table: table_lf.limit(first).collect()?,
    })
}
