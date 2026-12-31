//! A CSV file to Parquet in one pass, for what is a plain conversion: the types of "Columns and types", and at most a few steps that
//! make each row from that row alone.
//!
//! The usual way (`engine::build_lazy_pipeline`, then `export_to_parquet`) reads the file once to check its amounts and dates and once
//! more to write it, and holds much of it in memory. Here the file goes through in rounds of a few row groups: each group is read,
//! typed, checked and packed on its own processor core, and the groups are written in the file's order. The rows, their types, the
//! row groups and the values that do not convert are the same as the usual way gives.
//!
//! Whatever is unusual (Dr/Cr amounts without a sign, masked amounts, a file with no rows, a line the reader refuses) is left to the
//! usual way, which says what is wrong with it.

use crate::engine::{amount_has_dr_cr, apply_renames, apply_single_step, apply_steps_to, is_box_clean_step, is_parse_failure, keep_scan, scan_key, parquet_compression, scan_text, separator_byte, text_file_of, typed_columns, typed_exprs, TypedScan, PARQUET_ROW_GROUP};
use crate::jobs::{Cancelled, JobCtx};
use crate::models::*;
use crate::table_layout::format_count;
use anyhow::{bail, Context, Result};
use polars::prelude::*;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

/// The rows one core reads in one go.
const PIECE_ROWS: usize = 16_384;
/// The most text a round holds. A round is one row group per core, fewer when the rows are long.
const ROUND_BYTES: usize = 512 << 20;
const GROUPS_MAX: usize = 8;

/// What a conversion found: the rows written and the values that did not convert.
#[derive(Debug)]
pub struct Converted {
    pub rows: usize,
    pub failures: Vec<ParseFailure>,
}

/// Steps that can run on each part of the file by itself: every row comes from that row alone, and none goes.
fn runs_in_parts(s: &TransformStep) -> bool {
    use TransformStep as T;
    matches!(s, T::Skipped { .. } | T::CleanLineBreaks { .. } | T::SelectAndReorderColumns { .. } | T::RenameColumn { .. } | T::RoundColumn { .. })
}

/// Writes the rows of a tab to `out`, when the tab is one CSV file. `None` when it has to be done the usual way (see `csv_to_parquet`).
pub fn source_to_parquet(source: &TabSource, steps: &[TransformStep], temp_dir: &Path, dialect: ParquetDialect, out: &Path, ctx: &JobCtx) -> Result<Option<Converted>> {
    match source {
        TabSource::SingleFile { path, is_parquet: false, config } if crate::viewer_file::tables::of(source).is_none() => csv_to_parquet(path, config, steps, temp_dir, dialect, out, ctx),
        _ => Ok(None),
    }
}

/// Writes the CSV file `path` to `out`. `None` when it has to be done the usual way; `out` is then not there.
pub fn csv_to_parquet(path: &Path, config: &IngestionConfig, steps: &[TransformStep], temp_dir: &Path, dialect: ParquetDialect, out: &Path, ctx: &JobCtx) -> Result<Option<Converted>> {
    let typed = |c: &&ColumnSchemaConfig| c.dtype != ColDataType::Utf8;
    if !steps.iter().all(runs_in_parts) || config.kept().filter(typed).any(|c| c.pii_mask != PiiMaskMode::None) {
        return Ok(None);
    }
    // the file was looked at too, so its amounts and dates need no second look
    let key = scan_key(path, false, config);
    match convert(path, config, steps, temp_dir, dialect, out, ctx) {
        Ok(Some(done)) => {
            keep_scan(key, &std::sync::Arc::new(TypedScan { failures: done.failures.clone(), ..Default::default() }));
            Ok(Some(done))
        }
        Err(e) if e.downcast_ref::<Cancelled>().is_some() => {
            let _ = std::fs::remove_file(out);
            Err(e)
        }
        // the usual way says what is wrong
        Ok(None) | Err(_) => {
            let _ = std::fs::remove_file(out);
            Ok(None)
        }
    }
}

/// A row group, ready to be written, and what its typed columns could not read.
struct Group<P> {
    rows: usize,
    schema: Schema,
    packed: Vec<P>,
    failures: Vec<ParseFailure>,
}

fn convert(path: &Path, config: &IngestionConfig, steps: &[TransformStep], temp_dir: &Path, dialect: ParquetDialect, out: &Path, ctx: &JobCtx) -> Result<Option<Converted>> {
    // the same file, names and reading rules as the usual way
    let (file, skip_rows) = text_file_of(path, config, temp_dir)?;
    let mut text = scan_text(&file, skip_rows, config)?;
    let columns = text.collect_schema()?;
    let schema = apply_steps_to(apply_renames(typed_columns(text, config), config)?, steps)?.collect_schema()?;
    // the texts are tidied here first ("Clean line breaks"), in one look at each value
    let tidy = config.sanitize_linebreaks;
    // (made once, on this thread: a mask takes the key this thread uses)
    let types = typed_exprs(&IngestionConfig { sanitize_linebreaks: false, ..config.clone() });
    let rules = CsvParseOptions::default()
        .with_separator(separator_byte(config.separator)?)
        .with_encoding(CsvEncoding::LossyUtf8)
        .with_truncate_ragged_lines(true)
        .with_try_parse_dates(false);
    let mut reader = CsvReadOptions::default()
        .with_parse_options(rules)
        .with_has_header(true)
        .with_skip_rows(skip_rows)
        .with_ignore_errors(true)
        .with_rechunk(false)
        .with_schema(Some(columns))
        .with_chunk_size(PIECE_ROWS)
        .with_path(Some(file))
        .try_into_reader_with_file_path(None)?;
    let mut pieces = reader.batched_borrowed()?;

    let to = BufWriter::with_capacity(8 << 20, File::create(out).with_context(|| format!("The file {} could not be written", out.display()))?);
    let writer = ParquetWriter::new(to).with_compression(parquet_compression(dialect)).batched(&schema)?;
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut waiting: Option<DataFrame> = None;
    let (mut done, mut more) = (Converted { rows: 0, failures: Vec::new() }, true);
    let said = ctx.progress();
    while more {
        ctx.check()?;
        if done.rows > 0 {
            ctx.set_progress(format!("{} {} rows so far", said.text, format_count(done.rows)), said.fraction);
        }
        let mut want = PARQUET_ROW_GROUP;
        while more && waiting.as_ref().map_or(0, |w| w.height()) < want {
            match pieces.next_batches(cores)? {
                None => more = false,
                Some(read) => {
                    for p in read {
                        match &mut waiting {
                            None => waiting = Some(p),
                            Some(w) => {
                                w.vstack_mut(&p)?;
                            }
                        }
                    }
                }
            }
            if let Some(w) = waiting.as_ref().filter(|w| w.height() > 0) {
                let group = w.estimated_size() / w.height() * PARQUET_ROW_GROUP;
                want = PARQUET_ROW_GROUP * (ROUND_BYTES / group.max(1)).clamp(1, cores.min(GROUPS_MAX));
            }
        }
        let Some(rows) = waiting.take() else { break };
        // a last group that is not full waits for more rows
        let full = if more { rows.height() / PARQUET_ROW_GROUP * PARQUET_ROW_GROUP } else { rows.height() };
        if full < rows.height() {
            waiting = Some(rows.slice(full as i64, rows.height() - full));
        }
        let groups: Vec<DataFrame> = (0..full).step_by(PARQUET_ROW_GROUP).map(|at| rows.slice(at as i64, PARQUET_ROW_GROUP.min(full - at))).collect();
        drop(rows);
        let pack = |raw: DataFrame| -> Result<Group<_>> {
            let text = if tidy { tidy_texts(&raw, config.kept().map(|c| c.name.as_str()))? } else { raw.clone() };
            let typed = text.clone().lazy().with_columns(types.clone()).collect()?;
            let failures = failures_of(&raw, &text, &typed, config)?;
            drop((raw, text));
            let mut rows = apply_renames(typed.lazy(), config)?.collect()?;
            for step in steps {
                rows = if is_box_clean_step(step) {
                    let texts: Vec<String> = rows.iter().filter(|c| c.dtype() == &DataType::String).map(|c| c.name().to_string()).collect();
                    tidy_texts(&rows, texts.iter().map(|n| n.as_str()))?
                } else {
                    apply_single_step(rows.lazy(), step)?.collect()?
                };
            }
            // one piece: it becomes one row group
            rows.as_single_chunk_par();
            let packed = writer.encode_and_compress(&rows).collect::<PolarsResult<Vec<_>>>()?;
            Ok(Group { rows: rows.height(), schema: rows.schema(), packed, failures })
        };
        let ready: Vec<Result<Group<_>>> = std::thread::scope(|s| {
            let running: Vec<_> = groups.into_iter().map(|g| s.spawn(|| pack(g))).collect();
            running.into_iter().map(|r| r.join().unwrap_or_else(|_| bail!("A part of the file could not be converted"))).collect()
        });
        for g in ready {
            let g = g?;
            if g.schema != *schema {
                bail!("The parts of the file do not have the same types");
            }
            writer.write_row_groups(g.packed)?;
            done.rows += g.rows;
            add_failures(&mut done.failures, g.failures);
        }
    }
    if done.rows == 0 {
        return Ok(None);
    }
    writer.finish()?;
    // in the order of the columns, as the usual check lists them
    let place = |f: &ParseFailure| config.kept().position(|c| c.final_name() == f.column);
    done.failures.sort_by_key(place);
    Ok(Some(done))
}

/// The given text columns with their line breaks made spaces and the spaces at the ends taken off, as `engine::old_clean_expr` does. A column
/// that has none of them, as nearly all have, is passed on as it is.
fn tidy_texts<'a>(raw: &DataFrame, columns: impl Iterator<Item = &'a str>) -> Result<DataFrame> {
    let mut out = raw.clone();
    for c in columns {
        let text = raw.column(c)?.str()?;
        if text.into_iter().flatten().any(is_untidy) {
            let clean = text.apply_values(|v| if is_untidy(v) { tidy_text(v).into() } else { v.into() });
            out.with_column(clean.into_series())?;
        }
    }
    Ok(out)
}

fn is_untidy(v: &str) -> bool {
    let b = v.as_bytes();
    b.first() == Some(&b' ') || b.last() == Some(&b' ') || b.iter().any(|c| matches!(c, b'\r' | b'\n'))
}

/// Each run of line breaks as one space, without the spaces at the ends.
fn tidy_text(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut in_break = false;
    for c in v.chars() {
        let line_break = matches!(c, '\r' | '\n');
        if !line_break {
            out.push(c);
        } else if !in_break {
            out.push(' ');
        }
        in_break = line_break;
    }
    out.trim_matches(' ').to_string()
}

/// The values of `text` that are not in `typed`, though they are not blank. `raw` is the text as it is in the file.
fn failures_of(raw: &DataFrame, text: &DataFrame, typed: &DataFrame, config: &IngestionConfig) -> Result<Vec<ParseFailure>> {
    let mut out = Vec::new();
    for c in config.kept().filter(|c| c.dtype != ColDataType::Utf8) {
        let (raw, text, value) = (raw.column(&c.name)?.str()?, text.column(&c.name)?.str()?, typed.column(&c.name)?);
        if value.null_count() == text.null_count() {
            continue;
        }
        let lost = value.is_null();
        let needs_sign = c.dtype == ColDataType::Float64 && c.sign_convention == SignConvention::Unset;
        let mut found = ParseFailure { column: c.final_name(), count: 0, examples: Vec::new() };
        for ((v, as_is), _) in text.into_iter().zip(raw).zip(&lost).filter(|(_, l)| *l == Some(true)) {
            if needs_sign && as_is.is_some_and(amount_has_dr_cr) {
                bail!("Dr/Cr amounts without a sign");
            }
            let Some(v) = v else { continue };
            if is_parse_failure(v, c.dtype, c.sign_convention, config.parse_accounting_negatives) {
                found.count += 1;
                if found.examples.len() < EXAMPLES {
                    found.examples.push(v.to_string());
                }
            }
        }
        if found.count > 0 {
            out.push(found);
        }
    }
    Ok(out)
}

/// The usual check gives the first five values.
const EXAMPLES: usize = 5;

fn add_failures(all: &mut Vec<ParseFailure>, more: Vec<ParseFailure>) {
    for f in more {
        match all.iter_mut().find(|a| a.column == f.column) {
            Some(a) => {
                a.count += f.count;
                let room = EXAMPLES.saturating_sub(a.examples.len());
                a.examples.extend(f.examples.into_iter().take(room));
            }
            None => all.push(f),
        }
    }
}
