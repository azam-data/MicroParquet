//! R16b: "Mark a table" in the PDF import wizard. The user picks a page, draws a box round a table,
//! and the app suggests the heading lines and column dividers (from the gaps the rows leave). The
//! dividers can be dragged, added with a click and taken out by dragging them off the box; rules
//! are ticked; the table underneath updates as things change. The table is imported once, or saved
//! as a recipe so the next issue of the publication is read by itself (or refused if its layout
//! changed). The reading itself is `micro_parquet::pdf_table_maker`.

use std::path::PathBuf;

use micro_parquet::pdf_publications::{PdfScan, PdfTableRecipe};
use micro_parquet::pdf_table_maker::{
    bands, blank_recipe, finalize, grid_observations, grid_to_df, pick_anchors, read_table, recipe_id, save_recipe, suggest, title_year_needle,
    BoxTable, ColumnKind, MarkedArea, Mode, TableGrid, TableShape,
};

use crate::ui::theme;

/// What a drag on the page does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MakerTool {
    #[default]
    DrawBox,
    Dividers,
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
        }
    }

    /// A box drawn (PDF points): the app's suggestion for its headings and dividers, and the anchor
    /// words for its page.
    pub fn set_area(&mut self, scan: &PdfScan, area: MarkedArea) {
        let tol = self.recipe.row_tolerance;
        let (header_lines, dividers) = suggest(&scan.boxes, &area, tol, &self.recipe.rules.missing_tokens);
        self.recipe.box_table = Some(BoxTable {
            area,
            header_lines,
            dividers,
            shape: self.recipe.box_table.as_ref().map(|b| b.shape).unwrap_or_default(),
            start_text: String::new(),
            start_gap: 0.0,
            stop_text: String::new(),
            kinds: Vec::new(),
            headings: Vec::new(),
        });
        match pick_anchors(&scan.boxes, &area, tol) {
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
        self.preview = r.box_table.as_ref().map(|_| read_table(&r, &scan.boxes, Mode::Make).map(|(g, _)| g).map_err(|e| format!("{e:#}")));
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
        save_recipe(dir, &done).map_err(|e| format!("{e:#}"))
    }

    /// The editor: controls on the left, the page on the right, the table underneath.
    pub fn ui(&mut self, ui: &mut egui::Ui, scan: &PdfScan, tk: &theme::Tokens) {
        self.refresh(scan);
        ui.add(egui::Label::new("Draw a box round the table. Then drag a column line to move it, click inside the box to add one, or drag it off the box to take it out.").wrap());
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(theme::PDF_TABLE_LIST_W);
                self.controls(ui, scan, tk);
            });
            ui.vertical(|ui| {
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

    fn controls(&mut self, ui: &mut egui::Ui, scan: &PdfScan, tk: &theme::Tokens) {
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
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tool, MakerTool::DrawBox, "Draw the box");
            ui.add_enabled_ui(self.recipe.box_table.is_some(), |ui| ui.selectable_value(&mut self.tool, MakerTool::Dividers, "Column lines"));
        });
        let Some(bt) = self.recipe.box_table.as_mut() else {
            ui.label(egui::RichText::new("Drag on the page to draw a box round the table, headings included.").color(tk.muted));
            return;
        };
        match &self.preview {
            Some(Ok(g)) => {
                let n_num = g.kinds.iter().filter(|k| **k == ColumnKind::Number).count();
                ui.label(egui::RichText::new(format!("{} rows \u{00D7} {} columns ({n_num} of numbers)", g.rows.len(), g.headings.len())).color(tk.success));
            }
            Some(Err(_)) => {
                ui.label(egui::RichText::new("The box does not read as a table (see below).").color(tk.danger));
            }
            None => {}
        }
        ui.add_space(theme::SPACE_XS);
        ui.horizontal(|ui| {
            ui.label("Heading lines");
            ui.add(egui::DragValue::new(&mut bt.header_lines).range(0..=theme::PDF_MAX_HEADING_LINES));
        });
        ui.label(egui::RichText::new(format!("{} columns", bt.dividers.len() + 1)).color(tk.muted));
        let mut again = false;
        if ui.button("Suggest again").on_hover_text("Put back the app's own heading lines and column lines for this box").clicked() {
            again = true;
        }
        ui.add_space(theme::SPACE_S);
        ui.label(egui::RichText::new("Output").strong());
        ui.radio_value(&mut bt.shape, TableShape::AsIs, "As it is (rows and columns like the PDF)");
        ui.radio_value(&mut bt.shape, TableShape::Long, "Long format (one row per number)");
        let area = bt.area;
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
        if let Some(m) = &self.message {
            theme::warning_label(ui, m);
        }
        if again {
            self.set_area(scan, area);
        }
    }

    fn page_ui(&mut self, ui: &mut egui::Ui, scan: &PdfScan, tk: &theme::Tokens) {
        let page = self.page;
        let (pw, ph) = scan.page_size(page);
        let (pw, ph) = (pw.max(1.0) as f32, ph.max(1.0) as f32);
        let scale = (ui.available_width() / pw).min(theme::PDF_MARK_PAGE_H / ph);
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(pw * scale, ph * scale), egui::Sense::click_and_drag());
        let to_screen = |x: f64, y: f64| egui::pos2(rect.left() + x as f32 * scale, rect.top() + (ph - y as f32) * scale);
        let to_pdf = |p: egui::Pos2| (((p.x - rect.left()) / scale) as f64, (ph - (p.y - rect.top()) / scale) as f64);

        // Input.
        let pointer = resp.interact_pointer_pos().or(resp.hover_pos());
        // A drag is noticed once the pointer has moved a little: it starts where the button went down.
        let origin = ui.input(|i| i.pointer.press_origin()).or(pointer);
        let grab = theme::PDF_DIVIDER_GRAB_PX;
        match self.tool {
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
                if let Some(bt) = self.recipe.box_table.as_mut() {
                    let near = |p: egui::Pos2, dividers: &[f64]| dividers.iter().position(|d| (to_screen(*d, 0.0).x - p.x).abs() <= grab);
                    if resp.drag_started() {
                        self.drag_divider = origin.and_then(|p| near(p, &bt.dividers));
                    }
                    if resp.dragged() {
                        if let (Some(i), Some(p)) = (self.drag_divider, pointer) {
                            if let Some(d) = bt.dividers.get_mut(i) {
                                *d = to_pdf(p).0;
                            }
                        }
                    }
                    if resp.drag_stopped() {
                        if let Some(i) = self.drag_divider.take() {
                            if bt.dividers.get(i).is_some_and(|d| *d <= bt.area.x_min || *d >= bt.area.x_max) {
                                bt.dividers.remove(i);
                            }
                            bt.dividers.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                        }
                    }
                    if resp.clicked() {
                        if let Some(p) = pointer {
                            let (x, y) = to_pdf(p);
                            let a = bt.area;
                            if near(p, &bt.dividers).is_none() && x > a.x_min && x < a.x_max && y > a.y_bottom && y < a.y_top {
                                bt.dividers.push(x);
                                bt.dividers.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                            }
                        }
                    }
                    if pointer.is_some_and(|p| near(p, &bt.dividers).is_some()) || self.drag_divider.is_some() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }
                }
            }
        }

        // Drawing.
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        painter.rect_filled(rect, 0.0, tk.surface);
        painter.rect_stroke(rect, 0.0, egui::Stroke::new(theme::PDF_PREVIEW_LINE, tk.border));
        if let Some(bt) = &self.recipe.box_table {
            let a = bt.area;
            let r = egui::Rect::from_two_pos(to_screen(a.x_min, a.y_top), to_screen(a.x_max, a.y_bottom));
            painter.rect_filled(r, 0.0, tk.accent_soft);
            if let Some(Ok(grid)) = &self.preview {
                if let (Some(top), Some(last)) = (grid.heading_y.first(), grid.heading_y.last()) {
                    let hb = egui::Rect::from_two_pos(to_screen(a.x_min, *top + theme::PDF_ROW_ABOVE_PT), to_screen(a.x_max, *last - theme::PDF_ROW_BELOW_PT));
                    painter.rect_filled(hb.intersect(r), 0.0, tk.selector_on_bg);
                }
            }
            painter.rect_stroke(r, 0.0, egui::Stroke::new(theme::PDF_PREVIEW_STROKE, tk.accent));
            for (x0, _) in bands(&a, &bt.dividers).iter().skip(1) {
                let x = to_screen(*x0, 0.0).x;
                painter.line_segment([egui::pos2(x, r.top()), egui::pos2(x, r.bottom())], egui::Stroke::new(theme::PDF_PREVIEW_STROKE, tk.accent));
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
            for h in &grid.headings {
                ui.label(egui::RichText::new(h).strong());
            }
            ui.end_row();
            for row in grid.rows.iter().take(theme::PDF_PREVIEW_ROWS) {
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
