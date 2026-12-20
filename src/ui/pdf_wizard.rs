//! R16 / v6 D4: the PDF import page's state and what it does: the file read in the background, the tables saved recipes
//! read from it, the table being marked by hand ("Mark a table", `TableMaker`), the saved recipes listed beside the page,
//! and the imports. The page itself is drawn by `ui::v6::pdf_import`. A file no recipe reads opens straight into marking,
//! with every recipe tried and why it was refused listed in the checks.

use std::path::PathBuf;
use std::sync::{mpsc, Arc};

use micro_parquet::pdf_publications::{default_recipe_dirs, is_as_is, scan_pdf_publication, text_boxes_to_df, PdfScan, PdfTableRecipe};

use micro_parquet::pdf_table_maker::{delete_saved_recipe, list_saved_recipes, rename_saved_recipe, SavedRecipe, TableShape};

use crate::ui::pdf_maker::{PdfMode, TableMaker};

use crate::app::MicroParquetApp;
use crate::ui::theme;

/// The page's state, kept on the app.
#[derive(Default)]
pub struct PdfWizard {
    pub open: bool,
    /// The file being read (while the scan runs in the background).
    pub reading: Option<PathBuf>,
    job: Option<mpsc::Receiver<Result<PdfScan, String>>>,
    pub scan: Option<Arc<PdfScan>>,
    /// The recipe ids ticked for import (tables saved recipes read).
    pub ticked: Vec<String>,
    /// The matched table shown on the page (index into `scan.matched()`).
    pub focus: usize,
    /// The page shown while no table is being marked.
    pub page: usize,
    /// The page's zoom while no table is being marked (percent; the marking keeps its own).
    pub zoom: u32,
    pub error: Option<String>,
    /// "Mark a table": the table marked by hand (with the page's four modes).
    pub maker: Option<TableMaker>,
    /// The user's saved recipes, listed beside the page.
    pub saved: Vec<SavedRecipe>,
    /// The "Edit recipes\u{2026}" dialog is open.
    pub recipes_open: bool,
    /// R16c: the recipe being renamed: its file, publication and table name as typed.
    pub renaming: Option<(PathBuf, String, String)>,
    /// R16c: the recipe whose deletion waits for a yes.
    pub deleting: Option<PathBuf>,
    /// What the last save, rename or delete did.
    pub notice: Option<String>,
    /// v6 D4: the table and checks beside the page (worked out when the marking changes).
    pub preview: crate::ui::v6::pdf_import::PreviewCache,
}

impl PdfWizard {
    /// Opens the page with no file yet.
    pub fn open_fresh(&mut self) {
        *self = PdfWizard { open: true, zoom: theme::PDF_ZOOM_DEFAULT, ..Default::default() };
    }

    /// Opens the page on a file: it is read in the background and shown when it is.
    pub fn start(&mut self, path: PathBuf, recipe_dirs: Vec<PathBuf>) {
        *self = PdfWizard { open: true, zoom: theme::PDF_ZOOM_DEFAULT, reading: Some(path.clone()), ..Default::default() };
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(scan_pdf_publication(&path, &recipe_dirs).map_err(|e| format!("{e:#}")));
        });
        self.job = Some(rx);
    }

    /// Reads a file now (tests, and the same path the background job takes).
    pub fn load_now(&mut self, path: PathBuf, recipe_dirs: Vec<PathBuf>) {
        *self = PdfWizard { open: true, zoom: theme::PDF_ZOOM_DEFAULT, ..Default::default() };
        let res = scan_pdf_publication(&path, &recipe_dirs).map_err(|e| format!("{e:#}"));
        self.take(res);
    }

    /// Picks up a finished background read. True when it changed the page.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.job else { return false };
        match rx.try_recv() {
            Ok(res) => {
                self.job = None;
                self.reading = None;
                self.take(res);
                true
            }
            Err(mpsc::TryRecvError::Empty) => false,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.job = None;
                self.reading = None;
                self.error = Some("Reading the PDF stopped unexpectedly. Nothing was imported; try the file again.".into());
                true
            }
        }
    }

    fn take(&mut self, res: Result<PdfScan, String>) {
        match res {
            Ok(scan) => {
                let matched = scan.matched();
                self.ticked = matched.iter().map(|(r, _)| r.id.clone()).collect();
                self.focus = 0;
                self.page = matched.first().and_then(|(_, res)| res.matched_pages.first().copied()).unwrap_or(1);
                // A file no recipe reads opens straight into marking a table on its first page.
                self.maker = matched.is_empty().then(|| TableMaker::new(&scan, 1));
                self.scan = Some(Arc::new(scan));
                self.error = None;
            }
            Err(e) => {
                self.scan = None;
                self.maker = None;
                self.error = Some(e);
            }
        }
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// The user's saved recipes, read from `dir` (beside the page, and after a save, rename or delete).
    pub fn list_saved(&mut self, dir: &std::path::Path) {
        self.saved = list_saved_recipes(dir);
    }

    /// The tidy rows of the ticked tables.
    pub fn tidy(&self) -> Result<polars::prelude::DataFrame, String> {
        let scan = self.scan.as_ref().ok_or("No PDF has been read yet.")?;
        scan.tidy_df(&self.ticked).map_err(|e| format!("{e:#}"))
    }

    /// Ticked tables that import in long format (they share one tab).
    fn ticks_long(&self) -> bool {
        self.scan.as_ref().is_some_and(|s| s.matched().iter().any(|(r, _)| self.ticked.contains(&r.id) && !is_as_is(r)))
    }

    /// Every tab the import opens: the long-format tables together, then each table kept as it is printed.
    pub fn outputs(&self) -> Result<Vec<(String, polars::prelude::DataFrame)>, String> {
        let scan = self.scan.as_ref().ok_or("No PDF has been read yet.")?;
        if self.ticked.is_empty() {
            return Err("Tick at least one table to import.".into());
        }
        let mut out = Vec::new();
        if self.ticks_long() {
            out.push((self.tab_label(), self.tidy()?));
        }
        out.extend(scan.as_is_tables(&self.ticked).map_err(|e| format!("{e:#}"))?);
        Ok(out)
    }

    /// "Mark a table" in one of the page's modes, on the page shown. A table a saved recipe of the user read is opened
    /// in the editor (with its recipe's other tables); otherwise a new table is started.
    pub fn start_marking(&mut self, mode: PdfMode) {
        let Some(scan) = self.scan.clone() else { return };
        let focused = scan.matched().get(self.focus).map(|(r, _)| r.id.clone());
        let own = focused.and_then(|id| self.saved.iter().position(|s| s.recipe.as_ref().is_ok_and(|r| r.id == id && (r.box_table.is_some() || !r.sentences.is_empty()))));
        let opened = own.is_some_and(|i| self.edit_recipe(i).is_ok());
        if !opened {
            self.maker = Some(TableMaker::new(&scan, self.page));
        }
        if let Some(m) = self.maker.as_mut() {
            m.set_mode(mode);
        }
        self.error = None;
    }

    /// The name the imported tab gets: the file's name.
    pub fn tab_label(&self) -> String {
        self.scan.as_ref().map_or_else(|| "pdf_publication".to_string(), |s| s.issue.clone())
    }

    /// R16c: the saved-recipe dialog, read from `dir`.
    pub fn open_recipes(&mut self, dir: &std::path::Path) {
        self.list_saved(dir);
        self.renaming = None;
        self.deleting = None;
        self.recipes_open = true;
    }

    /// R16c: a saved recipe opened in "Mark a table" on the file read.
    pub fn edit_recipe(&mut self, i: usize) -> Result<(), String> {
        let scan = self.scan.clone().ok_or("Read a PDF of this publication first: the recipe is opened on its page.")?;
        let item = self.saved.get(i).ok_or("That recipe is no longer listed.")?;
        let recipe = item.recipe.clone()?;
        let made_here = |r: &PdfTableRecipe| r.box_table.is_some() || !r.sentences.is_empty();
        if !made_here(&recipe) {
            return Err("This recipe was not made by marking a table, so it cannot be opened in the editor.".into());
        }
        // R21: every saved table of the same publication opens with it, as one recipe.
        let set: Vec<(PdfTableRecipe, PathBuf)> = self
            .saved
            .iter()
            .filter_map(|s| s.recipe.as_ref().ok().map(|r| (r.clone(), s.path.clone())))
            .filter(|(r, _)| made_here(r) && r.publication == recipe.publication)
            .collect();
        let start = set.iter().position(|(_, p)| *p == item.path).unwrap_or(0);
        self.maker = Some(TableMaker::from_saved_set(&scan, set, start));
        self.error = None;
        Ok(())
    }

    /// The saved-recipe list (the "Edit recipes…" dialog): open one in the editor, rename it, delete it.
    pub fn recipes_ui(&mut self, ui: &mut egui::Ui, dir: &std::path::Path, tk: &theme::Tokens) {
        ui.add(egui::Label::new(format!("Recipes you saved from \"Mark a table\" are kept in {}. Built-in recipes are not listed and cannot be changed here.", dir.display())).wrap());
        ui.add_space(theme::SPACE_S);
        if let Some(n) = &self.notice {
            ui.label(egui::RichText::new(n.as_str()).color(tk.success));
        }
        if self.saved.is_empty() {
            ui.label(egui::RichText::new("No saved recipes yet.").color(tk.muted));
            return;
        }
        let mut edit = None;
        let mut refresh = false;
        let mut start_rename: Option<(PathBuf, String, String)> = None;
        let mut start_delete: Option<PathBuf> = None;
        let has_scan = self.scan.is_some();
        let publication_of = |s: &SavedRecipe| s.recipe.as_ref().ok().map(|r| r.publication.clone());
        let mut last_publication: Option<String> = None;
        for (i, item) in self.saved.iter().enumerate() {
            let file = item.path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
            // R21: the tables of one publication are one recipe: a heading over them names it.
            if let Some(p) = publication_of(item).filter(|p| last_publication.as_ref() != Some(p)) {
                let n = self.saved.iter().filter(|s| publication_of(s).as_ref() == Some(&p)).count();
                ui.add_space(theme::SPACE_XS);
                ui.label(egui::RichText::new(if n == 1 { p.clone() } else { format!("{p} \u{00B7} {n} tables, read together") }).strong().color(tk.ink2));
                last_publication = Some(p);
            }
            ui.group(|ui| {
                ui.set_width(ui.available_width());
                match &item.recipe {
                    Ok(r) => {
                        ui.label(egui::RichText::new(r.table_name.as_str()).strong());
                        let mut how: Vec<&str> = Vec::new();
                        if !r.sentences.is_empty() {
                            how.push("values from sentences");
                        }
                        if let Some(bt) = &r.box_table {
                            how.push(match bt.shape {
                                TableShape::AsIs => "as it is",
                                TableShape::Long => "long format",
                                TableShape::Picks => "picked values",
                            });
                            if bt.follow_headings {
                                how.push("columns follow the headings");
                            }
                            if bt.every_page {
                                how.push("every page");
                            }
                            if bt.next_area.is_some() {
                                how.push("goes on to the next page");
                            }
                        }
                        let unit = if r.unit.is_empty() { "no unit" } else { r.unit.as_str() };
                        ui.label(egui::RichText::new(format!("{} \u{00B7} {unit} \u{00B7} {}", r.publication, how.join(", "))).color(tk.muted));
                    }
                    Err(e) => {
                        ui.label(egui::RichText::new(file.as_str()).strong());
                        theme::error_label(ui, &format!("This recipe does not load: {e}"));
                    }
                }
                ui.label(egui::RichText::new(file.as_str()).color(tk.muted));
                if self.renaming.as_ref().is_some_and(|(p, _, _)| p == &item.path) {
                    if let Some((p, publication, table)) = self.renaming.as_mut() {
                        ui.horizontal(|ui| {
                            ui.label("Table name");
                            ui.add(egui::TextEdit::singleline(table).desired_width(theme::PDF_RECIPES_FIELD_W));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Publication");
                            ui.add(egui::TextEdit::singleline(publication).desired_width(theme::PDF_RECIPES_FIELD_W));
                        });
                        let path = p.clone();
                        let (pb, tb) = (publication.clone(), table.clone());
                        ui.horizontal(|ui| {
                            if theme::primary_button(ui, "Save the name").clicked() {
                                match rename_saved_recipe(&path, &pb, &tb) {
                                    Ok(new) => {
                                        self.notice = Some(format!("Renamed to \"{tb}\" ({}).", new.file_name().and_then(|n| n.to_str()).unwrap_or("")));
                                        refresh = true;
                                    }
                                    Err(e) => self.notice = Some(format!("Not renamed: {e:#}")),
                                }
                            }
                            if ui.button("Cancel").clicked() {
                                refresh = true;
                            }
                        });
                    }
                } else if self.deleting.as_ref() == Some(&item.path) {
                    theme::warning_label(ui, "Delete this recipe? Its file is removed and later issues are no longer read by it. This cannot be undone.");
                    ui.horizontal(|ui| {
                        if ui.button(egui::RichText::new("Delete").color(tk.danger)).clicked() {
                            match delete_saved_recipe(&item.path) {
                                Ok(()) => self.notice = Some(format!("Deleted {file}.")),
                                Err(e) => self.notice = Some(format!("Not deleted: {e:#}")),
                            }
                            refresh = true;
                        }
                        if ui.button("Keep it").clicked() {
                            refresh = true;
                        }
                    });
                } else {
                    ui.horizontal(|ui| {
                        let can_open = has_scan && item.recipe.as_ref().is_ok_and(|r| r.box_table.is_some() || !r.sentences.is_empty());
                        let open = ui.add_enabled(can_open, egui::Button::new("Open in the editor")).on_hover_text("Opens this table with the other tables of its publication");
                        let open = if has_scan { open } else { open.on_disabled_hover_text("Read a PDF of this publication first: the recipe is opened on its page") };
                        if open.clicked() {
                            edit = Some(i);
                        }
                        if ui.add_enabled(item.recipe.is_ok(), egui::Button::new("Rename\u{2026}")).clicked() {
                            if let Ok(r) = &item.recipe {
                                start_rename = Some((item.path.clone(), r.publication.clone(), r.table_name.clone()));
                            }
                        }
                        if ui.button("Delete\u{2026}").clicked() {
                            start_delete = Some(item.path.clone());
                        }
                    });
                }
            });
            ui.add_space(theme::SPACE_XS);
        }
        if start_rename.is_some() {
            self.renaming = start_rename;
            self.deleting = None;
        }
        if start_delete.is_some() {
            self.deleting = start_delete;
            self.renaming = None;
        }
        if refresh {
            self.saved = list_saved_recipes(dir);
            self.renaming = None;
            self.deleting = None;
        }
        if let Some(i) = edit {
            match self.edit_recipe(i) {
                Ok(()) => self.recipes_open = false,
                Err(e) => self.notice = Some(e),
            }
        }
    }

    /// Shows one matched table on the page (its first page).
    pub fn focus_on(&mut self, i: usize) {
        if let Some(scan) = &self.scan {
            if let Some((_, res)) = scan.matched().get(i) {
                self.focus = i;
                self.page = res.matched_pages.first().copied().unwrap_or(1);
            }
        }
    }
}

/// What a saved recipe reads, in a few words (the list beside the page: "2 tables \u{00B7} column guides").
pub fn recipe_reads(r: &PdfTableRecipe) -> &'static str {
    if !r.sentences.is_empty() {
        return PdfMode::Sentences.label();
    }
    match r.box_table.as_ref().map(|b| b.shape) {
        Some(TableShape::Picks) => PdfMode::PickedValues.label(),
        Some(_) => PdfMode::ColumnGuides.label(),
        None => "built-in",
    }
}

impl MicroParquetApp {
    /// Home's "Open PDF publication": the page with no file yet.
    pub(crate) fn open_pdf_wizard(&mut self) {
        self.pdf_wizard.open_fresh();
        self.pdf_wizard.list_saved(&self.paths.root_dir.join("pdf_recipes"));
    }

    /// A PDF opened or dropped: the wizard reads it.
    pub(crate) fn open_pdf_wizard_on(&mut self, path: PathBuf) {
        let dirs = default_recipe_dirs(Some(&self.paths.root_dir));
        self.pdf_wizard.start(path, dirs);
        self.pdf_wizard.list_saved(&self.paths.root_dir.join("pdf_recipes"));
    }

    /// v6 D4 "Save recipe": saves the recipe being marked (every table of it) in the pdf_recipes folder of the program's
    /// data folder, after checking it reads this file back exactly. The page stays open; the recipe joins the list.
    pub(crate) fn pdf_wizard_save_recipe(&mut self) -> Result<Vec<PathBuf>, String> {
        let scan = self.pdf_wizard.scan.clone().ok_or("Read a PDF first.")?;
        let dir = self.paths.root_dir.join("pdf_recipes");
        let maker = self.pdf_wizard.maker.as_mut().ok_or("Mark a table first.")?;
        let saved = maker.save(&scan, &dir)?;
        // The tables saved are the recipe's files now: saving again replaces them.
        let drafts = maker.drafts();
        if drafts.len() == saved.len() {
            for (i, p) in saved.iter().enumerate() {
                if i == maker.current {
                    maker.editing = Some(p.clone());
                } else if let Some(d) = maker.others.get_mut(if i < maker.current { i } else { i - 1 }) {
                    d.editing = Some(p.clone());
                }
            }
            maker.dropped.clear();
        }
        let msg = match saved.as_slice() {
            [p] => format!("Recipe saved as {}. Later issues of this publication are read by it.", p.display()),
            ps => format!("Recipe saved: {} tables, read together from later issues.", ps.len()),
        };
        self.pdf_wizard.notice = Some(msg.clone());
        self.status_message = msg;
        self.pdf_wizard.list_saved(&dir);
        Ok(saved)
    }

    /// The import: the ticked tables' tidy rows open as a new tab named after the file.
    pub(crate) fn pdf_wizard_import(&mut self) -> Result<(), String> {
        let outputs = self.pdf_wizard.outputs()?;
        let file = self.pdf_wizard.tab_label();
        let rows: usize = outputs.iter().map(|(_, df)| df.height()).sum();
        let n_tables = self.pdf_wizard.ticked.len();
        for (label, df) in outputs {
            self.open_in_memory_df_plain(&label, df)?;
        }
        let msg = format!("Imported {rows} rows from {n_tables} table(s) of {file}.pdf.");
        self.shell6.connector_status = Some(msg.clone());
        self.status_message = msg;
        self.pdf_wizard = PdfWizard::default();
        Ok(())
    }

    /// R16b: the marked table opens as a tab; with `save`, its recipe is saved first (in the
    /// pdf_recipes folder of the program's data folder), so later issues are read by it.
    pub(crate) fn pdf_wizard_import_marked(&mut self, save: bool) -> Result<(), String> {
        let scan = self.pdf_wizard.scan.clone().ok_or("Read a PDF first.")?;
        let maker = self.pdf_wizard.maker.as_mut().ok_or("Mark a table first.")?;
        let outputs = maker.outputs(&scan)?;
        let saved = if save { Some(maker.save(&scan, &self.paths.root_dir.join("pdf_recipes"))?) } else { None };
        let rows: usize = outputs.iter().map(|(_, df)| df.height()).sum();
        let what = match outputs.as_slice() {
            [(label, _)] => format!("\"{label}\""),
            many => format!("{} tables", many.len()),
        };
        for (label, df) in outputs {
            self.open_in_memory_df_plain(&label, df)?;
        }
        let msg = match saved.as_deref() {
            Some([p]) => format!("Imported {rows} rows of {what} and saved its recipe as {}. Later issues of this publication are read by it.", p.display()),
            Some(ps) => format!(
                "Imported {rows} rows of {what} and saved the recipe's {} tables in {}. Later issues of this publication are read by it, all tables together.",
                ps.len(),
                ps.first().and_then(|p| p.parent()).map_or(String::new(), |d| d.display().to_string())
            ),
            None => format!("Imported {rows} rows of {what} from {}.pdf (no recipe saved).", scan.issue),
        };
        self.shell6.connector_status = Some(msg.clone());
        self.status_message = msg;
        self.pdf_wizard = PdfWizard::default();
        Ok(())
    }

    /// "Inspect layout" (advanced): every text box of the file with its page and position, as a table.
    pub(crate) fn pdf_wizard_inspect(&mut self) -> Result<(), String> {
        let scan = self.pdf_wizard.scan.clone().ok_or("Read a PDF first.")?;
        let df = text_boxes_to_df(&scan.boxes).map_err(|e| format!("{e:#}"))?;
        let label = format!("{}_layout", scan.issue);
        self.open_in_memory_df_plain(&label, df)?;
        let msg = format!("Opened the layout of {}.pdf: {} text boxes on {} page(s).", scan.issue, scan.boxes.len(), scan.pages);
        self.shell6.connector_status = Some(msg.clone());
        self.status_message = msg;
        self.pdf_wizard = PdfWizard::default();
        Ok(())
    }
}
