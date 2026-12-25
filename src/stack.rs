//! Rows put one under another (Stack files, and v6 T1 Append of two tabs), and the sort orders step-made
//! label columns declare. Moved out of `engine.rs` (v6 T1, the file size rule).

use crate::engine::build_lazy_pipeline;
use crate::models::{IngestionConfig, TransformStep};
use anyhow::{Context, Result};
use polars::prelude::*;
use std::path::{Path, PathBuf};

/// Stacks files on top of each other. A column missing from a file is null for that file's rows
/// (diagonal concatenation). A column whose type differs between files is an error.
pub(crate) fn stack_lazy(
    files: &[(PathBuf, bool, IngestionConfig)],
    include_source_col: bool,
    temp_dir: &Path,
) -> Result<LazyFrame> {
    if files.is_empty() {
        anyhow::bail!("Stack: no files to stack. Add at least one file.");
    }
    let mut parts = Vec::with_capacity(files.len());
    for (path, is_parq, cfg) in files {
        let fname = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let mut sub_lf = build_lazy_pipeline(path, *is_parq, cfg, temp_dir)
            .with_context(|| format!("Stack: could not read {}", fname))?;
        let schema = sub_lf
            .collect_schema()
            .with_context(|| format!("Stack: could not read the columns of {}", fname))?;
        parts.push((fname, sub_lf, schema));
    }

    // Union of columns in order of first appearance, with the type each column has.
    let mut order: Vec<(PlSmallStr, DataType, String)> = Vec::new();
    for (fname, _, schema) in &parts {
        for (name, dt) in schema.iter() {
            match order.iter_mut().find(|(n, _, _)| n == name) {
                None => order.push((name.clone(), dt.clone(), fname.clone())),
                Some((_, seen, seen_file)) => {
                    if *seen == DataType::Null {
                        *seen = dt.clone();
                        *seen_file = fname.clone();
                    } else if dt != seen && *dt != DataType::Null {
                        anyhow::bail!(
                            "Stack: column '{}' is {:?} in {} but {:?} in {}. Use 'Apply one schema to every file' in the Stack dialog (first file's schema or a saved .schema.json), or fix the files.",
                            name,
                            seen,
                            seen_file,
                            dt,
                            fname
                        );
                    }
                }
            }
        }
    }
    let source_col = PlSmallStr::from("Source_File");
    let mut lfs = Vec::with_capacity(parts.len());
    for (fname, sub_lf, schema) in parts {
        let mut exprs: Vec<Expr> = Vec::with_capacity(order.len() + 1);
        for (name, dt, _) in &order {
            if include_source_col && *name == source_col {
                continue;
            }
            match schema.get(name) {
                Some(own) if own == dt => exprs.push(col(name.clone())),
                Some(_) => exprs.push(col(name.clone()).cast(dt.clone())),
                None => exprs.push(on_every_row(lit(NULL).cast(dt.clone()), &schema).alias(name.clone())),
            }
        }
        if include_source_col {
            exprs.push(on_every_row(lit(fname), &schema).alias(source_col.clone()));
        }
        lfs.push(sub_lf.select(exprs));
    }
    concat(&lfs, UnionArgs::default()).context("Failed to stack files vertically")
}

/// One value on every row of a part. A bare value read on its own (a row count does that) comes back as a single row, not one
/// for each row of the part, so it hangs on a real column.
fn on_every_row(value: Expr, schema: &Schema) -> Expr {
    match schema.iter_names().next() {
        Some(real) => when(col(real.clone()).is_null()).then(value.clone()).otherwise(value),
        None => value,
    }
}

/// Append: `under`'s rows below `top`'s, columns matched by name (one missing from a table is blank for its rows).
/// A column that holds different types in the two is refused, never converted quietly.
pub(crate) fn append_lazy(mut top: LazyFrame, mut under: LazyFrame) -> Result<LazyFrame> {
    let a = top.collect_schema().context("Append: could not read the columns of the first table")?;
    let b = under.collect_schema().context("Append: could not read the columns of the second table")?;
    for (name, t) in a.iter() {
        if let Some(u) = b.get(name) {
            if u != t && *t != DataType::Null && *u != DataType::Null {
                anyhow::bail!("Append: column '{}' holds {:?} in the first tab but {:?} in the second. Change its type in one of them first.", name, t, u);
            }
        }
    }
    let order: Vec<(PlSmallStr, DataType)> = a
        .iter()
        .map(|(n, t)| (n.clone(), if *t == DataType::Null { b.get(n).unwrap_or(t).clone() } else { t.clone() }))
        .chain(b.iter().filter(|(n, _)| !a.contains(n)).map(|(n, t)| (n.clone(), t.clone())))
        .collect();
    let part = |lf: LazyFrame, schema: &Schema| {
        let exprs: Vec<Expr> = order
            .iter()
            .map(|(n, t)| if schema.contains(n) { col(n.clone()).cast(t.clone()) } else { on_every_row(lit(NULL).cast(t.clone()), schema).alias(n.clone()) })
            .collect();
        lf.select(exprs)
    };
    concat([part(top, &a), part(under, &b)], UnionArgs::default()).context("Append: the two tables could not be put together")
}

/// The text order each step-made label column declares (Phase 8 W0): Split date's text parts are in the
/// Calendar order of the step's own calendar, an unnumbered rate band column is in band order. Derived from
/// the steps, so no tab state is needed; a column renamed later keeps its order, one dropped by a column
/// choice loses it. Steps that are turned off declare nothing.
pub fn column_orders(steps: &[TransformStep]) -> std::collections::HashMap<String, crate::sort_lists::SortOrder> {
    let mut out: std::collections::HashMap<String, crate::sort_lists::SortOrder> = std::collections::HashMap::new();
    for step in steps {
        match step {
            TransformStep::RenameColumn { old_name, new_name } => {
                if let Some(o) = out.remove(old_name) {
                    out.insert(new_name.clone(), o);
                } else {
                    out.remove(new_name);
                }
            }
            TransformStep::SelectAndReorderColumns { cols } => out.retain(|k, _| cols.contains(k)),
            other => {
                for (name, order) in declared_orders(other) {
                    out.insert(name, order);
                }
            }
        }
    }
    out
}

/// The orders one step declares (none for most steps).
fn declared_orders(step: &TransformStep) -> Vec<(String, crate::sort_lists::SortOrder)> {
    match step {
        // Split date: its text parts are in the Calendar order of the step's own week start
        TransformStep::SplitDate { calendar, .. } => step.split_date_names().into_iter().filter_map(|(part, name)| part.sort_order(calendar).map(|o| (name, o))).collect(),
        // v6 T1: bin labels sort lowest edge first, not as text
        TransformStep::BinColumn { new_col, edges, .. } => vec![(new_col.clone(), crate::sort_lists::SortOrder::List { name: "Bins".to_string(), values: crate::table_steps::bin_labels(edges), case_insensitive: false })],
        // an unnumbered rate band column (W3): its labels in band order (a numbered one sorts as text)
        #[cfg(feature = "banking")]
        TransformStep::RateBand { band_def, new_col, .. } if !band_def.numbered => match band_def.band_order() {
            Ok(values) => vec![(new_col.clone(), crate::sort_lists::SortOrder::List { name: "Rate bands".to_string(), values, case_insensitive: false })],
            Err(_) => Vec::new(),
        },
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(lf: LazyFrame) -> Option<u32> {
        lf.select([len().alias("n")]).collect().ok()?.column("n").ok()?.u32().ok()?.get(0)
    }

    /// 3 rows on 2 rows is 5, also when only the rows are counted (it said 3: one for the whole first table).
    #[test]
    fn an_appended_table_counts_every_row() {
        let top = df!("k" => [1i64, 2, 3], "b" => [1i64, 2, 3]).unwrap();
        let under = df!("k" => [4i64, 5], "n" => [7i64, 8]).unwrap();
        let lf = append_lazy(top.lazy(), under.lazy()).unwrap();
        assert_eq!(count(lf.clone()), Some(5));
        let only = lf.clone().select([col("n")]).collect().unwrap();
        assert_eq!((only.height(), only.column("n").unwrap().null_count()), (5, 3));
        assert_eq!(lf.collect().unwrap().shape(), (5, 3));
    }
}
