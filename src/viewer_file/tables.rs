//! The tables an item is worked out from without a file: the totals of an opened viewer file, or the rows read once while one is made.
//! They have names in place of paths, known only to the calculation that brought them.

use crate::models::{ColumnSchemaConfig, IngestionConfig, TabSource};
use crate::treat_as::TreatAs;
use polars::prelude::*;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

/// Starts the name of such a table. No path starts like this: a colon can't be in the name of a Windows folder.
const HELD: &str = "held::";

pub type Tables = Arc<BTreeMap<String, DataFrame>>;

thread_local! {
    static TABLES: RefCell<Option<Tables>> = const { RefCell::new(None) };
}

/// Table `name`, with the author's Treat as choices.
pub fn source(name: &str, treat: &BTreeMap<String, TreatAs>) -> TabSource {
    let columns = treat.iter().map(|(c, t)| ColumnSchemaConfig { name: c.clone(), treat_as: Some(*t), ..Default::default() }).collect();
    TabSource::SingleFile { path: PathBuf::from(format!("{HELD}{name}")), is_parquet: true, config: IngestionConfig { columns, ..Default::default() } }
}

/// Runs `f` with these tables.
pub fn with<R>(tables: Tables, f: impl FnOnce() -> R) -> R {
    let old = TABLES.with(|t| t.borrow_mut().replace(tables));
    let r = f();
    TABLES.with(|t| *t.borrow_mut() = old);
    r
}

pub fn of(source: &TabSource) -> Option<LazyFrame> {
    let TabSource::SingleFile { path, .. } = source else { return None };
    let name = path.to_str()?.strip_prefix(HELD)?;
    TABLES.with(|t| t.borrow().as_ref().and_then(|t| t.get(name).cloned())).map(|d| d.lazy())
}
