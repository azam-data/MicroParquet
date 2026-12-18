//! R16: the PDF import wizard. Four steps: pick the file, the recipe that matched it (with a picture of the page and the
//! table it read marked on it), a preview of the tidy rows, and the import. A file no recipe reads is refused on a screen
//! that names every recipe tried and why; "Inspect layout" (the raw positioned text, for writing a recipe) is an
//! advanced option of that screen and of the recipe step, not a way in of its own.

use std::path::PathBuf;
use std::sync::{mpsc, Arc};

use micro_parquet::pdf_publications::{
    default_recipe_dirs, is_as_is, scan_pdf_publication, text_boxes_to_df, PdfScan, PdfTableRecipe, RecipeOutcome, RecipeRunResult,
};

use micro_parquet::pdf_table_maker::{delete_saved_recipe, list_saved_recipes, rename_saved_recipe, SavedRecipe, TableShape};

use crate::ui::pdf_maker::{grid_preview, TableMaker};

use crate::app::MicroParquetApp;
use crate::ui::theme;

/// Where the wizard is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WizardStep {
    #[default]
    Pick,
    Recipe,
    Preview,
    Import,
    /// R16b: the user marks a table on a page (beside the four steps).
    Mark,
    /// R16c: the user's saved recipes: open in the editor, rename, delete.
    Recipes,
}

impl WizardStep {
    const ALL: [WizardStep; 4] = [WizardStep::Pick, WizardStep::Recipe, WizardStep::Preview, WizardStep::Import];
    fn title(self) -> &'static str {
        match self {
            WizardStep::Pick => "Pick the file",
            WizardStep::Recipe => "Matched recipe",
            WizardStep::Preview => "Preview",
            WizardStep::Import => "Import",
            WizardStep::Mark => "Mark a table",
            WizardStep::Recipes => "Saved recipes",
        }
    }
}

/// The wizard's state, kept on the app.
#[derive(Default)]
pub struct PdfWizard {
    pub open: bool,
    pub step: WizardStep,
    /// The file being read (while the scan runs in the background).
    pub reading: Option<PathBuf>,
    job: Option<mpsc::Receiver<Result<PdfScan, String>>>,
    pub scan: Option<Arc<PdfScan>>,
    /// The recipe ids ticked for import.
    pub ticked: Vec<String>,
    /// The matched table shown on the page preview (index into `scan.matched()`).
    pub focus: usize,
    /// The page shown (one of the focused table's pages).
    pub page: usize,
    pub error: Option<String>,
    /// R16b: "Mark a table" (a table marked by hand on a page).
    pub maker: Option<TableMaker>,
    /// R16c: the saved recipes listed (read when the list is opened).
    pub saved: Vec<SavedRecipe>,
    /// R16c: the recipe being renamed: its file, publication and table name as typed.
    pub renaming: Option<(PathBuf, String, String)>,
    /// R16c: the recipe whose deletion waits for a yes.
    pub deleting: Option<PathBuf>,
    /// R16c: what the last rename or delete did.
    pub notice: Option<String>,
    /// R16c: the step the saved-recipe list goes back to.
    pub list_from: WizardStep,
}

/// What the wizard asks the app to do once the dialog is drawn.
enum WizardAction {
    ChooseFile,
    Close,
    Inspect,
    Import,
    Mark,
    ImportMarked,
    SaveMarked,
    Recipes,
}

impl PdfWizard {
    /// Opens the wizard at step 1.
    pub fn open_fresh(&mut self) {
        *self = PdfWizard { open: true, ..Default::default() };
    }

    /// Opens the wizard on a file: it is read in the background and the wizard moves to step 2 when it is.
    pub fn start(&mut self, path: PathBuf, recipe_dirs: Vec<PathBuf>) {
        *self = PdfWizard { open: true, reading: Some(path.clone()), ..Default::default() };
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(scan_pdf_publication(&path, &recipe_dirs).map_err(|e| format!("{e:#}")));
        });
        self.job = Some(rx);
    }

    /// Reads a file now (tests, and the same path the background job takes).
    pub fn load_now(&mut self, path: PathBuf, recipe_dirs: Vec<PathBuf>) {
        *self = PdfWizard { open: true, ..Default::default() };
        let res = scan_pdf_publication(&path, &recipe_dirs).map_err(|e| format!("{e:#}"));
        self.take(res);
    }

    /// Picks up a finished background read. True when it changed the wizard.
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
                self.scan = Some(Arc::new(scan));
                self.error = None;
                self.step = WizardStep::Recipe;
            }
            Err(e) => {
                self.scan = None;
                self.error = Some(e);
                self.step = WizardStep::Pick;
            }
        }
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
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

    /// "Mark a table": opens the editor on the page shown.
    pub fn start_marking(&mut self) {
        if let Some(scan) = &self.scan {
            self.maker = Some(TableMaker::new(scan, self.page));
            self.step = WizardStep::Mark;
            self.error = None;
        }
    }

    /// The name the imported tab gets: the file's name.
    pub fn tab_label(&self) -> String {
        self.scan.as_ref().map_or_else(|| "pdf_publication".to_string(), |s| s.issue.clone())
    }

    /// Can the wizard go on from its step?
    pub fn can_next(&self) -> bool {
        match self.step {
            WizardStep::Pick => false,
            WizardStep::Recipe | WizardStep::Preview => self.scan.as_ref().is_some_and(|s| !s.matched().is_empty()) && !self.ticked.is_empty(),
            WizardStep::Import | WizardStep::Mark | WizardStep::Recipes => false,
        }
    }

    pub fn next(&mut self) {
        if !self.can_next() {
            return;
        }
        self.step = match self.step {
            WizardStep::Recipe => WizardStep::Preview,
            WizardStep::Preview => WizardStep::Import,
            s => s,
        };
    }

    pub fn back(&mut self) {
        self.step = match self.step {
            WizardStep::Import => WizardStep::Preview,
            WizardStep::Mark if self.maker.as_ref().is_some_and(|m| m.editing.is_some()) => WizardStep::Recipes,
            WizardStep::Preview | WizardStep::Mark => WizardStep::Recipe,
            WizardStep::Recipes => self.list_from,
            _ => WizardStep::Pick,
        };
    }

    /// R16c: the saved-recipe list, read from `dir`.
    pub fn open_recipes(&mut self, dir: &std::path::Path) {
        if self.step != WizardStep::Recipes {
            self.list_from = if self.step == WizardStep::Mark { WizardStep::Recipe } else { self.step };
        }
        self.saved = list_saved_recipes(dir);
        self.renaming = None;
        self.deleting = None;
        self.step = WizardStep::Recipes;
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
        self.step = WizardStep::Mark;
        self.error = None;
        Ok(())
    }

    /// The saved-recipe list.
    fn recipes_ui(&mut self, ui: &mut egui::Ui, dir: &std::path::Path, tk: &theme::Tokens) {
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
                ui.set_width(theme::PDF_RECIPE_LIST_W);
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
                            ui.add(egui::TextEdit::singleline(table).desired_width(theme::PDF_RENAME_W));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Publication");
                            ui.add(egui::TextEdit::singleline(publication).desired_width(theme::PDF_RENAME_W));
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
            if let Err(e) = self.edit_recipe(i) {
                self.notice = Some(e);
            }
        }
    }

    /// Shows one matched table on the preview (its first page).
    pub fn focus_on(&mut self, i: usize) {
        if let Some(scan) = &self.scan {
            if let Some((_, res)) = scan.matched().get(i) {
                self.focus = i;
                self.page = res.matched_pages.first().copied().unwrap_or(1);
            }
        }
    }
}

/// A number as the PDF printed it: thousands separators, the decimals it had. Display only.
fn value_text(v: Option<f64>) -> String {
    let Some(v) = v else { return String::new() };
    let raw = format!("{v}");
    let (sign, body) = raw.strip_prefix('-').map_or(("", raw.as_str()), |b| ("-", b));
    let (int, frac) = body.split_once('.').map_or((body, None), |(i, f)| (i, Some(f)));
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    match frac {
        Some(f) => format!("{sign}{grouped}.{f}"),
        None => format!("{sign}{grouped}"),
    }
}

/// The page with every text box where the PDF puts it, the table's rows marked and its column dividers drawn.
fn page_preview(ui: &mut egui::Ui, scan: &PdfScan, page: usize, table: Option<(&PdfTableRecipe, &RecipeRunResult)>, tk: &theme::Tokens) -> egui::Response {
    let (pw, ph) = scan.page_size(page);
    let (pw, ph) = (pw.max(1.0) as f32, ph.max(1.0) as f32);
    let avail = ui.available_width();
    let scale = (avail / pw).min(theme::PDF_PREVIEW_MAX_H / ph);
    let size = egui::vec2(pw * scale, ph * scale);
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect_filled(rect, 0.0, tk.surface);
    painter.rect_stroke(rect, 0.0, egui::Stroke::new(theme::PDF_PREVIEW_LINE, tk.border));
    let to_screen = |x: f64, y: f64| egui::pos2(rect.left() + x as f32 * scale, rect.top() + (ph - y as f32) * scale);

    if let Some((recipe, res)) = table {
        for region in res.regions.iter().filter(|r| r.page == page) {
            // A marked table (R16b) has no column list: its band is the box it was read from.
            let marked = res.grid.as_ref().map(|g| (g.area.x_min, g.area.x_max));
            let left = recipe.columns.first().map(|c| c.x_min).or(marked.map(|m| m.0)).unwrap_or(0.0);
            let right = recipe.columns.last().map(|c| c.x_max).or(marked.map(|m| m.1)).unwrap_or(0.0);
            let top = to_screen(left, region.y_top + theme::PDF_ROW_ABOVE_PT);
            let bottom = to_screen(right, region.y_bottom - theme::PDF_ROW_BELOW_PT);
            let band = egui::Rect::from_two_pos(top, bottom);
            painter.rect_filled(band, 0.0, tk.accent_soft);
            painter.rect_stroke(band, 0.0, egui::Stroke::new(theme::PDF_PREVIEW_STROKE, tk.accent));
            for col in recipe.columns.iter().skip(1) {
                let x = to_screen(col.x_min, 0.0).x;
                painter.line_segment([egui::pos2(x, band.top()), egui::pos2(x, band.bottom())], egui::Stroke::new(theme::PDF_PREVIEW_LINE, tk.accent));
            }
        }
    }
    crate::ui::pdf_maker::paint_page_content(&painter, scan, page, rect, scale, ph, tk);
    resp
}

impl MicroParquetApp {
    /// Home's "Open PDF publication": the wizard at step 1.
    pub(crate) fn open_pdf_wizard(&mut self) {
        self.pdf_wizard.open_fresh();
    }

    /// A PDF opened or dropped: the wizard reads it.
    pub(crate) fn open_pdf_wizard_on(&mut self, path: PathBuf) {
        let dirs = default_recipe_dirs(Some(&self.paths.root_dir));
        self.pdf_wizard.start(path, dirs);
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

    pub(crate) fn render_pdf_wizard(&mut self, ctx: &egui::Context) {
        if self.pdf_wizard.poll() {
            ctx.request_repaint();
        }
        if !self.pdf_wizard.open {
            return;
        }
        if self.pdf_wizard.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(theme::PDF_WIZARD_POLL_MS));
        }
        let tk = *theme::tokens(self.dark_mode);
        let recipe_dirs = default_recipe_dirs(Some(&self.paths.root_dir));
        let user_dir = self.paths.root_dir.join("pdf_recipes");
        let preview_rows = if matches!(self.pdf_wizard.step, WizardStep::Preview | WizardStep::Import) && self.pdf_wizard.ticks_long() { self.pdf_wizard.tidy() } else { Err(String::new()) };
        let outputs_ok = !matches!(self.pdf_wizard.step, WizardStep::Import) || self.pdf_wizard.outputs().is_ok();
        let mut action: Option<WizardAction> = None;
        let w = &mut self.pdf_wizard;
        theme::modal("Import a PDF publication").default_width(theme::DIALOG_W_PDF_WIZARD).fill_height().show(ctx, |d| {
            d.header(|ui| {
                ui.horizontal_wrapped(|ui| {
                    if matches!(w.step, WizardStep::Mark | WizardStep::Recipes) {
                        ui.label(egui::RichText::new(w.step.title()).strong().color(tk.accent));
                        return;
                    }
                    for (i, s) in WizardStep::ALL.iter().enumerate() {
                        let text = format!("{}  {}", i + 1, s.title());
                        let rich = if *s == w.step {
                            egui::RichText::new(text).strong().color(tk.accent)
                        } else {
                            egui::RichText::new(text).color(tk.muted)
                        };
                        ui.label(rich);
                        if i + 1 < WizardStep::ALL.len() {
                            ui.label(egui::RichText::new("\u{203A}").color(tk.muted));
                        }
                    }
                });
            });
            let page_h = d.body_max_h() - theme::PDF_MARK_CHROME_H;
            d.body_scroll(|ui| match w.step {
                WizardStep::Pick => {
                    ui.add(egui::Label::new("Choose a Bangladesh Bank publication saved as PDF. Every saved recipe is tried on it; a table is imported only when its recipe reads it exactly, so a changed layout is refused, never guessed.").wrap());
                    ui.add_space(theme::SPACE_S);
                    if let Some(p) = &w.reading {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(format!("Reading {}\u{2026}", p.display()));
                        });
                    }
                    if let Some(e) = &w.error {
                        theme::error_label(ui, e);
                    }
                    ui.add_space(theme::SPACE_S);
                    ui.label(egui::RichText::new("Recipes are read from:").color(tk.muted));
                    if recipe_dirs.is_empty() {
                        theme::warning_label(ui, "No recipe folder was found next to the program. Add the pdf_recipes folder from the release zip.");
                    }
                    for dir in &recipe_dirs {
                        ui.label(egui::RichText::new(dir.display().to_string()).color(tk.muted));
                    }
                }
                WizardStep::Recipe => {
                    let Some(scan) = w.scan.clone() else { return };
                    let matched = scan.matched();
                    let file = scan.path.file_name().and_then(|n| n.to_str()).unwrap_or("the file").to_string();
                    if matched.is_empty() {
                        theme::error_label(ui, &format!("No recipe matched {file}. Nothing was imported."));
                        ui.add_space(theme::SPACE_S);
                        ui.label(format!("{} recipe(s) were tried:", scan.trials.len()));
                        for line in scan.refusal_lines() {
                            ui.add(egui::Label::new(format!("\u{2022} {line}")).wrap());
                        }
                        if scan.trials.is_empty() {
                            theme::warning_label(ui, "No recipe was found in the recipe folders.");
                        }
                        ui.add_space(theme::SPACE_S);
                        ui.add(egui::Label::new(egui::RichText::new("To read it, mark the table yourself: \"Mark a table\" lets you pick the page, draw a box round the table and import it as it is, once or with a recipe saved for later issues.").color(tk.muted)).wrap());
                        return;
                    }
                    ui.label(format!("{file}: {} page(s). {} table(s) matched a recipe.", scan.pages, matched.len()));
                    ui.add_space(theme::SPACE_S);
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_width(theme::PDF_TABLE_LIST_W);
                            let mut focus_to = None;
                            for (i, (recipe, res)) in matched.iter().enumerate() {
                                let mut on = w.ticked.contains(&recipe.id);
                                if ui.checkbox(&mut on, recipe.table_name.as_str()).changed() {
                                    if on {
                                        w.ticked.push(recipe.id.clone());
                                    } else {
                                        w.ticked.retain(|x| x != &recipe.id);
                                    }
                                }
                                let pages = res.matched_pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
                                let line = format!("{} rows \u{00B7} page {pages} \u{00B7} {}", res.observations.len(), recipe.unit);
                                if ui.selectable_label(w.focus == i, egui::RichText::new(line).color(tk.muted)).on_hover_text("Show this table on the page").clicked() {
                                    focus_to = Some(i);
                                }
                                ui.add_space(theme::SPACE_XS);
                            }
                            if let Some(i) = focus_to {
                                w.focus_on(i);
                            }
                            let changed: Vec<String> = scan
                                .trials
                                .iter()
                                .filter_map(|t| match &t.outcome {
                                    RecipeOutcome::LayoutChanged(m) => Some(format!("{}: {m}", t.recipe.table_name)),
                                    _ => None,
                                })
                                .collect();
                            for m in changed {
                                theme::warning_label(ui, &format!("Not imported. {m}"));
                            }
                            if w.ticked.is_empty() {
                                theme::error_label(ui, "Tick at least one table to import.");
                            }
                        });
                        ui.vertical(|ui| {
                            let table = matched.get(w.focus).copied();
                            if let Some((_, res)) = table {
                                if res.matched_pages.len() > 1 {
                                    ui.horizontal(|ui| {
                                        for p in &res.matched_pages {
                                            ui.selectable_value(&mut w.page, *p, format!("Page {p}"));
                                        }
                                    });
                                }
                            }
                            let page = w.page;
                            page_preview(ui, &scan, page, table, &tk).on_hover_text(format!("Page {page}. The marked band is the rows the recipe read; the lines are its column dividers."));
                        });
                    });
                }
                WizardStep::Preview if !w.ticks_long() => {
                    if let Some(scan) = w.scan.clone() {
                        for (r, res) in scan.matched().into_iter().filter(|(r, _)| w.ticked.contains(&r.id)) {
                            ui.label(egui::RichText::new(r.table_name.as_str()).strong());
                            if let Some(g) = &res.grid {
                                grid_preview(ui, g, &tk);
                            }
                            ui.add_space(theme::SPACE_S);
                        }
                    }
                }
                WizardStep::Preview => match &preview_rows {
                    Ok(df) => {
                        ui.label(format!("{} rows in long format: one row per number, with its indicator, breakdown, period, unit and status. Blank values were printed as \"---\" or \"NA\" in the PDF; they stay blank, never 0.", df.height()));
                        ui.add_space(theme::SPACE_S);
                        let col = |name: &str| df.column(name).ok().and_then(|c| c.str().ok().cloned());
                        let (ind, brk, per, unit, st) = (col("indicator"), col("breakdown"), col("period"), col("unit"), col("status"));
                        let vals = df.column("value").ok().and_then(|c| c.f64().ok().cloned());
                        let pages = df.column("page").ok().and_then(|c| c.cast(&polars::prelude::DataType::UInt64).ok()).and_then(|c| c.u64().ok().cloned());
                        egui::Grid::new("pdf_wizard_preview").striped(true).show(ui, |ui| {
                            for h in ["Indicator", "Breakdown", "Period", "Value", "Unit", "Status", "Page"] {
                                ui.label(egui::RichText::new(h).strong());
                            }
                            ui.end_row();
                            let s = |c: &Option<polars::prelude::StringChunked>, i: usize| c.as_ref().and_then(|c| c.get(i)).unwrap_or("").to_string();
                            for i in 0..df.height().min(theme::PDF_PREVIEW_ROWS) {
                                ui.label(s(&ind, i));
                                ui.label(s(&brk, i));
                                ui.label(s(&per, i));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(value_text(vals.as_ref().and_then(|v| v.get(i))));
                                });
                                ui.label(s(&unit, i));
                                ui.label(s(&st, i));
                                ui.label(pages.as_ref().and_then(|p| p.get(i)).map(|p| p.to_string()).unwrap_or_default());
                                ui.end_row();
                            }
                        });
                        if df.height() > theme::PDF_PREVIEW_ROWS {
                            ui.label(egui::RichText::new(format!("The first {} of {} rows are shown; all of them are imported.", theme::PDF_PREVIEW_ROWS, df.height())).color(tk.muted));
                        }
                    }
                    Err(e) => theme::error_label(ui, e),
                },
                WizardStep::Mark => {
                    if let (Some(scan), Some(m)) = (w.scan.clone(), w.maker.as_mut()) {
                        m.view_h = page_h;
                        m.ui(ui, &scan, &tk);
                    }
                    if let Some(e) = &w.error {
                        theme::error_label(ui, e);
                    }
                }
                WizardStep::Recipes => w.recipes_ui(ui, &user_dir, &tk),
                WizardStep::Import => {
                    let scan = w.scan.clone();
                    let outs = w.outputs();
                    let n: usize = outs.as_ref().map_or(0, |o| o.iter().map(|(_, df)| df.height()).sum());
                    let names = outs.as_ref().map_or(String::new(), |o| o.iter().map(|(l, _)| format!("\"{l}\"")).collect::<Vec<_>>().join(", "));
                    ui.label(format!("{n} rows from {} table(s) open as new tab(s): {names}.", w.ticked.len()));
                    if let Some(scan) = scan {
                        for (r, res) in scan.matched().into_iter().filter(|(r, _)| w.ticked.contains(&r.id)) {
                            let rows = res.grid.as_ref().filter(|_| is_as_is(r)).map_or(res.observations.len(), |g| g.rows.len());
                            ui.label(egui::RichText::new(format!("\u{2022} {} ({}): {rows} rows, {}", r.table_name, r.publication, r.unit)).color(tk.muted));
                        }
                    }
                    ui.add_space(theme::SPACE_S);
                    if let Some(e) = &w.error {
                        theme::error_label(ui, e);
                    }
                    ui.add(egui::Label::new(egui::RichText::new("The issue column holds the file's name, so issues imported later can be told apart.").color(tk.muted)).wrap());
                }
            });
            d.footer(|ui| {
                ui.horizontal_wrapped(|ui| {
                    match w.step {
                        WizardStep::Pick => {
                            let pick = ui.add_enabled_ui(!w.busy(), |ui| theme::primary_button(ui, "Choose a PDF\u{2026}")).inner;
                            if pick.clicked() {
                                action = Some(WizardAction::ChooseFile);
                            }
                            if ui.button("Saved recipes\u{2026}").on_hover_text("Rename or delete the recipes you saved").clicked() {
                                action = Some(WizardAction::Recipes);
                            }
                        }
                        WizardStep::Recipes => {
                            if ui.button("Back").clicked() {
                                w.back();
                            }
                        }
                        WizardStep::Recipe | WizardStep::Preview => {
                            if ui.button("Back").clicked() {
                                w.back();
                            }
                            let none = w.scan.as_ref().is_some_and(|s| s.matched().is_empty());
                            if none {
                                if w.step == WizardStep::Recipe && theme::primary_button(ui, "Mark a table\u{2026}").clicked() {
                                    action = Some(WizardAction::Mark);
                                }
                                if ui.button("Choose another PDF\u{2026}").clicked() {
                                    action = Some(WizardAction::ChooseFile);
                                }
                            } else {
                                let next = ui.add_enabled_ui(w.can_next(), |ui| theme::primary_button(ui, "Next")).inner;
                                if next.clicked() {
                                    w.next();
                                }
                            }
                            if w.step == WizardStep::Recipe && !none && ui.button("Mark a table\u{2026}").on_hover_text("Pick a page and draw a box round a table to import it as it is, once or with a recipe saved for later issues").clicked() {
                                action = Some(WizardAction::Mark);
                            }
                            if w.step == WizardStep::Recipe && ui.button("Saved recipes\u{2026}").on_hover_text("Open a saved recipe in the editor on this file, rename it or delete it").clicked() {
                                action = Some(WizardAction::Recipes);
                            }
                            if w.step == WizardStep::Recipe
                                && ui.button("Inspect layout (advanced)").on_hover_text("Opens every piece of text in the file with its page and position, as a table: what a new recipe is written from. Nothing is imported.").clicked()
                            {
                                action = Some(WizardAction::Inspect);
                            }
                        }
                        WizardStep::Mark => {
                            if ui.button("Back").clicked() {
                                w.back();
                            }
                            let ready = w.maker.as_ref().is_some_and(|m| matches!(m.preview, Some(Ok(_))) || (m.sentence_mode && !m.recipe.sentences.is_empty()));
                            let n = w.maker.as_ref().map_or(1, |m| m.table_count());
                            let once_label = if n == 1 { "Import this table once".to_string() } else { format!("Import these {n} tables once") };
                            let once = ui.add_enabled_ui(ready, |ui| theme::primary_button(ui, &once_label)).inner;
                            if once.on_hover_text("Opens the tables as tabs; no recipe is saved").clicked() {
                                action = Some(WizardAction::ImportMarked);
                            }
                            let save_label = if n == 1 { "Save recipe and import".to_string() } else { format!("Save recipe ({n} tables) and import") };
                            let save = ui.add_enabled(ready, egui::Button::new(save_label));
                            if save.on_hover_text("Saves a recipe so later issues of this publication are read by themselves, then opens the table as a tab").clicked() {
                                action = Some(WizardAction::SaveMarked);
                            }
                        }
                        WizardStep::Import => {
                            if ui.button("Back").clicked() {
                                w.back();
                            }
                            let ok = outputs_ok;
                            let go = ui.add_enabled_ui(ok, |ui| theme::primary_button(ui, "Import")).inner;
                            if go.clicked() {
                                action = Some(WizardAction::Import);
                            }
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        action = Some(WizardAction::Close);
                    }
                });
            });
        });
        if matches!(w.step, WizardStep::Mark) {
            if let (Some(scan), Some(m)) = (w.scan.clone(), w.maker.as_mut()) {
                m.popout(ctx, &scan, &tk);
            }
        }
        match action {
            Some(WizardAction::Close) => self.pdf_wizard = PdfWizard::default(),
            Some(WizardAction::ChooseFile) => {
                #[cfg(not(test))]
                if let Some(p) = rfd::FileDialog::new().add_filter("PDF publication", &["pdf"]).pick_file() {
                    self.open_pdf_wizard_on(p);
                }
            }
            Some(WizardAction::Mark) => self.pdf_wizard.start_marking(),
            Some(WizardAction::Recipes) => {
                self.pdf_wizard.notice = None;
                self.pdf_wizard.open_recipes(&self.paths.root_dir.join("pdf_recipes"));
            }
            Some(WizardAction::ImportMarked) | Some(WizardAction::SaveMarked) => {
                let save = matches!(action, Some(WizardAction::SaveMarked));
                if let Err(e) = self.pdf_wizard_import_marked(save) {
                    self.pdf_wizard.error = Some(e.clone());
                    self.status_message = format!("Could not import the table: {e}");
                }
            }
            Some(WizardAction::Inspect) => {
                if let Err(e) = self.pdf_wizard_inspect() {
                    self.pdf_wizard.error = Some(e);
                }
            }
            Some(WizardAction::Import) => {
                if let Err(e) = self.pdf_wizard_import() {
                    self.pdf_wizard.error = Some(e.clone());
                    self.status_message = format!("Could not import the PDF: {e}");
                }
            }
            None => {}
        }
    }
}
