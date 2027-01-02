//! "From web": tables of a web page brought in by its address and updated from it later, as Power BI's Web connector does.
//! `net` downloads, `browser` reads pages that build themselves with scripts, `html` finds the tables, `page` lists what an address
//! has, `columns` turns text into numbers and dates, `saved` keeps a table with its address and updates it.

pub mod browser;
pub mod columns;
pub mod html;
pub mod net;
pub mod page;
pub mod saved;

use std::path::PathBuf;

/// What a job of the window gives back.
#[derive(Debug)]
pub enum WebDone {
    Looked(page::Found),
    /// A new table is kept in this file.
    Kept(PathBuf),
    /// How each update went, and the tab whose Refresh asked for it.
    Updated(Vec<(PathBuf, Result<saved::Outcome, String>)>, Option<u64>),
    /// Refresh all went online.
    All(Box<OnlineDone>),
}

/// What Refresh all read online, and the sheets it had read before that.
#[derive(Debug, Default)]
pub struct OnlineDone {
    pub web: Vec<(PathBuf, Result<saved::Outcome, String>)>,
    #[cfg(feature = "banking")]
    pub bank: Vec<Result<crate::bb_data::run::Fetched, String>>,
    pub sheets: Option<crate::file_open::AgainAsk>,
}
