//! A table brought in from the web: an ordinary Parquet file, and beside it a small file ("Rates.web.json") that says which table of
//! which page it is and what an update does. An update reads the page again, finds the same table by its headings and puts it in as
//! chosen. When anything does not fit, the file stays as it was and the reason is told.

use super::browser::Browser;
use super::columns::{Column, Kind, Sheet, Style};
use super::html::{short, Grid};
use super::net::Source;
use super::page::{look, How};
use crate::jobs::{write_atomic, JobCtx};
use anyhow::{anyhow, bail, Context, Result};
use chrono::{NaiveDate, NaiveDateTime};
use polars::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The number of the small file's form. A later change must keep reading 1.
const FORMAT: u32 = 1;
const ENDING: &str = "web.json";
/// The date column of a table that keeps every day.
pub const FETCHED_ON: &str = "Fetched on";

/// What an update does with the rows that are there already.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Keep {
    /// The table is what the page shows now.
    #[default]
    Newest,
    /// Rows are matched by the key columns: new ones are added, changed ones take the new values, old ones stay.
    Rows,
    /// Every day's table is kept, with the date in front.
    Days,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub format: u32,
    pub url: String,
    pub how: How,
    /// The table's own name on the page and its place, to tell it from others with the same headings.
    pub table: String,
    pub place: usize,
    pub heads: usize,
    /// Lines that name the rows under them are a column.
    pub groups: bool,
    pub style: Style,
    pub columns: Vec<Column>,
    pub keep: Keep,
    /// The names of the key columns (`Keep::Rows`).
    pub keys: Vec<String>,
    /// When it was last read from the page.
    #[serde(with = "minute")]
    pub updated: NaiveDateTime,
}

/// "2027-01-01 20:15"
mod minute {
    use super::*;
    const FORM: &str = "%Y-%m-%d %H:%M";
    pub fn serialize<S: serde::Serializer>(t: &NaiveDateTime, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(&t.format(FORM))
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<NaiveDateTime, D::Error> {
        let t = String::deserialize(d)?;
        NaiveDateTime::parse_from_str(&t, FORM).map_err(serde::de::Error::custom)
    }
}

/// How an update went.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub path: PathBuf,
    pub before: usize,
    pub after: usize,
    pub added: usize,
    /// Cells whose value is another one now (`Keep::Rows`).
    pub changed: usize,
    pub notes: Vec<String>,
}

pub fn recipe_path(table: &Path) -> PathBuf {
    table.with_extension(ENDING)
}

/// The list of values an update changed.
pub fn changes_path(table: &Path) -> PathBuf {
    table.with_file_name(format!("{} changes.parquet", stem(table)))
}

pub fn stem(table: &Path) -> String {
    table.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Where `table` comes from, when it is from the web.
pub fn recipe(table: &Path) -> Result<Option<Saved>> {
    let at = recipe_path(table);
    if !at.is_file() {
        return Ok(None);
    }
    #[derive(Deserialize)]
    struct Which {
        format: u32,
    }
    let damaged = || format!("{} is damaged, so {} can't be updated from the web. Import the table again.", at.display(), stem(table));
    let text = std::fs::read_to_string(&at).with_context(damaged)?;
    let which: Which = serde_json::from_str(&text).with_context(damaged)?;
    if which.format > FORMAT {
        bail!("{} was made by a newer version of the app. Update the app.", stem(table));
    }
    Ok(Some(serde_json::from_str(&text).with_context(damaged)?))
}

fn keep_recipe(table: &Path, s: &Saved, ctx: &JobCtx) -> Result<()> {
    let at = recipe_path(table);
    let text = serde_json::to_string_pretty(s)?;
    write_atomic(&at, ctx, |p| Ok(std::fs::write(p, text)?)).with_context(|| format!("{} could not be written", at.display()))
}

/// Where a new table with this name goes. An existing one is never written over.
pub fn place_for(folder: &Path, name: &str) -> Result<PathBuf> {
    let name = name.trim();
    if name.is_empty() {
        bail!("Give the table a name.");
    }
    let at = folder.join(format!("{}.parquet", crate::paths::sanitize_file_name(name)));
    if at.exists() {
        bail!("There is already a table called \"{}\" in this folder. Choose another name.", stem(&at));
    }
    Ok(at)
}

/// Why rows can't be matched by `keys`, or nothing.
pub fn key_problem(df: &DataFrame, keys: &[String]) -> Option<String> {
    if keys.is_empty() {
        return Some("Tick the columns that name a row, such as the date or the currency.".into());
    }
    match key_rows(df, keys) {
        Err(e) => Some(format!("{e:#}")),
        Ok(_) => None,
    }
}

/// Keeps a new table with its recipe.
pub fn create(table: &Path, s: &Saved, frame: DataFrame, ctx: &JobCtx) -> Result<()> {
    if frame.height() == 0 {
        bail!("The table has no rows.");
    }
    if table.exists() {
        bail!("There is already a table called \"{}\" in this folder. Choose another name.", stem(table));
    }
    if let Some(dir) = table.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("The folder {} could not be made", dir.display()))?;
    }
    let mut df = match s.keep {
        Keep::Newest => frame,
        Keep::Rows => {
            key_rows(&frame, &s.keys)?;
            frame
        }
        Keep::Days => dated(frame, s.updated.date())?,
    };
    keep_recipe(table, s, ctx)?;
    write(table, &mut df, ctx).inspect_err(|_| {
        let _ = std::fs::remove_file(recipe_path(table));
    })
}

/// Reads the page again and brings the table up to date. The file is replaced only when all of it worked.
pub fn update(table: &Path, source: &dyn Source, browser: &dyn Browser, now: NaiveDateTime, ctx: &JobCtx) -> Result<Outcome> {
    let Some(mut s) = recipe(table)? else {
        bail!("{} was not imported from the web.", stem(table));
    };
    let old = read(table)?;
    let found = look(&s.url, s.how, source, browser, ctx)?;
    let grid = same_table(&found.tables, &s)?;
    let sheet = Sheet::of(grid, s.heads, s.groups);
    let mut notes = sheet.notes.clone();
    // columns the page has added since
    let (all, _) = sheet.columns(s.style);
    for c in all {
        if !s.columns.iter().any(|o| o.heading == c.heading) {
            if s.columns.iter().any(|o| o.name == c.name) {
                bail!("The page's new column \"{}\" has the name of another one.", c.heading);
            }
            notes.push(format!("New column on the page: \"{}\".", short(&c.name)));
            s.columns.push(c);
        }
    }
    let fresh = sheet.frame(&s.columns, s.style)?;
    if fresh.height() == 0 {
        bail!("The table on the page is empty now.");
    }
    let mut out = Outcome { path: table.to_path_buf(), before: old.height(), ..Default::default() };
    let mut changes = Vec::new();
    let mut df = match s.keep {
        Keep::Newest => fresh,
        Keep::Days => {
            let today = now.date();
            let fresh = dated(fresh, today)?;
            let days = old.column(FETCHED_ON).and_then(|c| c.date().cloned()).map_err(|_| changed_outside(table, FETCHED_ON))?;
            // a second update on one day takes the place of the first
            let others: BooleanChunked = days.as_date_iter().map(|d| Some(d != Some(today))).collect();
            stacked(&old.filter(&others)?, &fresh, table)?
        }
        Keep::Rows => merged(&old, &fresh, &s, table, &mut out, &mut changes)?,
    };
    ctx.check()?;
    out.after = df.height();
    if s.keep != Keep::Rows {
        out.added = out.after.saturating_sub(out.before);
    }
    if s.keep == Keep::Newest && out.after * 2 < out.before {
        notes.push(format!("The page shows far fewer rows than last time ({} before, {} now). Check that it is complete.", out.before, out.after));
    }
    s.updated = now;
    // the list of changes first: if the table can't be written the same changes are found again, and are not listed twice
    add_changes(table, &changes, now.date(), ctx)?;
    write(table, &mut df, ctx)?;
    keep_recipe(table, &s, ctx)?;
    out.notes = notes;
    Ok(out)
}

/// The table of the page the recipe means: all its headings are there. Of several, the one with the same name, then the same place.
fn same_table<'a>(tables: &'a [Grid], s: &Saved) -> Result<&'a Grid> {
    let missing = |g: &Grid| -> Vec<String> {
        let has = Sheet::of(g, s.heads, s.groups).headings;
        s.columns.iter().filter(|c| !has.contains(&c.heading)).map(|c| c.heading.clone()).collect()
    };
    let fit: Vec<(usize, &Grid)> = tables.iter().enumerate().filter(|(_, g)| missing(g).is_empty()).collect();
    let named: Vec<&(usize, &Grid)> = fit.iter().filter(|(_, g)| g.name == s.table).collect();
    match (named.as_slice(), fit.as_slice()) {
        ([(_, g)], _) => Ok(g),
        ([], [(_, g)]) if s.heads > 0 => Ok(g),
        ([], []) => {
            let near = tables.iter().find(|g| !s.table.is_empty() && g.name == s.table).or_else(|| tables.get(s.place));
            let gone = near.map(missing).filter(|m| m.len() < s.columns.len()).unwrap_or_default();
            if gone.is_empty() {
                bail!("The table is not on the page any more.");
            }
            bail!("The table on the page has other columns now. Missing: {}. Import it again as a new table.", gone.iter().map(|g| format!("\"{}\"", short(g))).collect::<Vec<_>>().join(", "));
        }
        (named, fit) => {
            let several: Vec<&(usize, &Grid)> = if named.is_empty() { fit.iter().collect() } else { named.to_vec() };
            several.into_iter().find(|(i, _)| *i == s.place).map(|(_, g)| *g).ok_or_else(|| anyhow!("The page has changed: several tables fit, and none is where yours was. Import it again as a new table."))
        }
    }
}

/// Each row's key and place. A key twice, or a blank one, can't tell rows apart.
fn key_rows(df: &DataFrame, keys: &[String]) -> Result<HashMap<Vec<String>, usize>> {
    let cols = keys.iter().map(|k| df.column(k).with_context(|| format!("The column \"{k}\" is missing"))).collect::<Result<Vec<_>>>()?;
    let mut at = HashMap::with_capacity(df.height());
    for i in 0..df.height() {
        let key: Vec<String> = cols.iter().map(|c| words(c, i)).collect();
        if key.iter().all(String::is_empty) {
            bail!("Row {} has nothing in {}, so rows can't be told apart by it.", i + 1, keys.join(", "));
        }
        let says = key.join(", ");
        if at.insert(key, i).is_some() {
            bail!("\"{}\" stands in more than one row. Tick another column as well, so that every row is different.", short(&says));
        }
    }
    Ok(at)
}

fn words(c: &Series, i: usize) -> String {
    match c.get(i) {
        Ok(AnyValue::Null) | Err(_) => String::new(),
        Ok(AnyValue::String(s)) => s.to_string(),
        Ok(v) => v.to_string(),
    }
}

struct Change {
    row: String,
    column: String,
    old: String,
    new: String,
}

fn merged(old: &DataFrame, fresh: &DataFrame, s: &Saved, table: &Path, out: &mut Outcome, changes: &mut Vec<Change>) -> Result<DataFrame> {
    let new_at = key_rows(fresh, &s.keys)?;
    let old_at = key_rows(old, &s.keys).with_context(|| format!("The saved table {} was changed outside the app", stem(table)))?;
    let had = old.height();
    let all = stacked(old, fresh, table)?;
    let mut pick: Vec<IdxSize> = (0..had as IdxSize).collect();
    let mut seen: HashSet<usize> = HashSet::new();
    for (key, o) in &old_at {
        let Some(n) = new_at.get(key) else { continue };
        seen.insert(*n);
        if let Some(p) = pick.get_mut(*o) {
            *p = (had + n) as IdxSize;
        }
    }
    let mut pairs: Vec<(&Vec<String>, usize, usize)> = old_at.iter().filter_map(|(k, o)| new_at.get(k).map(|n| (k, *o, *n))).collect();
    pairs.sort_by_key(|p| p.1);
    for c in old.get_columns().iter().filter(|c| !s.keys.iter().any(|k| k == c.name().as_str())) {
        let Ok(f) = fresh.column(c.name()) else { continue };
        for (key, o, n) in &pairs {
            if c.get(*o).ok() != f.get(*n).ok() {
                changes.push(Change { row: key.join(", "), column: c.name().to_string(), old: words(c, *o), new: words(f, *n) });
            }
        }
    }
    let more: Vec<IdxSize> = (0..fresh.height()).filter(|n| !seen.contains(n)).map(|n| (had + n) as IdxSize).collect();
    out.added = more.len();
    out.changed = changes.len();
    pick.extend(more);
    Ok(all.take(&IdxCa::from_vec("i".into(), pick))?)
}

fn changed_outside(table: &Path, column: &str) -> anyhow::Error {
    anyhow!("The saved table {} was changed outside the app: its column \"{column}\" is missing or different. Import the table again.", stem(table))
}

/// The old rows above the new ones, in the new one's columns. A column the page added later is blank in the old rows.
fn stacked(old: &DataFrame, fresh: &DataFrame, table: &Path) -> Result<DataFrame> {
    if let Some(c) = old.get_columns().iter().find(|c| fresh.column(c.name()).is_err()) {
        return Err(changed_outside(table, c.name()));
    }
    let mut cols = Vec::with_capacity(fresh.width());
    for f in fresh.get_columns() {
        let o = match old.column(f.name()) {
            Ok(o) if o.dtype() == f.dtype() => o.clone(),
            Ok(_) => return Err(changed_outside(table, f.name())),
            Err(_) => Series::full_null(f.name().clone(), old.height(), f.dtype()),
        };
        cols.push(o);
    }
    Ok(DataFrame::new(cols)?.vstack(fresh)?)
}

fn dated(mut df: DataFrame, day: NaiveDate) -> Result<DataFrame> {
    if df.column(FETCHED_ON).is_ok() {
        bail!("The page's table has a column \"{FETCHED_ON}\" itself. Choose another way to update it.");
    }
    let days = DateChunked::from_naive_date(FETCHED_ON.into(), std::iter::repeat(day).take(df.height())).into_series();
    df.insert_column(0, days)?;
    Ok(df)
}

fn read(path: &Path) -> Result<DataFrame> {
    std::fs::File::open(path).map_err(anyhow::Error::from).and_then(|f| Ok(ParquetReader::new(f).finish()?)).with_context(|| format!("{} could not be read", path.display()))
}

fn write(path: &Path, df: &mut DataFrame, ctx: &JobCtx) -> Result<()> {
    let mut once = || write_atomic(path, ctx, |p| Ok(ParquetWriter::new(std::fs::File::create(p)?).finish(df)?)).map(|_| ());
    let mut done = once();
    // on Windows the file can't be replaced while the screen is reading it, which takes a moment
    for _ in 0..10 {
        if done.is_ok() || ctx.is_cancelled() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        done = once();
    }
    done
        .with_context(|| format!("{} could not be written. Close any other program that has it open, and try again", path.display()))
}

fn add_changes(table: &Path, new: &[Change], today: NaiveDate, ctx: &JobCtx) -> Result<()> {
    if new.is_empty() {
        return Ok(());
    }
    let w = |name: &str, f: fn(&Change) -> &String| Series::new(name.into(), new.iter().map(f).cloned().collect::<Vec<_>>());
    let mut df = DataFrame::new(vec![
        DateChunked::from_naive_date("Found on".into(), new.iter().map(|_| today)).into_series(),
        w("Row", |c| &c.row),
        w("Column", |c| &c.column),
        w("Old value", |c| &c.old),
        w("New value", |c| &c.new),
    ])?;
    let at = changes_path(table);
    if at.exists() {
        let old = read(&at)?;
        let line = |d: &DataFrame, i: usize| d.get_columns().iter().map(|c| words(c, i)).collect::<Vec<_>>();
        let known: HashSet<Vec<String>> = (0..old.height()).map(|i| line(&old, i)).collect();
        let fresh: BooleanChunked = (0..df.height()).map(|i| Some(!known.contains(&line(&df, i)))).collect();
        df = stacked(&old, &df.filter(&fresh)?, &at)?;
    }
    write(&at, &mut df, ctx)
}

impl Column {
    pub fn is_text(&self) -> bool {
        self.kind == Kind::Text
    }
}
