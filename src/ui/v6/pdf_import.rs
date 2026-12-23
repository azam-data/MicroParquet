//! v6 D4: the PDF import page (the prototype's renderPdfImportModal): a full-screen page over the app with a header (the
//! file, its page, the four ways of marking, zoom, Auto-Detect Guides, Pop out page, Save recipe, Load Table into Data
//! Studio), the saved recipes on the left, the page in the middle and the table read with its checks on the right.
//! The reading is the engine's (`pdf_publications`, `pdf_table_maker`, `pdf_sentences`); the table and checks shown are
//! worked out by `micro_parquet::pdf_checks`. This file only lays them out and passes the clicks on.

use std::sync::Arc;

use micro_parquet::pdf_checks::{grid_checks, guide_percents, observation_checks, table_of_grid, table_of_observations, Check, Mark, PreviewTable};
use micro_parquet::pdf_publications::{is_as_is, PdfScan, PdfTableRecipe, RecipeRunResult};
use micro_parquet::pdf_table_maker::{bands, MarkedArea, SavedRecipe, TableShape};

use super::model::{button, button_size, caps, colours, galley, line_h, mono, Look, Mc};
use super::top_bar::{seg, seg_height, seg_width, seg_with};
use crate::app::MicroParquetApp;
use crate::ui::pdf_maker::{paint_page_content, PdfMode};
use crate::ui::pdf_wizard::{recipe_reads, PdfWizard};
use crate::ui::theme;

/// The page's wording, in one place.
pub mod words {
    pub const BADGE: &str = "PDF Import";
    pub const NO_FILE: &str = "No file chosen";
    pub const ZOOM_OUT: &str = "\u{2212}";
    pub const ZOOM_IN: &str = "+";
    pub const AUTO_DETECT: &str = "Auto-Detect Guides";
    pub const AUTO_DETECT_TIP: &str = "Put back the app's own heading lines and column guides for the box";
    /// "⧉ Pop out page": the prototype's ⧉ is drawn with the icon font's two squares (the text font has no ⧉).
    pub const POP_OUT: &str = "\u{E1CA} Pop out page";
    /// The ✕ of the close button (the icon font's X; the text font has no ✕).
    pub const CLOSE: &str = "\u{E4F6}";
    pub const POP_OUT_TIP: &str = "Open the page in its own window";
    pub const SAVE: &str = "Save recipe";
    pub const SAVE_TIP: &str = "Saves the recipe so later issues of this publication are read by themselves";
    pub const LOAD: &str = "Load Table into Data Studio";
    pub const LOAD_TIP: &str = "Opens the table read as a new tab";
    pub const CLOSE_TIP: &str = "Close (Esc)";
    pub const SAVED_RECIPES: &str = "Saved recipes";
    pub const EDIT_RECIPES: &str = "Edit recipes\u{2026}";
    pub const INSPECT: &str = "Inspect layout\u{2026}";
    pub const INSPECT_TIP: &str = "Opens every piece of text in the file with its page and position, as a table: what a new recipe is written from. Nothing is imported.";
    pub const MAKES: &str = "This recipe makes";
    pub const ADD_TABLE: &str = "+ Add another table";
    pub const TAKE_OUT: &str = "Take this table out";
    pub const PREVIEW_TITLE: &str = "Live Extracted Table Preview";
    pub const CHECKS_TITLE: &str = "Extraction Quality Checks";
    pub const SETTINGS_TITLE: &str = "Settings for this table";
    pub const CHOOSE: &str = "Choose a PDF\u{2026}";
    pub const CHOOSE_TITLE: &str = "Choose a PDF publication";
    pub const CHOOSE_TEXT: &str = "Every saved recipe is tried on it. A table is imported only when its recipe reads it exactly, so a changed layout is refused, never guessed. A file no recipe reads opens here to be marked by hand.";
    pub const NEED_FILE: &str = "Choose a PDF first: a recipe is opened on a page of its publication";
    pub const NO_RECIPES: &str = "No saved recipes yet. A recipe you save is kept here for the next issue.";
    pub const RECIPES_DIALOG: &str = "Saved recipes";
}

/// The table and checks beside the page, worked out again only when the marking (or the table shown) changes.
#[derive(Default)]
pub struct PreviewCache {
    key: String,
    data: PreviewData,
}

impl PreviewCache {
    /// The check lines shown last (tests read the words shown on pointing).
    pub fn checks(&self) -> &[Check] {
        &self.data.checks
    }
}

#[derive(Default, Clone)]
struct PreviewData {
    /// The line under the pane's title ("Guides at: 24% · 52%").
    sub: String,
    table: Option<PreviewTable>,
    checks: Vec<Check>,
    /// Why the table does not read (shown in place of the table).
    error: Option<String>,
    /// What to do next, when there is nothing to show yet.
    hint: Option<String>,
}

/// What a click on the page asks for, done once the page is drawn.
enum Act {
    Close,
    ChooseFile,
    Load,
    Save,
    Inspect,
    Recipes,
    Mode(PdfMode),
    Page(usize),
    Zoom(i32),
    AutoDetect,
    PopOut,
    EditRecipe(usize),
}

impl MicroParquetApp {
    /// Draws the PDF import page when it is open (once a frame, with the other overlays).
    pub(crate) fn render_pdf_import(&mut self, ctx: &egui::Context) {
        if self.pdf_wizard.poll() {
            ctx.request_repaint();
        }
        if !self.pdf_wizard.open {
            return;
        }
        if self.pdf_wizard.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(theme::PDF_WIZARD_POLL_MS));
        }
        let m = colours(self.dark_mode);
        let tk = *theme::tokens(self.dark_mode);
        let mut act: Option<Act> = None;
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.pdf_wizard.recipes_open {
                self.pdf_wizard.recipes_open = false;
            } else {
                act = Some(Act::Close);
            }
        }
        let screen = ctx.content_rect();
        // the scrim (--scrim) over the app; it holds the clicks so nothing under the page is reached
        egui::Area::new(egui::Id::unique("pdf_import_scrim")).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(rect, 0.0, theme::search_scrim(self.dark_mode));
        });
        let size = egui::vec2(screen.width() * theme::PDF_PAGE_VW, screen.height() * theme::PDF_PAGE_VH);
        let dialog = egui::Rect::from_center_size(screen.center(), size);
        let w = &mut self.pdf_wizard;
        refresh_preview(w);
        egui::Area::new(egui::Id::unique("pdf_import_page")).order(egui::Order::Foreground).fixed_pos(dialog.min).show(ctx, |ui| {
            ui.set_clip_rect(dialog.expand(theme::PDF_PANE_PAD));
            ui.painter().add(m.shadow_lg.as_shape(dialog, theme::PDF_DIALOG_RADIUS));
            ui.painter().rect(dialog, theme::PDF_DIALOG_RADIUS, m.c.surface, theme::line(m.c.border), egui::StrokeKind::Middle);
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let inner = dialog.shrink(1.0);
            let head = egui::Rect::from_min_size(inner.min, egui::vec2(inner.width(), theme::PDF_HEAD_H));
            header(ui, head, w, &m, &mut act);
            let body = egui::Rect::from_min_max(egui::pos2(inner.left(), head.bottom()), inner.max);
            let unit = body.width() / theme::PDF_COLS;
            let side = egui::Rect::from_min_size(body.min, egui::vec2(unit * theme::PDF_SIDE_COLS, body.height()));
            let page = egui::Rect::from_min_max(egui::pos2(side.right(), body.top()), egui::pos2(side.right() + unit * theme::PDF_PAGE_COLS, body.bottom()));
            let table = egui::Rect::from_min_max(egui::pos2(page.right(), body.top()), body.max);
            ui.painter().rect_filled(page, 0.0, m.canvas);
            ui.painter().vline(side.right() - 0.5, side.y_range(), theme::line(m.c.border));
            ui.painter().vline(page.right() - 0.5, page.y_range(), theme::line(m.c.border));
            pane(ui, side, "pdf_import_side", |ui| sidebar(ui, w, &m, &mut act));
            pane(ui, page, "pdf_import_pagepane", |ui| page_pane(ui, w, &m, &tk, &mut act));
            pane(ui, table, "pdf_import_table", |ui| table_pane(ui, w, &m, &tk));
        });
        if self.pdf_wizard.recipes_open {
            self.recipes_dialog(ctx, &m, &tk);
        }
        if let (Some(scan), Some(mk)) = (self.pdf_wizard.scan.clone(), self.pdf_wizard.maker.as_mut()) {
            mk.popout(ctx, &scan, &tk);
        }
        self.pdf_import_act(act);
    }

    fn pdf_import_act(&mut self, act: Option<Act>) {
        let Some(act) = act else { return };
        let w = &mut self.pdf_wizard;
        w.notice = None;
        match act {
            Act::Close => self.pdf_wizard = PdfWizard::default(),
            Act::ChooseFile => {
                #[cfg(not(test))]
                if let Some(p) = rfd::FileDialog::new().add_filter("PDF publication", &["pdf"]).pick_file() {
                    self.open_pdf_wizard_on(p);
                }
            }
            Act::Load => {
                let res = if self.pdf_wizard.maker.is_some() { self.pdf_wizard_import_marked(false) } else { self.pdf_wizard_import() };
                if let Err(e) = res {
                    self.status_message = format!("Could not import the PDF: {e}");
                    self.pdf_wizard.error = Some(e);
                }
            }
            Act::Save => {
                if let Err(e) = self.pdf_wizard_save_recipe() {
                    self.pdf_wizard.error = Some(e);
                }
            }
            Act::Inspect => {
                if let Err(e) = self.pdf_wizard_inspect() {
                    self.pdf_wizard.error = Some(e);
                }
            }
            Act::Recipes => {
                let dir = self.paths.root_dir.join("pdf_recipes");
                self.pdf_wizard.open_recipes(&dir);
            }
            Act::Mode(mode) => match w.maker.as_mut() {
                Some(mk) => mk.set_mode(mode),
                None => w.start_marking(mode),
            },
            Act::Page(p) => match (w.maker.as_mut(), w.scan.clone()) {
                (Some(mk), Some(scan)) => mk.go_to_page(&scan, p),
                (None, Some(scan)) => w.page = p.clamp(1, scan.pages.max(1)),
                _ => {}
            },
            Act::Zoom(steps) => match w.maker.as_mut() {
                Some(mk) => mk.zoom_by(steps),
                None => w.zoom = zoom_step(w.zoom, steps),
            },
            Act::AutoDetect => {
                if let (Some(mk), Some(scan)) = (w.maker.as_mut(), w.scan.clone()) {
                    if let Err(e) = mk.auto_detect(&scan) {
                        w.error = Some(e);
                    }
                }
            }
            Act::PopOut => {
                if let Some(mk) = w.maker.as_mut() {
                    mk.popped = true;
                }
            }
            Act::EditRecipe(i) => {
                if let Err(e) = w.edit_recipe(i) {
                    w.error = Some(e);
                }
            }
        }
    }

    /// "Edit recipes…": the saved recipes (open one in the editor, rename it, delete it) in the prototype's small dialog.
    fn recipes_dialog(&mut self, ctx: &egui::Context, m: &Mc, tk: &theme::Tokens) {
        let screen = ctx.content_rect();
        let size = egui::vec2(theme::PDF_RECIPES_DIALOG.x.min(screen.width()), theme::PDF_RECIPES_DIALOG.y.min(screen.height() * theme::PDF_PAGE_VH));
        let rect = egui::Rect::from_center_size(screen.center(), size);
        let dir = self.paths.root_dir.join("pdf_recipes");
        let w = &mut self.pdf_wizard;
        let area = egui::Area::new(egui::Id::unique("pdf_import_recipes")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
            ui.painter().add(m.shadow_lg.as_shape(rect, theme::PDF_DIALOG_RADIUS));
            ui.painter().rect(rect, theme::PDF_DIALOG_RADIUS, m.c.surface, theme::line(m.c.border), egui::StrokeKind::Middle);
            let head = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), theme::PDF_HEAD_H));
            let t = galley(ui, words::RECIPES_DIALOG, theme::PDF_FILE_TEXT, theme::family_semibold(), m.c.text, None);
            ui.painter().galley(egui::pos2(head.left() + theme::PDF_HEAD_PAD_X, head.center().y - t.size().y * theme::HALF), t, m.c.text);
            ui.painter().hline(head.x_range(), head.bottom() - 0.5, theme::line(m.c.border));
            let xs = button_size(ui, words::CLOSE, false);
            let x = egui::Rect::from_min_size(egui::pos2(head.right() - theme::PDF_HEAD_PAD_X - xs.x, head.center().y - xs.y * theme::HALF), xs);
            if ghost(ui, x, words::CLOSE, words::CLOSE_TIP, m).clicked() {
                w.recipes_open = false;
            }
            let body = egui::Rect::from_min_max(egui::pos2(rect.left(), head.bottom()), rect.max).shrink(theme::PDF_HEAD_PAD_X);
            ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
                egui::ScrollArea::vertical().id_salt("pdf_import_recipes_list").auto_shrink([false, false]).show(ui, |ui| {
                    w.recipes_ui(ui, &dir, tk);
                });
            });
        });
        ctx.move_to_top(area.response.layer_id);
    }
}

/// A pane of the body: a child ui over `rect`, clipped to it.
fn pane(ui: &mut egui::Ui, rect: egui::Rect, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).id_salt(id), |ui| {
        ui.set_clip_rect(rect);
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        add(ui);
    });
}

/// The zoom of the page shown while nothing is marked, one step of the prototype's control further.
fn zoom_step(zoom: u32, steps: i32) -> u32 {
    let z = zoom as i32 + steps * theme::PDF_ZOOM_STEP as i32;
    z.clamp(theme::PDF_ZOOM_MIN as i32, theme::PDF_ZOOM_MAX as i32) as u32
}

/// `pv-btn pv-btn-ghost`: no border or fill until pointed at.
fn ghost(ui: &mut egui::Ui, rect: egui::Rect, label: &str, tip: &str, m: &Mc) -> egui::Response {
    ghost_sized(ui, rect, label, tip, theme::BTN_TEXT, true, m)
}

fn ghost_sized(ui: &mut egui::Ui, rect: egui::Rect, label: &str, tip: &str, size: f32, enabled: bool, m: &Mc) -> egui::Response {
    let resp = ui.interact(rect, ui.scope_id().with(("pdf_ghost", label, rect.min.x as i32)), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    if enabled && resp.hovered() {
        ui.painter().rect_filled(rect, theme::XS_BTN_RADIUS, m.c.hover);
    }
    let ink = if !enabled {
        m.c.muted
    } else if resp.hovered() {
        m.c.text
    } else {
        m.c.text2
    };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, egui::FontId::new(size, theme::family_medium()), ink);
    resp.on_hover_text(tip)
}

/// The mode the switch shows as chosen: the marking's, or (for a table a recipe read) the way its recipe reads.
fn shown_mode(w: &PdfWizard) -> Option<PdfMode> {
    if let Some(mk) = &w.maker {
        return Some(mk.mode);
    }
    let scan = w.scan.as_ref()?;
    let (r, _) = scan.matched().get(w.focus).copied()?;
    Some(if !r.sentences.is_empty() {
        PdfMode::Sentences
    } else if r.box_table.as_ref().is_some_and(|b| b.shape == TableShape::Picks) {
        PdfMode::PickedValues
    } else {
        PdfMode::ColumnGuides
    })
}

/// The page shown: the marking's, or the page of the table a recipe read.
fn shown_page(w: &PdfWizard) -> usize {
    w.maker.as_ref().map_or(w.page, |mk| mk.shown_page())
}

/// The header: "PDF Import", the file, its page, the four modes on the left; zoom and the page's buttons on the right.
fn header(ui: &mut egui::Ui, rect: egui::Rect, w: &mut PdfWizard, m: &Mc, act: &mut Option<Act>) {
    let c = &m.c;
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, theme::line(c.border));
    let cy = rect.center().y;
    // the right side first, from the right edge
    let mut x = rect.right() - theme::PDF_HEAD_PAD_X;
    let xs = button_size(ui, words::CLOSE, false);
    let close = egui::Rect::from_min_size(egui::pos2(x - xs.x, cy - xs.y * theme::HALF), xs);
    if ghost(ui, close, words::CLOSE, words::CLOSE_TIP, m).clicked() {
        *act = Some(Act::Close);
    }
    x = close.left() - theme::PDF_HEAD_GAP_R;
    let marking = w.maker.as_ref();
    let has_scan = w.scan.is_some();
    let load_off = match marking {
        Some(mk) if !mk.ready() => Some("Mark a table that reads first (see the checks on the right)"),
        Some(_) => None,
        None if !has_scan => Some(words::NEED_FILE),
        None if w.ticked.is_empty() => Some("Tick at least one table to import"),
        None => None,
    };
    let save_off = match marking {
        Some(mk) if !mk.ready() => Some("Mark a table that reads first"),
        Some(_) => None,
        None if has_scan => Some("The tables shown were read by saved recipes already. Choose a mode to change one"),
        None => Some(words::NEED_FILE),
    };
    let guides_box = marking.is_some_and(|mk| mk.recipe.box_table.is_some() && matches!(mk.mode, PdfMode::ColumnGuides | PdfMode::LinesEdges));
    let auto_off = if guides_box { None } else { Some("Draw a box round a table in Column guides or Lines & edges first") };
    let pop_off = match marking {
        Some(mk) if mk.sentence_mode => Some("Values from sentences are picked from the page's sentences, not the page picture"),
        Some(mk) if mk.popped => Some("The page is open in its own window already"),
        Some(_) => None,
        None => Some("Choose a mode to mark the page first"),
    };
    let buttons: [(&str, &str, Look, Option<&str>, Act); 4] = [
        (words::LOAD, words::LOAD_TIP, Look::Primary, load_off, Act::Load),
        (words::SAVE, words::SAVE_TIP, Look::Plain, save_off, Act::Save),
        (words::POP_OUT, words::POP_OUT_TIP, Look::Plain, pop_off, Act::PopOut),
        (words::AUTO_DETECT, words::AUTO_DETECT_TIP, Look::Plain, auto_off, Act::AutoDetect),
    ];
    for (label, tip, look, off, a) in buttons {
        let s = button_size(ui, label, false);
        let r = egui::Rect::from_min_size(egui::pos2(x - s.x, cy - s.y * theme::HALF), s);
        let resp = button(ui, r, label, look, false, off, m);
        if off.is_none() && resp.on_hover_text(tip).clicked() {
            *act = Some(a);
        }
        x = r.left() - theme::PDF_HEAD_GAP_R;
    }
    // the zoom group
    let zoom = w.maker.as_ref().map_or(w.zoom, |mk| mk.zoom);
    let b = button_size(ui, words::ZOOM_OUT, true);
    let group_w = 2.0 * b.x + theme::PDF_ZOOM_LABEL_W + 2.0 * theme::PDF_ZOOM_GAP + 2.0 * theme::PDF_ZOOM_PAD.x + 2.0;
    let group_h = b.y + 2.0 * theme::PDF_ZOOM_PAD.y + 2.0;
    let group = egui::Rect::from_min_size(egui::pos2(x - group_w, cy - group_h * theme::HALF), egui::vec2(group_w, group_h));
    ui.painter().rect(group, theme::PDF_ZOOM_RADIUS, c.elevated, theme::line(c.border), egui::StrokeKind::Middle);
    let minus = egui::Rect::from_min_size(egui::pos2(group.left() + 1.0 + theme::PDF_ZOOM_PAD.x, cy - b.y * theme::HALF), b);
    let label = egui::Rect::from_min_size(egui::pos2(minus.right() + theme::PDF_ZOOM_GAP, minus.top()), egui::vec2(theme::PDF_ZOOM_LABEL_W, b.y));
    let plus = egui::Rect::from_min_size(egui::pos2(label.right() + theme::PDF_ZOOM_GAP, minus.top()), b);
    if ghost_sized(ui, minus, words::ZOOM_OUT, "Zoom out", theme::XS_BTN_TEXT, has_scan && zoom > theme::PDF_ZOOM_MIN, m).clicked() {
        *act = Some(Act::Zoom(-1));
    }
    ui.painter().text(label.center(), egui::Align2::CENTER_CENTER, format!("{zoom}%"), egui::FontId::new(theme::PDF_PAGE_TEXT, mono()), c.text);
    if ghost_sized(ui, plus, words::ZOOM_IN, "Zoom in", theme::XS_BTN_TEXT, has_scan && zoom < theme::PDF_ZOOM_MAX, m).clicked() {
        *act = Some(Act::Zoom(1));
    }
    let right_edge = group.left() - theme::PDF_HEAD_GAP_R;

    // the left side
    let mut x = rect.left() + theme::PDF_HEAD_PAD_X;
    let badge = galley(ui, words::BADGE, theme::PDF_BADGE_TEXT, theme::family_semibold(), c.accent, None);
    let br = egui::Rect::from_min_size(egui::pos2(x, cy - (badge.size().y + 2.0 * theme::PDF_BADGE_PAD.y) * theme::HALF), badge.size() + 2.0 * theme::PDF_BADGE_PAD);
    ui.painter().rect_filled(br, theme::PDF_BADGE_RADIUS, c.accent_soft);
    ui.painter().galley(br.min + theme::PDF_BADGE_PAD, badge, c.accent);
    x = br.right() + theme::PDF_HEAD_GAP_L;
    let labels: Vec<&str> = PdfMode::ALL.iter().map(|md| md.label()).collect();
    let sw = seg_width(ui, &labels);
    let page_text = w.scan.as_ref().map(|s| format!("Page {} of {}", shown_page(w), s.pages));
    let pg = page_text.as_ref().map(|t| galley(ui, t, theme::PDF_PAGE_TEXT, egui::FontFamily::Proportional, c.muted, None));
    let pg_w = pg.as_ref().map_or(0.0, |g| g.size().x + theme::PDF_HEAD_GAP_L);
    // the file's name gets what is left; it is cut with "…" in a narrow window
    let name_room = (right_edge - x - pg_w - theme::PDF_SEG_LEAD - sw - theme::PDF_HEAD_GAP_L).max(0.0);
    let name = w.scan.as_ref().and_then(|s| s.path.file_name().and_then(|n| n.to_str()).map(str::to_string)).unwrap_or_else(|| words::NO_FILE.to_string());
    let ng = galley(ui, &name, theme::PDF_FILE_TEXT, theme::family_semibold(), c.text, Some(name_room));
    let nw = ng.size().x.min(name_room);
    if name_room > 0.0 {
        ui.painter().with_clip_rect(egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(name_room, rect.height()))).galley(egui::pos2(x, cy - ng.size().y * theme::HALF), ng, c.text);
        x += nw + theme::PDF_HEAD_GAP_L;
    }
    ui.interact(br, egui::Id::unique("pdf_import_file_tip"), egui::Sense::hover()).on_hover_text(&name);
    if let Some(g) = pg {
        let gw = g.size().x;
        ui.painter().galley(egui::pos2(x, cy - g.size().y * theme::HALF), g, c.muted);
        x += gw + theme::PDF_HEAD_GAP_L;
    }
    let seg_rect = egui::Rect::from_min_size(egui::pos2(x + theme::PDF_SEG_LEAD, cy - seg_height() * theme::HALF), egui::vec2(sw, seg_height()));
    let chosen = shown_mode(w);
    let items: Vec<(&str, bool)> = PdfMode::ALL.iter().map(|md| (md.label(), chosen == Some(*md))).collect();
    if has_scan {
        if let Some(i) = seg_with(ui, "pdf_import_modes", seg_rect, &items, "How the page is marked", c, w.maker.is_none()) {
            *act = PdfMode::ALL.get(i).map(|md| Act::Mode(*md));
        }
    } else {
        ui.add_enabled_ui(false, |ui| seg(ui, "pdf_import_modes", seg_rect, &items, words::NEED_FILE, c));
    }
}

/// The saved recipes: one entry per publication (its tables are read together), the one in use marked.
fn sidebar(ui: &mut egui::Ui, w: &mut PdfWizard, m: &Mc, act: &mut Option<Act>) {
    let c = &m.c;
    let rect = ui.max_rect();
    egui::ScrollArea::vertical().id_salt("pdf_import_side_scroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let pad = theme::PDF_SIDE_PAD;
        let inner_w = rect.width() - 2.0 * pad;
        ui.add_space(pad);
        let left = ui.cursor().left() + pad;
        let row = |ui: &mut egui::Ui, h: f32| -> egui::Rect {
            let (r, _) = ui.allocate_exact_size(egui::vec2(rect.width(), h), egui::Sense::hover());
            egui::Rect::from_min_size(egui::pos2(left, r.top()), egui::vec2(inner_w, h))
        };
        let head = caps(ui, words::SAVED_RECIPES, theme::PDF_SIDE_HEAD_TEXT, c.muted);
        let hr = row(ui, head.size().y + theme::PDF_SIDE_HEAD_PAD);
        ui.painter().galley(egui::pos2(hr.left() + theme::PDF_SIDE_HEAD_PAD, hr.top()), head, c.muted);
        ui.add_space(theme::PDF_SIDE_GAP);
        let groups = recipe_groups(&w.saved);
        let active_pub = active_publication(w);
        if groups.is_empty() {
            let job = egui::text::LayoutJob::simple(words::NO_RECIPES.to_string(), egui::FontId::new(theme::PDF_RECIPE_SUB_TEXT, egui::FontFamily::Proportional), c.muted, inner_w - 2.0 * theme::PDF_RECIPE_PAD);
            let wrapped = ui.fonts_mut(|f| f.layout_job(job));
            let r = row(ui, wrapped.size().y + 2.0 * theme::PDF_RECIPE_PAD);
            ui.painter().galley(r.min + egui::vec2(theme::PDF_RECIPE_PAD, theme::PDF_RECIPE_PAD), wrapped, c.muted);
            ui.add_space(theme::PDF_SIDE_GAP);
        }
        for (publication, first, title, sub) in &groups {
            let h = line_h(theme::PDF_RECIPE_TEXT) + line_h(theme::PDF_RECIPE_SUB_TEXT) + 2.0 * theme::PDF_RECIPE_PAD;
            let r = row(ui, h);
            let resp = ui.interact(r, egui::Id::unique(("pdf_recipe", publication.as_str())), if w.scan.is_some() { egui::Sense::click() } else { egui::Sense::hover() });
            let on = active_pub.as_deref() == Some(publication.as_str());
            if on {
                ui.painter().rect_filled(r, theme::PDF_RECIPE_RADIUS, c.accent_soft);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, theme::PDF_RECIPE_RADIUS, c.hover);
            }
            let ink = if on { c.accent } else { c.text };
            let tw = inner_w - 2.0 * theme::PDF_RECIPE_PAD;
            let t = galley(ui, title, theme::PDF_RECIPE_TEXT, theme::family_medium(), ink, Some(tw));
            ui.painter().galley(r.min + egui::vec2(theme::PDF_RECIPE_PAD, theme::PDF_RECIPE_PAD), t, ink);
            let s = galley(ui, sub, theme::PDF_RECIPE_SUB_TEXT, egui::FontFamily::Proportional, c.muted, Some(tw));
            ui.painter().galley(r.min + egui::vec2(theme::PDF_RECIPE_PAD, theme::PDF_RECIPE_PAD + line_h(theme::PDF_RECIPE_TEXT)), s, c.muted);
            let resp = if w.scan.is_some() { resp.on_hover_text("Open this recipe on the page, to check or change it") } else { resp.on_hover_text(words::NEED_FILE) };
            if resp.clicked() {
                *act = Some(Act::EditRecipe(*first));
            }
            ui.add_space(theme::PDF_SIDE_GAP);
        }
        let bs = button_size(ui, words::EDIT_RECIPES, true);
        let r = row(ui, bs.y);
        if button(ui, r, words::EDIT_RECIPES, Look::Plain, true, None, m).on_hover_text("Rename or delete the recipes you saved, or open one in the editor").clicked() {
            *act = Some(Act::Recipes);
        }
        if w.scan.is_some() {
            ui.add_space(theme::PDF_SIDE_GAP);
            let r = row(ui, bs.y);
            if button(ui, r, words::INSPECT, Look::Plain, true, None, m).on_hover_text(words::INSPECT_TIP).clicked() {
                *act = Some(Act::Inspect);
            }
        }
        ui.add_space(theme::PDF_SIDE_GAP);
        makes_card(ui, w, m, left, inner_w);
        ui.add_space(pad);
    });
}

/// The user's saved recipes by publication, in list order: (publication, index of its first table, title, what it reads).
fn recipe_groups(saved: &[SavedRecipe]) -> Vec<(String, usize, String, String)> {
    let mut out: Vec<(String, usize, String, String)> = Vec::new();
    for (i, s) in saved.iter().enumerate() {
        let Ok(r) = &s.recipe else { continue };
        if out.iter().any(|(p, ..)| *p == r.publication) {
            continue;
        }
        let tables: Vec<&PdfTableRecipe> = saved.iter().filter_map(|x| x.recipe.as_ref().ok()).filter(|x| x.publication == r.publication).collect();
        let title = if tables.len() == 1 { format!("{} \u{00B7} {}", r.publication, r.table_name) } else { r.publication.clone() };
        let sub = match tables.as_slice() {
            [one] if !one.sentences.is_empty() => format!("{} {}", one.sentences.len(), PdfMode::Sentences.label().to_lowercase()),
            [one] if one.box_table.as_ref().is_some_and(|b| b.shape == TableShape::Picks) => format!("{} picked values", one.box_table.as_ref().map_or(0, |b| b.picks.len())),
            [one] => format!("1 table \u{00B7} {}", recipe_reads(one).to_lowercase()),
            many => format!("{} tables \u{00B7} {}", many.len(), recipe_reads(r).to_lowercase()),
        };
        out.push((r.publication.clone(), i, title, sub));
    }
    out
}

/// The publication of the recipe in use: the one being edited, or the one that read the table shown.
fn active_publication(w: &PdfWizard) -> Option<String> {
    if let Some(mk) = &w.maker {
        return mk.editing.as_ref().map(|_| mk.recipe.publication.clone());
    }
    let scan = w.scan.as_ref()?;
    scan.matched().get(w.focus).map(|(r, _)| r.publication.clone())
}

/// "This recipe makes": the tables of the recipe in use, with their rows. While marking, a click marks another table
/// and the table can be added to or taken out; for tables saved recipes read, a tick says which are imported.
fn makes_card(ui: &mut egui::Ui, w: &mut PdfWizard, m: &Mc, left: f32, width: f32) {
    let c = &m.c;
    let Some(scan) = w.scan.clone() else { return };
    let pad = theme::PDF_RECIPE_PAD;
    let lh = line_h(theme::PDF_MAKES_TEXT);
    let top = ui.cursor().top();
    let shape_idx = ui.painter().add(egui::Shape::Noop);
    ui.add_space(pad);
    let line = |ui: &mut egui::Ui, text: &str, colour: egui::Color32, family: egui::FontFamily| -> egui::Response {
        let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), lh), egui::Sense::click());
        let g = galley(ui, text, theme::PDF_MAKES_TEXT, family, colour, Some(width - 2.0 * pad));
        ui.painter().galley(egui::pos2(left + pad, r.top()), g, colour);
        resp
    };
    line(ui, words::MAKES, c.text, theme::family_semibold());
    if let Some(mk) = w.maker.as_mut() {
        let drafts = mk.drafts();
        let mut pick = None;
        for (i, d) in drafts.iter().enumerate() {
            let on = i == mk.current;
            let text = table_line(i, &d.label(i));
            let resp = line(ui, &text, if on { c.accent } else { c.text2 }, if on { theme::family_semibold() } else { egui::FontFamily::Proportional });
            if resp.on_hover_text("Mark this table").clicked() && !on {
                pick = Some(i);
            }
        }
        if let Some(i) = pick {
            mk.switch_to(i);
        }
        ui.add_space(pad);
        let ready = mk.ready();
        let bs = button_size(ui, words::ADD_TABLE, true);
        let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), bs.y), egui::Sense::hover());
        let r = egui::Rect::from_min_size(egui::pos2(left + pad, r.top()), egui::vec2(width - 2.0 * pad, bs.y));
        let off = if ready { None } else { Some("Mark this table so that it reads first") };
        if button(ui, r, words::ADD_TABLE, Look::Plain, true, off, m).on_hover_text("Keep this table and mark another, on this page or another one; all of them are saved in one recipe and imported together").clicked() && ready {
            if let Err(e) = mk.add_table(&scan) {
                mk.message = Some(e);
            }
        }
        if drafts.len() > 1 {
            ui.add_space(theme::PDF_SIDE_GAP);
            let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), bs.y), egui::Sense::hover());
            let r = egui::Rect::from_min_size(egui::pos2(left + pad, r.top()), egui::vec2(width - 2.0 * pad, bs.y));
            if button(ui, r, words::TAKE_OUT, Look::Plain, true, None, m).clicked() {
                mk.remove_current(&scan);
            }
        }
    } else {
        let matched = scan.matched();
        let mut focus = None;
        let mut toggle = None;
        for (i, (r, res)) in matched.iter().enumerate() {
            let rows = res.grid.as_ref().filter(|_| is_as_is(r)).map_or(res.observations.len(), |g| g.rows.len());
            let on = w.ticked.contains(&r.id);
            let text = format!("{} {} ({rows} rows)", if on { "\u{2611}" } else { "\u{2610}" }, table_line(i, &r.table_name));
            let resp = line(ui, &text, if i == w.focus { c.accent } else { c.text2 }, egui::FontFamily::Proportional);
            let tick = egui::Rect::from_min_size(egui::pos2(left + pad, resp.rect.top()), egui::vec2(lh, lh));
            if resp.clicked() {
                if resp.interact_pointer_pos().is_some_and(|p| tick.contains(p)) {
                    toggle = Some(r.id.clone());
                } else {
                    focus = Some(i);
                }
            }
        }
        if let Some(i) = focus {
            w.focus_on(i);
        }
        if let Some(id) = toggle {
            if w.ticked.contains(&id) {
                w.ticked.retain(|x| *x != id);
            } else {
                w.ticked.push(id);
            }
        }
    }
    ui.add_space(pad);
    let card = egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(left + width, ui.cursor().top()));
    ui.painter().set(shape_idx, egui::Shape::rect_filled(card, theme::PDF_RECIPE_RADIUS, c.elevated));
    ui.painter().rect_stroke(card, theme::PDF_RECIPE_RADIUS, theme::line(c.border), egui::StrokeKind::Middle);
}

/// "Table 1: Sector deposits", or the table's own name when it starts with "Table" already.
fn table_line(i: usize, name: &str) -> String {
    if name.starts_with("Table") {
        name.to_string()
    } else {
        format!("Table {}: {name}", i + 1)
    }
}

/// The middle: the page to mark (or the table a recipe read, banded on its page), or a way to choose a file.
fn page_pane(ui: &mut egui::Ui, w: &mut PdfWizard, m: &Mc, tk: &theme::Tokens, act: &mut Option<Act>) {
    let rect = ui.max_rect();
    let Some(scan) = w.scan.clone() else {
        choose_file(ui, w, m, act);
        return;
    };
    if let Some(mk) = w.maker.as_mut() {
        if mk.sentence_mode || (mk.mode == PdfMode::PickedValues && mk.pick_view && matches!(mk.preview, Some(Ok(_)))) || mk.popped {
            // sentences, the table to pick from and the popped-out note sit on the canvas with its padding
            let inner = rect.shrink(theme::PDF_PANE_PAD);
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                compact(ui);
                mk.page_pane(ui, &scan, tk, inner.height());
            });
        } else {
            mk.page_pane(ui, &scan, tk, rect.height());
        }
    } else {
        let page = w.page.clamp(1, scan.pages.max(1));
        let table = scan.matched().get(w.focus).copied();
        let scale = w.zoom as f32 / theme::PDF_ZOOM_DEFAULT as f32;
        egui::ScrollArea::both().id_salt("pdf_import_read_page").auto_shrink([false, false]).show(ui, |ui| {
            let (pw, _) = scan.page_size(page);
            let pad = theme::PDF_PANE_PAD;
            let left = ((ui.available_width() - pw.max(1.0) as f32 * scale) * theme::HALF).max(pad);
            ui.add_space(pad);
            ui.horizontal(|ui| {
                ui.add_space(left);
                read_page(ui, &scan, page, table, scale, tk);
                ui.add_space(pad);
            });
            ui.add_space(pad);
        });
    }
    pager(ui, rect, w, &scan, m, act);
}

/// "‹ ›" at the foot of the page pane, to go through the file's pages.
fn pager(ui: &mut egui::Ui, pane: egui::Rect, w: &PdfWizard, scan: &Arc<PdfScan>, m: &Mc, act: &mut Option<Act>) {
    if scan.pages <= 1 || w.maker.as_ref().is_some_and(|mk| mk.part == 1 || mk.popped) {
        return;
    }
    let page = shown_page(w);
    let b = button_size(ui, "\u{2039}", true);
    let size = egui::vec2(2.0 * b.x + 2.0 * theme::PDF_ZOOM_GAP + 2.0 * theme::PDF_ZOOM_PAD.x, b.y + 2.0 * theme::PDF_ZOOM_PAD.y);
    let r = egui::Rect::from_min_size(egui::pos2(pane.center().x - size.x * theme::HALF, pane.bottom() - theme::PDF_PANE_PAD - size.y), size);
    ui.painter().rect(r, theme::PDF_ZOOM_RADIUS, m.c.surface, theme::line(m.c.border), egui::StrokeKind::Middle);
    let prev = egui::Rect::from_min_size(egui::pos2(r.left() + theme::PDF_ZOOM_PAD.x, r.top() + theme::PDF_ZOOM_PAD.y), b);
    let next = egui::Rect::from_min_size(egui::pos2(prev.right() + 2.0 * theme::PDF_ZOOM_GAP, prev.top()), b);
    if ghost_sized(ui, prev, "\u{2039}", "Previous page", theme::XS_BTN_TEXT, page > 1, m).clicked() {
        *act = Some(Act::Page(page - 1));
    }
    if ghost_sized(ui, next, "\u{203A}", "Next page", theme::XS_BTN_TEXT, page < scan.pages, m).clicked() {
        *act = Some(Act::Page(page + 1));
    }
}

/// No file yet: what the page does, and the button that chooses one.
fn choose_file(ui: &mut egui::Ui, w: &PdfWizard, m: &Mc, act: &mut Option<Act>) {
    let c = &m.c;
    let rect = ui.max_rect().shrink(theme::PDF_PANE_PAD * 2.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.spacing_mut().item_spacing = egui::vec2(theme::SPACE_S, theme::SPACE_S);
        ui.label(egui::RichText::new(words::CHOOSE_TITLE).size(theme::PDF_PREV_TITLE).family(theme::family_semibold()).color(c.text));
        ui.add(egui::Label::new(egui::RichText::new(words::CHOOSE_TEXT).size(theme::PDF_CELL_TEXT).color(c.text2)).wrap());
        if let Some(p) = &w.reading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!("Reading {}\u{2026}", p.display()));
            });
        } else {
            let s = button_size(ui, words::CHOOSE, false);
            let (r, _) = ui.allocate_exact_size(s, egui::Sense::hover());
            if button(ui, r, words::CHOOSE, Look::Primary, false, None, m).clicked() {
                *act = Some(Act::ChooseFile);
            }
        }
        if let Some(e) = &w.error {
            theme::error_label(ui, e);
        }
    });
}

/// The page with the table a saved recipe read banded on it, its column guides drawn.
fn read_page(ui: &mut egui::Ui, scan: &PdfScan, page: usize, table: Option<(&PdfTableRecipe, &RecipeRunResult)>, scale: f32, tk: &theme::Tokens) {
    let (pw, ph) = scan.page_size(page);
    let (pw, ph) = (pw.max(1.0) as f32, ph.max(1.0) as f32);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(pw * scale, ph * scale), egui::Sense::hover());
    let paper = theme::tokens(false);
    ui.painter().add(theme::pdf_page_shadow().as_shape(rect, 0.0));
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    painter.rect_filled(rect, 0.0, paper.surface);
    painter.rect_stroke(rect, 0.0, egui::Stroke::new(theme::PDF_PREVIEW_LINE, theme::pdf_page_border()), egui::StrokeKind::Middle);
    let to_screen = |x: f64, y: f64| egui::pos2(rect.left() + x as f32 * scale, rect.top() + (ph - y as f32) * scale);
    if let Some((recipe, res)) = table {
        for region in res.regions.iter().filter(|r| r.page == page) {
            let marked = res.grid.as_ref().map(|g| (g.area.x_min, g.area.x_max));
            let left = recipe.columns.first().map(|c| c.x_min).or(marked.map(|m| m.0)).unwrap_or(0.0);
            let right = recipe.columns.last().map(|c| c.x_max).or(marked.map(|m| m.1)).unwrap_or(0.0);
            let band = egui::Rect::from_two_pos(to_screen(left, region.y_top + theme::PDF_ROW_ABOVE_PT), to_screen(right, region.y_bottom - theme::PDF_ROW_BELOW_PT));
            painter.rect_filled(band, theme::PDF_BOX_RADIUS, tk.accent_soft);
            painter.rect_stroke(band, theme::PDF_BOX_RADIUS, egui::Stroke::new(theme::PDF_PREVIEW_LINE, tk.accent.gamma_multiply(theme::PDF_BOX_BORDER_ALPHA)), egui::StrokeKind::Middle);
            let xs: Vec<f64> = match (&recipe.box_table, &res.grid) {
                (Some(bt), Some(g)) => bands(&MarkedArea { x_min: g.area.x_min, x_max: g.area.x_max, ..bt.area }, &bt.dividers).iter().skip(1).map(|(x, _)| *x).collect(),
                _ => recipe.columns.iter().skip(1).map(|c| c.x_min).collect(),
            };
            for x in xs {
                let x = to_screen(x, 0.0).x;
                painter.line_segment([egui::pos2(x, band.top()), egui::pos2(x, band.bottom())], egui::Stroke::new(theme::PDF_GUIDE_W, tk.accent));
            }
        }
    }
    paint_page_content(&painter, scan, page, rect, scale, ph, &paper);
}

/// The right: the table read and its checks; while marking, the settings of the table under them.
fn table_pane(ui: &mut egui::Ui, w: &mut PdfWizard, m: &Mc, tk: &theme::Tokens) {
    let c = &m.c;
    let rect = ui.max_rect();
    let data = w.preview.data.clone();
    // the header: title, the line under it, and the count pill
    let lh_t = line_h(theme::PDF_PREV_TITLE);
    let lh_s = line_h(theme::PDF_PREV_SUB);
    let head = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), lh_t + lh_s + 2.0 * theme::PDF_PREV_HEAD_PAD.y));
    ui.allocate_exact_size(head.size(), egui::Sense::hover());
    ui.painter().hline(head.x_range(), head.bottom() - 0.5, theme::line(c.border));
    let x = head.left() + theme::PDF_PREV_HEAD_PAD.x;
    let pill_text = data.table.as_ref().map(|t| format!("{} rows \u{00B7} {} cols", t.total_rows, t.cols()));
    let pill = pill_text.as_ref().map(|t| galley(ui, t, theme::PDF_PILL_TEXT, theme::family_semibold(), c.accent, None));
    let pill_w = pill.as_ref().map_or(0.0, |g| g.size().x + 2.0 * theme::PDF_PILL_PAD.x);
    let text_w = head.width() - 2.0 * theme::PDF_PREV_HEAD_PAD.x - pill_w - theme::PDF_HEAD_GAP_L;
    let t = galley(ui, words::PREVIEW_TITLE, theme::PDF_PREV_TITLE, theme::family_semibold(), c.text, Some(text_w));
    ui.painter().galley(egui::pos2(x, head.top() + theme::PDF_PREV_HEAD_PAD.y), t, c.text);
    let s = galley(ui, &data.sub, theme::PDF_PREV_SUB, egui::FontFamily::Proportional, c.muted, Some(text_w));
    ui.painter().galley(egui::pos2(x, head.top() + theme::PDF_PREV_HEAD_PAD.y + lh_t), s, c.muted);
    if let Some(g) = pill {
        let size = g.size() + 2.0 * theme::PDF_PILL_PAD;
        let r = egui::Rect::from_min_size(egui::pos2(head.right() - theme::PDF_PREV_HEAD_PAD.x - size.x, head.center().y - size.y * theme::HALF), size);
        ui.painter().rect_filled(r, size.y * theme::HALF, c.accent_soft);
        ui.painter().galley(r.min + theme::PDF_PILL_PAD, g, c.accent);
    }
    let body = egui::Rect::from_min_max(egui::pos2(rect.left(), head.bottom()), rect.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
        egui::ScrollArea::vertical().id_salt("pdf_import_table_scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let pad = theme::PDF_PREV_BODY_PAD;
            let inner_w = body.width() - 2.0 * pad;
            ui.add_space(pad);
            ui.horizontal(|ui| {
                ui.add_space(pad);
                ui.vertical(|ui| {
                    ui.set_width(inner_w);
                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                    for msg in [w.error.as_deref(), w.maker.as_ref().and_then(|mk| mk.message.as_deref())].into_iter().flatten() {
                        ui.add(egui::Label::new(egui::RichText::new(msg).size(theme::PDF_CELL_TEXT).color(tk.danger)).wrap());
                        ui.add_space(theme::PDF_CHECKS_LINE_GAP);
                    }
                    if let Some(n) = &w.notice {
                        ui.add(egui::Label::new(egui::RichText::new(n.as_str()).size(theme::PDF_CELL_TEXT).color(tk.success)).wrap());
                        ui.add_space(theme::PDF_CHECKS_LINE_GAP);
                    }
                    if let Some(e) = &data.error {
                        ui.add(egui::Label::new(egui::RichText::new(e.as_str()).size(theme::PDF_CELL_TEXT).color(tk.danger)).wrap());
                    }
                    if let Some(h) = &data.hint {
                        ui.add(egui::Label::new(egui::RichText::new(h.as_str()).size(theme::PDF_CELL_TEXT).color(c.muted)).wrap());
                    }
                    if let Some(t) = &data.table {
                        preview_table(ui, t, inner_w, m, tk);
                    }
                    if !data.checks.is_empty() {
                        ui.add_space(theme::PDF_CHECKS_GAP);
                        checks_card(ui, &data.checks, inner_w, m, tk);
                    }
                    if let (Some(scan), Some(mk)) = (w.scan.clone(), w.maker.as_mut()) {
                        ui.add_space(theme::PDF_CHECKS_GAP);
                        settings_card(ui, inner_w, m, |ui| mk.controls(ui, &scan, tk));
                    }
                });
            });
            ui.add_space(pad);
        });
    });
}

/// The table read: a heading row on the elevated colour, then the rows, each with a line under it; numbers on the right
/// in the monospaced face. A cell the check points at is marked ⚠ (its reason on hover).
fn preview_table(ui: &mut egui::Ui, t: &PreviewTable, width: f32, m: &Mc, tk: &theme::Tokens) {
    let c = &m.c;
    let pad = theme::PDF_CELL_PAD;
    let size = theme::PDF_CELL_TEXT;
    let font = |numeric: bool, head: bool| if head { theme::family_semibold() } else if numeric { mono() } else { egui::FontFamily::Proportional };
    // a flagged cell is marked with the warning emoji (a picture before its text, `ew` wide)
    let ew = crate::ui::emoji::width(size) + theme::EMOJI_GAP;
    let cell_text = |_r: usize, _col: usize, s: &str| s.to_string();
    let flagged_at = |r: usize, col: usize| t.flagged.iter().any(|(fr, fc, _)| *fr == r && *fc == col);
    // each column as wide as its widest cell; the spare width shared out (the prototype's w-full table)
    let mut widths: Vec<f32> = t
        .headings
        .iter()
        .enumerate()
        .map(|(col, h)| {
            let n = t.numeric.get(col).copied().unwrap_or(false);
            let mut w = galley(ui, h, size, font(n, true), c.text, None).size().x;
            for (r, row) in t.rows.iter().enumerate().take(theme::PDF_PAGE_PREVIEW_ROWS) {
                let s = cell_text(r, col, row.get(col).map(String::as_str).unwrap_or(""));
                w = w.max(galley(ui, &s, size, font(n, false), c.text, None).size().x + if flagged_at(r, col) { ew } else { 0.0 });
            }
            w + 2.0 * pad
        })
        .collect();
    // a column of words never takes more than its share, so the numbers stay in view (it is cut with "…")
    for (col, w) in widths.iter_mut().enumerate() {
        if !t.numeric.get(col).copied().unwrap_or(false) {
            *w = w.min(width * theme::PDF_TEXT_COL_SHARE);
        }
    }
    // and all the columns of words together leave room for the numbers
    let is_text = |col: usize| !t.numeric.get(col).copied().unwrap_or(false);
    let words_w: f32 = widths.iter().enumerate().filter(|(col, _)| is_text(*col)).map(|(_, w)| *w).sum();
    let room = width * theme::PDF_TEXT_COLS_SHARE;
    if words_w > room && t.numeric.iter().any(|n| *n) {
        for (col, w) in widths.iter_mut().enumerate() {
            if is_text(col) {
                *w *= room / words_w;
            }
        }
    }
    let total: f32 = widths.iter().sum();
    if total < width && !widths.is_empty() {
        let extra = (width - total) / widths.len() as f32;
        widths.iter_mut().for_each(|w| *w += extra);
    }
    let table_w = widths.iter().sum::<f32>().max(width);
    let row_h = line_h(size) + 2.0 * pad;
    egui::ScrollArea::horizontal().id_salt("pdf_import_table_h").auto_shrink([false, true]).show(ui, |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let draw_row = |ui: &mut egui::Ui, cells: &[String], r: Option<usize>| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(table_w, row_h), egui::Sense::hover());
            if r.is_none() {
                ui.painter().rect_filled(rect, 0.0, c.elevated);
                ui.painter().hline(rect.x_range(), rect.top() + 0.5, theme::line(c.border));
            }
            ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, theme::line(c.border));
            let mut x = rect.left();
            for (col, w) in widths.iter().enumerate() {
                let n = t.numeric.get(col).copied().unwrap_or(false);
                let raw = cells.get(col).map(String::as_str).unwrap_or("");
                let (s, flag) = match r {
                    Some(r) => (cell_text(r, col, raw), t.flagged.iter().find(|(fr, fc, _)| *fr == r && *fc == col)),
                    None => (raw.to_string(), None),
                };
                let ink = if flag.is_some() { tk.warning } else { c.text };
                let mark_w = if flag.is_some() { ew } else { 0.0 };
                let g = galley(ui, &s, size, font(n, r.is_none()), ink, Some(w - 2.0 * pad - mark_w));
                let cell = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(*w, row_h));
                let gx = if n { cell.right() - pad - g.size().x } else { cell.left() + pad + mark_w };
                if flag.is_some() {
                    let side = crate::ui::emoji::width(size);
                    crate::ui::emoji::paint(ui, crate::ui::emoji::WARNING, egui::Rect::from_min_size(egui::pos2(gx - ew, cell.center().y - side * 0.5), egui::vec2(side, side)));
                }
                ui.painter().galley(egui::pos2(gx, cell.center().y - g.size().y * theme::HALF), g, ink);
                if let Some((_, _, why)) = flag {
                    ui.interact(cell, egui::Id::unique(("pdf_import_flag", r, col)), egui::Sense::hover()).on_hover_text(why.as_str());
                }
                x += w;
            }
        };
        draw_row(ui, &t.headings, None);
        for (i, row) in t.rows.iter().enumerate().take(theme::PDF_PAGE_PREVIEW_ROWS) {
            draw_row(ui, row, Some(i));
        }
    });
    if t.total_rows > t.rows.len() {
        ui.add_space(theme::PDF_CHECKS_LINE_GAP);
        ui.label(egui::RichText::new(format!("The first {} of {} rows are shown; all of them are imported.", t.rows.len(), t.total_rows)).size(theme::PDF_PREV_SUB).color(c.muted));
    }
}

/// "Extraction Quality Checks": the card of check lines (✓ done, ⚠ to look at, ✕ refused).
fn checks_card(ui: &mut egui::Ui, checks: &[Check], width: f32, m: &Mc, tk: &theme::Tokens) {
    let c = &m.c;
    card(ui, width, m, |ui, inner| {
        let t = galley(ui, words::CHECKS_TITLE, theme::PDF_CELL_TEXT, theme::family_semibold(), c.accent, None);
        let (r, _) = ui.allocate_exact_size(egui::vec2(inner, t.size().y), egui::Sense::hover());
        ui.painter().galley(r.min, t, c.accent);
        for ch in checks {
            ui.add_space(theme::PDF_CHECKS_LINE_GAP);
            let (mark, ink) = match ch.mark {
                Mark::Ok => ("\u{2713} ", c.text),
                Mark::Warn => ("", tk.warning),
                Mark::Fail => ("\u{E4F6} ", tk.danger),
                Mark::Note => ("\u{2022} ", c.text2),
            };
            let mut job = egui::text::LayoutJob::default();
            let fmt = |family: egui::FontFamily, colour: egui::Color32| egui::TextFormat { font_id: egui::FontId::new(theme::PDF_CELL_TEXT, family), color: colour, line_height: Some(line_h(theme::PDF_CELL_TEXT)), ..Default::default() };
            // the warning line starts with the warning emoji, a picture; the text is indented past it
            let warn_w = if ch.mark == Mark::Warn { crate::ui::emoji::width(theme::PDF_CELL_TEXT) + theme::EMOJI_GAP } else { 0.0 };
            job.append(&format!("{mark}{}", ch.text), warn_w, fmt(egui::FontFamily::Proportional, ink));
            if !ch.mono.is_empty() {
                job.append(&ch.mono, 0.0, fmt(mono(), ink));
            }
            job.append(&ch.after, 0.0, fmt(egui::FontFamily::Proportional, ink));
            job.wrap.max_width = inner;
            let g = ui.fonts_mut(|f| f.layout_job(job));
            let (r, resp) = ui.allocate_exact_size(egui::vec2(inner, g.size().y), egui::Sense::hover());
            ui.painter().galley(r.min, g, ink);
            if ch.mark == Mark::Warn {
                let side = crate::ui::emoji::width(theme::PDF_CELL_TEXT);
                crate::ui::emoji::paint(ui, crate::ui::emoji::WARNING, egui::Rect::from_min_size(egui::pos2(r.left(), r.top() + (line_h(theme::PDF_CELL_TEXT) - side) * 0.5), egui::vec2(side, side)));
            }
            if !ch.tip.is_empty() {
                resp.on_hover_text(ch.tip.as_str());
            }
        }
    });
}

/// The page's text size for egui's own widgets (labels, fields, tick boxes) inside the panes: the prototype's 11.5 px.
fn compact(ui: &mut egui::Ui) {
    let style = ui.style_mut();
    for ts in [egui::TextStyle::Body, egui::TextStyle::Button, egui::TextStyle::Monospace] {
        if let Some(f) = style.text_styles.get_mut(&ts) {
            f.size = theme::PDF_CELL_TEXT;
        }
    }
    if let Some(f) = style.text_styles.get_mut(&egui::TextStyle::Small) {
        f.size = theme::PDF_PREV_SUB;
    }
    style.spacing.item_spacing = egui::vec2(theme::SPACE_S, theme::SPACE_XS);
}

/// The marking's settings (heading lines, rows, pages, output, rules, the recipe's names) in a card like the checks.
fn settings_card(ui: &mut egui::Ui, width: f32, m: &Mc, add: impl FnOnce(&mut egui::Ui)) {
    let c = &m.c;
    card(ui, width, m, |ui, inner| {
        let t = galley(ui, words::SETTINGS_TITLE, theme::PDF_CELL_TEXT, theme::family_semibold(), c.accent, None);
        let (r, _) = ui.allocate_exact_size(egui::vec2(inner, t.size().y), egui::Sense::hover());
        ui.painter().galley(r.min, t, c.accent);
        ui.add_space(theme::PDF_CHECKS_LINE_GAP);
        compact(ui);
        add(ui);
    });
}

/// `mt-4 p-3 rounded-lg pv-elevated border`: a card the width given, its content drawn by `add` in the inner width.
fn card(ui: &mut egui::Ui, width: f32, m: &Mc, add: impl FnOnce(&mut egui::Ui, f32)) {
    let c = &m.c;
    let pad = theme::PDF_CHECKS_PAD;
    let top = ui.cursor().min;
    let bg = ui.painter().add(egui::Shape::Noop);
    ui.add_space(pad);
    ui.horizontal(|ui| {
        ui.add_space(pad);
        ui.vertical(|ui| {
            ui.set_width(width - 2.0 * pad);
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            add(ui, width - 2.0 * pad);
        });
    });
    ui.add_space(pad);
    let r = egui::Rect::from_min_size(top, egui::vec2(width, ui.cursor().top() - top.y));
    ui.painter().set(bg, egui::Shape::rect_filled(r, theme::PDF_RECIPE_RADIUS, c.elevated));
    ui.painter().rect_stroke(r, theme::PDF_RECIPE_RADIUS, theme::line(c.border), egui::StrokeKind::Middle);
}

/// Works out the table and checks beside the page when what is shown changed.
fn refresh_preview(w: &mut PdfWizard) {
    let Some(scan) = w.scan.clone() else {
        w.preview = PreviewCache::default();
        return;
    };
    let key = match w.maker.as_mut() {
        Some(mk) => {
            mk.refresh(&scan);
            format!("m{:?}{}{}", mk.mode, mk.current, serde_json::to_string(&mk.built()).unwrap_or_default())
        }
        None => format!("r{}", w.focus),
    };
    if key == w.preview.key && !key.is_empty() {
        return;
    }
    let data = match w.maker.as_mut() {
        Some(mk) => marking_preview(mk, &scan),
        None => read_preview(w, &scan),
    };
    w.preview = PreviewCache { key, data };
}

/// The table and checks of a table saved recipes read.
fn read_preview(w: &PdfWizard, scan: &PdfScan) -> PreviewData {
    let matched = scan.matched();
    let Some((r, res)) = matched.get(w.focus).copied() else {
        return PreviewData::default();
    };
    let pages = res.matched_pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join(", ");
    let sub = format!("{} \u{00B7} page {pages}", r.publication);
    let read = Check { mark: Mark::Ok, text: format!("Read by the saved recipe \u{201C}{}\u{201D}; a changed layout is refused, never guessed", r.table_name), mono: String::new(), after: String::new(), tip: String::new() };
    let (table, mut checks) = match &res.grid {
        Some(g) if is_as_is(r) => (table_of_grid(g, theme::PDF_PAGE_PREVIEW_ROWS), grid_checks(g)),
        _ => {
            let exact = !r.sentences.is_empty() || r.box_table.as_ref().is_some_and(|b| b.shape == TableShape::Picks);
            (table_of_observations(&res.observations, theme::PDF_PAGE_PREVIEW_ROWS), observation_checks(&res.observations, exact))
        }
    };
    checks.insert(0, read);
    PreviewData { sub, table: Some(table), checks, error: None, hint: None }
}

/// The table and checks of the table being marked, in its mode.
fn marking_preview(mk: &mut crate::ui::pdf_maker::TableMaker, scan: &PdfScan) -> PreviewData {
    let mut out = PreviewData::default();
    let bt = mk.recipe.box_table.clone();
    out.sub = match mk.mode {
        PdfMode::ColumnGuides => match &bt {
            Some(b) => {
                let (pw, _) = scan.page_size(b.area.page);
                let at = guide_percents(pw, &b.dividers).iter().map(|p| format!("{p}%")).collect::<Vec<_>>().join(" \u{00B7} ");
                if at.is_empty() { "No column guides yet: click in the box to add one".to_string() } else { format!("Guides at: {at}") }
            }
            None => "Draw a box round the table on the page".to_string(),
        },
        PdfMode::LinesEdges => {
            let bands = mk.row_bands();
            let out_n = bands.iter().filter(|b| b.left_out).count();
            format!("{} rows read \u{00B7} {out_n} left out", bands.len() - out_n)
        }
        PdfMode::PickedValues => format!("{} values picked", bt.as_ref().map_or(0, |b| b.picks.len())),
        PdfMode::Sentences => format!("{} values from sentences", mk.recipe.sentences.len()),
    };
    // refused by every saved recipe: said first, with each recipe's reason
    if scan.matched().is_empty() && mk.editing.is_none() && mk.others.is_empty() && !scan.trials.is_empty() {
        // each recipe's reason is shown when the line is pointed at, so the settings below stay in reach
        let tip = scan.refusal_lines().into_iter().take(theme::PDF_CHECK_LIST_MAX).collect::<Vec<_>>().join("\n\n");
        out.checks.push(Check { mark: Mark::Fail, text: "No saved recipe read this file: ".into(), mono: scan.trials.len().to_string(), after: " tried (point here to see why). Mark the table yourself.".into(), tip });
    }
    if mk.sentence_mode {
        if mk.recipe.sentences.is_empty() {
            out.hint = Some("Click a sentence of the page, then the number to read, and the words that name it and its period.".into());
            return out;
        }
        match mk.observations(scan) {
            Ok(obs) => {
                out.table = Some(table_of_observations(&obs, theme::PDF_PAGE_PREVIEW_ROWS));
                out.checks.extend(observation_checks(&obs, true));
            }
            Err(e) => out.error = Some(e),
        }
        return out;
    }
    let grid = match &mk.preview {
        Some(Ok(g)) => g.clone(),
        Some(Err(e)) => {
            out.error = Some(e.clone());
            return out;
        }
        None => {
            out.hint = Some("Drag on the page to draw a box round the table, headings included.".into());
            return out;
        }
    };
    match bt.as_ref().map(|b| b.shape).unwrap_or_default() {
        TableShape::AsIs => {
            out.table = Some(table_of_grid(&grid, theme::PDF_PAGE_PREVIEW_ROWS));
            out.checks.extend(grid_checks(&grid));
        }
        TableShape::Picks if bt.as_ref().is_some_and(|b| b.picks.is_empty()) => {
            out.hint = Some("Click a number in the table to pick it.".into());
        }
        shape => match mk.observations(scan) {
            Ok(obs) => {
                out.table = Some(table_of_observations(&obs, theme::PDF_PAGE_PREVIEW_ROWS));
                out.checks.extend(observation_checks(&obs, shape == TableShape::Picks));
            }
            Err(e) => out.error = Some(e),
        },
    }
    out
}
