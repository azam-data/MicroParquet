//! Opening an Excel, JSON or web page file, or a folder of tables: the reading runs on the worker (`micro_parquet::file_open`), with
//! its progress and Stop in the status bar, and the table opens when it is ready.

use crate::app::{ImportWarningsModal, PendingXlsxSheetPick};
use crate::ui::prelude::*;
use micro_parquet::file_open::{read, OpenAsk, OpenedFile, OpenedTable};

impl MicroParquetApp {
    pub(crate) fn open_on_worker(&mut self, ask: OpenAsk) {
        let title = ask.title();
        self.status_message = format!("{title}…");
        let temp = self.paths.temp_dir.clone();
        self.jobs.submit(JobKey::unique(JobKind::OpenFile), title, true, move |ctx| Ok(JobOutput::FileOpened(Box::new(read(ask, &temp, ctx)?))));
    }

    pub(crate) fn apply_file_opened(&mut self, file: OpenedFile) {
        match file {
            OpenedFile::Choose(path, sheets) => {
                self.status_message = format!("Workbook has {} worksheets. Choose one to import.", sheets.len());
                self.pending_xlsx_sheet_pick = Some(PendingXlsxSheetPick { path, sheets, nick: Default::default() });
            }
            OpenedFile::Table(t) => self.show_opened(t),
            OpenedFile::Again(done) => self.refresh_after(Some(&done)),
        }
    }

    fn show_opened(&mut self, t: OpenedTable) {
        let id = self.open_copy(&t.label, t.copy, t.origin, t.sheet, HashMap::new());
        let nick = self.nickname_at_import(id, &t.label, t.nick);
        let message = format!("{}.{nick}", t.message);
        self.shell6.connector_status = Some(message.clone());
        self.status_message = message;
        // what was noticed, and a file of the folder that is missing from the table
        if !t.warnings.is_empty() {
            self.import_warnings_modal = Some(ImportWarningsModal { source_label: t.label, warnings: t.warnings });
        }
    }
}
