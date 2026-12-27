//! v6 S2: the Home page, drawn as the v6 prototype draws it (Pivotry-v6.html, `renderHomeWorkspace`): the head with New Project /
//! Open Project, the "Bring data in" pills (files, Stack, Batch, CSV → Parquet), Auto-Explore, recent projects as cards, a
//! quick-jump card with the open table's totals, and the sample projects. The page only lays out and returns what was clicked;
//! every number on it comes from the open table's engine results (`TabState`), never from the screen.

use super::words::home as w;
use super::{shell_colours, ShellColours};
use crate::ui::prelude::*;
use crate::ui::{emoji, theme};
use micro_parquet::design::active_palette;
use micro_parquet::samples::SampleDataset;
use micro_parquet::shell6::Panel6;
use std::sync::Arc;

/// What a click on Home asks the app to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HomeAction {
    NewProject,
    OpenProject,
    OpenFile,
    OpenExcel,
    OpenJson,
    OpenHtml,
    OpenPdf,
    ImportBlueprint,
    PasteClipboard,
    AppendFolder,
    Stack,
    Batch,
    DirectConvert,
    LoadSample { dataset: SampleDataset, auto_explore: bool },
    ExploreActive,
    GoPanel(Panel6),
    /// A recent project: open the project at this path.
    OpenRecent(String),
    ToggleSamples,
    WhatsNew,
}

/// The badge on a recent-project card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecentBadge {
    /// The project that is open now.
    Open,
    Saved,
    /// The file is no longer where it was.
    Missing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RecentCard {
    pub name: String,
    pub path: String,
    /// "1.2 MB · Treasury" (the file's size and its folder).
    pub meta: String,
    /// "Active now", "2 days ago".
    pub updated: String,
    pub badge: RecentBadge,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReconState {
    Matches,
    Moved,
    Filtered,
}

/// The quick-jump card's numbers, read from the active table.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeStats {
    pub tables: usize,
    pub rows: usize,
    /// (column, the total in the table's unit)
    pub control: Option<(String, String)>,
    pub recon: Option<(ReconState, String)>,
}

/// Everything Home shows, built by the app each frame.
#[derive(Clone, Debug, Default)]
pub struct HomeView {
    pub active_table: Option<String>,
    pub recent: Vec<RecentCard>,
    pub stats: Option<HomeStats>,
    pub connector_status: Option<String>,
}

/// The prototype's colour roles for Home, from the one palette.
struct Hc {
    c: ShellColours,
    accent_hover: egui::Color32,
    on_brand: egui::Color32,
    /// --accent-subtle (5%, 7% in dark).
    subtle: egui::Color32,
}

fn colours(dark: bool) -> Hc {
    let p = active_palette(dark);
    let c = shell_colours(dark);
    let a = c.accent;
    Hc {
        accent_hover: theme::rgb(p.brand.hover),
        on_brand: theme::rgb(p.text.on_brand),
        subtle: egui::Color32::from_rgba_unmultiplied(a.r(), a.g(), a.b(), if dark { 18 } else { 13 }),
        c,
    }
}

fn galley(ui: &egui::Ui, s: &str, size: f32, family: egui::FontFamily, colour: egui::Color32, wrap: f32, one_line: bool) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), egui::FontId::new(size, family), colour, wrap.max(1.0));
    // the prototype's line box (line-height 1.5): rows are this tall, the text centred in them
    for sec in &mut job.sections {
        sec.format.line_height = Some(line_h(size));
    }
    if one_line {
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('\u{2026}');
    }
    ui.fonts_mut(|f| f.layout_job(job))
}

fn plain(ui: &egui::Ui, s: &str, size: f32, family: egui::FontFamily, colour: egui::Color32) -> Arc<egui::Galley> {
    galley(ui, s, size, family, colour, f32::INFINITY, false)
}

/// Text with letter spacing in em (tracking-wider = 0.05, tracking-tight = -0.025).
fn tracked(ui: &egui::Ui, s: &str, size: f32, family: egui::FontFamily, colour: egui::Color32, em: f32, wrap: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    job.append(s, 0.0, egui::TextFormat { font_id: egui::FontId::new(size, family), color: colour, extra_letter_spacing: size * em, line_height: Some(line_h(size)), ..Default::default() });
    job.wrap.max_width = wrap.max(1.0);
    ui.fonts_mut(|f| f.layout_job(job))
}

/// "11px, semibold, uppercase, tracking-wider": a section label.
fn label_galley(ui: &egui::Ui, s: &str, colour: egui::Color32) -> Arc<egui::Galley> {
    tracked(ui, &s.to_uppercase(), theme::TEXT_HOME_LABEL, theme::family_semibold(), colour, theme::HOME_TRACKING_EM, f32::INFINITY)
}

fn line_h(size: f32) -> f32 {
    size * theme::SHELL_LINE
}

/// A pill's icon: an icon-font glyph or one of the prototype's emojis.
#[derive(Clone, Copy)]
enum Ic {
    P(&'static str),
    E(char),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Plain,
    Primary,
    /// The "Bring data in" choice pointed at or just picked (the owner's choice: the prototype always colours PDF publication).
    Accent,
}

/// One prototype `pv-btn`: 11.5 px medium, a 1 px border, 6 px corners (pills: fully round), an optional icon before the label.
struct Btn<'a> {
    label: &'a str,
    icon: Option<&'a str>,
    /// v6 G5: a full-colour emoji in place of the icon-font glyph (the prototype's own emoji).
    emoji: Option<char>,
    look: Look,
    pad: egui::Vec2,
    pill: bool,
    /// The text, icon and emoji size.
    text: f32,
    /// Why the button can't be used now; it is greyed out and says so on hover.
    off: Option<&'a str>,
}

impl<'a> Btn<'a> {
    fn new(label: &'a str, look: Look, pad: egui::Vec2) -> Self {
        Self { label, icon: None, emoji: None, look, pad, pill: false, text: theme::TEXT_HOME_BTN, off: None }
    }
    fn icon(mut self, g: &'a str) -> Self {
        self.icon = Some(g);
        self
    }
    fn emoji(mut self, ch: char) -> Self {
        self.emoji = Some(ch);
        self
    }
    fn pill(mut self) -> Self {
        self.pill = true;
        self
    }
    /// The "Bring data in" buttons are larger than the prototype's pills (the owner's choice).
    fn large(mut self) -> Self {
        self.text = theme::TEXT_HOME_BRING;
        self
    }
    fn off(mut self, why: Option<&'a str>) -> Self {
        self.off = why;
        self
    }
    fn family(&self) -> egui::FontFamily {
        if self.pill || self.look == Look::Plain { theme::family_medium() } else { theme::family_semibold() }
    }
    fn size_of(&self, ui: &egui::Ui) -> egui::Vec2 {
        let s = self.text;
        let mut w = plain(ui, self.label, s, self.family(), egui::Color32::WHITE).size().x;
        if let Some(g) = self.icon {
            w += plain(ui, g, s, egui::FontFamily::Proportional, egui::Color32::WHITE).size().x + theme::HOME_BTN_ICON_GAP;
        } else if self.emoji.is_some() {
            w += emoji::width(s) + theme::HOME_BTN_ICON_GAP;
        }
        egui::vec2((w + 2.0 * self.pad.x + 2.0).ceil(), line_h(s) + 2.0 * self.pad.y + 2.0)
    }
    /// Draws the button in `rect` (its own size, from `size_of`) and returns the click.
    fn show_at(self, ui: &mut egui::Ui, rect: egui::Rect, h: &Hc) -> egui::Response {
        let enabled = self.off.is_none();
        let resp = ui.interact(rect, ui.scope_id().with(("home_btn", self.label)), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
        let hot = enabled && resp.hovered();
        let c = &h.c;
        let (fill, stroke, ink) = match (self.look, enabled) {
            (_, false) => (c.surface, c.border, c.muted),
            (Look::Plain, _) if hot && self.pill => (h.subtle, c.accent, c.accent),
            (Look::Plain, _) => (if hot { c.hover } else { c.surface }, if hot { c.border_strong } else { c.border }, c.text),
            (Look::Primary, _) => (if hot { h.accent_hover } else { c.accent }, if hot { h.accent_hover } else { c.accent }, h.on_brand),
            (Look::Accent, _) => (if hot { c.accent_soft } else { h.subtle }, c.accent, c.accent),
        };
        let r = if self.pill { rect.height() / 2.0 } else { theme::HOME_BTN_RADIUS };
        ui.painter().rect(rect, egui::epaint::CornerRadiusF32::same(r), fill, egui::Stroke::new(1.0_f32, stroke), egui::StrokeKind::Middle);
        let s = self.text;
        let label = plain(ui, self.label, s, self.family(), ink);
        let icon = self.icon.map(|g| plain(ui, g, s, egui::FontFamily::Proportional, ink));
        let ew = if self.emoji.is_some() { emoji::width(s) } else { 0.0 };
        let total = label.size().x + icon.as_ref().map_or(0.0, |i| i.size().x + theme::HOME_BTN_ICON_GAP) + if ew > 0.0 { ew + theme::HOME_BTN_ICON_GAP } else { 0.0 };
        let mut x = rect.center().x - total / 2.0;
        if let Some(ch) = self.emoji {
            emoji::paint(ui, ch, egui::Rect::from_min_size(egui::pos2(x, rect.center().y - ew / 2.0), egui::vec2(ew, ew)));
            x += ew + theme::HOME_BTN_ICON_GAP;
        }
        if let Some(i) = icon {
            let wi = i.size().x;
            ui.painter().galley(egui::pos2(x, rect.center().y - i.size().y / 2.0), i, ink);
            x += wi + theme::HOME_BTN_ICON_GAP;
        }
        ui.painter().galley(egui::pos2(x, rect.center().y - label.size().y / 2.0), label, ink);
        match self.off {
            Some(why) => resp.on_hover_text(why),
            None => resp.on_hover_cursor(egui::CursorIcon::PointingHand),
        }
    }
}

/// The greeting for the hour (the prototype says "Good morning" at any hour).
pub fn greeting(hour: u32) -> &'static str {
    match hour {
        0..=11 => w::GOOD_MORNING,
        12..=16 => w::GOOD_AFTERNOON,
        _ => w::GOOD_EVENING,
    }
}

/// "2 days ago", from the seconds since the file changed.
pub fn age_words(secs: u64) -> String {
    let (n, unit) = match secs {
        0..=59 => return w::JUST_NOW.to_string(),
        60..=3599 => (secs / 60, "minute"),
        3600..=86_399 => (secs / 3600, "hour"),
        86_400..=604_799 => (secs / 86_400, "day"),
        604_800..=2_591_999 => (secs / 604_800, "week"),
        _ => (secs / 2_592_000, "month"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

/// "1.2 MB", "340 KB".
pub fn size_words(bytes: u64) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB", bytes as f64 / 1e6)
    } else {
        format!("{} KB", (bytes / 1000).max(1))
    }
}

/// The cards for the recent projects (the newest four), from what the files say now: size, folder and when they changed.
pub fn recent_cards(paths: &[String], open: Option<&std::path::Path>) -> Vec<RecentCard> {
    paths
        .iter()
        .take(4)
        .map(|p| {
            let path = std::path::Path::new(p);
            let name = micro_parquet::project::project_name(path);
            let is_open = open.is_some_and(|o| o == path);
            match std::fs::metadata(path) {
                Ok(m) => {
                    let folder = path.parent().and_then(|d| d.file_name()).and_then(|n| n.to_str()).unwrap_or("");
                    let age = m.modified().ok().and_then(|t| t.elapsed().ok()).map(|e| age_words(e.as_secs())).unwrap_or_default();
                    RecentCard {
                        name,
                        path: p.clone(),
                        meta: if folder.is_empty() { size_words(m.len()) } else { format!("{} \u{b7} {folder}", size_words(m.len())) },
                        updated: if is_open { w::ACTIVE_NOW.to_string() } else { age },
                        badge: if is_open { RecentBadge::Open } else { RecentBadge::Saved },
                    }
                }
                Err(_) => RecentCard { name, path: p.clone(), meta: w::MISSING_META.to_string(), updated: String::new(), badge: RecentBadge::Missing },
            }
        })
        .collect()
}

/// A card's shadow (--shadow-sm) and body.
fn card(ui: &egui::Ui, rect: egui::Rect, fill: egui::Color32, stroke: egui::Color32, radius: f32, shadow: egui::Color32) {
    if shadow.a() > 0 {
        ui.painter().rect_filled(rect.translate(egui::vec2(0.0, 1.0)), egui::epaint::CornerRadiusF32::same(radius), shadow);
    }
    ui.painter().rect(rect, egui::epaint::CornerRadiusF32::same(radius), fill, egui::Stroke::new(1.0_f32, stroke), egui::StrokeKind::Middle);
}

/// A Tailwind grid's column count from the window's width (the prototype's `grid-cols-1 sm:grid-cols-2 lg:grid-cols-4`).
fn recent_columns(window_w: f32) -> usize {
    if window_w >= theme::HOME_BP_LG {
        4
    } else if window_w >= theme::HOME_BP_SM {
        2
    } else {
        1
    }
}

fn sample_columns(window_w: f32) -> usize {
    if window_w >= theme::HOME_BP_MD { 3 } else { 1 }
}

/// Draws Home. Returns what was clicked. `state.home_rects` gets each block's rectangle (for the layout tests).
///
/// Every position is the prototype's, measured in its page (html font-size 12.5 px, line height 1.5): blocks are placed top to
/// bottom at a running `y`, so the sizes are the same on any window.
pub fn render_home(ui: &mut egui::Ui, state: &mut crate::ui::shell6::Shell6Ui, view: &HomeView, hour: u32) -> Option<HomeAction> {
    // the page owns its padding: it fills the whole central panel, under the panel's own margin
    let m = theme::MARGIN_CENTRAL;
    let full = egui::Rect::from_min_max(ui.max_rect().min - egui::vec2(m.left, m.top), ui.max_rect().max + egui::vec2(m.right, m.bottom));
    let mut page = ui.new_child(egui::UiBuilder::new().max_rect(full).layout(egui::Layout::top_down(egui::Align::Min)));
    page.set_clip_rect(full.intersect(ui.clip_rect().expand2(egui::vec2(m.left, m.top))));
    render_home_page(&mut page, state, view, hour)
}

fn render_home_page(ui: &mut egui::Ui, state: &mut crate::ui::shell6::Shell6Ui, view: &HomeView, hour: u32) -> Option<HomeAction> {
    let dark = ui.visuals().dark_mode;
    let pal = active_palette(dark);
    let h = colours(dark);
    let c = &h.c;
    let avail = ui.available_rect_before_wrap();
    ui.painter().rect_filled(avail, 0.0, theme::rgb(pal.surfaces.canvas));
    let window_w = ui.ctx().content_rect().width();

    let mut action: Option<HomeAction> = None;
    let mut rects: Vec<(String, egui::Rect)> = Vec::new();
    let has_tables = view.active_table.is_some();
    let samples_open = state.home_samples_open;
    let hair = |col: egui::Color32| egui::Stroke::new(1.0_f32, col);

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let full = ui.available_width();
        let box_w = full.min(theme::HOME_MAX_W);
        let left = ui.cursor().min.x + (full - box_w) / 2.0 + theme::HOME_PAD_X;
        let w_page = (box_w - 2.0 * theme::HOME_PAD_X).max(200.0);
        let right = left + w_page;
        // the block sits in the middle of the screen: its height in the last frame says how much room is above it
        let height_id = egui::Id::unique("home_block_h");
        let block_h = ui.data(|d| d.get_temp::<f32>(height_id)).unwrap_or(f32::INFINITY);
        let top = ui.cursor().min.y;
        let above = ((avail.height() - block_h) * theme::HALF).max(0.0).floor();
        let mut y = top + above + theme::HOME_PAD_Y;
        let gap = theme::HOME_GAP_BTN;

        // ---- the head: eyebrow, title, sub line; New Project and Open Project at the right, level with the sub line's foot
        let new_p = Btn::new(w::NEW_PROJECT, Look::Primary, theme::HOME_BTN_PAD_HEAD_PRIMARY).icon(theme::ph::PLUS);
        let open_p = Btn::new(w::OPEN_PROJECT, Look::Plain, theme::HOME_BTN_PAD_HEAD);
        let (new_sz, open_sz) = (new_p.size_of(ui), open_p.size_of(ui));
        let blue_p = Btn::new(w::IMPORT_BLUEPRINT, Look::Plain, theme::HOME_BTN_PAD_HEAD);
        let blue_sz = blue_p.size_of(ui);
        let btn_w = new_sz.x + open_sz.x + blue_sz.x + 2.0 * gap;
        let title_text = format!("{} \u{2014} {}", greeting(hour), w::TITLE_TAIL);
        let title_fam = theme::family_semibold();
        let natural = |ui: &egui::Ui| {
            let t = tracked(ui, &title_text, theme::TEXT_HOME_TITLE, title_fam.clone(), c.text, theme::HOME_TITLE_TRACKING_EM, f32::INFINITY).size().x;
            let s = plain(ui, w::SUB, theme::TEXT_HOME_SUB, egui::FontFamily::Proportional, c.text2).size().x;
            t.max(s)
        };
        let side_by_side = natural(ui) + theme::HOME_HEAD_GAP_X + btn_w <= w_page;
        let text_w = if side_by_side { w_page - btn_w - theme::HOME_HEAD_GAP_X } else { w_page };
        let eyebrow = label_galley(ui, w::EYEBROW, c.accent);
        let title = tracked(ui, &title_text, theme::TEXT_HOME_TITLE, title_fam.clone(), c.text, theme::HOME_TITLE_TRACKING_EM, text_w);
        let sub = galley(ui, w::SUB, theme::TEXT_HOME_SUB, egui::FontFamily::Proportional, c.text2, text_w, false);
        let head_top = y;
        let eh = eyebrow.size().y;
        ui.painter().galley(egui::pos2(left, y), eyebrow, c.accent);
        y += eh + theme::HOME_HEAD_GAP;
        let th = title.size().y;
        ui.painter().galley(egui::pos2(left, y), title, c.text);
        y += th + theme::HOME_HEAD_GAP;
        let sh = sub.size().y;
        ui.painter().galley(egui::pos2(left, y), sub, c.text2);
        y += sh;
        let btn_h = new_sz.y.max(open_sz.y);
        let (bx, by) = if side_by_side { (right - btn_w, y - btn_h) } else { (left, y + theme::HOME_HEAD_GAP_X) };
        if new_p.show_at(ui, egui::Rect::from_min_size(egui::pos2(bx, by), new_sz), &h).on_hover_text(w::NEW_PROJECT_TIP).clicked() {
            action = Some(HomeAction::NewProject);
        }
        if open_p.show_at(ui, egui::Rect::from_min_size(egui::pos2(bx + new_sz.x + gap, by), open_sz), &h).on_hover_text(w::OPEN_PROJECT_TIP).clicked() {
            action = Some(HomeAction::OpenProject);
        }
        let blue_at = egui::pos2(bx + new_sz.x + open_sz.x + 2.0 * gap, by);
        let blue = egui::Rect::from_min_size(blue_at, blue_sz);
        if blue_p.show_at(ui, blue, &h).on_hover_text(w::IMPORT_BLUEPRINT_TIP).clicked() {
            action = Some(HomeAction::ImportBlueprint);
        }
        if !side_by_side {
            y = by + btn_h;
        }
        y += theme::HOME_HEAD_PB;
        ui.painter().hline(left..=right, y + 0.5, hair(c.border));
        y += 1.0;
        rects.push(("Head".into(), egui::Rect::from_min_max(egui::pos2(left, head_top), egui::pos2(right, y))));

        // ---- bring data in: the label, the pills (wrapping), then Auto-Explore with its line and the What's new link
        y += theme::HOME_BRING_TOP;
        let bring_top = y;
        let lg = label_galley(ui, w::BRING, c.muted);
        let lh = lg.size().y;
        ui.painter().galley(egui::pos2(left, y), lg, c.muted);
        y += lh + theme::HOME_LABEL_GAP;
        let pad = theme::HOME_BTN_PAD_PILL;
        let pills: [(Ic, &str, HomeAction, &str); 10] = [
            (Ic::E(emoji::PAGE), w::PILL_CSV, HomeAction::OpenFile, w::PILL_CSV_TIP),
            (Ic::E(emoji::BAR_CHART), w::PILL_EXCEL, HomeAction::OpenExcel, w::PILL_EXCEL_TIP),
            (Ic::P(theme::ph::BRACKETS_CURLY), w::PILL_JSON, HomeAction::OpenJson, w::PILL_JSON_TIP),
            (Ic::E(emoji::GLOBE), w::PILL_HTML, HomeAction::OpenHtml, w::PILL_HTML_TIP),
            (Ic::E(emoji::TABS), w::PILL_PDF, HomeAction::OpenPdf, w::PILL_PDF_TIP),
            (Ic::E(emoji::CLIPBOARD), w::PILL_PASTE, HomeAction::PasteClipboard, w::PILL_PASTE_TIP),
            (Ic::E(emoji::DIVIDERS), w::PILL_APPEND, HomeAction::AppendFolder, w::PILL_APPEND_TIP),
            (Ic::P(theme::ph::STACK), w::PILL_STACK, HomeAction::Stack, w::PILL_STACK_TIP),
            (Ic::P(theme::ph::ARROWS_LEFT_RIGHT), w::PILL_BATCH, HomeAction::Batch, w::PILL_BATCH_TIP),
            (Ic::E(emoji::BOLT), w::PILL_DIRECT, HomeAction::DirectConvert, w::PILL_DIRECT_TIP),
        ];
        // the choice just picked keeps the colour until something else is clicked or Home is left
        let pick_id = egui::Id::unique("home_bring_pick");
        let frame = ui.ctx().cumulative_frame_nr();
        let picked: Option<String> = ui.ctx().data(|d| d.get_temp::<(String, u64)>(pick_id)).filter(|(_, at)| frame.saturating_sub(*at) <= 1).map(|(l, _)| l);
        let picked = picked.filter(|_| !ui.input(|i| i.pointer.any_pressed()));
        let mut keep = picked.clone();
        let mut x = left;
        let mut row_h = 0.0_f32;
        for (icon, label, act, tip) in pills {
            let look = if picked.as_deref() == Some(label) { Look::Accent } else { Look::Plain };
            let b = Btn::new(label, look, pad).pill().large();
            let b = match icon {
                Ic::P(g) => b.icon(g),
                Ic::E(ch) => b.emoji(ch),
            };
            let sz = b.size_of(ui);
            if x > left && x + sz.x > right + 0.5 {
                x = left;
                y += row_h + gap;
            }
            row_h = sz.y;
            if b.show_at(ui, egui::Rect::from_min_size(egui::pos2(x, y), sz), &h).on_hover_text(tip).clicked() {
                action = Some(act);
                keep = Some(label.to_string());
            }
            x += sz.x + gap;
        }
        ui.ctx().data_mut(|d| match keep {
            Some(l) => {
                d.insert_temp(pick_id, (l, frame));
            }
            None => {
                d.remove::<(String, u64)>(pick_id);
            }
        });
        y += row_h + theme::HOME_ROW_GAP;
        let explore = Btn::new(w::AUTO_EXPLORE, Look::Primary, pad).icon(theme::ph::SPARKLE).large().off((!has_tables).then_some(w::AUTO_EXPLORE_OFF));
        let ex = explore.size_of(ui);
        let link = plain(ui, w::WHATS_NEW_LINK, theme::TEXT_HOME_BTN, theme::family_medium(), c.accent);
        let hint_nat = plain(ui, w::AUTO_EXPLORE_HINT, theme::TEXT_HOME_BTN, egui::FontFamily::Proportional, c.text2);
        let one_row = ex.x + gap + hint_nat.size().x + gap + link.size().x <= w_page;
        let hint = galley(ui, w::AUTO_EXPLORE_HINT, theme::TEXT_HOME_BTN, egui::FontFamily::Proportional, c.text2, (w_page - ex.x - gap).max(60.0), false);
        let row_h = ex.y.max(hint.size().y);
        if explore.show_at(ui, egui::Rect::from_min_size(egui::pos2(left, y + (row_h - ex.y) / 2.0), ex), &h).clicked() {
            action = Some(HomeAction::ExploreActive);
        }
        let hy = y + (row_h - hint.size().y) / 2.0;
        ui.painter().galley(egui::pos2(left + ex.x + gap, hy), hint, c.text2);
        let link_y = if one_row { y + (row_h - link.size().y) / 2.0 } else { y + row_h + gap };
        let link_rect = egui::Rect::from_min_size(egui::pos2(right - link.size().x, link_y), link.size());
        let resp = ui.interact(link_rect, ui.scope_id().with("home_whats_new"), egui::Sense::click());
        ui.painter().galley(link_rect.min, link.clone(), c.accent);
        if resp.hovered() {
            ui.painter().hline(link_rect.x_range(), link_rect.bottom() - 2.0, hair(c.accent));
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            action = Some(HomeAction::WhatsNew);
        }
        y += if one_row { row_h } else { row_h + gap + link.size().y };
        rects.push(("Bring data in".into(), egui::Rect::from_min_max(egui::pos2(left, bring_top), egui::pos2(right, y))));

        // ---- recent projects: a label row, then cards four across (two on a narrow window, one on a very narrow one)
        y += theme::HOME_RECENT_TOP;
        let lg = label_galley(ui, w::RECENT, c.muted);
        let note = plain(ui, w::LOCAL_NOTE, theme::TEXT_HOME_LABEL, egui::FontFamily::Proportional, c.muted);
        let lh = lg.size().y.max(note.size().y);
        ui.painter().galley(egui::pos2(left, y + (lh - lg.size().y) / 2.0), lg.clone(), c.muted);
        if lg.size().x + note.size().x + 16.0 <= w_page {
            ui.painter().galley(egui::pos2(right - note.size().x, y + (lh - note.size().y) / 2.0), note, c.muted);
        }
        y += lh + theme::HOME_RECENT_LABEL_GAP;
        let pad = theme::HOME_CARD_PAD;
        if view.recent.is_empty() {
            let msg = galley(ui, w::NO_RECENT, theme::TEXT_HOME_SUB, egui::FontFamily::Proportional, c.text2, w_page - 2.0 * pad - 2.0, false);
            let rect = egui::Rect::from_min_size(egui::pos2(left, y), egui::vec2(w_page, msg.size().y + 2.0 * pad + 2.0));
            card(ui, rect, c.surface, c.border, theme::HOME_CARD_RADIUS, c.shadow);
            ui.painter().galley(rect.min + egui::vec2(pad + 1.0, pad + 1.0), msg, c.text2);
            rects.push(("Recent none".into(), rect));
            y = rect.bottom();
        } else {
            let n = recent_columns(window_w);
            let cw = ((w_page - theme::HOME_GRID_GAP * (n as f32 - 1.0)) / n as f32).floor();
            for (i, rc) in view.recent.iter().enumerate() {
                let (row, colx) = (i / n, i % n);
                let origin = egui::pos2(left + colx as f32 * (cw + theme::HOME_GRID_GAP), y + row as f32 * (theme::HOME_CARD_MIN_H + theme::HOME_GRID_GAP));
                let rect = egui::Rect::from_min_size(origin, egui::vec2(cw, theme::HOME_CARD_MIN_H));
                let missing = rc.badge == RecentBadge::Missing;
                let resp = ui.interact(rect, ui.scope_id().with(("home_recent", i)), egui::Sense::click());
                card(ui, rect, c.surface, if resp.hovered() && !missing { c.accent } else { c.border }, theme::HOME_CARD_RADIUS, c.shadow);
                let inner = rect.shrink(pad + 1.0);
                // header: the name (cut with "…") and the badge, level at the top
                let (b_txt, b_fill, b_ink, b_fam) = match rc.badge {
                    RecentBadge::Open => (w::BADGE_OPEN, c.accent_soft, c.accent, theme::family_semibold()),
                    RecentBadge::Saved => (w::BADGE_SAVED, c.elevated, c.text2, egui::FontFamily::Proportional),
                    RecentBadge::Missing => (w::BADGE_MISSING, c.warn_soft, c.warn, theme::family_semibold()),
                };
                let bg = plain(ui, b_txt, theme::TEXT_HOME_BADGE, b_fam, b_ink);
                let b_size = bg.size() + 2.0 * theme::HOME_BADGE_PAD;
                let b_rect = egui::Rect::from_min_size(egui::pos2(inner.right() - b_size.x, inner.top()), b_size);
                ui.painter().rect_filled(b_rect, egui::epaint::CornerRadiusF32::same(b_rect.height() / 2.0), b_fill);
                ui.painter().galley(b_rect.min + theme::HOME_BADGE_PAD, bg, b_ink);
                let name = galley(ui, &rc.name, theme::TEXT_HOME_CARD_TITLE, theme::family_semibold(), c.text, inner.width() - b_size.x - 8.0, true);
                let header_h = name.size().y.max(b_size.y);
                ui.painter().galley(inner.min, name, c.text);
                // the card is a column with space between: header, meta, foot
                let meta = galley(ui, &rc.meta, theme::TEXT_HOME_CARD_META, egui::FontFamily::Proportional, c.text2, inner.width(), true);
                let foot_text_h = line_h(theme::TEXT_HOME_CARD_FOOT);
                let meta_block = theme::HOME_CARD_META_GAP + meta.size().y;
                let foot_block = theme::HOME_CARD_FOOT_GAP + theme::HOME_CARD_FOOT_PAD + 1.0 + foot_text_h;
                let between = ((inner.height() - header_h - meta_block - foot_block) / 2.0).max(0.0);
                let meta_y = inner.top() + header_h + between + theme::HOME_CARD_META_GAP;
                let meta_h = meta.size().y;
                ui.painter().galley(egui::pos2(inner.left(), meta_y), meta, c.text2);
                let rule_y = meta_y + meta_h + between + theme::HOME_CARD_FOOT_GAP;
                ui.painter().hline(inner.x_range(), rule_y + 0.5, hair(c.border));
                let fy = rule_y + 1.0 + theme::HOME_CARD_FOOT_PAD;
                let upd = plain(ui, &rc.updated, theme::TEXT_HOME_CARD_FOOT, egui::FontFamily::Proportional, c.muted);
                ui.painter().galley(egui::pos2(inner.left(), fy), upd, c.muted);
                if !missing {
                    let open = plain(ui, &format!("{} \u{2192}", w::OPEN), theme::TEXT_HOME_CARD_FOOT, theme::family_medium(), c.accent);
                    ui.painter().galley(egui::pos2(inner.right() - open.size().x, fy), open, c.accent);
                }
                let resp = if missing { resp.on_hover_text(w::MISSING_TIP) } else { resp.on_hover_text(&rc.path).on_hover_cursor(egui::CursorIcon::PointingHand) };
                if resp.clicked() && !missing {
                    action = Some(HomeAction::OpenRecent(rc.path.clone()));
                }
                rects.push((format!("Recent {i}"), rect));
            }
            let rows = view.recent.len().div_ceil(n);
            y += rows as f32 * theme::HOME_CARD_MIN_H + (rows as f32 - 1.0) * theme::HOME_GRID_GAP;
        }

        // ---- the quick-jump card: the open table's totals at the left, the jump buttons at the right
        y += theme::HOME_STATUS_TOP;
        let pivots = Btn::new(w::OPEN_PIVOTS, Look::Plain, theme::HOME_BTN_PAD_STD);
        let visuals = Btn::new(w::OPEN_VISUALS, Look::Plain, theme::HOME_BTN_PAD_STD);
        let dash = Btn::new(w::OPEN_DASHBOARD, Look::Primary, theme::HOME_BTN_PAD_STD);
        let (p_sz, v_sz, d_sz) = (pivots.size_of(ui), visuals.size_of(ui), dash.size_of(ui));
        let sb_w = p_sz.x + v_sz.x + d_sz.x + 2.0 * gap;
        let sb_h = p_sz.y;
        struct Stat {
            label: Arc<egui::Galley>,
            value: Arc<egui::Galley>,
            value_ink: egui::Color32,
        }
        let mut stats: Vec<Stat> = Vec::new();
        let lab = |ui: &egui::Ui, s: &str| label_stat(ui, s, c.muted);
        let big = |ui: &egui::Ui, s: &str, fam: egui::FontFamily| plain(ui, s, theme::TEXT_HOME_STAT_VALUE, fam, c.text);
        if let Some(st) = &view.stats {
            stats.push(Stat { label: lab(ui, w::STAT_TABLES), value: big(ui, &st.tables.to_string(), theme::family_semibold()), value_ink: c.text });
            stats.push(Stat { label: lab(ui, w::STAT_ROWS), value: big(ui, &micro_parquet::models::format_with_commas(st.rows as f64, 0), theme::family_semibold()), value_ink: c.text });
            if let Some((col, val)) = &st.control {
                stats.push(Stat { label: lab(ui, &format!("{} [{col}]", w::STAT_CONTROL)), value: big(ui, val, theme::family_mono_semibold()), value_ink: c.text });
            }
            if let Some((state, text)) = &st.recon {
                let (ink, glyph) = match state {
                    ReconState::Matches => (c.accent, theme::ph::CHECK),
                    ReconState::Moved => (c.warn, theme::ph::WARNING),
                    ReconState::Filtered => (c.text2, ""),
                };
                let t = if glyph.is_empty() { text.clone() } else { format!("{glyph} {text}") };
                stats.push(Stat { label: lab(ui, w::STAT_RECON), value: plain(ui, &t, theme::TEXT_HOME_STAT_SMALL, theme::family_semibold(), ink), value_ink: ink });
            }
        }
        let none_msg = plain(ui, w::STATS_NONE, theme::TEXT_HOME_SUB, egui::FontFamily::Proportional, c.text2);
        let stats_w: f32 = if stats.is_empty() {
            none_msg.size().x
        } else {
            stats.iter().map(|s| s.label.size().x.max(s.value.size().x)).sum::<f32>() + (stats.len() as f32 - 1.0) * (2.0 * theme::HOME_STAT_GAP + 1.0)
        };
        let inner_w = w_page - 2.0 * pad - 2.0;
        let one_row = stats_w + theme::HOME_STATUS_WRAP_GAP + sb_w <= inner_w;
        let stat_h = if stats.is_empty() { none_msg.size().y } else { stats.iter().map(|s| s.label.size().y + s.value.size().y).fold(theme::HOME_STAT_DIVIDER_H, f32::max) };
        let body_h = if one_row { stat_h.max(sb_h) } else { stat_h + theme::HOME_STATUS_WRAP_GAP + sb_h };
        let rect = egui::Rect::from_min_size(egui::pos2(left, y), egui::vec2(w_page, body_h + 2.0 * pad + 2.0));
        card(ui, rect, c.surface, c.border, theme::HOME_CARD_RADIUS, c.shadow);
        let inner = rect.shrink(pad + 1.0);
        let row_h = if one_row { body_h } else { stat_h };
        let mut x = inner.left();
        if stats.is_empty() {
            ui.painter().galley(egui::pos2(x, inner.top() + (row_h - none_msg.size().y) / 2.0), none_msg, c.text2);
        } else {
            let n = stats.len();
            for (i, s) in stats.into_iter().enumerate() {
                let wd = s.label.size().x.max(s.value.size().x);
                let by = inner.top() + (row_h - s.label.size().y - s.value.size().y) / 2.0;
                let lh = s.label.size().y;
                ui.painter().galley(egui::pos2(x, by), s.label, c.muted);
                ui.painter().galley(egui::pos2(x, by + lh), s.value, s.value_ink);
                x += wd;
                if i + 1 < n {
                    x += theme::HOME_STAT_GAP;
                    let mid = inner.top() + row_h / 2.0;
                    ui.painter().vline(x + 0.5, mid - theme::HOME_STAT_DIVIDER_H / 2.0..=mid + theme::HOME_STAT_DIVIDER_H / 2.0, hair(c.border));
                    x += 1.0 + theme::HOME_STAT_GAP;
                }
            }
        }
        let (bx, by) = if one_row { (inner.right() - sb_w, inner.top() + (body_h - sb_h) / 2.0) } else { (inner.left(), inner.top() + stat_h + theme::HOME_STATUS_WRAP_GAP) };
        if pivots.show_at(ui, egui::Rect::from_min_size(egui::pos2(bx, by), p_sz), &h).clicked() {
            action = Some(HomeAction::GoPanel(Panel6::Pivots));
        }
        if visuals.show_at(ui, egui::Rect::from_min_size(egui::pos2(bx + p_sz.x + gap, by), v_sz), &h).clicked() {
            action = Some(HomeAction::GoPanel(Panel6::Visuals));
        }
        if dash.show_at(ui, egui::Rect::from_min_size(egui::pos2(bx + p_sz.x + v_sz.x + 2.0 * gap, by), d_sz), &h).clicked() {
            action = Some(HomeAction::GoPanel(Panel6::DashboardStudio));
        }
        rects.push(("Status".into(), rect));
        y = rect.bottom();

        // ---- sample projects: a toggle, then cards three across
        y += theme::HOME_STATUS_TOP;
        let toggle = plain(ui, &format!("{} {}", w::SAMPLES, if samples_open { "\u{25be}" } else { "\u{25b8}" }), theme::TEXT_HOME_TOGGLE, theme::family_medium(), c.text2);
        let t_rect = egui::Rect::from_min_size(egui::pos2(left, y), toggle.size());
        let tresp = ui.interact(t_rect, ui.scope_id().with("home_samples_toggle"), egui::Sense::click());
        ui.painter().galley(t_rect.min, toggle, if tresp.hovered() { c.accent } else { c.text2 });
        if tresp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            action = Some(HomeAction::ToggleSamples);
        }
        y = t_rect.bottom();
        if samples_open {
            y += theme::HOME_ROW_GAP;
            let list = SampleDataset::ALL;
            let n = sample_columns(window_w);
            let cw = ((w_page - theme::HOME_SAMPLE_GAP * (n as f32 - 1.0)) / n as f32).floor();
            let inner_w = cw - 2.0 * theme::HOME_SAMPLE_PAD - 2.0;
            for (ri, row) in list.chunks(n).enumerate() {
                let parts: Vec<(Arc<egui::Galley>, Arc<egui::Galley>)> = row
                    .iter()
                    .map(|d| {
                        (
                            galley(ui, d.label(), theme::TEXT_HOME_SAMPLE_NAME, theme::family_semibold(), c.text, inner_w, false),
                            galley(ui, d.description(), theme::TEXT_HOME_CARD_META, egui::FontFamily::Proportional, c.text2, inner_w, false),
                        )
                    })
                    .collect();
                let hh = parts.iter().map(|(a, b)| a.size().y + theme::HOME_SAMPLE_NAME_GAP + b.size().y).fold(0.0, f32::max) + 2.0 * theme::HOME_SAMPLE_PAD + 2.0;
                for (j, (d, (a, b))) in row.iter().zip(parts).enumerate() {
                    let rect = egui::Rect::from_min_size(egui::pos2(left + j as f32 * (cw + theme::HOME_SAMPLE_GAP), y), egui::vec2(cw, hh));
                    let resp = ui.interact(rect, ui.scope_id().with(("home_sample", ri, j)), egui::Sense::click());
                    card(ui, rect, c.elevated, if resp.hovered() { c.accent } else { c.border }, theme::HOME_SAMPLE_RADIUS, egui::Color32::TRANSPARENT);
                    let p0 = rect.min + egui::vec2(theme::HOME_SAMPLE_PAD + 1.0, theme::HOME_SAMPLE_PAD + 1.0);
                    let ah = a.size().y;
                    ui.painter().galley(p0, a, c.text);
                    ui.painter().galley(p0 + egui::vec2(0.0, ah + theme::HOME_SAMPLE_NAME_GAP), b, c.text2);
                    if resp.on_hover_text(w::SAMPLE_TIP).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        action = Some(HomeAction::LoadSample { dataset: *d, auto_explore: false });
                    }
                    rects.push((format!("Sample {}", d.label()), rect));
                }
                y += hh + if ri + 1 < list.chunks(n).count() { theme::HOME_SAMPLE_GAP } else { 0.0 };
            }
        }
        if let Some(status) = &view.connector_status {
            y += theme::HOME_ROW_GAP;
            let t = plain(ui, status, theme::TEXT_HOME_CARD_META, egui::FontFamily::Proportional, c.text2);
            let th = t.size().y;
            ui.painter().galley(egui::pos2(left, y), t, c.text2);
            y += th;
        }
        y += theme::HOME_PAD_Y;
        let drawn_h = y - top - above;
        if (drawn_h - block_h).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(height_id, drawn_h));
            ui.ctx().request_repaint();
        }
        ui.allocate_rect(egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, y)), egui::Sense::hover());
    });

    state.home_rects = rects;
    action
}

/// 10.5 px uppercase muted stat label.
fn label_stat(ui: &egui::Ui, s: &str, colour: egui::Color32) -> Arc<egui::Galley> {
    plain(ui, &s.to_uppercase(), theme::TEXT_HOME_STAT_LABEL, egui::FontFamily::Proportional, colour)
}

impl MicroParquetApp {
    /// What Home shows: the recent projects, and the active table's totals (all from the table's engine results).
    pub(crate) fn home_view(&mut self, now: f64) -> HomeView {
        let open_path = self.project.active.then(|| self.project.path.clone()).flatten();
        let key: Vec<String> = self.settings.recent_projects.iter().take(4).cloned().chain(open_path.iter().map(|p| p.display().to_string())).collect();
        // the files are looked at again every ten seconds, not every frame
        let fresh = matches!(&self.shell6.home_recent, Some((at, k, _)) if *k == key && now - *at < 10.0);
        if !fresh {
            let cards = recent_cards(&self.settings.recent_projects, open_path.as_deref());
            self.shell6.home_recent = Some((now, key, cards));
        }
        let recent = self.shell6.home_recent.as_ref().map(|(_, _, c)| c.clone()).unwrap_or_default();
        // a visual or a pivot has no totals of its own: the strip reads the table it comes from
        let tab = self.table_to_start_from().and_then(|i| self.tabs.get(i));
        let tables = (0..self.tabs.len()).filter(|i| !self.tab_is_pivot(*i) && self.tabs.get(*i).is_some_and(|t| !self.chart_tabs.contains_key(&t.id))).count();
        let stats = tab.map(|t| {
            let spec = t.control_col.as_ref().and_then(|c| t.col_formats.get(c.as_str()));
            let control = match (&t.control_col, t.control_sum) {
                (Some(col), Some(sum)) => Some((col.clone(), micro_parquet::models::format_metric_value(sum, col, spec, self.num_format, 2))),
                _ => None,
            };
            let recon = match (&t.control_col, t.control_sum, t.baseline_control_sum) {
                (Some(col), Some(sum), Some(base)) => {
                    let scale = micro_parquet::models::resolved_scale(col, spec, self.num_format);
                    let diff = sum - base;
                    let fmt = |d: f64| match scale {
                        Some(sc) => format!("{}{}", if d >= 0.0 { "+" } else { "" }, sc.format(d, 2)),
                        None => format!("{}{}", if d >= 0.0 { "+" } else { "" }, micro_parquet::models::format_with_commas(d, 2)),
                    };
                    Some(if t.has_active_filter() {
                        (ReconState::Filtered, format!("{} {}", crate::ui::v6::words::DELTA_FILTERED, fmt(diff)))
                    } else if diff.abs() > 0.01 {
                        (ReconState::Moved, format!("{} {}", crate::ui::v6::words::DELTA, fmt(diff)))
                    } else {
                        (ReconState::Matches, format!("{} {}", crate::ui::v6::words::DELTA, fmt(0.0).trim_start_matches('+')))
                    })
                }
                _ => None,
            };
            HomeStats { tables, rows: t.total_rows, control, recon }
        });
        HomeView { active_table: tab.map(|t| t.title.clone()), recent, stats, connector_status: self.shell6.connector_status.clone() }
    }

    pub(crate) fn render_home_live(&mut self, ui: &mut egui::Ui) {
        use chrono::Timelike;
        let now = ui.input(|i| i.time);
        let view = self.home_view(now);
        let action = render_home(ui, &mut self.shell6, &view, chrono::Local::now().hour());
        if let Some(act) = action {
            self.run_home_action(act);
        }
    }

    fn run_home_action(&mut self, act: HomeAction) {
        use crate::ui::project::AfterPrompt;
        match act {
            HomeAction::OpenFile => self.initiate_file_open(false),
            HomeAction::OpenPdf => self.open_pdf_wizard(),
            HomeAction::ImportBlueprint => self.open_blueprint_importer(),
            HomeAction::OpenExcel => {
                #[cfg(not(test))]
                if let Some(p) = rfd::FileDialog::new().add_filter("Excel Workbook", &["xlsx"]).pick_file() {
                    self.initiate_xlsx_open(p);
                }
            }
            HomeAction::OpenJson => {
                #[cfg(not(test))]
                if let Some(p) = rfd::FileDialog::new().add_filter("JSON / NDJSON", &["json", "ndjson", "jsonl"]).pick_file() {
                    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
                    let res = if ext == "ndjson" || ext == "jsonl" {
                        micro_parquet::connectors::read_ndjson_file(&p)
                    } else {
                        micro_parquet::connectors::read_json_file(&p)
                    };
                    match res {
                        Ok(tbl) => {
                            let label = p.file_stem().and_then(|s| s.to_str()).unwrap_or("json_data").to_string();
                            let warnings = tbl.warnings;
                            if let Err(e) = self.open_in_memory_df_with_source(&label, tbl.df, Some(p), None) {
                                self.status_message = e;
                            } else {
                                let msg = format!("Loaded JSON '{label}'.");
                                self.shell6.connector_status = Some(msg.clone());
                                self.status_message = msg;
                                if !warnings.is_empty() {
                                    self.import_warnings_modal = Some(crate::app::ImportWarningsModal {
                                        source_label: label,
                                        warnings,
                                    });
                                }
                            }
                        }
                        Err(e) => self.status_message = format!("JSON import failed: {e}"),
                    }
                }
            }
            HomeAction::OpenHtml => {
                #[cfg(not(test))]
                if let Some(p) = rfd::FileDialog::new().add_filter("HTML Document", &["html", "htm"]).pick_file() {
                    match std::fs::read_to_string(&p)
                        .map_err(|e| anyhow::anyhow!(e))
                        .and_then(|html| micro_parquet::connectors::read_html_tables(&html))
                        .map(micro_parquet::connectors::largest_table)
                    {
                        Ok(Some((tbl, n))) => {
                            let label = p.file_stem().and_then(|s| s.to_str()).unwrap_or("html_table").to_string();
                            let warnings = tbl.warnings;
                            if let Err(e) = self.open_in_memory_df_with_source(&label, tbl.df, Some(p.clone()), None) {
                                self.status_message = e;
                            } else {
                                let msg = if n > 1 { format!("Loaded the largest of the {n} tables in {}.", p.display()) } else { format!("Loaded HTML table from {}.", p.display()) };
                                self.shell6.connector_status = Some(msg.clone());
                                self.status_message = msg;
                                if !warnings.is_empty() {
                                    self.import_warnings_modal = Some(crate::app::ImportWarningsModal {
                                        source_label: label,
                                        warnings,
                                    });
                                }
                            }
                        }
                        Ok(None) => self.status_message = "No HTML <table> found in file.".to_string(),
                        Err(e) => self.status_message = format!("HTML import failed: {e}"),
                    }
                }
            }
            HomeAction::PasteClipboard => {
                self.clipboard_paste_modal.open = true;
                self.clipboard_paste_modal.error = None;
            }
            HomeAction::AppendFolder => {
                #[cfg(not(test))]
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    match micro_parquet::connectors::append_folder_tables(&dir) {
                        Ok(rep) => {
                            let label = dir.file_name().and_then(|s| s.to_str()).unwrap_or("folder_append").to_string();
                            if let Err(e) = self.open_in_memory_df(&label, rep.df) {
                                self.status_message = e;
                            } else {
                                let msg = format!("Appended {} file(s) from {}.", rep.files_loaded.len(), dir.display());
                                self.shell6.connector_status = Some(msg.clone());
                                self.status_message = msg;
                                // a file that could not be read is missing from the table, so it is said
                                if !rep.warnings.is_empty() {
                                    self.import_warnings_modal = Some(crate::app::ImportWarningsModal { source_label: label, warnings: rep.warnings });
                                }
                            }
                        }
                        Err(e) => self.status_message = format!("Folder append failed: {e}"),
                    }
                }
            }
            HomeAction::LoadSample { dataset, auto_explore } => {
                let df = dataset.build();
                let title = dataset.label().to_string();
                match self.open_in_memory_df_with_source(&title, df, None, None) {
                    Ok(tab_id) => {
                        let msg = format!("Loaded offline sample '{}'.", title);
                        self.shell6.connector_status = Some(msg.clone());
                        self.status_message = msg;
                        if auto_explore {
                            // R2: explored from the tab's own table on the worker, like any opened file, once the tab is open
                            self.pending_explore.insert(tab_id);
                            self.activate_panel6(micro_parquet::shell6::Panel6::DashboardStudio);
                        }
                    }
                    Err(e) => self.status_message = e,
                }
            }
            HomeAction::ExploreActive => {
                if let Some(idx) = self.table_to_explore() {
                    self.explore_tab(idx);
                    self.activate_panel6(micro_parquet::shell6::Panel6::DashboardStudio);
                }
            }
            HomeAction::GoPanel(p) => self.activate_panel6(p),
            HomeAction::NewProject => self.project_request(AfterPrompt::NewProject),
            HomeAction::OpenProject => self.project_request(AfterPrompt::OpenProject),
            HomeAction::Stack => self.active_tool = ActiveToolModal::StackFiles,
            HomeAction::Batch => self.batch_modal.open = true,
            HomeAction::DirectConvert => self.initiate_file_open(true),
            HomeAction::ToggleSamples => self.shell6.home_samples_open = !self.shell6.home_samples_open,
            HomeAction::WhatsNew => self.shell6.whats_new_open = true,
            HomeAction::OpenRecent(path) => self.project_request(AfterPrompt::OpenPath(PathBuf::from(path))),
        }    }
}
