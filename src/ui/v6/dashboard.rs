//! v6 B1: the Dashboard studio, as the prototype draws it (`renderDashboardStudio`): the 42 px top bar (the page's slicers and the
//! cross-filter chip on the left; Bookmarks, + Bookmark, 16:9 / 16:10 / 4:3, the layout, Templates ▾, Auto-Explore, Export ▾ and
//! ▶ Present on the right), the 120 px pages column, the canvas (`dashboard_canvas`) and, in Author mode, the 280 px Card Inspector
//! (`dashboard_inspector`). Menus and small dialogs are in `dashboard_menus`.
//!
//! The dashboard is the project's. A frame edits a copy of it and hands the copy to `settle_dashboard_edit`, the one change path
//! (undo, the step log; Viewer mode keeps only what a reader picks: slicers, the cross-filter, the drill).

use super::dashboard_menus::Menu;
use super::dashboard_slicer::ShowAs;
use super::model::{button, button_size, colours, galley, Look, Mc};
use crate::ui::dashboard::{PageAct, NO_PROJECT};
use crate::ui::prelude::*;
use micro_parquet::dash_columns::{self as cols, Aspect, CardSpan, Starter};
use micro_parquet::dashboard::*;

/// The wording of the page, in one place (the prototype's words).
pub mod words {
    pub const PAGES: &str = "Pages";
    pub const ADD_PAGE: &str = "+ Page";
    pub const PAGES_HINT: &str = "Right-click a page: rename, duplicate, move, delete";
    pub const BOOKMARK: &str = "+ Bookmark";
    pub const NO_BOOKMARKS: &str = "No bookmarks yet";
    pub const TEMPLATES: &str = "Templates \u{25be}";
    pub const AUTO_EXPLORE: &str = "Auto-Explore";
    pub const EXPORT: &str = "Export \u{25be}";
    pub const PRESENT: &str = "Present";
    pub const ADD_FILTER: &str = "+ Filter";
    pub const ALL: &str = "All";
    pub const CROSS: &str = "Cross-Filter";
    pub const FILTERS: &str = "Filters";
    pub const IMMUNE: &str = "Immune";
    pub const CARD: &str = "Card";
    pub const TEXT_CARD: &str = "Note";
    pub const CALCULATING: &str = "Calculating\u{2026}";
    pub const BACK: &str = "\u{2190} Back to Dashboard";
    pub const FOCUS_TAG: &str = "Focus Mode";
    pub const PRESENT_MODE: &str = "Present Mode";
    pub const EXIT_PRESENT: &str = "Exit Present (ESC)";
    pub const RESIZE_TIP: &str = "Drag corner to resize width & height";
    pub const KPI_ROWS_TIP: &str = "Double-click the card to see the rows behind its number";
    pub const READ_ONLY: &str = "Viewer mode is read-only. Switch to Author mode to change the dashboard.";
    pub const LAYOUT_COLUMNS: &str = "12-column grid";
    pub const LAYOUT_FREE: &str = "Free (drag anywhere)";
    /// A Free page's choice to let cards lie over each other (the Layout menu's last line).
    pub const OVERLAP: &str = "Allow overlap";
    pub const NEW_PAGE: &str = "Page";
    pub const NEW_KPI: &str = "New KPI";
    pub const NEW_NOTE: &str = "Type the note here.";
    pub const NEED_TABLE: &str = "Open a table first: Auto-Explore builds the page from it.";

    /// The slicers the top bar has no room for: "+2 more".
    pub fn more(n: usize) -> String {
        format!("+{n} more")
    }

    /// "Grid: 2 per row".
    /// The name a new bookmark starts with (the prototype's prompt default).
    pub fn new_bookmark(n: usize) -> String {
        format!("Custom {}View {n}", if micro_parquet::edition::HAS_BANKING { "ALCO " } else { "" })
    }
    pub fn layout_grid(n: usize) -> String {
        format!("Grid: {n} per row")
    }
}

/// A card being carried to another card's place (12-column pages).
#[derive(Clone, Debug)]
pub struct CardDrag {
    pub id: String,
    /// The card under the pointer: where it goes when it is let go.
    pub over: Option<String>,
}

/// A card's corner being dragged.
#[derive(Clone, Debug)]
pub struct CardResize {
    pub id: String,
    pub start: CardSpan,
    pub total: egui::Vec2,
}

/// Auto-Explore's starter page, shown before it is added (`openAutoExplore`).
#[derive(Clone, Debug)]
pub struct ExplorePreview {
    pub table: String,
    pub rows: usize,
    pub banner: String,
    pub pages: Vec<DashPage>,
}

/// The studio's own state (what is open, what is being dragged).
pub struct Dash6 {
    pub menu: Option<Menu>,
    /// The button (or point) the open menu hangs from.
    pub anchor: egui::Rect,
    pub focus: Option<String>,
    pub drag: Option<CardDrag>,
    pub resize: Option<CardResize>,
    /// The "+ Bookmark" card: the name typed and whether it follows the latest period.
    pub bookmark: Option<(String, bool)>,
    /// The page being renamed and the name typed.
    pub rename: Option<(usize, String)>,
    /// The page waiting for "Delete" to be confirmed.
    pub confirm_page: Option<usize>,
    pub explore: Option<ExplorePreview>,
}

impl Default for Dash6 {
    fn default() -> Self {
        Dash6 { menu: None, anchor: egui::Rect::NOTHING, focus: None, drag: None, resize: None, bookmark: None, rename: None, confirm_page: None, explore: None }
    }
}

/// What a click asked for; applied to the frame's copy of the dashboard after everything is drawn.
pub enum Act {
    Select(Option<String>),
    SelectPage(usize),
    NewPage,
    Rename(usize, String),
    Duplicate(usize),
    MovePage(usize, bool),
    DeletePage(usize),
    Layout(PageLayout),
    /// A Free page's "Allow overlap", on or off.
    Overlap,
    Aspect(Aspect),
    Starter(Starter),
    ApplyView(String),
    SaveView(String, bool),
    DeleteView(String),
    SetPick(usize, Option<Vec<String>>),
    ClearCross,
    Focus(Option<String>),
    Delete(String),
    ToggleImmune(String),
    SetSpan(String, CardSpan),
    Move(usize, usize),
    Title(String, String),
    Text(String, TextSpec),
    Unit(String, Option<ItemUnit>),
    /// A design card's columns, rows or look.
    Design(String, micro_parquet::designs::DesignUse),
    /// Another design for a design card, from the gallery.
    ChangeDesign(String),
    /// The gallery on one of its tabs.
    Gallery(super::gallery::GalleryTab),
    Add(DashItemKind),
    /// A new slicer: a pill in the top bar, or a card of its own.
    AddFilter(PageFilter, ShowAs),
    /// A slicer card's look.
    SlicerLook(String, micro_parquet::slicers::SlicerLook),
    /// Whether a slicer takes several values.
    SlicerSeveral(usize, bool),
    RemoveFilter(usize),
    Present(bool),
    OpenMenu(Menu, egui::Rect),
    Explore,
    ExploreAdd,
    Export(crate::ui::dashboard_export::ExportFormat),
    /// The Slides page opens with its Build window.
    AsSlides,
    PowerBiTheme,
    ImportBlueprint,
    HouseColours,
    ImportDesign,
    UseDesign(Option<String>),
    QuickKpi,
    Picture(Option<String>),
    EditKpi(String),
    Item(PageAct),
}

impl MicroParquetApp {
    /// The Dashboard page.
    pub(crate) fn render_dashboard_main(&mut self, ui: &mut egui::Ui) {
        let Some(mut dash) = self.project.dashboard.clone() else {
            ui.label(NO_PROJECT);
            return;
        };
        if self.dashboard_ui.tpl.is_some() {
            let mut rects = Vec::new();
            self.render_design_editor(ui, &mut rects);
            self.dashboard_ui.rects = rects;
            return;
        }
        self.dashboard_ui.rects.clear();
        self.dash_load_import(ui.ctx());
        self.dash_load_backgrounds(ui.ctx(), &dash);
        let before = dash.clone();
        if dash.pages.is_empty() {
            dash.pages.push(DashPage { id: "p1".into(), title: format!("{} 1", words::NEW_PAGE), layout: PageLayout::Columns, ..Default::default() });
        }
        let pi = self.dashboard_ui.page.min(dash.pages.len() - 1);
        self.dashboard_ui.page = pi;
        let mut acts: Vec<Act> = Vec::new();
        self.dash_take_picture(&mut dash, pi, &mut acts);
        let m = colours(self.dark_mode);
        let author = !self.shell6.mode.is_read_only();
        // the page draws over the central margin, edge to edge
        let mg = theme::MARGIN_CENTRAL;
        let full = egui::Rect::from_min_max(ui.max_rect().min - egui::vec2(mg.left, mg.top), ui.max_rect().max + egui::vec2(mg.right, mg.bottom));
        let mut page_ui = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(egui::Layout::top_down(egui::Align::Min)));
        page_ui.set_clip_rect(full.intersect(ui.clip_rect().expand2(egui::vec2(mg.left, mg.top))));
        let ui = &mut page_ui;
        ui.painter().rect_filled(full, 0.0, m.canvas);

        let bar = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), theme::DASH_BAR_H));
        self.dash_top_bar(ui, bar, &dash.pages[pi], author, &m, &mut acts);
        let mut top = bar.bottom();
        // the choices of a design slot being filled, and a refusal in plain words, under the bar
        if self.dashboard_ui.fill_slot.is_some() {
            let choices = self.dash_source_choices();
            let row = egui::Rect::from_min_max(egui::pos2(full.left() + theme::DASH_BAR_PAD_X, top + theme::DASH_BAR_GAP), egui::pos2(full.right(), top + theme::DASH_BAR_H));
            let mut rui = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
            let mut rects = std::mem::take(&mut self.dashboard_ui.rects);
            self.fill_row(&mut rui, &mut dash, pi, &choices, &mut rects);
            self.dashboard_ui.rects = rects;
            top = row.bottom();
        }
        // what went wrong last, else what is wrong with the page's design picture (a changed or missing file)
        let notice = if self.dashboard_ui.notice.is_empty() { dash.pages.get(pi).and_then(|p| self.dash_design_note(p)).unwrap_or_default() } else { self.dashboard_ui.notice.clone() };
        if !notice.is_empty() {
            let g = galley(ui, &notice, theme::DASH_PILL_TEXT, egui::FontFamily::Proportional, m.bad, Some(full.width() - 2.0 * theme::DASH_BAR_PAD_X));
            let h = g.size().y + 2.0 * theme::DASH_PILL_PAD.y;
            ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(full.left(), top), egui::pos2(full.right(), top + h)), 0.0, m.bad_soft);
            ui.painter().galley(egui::pos2(full.left() + theme::DASH_BAR_PAD_X, top + theme::DASH_PILL_PAD.y), g, m.bad);
            top += h;
        }

        let body = egui::Rect::from_min_max(egui::pos2(full.left(), top), full.max);
        let pages_r = egui::Rect::from_min_size(body.min, egui::vec2(theme::DASH_PAGES_W.min(body.width() * theme::HALF), body.height()));
        self.dash_pages_column(ui, pages_r, &dash, pi, author, &m, &mut acts);
        let selected = self.dashboard_ui.selected.clone().filter(|s| dash.pages[pi].items.iter().any(|i| &i.id == s));
        let shown = selected.clone().or_else(|| dash.pages[pi].items.first().map(|i| i.id.clone()));
        let insp_w = if author { theme::DASH_INSP_W.min((body.width() - pages_r.width()) * theme::HALF) } else { 0.0 };
        let canvas = egui::Rect::from_min_max(egui::pos2(pages_r.right(), body.top()), egui::pos2(body.right() - insp_w, body.bottom()));
        let page = dash.pages[pi].clone();
        if !self.dashboard_ui.presentation_mode {
            self.dash_canvas(ui, canvas, &page, dash.default_kpi_unit, author, "", &mut acts);
        }
        // (Present covers the studio: its inspector is not drawn under it)
        if author && !self.dashboard_ui.presentation_mode {
            let side = egui::Rect::from_min_max(egui::pos2(canvas.right(), body.top()), body.max);
            let item = shown.and_then(|id| page.items.iter().find(|i| i.id == id)).cloned();
            self.dash_inspector(ui, side, &page, item.as_ref(), &m, &mut acts);
        }
        let ctx = ui.ctx().clone();
        if self.dashboard_ui.presentation_mode {
            self.dash_present(&ctx, &page, dash.default_kpi_unit, &mut acts);
        }
        // Esc lets the selected card go, when nothing else is open that Esc closes first
        let quiet = self.dashboard_ui.v6.menu.is_none() && self.dashboard_ui.v6.explore.is_none() && self.dashboard_ui.v6.focus.is_none() && self.dashboard_ui.export.is_none() && self.dashboard_ui.ctx_menu.is_none() && !self.dashboard_ui.presentation_mode;
        if quiet && self.dashboard_ui.selected.is_some() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) && ctx.memory(|mm| mm.focused().is_none()) {
            acts.push(Act::Select(None));
        }
        self.dash_menus(&ctx, &dash, pi, &m, &mut acts);
        let mut rects = std::mem::take(&mut self.dashboard_ui.rects);
        if let Some(("remove", id)) = self.render_item_menu(&ctx, &dash, pi, &mut rects) {
            acts.push(Act::Delete(id));
        }
        self.dashboard_ui.rects = rects;

        for a in acts {
            self.dash_apply(&ctx, &mut dash, a);
        }
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.egui_wants_keyboard_input();
        self.settle_dashboard_edit(before, dash, busy);
        if let Some(key) = self.dashboard_ui.open_source.take() {
            self.dash_open_source(&key);
        }
        let mut rects = std::mem::take(&mut self.dashboard_ui.rects);
        self.render_export_dialog(&ctx, &mut rects);
        self.dashboard_ui.rects = rects;
        self.render_quick_kpi_dialog(&ctx, &m);
        self.ws.hint_rects = self.dashboard_ui.rects.clone();
    }

    /// A picture picked for a new picture card (or to replace one): read, checked for size, and put on the page.
    fn dash_take_picture(&mut self, dash: &mut Dashboard, pi: usize, acts: &mut Vec<Act>) {
        let Some((replace, path)) = self.dashboard_ui.image_job.take() else { return };
        let made = ImageSpec::from_file(&path);
        match made {
            Ok(spec) => {
                self.dashboard_ui.notice.clear();
                match replace.and_then(|id| dash.pages[pi].items.iter().position(|i| i.id == id)) {
                    Some(ii) => dash.pages[pi].items[ii].kind = DashItemKind::Image(spec),
                    None => acts.push(Act::Add(DashItemKind::Image(spec))),
                }
            }
            Err(e) => self.dashboard_ui.notice = format!("{:#}", e),
        }
    }

    /// The top bar.
    fn dash_top_bar(&mut self, ui: &mut egui::Ui, bar: egui::Rect, page: &DashPage, author: bool, m: &Mc, acts: &mut Vec<Act>) {
        let c = &m.c;
        ui.painter().rect_filled(bar, 0.0, c.surface);
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, theme::line(c.border));
        let cy = bar.center().y;
        // the right-hand group first (it keeps its room; the slicers take what is left)
        let mut items: Vec<(String, &'static str)> = Vec::new();
        items.push((String::new(), "Bookmarks"));
        if author {
            items.push((words::BOOKMARK.to_string(), "Bookmark"));
        }
        items.push((String::new(), "Aspect"));
        if author {
            items.push((String::new(), "Layout"));
            items.push((words::TEMPLATES.to_string(), "Templates"));
            items.push((format!("{} {}", theme::ph::SPARKLE, words::AUTO_EXPLORE), "Auto-Explore"));
        }
        if self.exports_allowed() {
            items.push((words::EXPORT.to_string(), "Export"));
        }
        items.push((format!("{} {}", theme::ph::PLAY, words::PRESENT), "Present"));
        let view_label = self.dash_view_label(page);
        let layout_label = layout_word(page.layout);
        let widths: Vec<f32> = items
            .iter()
            .map(|(label, name)| match *name {
                "Bookmarks" => select_w(ui, &view_label),
                "Layout" => select_w(ui, &longest_layout_word(ui)),
                "Aspect" => super::top_bar::seg_width(ui, &["16:9", "16:10", "4:3"]),
                _ => button_size(ui, label, true).x,
            })
            .collect();
        let total: f32 = widths.iter().sum::<f32>() + theme::DASH_BAR_BTN_GAP * (items.len().saturating_sub(1)) as f32;
        let mut x = (bar.right() - theme::DASH_BAR_PAD_X - total).max(bar.left() + theme::DASH_BAR_PAD_X);
        let right_start = x;
        let bh = button_size(ui, "X", true).y;
        for ((label, name), w) in items.iter().zip(widths) {
            let r = egui::Rect::from_min_size(egui::pos2(x, cy - bh * theme::HALF), egui::vec2(w, bh));
            x = r.right() + theme::DASH_BAR_BTN_GAP;
            self.dashboard_ui.rects.push((name.to_string(), r));
            match *name {
                "Bookmarks" => {
                    let sr = egui::Rect::from_center_size(r.center(), egui::vec2(w, select_h()));
                    if select_box(ui, "dash6_views", sr, &view_label, m).clicked() {
                        acts.push(Act::OpenMenu(Menu::Bookmarks, sr));
                    }
                }
                "Layout" => {
                    let sr = egui::Rect::from_center_size(r.center(), egui::vec2(w, select_h()));
                    if select_box(ui, "dash6_layout", sr, &layout_label, m).clicked() {
                        acts.push(Act::OpenMenu(Menu::Layout, sr));
                    }
                }
                "Aspect" => {
                    let sr = egui::Rect::from_center_size(r.center(), egui::vec2(w, super::top_bar::seg_height()));
                    let cur = Aspect::of(page);
                    let segs: Vec<(&str, bool)> = Aspect::ALL.iter().map(|a| (a.label(), cur == Some(*a))).collect();
                    if let Some(i) = super::top_bar::seg(ui, "dash6_aspect", sr, &segs, "", c) {
                        if !author {
                            self.status_message = words::READ_ONLY.to_string();
                        } else if let Some(a) = Aspect::ALL.get(i) {
                            acts.push(Act::Aspect(*a));
                        }
                    }
                }
                _ => {
                    let look = if *name == "Present" { Look::Primary } else { Look::Plain };
                    if button(ui, r, label, look, true, None, m).clicked() {
                        acts.push(match *name {
                            "Bookmark" => Act::OpenMenu(Menu::Bookmark, r),
                            "Templates" => Act::OpenMenu(Menu::Templates, r),
                            "Auto-Explore" => Act::Explore,
                            "Export" => Act::OpenMenu(Menu::Export, r),
                            _ => Act::Present(true),
                        });
                    }
                }
            }
        }
        // the slicers: one pill per page filter, then the click on a mark, then "+ Filter"
        let mut x = bar.left() + theme::DASH_BAR_PAD_X;
        let limit = right_start - theme::DASH_BAR_GAP;
        let ph = theme::DASH_PILL_TEXT * theme::SHELL_LINE + 2.0 * theme::DASH_PILL_PAD.y + 2.0;
        // (a slicer with a card of its own is on the page, not up here)
        let pills: Vec<(usize, &PageFilter)> = page.filters.iter().enumerate().filter(|(_, f)| !page.has_slicer_card(&f.id)).collect();
        for (n, &(i, f)) in pills.iter().enumerate() {
            let pick = page.state.filter_picks.get(i).cloned().flatten().filter(|v| micro_parquet::slicers::is_active(f, v));
            let value = pick.as_ref().map(|v| micro_parquet::slicers::pick_words(f.kind, v)).unwrap_or_else(|| words::ALL.to_string());
            let vals = self.dashboard_ui.values.get(&f.id).filter(|_| !f.kind.is_range()).map(|v| v.values.clone()).unwrap_or_default();
            let widest = vals.iter().chain(std::iter::once(&value)).map(|v| galley(ui, v, theme::DASH_PILL_TEXT, theme::family_semibold(), c.text, None).size().x).fold(0.0, f32::max).min(theme::DASH_PILL_MAX_VALUE_W);
            let lg = galley(ui, &format!("{}:", f.label), theme::DASH_PILL_TEXT, egui::FontFamily::Proportional, c.muted, None);
            let clear = pick.is_some();
            let cg = galley(ui, "\u{d7}", theme::DASH_PILL_CLEAR_TEXT, theme::family_bold(), c.accent, None);
            let w = 2.0 + 2.0 * theme::DASH_PILL_PAD.x + lg.size().x + theme::DASH_PILL_GAP + widest + theme::DASH_PILL_VALUE_PAD_R + theme::DASH_CHEVRON_W + if clear { theme::DASH_PILL_GAP + cg.size().x } else { 0.0 };
            // the pills that don't fit are one more pill, so no slicer in force is ever out of reach
            let left = pills.len() - n;
            let more = words::more(left);
            let mw = 2.0 + 2.0 * theme::DASH_PILL_PAD.x + galley(ui, &more, theme::DASH_PILL_TEXT, theme::family_semibold(), c.text, None).size().x;
            if x + w + if left > 1 { theme::DASH_BAR_GAP + mw } else { 0.0 } > limit {
                let r = egui::Rect::from_min_size(egui::pos2(x, cy - ph * theme::HALF), egui::vec2(mw, ph));
                if r.right() <= limit {
                    x = r.right() + theme::DASH_BAR_GAP;
                    let g = galley(ui, &more, theme::DASH_PILL_TEXT, theme::family_semibold(), c.text, None);
                    ui.painter().rect(r, r.height() * theme::HALF, c.surface, theme::line(c.border), egui::StrokeKind::Middle);
                    ui.painter().galley(r.center() - g.size() * theme::HALF, g, c.text);
                    self.dashboard_ui.rects.push(("More filters".into(), r));
                    if ui.interact(r, egui::Id::unique("dash6_slicer_more"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        acts.push(Act::OpenMenu(Menu::MoreSlicers(pills[n..].iter().map(|(i, _)| *i).collect()), r));
                    }
                }
                break;
            }
            let r = egui::Rect::from_min_size(egui::pos2(x, cy - ph * theme::HALF), egui::vec2(w, ph));
            x = r.right() + theme::DASH_BAR_GAP;
            ui.painter().rect(r, r.height() * theme::HALF, c.surface, theme::line(c.border), egui::StrokeKind::Middle);
            let mut tx = r.left() + 1.0 + theme::DASH_PILL_PAD.x;
            ui.painter().galley(egui::pos2(tx, r.center().y - lg.size().y * theme::HALF), lg.clone(), c.muted);
            tx += lg.size().x + theme::DASH_PILL_GAP;
            let sel = egui::Rect::from_min_max(egui::pos2(tx, r.top()), egui::pos2(tx + widest + theme::DASH_PILL_VALUE_PAD_R + theme::DASH_CHEVRON_W, r.bottom()));
            let vg = galley(ui, &value, theme::DASH_PILL_TEXT, theme::family_semibold(), c.text, Some(widest + 1.0));
            ui.painter().galley(egui::pos2(tx, r.center().y - vg.size().y * theme::HALF), vg, c.text);
            chevron(ui.painter(), egui::pos2(sel.right() - theme::DASH_CHEVRON_W * theme::HALF, r.center().y), c.text);
            let resp = ui.interact(sel, egui::Id::unique(("dash6_slicer", &f.id)), egui::Sense::click());
            self.dashboard_ui.rects.push((format!("Filter {}", f.label), sel));
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                acts.push(Act::OpenMenu(Menu::Slicer(i), r));
            }
            if clear {
                let xr = egui::Rect::from_min_size(egui::pos2(sel.right() + theme::DASH_PILL_GAP, r.center().y - cg.size().y * theme::HALF), cg.size());
                ui.painter().galley(xr.min, cg, c.accent);
                self.dashboard_ui.rects.push((format!("Clear filter {}", f.label), xr));
                if ui.interact(xr.expand(2.0), egui::Id::unique(("dash6_slicer_x", &f.id)), egui::Sense::click()).on_hover_text(super::dashboard_slicer::words::CLEAR_TIP).clicked() {
                    acts.push(Act::SetPick(i, None));
                }
            }
        }
        if let Some(cp) = page.state.cross.as_ref() {
            let text = format!("{}: {} = {}", words::CROSS, cp.dimension, cp.value);
            let g = galley(ui, &text, theme::DASH_PILL_TEXT, theme::family_semibold(), c.text, None);
            let cg = galley(ui, "\u{d7}", theme::DASH_PILL_TEXT, egui::FontFamily::Proportional, c.text, None);
            let w = 2.0 * theme::DASH_PILL_PAD.x + g.size().x + theme::DASH_PILL_GAP + cg.size().x;
            if x + w <= limit {
                let r = egui::Rect::from_min_size(egui::pos2(x, cy - ph * theme::HALF), egui::vec2(w, ph));
                x = r.right() + theme::DASH_BAR_GAP;
                ui.painter().rect_filled(r, r.height() * theme::HALF, c.accent_soft);
                ui.painter().galley(egui::pos2(r.left() + theme::DASH_PILL_PAD.x, r.center().y - g.size().y * theme::HALF), g, c.text);
                let xr = egui::Rect::from_min_size(egui::pos2(r.right() - theme::DASH_PILL_PAD.x - cg.size().x, r.center().y - cg.size().y * theme::HALF), cg.size());
                ui.painter().galley(xr.min, cg, c.text);
                self.dashboard_ui.rects.push(("Cross chip".into(), r));
                if ui.interact(r, egui::Id::unique("dash6_cross"), egui::Sense::click()).clicked() {
                    acts.push(Act::ClearCross);
                }
            }
        }
        if author {
            let sz = button_size(ui, words::ADD_FILTER, true);
            if x + sz.x <= limit {
                let r = egui::Rect::from_min_size(egui::pos2(x, cy - sz.y * theme::HALF), sz);
                self.dashboard_ui.rects.push(("Add filter".into(), r));
                let off = (page.filters.len() >= MAX_PAGE_FILTERS).then_some(TOO_MANY_FILTERS);
                if button(ui, r, words::ADD_FILTER, Look::Plain, true, off, m).clicked() {
                    acts.push(Act::OpenMenu(Menu::AddFilter(Default::default()), r));
                }
            }
        }
    }

    /// The name the Bookmarks select shows: the view the page is in, else the first view, else that there is none.
    fn dash_view_label(&self, page: &DashPage) -> String {
        let value_of = |id: &str| -> Vec<String> { self.dashboard_ui.values.get(id).map(|v| v.values.clone()).unwrap_or_default() };
        let on = page.views.iter().find(|v| page.view_is_on(v, &value_of)).or(page.views.first());
        format!("{} {}", crate::ui::emoji::BOOKMARK, on.map(|v| v.name.as_str()).unwrap_or(words::NO_BOOKMARKS))
    }

    /// The pages column.
    #[allow(clippy::too_many_arguments)]
    fn dash_pages_column(&mut self, ui: &mut egui::Ui, rect: egui::Rect, dash: &Dashboard, pi: usize, author: bool, m: &Mc, acts: &mut Vec<Act>) {
        let c = &m.c;
        ui.painter().rect_filled(rect, 0.0, c.surface);
        ui.painter().vline(rect.right() - 0.5, rect.y_range(), theme::line(c.border));
        let inner = rect.shrink(theme::DASH_PAGES_PAD);
        let mut y = inner.top();
        let hg = super::model::caps(ui, words::PAGES, theme::DASH_PAGES_HEAD, c.muted);
        ui.painter().galley(egui::pos2(inner.left() + theme::DASH_PAGES_HEAD_PAD.x, y), hg.clone(), c.muted);
        y += hg.size().y + theme::DASH_PAGES_HEAD_PAD.y + theme::DASH_PAGES_GAP;
        let row_h = theme::DASH_PAGES_TEXT * theme::SHELL_LINE + 2.0 * theme::DASH_PAGE_ROW_PAD.y;
        for (i, p) in dash.pages.iter().enumerate() {
            let r = egui::Rect::from_min_size(egui::pos2(inner.left(), y), egui::vec2(inner.width(), row_h));
            y = r.bottom() + theme::DASH_PAGES_GAP;
            let resp = ui.interact(r, egui::Id::unique(("dash6_page", i)), egui::Sense::click());
            let on = i == pi;
            if on {
                ui.painter().rect_filled(r, theme::DASH_PAGE_ROW_RADIUS, c.accent_soft);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, theme::DASH_PAGE_ROW_RADIUS, c.hover);
            }
            let name = if p.title.trim().is_empty() { words::NEW_PAGE } else { p.title.as_str() };
            let (family, ink) = if on { (theme::family_semibold(), c.accent) } else { (egui::FontFamily::Proportional, c.text) };
            let g = galley(ui, &format!("{}. {}", i + 1, name), theme::DASH_PAGES_TEXT, family, ink, Some(r.width() - 2.0 * theme::DASH_PAGE_ROW_PAD.x));
            ui.painter().galley(egui::pos2(r.left() + theme::DASH_PAGE_ROW_PAD.x, r.center().y - g.size().y * theme::HALF), g, ink);
            self.dashboard_ui.rects.push((format!("Page {}", i + 1), r));
            if resp.clicked() {
                acts.push(Act::SelectPage(i));
            }
            if resp.secondary_clicked() && author {
                let at = ui.input(|inp| inp.pointer.interact_pos()).unwrap_or(r.left_bottom());
                acts.push(Act::SelectPage(i));
                acts.push(Act::OpenMenu(Menu::Page(i), egui::Rect::from_min_size(at, egui::Vec2::ZERO)));
            }
        }
        // (a viewer file gets no new pages)
        if self.shell6.viewer_file.is_some() {
            return;
        }
        let sz = button_size(ui, words::ADD_PAGE, true);
        let br = egui::Rect::from_min_size(egui::pos2(inner.left(), y - theme::DASH_PAGES_GAP + theme::DASH_PAGES_GAP), egui::vec2(inner.width(), sz.y));
        self.dashboard_ui.rects.push(("Add page".into(), br));
        if button(ui, br, words::ADD_PAGE, Look::Plain, true, (!author).then_some(words::READ_ONLY), m).clicked() {
            acts.push(Act::NewPage);
        }
        if author {
            let top = br.bottom() + theme::DASH_PAGES_HINT_GAP;
            ui.painter().hline(inner.x_range(), top + 0.5, theme::line(c.border));
            let mut job = egui::text::LayoutJob::simple(words::PAGES_HINT.to_string(), egui::FontId::proportional(theme::DASH_PAGES_HINT), c.muted, inner.width());
            for s in &mut job.sections {
                s.format.line_height = Some(theme::DASH_PAGES_HINT * theme::SHELL_LINE);
            }
            let g = ui.fonts_mut(|f| f.layout_job(job));
            ui.painter().galley(egui::pos2(inner.left(), top + 1.0 + theme::DASH_PAGES_HINT_GAP), g, c.muted);
        }
    }

    /// Applies one action to the frame's copy of the dashboard.
    fn dash_apply(&mut self, ctx: &egui::Context, dash: &mut Dashboard, a: Act) {
        let pi = self.dashboard_ui.page.min(dash.pages.len().saturating_sub(1));
        let taken_items: Vec<String> = dash.pages.iter().flat_map(|p| p.items.iter().map(|i| i.id.clone())).collect();
        let author = !self.shell6.mode.is_read_only();
        match a {
            Act::Select(id) => {
                self.dashboard_ui.selected = id;
            }
            Act::SelectPage(i) => {
                if i != self.dashboard_ui.page {
                    self.dashboard_ui.selected = None;
                    self.dashboard_ui.v6.focus = None;
                }
                self.dashboard_ui.page = i.min(dash.pages.len().saturating_sub(1));
            }
            Act::NewPage => {
                let taken: Vec<String> = dash.pages.iter().map(|p| p.id.clone()).collect();
                let id = self.dashboard_ui.fresh_id("p", &taken);
                let n = dash.pages.len() + 1;
                let mut next = || String::new();
                dash.pages.push(Starter::Blank.page(&id, &format!("{} {}", words::NEW_PAGE, n), &mut next));
                self.dashboard_ui.page = dash.pages.len() - 1;
                self.dashboard_ui.selected = None;
            }
            Act::Rename(i, name) => {
                if let Some(p) = dash.pages.get_mut(i) {
                    let name = name.trim();
                    if !name.is_empty() {
                        p.title = name.to_string();
                    }
                }
            }
            Act::Duplicate(i) => {
                if let Some(src) = dash.pages.get(i).cloned() {
                    let taken: Vec<String> = dash.pages.iter().map(|p| p.id.clone()).collect();
                    let mut copy = src.clone();
                    copy.id = self.dashboard_ui.fresh_id("p", &taken);
                    copy.title = format!("{} (copy)", src.title);
                    let mut taken = taken_items.clone();
                    for it in &mut copy.items {
                        let new = self.dashboard_ui.fresh_id("i", &taken);
                        taken.push(new.clone());
                        copy.state.drill.remove(&it.id);
                        it.id = new;
                    }
                    copy.state.cross = None;
                    let taken: Vec<String> = dash.pages.iter().flat_map(|p| p.filters.iter().map(|f| f.id.clone())).collect();
                    copy.rename_filters(&mut || self.dashboard_ui.fresh_id("f", &taken));
                    dash.pages.insert(i + 1, copy);
                    self.dashboard_ui.page = i + 1;
                    self.dashboard_ui.selected = None;
                }
            }
            Act::MovePage(i, up) => {
                if up && i > 0 && i < dash.pages.len() {
                    dash.pages.swap(i, i - 1);
                    self.dashboard_ui.page = i - 1;
                } else if !up && i + 1 < dash.pages.len() {
                    dash.pages.swap(i, i + 1);
                    self.dashboard_ui.page = i + 1;
                }
            }
            Act::DeletePage(i) => {
                if i < dash.pages.len() {
                    dash.pages.remove(i);
                    if dash.pages.is_empty() {
                        dash.pages.push(DashPage { id: "p1".into(), title: format!("{} 1", words::NEW_PAGE), layout: PageLayout::Columns, ..Default::default() });
                    }
                    self.dashboard_ui.page = i.min(dash.pages.len() - 1);
                    self.dashboard_ui.selected = None;
                    self.dashboard_ui.v6.focus = None;
                }
            }
            Act::Layout(l) => {
                let page = &mut dash.pages[pi];
                if page.layout != l {
                    let res = match l {
                        PageLayout::Columns => {
                            page.to_columns();
                            Ok(())
                        }
                        PageLayout::Free => page.to_free(),
                        PageLayout::Grid { per_row } => {
                            page.to_grid();
                            page.layout = PageLayout::Grid { per_row };
                            Ok(())
                        }
                    };
                    match res {
                        Ok(()) => self.status_message = format!("Layout: {}.", layout_word(l)),
                        Err(e) => self.dashboard_ui.notice = format!("{:#}", e),
                    }
                }
            }
            Act::Overlap => dash.pages[pi].allow_overlap = !dash.pages[pi].allow_overlap,
            Act::Aspect(asp) => dash.pages[pi].set_height(asp.page_height()),
            Act::Starter(s) => {
                let taken: Vec<String> = dash.pages.iter().map(|p| p.id.clone()).collect();
                let id = self.dashboard_ui.fresh_id("p", &taken);
                let mut taken_i = taken_items.clone();
                let mut next = || {
                    let n = self.dashboard_ui.fresh_id("i", &taken_i);
                    taken_i.push(n.clone());
                    n
                };
                let page = s.page(&id, s.title(), &mut next);
                dash.pages.push(page);
                self.dashboard_ui.page = dash.pages.len() - 1;
                self.dashboard_ui.selected = None;
                self.status_message = format!("Added the page '{}'.", s.title());
            }
            Act::ApplyView(name) => {
                let values: std::collections::HashMap<String, Vec<String>> = self.dashboard_ui.values.iter().map(|(k, v)| (k.clone(), v.values.clone())).collect();
                let value_of = |id: &str| values.get(id).cloned().unwrap_or_default();
                match dash.pages[pi].apply_view(&name, &value_of) {
                    Ok(notes) => {
                        self.dashboard_ui.notice = notes.join(" ");
                        self.status_message = format!("Applied bookmark: {}", name);
                    }
                    Err(e) => self.dashboard_ui.notice = format!("{}", e),
                }
            }
            Act::SaveView(name, latest) => match dash.pages[pi].save_view(&name, latest) {
                Ok(()) => {
                    self.dashboard_ui.notice.clear();
                    self.status_message = format!("Saved bookmark: {}", name.trim());
                }
                Err(e) => self.dashboard_ui.notice = format!("{}", e),
            },
            Act::DeleteView(name) => {
                dash.pages[pi].delete_view(&name);
            }
            Act::SetPick(i, pick) => {
                if let Some(slot) = dash.pages[pi].state.filter_picks.get_mut(i) {
                    *slot = pick;
                }
            }
            Act::ClearCross => dash.pages[pi].state.cross = None,
            Act::Focus(id) => self.dashboard_ui.v6.focus = id,
            // a slicer goes with its card: a filter nobody can see would still change the page's numbers
            Act::Delete(id) if dash.pages[pi].slicer_of(&id).is_some() => {
                if let Some(i) = dash.pages[pi].slicer_of(&id) {
                    self.dash_apply(ctx, dash, Act::RemoveFilter(i));
                    self.dashboard_ui.selected = None;
                    if self.dashboard_ui.v6.focus.as_deref() == Some(id.as_str()) {
                        self.dashboard_ui.v6.focus = None;
                    }
                }
            }
            Act::Delete(id) => {
                if let Some(ii) = dash.pages[pi].items.iter().position(|i| i.id == id) {
                    let gone = dash.pages[pi].items.remove(ii);
                    self.dashboard_ui.items.remove(&gone.id);
                    dash.pages[pi].state.drill.remove(&gone.id);
                    if dash.pages[pi].state.cross.as_ref().is_some_and(|c| c.item == gone.id) {
                        dash.pages[pi].state.cross = None;
                    }
                    self.dashboard_ui.selected = None;
                    if self.dashboard_ui.v6.focus.as_deref() == Some(id.as_str()) {
                        self.dashboard_ui.v6.focus = None;
                    }
                }
            }
            Act::ToggleImmune(id) => {
                if let Some(it) = dash.pages[pi].items.iter_mut().find(|i| i.id == id) {
                    it.immune = !it.immune;
                }
            }
            Act::SetSpan(id, span) => {
                if let Some(it) = dash.pages[pi].items.iter_mut().find(|i| i.id == id) {
                    it.span = Some(span.clamped());
                }
            }
            Act::Move(from, to) => {
                cols::move_item(&mut dash.pages[pi].items, from, to);
            }
            Act::Title(id, t) => {
                if let Some(it) = dash.pages[pi].items.iter_mut().find(|i| i.id == id) {
                    match &mut it.kind {
                        DashItemKind::Kpi(k) => {
                            k.title = t.clone();
                            it.title_override = None;
                        }
                        _ => it.title_override = if t.trim().is_empty() { None } else { Some(t) },
                    }
                }
            }
            Act::Text(id, spec) => {
                if let Some(it) = dash.pages[pi].items.iter_mut().find(|i| i.id == id) {
                    it.kind = DashItemKind::Text(spec);
                }
            }
            Act::Unit(id, u) => {
                if let Some(it) = dash.pages[pi].items.iter_mut().find(|i| i.id == id) {
                    it.unit = u;
                }
            }
            Act::Design(id, u) => {
                if let Some(DashItemKind::Extended(c)) = dash.pages[pi].items.iter_mut().find(|i| i.id == id).map(|i| &mut i.kind) {
                    c.design = Some(u);
                }
            }
            Act::ChangeDesign(id) => {
                if let Some(DashItemKind::Extended(c)) = dash.pages[pi].items.iter().find(|i| i.id == id).map(|i| &i.kind) {
                    if let Some(u) = &c.design {
                        let table = self.design_table_of(&c.tab).map(|t| t.tab);
                        self.open_gallery_for(u, table, super::gallery::Replaces::Card(id));
                    }
                }
            }
            Act::Gallery(tab) => self.open_gallery(tab),
            Act::Add(kind) => self.dash_add_item(dash, pi, kind),
            Act::AddFilter(f, show) => {
                let id = f.id.clone();
                match dash.pages[pi].add_filter(f) {
                    Ok(()) => {
                        self.dashboard_ui.notice.clear();
                        if let Some(look) = show.look() {
                            let n = dash.pages[pi].items.len();
                            self.dash_add_item(dash, pi, DashItemKind::Slicer(micro_parquet::slicers::SlicerSpec { filter: id, look }));
                            match dash.pages[pi].items.get_mut(n) {
                                Some(card) => card.span = Some(show.span()),
                                // a full Free page has no room for the card (the notice says so): no slicer either
                                None => {
                                    let last = dash.pages[pi].filters.len().saturating_sub(1);
                                    dash.pages[pi].remove_filter(last);
                                }
                            }
                        }
                    }
                    Err(e) => self.dashboard_ui.notice = format!("{}", e),
                }
            }
            Act::SlicerLook(id, look) => {
                if let Some(DashItemKind::Slicer(s)) = dash.pages[pi].items.iter_mut().find(|i| i.id == id).map(|i| &mut i.kind) {
                    s.look = look;
                }
            }
            Act::SlicerSeveral(i, multi) => {
                let page = &mut dash.pages[pi];
                if let Some(f) = page.filters.get_mut(i) {
                    f.multi = multi;
                }
                // one value at a time: the first of those picked stays
                if let Some(Some(p)) = page.state.filter_picks.get_mut(i).filter(|_| !multi) {
                    p.truncate(1);
                }
            }
            Act::RemoveFilter(i) => dash.pages[pi].remove_filter(i),
            Act::Present(on) => {
                self.dashboard_ui.presentation_mode = on;
                self.dashboard_ui.v6.menu = None;
                if on {
                    self.dashboard_ui.selected = None;
                }
            }
            Act::OpenMenu(menu, anchor) => {
                if self.dashboard_ui.v6.menu.as_ref() == Some(&menu) {
                    self.dashboard_ui.v6.menu = None;
                } else {
                    if let Menu::Bookmark = menu {
                        self.dashboard_ui.v6.bookmark = Some((words::new_bookmark(dash.pages[pi].views.len() + 1), false));
                    }
                    self.dashboard_ui.v6.menu = Some(menu);
                    self.dashboard_ui.v6.anchor = anchor;
                }
            }
            Act::Explore => match self.table_to_explore() {
                Some(idx) => self.explore_tab(idx),
                None => self.status_message = words::NEED_TABLE.to_string(),
            },
            Act::ExploreAdd => {
                if let Some(pv) = self.dashboard_ui.v6.explore.take() {
                    // a dashboard that is one empty page (a new one) takes the preview's pages in its place
                    if dash.pages.len() == 1 && dash.pages[0].items.is_empty() && dash.pages[0].filters.is_empty() {
                        dash.pages.clear();
                    }
                    let mut taken: Vec<String> = dash.pages.iter().map(|p| p.id.clone()).collect();
                    let mut taken_i = taken_items.clone();
                    let first = dash.pages.len();
                    for mut p in pv.pages {
                        p.id = self.dashboard_ui.fresh_id("p", &taken);
                        taken.push(p.id.clone());
                        for it in &mut p.items {
                            let n = self.dashboard_ui.fresh_id("i", &taken_i);
                            taken_i.push(n.clone());
                            it.id = n;
                        }
                        dash.pages.push(p);
                    }
                    self.dashboard_ui.page = first.min(dash.pages.len().saturating_sub(1));
                    self.dashboard_ui.selected = None;
                    self.dashboard_ui.explore_banner = Some(pv.banner);
                    self.status_message = format!("Starter dashboard added as a new page ({} rows of '{}').", micro_parquet::models::format_with_commas(pv.rows as f64, 0), pv.table);
                }
            }
            Act::ImportBlueprint => self.open_blueprint_importer(),
            Act::AsSlides => {
                self.slides_open_build(false);
                if !self.shell6.mode.is_read_only() {
                    self.activate_panel6(micro_parquet::shell6::Panel6::Slides);
                }
            }
            Act::Export(f) => self.dashboard_ui.export = Some(crate::ui::dashboard_export::ExportDlg { format: f, ..Default::default() }),
            Act::PowerBiTheme => self.import_powerbi_theme(ctx),
            Act::HouseColours => self.open_settings(Some(micro_parquet::workspace::SettingsSection::Colours)),
            Act::ImportDesign => {
                #[cfg(not(test))]
                if let Some(p) = rfd::FileDialog::new().add_filter("Picture", &["png", "jpg", "jpeg"]).pick_file() {
                    self.dashboard_ui.import_path = Some(p);
                }
            }
            Act::UseDesign(name) => self.dash_apply_design(dash, pi, name.as_deref()),
            Act::QuickKpi => self.open_quick_kpi(),
            Act::Picture(replace) => self.dash_pick_image(replace),
            Act::EditKpi(id) => {
                self.shell6.kpis_page.selected = Some(id);
                self.activate_panel6(micro_parquet::shell6::Panel6::Kpis);
            }
            Act::Item(p) => match p {
                PageAct::Cross(c) => {
                    dash.pages[pi].state.toggle_cross(c);
                    self.dashboard_ui.notice.clear();
                }
                PageAct::DrillDown(item, v) => dash.pages[pi].state.drill_down(&item, &v),
                PageAct::DrillBack(item, depth) => dash.pages[pi].state.drill_back_to(&item, depth),
                PageAct::Notice(msg) => self.dashboard_ui.notice = msg,
                PageAct::OpenSlot(n) => self.dashboard_ui.fill_slot = Some(n),
                PageAct::Add(kind) => self.dash_add_item(dash, pi, kind),
                PageAct::SetRect(item, r) => {
                    if let Some(i) = dash.pages[pi].items.iter_mut().find(|i| i.id == item) {
                        i.rect = Some(r);
                    }
                }
                PageAct::SetPick(i, pick) => self.dash_apply(ctx, dash, Act::SetPick(i, pick)),
                PageAct::OpenSlicer(i, at) => self.dash_apply(ctx, dash, Act::OpenMenu(Menu::Slicer(i), at)),
                PageAct::OpenSource(key) => self.dashboard_ui.open_source = Some(key),
                PageAct::ShowRowsMark(item, mark) => self.dash_show_rows(&dash.pages[pi], &item, crate::ui::dashboard::DashRows::Mark(mark)),
                PageAct::ShowRowsKpi(item) => self.dash_show_rows(&dash.pages[pi], &item, crate::ui::dashboard::DashRows::Kpi),
                PageAct::ShowRowsCell(item, row, column, key) => self.dash_show_rows(&dash.pages[pi], &item, crate::ui::dashboard::DashRows::Cell { row, column, nested_key: key }),
            },
        }
        let _ = author;
    }
}

/// The words of the layout select.
pub(crate) fn layout_word(l: PageLayout) -> String {
    match l {
        PageLayout::Columns => words::LAYOUT_COLUMNS.to_string(),
        PageLayout::Grid { per_row } => words::layout_grid(per_row),
        PageLayout::Free => words::LAYOUT_FREE.to_string(),
    }
}

/// Every layout the select offers.
pub(crate) fn layouts() -> Vec<PageLayout> {
    let mut v = vec![PageLayout::Columns];
    v.extend((1..=MAX_PER_ROW).map(|per_row| PageLayout::Grid { per_row }));
    v.push(PageLayout::Free);
    v
}

fn longest_layout_word(ui: &egui::Ui) -> String {
    layouts().into_iter().map(layout_word).max_by(|a, b| galley(ui, a, theme::DASH_SELECT_TEXT, egui::FontFamily::Proportional, egui::Color32::WHITE, None).size().x.total_cmp(&galley(ui, b, theme::DASH_SELECT_TEXT, egui::FontFamily::Proportional, egui::Color32::WHITE, None).size().x)).unwrap_or_default()
}

/// A select's height: 11 px text, `py-0.5`, the border.
pub(crate) fn select_h() -> f32 {
    theme::DASH_SELECT_TEXT * theme::SHELL_LINE + 2.0 * theme::DASH_SELECT_PAD.y + 2.0
}

/// A select as wide as its words: padding, the text, the chevron.
pub(crate) fn select_w(ui: &egui::Ui, text: &str) -> f32 {
    let g = galley(ui, text, theme::DASH_SELECT_TEXT, egui::FontFamily::Proportional, egui::Color32::WHITE, None);
    (2.0 + 2.0 * theme::DASH_SELECT_PAD.x + g.size().x + theme::DASH_CHEVRON_W).ceil()
}

/// Chrome's select arrow: a small open chevron.
pub(crate) fn chevron(p: &egui::Painter, centre: egui::Pos2, ink: egui::Color32) {
    let (w, h) = (theme::DASH_CHEVRON.x * theme::HALF, theme::DASH_CHEVRON.y * theme::HALF);
    let s = egui::Stroke::new(theme::DASH_HANDLE_STROKE, ink);
    p.line_segment([centre + egui::vec2(-w, -h), centre + egui::vec2(0.0, h)], s);
    p.line_segment([centre + egui::vec2(0.0, h), centre + egui::vec2(w, -h)], s);
}

/// A closed select: the box, the words, the chevron. Its list is the menu the caller opens.
pub(crate) fn select_box(ui: &mut egui::Ui, id: &str, rect: egui::Rect, text: &str, m: &Mc) -> egui::Response {
    let c = &m.c;
    let resp = ui.interact(rect, egui::Id::unique(id), egui::Sense::click());
    ui.painter().rect(rect, theme::DASH_SELECT_RADIUS, c.surface, theme::line(c.border), egui::StrokeKind::Middle);
    let g = galley(ui, text, theme::DASH_SELECT_TEXT, egui::FontFamily::Proportional, c.text, Some(rect.width() - 2.0 * theme::DASH_SELECT_PAD.x - theme::DASH_CHEVRON_W));
    ui.painter().galley(egui::pos2(rect.left() + 1.0 + theme::DASH_SELECT_PAD.x, rect.center().y - g.size().y * theme::HALF), g, c.text);
    chevron(ui.painter(), egui::pos2(rect.right() - 1.0 - theme::DASH_SELECT_PAD.x - theme::DASH_CHEVRON_W * theme::HALF + theme::DASH_CHEVRON.x * theme::HALF, rect.center().y), c.text);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
