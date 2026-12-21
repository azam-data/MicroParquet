//! v6 R2: Burst PDF (one PDF of the report per value of a column, e.g. per branch) and the Preflight check of a report.
//!
//! Every number comes from the engine: the measures and the data tables are worked out again on the rows of each value (the
//! tab's own steps, then one "column equals value" step). Pivot tables and charts of the report come from the dashboard's
//! engine path and are not filtered, so a report that has any is refused: a branch PDF must never carry the whole bank's numbers.

use crate::jobs::JobCtx;
use crate::models::{FilterOp, TabSource, TransformStep};
use crate::report_studio::{DesignBlockKind, ReportBlock, ReportDesign};
use crate::tab_jobs::{compute_report_measures_full, formula_frame, report_table_job, ReportMeasuresRequest, ReportTableRequest};
use anyhow::{bail, Context, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The most PDFs one burst writes (a mistake such as bursting on an account number is stopped before anything is written).
pub const BURST_MAX_VALUES: usize = 200;

/// What a burst needs, copied from the app (the job runs on a worker).
pub struct BurstRequest {
    pub design: ReportDesign,
    pub fallback_title: String,
    pub as_of: Option<String>,
    /// The column that splits the report.
    pub column: String,
    /// The folder the PDFs are written into (made when it is not there).
    pub folder: PathBuf,
    pub tab_key: String,
    pub source: TabSource,
    pub steps: Vec<TransformStep>,
    pub temp_dir: PathBuf,
    pub model: crate::model::Model,
    /// The report's data tables: `block_id` and the tab they read, each worked out again per value.
    pub tables: Vec<ReportTableRequest>,
}

/// What a burst did.
#[derive(Debug, Default)]
pub struct BurstResult {
    pub written: Vec<PathBuf>,
    /// One plain line per value that got no PDF, with why.
    pub problems: Vec<String>,
    /// The token values each written PDF was made with, by value (the tests and the check read these).
    pub tokens: Vec<(String, HashMap<String, String>)>,
    pub folder: PathBuf,
}

impl BurstResult {
    /// The line the status bar shows.
    pub fn summary(&self) -> String {
        let mut s = format!("Burst PDF: {} file(s) written to {}", self.written.len(), self.folder.display());
        if !self.problems.is_empty() {
            s.push_str(&format!(". {} not written: {}", self.problems.len(), self.problems.join("; ")));
        }
        s
    }
}

/// Why a report can't be burst, or `None`. `data_tables` are the ids of the blocks that are data tables of an open tab.
pub fn burst_refusal(design: &ReportDesign, data_tables: &[String]) -> Option<String> {
    if design.frozen.is_some() {
        return Some("This report is Frozen: its numbers are fixed for the whole bank. Switch it to Live to split it by a column.".to_string());
    }
    for b in &design.blocks {
        let what = match &b.kind {
            DesignBlockKind::Table { .. } if data_tables.contains(&b.id) => continue,
            DesignBlockKind::Table { .. } => "a pivot table",
            DesignBlockKind::Chart { .. } | DesignBlockKind::Extended { .. } => "a chart",
            _ => continue,
        };
        return Some(format!("The report has {what}. Burst PDF only splits the measures and the data tables, so it would print the whole bank's numbers on every page. Remove it, or use Export PDF."));
    }
    if design.blocks.is_empty() {
        return Some("The report has nothing to print yet.".to_string());
    }
    None
}

/// A file name for `value`: the characters Windows can't hold become `_`, trailing dots and spaces go, and a name already used
/// gets a number after it.
pub fn file_name_for(report: &str, value: &str, used: &mut Vec<String>) -> String {
    let clean = |s: &str| -> String { s.chars().map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c }).collect::<String>().trim().trim_end_matches('.').to_string() };
    let (r, v) = (clean(report), clean(value));
    let base = match (r.is_empty(), v.is_empty()) {
        (true, _) => v,
        (false, true) => r,
        (false, false) => format!("{r} - {v}"),
    };
    let base = if base.is_empty() { "report".to_string() } else { base.chars().take(120).collect() };
    let mut name = format!("{base}.pdf");
    let mut n = 2;
    while used.iter().any(|u| u.eq_ignore_ascii_case(&name)) {
        name = format!("{base} ({n}).pdf");
        n += 1;
    }
    used.push(name.clone());
    name
}

/// The distinct values of `column` with the rows each has, in first-seen order of the sorted names. Refuses a column the table
/// lacks, blanks (their rows would be in no PDF) and more than [`BURST_MAX_VALUES`] values.
pub fn burst_values(df: &polars::prelude::DataFrame, column: &str) -> Result<Vec<(String, usize)>> {
    use polars::prelude::*;
    let col = df.column(column).map_err(|_| anyhow::anyhow!("The table has no column '{column}'. Pick a column of the table the report's measures are worked out on."))?;
    let text = col.cast(&DataType::String).with_context(|| format!("The column '{column}' can't be read as text"))?;
    let ca = text.str().with_context(|| format!("The column '{column}' can't be read as text"))?;
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut blanks = 0usize;
    for v in ca.into_iter() {
        match v.map(str::trim) {
            Some(s) if !s.is_empty() => *counts.entry(s.to_string()).or_default() += 1,
            _ => blanks += 1,
        }
    }
    if blanks > 0 {
        bail!("{blanks} row(s) have no value in '{column}', so they would be in no PDF. Fill them in or filter them out first.");
    }
    if counts.is_empty() {
        bail!("The table has no rows to split.");
    }
    if counts.len() > BURST_MAX_VALUES {
        bail!("'{column}' has {} different values: more than {BURST_MAX_VALUES} PDFs is most likely the wrong column. Pick a column such as branch or region.", counts.len());
    }
    Ok(counts.into_iter().collect())
}

/// The tab's steps and one step that keeps the rows where `column` is `value`.
fn steps_for(steps: &[TransformStep], column: &str, value: &str) -> Vec<TransformStep> {
    let mut s = steps.to_vec();
    s.push(TransformStep::FilterRows { column: column.to_string(), operator: FilterOp::Eq, value: value.to_string(), keep_matching: true });
    s
}

/// The job: one PDF per value of the column.
pub fn burst_job(req: BurstRequest, ctx: &JobCtx) -> Result<BurstResult> {
    ctx.check()?;
    ctx.set_progress("Reading the table to split the report\u{2026}", None);
    let df = formula_frame(&req.source, &req.steps, &req.temp_dir, "the Burst PDF")?;
    let values = burst_values(&df, &req.column)?;
    let cols = df.width();
    std::fs::create_dir_all(&req.folder).with_context(|| format!("Could not make the folder {}. Pick another folder.", req.folder.display()))?;
    let mut out = BurstResult { folder: req.folder.clone(), ..Default::default() };
    let mut used: Vec<String> = Vec::new();
    let title = if req.design.title.trim().is_empty() { req.fallback_title.clone() } else { req.design.title.trim().to_string() };
    let n = values.len();
    for (i, (value, rows)) in values.into_iter().enumerate() {
        ctx.check()?;
        ctx.set_progress(format!("Burst PDF {} of {n}: {value}", i + 1), Some(i as f32 / n as f32));
        let path = req.folder.join(file_name_for(&title, &value, &mut used));
        match one_pdf(&req, ctx, &title, &value, rows, cols, &path) {
            Ok((tokens, note)) => {
                out.written.push(path);
                out.tokens.push((value.clone(), tokens));
                if let Some(note) = note {
                    out.problems.push(format!("{value}: {note}"));
                }
            }
            Err(e) if e.downcast_ref::<crate::jobs::Cancelled>().is_some() => return Err(e),
            Err(e) => out.problems.push(format!("{value}: {e:#}")),
        }
    }
    Ok(out)
}

/// One value's PDF: the token values it was made with, and something to tell when there is.
fn one_pdf(req: &BurstRequest, ctx: &JobCtx, title: &str, value: &str, rows: usize, cols: usize, path: &Path) -> Result<(HashMap<String, String>, Option<String>)> {
    if path.exists() {
        bail!("{} is already in the folder, so it was not replaced. Pick another folder or delete the earlier files", path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default());
    }
    let steps = steps_for(&req.steps, &req.column, value);
    let (engine, _) = req.model.formula_engine();
    let m = compute_report_measures_full(
        ReportMeasuresRequest { tab_id: 0, tab_key: req.tab_key.clone(), sig: String::new(), source: req.source.clone(), steps, temp_dir: req.temp_dir.clone(), engine, metas: req.model.formula_metas(), as_of_col: None },
        ctx,
    )?;
    if let Some((name, why)) = m.errors.iter().next() {
        bail!("the measure '{name}' could not be worked out: {why}");
    }
    let mut live: HashMap<String, String> = m.values.iter().map(|(k, v)| (k.clone(), v.parse::<f64>().ok().filter(|x| x.is_finite()).map(|x| crate::models::format_with_commas(x, 2)).unwrap_or_else(|| v.clone()))).collect();
    live.insert("row_count".to_string(), crate::models::format_with_commas(rows as f64, 0));
    live.insert("col_count".to_string(), cols.to_string());
    let mut tables: HashMap<String, std::sync::Arc<crate::tab_jobs::ReportTableText>> = HashMap::new();
    for t in &req.tables {
        let mut tr = ReportTableRequest { block_id: t.block_id.clone(), sig: String::new(), title: t.title.clone(), source: t.source.clone(), steps: steps_for(&t.steps, &req.column, value), temp_dir: t.temp_dir.clone(), col_formats: t.col_formats.clone(), num_format: t.num_format, decimals: t.decimals };
        tr.steps.shrink_to_fit();
        let r = report_table_job(tr, ctx)?;
        match r.table {
            Ok(x) => tables.insert(t.block_id.clone(), x),
            Err(e) => bail!("the table '{}' can't be printed: {e}", t.title),
        };
    }
    let mut doc = req.design.to_document(&req.fallback_title, req.as_of.as_deref(), |b| match tables.get(&b.id) {
        Some(t) => Ok(ReportBlock::FlowTable { title: req_title(req, &b.id), headers: t.headers.clone(), rows: t.rows.clone(), right: t.right.clone(), label_cols: 1, note: None }),
        None => bail!("This block has no table or chart that can be split."),
    })?;
    doc.title = format!("{title} \u{b7} {}: {value}", req.column);
    let stats = crate::report_studio::export_report_pdf(&doc, &live, path)?;
    Ok((live, if stats.missing_live_keys.is_empty() { None } else { Some(format!("written, but not worked out: {}", stats.missing_live_keys.join(", "))) }))
}

fn req_title(req: &BurstRequest, block_id: &str) -> String {
    req.tables.iter().find(|t| t.block_id == block_id).map(|t| t.title.clone()).unwrap_or_default()
}

/// One line of the Preflight check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreflightLine {
    pub label: String,
    /// The bold words at the right ("PASS \u{2713}", "Missing \u{26a0}").
    pub result: String,
    pub pass: bool,
    /// `false`: only information (the watermark line), neither a pass nor a warning.
    pub judged: bool,
}

/// What the Preflight check reads (all from the app and the engine, nothing worked out here).
pub struct PreflightInput<'a> {
    pub design: &'a ReportDesign,
    /// Measures that could not be worked out, with why.
    pub measure_errors: usize,
    /// `Ok(tokens the PDF could not fill)`, or why the report can't be laid out at all.
    pub layout: std::result::Result<Vec<String>, String>,
    pub still_loading: bool,
    /// The report's table's control total: column, and its change against the source file (`None`: no baseline yet), and whether
    /// filters are on (then a difference is expected). `None`: the table has no control column.
    pub control: Option<ControlCheck>,
}

/// The control total of the table the report is worked out on (the status bar's "Control [Balance]" and its \u{394} vs source).
#[derive(Clone, Debug, PartialEq)]
pub struct ControlCheck {
    pub column: String,
    pub delta: Option<f64>,
    pub filtered: bool,
}

/// The prototype's five lines (`openReportPreflight`): control balance, tokens, page layout, sign-off, watermark; and one more,
/// whether every measure was worked out.
pub fn preflight(p: &PreflightInput) -> Vec<PreflightLine> {
    let line = |label: &str, ok: bool, yes: &str, no: &str| PreflightLine { label: label.to_string(), result: if ok { yes } else { no }.to_string(), pass: ok, judged: true };
    let d = p.design;
    let sign = d.blocks.iter().any(|b| matches!(b.kind, DesignBlockKind::SignOff { .. }));
    let orient = match d.orientation {
        crate::report_studio::Orientation::Portrait => "portrait",
        crate::report_studio::Orientation::Landscape => "landscape",
    };
    let (tokens_ok, layout_ok) = match &p.layout {
        Ok(missing) => (missing.is_empty(), true),
        Err(_) => (false, false),
    };
    let tokens = match &p.layout {
        Ok(m) if !m.is_empty() => format!("Not worked out: {} \u{26a0}", m.join(", ")),
        Err(_) => "CHECK \u{26a0}".to_string(),
        _ => "PASS \u{2713}".to_string(),
    };
    let measures = if p.still_loading {
        ("Being worked out \u{26a0}".to_string(), false)
    } else if p.measure_errors == 0 {
        ("PASS \u{2713}".to_string(), true)
    } else {
        (format!("{} failed \u{26a0}", p.measure_errors), false)
    };
    let control = match &p.control {
        None => PreflightLine { label: "Control [Balance] Reconciliation".into(), result: "No control column".into(), pass: true, judged: false },
        Some(c) => {
            let label = format!("Control [{}] Reconciliation", c.column);
            match (c.delta, c.filtered) {
                (_, true) => PreflightLine { label, result: "Filters on: differs by design".into(), pass: true, judged: false },
                (None, _) => PreflightLine { label, result: "No source total \u{26a0}".into(), pass: false, judged: true },
                // a difference below a paisa is none (as the status bar says)
                (Some(d), _) if d.abs() <= 0.01 => PreflightLine { label, result: "PASS \u{2713} (\u{394} = 0.00)".into(), pass: true, judged: true },
                (Some(d), _) => PreflightLine { label, result: format!("CHECK \u{26a0} (\u{394} = {})", crate::models::format_with_commas(d, 2)), pass: false, judged: true },
            }
        }
    };
    vec![
        control,
        PreflightLine { label: "Every measure worked out".into(), result: measures.0, pass: measures.1, judged: true },
        PreflightLine { label: "All {{measure}} Tokens Resolved".into(), result: tokens, pass: tokens_ok, judged: true },
        PreflightLine { label: format!("Page Layout & Margins ({} {orient})", (match d.paper { crate::report_studio::PaperSize::A4 => "A4", crate::report_studio::PaperSize::Letter => "Letter" })), result: if layout_ok { "PASS \u{2713}".into() } else { p.layout.as_ref().err().cloned().unwrap_or_default() }, pass: layout_ok, judged: true },
        line("Executive Sign-Off Block", sign, "Present \u{2713}", "Missing \u{26a0}"),
        PreflightLine { label: "Watermark Status".into(), result: d.watermark.label().to_uppercase(), pass: true, judged: false },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_safe_and_unique() {
        let mut used = Vec::new();
        assert_eq!(file_name_for("ALCO pack", "Gulshan/Banani", &mut used), "ALCO pack - Gulshan_Banani.pdf");
        assert_eq!(file_name_for("ALCO pack", "Gulshan_Banani", &mut used), "ALCO pack - Gulshan_Banani (2).pdf");
        assert_eq!(file_name_for("", "A?", &mut used), "A_.pdf");
        assert_eq!(file_name_for("", "", &mut used), "report.pdf");
    }

    #[test]
    fn values_count_rows_and_refuse_blanks() {
        use polars::prelude::*;
        let df = df!("Branch" => &[Some("Dhaka"), Some("Dhaka"), Some("Sylhet")], "Amt" => &[1.0, 2.0, 3.0]).unwrap();
        assert_eq!(burst_values(&df, "Branch").unwrap(), vec![("Dhaka".to_string(), 2), ("Sylhet".to_string(), 1)]);
        assert!(burst_values(&df, "Nope").unwrap_err().to_string().contains("no column 'Nope'"));
        let blank = df!("Branch" => &[Some("Dhaka"), None]).unwrap();
        assert!(burst_values(&blank, "Branch").unwrap_err().to_string().contains("1 row(s) have no value"));
        let many: Vec<String> = (0..BURST_MAX_VALUES + 1).map(|i| i.to_string()).collect();
        let big = df!("Id" => many).unwrap();
        assert!(burst_values(&big, "Id").unwrap_err().to_string().contains("more than"));
    }

    #[test]
    fn burst_refuses_frozen_pivots_and_charts() {
        let mut d = ReportDesign::default();
        assert!(burst_refusal(&d, &[]).unwrap().contains("nothing to print"));
        d.add(DesignBlockKind::Heading { text: "h".into() }, None);
        assert_eq!(burst_refusal(&d, &[]), None);
        let id = d.add(DesignBlockKind::Table { tab: "t".into() }, None);
        assert!(burst_refusal(&d, &[]).unwrap().contains("pivot table"));
        assert_eq!(burst_refusal(&d, &[id]), None);
        d.add(DesignBlockKind::Chart { tab: "c".into() }, None);
        assert!(burst_refusal(&d, &[]).unwrap().contains("a chart") || burst_refusal(&d, &[]).unwrap().contains("pivot"));
    }

    #[test]
    fn preflight_reads_signoff_and_tokens() {
        let mut d = ReportDesign::default();
        let none = preflight(&PreflightInput { design: &d, measure_errors: 0, layout: Ok(vec![]), still_loading: false, control: None });
        assert_eq!(none.len(), 6);
        assert!(none[4].result.starts_with("Missing"));
        assert!(!none[4].pass);
        d.add(DesignBlockKind::SignOff { prepared_by: String::new(), approved_by: String::new(), date: String::new() }, None);
        let some = preflight(&PreflightInput { design: &d, measure_errors: 2, layout: Ok(vec!["Total".into()]), still_loading: false, control: Some(ControlCheck { column: "Balance".into(), delta: Some(0.004), filtered: false }) });
        assert!(some[4].pass);
        assert_eq!(some[1].result, "2 failed \u{26a0}");
        assert!(some[2].result.contains("Total"));
        assert_eq!(some[0].result, "PASS \u{2713} (\u{394} = 0.00)");
        let moved = preflight(&PreflightInput { design: &d, measure_errors: 0, layout: Ok(vec![]), still_loading: false, control: Some(ControlCheck { column: "Balance".into(), delta: Some(-12.5), filtered: false }) });
        assert!(!moved[0].pass && moved[0].result.contains("-12.50"), "{:?}", moved[0]);
        let filt = preflight(&PreflightInput { design: &d, measure_errors: 0, layout: Ok(vec![]), still_loading: false, control: Some(ControlCheck { column: "Balance".into(), delta: Some(-12.5), filtered: true }) });
        assert!(filt[0].pass && !filt[0].judged);
        let bad = preflight(&PreflightInput { design: &d, measure_errors: 0, layout: Err("no blocks".into()), still_loading: false, control: None });
        assert!(!bad[3].pass && !bad[2].pass);
    }
}
