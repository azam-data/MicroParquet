//! The design gallery: one window for ready-made designs, whole dashboard pages, the plain charts and the chart recipes, as the approved
//! sample has it (`design-gallery-sample`). This file holds the window, its tabs and buttons, and what they do; each tab's list and
//! picture are in `gallery_designs`, `gallery_pages`, `chart_gallery` and `chart_recipes`.

use super::design_work::DesignWork;
use super::gallery_parts::{full_button, heading, text};
use super::model::{button, button_size, colours, Look, Mc};
use crate::app::{ActiveToolModal, MicroParquetApp};
use crate::ui::theme;
use crate::ui::ModalOutcome;
use eframe::egui;
use micro_parquet::designs::draw::{colour, DesignDrawing, Palette};
use micro_parquet::designs::gallery::{self, Mine};
use micro_parquet::designs::{self, DesignUse};
use std::path::PathBuf;
use std::sync::Arc;

pub mod words {
    pub const TITLE: &str = "Design gallery";
    pub const DESIGNS: &str = "Designs";
    pub const PAGES: &str = "Whole pages";
    pub const CHARTS: &str = "All charts";
    pub const RECIPES: &str = "Recipes";
    pub const SEARCH: &str = "Search";
    pub const CANCEL: &str = "Cancel";
    pub const TO_DASHBOARD: &str = "Add to Dashboard";
    pub const TO_VISUALS: &str = "Add to Visuals";
    /// The one button when a chart's design is being changed.
    pub const CHANGE: &str = "Use this design";
    pub const ADD_PAGE: &str = "Add as a dashboard page";
    pub const USE_CHART: &str = "Use this chart";
    pub const USE_RECIPE: &str = "Use this recipe";
    pub const CLOSE_FULL: &str = "Close (Esc)";
    pub const NOTE_SAMPLE: &str = "The small pictures show made-up numbers. The large one shows your table.";
    pub const NOTE_CHART: &str = "A plain chart. You choose its columns.";
    pub const NOTE_RECIPE: &str = "Opens under More charts, where you pick the columns.";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GalleryTab {
    #[default]
    Designs,
    Pages,
    Charts,
    Recipes,
}

/// The chart whose design is being changed: "Change design…".
#[derive(Clone, Debug, PartialEq)]
pub enum Replaces {
    /// A design of the Visuals page, by its id.
    Visual(String),
    /// A card of the dashboard's open page, by its id.
    Card(String),
}

/// What covers the whole screen.
#[derive(Clone, Debug)]
pub enum Full {
    Design(Arc<DesignDrawing>),
    /// The page picked in the gallery.
    Page,
}

#[derive(Debug, Default)]
pub struct GalleryUi {
    pub tab: GalleryTab,
    pub search: String,
    /// The chip: a topic, "All" or "Mine".
    pub topic: String,
    /// "Your table": one table, or all in the project.
    pub table: Option<u64>,
    pub only_fits: bool,
    /// The design on show, with the columns picked by hand and the look.
    pub base: DesignUse,
    /// The table it stands on, once columns were picked by hand.
    pub on: Option<u64>,
    /// The user's own design on show.
    pub mine_on: Option<PathBuf>,
    pub page: String,
    /// The plain chart on show, by its place in the list.
    pub chart: usize,
    /// Opened with "+ New Visual": a plain chart becomes a new visual.
    pub new_visual: bool,
    /// How many times the window was opened: its lists start at their top each time.
    pub opened: u32,
    pub replaces: Option<Replaces>,
    pub full: Option<Full>,
    pub mine: Option<Vec<Mine>>,
    /// The folder of the user's designs, when a test has its own.
    pub folder: Option<PathBuf>,
    pub message: Option<String>,
    pub work: DesignWork,
    /// Where the last frame drew the cards, pickers and buttons, for the tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub rects: Vec<(String, egui::Rect)>,
}

impl GalleryUi {
    pub fn dir(&self) -> PathBuf {
        self.folder.clone().unwrap_or_else(gallery::folder)
    }

    pub fn mine(&mut self) -> &[Mine] {
        if self.mine.is_none() {
            self.mine = Some(gallery::mine(&self.dir()));
        }
        self.mine.as_deref().unwrap_or_default()
    }
}

/// What the window's buttons ask for, done after it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Do {
    Close,
    ToVisuals,
    ToDashboard,
    AddPage,
    UseChart,
    UseRecipe,
}

/// The window's parts, for the tab that fills them.
pub(super) struct Room<'a> {
    pub m: &'a Mc,
    pub rects: Vec<(String, egui::Rect)>,
    pub acts: Vec<Do>,
}

/// The bar over a list: the search box, then `more`, in lines as wide as the list.
pub(super) fn bar(ui: &mut egui::Ui, search: &mut String, room: &mut Room, more: impl FnOnce(&mut egui::Ui, &mut Room)) {
    ui.add_space(theme::DG_BAR_TOP);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::splat(theme::DG_BAR_GAP);
        let h = theme::DG_FIELD_TEXT * theme::DG_LINE + 2.0 * theme::DG_SEARCH_PAD.y + 2.0;
        let (r, _) = ui.allocate_exact_size(egui::vec2(theme::DG_SEARCH_W, h), egui::Sense::hover());
        super::measures::text_box(ui, r, egui::Id::unique("dg_search"), search, theme::DG_FIELD_TEXT, theme::DG_SEARCH_PAD, egui::FontFamily::Proportional, words::SEARCH, true, room.m);
        room.rects.push((words::SEARCH.into(), r));
        more(ui, room);
    });
    ui.add_space(theme::DG_BAR_BOTTOM);
}

/// A small button in the bar or beside a note.
pub(super) fn small(ui: &mut egui::Ui, label: &str, room: &mut Room) -> bool {
    let (r, _) = ui.allocate_exact_size(button_size(ui, label, true), egui::Sense::hover());
    room.rects.push((label.to_string(), r));
    button(ui, r, label, Look::Plain, true, None, room.m).clicked()
}

pub(super) fn found(search: &str, words: &[&str]) -> bool {
    let want = search.trim().to_lowercase();
    want.is_empty() || words.join(" ").to_lowercase().contains(&want)
}

impl MicroParquetApp {
    /// Opens the gallery at `tab`.
    pub(crate) fn open_gallery(&mut self, tab: GalleryTab) {
        self.chart_gallery = Default::default();
        self.shell6.visuals_page.gallery_for = None;
        let g = &mut self.shell6.gallery;
        g.tab = tab;
        g.search.clear();
        g.message = None;
        g.replaces = None;
        g.new_visual = false;
        g.opened = g.opened.wrapping_add(1);
        g.full = None;
        g.on = None;
        g.mine_on = None;
        g.mine = None;
        g.table = None;
        if g.topic.is_empty() {
            g.topic = super::gallery_designs::words::ALL.to_string();
        }
        if designs::find(&g.base.id).is_none() {
            g.base.id = designs::all().first().map(|d| d.id.clone()).unwrap_or_default();
        }
        g.base = DesignUse { id: g.base.id.clone(), look: g.base.look, ..Default::default() };
        if !designs::pages().iter().any(|p| p.id == g.page) {
            g.page = designs::pages().first().map(|p| p.id.clone()).unwrap_or_default();
        }
        self.active_tool = ActiveToolModal::ChartGallery;
    }

    /// "Change design…": the gallery with this design, its table and its columns.
    pub(crate) fn open_gallery_for(&mut self, u: &DesignUse, table: Option<u64>, replaces: Replaces) {
        self.open_gallery(GalleryTab::Designs);
        let g = &mut self.shell6.gallery;
        g.base = u.clone();
        g.on = table;
        g.table = table;
        g.replaces = Some(replaces);
    }

    pub(crate) fn render_gallery_modal(&mut self, ctx: &egui::Context) -> ModalOutcome {
        let m = colours(self.dark_mode);
        let screen = ctx.content_rect();
        let size = egui::vec2((screen.width() * theme::DG_VW).min(theme::DG_MAX.x), (screen.height() * theme::DG_VH).min(theme::DG_MAX.y));
        let mut g = std::mem::take(&mut self.shell6.gallery);
        g.work.take_answers();
        let mut room = Room { m: &m, rects: Vec::new(), acts: Vec::new() };
        let mut open = true;
        theme::dialog_scrim(ctx, words::TITLE, self.dark_mode);
        theme::modal(words::TITLE).open(&mut open).header_height(theme::DG_HEAD_H).show_prototype(ctx, size, (m.c.text, m.c.border, m.c.hover), |ui, inner| {
            let top = ui.cursor().min;
            self.gallery_tabs(ui, egui::Rect::from_min_size(top - egui::vec2(0.0, theme::DG_HEAD_H), egui::vec2(inner.x, theme::DG_HEAD_H)), &mut g, &mut room);
            let foot_h = button_size(ui, words::CANCEL, false).y + 2.0 * theme::DG_FOOT_PAD.y + 1.0;
            let body = egui::Rect::from_min_size(top, egui::vec2(inner.x, inner.y - foot_h));
            let left_w = (inner.x * theme::DG_LEFT).max(theme::DG_LEFT_MIN).min(inner.x * 0.6);
            let left = egui::Rect::from_min_size(body.min, egui::vec2(left_w, body.height()));
            let right = egui::Rect::from_min_max(left.right_top(), body.max);
            ui.painter().rect_filled(right, 0.0, m.canvas);
            ui.painter().vline(right.left() - 0.5, body.y_range(), theme::line(m.c.border));
            let part = |ui: &mut egui::Ui, r: egui::Rect, name: &str| {
                let mut u = ui.new_child(egui::UiBuilder::new().id_salt((name, g.tab as u8)).max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
                u.set_clip_rect(r.intersect(ui.clip_rect()));
                u.spacing_mut().item_spacing = egui::Vec2::ZERO;
                u
            };
            let mut l = part(ui, egui::Rect::from_min_max(left.min + egui::vec2(theme::DG_SIDE, 0.0), left.max - egui::vec2(theme::DG_SIDE, 0.0)), "dg_left");
            let mut r = part(ui, right, "dg_right");
            match g.tab {
                GalleryTab::Designs => self.gallery_designs(&mut l, &mut r, &mut g, &mut room),
                GalleryTab::Pages => self.gallery_pages(&mut l, &mut r, &mut g, &mut room),
                GalleryTab::Charts => self.gallery_charts(&mut l, &mut r, &mut g, &mut room),
                GalleryTab::Recipes => self.gallery_recipes(&mut l, &mut r, &mut g, &mut room),
            }
            let foot = egui::Rect::from_min_max(egui::pos2(body.left(), body.bottom()), egui::pos2(body.right(), body.bottom() + foot_h));
            self.gallery_foot(ui, foot, &mut g, &mut room);
            ui.allocate_rect(egui::Rect::from_min_size(top, inner), egui::Sense::hover());
        });
        let Room { mut rects, acts, .. } = room;
        if let Some(r) = ctx.read_response(egui::Id::unique(("proto_close", words::TITLE))) {
            rects.push(("Close".into(), r.rect));
        }
        self.chart_gallery.rects.window = theme::dialog_report(ctx, words::TITLE).map(|r| r.window);
        self.chart_gallery.rects.close = rects.iter().find(|(n, _)| n == "Close").map(|(_, r)| *r);
        g.rects = rects;
        self.shell6.gallery = g;
        let mut close = !open;
        for a in acts {
            close |= self.gallery_do(ctx, a);
        }
        // an action can open another window, which then stays
        ModalOutcome { close: close && self.active_tool == ActiveToolModal::ChartGallery, step: None }
    }

    fn gallery_tabs(&mut self, ui: &mut egui::Ui, head: egui::Rect, g: &mut GalleryUi, room: &mut Room) {
        let c = &room.m.c;
        let title = text(ui, words::TITLE, theme::PROTO_TITLE_SIZE, theme::family_semibold(), c.text, f32::INFINITY, 1.0);
        let mut x = head.left() + theme::PROTO_HEADER_PAD_X + title.size().x + theme::DG_HEAD_GAP;
        let mine = g.mine().len();
        let recipes = self.shell6.chart_recipes.count();
        let count = |n: usize| if n == 0 { String::new() } else { n.to_string() };
        let tabs = [
            (GalleryTab::Designs, words::DESIGNS, count(designs::all().len() + mine)),
            (GalleryTab::Pages, words::PAGES, count(designs::pages().len())),
            (GalleryTab::Charts, words::CHARTS, String::new()),
            (GalleryTab::Recipes, words::RECIPES, count(recipes)),
        ];
        for (tab, label, n) in tabs {
            let on = g.tab == tab;
            let family = if on { theme::family_semibold() } else { theme::family_medium() };
            let ink = if on { c.accent } else { c.text2 };
            let word = text(ui, label, theme::DG_TAB_TEXT, family, ink, f32::INFINITY, theme::DG_LINE);
            let num = text(ui, &n, theme::DG_TAB_TEXT, egui::FontFamily::Proportional, ink.gamma_multiply(theme::DG_COUNT_ALPHA), f32::INFINITY, theme::DG_LINE);
            let nw = if n.is_empty() { 0.0 } else { theme::DG_COUNT_GAP + num.size().x };
            let size = egui::vec2(word.size().x + nw + 2.0 * theme::DG_TAB_PAD.x, word.size().y + 2.0 * theme::DG_TAB_PAD.y);
            let r = egui::Rect::from_min_size(egui::pos2(x, head.center().y - size.y * 0.5), size);
            x = r.right() + theme::DG_TAB_GAP;
            let resp = ui.interact(r, ui.scope_id().with(("dg_tab", label)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if on || resp.hovered() {
                ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::DG_TAB_RADIUS), if on { c.accent_soft } else { c.hover });
            }
            let at = r.min + theme::DG_TAB_PAD;
            let after = at + egui::vec2(word.size().x + theme::DG_COUNT_GAP, 0.0);
            ui.painter().galley(at, word, ink);
            ui.painter().galley(after, num, ink);
            room.rects.push((label.to_string(), r));
            // a design that is being changed becomes another design, nothing else
            if resp.clicked() && !on && (g.replaces.is_none() || tab == GalleryTab::Designs) {
                g.tab = tab;
                g.search.clear();
                g.message = None;
            }
        }
    }

    fn gallery_foot(&mut self, ui: &mut egui::Ui, foot: egui::Rect, g: &mut GalleryUi, room: &mut Room) {
        let m = room.m;
        ui.painter().hline(foot.x_range(), foot.top() + 0.5, theme::line(m.c.border));
        let read_only = self.shell6.mode.is_read_only().then_some(super::visuals::words::READ_ONLY);
        let (note, items): (&str, Vec<(&str, Look, Do, Option<String>)>) = match g.tab {
            GalleryTab::Designs => {
                let off = read_only.map(str::to_string).or_else(|| self.design_off(ui.ctx(), g));
                let items = if g.replaces.is_some() {
                    vec![(words::CHANGE, Look::Primary, Do::ToVisuals, off)]
                } else {
                    vec![(words::TO_DASHBOARD, Look::Plain, Do::ToDashboard, off.clone()), (words::TO_VISUALS, Look::Primary, Do::ToVisuals, off)]
                };
                (words::NOTE_SAMPLE, items)
            }
            GalleryTab::Pages => (words::NOTE_SAMPLE, vec![(words::ADD_PAGE, Look::Primary, Do::AddPage, read_only.map(str::to_string).or_else(|| self.page_off(ui.ctx(), g)))]),
            GalleryTab::Charts => (words::NOTE_CHART, vec![(words::USE_CHART, Look::Primary, Do::UseChart, self.first_plain_table().is_none().then(|| super::visuals::words::NEED_TABLE.to_string()))]),
            GalleryTab::Recipes => (words::NOTE_RECIPE, vec![(words::USE_RECIPE, Look::Primary, Do::UseRecipe, self.shell6.chart_recipes.off().map(str::to_string))]),
        };
        let mut x = foot.right() - theme::DG_FOOT_PAD.x;
        let all = std::iter::once((words::CANCEL, Look::Plain, Do::Close, None)).chain(items).collect::<Vec<_>>();
        for (label, look, act, off) in all.into_iter().rev() {
            let size = button_size(ui, label, false);
            let r = egui::Rect::from_min_size(egui::pos2(x - size.x, foot.center().y - size.y * 0.5), size);
            x = r.left() - theme::DG_FOOT_GAP;
            room.rects.push((label.to_string(), r));
            if button(ui, r, label, look, false, off.as_deref(), m).clicked() {
                room.acts.push(act);
            }
        }
        let (said, ink) = match &g.message {
            Some(e) => (e.as_str(), m.bad),
            None => (note, m.c.muted),
        };
        let n = super::model::galley(ui, said, theme::DG_NOTE, egui::FontFamily::Proportional, ink, Some(x - foot.left() - theme::DG_FOOT_PAD.x));
        ui.painter().galley(egui::pos2(foot.left() + theme::DG_FOOT_PAD.x, foot.center().y - n.size().y * 0.5), n, ink);
    }

    /// Does what a button asks for; true when the window closes.
    fn gallery_do(&mut self, ctx: &egui::Context, act: Do) -> bool {
        let done = match act {
            Do::Close => Ok(()),
            Do::ToVisuals => self.gallery_design_to(ctx, false),
            Do::ToDashboard => self.gallery_design_to(ctx, true),
            Do::AddPage => self.gallery_add_page(ctx),
            Do::UseChart => {
                self.gallery_use_chart();
                Ok(())
            }
            Do::UseRecipe => return self.gallery_use_recipe(),
        };
        match done {
            Ok(()) => true,
            Err(e) => {
                self.shell6.gallery.message = Some(e);
                false
            }
        }
    }

    /// The design or page that covers the whole screen; Esc or the button closes it.
    pub(crate) fn render_full_design(&mut self, ctx: &egui::Context) {
        let Some(full) = self.shell6.gallery.full.clone() else { return };
        let m = colours(self.dark_mode);
        let screen = ctx.content_rect();
        let mut close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let mut g = std::mem::take(&mut self.shell6.gallery);
        let mut rects = Vec::new();
        egui::Area::new(egui::Id::unique("dg_full_screen")).order(egui::Order::Foreground).fixed_pos(screen.min).constrain(false).show(ctx, |ui| {
            let (all, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
            let (ground, ink) = match &full {
                Full::Design(d) => {
                    let p = Palette::of(d.look, m.dark);
                    ui.painter().rect_filled(all, 0.0, colour(p.bg));
                    let room = all - theme::DG_FULL_PAD;
                    let y = heading(ui, room, d, theme::DG_FULL_SAY, theme::DG_FULL_LINE, theme::DG_FULL_SUB, theme::DG_FULL_SUB_TOP, theme::DG_FULL_PAD.right);
                    let body = egui::Rect::from_min_max(egui::pos2(room.left(), y + theme::DG_FULL_SUB_BOTTOM), room.max);
                    super::gallery_parts::drawing(ui, egui::Id::unique("dg_full_drawing"), body, d, m.dark);
                    (colour(p.bg), colour(p.ink))
                }
                Full::Page => {
                    self.gallery_page_picture(ui, all, &mut g, true);
                    let p = Palette::of(g.base.look, m.dark);
                    (colour(p.bg), colour(p.ink))
                }
            };
            let label = text(ui, words::CLOSE_FULL, theme::DG_FIELD_TEXT, egui::FontFamily::Proportional, ink.gamma_multiply(theme::DG_COUNT_ALPHA), f32::INFINITY, theme::DG_LINE);
            let size = label.size() + 2.0 * theme::DG_FULL_CLOSE_PAD;
            let r = egui::Rect::from_min_size(egui::pos2(all.right() - theme::DG_FULL_CLOSE_AT.x - size.x, all.top() + theme::DG_FULL_CLOSE_AT.y), size);
            let resp = ui.interact(r, ui.scope_id().with("dg_full_close"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::DG_TAB_RADIUS), ground, theme::line(ink.gamma_multiply(theme::DG_COUNT_ALPHA)), egui::StrokeKind::Inside);
            ui.painter().galley(r.min + theme::DG_FULL_CLOSE_PAD, label, ink);
            rects.push((words::CLOSE_FULL.to_string(), r));
            close |= resp.clicked();
        });
        if close {
            g.full = None;
        }
        g.rects.retain(|(n, _)| n != words::CLOSE_FULL);
        g.rects.append(&mut rects);
        self.shell6.gallery = g;
    }
}

/// The "Full size" button on a picture that has no heading, in its own small box.
pub(super) fn boxed_full(ui: &mut egui::Ui, pic: egui::Rect, room: &mut Room) -> bool {
    let c = &room.m.c;
    let b = egui::Rect::from_min_size(egui::pos2(pic.right() - theme::DG_BIG_IN - theme::DG_BIG, pic.top() + theme::DG_BIG_IN), egui::Vec2::splat(theme::DG_BIG));
    ui.painter().rect(b, egui::epaint::CornerRadiusF32::same(theme::DG_BIG_RADIUS), c.surface, theme::line(c.border), egui::StrokeKind::Inside);
    full_button(ui, b, c.text, &mut room.rects)
}
