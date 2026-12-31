//! v6 T5: Pivots ▸ Export ▾ ▸ "Copy rich table": the pivot as it is shown, on the clipboard as a formatted table (HTML)
//! with plain tab-separated text beside it. The numbers are the engine's, over every row.

use crate::app::MicroParquetApp;
use micro_parquet::engine::compile_tab_lazy;
use micro_parquet::rich_table::{self, RichTable};

pub mod words {
    pub const UPDATING: &str = "The pivot is still being worked out. Copy it when it has finished.";
    pub const BROKEN: &str = "A step of this pivot can't run. Fix or remove it, then copy.";
}

impl MicroParquetApp {
    /// The open pivot tab as a rich table.
    pub(crate) fn rich_pivot_table(&self) -> Result<RichTable, String> {
        let tab = self.tabs.get(self.active_tab).ok_or("No pivot is open.")?;
        if !tab.issues.is_empty() {
            return Err(words::BROKEN.to_string());
        }
        let table = match self.nested_for_display(tab) {
            Some((view, true)) => rich_table::of_nested(view, &tab.col_formats, self.num_format, self.global_decimals),
            Some((_, false)) => return Err(words::UPDATING.to_string()),
            None => {
                let labels = tab.steps.iter().rev().find_map(|s| s.as_pivot_spec()).map(|s| s.rows.len()).unwrap_or(0);
                // every row from the engine, never the page on screen; the pivot's kept rows are used, the file is not read again
                let _screen = micro_parquet::fast_rows::on_screen();
                let df = compile_tab_lazy(&tab.source, &tab.steps, &self.paths.temp_dir)
                    .and_then(|lf| Ok(lf.limit(rich_table::MAX_ROWS as u32 + 1).collect()?))
                    .map_err(|e| format!("The pivot could not be copied: {e:#}"))?;
                rich_table::of_flat(&df, labels, &tab.col_formats, self.num_format, self.global_decimals)
            }
        };
        table.map_err(|e| format!("{e:#}"))
    }

    pub(crate) fn copy_rich_pivot(&mut self) {
        let table = match self.rich_pivot_table() {
            Ok(t) => t,
            Err(e) => {
                self.status_message = e;
                return;
            }
        };
        let (html, text) = (table.html(), table.tsv());
        #[cfg(not(test))]
        if let Err(e) = arboard::Clipboard::new().and_then(|mut c| c.set_html(html.as_str(), Some(text.as_str()))) {
            self.status_message = format!("The table could not be put on the clipboard: {e}");
            return;
        }
        self.copied_rich = Some((html, text));
        self.status_message = format!("Copied a formatted table of {} line(s) to the clipboard.", table.rows.len());
    }
}
