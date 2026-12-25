//! Screen module `export` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::save_dialog::{choose_folder, choose_save_path, SaveSpec};
use crate::ui::window_kit as kit;
use micro_parquet::window_preview::Outcome;

/// State of this screen (moved out of `MicroParquetApp` by R1).
pub struct ExportState {
    pub multi_checks: Vec<bool>,
    /// "Export tabs" writes a PDF report (true) or an Excel workbook (false): the menu line sets it, the window's switch changes it.
    pub multi_pdf: bool,
    pub split_col: String,
    pub split_format: SplitExportFormat,
    /// Export waiting for "Export anyway" / "Cancel" because of parse failures.
    pub guard: Option<GuardedExport>,
    /// The user chose "Export anyway" for this export.
    pub override_: Option<GuardedExport>,
    /// An export waiting for the Text-column check job (token of that job).
    pub pending: Option<PendingExport>,
    /// Question shown when a Text column of the export looks like numbers.
    pub text_guard: Option<TextGuard>,
    pub check_token: u64,
    /// The dialog's "Totals row" checkboxes: on for PDF, off for Excel by default. CSV and
    /// Parquet never get one.
    pub totals_xlsx: bool,
    pub totals_pdf: bool,
}

/// An export that starts when its Text-column check finds nothing (or the user decides).
#[derive(Clone)]
pub struct PendingExport {
    pub token: u64,
    pub kind: GuardedExport,
    pub sidecar: Option<Vec<ParseFailure>>,
}

/// The pre-export question about Text columns that look like numbers.
pub struct TextGuard {
    pub kind: GuardedExport,
    pub sidecar: Option<Vec<ParseFailure>>,
    pub findings: Vec<TabTextFindings>,
}

impl Default for ExportState {
    fn default() -> Self {
        Self {
            multi_checks: Vec::new(),
            multi_pdf: false,
            split_col: "Brancd".to_string(),
            split_format: SplitExportFormat::Parquet,
            guard: None,
            override_: None,
            pending: None,
            text_guard: None,
            check_token: 0,
            totals_xlsx: false,
            totals_pdf: true,
        }
    }
}

/// Exports that stop for confirmation when the control column has parse failures.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GuardedExport {
    Parquet,
    Csv,
    MultiXlsx,
    MultiPdf,
    Split,
}

pub(crate) const EXPORT_TABS_TITLE: &str = "Export tabs";
pub(crate) const SPLIT_TITLE: &str = "Split export";
const TEXT_NUMBER_TITLE: &str = "Text column that looks like numbers";
const GUARD_TITLE: &str = "Values could not be converted";
const EXPORT_NOTE: &str = "Next, you choose where to save it.";

impl MicroParquetApp {
    /// "Export tabs": one window for the Excel workbook and the PDF report, with the tabs, the totals row and the page.
    pub(crate) fn render_multi_export_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        if self.export.multi_checks.len() != self.tabs.len() {
            self.export.multi_checks = vec![true; self.tabs.len()];
        }
        let (mut open, mut cancel, mut go) = (true, false, false);
        let ticked = self.export.multi_checks.iter().filter(|c| **c).count();
        let has_chart = self.ticked_export_tabs().iter().any(|t| t.chart.is_some());
        theme::modal(EXPORT_TABS_TITLE).small().open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                kit::switch(ui, "Write", &mut self.export.multi_pdf, &[(false, "Excel workbook"), (true, "PDF report")]);
                kit::gap(ui);
                kit::label(ui, "Tables to include");
                for (i, (on, tab)) in self.export.multi_checks.iter_mut().zip(&self.tabs).enumerate() {
                    crate::ui::kit::controls::checkbox(ui, on, format!("Tab {}: {} ({} rows)", i + 1, tab.title, format_with_commas(tab.total_rows as f64, 0)));
                }
                kit::gap(ui);
                if self.export.multi_pdf {
                    crate::ui::kit::controls::checkbox(ui, &mut self.export.totals_pdf, "Totals row in PDF").on_hover_text("The summary band under each tab's rows.");
                    if has_chart {
                        crate::ui::kit::controls::checkbox(ui, &mut self.settings.pdf_chart_tables, "Add each chart's data table on the next page");
                    }
                    kit::gap(ui);
                    kit::text_box(ui, "Title on every page (blank = no heading line)", &mut self.settings.pdf_title);
                    kit::gap(ui);
                    kit::side_by_side(ui, 2, |cols| {
                        kit::switch(&mut cols[0], "Orientation", &mut self.settings.pdf_portrait, &[(true, "Portrait"), (false, "Landscape")]);
                        kit::switch(&mut cols[1], "Page size", &mut self.settings.pdf_legal, &[(false, "A4"), (true, "Legal")]);
                    });
                    kit::gap(ui);
                    kit::note(ui, "Columns that do not fit the page width go on to the next pages, with the row labels repeated.");
                } else {
                    crate::ui::kit::controls::checkbox(ui, &mut self.export.totals_xlsx, "Totals row in Excel").on_hover_text("The summary row (as chosen above each column) under each sheet's data.");
                }
            });
            d.footer_note(EXPORT_NOTE, |ui| {
                let label = if self.export.multi_pdf { "Export PDF\u{2026}" } else { "Export Excel\u{2026}" };
                go = kit::main_button(ui, label, (ticked == 0).then_some("Tick at least one table."));
                cancel = ui.button(kit::words::CANCEL).clicked();
            });
        });
        if go {
            if self.export.multi_pdf {
                self.save_settings();
            }
            self.run_guarded_export(if self.export.multi_pdf { GuardedExport::MultiPdf } else { GuardedExport::MultiXlsx });
        }
        ModalOutcome { close: go || cancel || !open, step: None }
    }

    /// "Split export": one file for each value of a column; the preview lists the files before any is written.
    pub(crate) fn render_split_modal(&mut self, ctx: &egui::Context, avail_cols: Vec<String>) -> ModalOutcome {
        let column = self.export.split_col.clone();
        let made = if avail_cols.contains(&column) { Ok(Outcome::Files { column: column.clone() }) } else { Err("Pick the column to split by.".to_string()) };
        let problem = made.as_ref().err().cloned();
        let view = self.live(ctx, made);
        let (mut open, mut cancel, mut go) = (true, false, false);
        theme::modal(SPLIT_TITLE).medium().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                kit::side_by_side(ui, 2, |cols| {
                    let mut shown = if problem.is_some() { String::new() } else { column.clone() };
                    kit::column_box(&mut cols[0], "splt_col", "One file for each value of", &mut shown, &avail_cols, None);
                    if !shown.is_empty() {
                        self.export.split_col = shown;
                    }
                    let formats = [SplitExportFormat::Parquet, SplitExportFormat::Csv, SplitExportFormat::Xlsx].map(|f| (f, f.label()));
                    kit::switch(&mut cols[1], "File type", &mut self.export.split_format, &formats);
                });
                kit::gap(ui);
                view.show_with(ui, |r| format!("Makes {} file{}, one for each {column}. Largest first.", kit::number(r.rows_after), if r.rows_after == 1 { "" } else { "s" }));
            });
            d.footer_note("Also writes split_manifest.csv with each file's rows and total.", |ui| {
                go = kit::main_button(ui, "Choose folder and split\u{2026}", problem.as_deref());
                cancel = ui.button(kit::words::CANCEL).clicked();
            });
        });
        if go {
            self.run_guarded_export(GuardedExport::Split);
        }
        ModalOutcome { close: go || cancel || !open, step: None }
    }

    /// Tabs an export reads: the ticked tabs for multi-tab exports, else the active tab.
    pub(crate) fn guarded_export_tabs(&self, kind: GuardedExport) -> Vec<usize> {
        match kind {
            GuardedExport::MultiXlsx | GuardedExport::MultiPdf => (0..self.tabs.len())
                .filter(|i| self.export.multi_checks.get(*i).copied().unwrap_or(false))
                .collect(),
            _ => vec![self.active_tab],
        }
    }

    /// True when the tab's control column has values that could not be converted.
    pub(crate) fn control_column_has_failures(tab: &TabState) -> bool {
        tab.control_col
            .as_ref()
            .is_some_and(|c| tab.parse_failures.iter().any(|f| &f.column == c))
    }

    /// Runs an export, or stops it for confirmation when a control column has parse failures.
    /// After "Export anyway", `<output>.parse_failures.csv` is written next to the export.
    pub(crate) fn run_guarded_export(&mut self, kind: GuardedExport) {
        let forced = self.export.override_.take() == Some(kind);
        let tabs = self.guarded_export_tabs(kind);
        let blocked = tabs
            .iter()
            .filter_map(|i| self.tabs.get(*i))
            .any(Self::control_column_has_failures);
        if blocked && !forced {
            self.export.guard = Some(kind);
            return;
        }
        // "Export anyway": the parse failures are listed next to the file by the export job.
        let sidecar = if forced { Some(self.failure_sidecar_rows(&tabs)) } else { None };
        self.start_text_check(kind, &tabs, sidecar);
    }

    /// Looks for Text columns that are mostly numbers before the export starts (a background
    /// job); `apply_text_check` continues with the export or asks.
    fn start_text_check(&mut self, kind: GuardedExport, tabs: &[usize], sidecar: Option<Vec<ParseFailure>>) {
        let list: Vec<(u64, String, TabSource, Vec<TransformStep>)> = tabs
            .iter()
            .filter_map(|i| self.tabs.get(*i))
            .map(|t| (t.id, t.title.clone(), t.source.clone(), t.steps.clone()))
            .collect();
        if list.is_empty() {
            self.perform_export(kind, sidecar);
            return;
        }
        self.export.check_token += 1;
        let token = self.export.check_token;
        self.export.pending = Some(PendingExport { token, kind, sidecar });
        let req = TextCheckRequest { token, tabs: list, temp_dir: self.paths.temp_dir.clone() };
        self.jobs.submit(JobKey::unique(JobKind::TextCheck), "Checking Text columns", true, move |ctx| {
            check_text_columns(req, ctx).map(|r| JobOutput::TextCheck(Box::new(r)))
        });
        self.status_message = "Checking Text columns before the export…".to_string();
    }

    /// The check finished: export, or ask about the columns that look like numbers.
    pub(crate) fn apply_text_check(&mut self, result: TextCheckResult) {
        let Some(p) = self.export.pending.take() else {
            return;
        };
        if p.token != result.token {
            self.export.pending = Some(p);
            return;
        }
        if result.findings.is_empty() {
            self.perform_export(p.kind, p.sidecar);
        } else {
            self.status_message = "Export paused: a Text column looks like numbers.".to_string();
            self.export.text_guard = Some(TextGuard { kind: p.kind, sidecar: p.sidecar, findings: result.findings });
        }
    }

    /// A failed or cancelled check stops the export (the reason is in the status bar).
    pub(crate) fn drop_pending_export(&mut self) {
        self.export.pending = None;
    }

    fn perform_export(&mut self, kind: GuardedExport, sidecar: Option<Vec<ParseFailure>>) {
        match kind {
            GuardedExport::Parquet => self.export_active_tab_parquet(sidecar),
            GuardedExport::Csv => self.export_active_tab_csv(sidecar),
            GuardedExport::MultiXlsx => self.export_multi_tab_xlsx(sidecar),
            GuardedExport::MultiPdf => self.export_multi_tab_pdf(sidecar),
            GuardedExport::Split => self.export_split_by_column(sidecar),
        }
    }

    /// The question: "<col> is Text, but 98% of its values look like numbers. Set it to Number
    /// before exporting?" with Set to Number / Export as is.
    pub(crate) fn render_text_number_guard(&mut self, ctx: &egui::Context) {
        let Some(g) = &self.export.text_guard else {
            return;
        };
        let mut lines: Vec<(String, String)> = Vec::new();
        for f in &g.findings {
            for c in &f.columns {
                lines.push((f.title.clone(), c.message()));
            }
        }
        let multi = g.findings.len() > 1;
        let mut set_number = false;
        let mut as_is = false;
        let mut cancel = false;
        theme::modal(TEXT_NUMBER_TITLE).small().show(ctx, |d| {
            d.body(|ui| {
                for (title, msg) in &lines {
                    kit::strip(ui, kit::Tone::Look, &if multi { format!("{title}: {msg}") } else { msg.clone() });
                }
                kit::gap(ui);
                kit::note(ui, "Numbers stored as Text sort wrongly, cannot be summed in Excel and show as text in Power BI.");
            });
            d.footer_note("Set to Number adds a step you can undo.", |ui| {
                set_number = kit::main_button(ui, "Set to Number", None);
                as_is = ui.button("Export as is").clicked();
                cancel = ui.button(kit::words::CANCEL).clicked();
            });
        });
        if set_number || as_is {
            if let Some(g) = self.export.text_guard.take() {
                if set_number {
                    let keep = self.active_tab;
                    for f in &g.findings {
                        let Some(idx) = self.tabs.iter().position(|t| t.id == f.tab_id) else {
                            continue;
                        };
                        self.active_tab = idx;
                        let columns = f.columns.iter().map(|c| c.column.clone()).collect();
                        self.push_step_to_active_tab(TransformStep::ConvertToNumber { columns }, false);
                    }
                    self.active_tab = keep.min(self.tabs.len().saturating_sub(1));
                }
                self.perform_export(g.kind, g.sidecar);
            }
        } else if cancel {
            self.export.text_guard = None;
            self.status_message = "Export cancelled: a Text column looks like numbers.".into();
        }
    }

    /// The parse failures of the exported tabs (a "tab / column" prefix when several tabs).
    pub(crate) fn failure_sidecar_rows(&self, tabs: &[usize]) -> Vec<ParseFailure> {
        let with_failures: Vec<&TabState> = tabs
            .iter()
            .filter_map(|i| self.tabs.get(*i))
            .filter(|t| !t.parse_failures.is_empty())
            .collect();
        let prefix = with_failures.len() > 1;
        let mut rows: Vec<ParseFailure> = Vec::new();
        for t in with_failures {
            for f in &t.parse_failures {
                let mut f = f.clone();
                if prefix {
                    f.column = format!("{} / {}", t.title, f.column);
                }
                rows.push(f);
            }
        }
        rows
    }

    pub(crate) fn render_export_guard(&mut self, ctx: &egui::Context) {
        let Some(kind) = self.export.guard else {
            return;
        };
        let mut rows: Vec<Vec<kit::Cell>> = Vec::new();
        for t in self.guarded_export_tabs(kind).into_iter().filter_map(|i| self.tabs.get(i)) {
            for f in &t.parse_failures {
                let control = t.control_col.as_deref() == Some(f.column.as_str());
                let name = if control { kit::Cell::toned(format!("{} (control column)", f.column), kit::Tone::Stopped) } else { kit::Cell::mono(&f.column) };
                rows.push(vec![kit::Cell::text(&t.title), name, kit::Cell::number(kit::number(f.count as usize)), kit::Cell::mono(f.examples.join(" | "))]);
            }
        }
        let (mut go, mut cancel) = (false, false);
        theme::modal(GUARD_TITLE).small().show(ctx, |d| {
            d.body(|ui| {
                kit::strip(ui, kit::Tone::Stopped, "The control column has values that are not numbers. They are blank in the export, so its total will not match the source file.");
                kit::gap(ui);
                kit::grid(ui, &["Table", "Column", "Values", "For example"], &rows, None);
            });
            d.footer_left(
                |ui| {
                    go = theme::danger_button(ui, "Export anyway").on_hover_text("Also writes a .parse_failures.csv file with these values next to the export.").clicked();
                },
                |ui| cancel = kit::main_button(ui, "Go back", None),
            );
        });
        if go {
            self.export.guard = None;
            self.export.override_ = Some(kind);
            self.run_guarded_export(kind);
        } else if cancel {
            self.export.guard = None;
            self.status_message = "Export cancelled: the control column has parse failures.".into();
        }
    }

    fn export_tab_of(t: &TabState, chart: Option<&crate::ui::chart::ChartTabInfo>) -> ExportTab {
        ExportTab {
            chart: chart.map(|info| {
                let opts = micro_parquet::charts::layout::LayoutOpts { dark: false, divisor: info.divisor, decimals: info.decimals, unit: info.unit.clone(), bare: false, colours: Some(info.data.spec.colour_map.clone()) };
                (info.data.clone(), opts)
            }),
            title: t.title.clone(),
            source: t.source.clone(),
            steps: t.steps.clone(),
            col_formats: t.col_formats.clone(),
            summary: t.summary.clone(),
            control_col: t.control_col.clone(),
        }
    }

    fn submit_export(
        &mut self,
        label: String,
        work: impl FnOnce(&micro_parquet::jobs::JobCtx) -> anyhow::Result<micro_parquet::tab_jobs::ExportOutcome>
            + Send
            + 'static,
    ) {
        self.jobs.submit(JobKey::unique(JobKind::Export), label, true, move |ctx| {
            work(ctx).map(JobOutput::Exported)
        });
        self.status_message = "Export started…".to_string();
    }

    pub(crate) fn export_active_tab_parquet(&mut self, sidecar: Option<Vec<ParseFailure>>) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return;
        };
        let Some(out_path) = choose_save_path(&SaveSpec::new("Parquet (*.parquet)", "parquet", micro_parquet::paths::default_export_file_name(&tab.title, "parquet"))) else {
            return;
        };
        let (source, steps) = (tab.source.clone(), tab.steps.clone());
        let (temp, dialect) = (self.paths.temp_dir.clone(), self.parquet_dialect);
        let label = format!("Parquet export {}", file_label(&out_path));
        self.submit_export(label, move |ctx| {
            export_tab_parquet(&source, &steps, &temp, &out_path, dialect, sidecar.as_deref(), ctx)
        });
    }

    pub(crate) fn export_active_tab_csv(&mut self, sidecar: Option<Vec<ParseFailure>>) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return;
        };
        let Some(out_path) = choose_save_path(&SaveSpec::new("CSV (*.csv)", "csv", micro_parquet::paths::default_export_file_name(&tab.title, "csv"))) else {
            return;
        };
        let (source, steps) = (tab.source.clone(), tab.steps.clone());
        let (temp, mdy) = (self.paths.temp_dir.clone(), self.export_csv_mdy);
        let label = format!("CSV export {}", file_label(&out_path));
        self.submit_export(label, move |ctx| {
            export_tab_csv(&source, &steps, &temp, &out_path, mdy, sidecar.as_deref(), ctx)
        });
    }

    #[cfg(test)]
    pub(crate) fn ticked_export_tabs_for_test(&self) -> Vec<ExportTab> {
        self.ticked_export_tabs()
    }

    fn ticked_export_tabs(&self) -> Vec<ExportTab> {
        self.tabs
            .iter()
            .enumerate()
            .filter(|(i, _)| self.export.multi_checks.get(*i).copied().unwrap_or(false))
            .map(|(_, t)| Self::export_tab_of(t, self.chart_tabs.get(&t.id).filter(|i| micro_parquet::charts::visual::missing(&i.data.spec).is_none())))
            .collect()
    }

    pub(crate) fn export_multi_tab_xlsx(&mut self, sidecar: Option<Vec<ParseFailure>>) {
        let Some(out_path) = choose_save_path(&SaveSpec::new("Excel workbook (*.xlsx)", "xlsx", self.default_xlsx_name())) else {
            return;
        };
        let tabs = self.ticked_export_tabs();
        let temp = self.paths.temp_dir.clone();
        let (fmt, dec) = (self.num_format, self.global_decimals);
        let label = format!("Excel export {}", file_label(&out_path));
        let totals = self.export.totals_xlsx;
        self.submit_export(label, move |ctx| {
            export_tabs_xlsx(&tabs, &temp, &out_path, fmt, dec, totals, sidecar.as_deref(), ctx)
        });
    }

    /// The suggested name of the Excel workbook (L3): the active tab's title, or the first ticked tab's
    /// "and N more" when several are ticked.
    pub(crate) fn default_xlsx_name(&self) -> String {
        micro_parquet::paths::default_export_file_name(&self.export_stem(), "xlsx")
    }

    /// The suggested name of the PDF (L3): the heading typed in the window, else as the workbook.
    pub(crate) fn default_pdf_name(&self) -> String {
        let typed = self.settings.pdf_title.trim();
        let stem = if typed.is_empty() { self.export_stem() } else { typed.to_string() };
        micro_parquet::paths::default_export_file_name(&stem, "pdf")
    }

    /// "<tab title>", or "<first ticked tab title> and N more".
    fn export_stem(&self) -> String {
        let ticked: Vec<&TabState> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, _)| self.export.multi_checks.get(*i).copied().unwrap_or(false))
            .map(|(_, t)| t)
            .collect();
        match ticked.as_slice() {
            [] => self.tabs.get(self.active_tab).map(|t| t.title.clone()).unwrap_or_default(),
            [one] => one.title.clone(),
            [first, rest @ ..] => format!("{} and {} more", first.title, rest.len()),
        }
    }

    /// The PDF report, with the title and the page chosen in the window (kept in the settings).
    pub(crate) fn export_multi_tab_pdf(&mut self, sidecar: Option<Vec<ParseFailure>>) {
        let Some(out_path) = choose_save_path(&SaveSpec::new("PDF (*.pdf)", "pdf", self.default_pdf_name())) else {
            return;
        };
        let page = micro_parquet::pdf_layout::PdfPage { landscape: !self.settings.pdf_portrait, legal: self.settings.pdf_legal };
        let opts = PdfOptions { title: self.settings.pdf_title.clone(), page, chart_tables: self.settings.pdf_chart_tables };
        let tabs = self.ticked_export_tabs();
        let temp = self.paths.temp_dir.clone();
        let (fmt, dec) = (self.num_format, self.global_decimals);
        let label = format!("PDF export {}", file_label(&out_path));
        let totals = self.export.totals_pdf;
        self.submit_export(label, move |ctx| {
            export_tabs_pdf_with(&tabs, &temp, &out_path, fmt, dec, totals, sidecar.as_deref(), &opts, ctx)
        });
    }

    pub(crate) fn export_split_by_column(&mut self, sidecar: Option<Vec<ParseFailure>>) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            return;
        };
        let Some(out_dir) = choose_folder() else {
            return;
        };
        let (source, steps) = (tab.source.clone(), tab.steps.clone());
        let control_col = tab.control_col.clone();
        let temp = self.paths.temp_dir.clone();
        let (split_col, format) = (self.export.split_col.clone(), self.export.split_format);
        let (dialect, mdy) = (self.parquet_dialect, self.export_csv_mdy);
        let label = format!("Split export to {}", file_label(&out_dir));
        self.submit_export(label, move |ctx| {
            export_split(
                &source, &steps, &temp, &out_dir, &split_col, format, dialect, mdy,
                control_col.as_deref(), sidecar.as_deref(), ctx,
            )
        });
    }
}

/// The file or folder name of a path, for job labels.
pub(crate) fn file_label(p: &Path) -> String {
    p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}
