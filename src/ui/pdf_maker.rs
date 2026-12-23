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
    bands, blank_recipe, check_cells, finalize, glue_superscripts, grid_observations, grid_to_df, lines_in_with, pick_anchors_for, preview, read_recipe,
    make_pick, pick_position, pick_row_name, recipe_id, row_edit_at, save_recipe_set, stable_words, suggest, suggest_table_name, title_year_needle, with_page_rules,
    BoxTable, ColumnKind, MarkedArea, RowEditKind, TableGrid, TableShape, CELL_RULES,
};

use micro_parquet::pdf_sentences::{line_needle, make_sentence_pick, page_words, period_in_line, read_sentences, sentence_anchors, sentences, word_value, PageWord, SentenceMarks};

use crate::ui::theme;

/// S3: what a click on a word of the chosen sentence marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SentRole {
    #[default]
    Value,
    Name,
    Period,
    /// A word that may change from issue to issue ("rose", "fell").
    Any,
}

/// S3: the sentence being picked from, and its marks.
#[derive(Debug, Clone, Default)]
pub struct SentenceDraft {
    /// The sentence (its words in the file's words).
    pub range: Option<std::ops::Range<usize>>,
    pub marks: SentenceMarks,
    pub role: SentRole,
    /// The name typed (when the sentence holds none).
    pub name: String,
    /// The fixed words of the page line that names the period (when the sentence holds none).
    pub period_line: String,
}

/// v6 D4: the four ways of marking a PDF (the page's switch): column guides over a box, the rows and the box's edges,
/// single values picked from the table, values read from sentences.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PdfMode {
    #[default]
    ColumnGuides,
    LinesEdges,
    PickedValues,
    Sentences,
}

impl PdfMode {
    pub const ALL: [PdfMode; 4] = [PdfMode::ColumnGuides, PdfMode::LinesEdges, PdfMode::PickedValues, PdfMode::Sentences];
    /// The switch's wording (prototype: "Column guides", "Lines & edges", "Picked values", "Values from sentences").
    pub fn label(self) -> &'static str {
        match self {
            PdfMode::ColumnGuides => "Column guides",
            PdfMode::LinesEdges => "Lines & edges",
            PdfMode::PickedValues => "Picked values",
            PdfMode::Sentences => "Values from sentences",
        }
    }
}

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

/// S2: the value being picked in the table: its cell, and where its row name and column name are printed (the app
/// suggests them; a click on another cell of the row, or on a heading, changes them).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickDraft {
    pub row: usize,
    pub value_col: usize,
    pub row_col: usize,
    pub head_line: usize,
    pub head_col: usize,
}

impl PickDraft {
    /// The value at `row`, `col`, with the row name from the first text cell of its row with words that stay the same,
    /// and the column name from the lowest heading line printed over its column.
    pub fn suggest(grid: &TableGrid, row: usize, col: usize) -> Self {
        let cells = grid.rows.get(row).cloned().unwrap_or_default();
        let text_col = |c: &usize| grid.kinds.get(*c) == Some(&ColumnKind::Text) && cells.get(*c).is_some_and(|t| !t.trim().is_empty());
        let row_col = (0..cells.len())
            .filter(text_col)
            .find(|c| stable_words(&cells[*c]).chars().filter(|ch| ch.is_alphabetic()).count() >= 3)
            .or_else(|| (0..cells.len()).find(text_col))
            .unwrap_or(0);
        let head_line = (0..grid.head_cells.len()).rev().find(|l| grid.head_cells[*l].get(col).is_some_and(|t| !t.is_empty())).unwrap_or(0);
        PickDraft { row, value_col: col, row_col, head_line, head_col: col }
    }
}

/// The "Mark a table" state.
#[derive(Debug, Clone)]
pub struct TableMaker {
    pub page: usize,
    /// The recipe being made: `box_table` is set once a box is drawn.
    pub recipe: PdfTableRecipe,
    pub tool: MakerTool,
    /// v6 D4: the way of marking chosen on the page's switch.
    pub mode: PdfMode,
    /// v6 D4: "Draw the box again": the next drag on the page draws a new box.
    pub redraw: bool,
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
    /// v6 D4: the page's zoom in percent (100 = one PDF point to one point on screen, as the prototype's 590 px page).
    pub zoom: u32,
    /// R16c: 0 while marking the box on the page the table starts on, 1 for its rest on the next page.
    pub part: usize,
    /// R16c: the edge being dragged.
    drag_edge: Option<Edge>,
    /// R16c: the saved recipe being edited (its file); saving writes it again.
    pub editing: Option<PathBuf>,
    /// R21: the recipe's other tables, in order. The table being marked belongs at `current` among them.
    pub others: Vec<TableDraft>,
    /// R21: where the table being marked sits in the recipe's list of tables.
    pub current: usize,
    /// R21: files of saved tables taken out of the recipe while editing it (removed when it is saved).
    pub dropped: Vec<PathBuf>,
    /// S1: the page is open in its own window (the dialog then shows a note in its place).
    pub popped: bool,
    /// S1: how tall the page may be drawn: what the dialog's body leaves (set by the wizard each frame).
    pub view_h: f32,
    /// S2: the value being picked (with "Picked values").
    pub pick: Option<PickDraft>,
    /// S2: with "Picked values", the table to pick from is shown where the page is (the page is still there to move the box).
    pub pick_view: bool,
    /// S3: this table is values read from sentences.
    pub sentence_mode: bool,
    pub sentence: SentenceDraft,
    /// S3: the file's words (made once).
    words: Option<Vec<PageWord>>,
}

/// R21: one table of a recipe with several tables, kept as it was marked while another is marked.
#[derive(Debug, Clone)]
pub struct TableDraft {
    pub page: usize,
    pub recipe: PdfTableRecipe,
    pub anchors_text: String,
    pub headings_text: String,
    pub year_from_title: bool,
    pub editing: Option<PathBuf>,
    pub message: Option<String>,
    /// S3: values read from sentences, not a table.
    pub sentence_mode: bool,
}

impl TableDraft {
    /// The recipe with the editor's text fields applied.
    pub fn built(&self) -> PdfTableRecipe {
        let mut r = self.recipe.clone();
        r.anchors = self.anchors_text.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        r.rules.heading_keywords = self.headings_text.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        r.id = recipe_id(&r.publication, &r.table_name);
        if self.sentence_mode {
            r.box_table = None;
            r.anchors = sentence_anchors(&r.sentences);
        } else {
            r.sentences.clear();
        }
        r
    }

    /// The name shown in the list of the recipe's tables.
    pub fn label(&self, i: usize) -> String {
        let name = self.recipe.table_name.trim();
        let name = if name.is_empty() { format!("Table {}", i + 1) } else { name.to_string() };
        match &self.recipe.box_table {
            _ if self.sentence_mode => format!("{name} \u{00B7} {} from sentences", self.recipe.sentences.len()),
            Some(bt) => format!("{name} \u{00B7} page {}", bt.area.page),
            None => format!("{name} \u{00B7} not marked yet"),
        }
    }
}

impl TableMaker {
    pub fn new(scan: &PdfScan, page: usize) -> Self {
        let mut recipe = blank_recipe();
        recipe.publication = scan.issue.clone();
        TableMaker {
            page: page.clamp(1, scan.pages.max(1)),
            recipe,
            tool: MakerTool::DrawBox,
            mode: PdfMode::ColumnGuides,
            redraw: false,
            drag_from: None,
            drag_to: None,
            drag_divider: None,
            anchors_text: String::new(),
            headings_text: String::new(),
            year_from_title: false,
            preview: None,
            preview_key: String::new(),
            message: None,
            zoom: theme::PDF_ZOOM_DEFAULT,
            part: 0,
            drag_edge: None,
            editing: None,
            others: Vec::new(),
            current: 0,
            dropped: Vec::new(),
            popped: false,
            view_h: theme::PDF_MARK_VIEW_H,
            pick: None,
            pick_view: false,
            sentence_mode: false,
            sentence: SentenceDraft::default(),
            words: None,
        }
    }

    /// R21: the table being marked, as a draft.
    pub fn draft(&self) -> TableDraft {
        TableDraft {
            page: self.page,
            recipe: self.recipe.clone(),
            anchors_text: self.anchors_text.clone(),
            headings_text: self.headings_text.clone(),
            year_from_title: self.year_from_title,
            editing: self.editing.clone(),
            message: self.message.clone(),
            sentence_mode: self.sentence_mode,
        }
    }

    /// R21: makes a draft the table being marked (its publication is the recipe's).
    fn load_draft(&mut self, d: TableDraft) {
        let publication = self.recipe.publication.clone();
        self.page = d.page;
        self.recipe = d.recipe;
        self.recipe.publication = publication;
        self.anchors_text = d.anchors_text;
        self.headings_text = d.headings_text;
        self.year_from_title = d.year_from_title;
        self.editing = d.editing;
        self.message = d.message;
        self.sentence_mode = d.sentence_mode;
        self.sentence = SentenceDraft::default();
        self.tool = if self.recipe.box_table.is_some() { MakerTool::Dividers } else { MakerTool::DrawBox };
        self.part = 0;
        self.drag_from = None;
        self.drag_to = None;
        self.drag_divider = None;
        self.drag_edge = None;
        self.preview = None;
        self.preview_key.clear();
        self.pick = None;
        self.pick_view = self.recipe.box_table.as_ref().is_some_and(|b| b.shape == TableShape::Picks);
        self.mode = if self.sentence_mode {
            PdfMode::Sentences
        } else if self.pick_view {
            PdfMode::PickedValues
        } else {
            PdfMode::ColumnGuides
        };
        self.redraw = false;
    }

    /// R21: how many tables the recipe has.
    pub fn table_count(&self) -> usize {
        self.others.len() + 1
    }

    /// R21: every table of the recipe in order, the one being marked included, each with the
    /// recipe's publication.
    pub fn drafts(&self) -> Vec<TableDraft> {
        let mut all = self.others.clone();
        all.insert(self.current.min(all.len()), self.draft());
        for d in &mut all {
            d.recipe.publication = self.recipe.publication.clone();
        }
        all
    }

    /// R21: keeps the table being marked and starts another on the page shown. The table kept
    /// must read; it is given a name from its first line of words when it has none.
    pub fn add_table(&mut self, scan: &PdfScan) -> Result<(), String> {
        self.refresh(scan);
        match &self.preview {
            _ if self.sentence_mode => {
                if self.recipe.sentences.is_empty() {
                    return Err("Read at least one value from a sentence first.".into());
                }
                if self.recipe.table_name.trim().is_empty() {
                    self.recipe.table_name = "Values from sentences".into();
                }
            }
            Some(Ok(_)) => {}
            Some(Err(e)) => return Err(format!("This table does not read yet, so another cannot be added: {e}")),
            None => return Err("Draw a box round this table first.".into()),
        }
        if self.recipe.table_name.trim().is_empty() {
            if let Some(bt) = &self.recipe.box_table {
                self.recipe.table_name = suggest_table_name(&scan.boxes, &bt.area, self.recipe.row_tolerance);
            }
        }
        let kept = self.draft();
        let at = self.current.min(self.others.len());
        self.others.insert(at, kept);
        let mut fresh = TableMaker::new(scan, self.page);
        fresh.recipe.unit = self.recipe.unit.clone();
        self.current = self.others.len();
        self.load_draft(fresh.draft());
        Ok(())
    }

    /// R21: marks another table of the recipe (by its place in the list).
    pub fn switch_to(&mut self, i: usize) {
        if i == self.current || i > self.others.len() {
            return;
        }
        let kept = self.draft();
        let at = self.current.min(self.others.len());
        self.others.insert(at, kept);
        let d = self.others.remove(i);
        self.current = i;
        self.load_draft(d);
    }

    /// R21: takes the table being marked out of the recipe (its saved file, if any, is removed
    /// when the recipe is saved). The last table cannot be taken out: it is cleared instead.
    pub fn remove_current(&mut self, scan: &PdfScan) {
        if let Some(p) = self.editing.take() {
            self.dropped.push(p);
        }
        if self.others.is_empty() {
            let fresh = TableMaker::new(scan, self.page);
            self.load_draft(fresh.draft());
            return;
        }
        let i = self.current.min(self.others.len() - 1);
        let d = self.others.remove(i);
        self.current = i;
        self.load_draft(d);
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
        if !recipe.sentences.is_empty() {
            // S3: values from sentences: opened on the page of the first one.
            m.sentence_mode = true;
            m.tool = MakerTool::DrawBox;
            match read_sentences(&recipe, &scan.boxes, &scan.issue) {
                Ok(res) => m.page = res.matched_pages.first().copied().unwrap_or(1).clamp(1, scan.pages.max(1)),
                Err(e) => m.message = Some(format!("This file does not read with the recipe as saved: {e:#}.")),
            }
            m.recipe = recipe;
            return m;
        }
        match with_page_rules(&scan.rules, || read_recipe(&recipe, &scan.boxes)) {
            Ok(g) => {
                let area = MarkedArea { page: g.page, ..g.area };
                let (h, d) = with_page_rules(&scan.rules, || suggest(&scan.boxes, &area, recipe.row_tolerance, &recipe.rules.missing_tokens));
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

    /// R21: the saved tables of one recipe opened in the editor together, on the table at `start`.
    pub fn from_saved_set(scan: &PdfScan, items: Vec<(PdfTableRecipe, PathBuf)>, start: usize) -> Self {
        let mut drafts: Vec<TableDraft> = items.into_iter().map(|(r, p)| TableMaker::from_saved(scan, r, p).draft()).collect();
        let mut m = TableMaker::new(scan, 1);
        if drafts.is_empty() {
            return m;
        }
        let start = start.min(drafts.len() - 1);
        let first = drafts.remove(start);
        m.recipe.publication = first.recipe.publication.clone();
        m.others = drafts;
        m.current = start;
        m.load_draft(first);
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
        self.redraw = false;
        if self.part == 1 {
            // The rest of the table on the next page: the column lines stay as they are.
            if let Some(bt) = self.recipe.box_table.as_mut() {
                bt.next_area = Some(area);
            }
            self.tool = MakerTool::Dividers;
            return;
        }
        let tol = self.recipe.row_tolerance;
        let (header_lines, dividers) = with_page_rules(&scan.rules, || suggest(&scan.boxes, &area, tol, &self.recipe.rules.missing_tokens));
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
            let rules = self.recipe.box_table.as_ref().map_or(0, |b| b.cell_rules);
            let glued = if rules >= 1 { glue_superscripts(&scan.boxes) } else { scan.boxes.clone() };
            let lines: Vec<f64> = lines_in_with(&glued, &area, tol, rules).iter().map(|l| l[0].y).filter(|ly| *ly <= band.top + tol && *ly >= band.low - tol).collect();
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
        self.draft().built()
    }

    /// Reads the table again when the marking changed.
    pub fn refresh(&mut self, scan: &PdfScan) {
        if self.sentence_mode {
            self.preview = None;
            return;
        }
        let r = self.built();
        let key = serde_json::to_string(&r).unwrap_or_default();
        if key == self.preview_key && self.preview.is_some() {
            return;
        }
        self.preview_key = key;
        self.preview = r.box_table.as_ref().map(|_| with_page_rules(&scan.rules, || preview(&r, &scan.boxes)).map_err(|e| format!("{e:#}")));
    }

    /// The data tab of the marked table (as it is, or in long format) and its name.
    pub fn output(&mut self, scan: &PdfScan) -> Result<(String, polars::prelude::DataFrame), String> {
        self.refresh(scan);
        let r = self.built();
        if self.sentence_mode {
            let obs = Self::sentence_observations(&r, scan)?;
            let label = if r.table_name.trim().is_empty() { scan.issue.clone() } else { r.table_name.trim().to_string() };
            return micro_parquet::pdf_publications::observations_to_df(&obs).map(|df| (label, df)).map_err(|e| format!("{e:#}"));
        }
        let grid = match &self.preview {
            Some(Ok(g)) => g.clone(),
            Some(Err(e)) => return Err(e.clone()),
            None => return Err("Draw a box round the table on the page first.".into()),
        };
        let label = if r.table_name.trim().is_empty() { format!("{} page {}", scan.issue, grid.page) } else { r.table_name.trim().to_string() };
        let shape = r.box_table.as_ref().map(|b| b.shape).unwrap_or_default();
        let df = match shape {
            TableShape::AsIs => grid_to_df(&grid, &r.rules.missing_tokens),
            TableShape::Long | TableShape::Picks => grid_observations(&r, &grid, &scan.issue).and_then(|o| micro_parquet::pdf_publications::observations_to_df(&o)),
        }
        .map_err(|e| format!("{e:#}"))?;
        Ok((label, df))
    }

    /// R21: every tab the import of the marked tables opens. Each table kept as it is printed
    /// opens as its own tab; tables in long format share one tab named after the file (or after
    /// the table, when there is one). A table that does not read stops the import and is named.
    pub fn outputs(&mut self, scan: &PdfScan) -> Result<Vec<(String, polars::prelude::DataFrame)>, String> {
        if self.others.is_empty() {
            return self.output(scan).map(|o| vec![o]);
        }
        self.refresh(scan);
        let mut tabs = Vec::new();
        let mut long: Vec<(String, Vec<micro_parquet::pdf_publications::TidyObservation>)> = Vec::new();
        for (i, d) in self.drafts().iter().enumerate() {
            let r = d.built();
            let name = d.label(i);
            if d.sentence_mode {
                let label = if r.table_name.trim().is_empty() { scan.issue.clone() } else { r.table_name.trim().to_string() };
                long.push((label, Self::sentence_observations(&r, scan).map_err(|e| format!("Table {} ({name}): {e}", i + 1))?));
                continue;
            }
            if r.box_table.is_none() {
                return Err(format!("Table {} ({name}) has no box yet: draw one, or take the table out.", i + 1));
            }
            let grid = with_page_rules(&scan.rules, || preview(&r, &scan.boxes)).map_err(|e| format!("Table {} ({name}) does not read: {e:#}", i + 1))?;
            let label = if r.table_name.trim().is_empty() { format!("{} page {}", scan.issue, grid.page) } else { r.table_name.trim().to_string() };
            match r.box_table.as_ref().map(|b| b.shape).unwrap_or_default() {
                TableShape::AsIs => tabs.push((label, grid_to_df(&grid, &r.rules.missing_tokens).map_err(|e| format!("{e:#}"))?)),
                TableShape::Long | TableShape::Picks => long.push((label, grid_observations(&r, &grid, &scan.issue).map_err(|e| format!("Table {} ({name}): {e:#}", i + 1))?)),
            }
        }
        if !long.is_empty() {
            let label = if long.len() == 1 { long[0].0.clone() } else { scan.issue.clone() };
            let obs: Vec<_> = long.into_iter().flat_map(|(_, o)| o).collect();
            let df = micro_parquet::pdf_publications::observations_to_df(&obs).map_err(|e| format!("{e:#}"))?;
            tabs.insert(0, (label, df));
        }
        Ok(tabs)
    }

    /// Saves the recipe to `dir` after checking that every table of it reads this file back
    /// exactly. All its tables are saved together, or none is.
    pub fn save(&mut self, scan: &PdfScan, dir: &std::path::Path) -> Result<Vec<PathBuf>, String> {
        let drafts = self.drafts();
        let many = drafts.len() > 1;
        let mut done = Vec::with_capacity(drafts.len());
        for (i, d) in drafts.iter().enumerate() {
            let r = d.built();
            let which = if many { format!("Table {} ({}): ", i + 1, d.label(i)) } else { String::new() };
            if r.table_name.trim().is_empty() {
                return Err(format!("{which}Give the table a name before saving the recipe."));
            }
            if r.publication.trim().is_empty() {
                return Err("Give the publication a name before saving the recipe.".into());
            }
            if d.sentence_mode {
                if r.sentences.is_empty() {
                    return Err(format!("{which}Read at least one value from a sentence, or take this part out of the recipe."));
                }
                Self::sentence_observations(&r, scan).map_err(|e| format!("{which}{e}"))?;
                let replaces = d.editing.clone().filter(|p| p.parent() == Some(dir));
                done.push((r, replaces));
                continue;
            }
            if r.box_table.is_none() {
                return Err(format!("{which}Draw a box round the table, or take it out of the recipe."));
            }
            let fin = with_page_rules(&scan.rules, || finalize(&r, &scan.boxes)).map_err(|e| format!("{which}{e:#}"))?;
            let replaces = d.editing.clone().filter(|p| p.parent() == Some(dir));
            done.push((fin, replaces));
        }
        let dropped: Vec<PathBuf> = self.dropped.iter().filter(|p| p.parent() == Some(dir)).cloned().collect();
        save_recipe_set(dir, &done, &dropped).map_err(|e| format!("{e:#}"))
    }

    /// v6 D4: what the page pane shows: the page to mark (or, with picked values, the table to pick from; with
    /// sentences, the page's sentences). `view_h` is the pane's height.
    pub fn page_pane(&mut self, ui: &mut egui::Ui, scan: &PdfScan, tk: &theme::Tokens, view_h: f32) {
        self.view_h = view_h;
        self.refresh(scan);
        self.sync_tool();
        if self.sentence_mode {
            self.sentence_ui(ui, scan, tk);
            return;
        }
        if self.popped {
            ui.add_space(theme::SPACE_M);
            ui.add(egui::Label::new(egui::RichText::new("The page is open in its own window. Mark the table there; the table read from it shows on the right.").color(tk.muted)).wrap());
            if ui.button("Bring the page back here").clicked() {
                self.popped = false;
            }
            return;
        }
        let grid = match &self.preview {
            Some(Ok(g)) if self.mode == PdfMode::PickedValues => Some(g.clone()),
            _ => None,
        };
        if let Some(grid) = &grid {
            // S2: picking is done in the table, shown where the page is; the page is a click away.
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.pick_view, true, "Table to pick from");
                ui.selectable_value(&mut self.pick_view, false, "Page");
            });
            if self.pick_view {
                self.pick_grid(ui, grid, tk);
                return;
            }
        }
        if self.part == 1 {
            ui.label(egui::RichText::new(format!("Page {}: the rest of the table", self.shown_page())).strong());
        }
        let h = ui.available_height();
        self.page_ui(ui, scan, tk, h);
    }

    /// v6 D4: the tool a drag on the page uses follows the mode, and is "draw a box" while there is none.
    pub fn sync_tool(&mut self) {
        let want = match self.mode {
            PdfMode::LinesEdges => MakerTool::Rows,
            _ => MakerTool::Dividers,
        };
        self.tool = if self.active_area().is_none() || self.redraw { MakerTool::DrawBox } else { want };
        // A box drawn while picking values is read for picking.
        if self.mode == PdfMode::PickedValues {
            if let Some(bt) = self.recipe.box_table.as_mut() {
                bt.shape = TableShape::Picks;
            }
        }
    }

    /// v6 D4: switches the way of marking. Values read from sentences and a table are made one at a time: leaving
    /// sentences that hold values is refused (add another table for the table instead).
    pub fn set_mode(&mut self, mode: PdfMode) {
        if mode == self.mode {
            return;
        }
        if self.sentence_mode && mode != PdfMode::Sentences {
            if !self.recipe.sentences.is_empty() {
                self.message = Some("Take the values read from sentences out first, or add another table for the table.".into());
                return;
            }
            self.sentence_mode = false;
        }
        match mode {
            PdfMode::Sentences => {
                if self.recipe.box_table.is_some() {
                    self.recipe.box_table = None;
                }
                self.sentence_mode = true;
                self.preview = None;
                self.sentence = SentenceDraft::default();
            }
            PdfMode::PickedValues => {
                if let Some(bt) = self.recipe.box_table.as_mut() {
                    bt.shape = TableShape::Picks;
                }
                self.pick_view = true;
            }
            PdfMode::ColumnGuides | PdfMode::LinesEdges => {
                if let Some(bt) = self.recipe.box_table.as_mut().filter(|b| b.shape == TableShape::Picks) {
                    bt.shape = TableShape::AsIs;
                }
                self.pick_view = false;
            }
        }
        self.message = None;
        self.mode = mode;
        self.sync_tool();
    }

    /// v6 D4: shows another page (the header's arrows). A box drawn on this page is dropped: a table is marked on one page.
    pub fn go_to_page(&mut self, scan: &PdfScan, page: usize) {
        let page = page.clamp(1, scan.pages.max(1));
        if page == self.page || self.part == 1 {
            return;
        }
        self.page = page;
        self.recipe.box_table = None;
        self.tool = MakerTool::DrawBox;
        self.preview = None;
        self.sentence = SentenceDraft::default();
    }

    /// v6 D4: zooms the page by steps of the prototype's control (70 % to 150 %, 15 at a time).
    pub fn zoom_by(&mut self, steps: i32) {
        let z = self.zoom as i32 + steps * theme::PDF_ZOOM_STEP as i32;
        self.zoom = z.clamp(theme::PDF_ZOOM_MIN as i32, theme::PDF_ZOOM_MAX as i32) as u32;
    }

    /// v6 D4: "Auto-Detect Guides": the app's own heading lines and column guides for the box, put back.
    pub fn auto_detect(&mut self, scan: &PdfScan) -> Result<(), String> {
        let area = self.recipe.box_table.as_ref().map(|b| b.area).ok_or("Draw a box round the table first: the guides are found inside it.")?;
        self.part = 0;
        self.set_area(scan, area);
        Ok(())
    }

    /// v6 D4: the values the marking reads one by one (long format, picked values, values from sentences), for the
    /// table and checks beside the page.
    pub fn observations(&mut self, scan: &PdfScan) -> Result<Vec<micro_parquet::pdf_publications::TidyObservation>, String> {
        self.refresh(scan);
        let r = self.built();
        if self.sentence_mode {
            return Self::sentence_observations(&r, scan);
        }
        match &self.preview {
            Some(Ok(g)) => grid_observations(&r, g, &scan.issue).map_err(|e| format!("{e:#}")),
            Some(Err(e)) => Err(e.clone()),
            None => Err("Draw a box round the table on the page first.".into()),
        }
    }

    /// Is there something to import (a table that reads, or values from sentences)?
    pub fn ready(&self) -> bool {
        matches!(self.preview, Some(Ok(_))) || (self.sentence_mode && !self.recipe.sentences.is_empty())
    }

    /// S3: the file's words (made once).
    fn words(&mut self, scan: &PdfScan) -> &[PageWord] {
        self.words.get_or_insert_with(|| page_words(&scan.boxes))
    }

    /// S3: the values read from sentences, and the recipe's names, on the left.
    fn sentence_controls(&mut self, ui: &mut egui::Ui, tk: &theme::Tokens) {
        ui.add_space(theme::SPACE_S);
        if self.recipe.sentences.is_empty() {
            ui.label(egui::RichText::new("No values yet. Click a sentence of the page on the right.").color(tk.muted));
        } else {
            ui.label(egui::RichText::new(format!("Values from sentences ({})", self.recipe.sentences.len())).strong());
            let mut take = None;
            for (i, p) in self.recipe.sentences.iter().enumerate() {
                ui.horizontal(|ui| {
                    if ui.small_button("\u{00D7}").on_hover_text("Take this value out").clicked() {
                        take = Some(i);
                    }
                    let name = if p.name.is_empty() { "(name from the sentence)".to_string() } else { p.name.clone() };
                    ui.label(name);
                });
                ui.label(egui::RichText::new(micro_parquet::pdf_sentences::pattern_text(&p.pattern)).color(tk.muted).small());
            }
            if let Some(i) = take {
                self.recipe.sentences.remove(i);
            }
        }
        ui.add_space(theme::SPACE_S);
        ui.label(egui::RichText::new("Recipe").strong());
        let field = |ui: &mut egui::Ui, label: &str, v: &mut String, hint: &str| {
            ui.label(label);
            ui.add(egui::TextEdit::singleline(v).hint_text(hint).desired_width(theme::PDF_TABLE_LIST_W));
        };
        field(ui, "Name of these values", &mut self.recipe.table_name, "Headline indicators");
        field(ui, "Publication", &mut self.recipe.publication, "Major Economic Indicators");
        field(ui, "Unit", &mut self.recipe.unit, "Percent");
        if let Some(m) = &self.message {
            theme::warning_label(ui, m);
        }
    }

    /// S3: the sentences of the page shown; the chosen one word by word, to mark the value, name and period.
    fn sentence_ui(&mut self, ui: &mut egui::Ui, scan: &PdfScan, tk: &theme::Tokens) {
        let page = self.page;
        let words = self.words(scan).to_vec();
        let on_page: Vec<std::ops::Range<usize>> = sentences(&words).into_iter().filter(|r| words[r.start].page == page).collect();
        let top = ui.cursor().top();
        if let Some(range) = self.sentence.range.clone() {
            self.marking_ui(ui, &words, range, tk);
            ui.add_space(theme::SPACE_S);
        }
        ui.label(egui::RichText::new(format!("Sentences with a number on page {page}")).strong());
        let mut pick = None;
        // The marking and the list share the page's height, so the dialog does not grow.
        let left = (self.page_h() - (ui.cursor().top() - top)).max(theme::PDF_SENTENCE_LIST_MIN_H);
        egui::ScrollArea::vertical().id_salt("pdf_maker_sentences").max_height(left).auto_shrink([false, true]).show(ui, |ui| {
            let mut any = false;
            for r in on_page.iter().filter(|r| words[(*r).clone()].iter().any(|w| word_value(&w.text).is_some())) {
                any = true;
                let text = words[r.clone()].iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
                let on = self.sentence.range.as_ref() == Some(r);
                if ui.add(egui::Button::selectable(on, text)).on_hover_text("Read a value from this sentence").clicked() {
                    pick = Some(r.clone());
                }
            }
            if !any {
                ui.label(egui::RichText::new("This page has no sentence with a number. Go to another page.").color(tk.muted));
            }
        });
        if let Some(r) = pick {
            self.sentence = SentenceDraft { range: Some(r), name: std::mem::take(&mut self.sentence.name), period_line: std::mem::take(&mut self.sentence.period_line), ..Default::default() };
            self.message = None;
        }
    }

    /// S3: the chosen sentence word by word, with what a click marks, the name and the period's line.
    fn marking_ui(&mut self, ui: &mut egui::Ui, words: &[PageWord], range: std::ops::Range<usize>, tk: &theme::Tokens) {
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("A click on a word marks:");
                let d = &mut self.sentence;
                ui.selectable_value(&mut d.role, SentRole::Value, "The value");
                ui.selectable_value(&mut d.role, SentRole::Name, "The name");
                ui.selectable_value(&mut d.role, SentRole::Period, "The period");
                ui.selectable_value(&mut d.role, SentRole::Any, "A word that changes")
                    .on_hover_text("A word that may read differently in the next issue (\"rose\" or \"fell\"); numbers and months are read that way already");
            });
            let mut clicked = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = theme::SPACE_XS;
                let m = &self.sentence.marks;
                let within = |r: Option<(usize, usize)>, i: usize| r.is_some_and(|(a, b)| i >= a && i <= b);
                for (i, w) in words[range.clone()].iter().enumerate() {
                    let text = if m.value == Some(i) {
                        egui::RichText::new(&w.text).strong().color(tk.accent)
                    } else if within(m.name, i) {
                        egui::RichText::new(&w.text).color(tk.success).underline()
                    } else if within(m.period, i) {
                        egui::RichText::new(&w.text).color(tk.warning).underline()
                    } else if m.any.contains(&i) {
                        egui::RichText::new(&w.text).italics().color(tk.muted)
                    } else {
                        egui::RichText::new(&w.text)
                    };
                    if ui.add(egui::Button::selectable(false, text)).clicked() {
                        clicked = Some(i);
                    }
                }
            });
            if let Some(i) = clicked {
                self.mark_word(i);
            }
            let d = &mut self.sentence;
            if d.marks.name.is_none() {
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut d.name).hint_text("Reserves, months of import").desired_width(theme::PDF_SENTENCE_NAME_W));
                });
            }
            let page = words[range.start].page;
            if d.marks.period.is_none() {
                ui.label("The period is on this line of the page (click one):");
                let mut lines: std::collections::BTreeMap<usize, Vec<&str>> = std::collections::BTreeMap::new();
                for w in words.iter().filter(|w| w.page == page) {
                    lines.entry(w.line).or_default().push(w.text.as_str());
                }
                egui::ScrollArea::vertical().id_salt("pdf_maker_period_lines").max_height(theme::PDF_PERIOD_LINES_H).show(ui, |ui| {
                    for l in lines.values().filter(|l| period_in_line(l).is_some() && !line_needle(l).is_empty()).take(theme::PDF_PERIOD_LINES_MAX) {
                        let needle = line_needle(l);
                        let on = d.period_line == needle;
                        let shown = format!("{} \u{2192} {}", l.join(" "), period_in_line(l).unwrap_or_default());
                        if ui.selectable_label(on, shown).clicked() {
                            d.period_line = needle;
                        }
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui.button("Add this value").clicked() {
                    match self.add_sentence_pick() {
                        Ok(()) => self.message = None,
                        Err(e) => self.message = Some(e),
                    }
                }
                if ui.button("Cancel").clicked() {
                    self.sentence.range = None;
                }
            });
            if let Some(m) = &self.message {
                theme::warning_label(ui, m);
            }
        });
    }

    /// S3: a click on word `i` of the chosen sentence, with the role chosen.
    pub fn mark_word(&mut self, i: usize) {
        let m = &mut self.sentence.marks;
        let clear = |m: &mut SentenceMarks, i: usize| {
            let inside = |r: Option<(usize, usize)>| r.is_some_and(|(a, b)| i >= a && i <= b);
            if m.value == Some(i) {
                m.value = None;
            }
            if inside(m.name) {
                m.name = None;
            }
            if inside(m.period) {
                m.period = None;
            }
            m.any.retain(|x| *x != i);
        };
        match self.sentence.role {
            SentRole::Value => {
                clear(m, i);
                m.value = Some(i);
            }
            // The name and the period: the first click marks one word, a click further on extends it.
            SentRole::Name => {
                m.name = match m.name {
                    Some((a, b)) if a == b && i > a => Some((a, i)),
                    _ => {
                        clear(m, i);
                        Some((i, i))
                    }
                }
            }
            SentRole::Period => {
                m.period = match m.period {
                    Some((a, b)) if a == b && i > a => Some((a, i)),
                    _ => {
                        clear(m, i);
                        Some((i, i))
                    }
                }
            }
            SentRole::Any => {
                if m.any.contains(&i) {
                    m.any.retain(|x| *x != i);
                } else {
                    clear(m, i);
                    m.any.push(i);
                }
            }
        }
    }

    /// S3: adds the value marked in the chosen sentence to the recipe.
    pub fn add_sentence_pick(&mut self) -> Result<(), String> {
        let Some(range) = self.sentence.range.clone() else { return Err("Click a sentence first.".into()) };
        let words = self.words.clone().unwrap_or_default();
        let p = make_sentence_pick(&words, range, &self.sentence.marks, &self.sentence.name, &self.sentence.period_line).map_err(|e| format!("{e:#}"))?;
        if self.recipe.sentences.iter().any(|q| q.pattern == p.pattern && q.nth == p.nth) {
            return Err("This value is read already.".into());
        }
        self.recipe.sentences.push(p);
        self.sentence = SentenceDraft::default();
        Ok(())
    }

    /// S2: the table with its heading lines one by one, every cell clickable: a number picks the value, a text cell of
    /// its row the row name, a heading the column name. Picked values are marked.
    fn pick_grid(&mut self, ui: &mut egui::Ui, grid: &TableGrid, tk: &theme::Tokens) {
        let picked: Vec<(usize, usize)> = self.recipe.box_table.as_ref().map(|b| b.picks.iter().filter_map(|p| pick_position(grid, p)).collect()).unwrap_or_default();
        ui.label(egui::RichText::new("Click a number to pick it. Then click the cell of its row that names it, or the heading that names its column, to change the app's suggestion.").color(tk.muted));
        if let Some(d) = self.pick {
            let cell = |r: usize, c: usize| grid.rows.get(r).and_then(|x| x.get(c)).cloned().unwrap_or_default();
            let head = grid.head_cells.get(d.head_line).and_then(|l| l.get(d.head_col)).cloned().unwrap_or_default();
            let mut add = false;
            let mut cancel = false;
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(format!("Value: {}", cell(d.row, d.value_col))).strong());
                    ui.separator();
                    ui.label(format!("Row name: {}", cell(d.row, d.row_col)));
                    ui.separator();
                    ui.label(format!("Column name: {head} (heading line {})", d.head_line + 1));
                    add = ui.button("Add this value").clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });
            if add {
                if let Err(e) = self.add_pick() {
                    self.message = Some(e);
                }
            }
            if cancel {
                self.pick = None;
            }
        }
        if let Some(m) = &self.message {
            theme::warning_label(ui, m);
        }
        let draft = self.pick;
        let mut clicked: Option<(bool, usize, usize)> = None;
        egui::ScrollArea::both().id_salt("pdf_maker_pick_grid").max_height(self.page_h()).auto_shrink([false, true]).show(ui, |ui| {
            egui::Grid::new("pdf_maker_pick_rows").striped(true).show(ui, |ui| {
                for (li, line) in grid.head_cells.iter().enumerate() {
                    ui.label(egui::RichText::new(format!("H{}", li + 1)).color(tk.muted)).on_hover_text(format!("Heading line {}", li + 1));
                    for (c, cell) in line.iter().enumerate() {
                        let on = draft.is_some_and(|d| d.head_line == li && d.head_col == c);
                        let text = egui::RichText::new(cell.as_str()).strong();
                        if !cell.is_empty() && ui.selectable_label(on, text).on_hover_text("Use this as the column name").clicked() {
                            clicked = Some((true, li, c));
                        } else if cell.is_empty() {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
                for (n, row) in grid.rows.iter().take(theme::PDF_PREVIEW_ROWS).enumerate() {
                    ui.label(egui::RichText::new((n + 1).to_string()).color(tk.muted));
                    for (c, cell) in row.iter().enumerate() {
                        if cell.is_empty() {
                            ui.label("");
                            continue;
                        }
                        let number = grid.kinds.get(c) == Some(&ColumnKind::Number);
                        let on = draft.is_some_and(|d| d.row == n && (d.value_col == c || d.row_col == c));
                        let done = picked.contains(&(n, c));
                        let text = if done { egui::RichText::new(format!("\u{2713} {cell}")).color(tk.success).strong() } else { egui::RichText::new(cell.as_str()) };
                        let hint = if number { "Pick this value" } else { "Use this as the row name" };
                        if ui.selectable_label(on, text).on_hover_text(hint).clicked() {
                            clicked = Some((false, n, c));
                        }
                    }
                    ui.end_row();
                }
            });
        });
        if grid.rows.len() > theme::PDF_PREVIEW_ROWS {
            ui.label(egui::RichText::new(format!("The first {} of {} rows are shown.", theme::PDF_PREVIEW_ROWS, grid.rows.len())).color(tk.muted));
        }
        if let Some((head, a, c)) = clicked {
            self.pick_click(grid, head, a, c);
        }
    }

    /// S2: a click in the picking table: a heading (line `a`) or a cell (row `a`), column `c`.
    pub fn pick_click(&mut self, grid: &TableGrid, head: bool, a: usize, c: usize) {
        self.message = None;
        if head {
            match self.pick.as_mut() {
                Some(d) => {
                    d.head_line = a;
                    d.head_col = c;
                }
                None => self.message = Some("Click the number first, then the heading that names its column.".into()),
            }
            return;
        }
        if grid.kinds.get(c) == Some(&ColumnKind::Number) {
            self.pick = Some(PickDraft::suggest(grid, a, c));
            return;
        }
        match self.pick.as_mut() {
            Some(d) if d.row == a => d.row_col = c,
            Some(_) => self.message = Some("The row name must be in the same row as the value.".into()),
            None => self.message = Some("Click the number first, then the cell that names its row.".into()),
        }
    }

    /// S3: the values of a recipe of sentences on this file, or why they don't read.
fn sentence_observations(r: &PdfTableRecipe, scan: &PdfScan) -> Result<Vec<micro_parquet::pdf_publications::TidyObservation>, String> {
    if r.sentences.is_empty() {
        return Err("Read at least one value from a sentence first.".into());
    }
    read_sentences(r, &scan.boxes, &scan.issue).map(|res| res.observations).map_err(|e| format!("{e:#}"))
}

/// S2: adds the value being picked to the table's picks.
    pub fn add_pick(&mut self) -> Result<(), String> {
        let Some(d) = self.pick else { return Err("Click a number in the table first.".into()) };
        let Some(Ok(grid)) = &self.preview else { return Err("The box does not read as a table yet.".into()) };
        let Some(bt) = self.recipe.box_table.as_mut() else { return Err("Draw a box round the table first.".into()) };
        push_pick(bt, grid, d)?;
        self.pick = None;
        Ok(())
    }

    /// The settings of the table being marked (on the right, under the checks).
    pub fn controls(&mut self, ui: &mut egui::Ui, scan: &PdfScan, tk: &theme::Tokens) {
        if self.sentence_mode {
            self.sentence_controls(ui, tk);
            return;
        }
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
            ui.add(egui::DragValue::new(&mut bt.header_lines).range(0..=theme::PDF_MAX_HEADING_LINES))
                .on_hover_text("How many lines at the top of the box are headings. A heading printed over several columns heads each of them: joined with the heading under it (\"Percentage change \u{00B7} Oct 26 over Jun 26\"), or numbered (\"19 October 2025 \u{00B7} 1\", \"\u{00B7} 2\") when nothing is printed under it.");
        });
        // R22: a recipe saved before R22 keeps the rules it was made with until the user moves it on.
        if bt.cell_rules < CELL_RULES {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("This recipe reads with the rules it was saved with.").color(tk.muted));
                if ui
                    .button("Use the newer rules")
                    .on_hover_text("Small raised marks (P, R) stay with their text, rows are found by their baselines, numbers go to the column of their right edge, and a heading over several columns names each of them. Check the preview, then save.")
                    .clicked()
                {
                    bt.cell_rules = CELL_RULES;
                    let glued = glue_superscripts(&scan.boxes);
                    let lines = lines_in_with(&glued, &bt.area, self.recipe.row_tolerance, CELL_RULES);
                    let (h, _) = with_page_rules(&scan.rules, || suggest(&scan.boxes, &bt.area, self.recipe.row_tolerance, &self.recipe.rules.missing_tokens));
                    bt.header_lines = h.min(lines.len());
                }
            });
        }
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
        if ui.button("Draw the box again").on_hover_text("The next drag on the page draws a new box round the table").clicked() {
            self.redraw = true;
        }
        crate::ui::kit::controls::checkbox(ui, &mut bt.follow_headings, "Columns follow the headings").on_hover_text(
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
            crate::ui::kit::controls::checkbox(ui, &mut goes_on, "The table goes on to the next page").on_hover_text("Draw the rest of the table on the next page too; the column lines are the same on both pages");
        });
        let mut every = bt.every_page;
        ui.add_enabled_ui(!goes_on, |ui| {
            crate::ui::kit::controls::checkbox(ui, &mut every, "Read every page like this one").on_hover_text("For a file with one table per page (one month per page): every page with the anchor words is read the same way, as one table with a Page column");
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
        if bt.shape != TableShape::Picks {
            ui.label(egui::RichText::new("Output").strong());
            crate::ui::kit::controls::radio_value(ui, &mut bt.shape, TableShape::AsIs, "As it is (rows and columns like the PDF)");
            crate::ui::kit::controls::radio_value(ui, &mut bt.shape, TableShape::Long, "Long format (one row per number)");
        } else {
            let grid = match &self.preview {
                Some(Ok(g)) => Some(g),
                _ => None,
            };
            picks_ui(ui, bt, grid, tk);
        }
        ui.add_space(theme::SPACE_S);
        ui.label(egui::RichText::new("Rules").strong());
        crate::ui::kit::controls::checkbox(ui, &mut self.recipe.rules.join_wrapped_labels, "Names run onto two lines").on_hover_text("A name printed over two lines with its numbers beside one of them is read as one row");
        if self.recipe.rules.join_wrapped_labels {
            ui.horizontal(|ui| {
                ui.label("Section headings contain");
                ui.add(egui::TextEdit::singleline(&mut self.headings_text).hint_text("Banks").desired_width(theme::PDF_MAKER_FIELD_W));
            });
        }
        crate::ui::kit::controls::checkbox(ui, &mut self.recipe.rules.strip_serial_numbers, "Drop serial numbers in front of names");
        if crate::ui::kit::controls::checkbox(ui, &mut self.year_from_title, "Add the year from the title to headings").on_hover_text("A heading such as \"01-04 July\" gets the year of the title above the table").changed() {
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
            if crate::ui::kit::controls::checkbox(ui, &mut drop, "Leave out Total and Sub Total rows").on_hover_text("Otherwise they are kept and marked, so they are never added in with the rows they total").changed() {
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

    /// The page's height in the dialog: what the body leaves, never less than a usable minimum.
    fn page_h(&self) -> f32 {
        self.view_h.max(theme::PDF_SENTENCE_LIST_MIN_H)
    }

    /// S1: the page in its own native window, with the marked table under it. Closing the window brings the
    /// page back into the dialog. A backend without windows also docks it back.
    pub fn popout(&mut self, ctx: &egui::Context, scan: &PdfScan, tk: &theme::Tokens) {
        if !self.popped {
            return;
        }
        let builder = egui::ViewportBuilder::default()
            .with_title(format!("{} \u{2014} PDF page", micro_parquet::edition::APP_NAME))
            .with_inner_size(theme::PDF_POPOUT_SIZE)
            .with_min_inner_size(theme::PDF_POPOUT_MIN_SIZE)
            .with_resizable(true)
            .with_maximize_button(true)
            .with_minimize_button(true);
        ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("pdf_page_popout"), builder, |ui, class| {
            if class == egui::ViewportClass::EmbeddedWindow || ui.input(|i| i.viewport().close_requested()) {
                self.popped = false;
                return;
            }
            self.popout_ui(ui, scan, tk);
        });
    }

    /// What fills the page's own window (tests draw it in a headless window of its size).
    pub fn popout_ui(&mut self, ui: &mut egui::Ui, scan: &PdfScan, tk: &theme::Tokens) {
        self.refresh(scan);
        self.sync_tool();
        egui::Panel::bottom("pdf_popout_table").resizable(true).default_size(theme::PDF_POPOUT_TABLE_H).show(ui, |ui| {
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| match &self.preview {
                Some(Ok(grid)) => grid_preview(ui, grid, tk),
                Some(Err(e)) => theme::error_label(ui, e),
                None => {
                    ui.label(egui::RichText::new("Draw a box round the table to see it read here.").color(tk.muted));
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.add_enabled(self.zoom > theme::PDF_ZOOM_MIN, egui::Button::new("\u{2212}")).on_hover_text("Zoom out").clicked() {
                    self.zoom_by(-1);
                }
                ui.label(format!("{}%", self.zoom));
                if ui.add_enabled(self.zoom < theme::PDF_ZOOM_MAX, egui::Button::new("+")).on_hover_text("Zoom in").clicked() {
                    self.zoom_by(1);
                }
            });
            let h = (ui.available_height() - theme::SPACE_S).max(theme::PDF_POPOUT_MIN_PAGE_H);
            self.page_ui(ui, scan, tk, h);
        });
    }

    /// The page at the zoom chosen (100 % = a PDF point to a point), centred in the pane with the prototype's p-6 round
    /// it; a page bigger than the pane scrolls.
    fn page_ui(&mut self, ui: &mut egui::Ui, scan: &PdfScan, tk: &theme::Tokens, view_h: f32) {
        let page = self.shown_page();
        let (pw, ph) = scan.page_size(page);
        let (pw, ph) = (pw.max(1.0) as f32, ph.max(1.0) as f32);
        let scale = self.zoom as f32 / theme::PDF_ZOOM_DEFAULT as f32;
        egui::ScrollArea::both()
            .id_salt("pdf_maker_page")
            .max_height(view_h)
            .scroll_source(egui::scroll_area::ScrollSource { drag: egui::scroll_area::DragScroll::Never, ..Default::default() })
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let pad = theme::PDF_PANE_PAD;
                let left = ((ui.available_width() - pw * scale) * theme::HALF).max(pad);
                ui.add_space(pad);
                ui.horizontal(|ui| {
                    ui.add_space(left);
                    self.page_canvas(ui, scan, page, scale, ph, tk);
                    ui.add_space(pad);
                });
                ui.add_space(pad);
            });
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
                // v6 D4 "Lines & edges": the box's edges are dragged here (the column guides have their own mode).
                if resp.drag_started() {
                    self.drag_edge = origin.and_then(near_edge);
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
                }
                if resp.drag_stopped() {
                    self.drag_edge = None;
                }
                if let Some(e) = self.drag_edge.or_else(|| pointer.and_then(near_edge)) {
                    ui.ctx().set_cursor_icon(if matches!(e, Edge::Left | Edge::Right) { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
                }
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
                }
                if resp.dragged() {
                    if let (Some(i), Some(p), Some(a)) = (self.drag_divider, pointer, active) {
                        let x = snap_to_border(scan, &a, to_pdf(p).0, (grab / scale) as f64);
                        if let Some(d) = self.recipe.box_table.as_mut().and_then(|bt| bt.dividers.get_mut(i)) {
                            *d = x;
                        }
                    }
                }
                if resp.drag_stopped() {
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
                        if near(p, &dividers).is_none() && x > a.x_min && x < a.x_max && y > a.y_bottom && y < a.y_top {
                            let x = snap_to_border(scan, &a, x, (grab / scale) as f64);
                            if let Some(bt) = self.recipe.box_table.as_mut() {
                                bt.dividers.push(x);
                                bt.dividers.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                            }
                        }
                    }
                }
                if pointer.is_some_and(|p| near(p, &dividers).is_some()) || self.drag_divider.is_some() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                }
            }
        }

        // Drawing. The page is paper in both themes (the prototype's bg-white page with a slate-300 border and shadow-lg).
        let paper = theme::tokens(false);
        ui.painter().add(theme::pdf_page_shadow().as_shape(rect, 0.0));
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        painter.rect_filled(rect, 0.0, paper.surface);
        painter.rect_stroke(rect, 0.0, egui::Stroke::new(theme::PDF_PREVIEW_LINE, theme::pdf_page_border()), egui::StrokeKind::Middle);
        if let Some(bt) = &self.recipe.box_table {
            let shown = if self.part == 1 { bt.next_area } else { Some(bt.area) };
            if let Some(a) = shown.filter(|a| a.page == page) {
                let r = area_rect(&a);
                painter.rect_filled(r, theme::PDF_BOX_RADIUS, tk.accent_soft);
                if self.part == 0 {
                    if let Some(Ok(grid)) = &self.preview {
                        if let (Some(top), Some(last)) = (grid.heading_y.first(), grid.heading_y.last()) {
                            let hb = egui::Rect::from_two_pos(to_screen(a.x_min, *top + theme::PDF_ROW_ABOVE_PT), to_screen(a.x_max, *last - theme::PDF_ROW_BELOW_PT));
                            painter.rect_filled(hb.intersect(r), 0.0, tk.selector_on_bg);
                        }
                    }
                }
                painter.rect_stroke(r, theme::PDF_BOX_RADIUS, egui::Stroke::new(theme::PDF_PREVIEW_LINE, tk.accent.gamma_multiply(theme::PDF_BOX_BORDER_ALPHA)), egui::StrokeKind::Middle);
                // v6 D4: the column guides: a line in the accent with its number in a round handle on the box's top edge
                // (the prototype's w-0.5 line and w-4 h-4 numbered circle).
                let guides: Vec<f32> = bands(&MarkedArea { x_min: a.x_min, x_max: a.x_max, ..bt.area }, &bt.dividers).iter().skip(1).map(|(x0, _)| to_screen(*x0, 0.0).x).collect();
                for (i, x) in guides.iter().enumerate() {
                    painter.line_segment([egui::pos2(*x, r.top()), egui::pos2(*x, r.bottom())], egui::Stroke::new(theme::PDF_GUIDE_W, tk.accent));
                    let c = egui::pos2(*x, r.top());
                    painter.circle_filled(c, theme::PDF_GUIDE_DOT * theme::HALF, tk.accent);
                    painter.text(c, egui::Align2::CENTER_CENTER, (i + 1).to_string(), egui::FontId::new(theme::PDF_GUIDE_NUM, theme::family_bold()), egui::Color32::WHITE);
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
                if self.tool == MakerTool::Rows {
                    let h = theme::PDF_EDGE_HANDLE_PX;
                    for c in [r.left_center(), r.right_center(), r.center_top(), r.center_bottom()] {
                        let hr = egui::Rect::from_center_size(c, egui::vec2(h, h));
                        painter.rect_filled(hr, 0.0, tk.accent);
                        painter.rect_stroke(hr, 0.0, egui::Stroke::new(theme::PDF_PREVIEW_LINE, tk.surface), egui::StrokeKind::Middle);
                    }
                }
            }
        }
        // R21: the recipe's other tables on this page, outlined and named, so the next box is drawn beside them.
        for (i, d) in self.drafts().iter().enumerate().filter(|(i, _)| *i != self.current) {
            let Some(bt) = &d.recipe.box_table else { continue };
            for a in [Some(bt.area), bt.next_area].into_iter().flatten().filter(|a| a.page == page) {
                let r = area_rect(&a);
                painter.rect_stroke(r, 0.0, egui::Stroke::new(theme::PDF_PREVIEW_LINE, tk.muted), egui::StrokeKind::Middle);
                painter.text(r.left_top() + egui::vec2(0.0, -theme::SPACE_XS), egui::Align2::LEFT_BOTTOM, d.label(i), egui::FontId::proportional(theme::PDF_OTHER_TABLE_LABEL_PX), tk.muted);
            }
        }
        if let (Some(a), Some(b)) = (self.drag_from, self.drag_to) {
            let r = egui::Rect::from_two_pos(to_screen(a.0, a.1), to_screen(b.0, b.1));
            painter.rect_stroke(r, 0.0, egui::Stroke::new(theme::PDF_PREVIEW_STROKE, tk.accent), egui::StrokeKind::Middle);
        }
        paint_page_content(&painter, scan, page, rect, scale, ph, &paper);
    }
}

/// The page as the PDF prints it: its ruled lines (cell borders), then every piece of text at its
/// own position and size, sitting on its baseline. Text never runs past the width it has on the
/// PDF: the app's font is narrower or wider than the PDF's, so a piece that would is drawn smaller.
pub fn paint_page_content(painter: &egui::Painter, scan: &PdfScan, page: usize, rect: egui::Rect, scale: f32, ph: f32, tk: &theme::Tokens) {
    let to_screen = |x: f64, y: f64| egui::pos2(rect.left() + x as f32 * scale, rect.top() + (ph - y as f32) * scale);
    let rule = egui::Stroke::new(theme::PDF_PREVIEW_LINE, tk.border);
    for r in scan.page_rules(page) {
        painter.line_segment([to_screen(r.x0, r.y0), to_screen(r.x1, r.y1)], rule);
    }
    let clip = painter.clip_rect();
    for b in scan.page_boxes(page) {
        let at = to_screen(b.x, b.y);
        if at.y < clip.top() - theme::PDF_TEXT_CULL_PX || at.y > clip.bottom() + theme::PDF_TEXT_CULL_PX || at.x > clip.right() {
            continue;
        }
        let pt = if b.size > 0.0 { b.size as f32 } else { theme::PDF_PREVIEW_TEXT_PT };
        let mut px = (pt * scale).max(theme::PDF_PREVIEW_TEXT_MIN);
        let mut galley = painter.layout_no_wrap(b.text.clone(), egui::FontId::proportional(px), tk.ink2);
        let room = b.w as f32 * scale;
        if b.w > 0.0 && galley.size().x > room * theme::PDF_TEXT_FIT_SLACK {
            px = (px * room / galley.size().x).max(theme::PDF_PREVIEW_TEXT_MIN);
            galley = painter.layout_no_wrap(b.text.clone(), egui::FontId::proportional(px), tk.ink2);
        }
        let baseline = galley.rows.first().and_then(|r| r.glyphs.first()).map_or(galley.size().y * theme::PDF_BASELINE_SHARE, |g| g.pos.y);
        painter.galley(egui::pos2(at.x, at.y - baseline), galley, tk.ink2);
    }
}

/// The x of the PDF's own column border (a vertical ruled line crossing the box) within `reach_pt`
/// of `x`, so a column line dropped near a border sits exactly on it.
pub fn snap_to_border(scan: &PdfScan, area: &MarkedArea, x: f64, reach_pt: f64) -> f64 {
    scan.page_rules(area.page)
        .filter(|r| r.is_vertical() && r.y0.min(r.y1) < area.y_top && r.y0.max(r.y1) > area.y_bottom)
        .map(|r| r.x0)
        .filter(|rx| (rx - x).abs() <= reach_pt && *rx > area.x_min && *rx < area.x_max)
        .min_by(|a, b| (a - x).abs().partial_cmp(&(b - x).abs()).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or(x)
}

/// S2: adds the value being picked to the table's picks (refused when it is picked already or would not be found again).
fn push_pick(bt: &mut BoxTable, grid: &TableGrid, d: PickDraft) -> Result<(), String> {
    let p = make_pick(bt, grid, d.row, d.value_col, d.row_col, d.head_line, d.head_col).map_err(|e| format!("{e:#}"))?;
    if bt.picks.iter().any(|q| q.row_text == p.row_text && q.row_nth == p.row_nth && q.value_col == p.value_col) {
        return Err("This value is picked already.".into());
    }
    bt.picks.push(p);
    Ok(())
}

/// S2: the picked values of the table: each with a box for the name it is imported under, and a button to take it out.
fn picks_ui(ui: &mut egui::Ui, bt: &mut BoxTable, grid: Option<&TableGrid>, tk: &theme::Tokens) {
    let Some(grid) = grid else {
        ui.label(egui::RichText::new("The box must read as a table before values can be picked.").color(tk.muted));
        return;
    };
    if bt.picks.is_empty() {
        // v6 D4: the table pane says so above the settings
        return;
    }
    ui.label(egui::RichText::new(format!("Picked values ({})", bt.picks.len())).strong());
    let mut take = None;
    for (i, p) in bt.picks.iter_mut().enumerate() {
        let value = pick_position(grid, p).and_then(|(r, c)| grid.rows.get(r).and_then(|x| x.get(c)).cloned()).unwrap_or_default();
        ui.horizontal(|ui| {
            if ui.small_button("\u{00D7}").on_hover_text("Take this value out").clicked() {
                take = Some(i);
            }
            let hint = pick_row_name(p);
            ui.add(egui::TextEdit::singleline(&mut p.name).hint_text(hint).desired_width(theme::PDF_RENAME_W)).on_hover_text("The name the value is imported under");
        });
        ui.label(egui::RichText::new(format!("{} \u{00B7} {value}", p.head_printed)).color(tk.muted));
    }
    if let Some(i) = take {
        bt.picks.remove(i);
    }
}

/// The table as read: headings and rows, numbers on the right.
pub fn grid_preview(ui: &mut egui::Ui, grid: &TableGrid, tk: &theme::Tokens) {
    let n_num = grid.kinds.iter().filter(|k| **k == ColumnKind::Number).count();
    ui.label(format!("{} rows \u{00D7} {} columns ({n_num} of numbers) on page {}.", grid.rows.len(), grid.headings.len(), grid.page));
    // R22: the check after reading points at cells that look wrong (fix the marking, not the cell).
    let notes = check_cells(grid);
    if notes.is_empty() {
        ui.label(egui::RichText::new("Check: every cell reads as expected.").color(tk.success));
    } else {
        let n = notes.len();
        let head = if n == 1 { "Check: 1 cell to look at (marked below; point at it to see why).".to_string() } else { format!("Check: {n} cells to look at (marked below; point at one to see why).") };
        ui.label(egui::RichText::new(head).color(tk.warning).strong());
        egui::CollapsingHeader::new("What the check found").id_salt("pdf_maker_check").default_open(false).show(ui, |ui| {
            for note in notes.iter().take(theme::PDF_CHECK_LIST_MAX) {
                let col = grid.headings.get(note.col).map(String::as_str).unwrap_or("");
                ui.label(format!("Row {}, \"{col}\": {}", note.row + 1, note.why));
            }
            if n > theme::PDF_CHECK_LIST_MAX {
                ui.label(egui::RichText::new(format!("and {} more.", n - theme::PDF_CHECK_LIST_MAX)).color(tk.muted));
            }
        });
    }
    let note_at = |r: usize, c: usize| notes.iter().find(|n| n.row == r && n.col == c);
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
                    let note = note_at(n, c);
                    let text = match note {
                        Some(_) => egui::RichText::new(if cell.is_empty() { "\u{26A0}".to_string() } else { format!("\u{26A0} {cell}") }).color(tk.warning).strong(),
                        None => egui::RichText::new(cell),
                    };
                    let r = if grid.kinds.get(c) == Some(&ColumnKind::Number) {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(text)).inner
                    } else {
                        ui.label(text)
                    };
                    if let Some(note) = note {
                        r.on_hover_text(note.why.as_str());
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
