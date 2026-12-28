//! A small stand-in for an open project: the made-up tables plus the page states. Commands are read and checked by the app's
//! own code, and the numbers are worked out by the app's own engine; this file only puts the two together.

use crate::tables::Table;
use micro_parquet::engine::compile_tab_lazy;
use micro_parquet::formula_measures::{with_measures_scope, with_table_titles_scope, FilterContext, MeasureRun};
use micro_parquet::kpi::KpiSource;
use micro_parquet::models::TransformStep;
use micro_parquet::step_replay::first_stop;
use micro_parquet::steps_lang::measure_cmds::{self, MeasuresState};
use micro_parquet::steps_lang::model_cmds::{self, ModelState};
use micro_parquet::steps_lang::pages::Names;
use micro_parquet::steps_lang::record_page::{self, ListState};
use micro_parquet::steps_lang::syntax::{self, Call};
use micro_parquet::steps_lang::{self, kpi_cmds, pivot_cmds, visual_cmds};
use polars::prelude::{AnyValue, DataFrame};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Default, PartialEq)]
pub struct Pages {
    pub model: ModelState,
    pub measures: MeasuresState,
    pub pivots: ListState,
    pub visuals: ListState,
    pub kpis: ListState,
}

pub struct World {
    pub tables: Vec<Table>,
    pub temp: PathBuf,
    /// Refuse a filter on a value the column does not have (guard.rs).
    pub values_checked: bool,
}

/// What a submission did: the table's rows after the steps, and the pages.
pub struct Outcome {
    pub steps: usize,
    /// The Check steps, written out: they leave no trace in the rows.
    pub checks: Vec<String>,
    pub frame: DataFrame,
    pub pages: Pages,
}

pub fn key_of(table: &str) -> String {
    format!("t-{table}")
}

impl World {
    /// `make` writes the tables into the folder it is given.
    pub fn new(dir: &Path, make: impl FnOnce(&Path) -> anyhow::Result<Vec<Table>>) -> anyhow::Result<World> {
        let temp = dir.join("temp");
        std::fs::create_dir_all(&temp)?;
        Ok(World { tables: make(&dir.join("tables"))?, temp, values_checked: false })
    }

    pub fn table(&self, name: &str) -> anyhow::Result<&Table> {
        self.tables.iter().find(|t| t.name == name).ok_or_else(|| anyhow::anyhow!("There is no table called \"{name}\"."))
    }

    pub fn names(&self) -> Names {
        Names::new(self.tables.iter().enumerate().map(|(i, t)| (t.name.to_string(), Some(key_of(t.name)), i as u64 + 1)).collect())
    }

    pub fn frame(&self, table: &str) -> anyhow::Result<DataFrame> {
        Ok(compile_tab_lazy(&self.table(table)?.source, &[], &self.temp)?.collect()?)
    }

    fn by_key(&self, key: &str) -> anyhow::Result<&Table> {
        self.tables.iter().find(|t| key_of(t.name) == key).ok_or_else(|| anyhow::anyhow!("The table is not open."))
    }

    /// The columns of a table that have no blanks (none for a page name).
    pub fn full_columns(&self, key: &str) -> Vec<String> {
        let df = self.by_key(key).and_then(|t| self.frame(t.name)).unwrap_or_default();
        df.get_columns().iter().filter(|c| c.null_count() == 0).map(|c| c.name().to_string()).collect()
    }

    fn need_column(&self, line: usize, key: &str, column: &str) -> anyhow::Result<()> {
        let t = self.by_key(key)?;
        let df = self.frame(t.name)?;
        let all: Vec<String> = df.get_column_names().iter().map(|c| c.to_string()).collect();
        if !all.iter().any(|c| c == column) {
            anyhow::bail!("Line {line}: the table \"{}\" has no column \"{column}\". Its columns: {}.", t.name, all.join(", "));
        }
        Ok(())
    }

    /// One page command, as the app applies it, then the checks the app makes once the line is read.
    fn page(&self, p: &mut Pages, call: &Call) -> anyhow::Result<()> {
        let names = self.names();
        let line = call.line;
        let page = call.command.split('.').next().unwrap_or_default();
        match page {
            "Model" => {
                model_cmds::apply(&mut p.model, call, &names)?;
                for l in &p.model.links {
                    for k in &l.keys {
                        self.need_column(line, &l.data_tab, &k.data)?;
                        self.need_column(line, &l.lookup_tab, &k.lookup)?;
                    }
                }
                for k in &p.model.column_kinds {
                    self.need_column(line, &k.tab, &k.column)?;
                }
            }
            "Measure" => {
                let before = p.measures.clone();
                measure_cmds::apply(&mut p.measures, call, &names)?;
                for m in p.measures.formulas.iter().filter(|m| !before.formulas.contains(m)) {
                    self.measure_values(&p.measures, &m.name).map_err(|e| anyhow::anyhow!("Line {line}: the measure [{}]: {e:#}", m.name))?;
                }
            }
            "Pivot" => {
                record_page::apply(&pivot_cmds::KIND, &mut p.pivots, call, &names)?;
                for e in &p.pivots.items {
                    let step = TransformStep::from_pivot_spec(pivot_cmds::spec(e)?);
                    let measures = Some(Arc::new(p.measures.formulas.clone()));
                    with_measures_scope(measures, || with_table_titles_scope(self.titles(), || self.run(&self.by_key(&e.group)?.source, &[step], &[line])))?;
                }
            }
            "Visual" => {
                record_page::apply(&visual_cmds::KIND, &mut p.visuals, call, &names)?;
                for e in &p.visuals.items {
                    let spec = visual_cmds::spec(e)?;
                    let lf = compile_tab_lazy(&self.by_key(&e.group)?.source, &[], &self.temp)?;
                    micro_parquet::charts::calc::compute(lf, &spec).map_err(|err| anyhow::anyhow!("Line {line}: the chart \"{}\": {err:#}", e.name))?;
                }
            }
            "Kpi" => {
                record_page::apply(&kpi_cmds::KIND, &mut p.kpis, call, &names)?;
                for e in &p.kpis.items {
                    match kpi_cmds::spec(e)?.source {
                        KpiSource::Measure(m) => {
                            if !p.measures.formulas.iter().any(|f| f.name == m) && !p.measures.model.iter().any(|f| f.name() == m) {
                                let have: Vec<&str> = p.measures.formulas.iter().map(|f| f.name.as_str()).collect();
                                anyhow::bail!("Line {line}: there is no measure called \"{m}\". The measures: {}.", if have.is_empty() { "none yet".to_string() } else { have.join(", ") });
                            }
                        }
                        KpiSource::Value { tab, value } => self.need_column(line, &tab, &value.field)?,
                    }
                }
            }
            _ => anyhow::bail!("Line {line}: {} is not part of this project. It has steps, Model, Measures, Pivots, Visuals and KPIs only.", call.command),
        }
        Ok(())
    }

    fn titles(&self) -> Option<Arc<Vec<(String, String)>>> {
        Some(Arc::new(self.tables.iter().map(|t| (key_of(t.name), t.name.to_string())).collect()))
    }

    /// The measure's number over the whole table it reads, then for each value of its text columns: what a pivot would show.
    pub fn measure_values(&self, m: &MeasuresState, name: &str) -> anyhow::Result<Vec<Option<f64>>> {
        let formulas = Arc::new(m.formulas.clone());
        let text: String = formulas.iter().map(|f| f.formula.as_str()).collect::<Vec<_>>().join(" ");
        let own = formulas.iter().find(|f| f.name == name).map(|f| f.formula.clone()).unwrap_or_default();
        let find = |s: &str| self.tables.iter().find(|t| s.contains(&format!("{}[", t.name)) || s.contains(&format!("'{}'[", t.name)));
        let table = find(&own).or_else(|| find(&text)).ok_or_else(|| anyhow::anyhow!("name the table before the column, as in SUM(Accounts[Balance])."))?;
        let df = self.frame(table.name)?;
        with_measures_scope(Some(formulas), || {
            with_table_titles_scope(self.titles(), || {
                let mut run = MeasureRun::new(name, df.clone(), &key_of(table.name))?;
                let mut out = vec![run.at(&FilterContext::new())?.as_number()];
                for s in df.get_columns() {
                    let (c, Ok(text)) = (s.name().as_str(), s.str()) else { continue };
                    let mut seen: Vec<String> = text.into_iter().flatten().map(str::to_string).collect();
                    seen.sort();
                    seen.dedup();
                    // a column of names or numbers of single rows says nothing more
                    if seen.len() > 12 {
                        continue;
                    }
                    for v in seen {
                        let mut ctx = FilterContext::new();
                        ctx.insert(c.to_string(), v);
                        out.push(run.at(&ctx)?.as_number());
                    }
                }
                Ok(out)
            })
        })
    }

    fn run(&self, source: &micro_parquet::tab_source::TabSource, steps: &[TransformStep], lines: &[usize]) -> anyhow::Result<DataFrame> {
        if let Some(stop) = first_stop(source, steps, lines, &self.temp)? {
            anyhow::bail!("{}", stop.text());
        }
        Ok(compile_tab_lazy(source, steps, &self.temp)?.collect()?)
    }

    /// Reads and runs `text` on the open table `table`, starting from `start`. An error is the app's own message.
    pub fn submit(&self, table: &str, start: &Pages, text: &str) -> anyhow::Result<Outcome> {
        let columns: Vec<String> = self.frame(table)?.get_column_names().iter().map(|c| c.to_string()).collect();
        let text = &crate::forgive::tidy(text, table, &columns);
        crate::guard::plain_average(text, &columns)?;
        if self.values_checked {
            crate::guard::percent_kept(text, &columns)?;
        }
        let calls = syntax::read_calls(text)?;
        if calls.is_empty() {
            anyhow::bail!("There is no command in the text.");
        }
        let mut pages = start.clone();
        let (mut steps, mut lines) = (Vec::new(), Vec::new());
        for c in &calls {
            if is_page(&c.command) {
                self.page(&mut pages, c)?;
            } else if !lines.contains(&c.line) {
                // one call read on its own by the app's step reader, with its line kept in the message
                let one = call_text(text, &calls, c);
                let step = steps_lang::read_steps(&one).map_err(|e| anyhow::anyhow!("{}", format!("{e:#}").replacen("Line 1:", &format!("Line {}:", c.line), 1)))?;
                steps.extend(step);
                lines.push(c.line);
            }
        }
        if self.values_checked {
            for (i, step) in steps.iter().enumerate() {
                // a step before this one that does not run is reported below
                if let (Some((conditions, ..)), Ok(so_far)) = (step.as_filter_group(), self.run(&self.table(table)?.source, &steps[..i], lines.get(..i).unwrap_or(&lines))) {
                    crate::guard::values_exist(&conditions, &so_far)?;
                }
            }
        }
        let frame = self.run(&self.table(table)?.source, &steps, &lines).map_err(|e| {
            let e = format!("{e:#}");
            let help = if e.contains("does not exist at this step") || e.contains("not found") { format!(" The columns of {table} are {}, plus those your own steps add.", columns.join(", ")) } else { String::new() };
            anyhow::anyhow!("{e}{help}")
        })?;
        for m in &pages.measures.model {
            if !start.measures.model.contains(m) {
                crate::guard::parts_exist(m, &pages.measures, &self.by_key(m.tab()).and_then(|t| self.frame(t.name)).unwrap_or_default())?;
            }
        }
        let checks = steps.iter().map(steps_lang::write_step).filter(|s| s.starts_with("Check.")).collect();
        Ok(Outcome { steps: steps.len(), checks, frame, pages })
    }
}

fn is_page(command: &str) -> bool {
    ["Model.", "Measure.", "Pivot.", "Visual.", "Kpi.", "Dashboard.", "Report.", "Slides."].iter().any(|p| command.starts_with(p))
}

/// The text of one call: from its line to the line of the next call (calls written on one line stay together).
fn call_text(text: &str, calls: &[Call], c: &Call) -> String {
    let next = calls.iter().map(|o| o.line).filter(|l| *l > c.line).min().unwrap_or(usize::MAX);
    text.lines().enumerate().filter(|(i, _)| i + 1 >= c.line && i + 1 < next).map(|(_, l)| l).collect::<Vec<_>>().join("\n")
}

/// A cell as text for comparing: numbers to 4 decimals whatever their type, a date without its time of day.
pub fn cell(v: &AnyValue) -> String {
    match v {
        AnyValue::Null => "(blank)".into(),
        AnyValue::Boolean(b) => b.to_string(),
        AnyValue::String(s) => (*s).to_string(),
        AnyValue::StringOwned(s) => s.to_string(),
        AnyValue::Date(_) | AnyValue::Datetime(..) => v.to_string().trim_end_matches(" 00:00:00").to_string(),
        other => match other.try_extract::<f64>() {
            Ok(x) => {
                let t = format!("{x:.4}");
                if t == "-0.0000" { "0.0000".into() } else { t }
            }
            Err(_) => other.to_string(),
        },
    }
}

/// The same value whatever way it is written: numbers as decimals, settings that are none left out.
pub fn plain(v: &Value) -> Value {
    match v {
        Value::Number(n) => n.as_f64().map_or(v.clone(), |f| serde_json::json!(f)),
        Value::Array(a) => Value::Array(a.iter().map(plain).collect()),
        Value::Object(m) => Value::Object(m.iter().filter(|(_, v)| !v.is_null()).map(|(k, v)| (k.clone(), plain(v))).collect()),
        other => other.clone(),
    }
}
