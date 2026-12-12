//! R16b: "Mark a table" in the PDF import wizard. The user picks a page, draws a box round a table,
//! and the app suggests the heading lines and column dividers (from the gaps the rows leave). The
//! dividers can be dragged, added with a click and taken out by dragging them off the box; rules
//! are ticked; the table underneath updates as things change. The table is imported once, or saved
//! as a recipe so the next issue of the publication is read by itself (or refused if its layout
//! changed). The reading itself is `micro_parquet::pdf_table_maker`.
//!
//! R16c: the page zooms, the box's edges have handles, columns can be renamed, the columns of
//! numbers can follow the headings, a table can go on to the next page or be read on every page
//! that has the anchor words, and a saved recipe can be opened here again.

use std::path::PathBuf;

use micro_parquet::pdf_publications::{PdfScan, PdfTableRecipe};
use micro_parquet::pdf_table_maker::{
    bands, blank_recipe, finalize, grid_observations, grid_to_df, lines_in, pick_anchors_for, preview, read_recipe, recipe_id, row_edit_at,
    save_recipe_over, suggest, title_year_needle, BoxTable, ColumnKind, MarkedArea, RowEditKind, TableGrid, TableShape,
};

use crate::ui::theme;

/// What a drag on the page does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MakerTool {
    #[default]
    DrawBox,
    Dividers,
    /// R20: the rows the app read, numbered on the page: a click splits or joins them, a right-click leaves one out.
    Rows,
}

/// R20: where a click on the page lands among the rows read (PDF points).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RowHit {
    /// On the line between two rows: the lower row's top line (joining it to the row above).
    Between(f64),
    /// Between two printed lines read as one row: the lower line (it starts a row of its own).
    Inside(f64),
    /// On a row: its top line (leaving it out, or putting it back).
    Row(f64),
}

/// R20: one row of the table as the page picture draws it: its top and lowest baselines, whether it is left out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowBand {
    pub top: f64,
    pub low: f64,
    pub left_out: bool,
}

/// An edge of the box, dragged by its handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

/// The "Mark a table" state.
#[derive(Debug, Clone)]
pub struct TableMaker {
    pub page: usize,
    /// The recipe being made: `box_table` is set once a box is drawn.
    pub recipe: PdfTableRecipe,
    pub tool: MakerTool,
    /// Where a box drag started (PDF points).
    drag_from: Option<(f64, f64)>,
    drag_to: Option<(f64, f64)>,
    /// The divider being dragged.
    drag_divider: Option<usize>,
    /// Anchor words, one per line in the box ("; " between them).
    pub anchors_text: String,
    /// Section-heading words for wrapped names ("Banks").
    pub headings_text: String,
    pub year_from_title: bool,
    /// The table as read with the current marking (or why it cannot be read).
    pub preview: Option<Result<TableGrid, String>>,
    preview_key: String,
    pub message: Option<String>,
    /// R16c: how far the page is zoomed (1 = the whole page fits).
    pub zoom: f32,
    /// R16c: 0 while marking the box on the page the table starts on, 1 for its rest on the next page.
    pub part: usize,
    /// R16c: the edge being dragged.
    drag_edge: Option<Edge>,
    /// R16c: the saved recipe being edited (its file); saving writes it again.
    pub editing: Option<PathBuf>,
}

impl TableMaker {
    pub fn new(scan: &PdfScan, page: usize) -> Self {
        let mut recipe = blank_recipe();
        recipe.publication = scan.issue.clone();
        TableMaker {
            page: page.clamp(1, scan.pages.max(1)),
            recipe,
            tool: MakerTool::DrawBox,
            drag_from: None,
            drag_to: None,
            drag_divider: None,
            anchors_text: String::new(),
            headings_text: String::new(),
            year_from_title: false,
            preview: None,
            preview_key: String::new(),
            message: None,
            zoom: 1.0,
            part: 0,
            drag_edge: None,
            editing: None,
        }
    }

    /// R16c: a saved recipe opened in the editor on this file. The box is put where the recipe
    /// finds the table; when it does not read this file, where it was made, with the reason shown.
    pub fn from_saved(scan: &PdfScan, recipe: PdfTableRecipe, path: PathBuf) -> Self {
        let mut m = TableMaker::new(scan, 1);
        m.anchors_text = recipe.anchors.join("; ");
        m.headings_text = recipe.rules.heading_keywords.join(", ");
        m.year_from_title = recipe.rules.year_from_title.is_some();
        m.editing = Some(path);
        m.tool = MakerTool::Dividers;
        let mut recipe = recipe;
        match read_recipe(&recipe, &scan.boxes) {
            Ok(g) => {
                let area = MarkedArea { page: g.page, ..g.area };
                let (h, d) = suggest(&scan.boxes, &area, recipe.row_tolerance, &recipe.rules.missing_tokens);
                if let Some(bt) = recipe.box_table.as_mut() {
                    bt.area = area;
                    if bt.follow_headings {
                        bt.header_lines = h;
                        bt.dividers = d;
                    }
                }
                m.page = g.page;
            }
            Err(e) => {
                m.page = recipe.box_table.as_ref().map_or(1, |b| b.area.page).clamp(1, scan.pages.max(1));
                m.message = Some(format!("This file does not read with the recipe as saved: {e:#}. The box is shown where it was made."));
            }
        }
        if let Some(bt) = recipe.box_table.as_mut() {
            bt.area.page = m.page;
        }
        m.recipe = recipe;
        m
    }

    /// The page drawn: the one the table starts on, or the next one while marking its rest.
    pub fn shown_page(&self) -> usize {
        match (&self.recipe.box_table, self.part) {
            (Some(bt), 1) => bt.area.page + 1,
            _ => self.page,
        }
    }

    /// The box being adjusted: the table's, or its rest on the next page.
    fn active_area(&self) -> Option<MarkedArea> {
        let bt = self.recipe.box_table.as_ref()?;
        if self.part == 1 {
            bt.next_area
        } else {
            Some(bt.area)
        }
    }

    fn set_active_area(&mut self, a: MarkedArea) {
        let part = self.part;
        if let Some(bt) = self.recipe.box_table.as_mut() {
            if part == 1 {
                bt.next_area = Some(a);
            } else {
                bt.area = a;
            }
        }
    }

    /// R16c: reads every page with the anchor words, or only the page marked.
    pub fn set_every_page(&mut self, scan: &PdfScan, on: bool) {
        let tol = self.recipe.row_tolerance;
        let Some(bt) = self.recipe.box_table.as_mut() else { return };
        bt.every_page = on;
        if on {
            bt.next_area = None;
            self.part = 0;
        }
        let area = bt.area;
        match pick_anchors_for(&scan.boxes, &area, tol, on) {
            Ok(a) => {
                self.anchors_text = a.join("; ");
                self.message = None;
            }
            Err(e) => self.message = Some(format!("{e:#}")),
        }
    }

    /// A box drawn (PDF points): the app's suggestion for its headings and dividers, and the anchor
    /// words for its page.
    pub fn set_area(&mut self, scan: &PdfScan, area: MarkedArea) {
        if self.part == 1 {
            // The rest of the table on the next page: the column lines stay as they are.
            if let Some(bt) = self.recipe.box_table.as_mut() {
                bt.next_area = Some(area);
            }
            self.tool = MakerTool::Dividers;
            return;
        }
        let tol = self.recipe.row_tolerance;
        let (header_lines, dividers) = suggest(&scan.boxes, &area, tol, &self.recipe.rules.missing_tokens);
        let old = self.recipe.box_table.take();
        let mut bt = BoxTable::new(area, header_lines, dividers, old.as_ref().map(|b| b.shape).unwrap_or_default());
        if let Some(o) = &old {
            bt.follow_headings = o.follow_headings;
            bt.every_page = o.every_page;
            bt.next_area = o.next_area.filter(|n| n.page == area.page + 1);
        }
        let every = bt.every_page;
        self.recipe.box_table = Some(bt);
        match pick_anchors_for(&scan.boxes, &area, tol, every) {
            Ok(a) => {
                self.anchors_text = a.join("; ");
                self.message = None;
            }
            Err(e) => {
                self.anchors_text.clear();
                self.message = Some(format!("{e:#}"));
            }
        }
        self.refresh_year(scan);
        self.tool = MakerTool::Dividers;
    }

    fn refresh_year(&mut self, scan: &PdfScan) {
        self.recipe.rules.year_from_title = match (&self.recipe.box_table, self.year_from_title) {
            (Some(bt), true) => title_year_needle(&scan.boxes, &bt.area, self.recipe.row_tolerance),
            _ => None,
        };
    }

    /// R20: the rows read on the page shown (and the ones left out), top to bottom.
    pub fn row_bands(&self) -> Vec<RowBand> {
        let page = self.shown_page();
        let Some(Ok(g)) = &self.preview else { return Vec::new() };
        let mut out: Vec<RowBand> = g
            .row_y
            .iter()
            .enumerate()
            .filter(|(i, _)| g.row_page.get(*i).copied().unwrap_or(g.page) == page)
            .map(|(i, top)| RowBand { top: *top, low: g.row_bottom.get(i).copied().unwrap_or(*top), left_out: false })
            .collect();
        out.extend(g.left_out.iter().filter(|(p, _, _)| *p == page).map(|(_, top, low)| RowBand { top: *top, low: *low, left_out: true }));
        out.sort_by(|a, b| b.top.partial_cmp(&a.top).unwrap_or(std::cmp::Ordering::Equal));
        out
    }

    /// R20: what a click at `y` (PDF points) on the page picture would change. `grab` is how near a line counts (points).
    /// `leave_out`: a right-click, which always means the row under the pointer.
    pub fn row_hit(&self, scan: &PdfScan, y: f64, grab: f64, leave_out: bool) -> Option<RowHit> {
        let area = self.active_area()?;
        if y < area.y_bottom || y > area.y_top {
            return None;
        }
        let bands = self.row_bands();
        let band_at = |y: f64| bands.iter().find(|b| y <= b.top + theme::PDF_ROW_ABOVE_PT && y >= b.low - theme::PDF_ROW_BELOW_PT).copied();
        if leave_out {
            return band_at(y).map(|b| RowHit::Row(b.top));
        }
        // the line between two rows
        for w in bands.windows(2) {
            let mid = (w[0].low - theme::PDF_ROW_BELOW_PT + w[1].top + theme::PDF_ROW_ABOVE_PT) / 2.0;
            if (y - mid).abs() <= grab && !w[0].left_out && !w[1].left_out {
                return Some(RowHit::Between(w[1].top));
            }
        }
        let band = band_at(y)?;
        if !band.left_out {
            // the printed lines of the row: a click between two of them splits the row there
            let tol = self.recipe.row_tolerance;
            let lines: Vec<f64> = lines_in(&scan.boxes, &area, tol).iter().map(|l| l[0].y).filter(|ly| *ly <= band.top + tol && *ly >= band.low - tol).collect();
            for w in lines.windows(2) {
                if y < w[0] && y >= w[1] {
                    return Some(RowHit::Inside(w[1]));
                }
            }
        }
        Some(RowHit::Row(band.top))
    }

    /// R20: a click on the rows: joins two rows, splits one, or (`leave_out`) leaves one out or puts it back. A change that
    /// undoes an earlier one takes that one back instead.
    pub fn row_click(&mut self, scan: &PdfScan, hit: RowHit, leave_out: bool) {
        let near = theme::PDF_ROW_EDIT_NEAR_PT;
        let page = self.shown_page();
        let part = self.part;
        let Some(bt) = self.recipe.box_table.as_mut() else { return };
        let (kind, y, undoes) = match (hit, leave_out) {
            (RowHit::Row(y), true) => (RowEditKind::Skip, y, RowEditKind::Skip),
            (RowHit::Between(y), false) => (RowEditKind::Join, y, RowEditKind::Split),
            (RowHit::Inside(y), false) => (RowEditKind::Split, y, RowEditKind::Join),
            _ => return,
        };
        if let Some(i) = bt.row_edits.iter().position(|e| e.part == part && e.kind == undoes && (e.y - y).abs() <= near) {
            bt.row_edits.remove(i);
        } else {
            bt.row_edits.push(row_edit_at(&scan.boxes, page, y, kind, part));
        }
    }

    /// The recipe with the editor's text fields applied.
    pub fn built(&self) -> PdfTableRecipe {
        let mut r = self.recipe.clone();
        r.anchors = self.anchors_text.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        r.rules.heading_keywords = self.headings_text.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        r.id = recipe_id(&r.publication, &r.table_name);
        r
    }

    /// Reads the table again when the marking changed.
    pub fn refresh(&mut self, scan: &PdfScan) {
        let r = self.built();
        let key = serde_json::to_string(&r).unwrap_or_default();
        if key == self.preview_key && self.preview.is_some() {
            return;
        }
        self.preview_key = key;
        self.preview = r.box_table.as_ref().map(|_| preview(&r, &scan.boxes).map_err(|e| format!("{e:#}")));
    }

    /// The data tab of the marked table (as it is, or in long format) and its name.
    pub fn output(&mut self, scan: &PdfScan) -> Result<(String, polars::prelude::DataFrame), String> {
        self.refresh(scan);
        let r = self.built();
        let grid = match &self.preview {
            Some(Ok(g)) => g.clone(),
            Some(Err(e)) => return Err(e.clone()),
            None => return Err("Draw a box round the table on the page first.".into()),
        };
        let label = if r.table_name.trim().is_empty() { format!("{} page {}", scan.issue, grid.page) } else { r.table_name.trim().to_string() };
        let shape = r.box_table.as_ref().map(|b| b.shape).unwrap_or_default();
        let df = match shape {
            TableShape::AsIs => grid_to_df(&grid, &r.rules.missing_tokens),
            TableShape::Long => grid_observations(&r, &grid, &scan.issue).and_then(|o| micro_parquet::pdf_publications::observations_to_df(&o)),
        }
        .map_err(|e| format!("{e:#}"))?;
        Ok((label, df))
    }

    /// Saves the recipe to `dir` after checking it reads this file back exactly.
    pub fn save(&mut self, scan: &PdfScan, dir: &std::path::Path) -> Result<PathBuf, String> {
        let r = self.built();
        if r.table_name.trim().is_empty() {
            return Err("Give the table a name before saving the recipe.".into());
        }
        if r.publication.trim().is_empty() {
            return Err("Give the publication a name before saving the recipe.".into());
        }
        let done = finalize(&r, &scan.boxes).map_err(|e| format!("{e:#}"))?;
        let replaces = self.editing.as_deref().filter(|p| p.parent() == Some(dir));
        save_recipe_over(dir, &done, replaces).map_err(|e| format!("{e:#}"))
    }

    /// The editor: controls on the left, the page on the right, the table underneath.
    pub fn ui(&mut self, ui: &mut egui::Ui, scan: &PdfScan, tk: &theme::Tokens) {
        self.refresh(scan);
        ui.add(egui::Label::new("Draw a box round the table. Then drag a column line to move it, click inside the box to add one, or drag it off the box to take it out. Drag the handles on the box's edges to move them.").wrap());
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(theme::PDF_TABLE_LIST_W);
                egui::ScrollArea::vertical().id_salt("pdf_maker_controls").max_height(theme::PDF_MARK_VIEW_H + theme::SPACE_L * 2.0).auto_shrink([false, true]).show(ui, |ui| {
                    self.controls(ui, scan, tk);
                });
            });
            ui.vertical(|ui| {
                self.zoom_row(ui);
                self.page_ui(ui, scan, tk);
            });
        });
        ui.add_space(theme::SPACE_S);
        self.refresh(scan);
        match &self.preview {
            Some(Ok(grid)) => grid_preview(ui, grid, tk),
            Some(Err(e)) => theme::error_label(ui, e),
            None => {}
        }
    }

    fn zoom_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.add_enabled(self.zoom > 1.0, egui::Button::new("\u{2212}")).on_hover_text("Zoom out").clicked() {
                self.zoom = (self.zoom / theme::PDF_ZOOM_STEP).max(1.0);
            }
            ui.label(format!("{} %", (f64::from(self.zoom) * theme::PDF_ZOOM_PERCENT).round() as i64)).on_hover_text("100 % fits the whole page");
            if ui.add_enabled(self.zoom < theme::PDF_ZOOM_MAX, egui::Button::new("+")).on_hover_text("Zoom in").clicked() {
                self.zoom = (self.zoom * theme::PDF_ZOOM_STEP).min(theme::PDF_ZOOM_MAX);
            }
            if ui.add_enabled(self.zoom > 1.0, egui::Button::new("Fit page")).clicked() {
                self.zoom = 1.0;
            }
            if self.part == 1 {
                ui.label(egui::RichText::new(format!("Page {}: the rest of the table", self.shown_page())).strong());
            }
        });
    }

    fn controls(&mut self, ui: &mut egui::Ui, scan: &PdfScan, tk: &theme::Tokens) {
        ui.add_enabled_ui(self.part == 0, |ui| {
            ui.horizontal(|ui| {
                let mut page = self.page;
                if ui.add_enabled(page > 1, egui::Button::new("\u{2039}")).on_hover_text("Previous page").clicked() {
                    page -= 1;
                }
                ui.label(format!("Page {page} of {}", scan.pages));
                if ui.add_enabled(page < scan.pages, egui::Button::new("\u{203A}")).on_hover_text("Next page").clicked() {
                    page += 1;
                }
                if page != self.page {
                    self.page = page;
                    self.recipe.box_table = None;
                    self.tool = MakerTool::DrawBox;
                    self.preview = None;
                }
            });
        });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tool, MakerTool::DrawBox, "Draw the box");
            ui.add_enabled_ui(self.active_area().is_some(), |ui| {
                ui.selectable_value(&mut self.tool, MakerTool::Dividers, "Lines and edges");
                ui.selectable_value(&mut self.tool, MakerTool::Rows, "Rows");
            });
        });
        if self.recipe.box_table.is_none() {
            ui.label(egui::RichText::new("Drag on the page to draw a box round the table, headings included.").color(tk.muted));
            return;
        }
        match &self.preview {
            Some(Ok(g)) => {
                let n_num = g.kinds.iter().filter(|k| **k == ColumnKind::Number).count();
                let pages = if g.row_page.iter().any(|p| *p != g.page) {
                    let mut ps = g.row_page.clone();
                    ps.dedup();
                    ps.sort_unstable();
                    ps.dedup();
                    format!(" from {} pages", ps.len())
                } else {
                    String::new()
                };
                ui.label(egui::RichText::new(format!("{} rows \u{00D7} {} columns ({n_num} of numbers){pages}", g.rows.len(), g.headings.len())).color(tk.success));
            }
            Some(Err(_)) => {
                ui.label(egui::RichText::new("The box does not read as a table (see below).").color(tk.danger));
            }
            None => {}
        }
        let Some(bt) = self.recipe.box_table.as_mut() else { return };
        ui.add_space(theme::SPACE_XS);
        ui.horizontal(|ui| {
            ui.label("Heading lines");
            ui.add(egui::DragValue::new(&mut bt.header_lines).range(0..=theme::PDF_MAX_HEADING_LINES));
        });
        ui.label(egui::RichText::new(format!("{} columns", bt.dividers.len() + 1)).color(tk.muted));
        // R20: the rows, like the columns: numbered on the page, and the changes made to them
        ui.horizontal(|ui| {
            ui.label("Lines this close are one row");
            ui.add(egui::DragValue::new(&mut self.recipe.row_tolerance).range(theme::PDF_ROW_TOL_MIN..=theme::PDF_ROW_TOL_MAX).speed(theme::PDF_ROW_TOL_STEP).suffix(" pt"))
                .on_hover_text("Printed lines whose baselines are this close (in points) are read as one row. Lower it when two rows were read as one; raise it when one row was split.");
        });
        if self.tool == MakerTool::Rows {
            ui.label(egui::RichText::new("Rows: click the line between two rows to join them, click between two lines of one row to split it, right-click a row to leave it out (or put it back).").color(tk.muted));
        }
        if !bt.row_edits.is_empty() {
            let mut take: Option<usize> = None;
            egui::CollapsingHeader::new(format!("Row changes ({})", bt.row_edits.len())).id_salt("pdf_maker_row_edits").default_open(true).show(ui, |ui| {
                for (i, e) in bt.row_edits.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.small_button("\u{00D7}").on_hover_text("Take this change back").clicked() {
                            take = Some(i);
                        }
                        let what = match e.kind {
                            RowEditKind::Split => "New row at",
                            RowEditKind::Join => "Joined to the row above:",
                            RowEditKind::Skip => "Left out:",
                        };
                        let line = if e.text.is_empty() { "a line of numbers".to_string() } else { format!("\"{}\"", e.text) };
                        ui.label(format!("{what} {line}"));
                    });
                }
            });
            if let Some(i) = take {
                bt.row_edits.remove(i);
            }
        }
        let mut again = false;
        if ui.button("Suggest again").on_hover_text("Put back the app's own heading lines and column lines for this box").clicked() {
            again = true;
        }
        ui.checkbox(&mut bt.follow_headings, "Columns follow the headings").on_hover_text(
            "For a report whose columns of numbers change from issue to issue (5 weeks on the 21st, 7 at the month end): each issue's headings and column lines are found afresh. The text columns on the left must stay as they are, or the table is refused.",
        );

        ui.add_space(theme::SPACE_S);
        ui.label(egui::RichText::new("Pages").strong());
        let area = bt.area;
        let last_page = area.page >= scan.pages;
        let mut goes_on = bt.next_area.is_some() || self.part == 1;
        let every_before = bt.every_page;
        let goes_on_before = goes_on;
        ui.add_enabled_ui(!bt.every_page && !last_page, |ui| {
            ui.checkbox(&mut goes_on, "The table goes on to the next page").on_hover_text("Draw the rest of the table on the next page too; the column lines are the same on both pages");
        });
        let mut every = bt.every_page;
        ui.add_enabled_ui(!goes_on, |ui| {
            ui.checkbox(&mut every, "Read every page like this one").on_hover_text("For a file with one table per page (one month per page): every page with the anchor words is read the same way, as one table with a Page column");
        });
        if goes_on && self.part == 0 && bt.next_area.is_some() || goes_on && self.part == 1 {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.part, 0, format!("Page {}", area.page));
                ui.selectable_value(&mut self.part, 1, format!("Rest on page {}", area.page + 1));
            });
        }
        if goes_on && self.part == 1 && bt.next_area.is_none() {
            ui.label(egui::RichText::new(format!("Draw a box round the rest of the table on page {}.", area.page + 1)).color(tk.muted));
        }

        ui.add_space(theme::SPACE_S);
        ui.label(egui::RichText::new("Output").strong());
        ui.radio_value(&mut bt.shape, TableShape::AsIs, "As it is (rows and columns like the PDF)");
        ui.radio_value(&mut bt.shape, TableShape::Long, "Long format (one row per number)");
        ui.add_space(theme::SPACE_S);
        ui.label(egui::RichText::new("Rules").strong());
        ui.checkbox(&mut self.recipe.rules.join_wrapped_labels, "Names run onto two lines").on_hover_text("A name printed over two lines with its numbers beside one of them is read as one row");
        if self.recipe.rules.join_wrapped_labels {
            ui.horizontal(|ui| {
                ui.label("Section headings contain");
                ui.add(egui::TextEdit::singleline(&mut self.headings_text).hint_text("Banks").desired_width(theme::PDF_MAKER_FIELD_W));
            });
        }
        ui.checkbox(&mut self.recipe.rules.strip_serial_numbers, "Drop serial numbers in front of names");
        if ui.checkbox(&mut self.year_from_title, "Add the year from the title to headings").on_hover_text("A heading such as \"01-04 July\" gets the year of the title above the table").changed() {
            self.refresh_year(scan);
        }
        if self.year_from_title {
            match &self.recipe.rules.year_from_title {
                Some(n) => ui.label(egui::RichText::new(format!("Year from the line \"{n}\u{2026}\"")).color(tk.muted)),
                None => ui.label(egui::RichText::new("No line with a year was found above the box.").color(tk.danger)),
            };
        }
        if self.recipe.box_table.as_ref().is_some_and(|b| b.shape == TableShape::Long) {
            use micro_parquet::pdf_publications::SubtotalHandling;
            let mut drop = self.recipe.rules.subtotal_handling == SubtotalHandling::Drop;
            if ui.checkbox(&mut drop, "Leave out Total and Sub Total rows").on_hover_text("Otherwise they are kept and marked, so they are never added in with the rows they total").changed() {
                self.recipe.rules.subtotal_handling = if drop { SubtotalHandling::Drop } else { SubtotalHandling::Tag };
            }
        }
        self.rename_ui(ui, tk);
        ui.add_space(theme::SPACE_S);
        ui.label(egui::RichText::new("Recipe").strong());
        let field = |ui: &mut egui::Ui, label: &str, v: &mut String, hint: &str| {
            ui.label(label);
            ui.add(egui::TextEdit::singleline(v).hint_text(hint).desired_width(theme::PDF_TABLE_LIST_W));
        };
        field(ui, "Table name", &mut self.recipe.table_name, "Remittance by bank");
        field(ui, "Publication", &mut self.recipe.publication, "Workers' remittance (weekly)");
        field(ui, "Unit", &mut self.recipe.unit, "Million USD");
        ui.label("Finds its page by these words (\";\" between them)");
        ui.add(egui::TextEdit::multiline(&mut self.anchors_text).desired_rows(2).desired_width(theme::PDF_TABLE_LIST_W));
        if let Some(path) = &self.editing {
            ui.label(egui::RichText::new(format!("Editing the saved recipe {}", path.file_name().and_then(|n| n.to_str()).unwrap_or(""))).color(tk.muted));
        }
        if let Some(m) = &self.message {
            theme::warning_label(ui, m);
        }
        if goes_on != goes_on_before {
            self.part = usize::from(goes_on);
            self.tool = MakerTool::DrawBox;
            if !goes_on {
                if let Some(bt) = self.recipe.box_table.as_mut() {
                    bt.next_area = None;
                }
            }
        }
        if every != every_before {
            self.set_every_page(scan, every);
        }
        if again {
            self.part = 0;
            self.set_area(scan, area);
        }
    }

    /// Column names: each column's printed heading, and a box to give it a name of its own.
    fn rename_ui(&mut self, ui: &mut egui::Ui, tk: &theme::Tokens) {
        let Some(Ok(grid)) = &self.preview else { return };
        let printed: Vec<String> = grid.printed.iter().skip(grid.extra).cloned().collect();
        let kinds: Vec<ColumnKind> = grid.kinds.iter().skip(grid.extra).copied().collect();
        let Some(bt) = self.recipe.box_table.as_mut() else { return };
        let k_text = kinds.iter().position(|k| *k == ColumnKind::Number).unwrap_or(kinds.len());
        ui.add_space(theme::SPACE_S);
        egui::CollapsingHeader::new(egui::RichText::new("Column names").strong()).id_salt("pdf_maker_names").show(ui, |ui| {
            ui.label(egui::RichText::new("Type a name to use instead of the printed heading.").color(tk.muted));
            if bt.names.len() < printed.len() {
                bt.names.resize(printed.len(), String::new());
            }
            for (i, h) in printed.iter().enumerate() {
                if bt.follow_headings && i >= k_text {
                    if i == k_text {
                        ui.label(egui::RichText::new("The columns of numbers take each issue's own headings.").color(tk.muted));
                    }
                    continue;
                }
                ui.add(egui::TextEdit::singleline(&mut bt.names[i]).hint_text(h.as_str()).desired_width(theme::PDF_RENAME_W)).on_hover_text(format!("Column {}: printed \"{h}\"", i + 1));
            }
        });
    }

    fn page_ui(&mut self, ui: &mut egui::Ui, scan: &PdfScan, tk: &theme::Tokens) {
        let page = self.shown_page();
        let (pw, ph) = scan.page_size(page);
        let (pw, ph) = (pw.max(1.0) as f32, ph.max(1.0) as f32);
        let avail = ui.available_width();
        let fit = (avail / pw).min(theme::PDF_MARK_VIEW_H / ph);
        let scale = fit * self.zoom;
        // The window keeps its size: the whole page at 100 %; zoomed in, the page scrolls inside it.
        egui::ScrollArea::both()
            .id_salt("pdf_maker_page")
            .max_height(ph * fit)
            .max_width(avail)
            .drag_to_scroll(false)
            .auto_shrink([false, false])
            .show(ui, |ui| self.page_canvas(ui, scan, page, scale, ph, tk));
    }

    fn page_canvas(&mut self, ui: &mut egui::Ui, scan: &PdfScan, page: usize, scale: f32, ph: f32, tk: &theme::Tokens) {
        let (pw, _) = scan.page_size(page);
        let pw = pw.max(1.0) as f32;
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(pw * scale, ph * scale), egui::Sense::click_and_drag());
        let to_screen = |x: f64, y: f64| egui::pos2(rect.left() + x as f32 * scale, rect.top() + (ph - y as f32) * scale);
        let to_pdf = |p: egui::Pos2| (((p.x - rect.left()) / scale) as f64, (ph - (p.y - rect.top()) / scale) as f64);
        let area_rect = |a: &MarkedArea| egui::Rect::from_two_pos(to_screen(a.x_min, a.y_top), to_screen(a.x_max, a.y_bottom));

        // Input.
        let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
        // A drag is noticed once the pointer has moved a little: it starts where the button went down.
        let origin = ui.input(|i| i.pointer.press_origin()).or(pointer);
        let grab = theme::PDF_DIVIDER_GRAB_PX;
        let active = self.active_area();
        let near_edge = |p: egui::Pos2| -> Option<Edge> {
            let r = area_rect(&active?);
            let in_y = p.y >= r.top() - grab && p.y <= r.bottom() + grab;
            let in_x = p.x >= r.left() - grab && p.x <= r.right() + grab;
            if in_y && (p.x - r.left()).abs() <= grab {
                Some(Edge::Left)
            } else if in_y && (p.x - r.right()).abs() <= grab {
                Some(Edge::Right)
            } else if in_x && (p.y - r.top()).abs() <= grab {
                Some(Edge::Top)
            } else if in_x && (p.y - r.bottom()).abs() <= grab {
                Some(Edge::Bottom)
            } else {
                None
            }
        };
        match self.tool {
            MakerTool::Rows => {
                let grab = f64::from(grab / scale);
                let left = resp.clicked();
                let right = resp.secondary_clicked();
                if let (true, Some(p)) = (left || right, pointer) {
                    let (_, y) = to_pdf(p);
                    if let Some(hit) = self.row_hit(scan, y, grab, right) {
                        self.row_click(scan, hit, right);
                    }
                }
                if let Some(p) = pointer {
                    if matches!(self.row_hit(scan, to_pdf(p).1, grab, false), Some(RowHit::Between(_)) | Some(RowHit::Inside(_))) {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
                    }
                }
            }
            MakerTool::DrawBox => {
                if resp.drag_started() {
                    self.drag_from = origin.map(to_pdf);
                }
                if resp.dragged() {
                    self.drag_to = pointer.map(to_pdf);
                }
                if resp.drag_stopped() {
                    if let (Some(a), Some(b)) = (self.drag_from.take(), self.drag_to.take()) {
                        let area = MarkedArea::from_corners(page, a, b);
                        if area.x_max - area.x_min >= theme::PDF_MIN_BOX_PT && area.y_top - area.y_bottom >= theme::PDF_MIN_BOX_PT {
                            self.set_area(scan, area);
                        }
                    }
                }
            }
            MakerTool::Dividers => {
                let near = |p: egui::Pos2, dividers: &[f64]| {
                    let inside = active.is_some_and(|a| {
                        let r = area_rect(&a);
                        // The top and bottom edges' handles win over a column line.
                        p.y > r.top() + grab && p.y < r.bottom() - grab
                    });
                    dividers.iter().position(|d| inside && (to_screen(*d, 0.0).x - p.x).abs() <= grab)
                };
                let dividers = self.recipe.box_table.as_ref().map(|b| b.dividers.clone()).unwrap_or_default();
                if resp.drag_started() {
                    self.drag_divider = origin.and_then(|p| near(p, &dividers));
                    self.drag_edge = if self.drag_divider.is_none() { origin.and_then(near_edge) } else { None };
                }
                if resp.dragged() {
                    if let (Some(e), Some(p), Some(mut a)) = (self.drag_edge, pointer, active) {
                        let (x, y) = to_pdf(p);
                        let min = theme::PDF_MIN_BOX_PT;
                        match e {
                            Edge::Left => a.x_min = x.min(a.x_max - min),
                            Edge::Right => a.x_max = x.max(a.x_min + min),
                            Edge::Top => a.y_top = y.max(a.y_bottom + min),
                            Edge::Bottom => a.y_bottom = y.min(a.y_top - min),
                        }
                        self.set_active_area(a);
                    }
                    if let (Some(i), Some(p)) = (self.drag_divider, pointer) {
                        if let Some(d) = self.recipe.box_table.as_mut().and_then(|bt| bt.dividers.get_mut(i)) {
                            *d = to_pdf(p).0;
                        }
                    }
                }
                if resp.drag_stopped() {
                    self.drag_edge = None;
                    if let (Some(i), Some(bt)) = (self.drag_divider.take(), self.recipe.box_table.as_mut()) {
                        if bt.dividers.get(i).is_some_and(|d| *d <= bt.area.x_min || *d >= bt.area.x_max) {
                            bt.dividers.remove(i);
                        }
                        bt.dividers.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    }
                }
                if resp.clicked() {
                    if let (Some(p), Some(a)) = (pointer, active) {
                        let (x, y) = to_pdf(p);
                        if near(p, &dividers).is_none() && near_edge(p).is_none() && x > a.x_min && x < a.x_max && y > a.y_bottom && y < a.y_top {
                            if let Some(bt) = self.recipe.box_table.as_mut() {
                                bt.dividers.push(x);
                                bt.dividers.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                            }
                        }
                    }
                }
                let hover_edge = self.drag_edge.or_else(|| pointer.and_then(near_edge));
                if pointer.is_some_and(|p| near(p, &dividers).is_some()) || self.drag_divider.is_some() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                } else if let Some(e) = hover_edge {
                    ui.ctx().set_cursor_icon(if matches!(e, Edge::Left | Edge::Right) { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
                }
            }
        }

        // Drawing.
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        painter.rect_filled(rect, 0.0, tk.surface);
        painter.rect_stroke(rect, 0.0, egui::Stroke::new(theme::PDF_PREVIEW_LINE, tk.border));
        if let Some(bt) = &self.recipe.box_table {
            let shown = if self.part == 1 { bt.next_area } else { Some(bt.area) };
            if let Some(a) = shown.filter(|a| a.page == page) {
                let r = area_rect(&a);
                painter.rect_filled(r, 0.0, tk.accent_soft);
                if self.part == 0 {
                    if let Some(Ok(grid)) = &self.preview {
                        if let (Some(top), Some(last)) = (grid.heading_y.first(), grid.heading_y.last()) {
                            let hb = egui::Rect::from_two_pos(to_screen(a.x_min, *top + theme::PDF_ROW_ABOVE_PT), to_screen(a.x_max, *last - theme::PDF_ROW_BELOW_PT));
                            painter.rect_filled(hb.intersect(r), 0.0, tk.selector_on_bg);
                        }
                    }
                }
                painter.rect_stroke(r, 0.0, egui::Stroke::new(theme::PDF_PREVIEW_STROKE, tk.accent));
                for (x0, _) in bands(&MarkedArea { x_min: a.x_min, x_max: a.x_max, ..bt.area }, &bt.dividers).iter().skip(1) {
                    let x = to_screen(*x0, 0.0).x;
                    painter.line_segment([egui::pos2(x, r.top()), egui::pos2(x, r.bottom())], egui::Stroke::new(theme::PDF_PREVIEW_STROKE, tk.accent));
                }
                // R20: the rows read: a faint line between rows, a number beside each, a red band over the ones left out
                let bands = self.row_bands();
                let row_ink = if self.tool == MakerTool::Rows { tk.accent } else { tk.border };
                let mut n = 0;
                for (i, rb) in bands.iter().enumerate() {
                    let top = to_screen(a.x_min, rb.top + theme::PDF_ROW_ABOVE_PT).y;
                    let low = to_screen(a.x_min, rb.low - theme::PDF_ROW_BELOW_PT).y;
                    if rb.left_out {
                        let band = egui::Rect::from_x_y_ranges(r.left()..=r.right(), top..=low);
                        painter.rect_filled(band, 0.0, tk.danger.gamma_multiply(theme::PDF_LEFT_OUT_ALPHA));
                        painter.line_segment([egui::pos2(r.left(), (top + low) / 2.0), egui::pos2(r.right(), (top + low) / 2.0)], egui::Stroke::new(theme::PDF_PREVIEW_LINE, tk.danger));
                        continue;
                    }
                    n += 1;
                    painter.text(egui::pos2(r.left() - theme::PDF_ROW_NUMBER_GAP, (top + low) / 2.0), egui::Align2::RIGHT_CENTER, n.to_string(), egui::FontId::proportional(theme::PDF_ROW_NUMBER_PX), row_ink);
                    if let Some(next) = bands.get(i + 1) {
                        let mid = to_screen(a.x_min, (rb.low - theme::PDF_ROW_BELOW_PT + next.top + theme::PDF_ROW_ABOVE_PT) / 2.0).y;
                        painter.line_segment([egui::pos2(r.left(), mid), egui::pos2(r.right(), mid)], egui::Stroke::new(theme::PDF_PREVIEW_LINE, row_ink));
                    }
                }
                if self.tool == MakerTool::Dividers {
                    let h = theme::PDF_EDGE_HANDLE_PX;
                    for c in [r.left_center(), r.right_center(), r.center_top(), r.center_bottom()] {
                        let hr = egui::Rect::from_center_size(c, egui::vec2(h, h));
                        painter.rect_filled(hr, 0.0, tk.accent);
                        painter.rect_stroke(hr, 0.0, egui::Stroke::new(theme::PDF_PREVIEW_LINE, tk.surface));
                    }
                }
            }
        }
        if let (Some(a), Some(b)) = (self.drag_from, self.drag_to) {
            let r = egui::Rect::from_two_pos(to_screen(a.0, a.1), to_screen(b.0, b.1));
            painter.rect_stroke(r, 0.0, egui::Stroke::new(theme::PDF_PREVIEW_STROKE, tk.accent));
        }
        let size_px = (theme::PDF_PREVIEW_TEXT_PT * scale).max(theme::PDF_PREVIEW_TEXT_MIN);
        for b in scan.page_boxes(page) {
            painter.text(to_screen(b.x, b.y), egui::Align2::LEFT_BOTTOM, b.text.as_str(), egui::FontId::proportional(size_px), tk.ink2);
        }
    }
}

/// The table as read: headings and rows, numbers on the right.
pub fn grid_preview(ui: &mut egui::Ui, grid: &TableGrid, tk: &theme::Tokens) {
    let n_num = grid.kinds.iter().filter(|k| **k == ColumnKind::Number).count();
    ui.label(format!("{} rows \u{00D7} {} columns ({n_num} of numbers) on page {}.", grid.rows.len(), grid.headings.len(), grid.page));
    egui::ScrollArea::both().id_salt("pdf_maker_grid").max_height(theme::PDF_MAKER_GRID_H).show(ui, |ui| {
        egui::Grid::new("pdf_maker_grid_rows").striped(true).show(ui, |ui| {
            // R20: the row numbers match the ones beside the rows on the page
            ui.label(egui::RichText::new("#").color(tk.muted));
            for h in &grid.headings {
                ui.label(egui::RichText::new(h).strong());
            }
            ui.end_row();
            for (n, row) in grid.rows.iter().take(theme::PDF_PREVIEW_ROWS).enumerate() {
                ui.label(egui::RichText::new((n + 1).to_string()).color(tk.muted));
                for (c, cell) in row.iter().enumerate() {
                    if grid.kinds.get(c) == Some(&ColumnKind::Number) {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(cell));
                    } else {
                        ui.label(cell);
                    }
                }
                ui.end_row();
            }
        });
    });
    if grid.rows.len() > theme::PDF_PREVIEW_ROWS {
        ui.label(egui::RichText::new(format!("The first {} of {} rows are shown; all of them are imported.", theme::PDF_PREVIEW_ROWS, grid.rows.len())).color(tk.muted));
    }
}
