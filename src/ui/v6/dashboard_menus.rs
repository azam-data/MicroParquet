//! v6 B1: the Dashboard studio's menus and small dialogs, drawn as the prototype draws them: `popMenu` (a titled card under its
//! button: Templates ▾, Export ▾, the layout and bookmark lists, a slicer's values, a page's right-click menu), the `prompt` of
//! "+ Bookmark", the page's name, "+ Filter", and the Auto-Explore dialog (`openAutoExplore`) that shows the starter page before it
//! is added.

use super::dashboard::{layout_word, layouts, words as dw, Act, ExplorePreview};
use super::dashboard_slicer::{self, ShowAs};
use super::measures::text_box;
use super::model::{button, button_size, caps, field_box, galley, line_h, select_popup, Look, Mc};
use crate::ui::prelude::*;
use micro_parquet::dash_columns::Starter;
use micro_parquet::dashboard::*;
use micro_parquet::model::ModelFieldRef;
use micro_parquet::slicers;

/// The wording of the menus and dialogs, in one place (the prototype's words).
pub mod words {
    pub const TEMPLATES_TITLE: &str = "Templates & theme";
    pub const READY_PAGES: &str = "Ready-made pages\u{2026}";
    pub const READY_CHARTS: &str = "Ready-made charts\u{2026}";
    pub const PBI_THEME: &str = "Import Power BI theme (.json)\u{2026}";
    pub const HOUSE: &str = "House colours\u{2026}";
    pub const DESIGN_IMPORT: &str = "Page from a design picture\u{2026}";
    pub const DESIGN_NONE: &str = "No design picture on this page";
    pub const EXPORT_TITLE: &str = "Export";
    pub const HTML: &str = "HTML (offline, interactive)";
    pub const PPTX: &str = "PowerPoint (.pptx)";
    pub const AS_SLIDES: &str = "Arrange as slides\u{2026}";
    pub const PDF: &str = "PDF";
    pub const EXCEL: &str = "Excel (one sheet per tile)";
    pub const JSON_OUT: &str = "Export JSON blueprint";
    pub const JSON_IN: &str = "Import JSON blueprint\u{2026}";
    pub const BOOKMARKS_TITLE: &str = "Bookmarks";
    pub const DELETE_VIEW: &str = "Delete this bookmark";
    pub const PAGE_TITLE: &str = "Page";
    pub const RENAME: &str = "Rename\u{2026}";
    pub const DUPLICATE: &str = "Duplicate";
    pub const MOVE_UP: &str = "Move up";
    pub const MOVE_DOWN: &str = "Move down";
    pub const DELETE: &str = "Delete";
    pub const KEEP: &str = "Keep";
    pub const BOOKMARK_TITLE: &str = "Bookmark name:";
    pub const BOOKMARK_LATEST: &str = "Follow the latest period (Year, Year-Quarter or Month-Year slicers)";
    pub const SAVE: &str = "Save";
    pub const CANCEL: &str = "Cancel";
    pub const RENAME_TITLE: &str = "Page name:";
    pub const FILTER_TITLE: &str = "Add a slicer";
    pub const FILTER_INFO: &str = "A slicer filters every card of this page that reads its table (or a table linked to it in the model).";
    pub const FILTER_TABLE: &str = "Table";
    pub const FILTER_FIELD: &str = "Column";
    pub const FILTER_LABEL: &str = "Label";
    pub const FILTER_ADD: &str = "Add slicer";
    pub const FILTER_REMOVE: &str = "Remove this slicer";
    pub const AE_TITLE: &str = "Auto-Explore: ";
    pub const AE_CLOSE: &str = "Close";
    pub const AE_ADD: &str = "Add as a dashboard page";
    pub const VISUALS_TITLE: &str = "Place a visual";
    pub const NO_VISUALS: &str = "No visual yet. Make one on the Visuals page.";
    pub const PIVOTS_TITLE: &str = "Place a pivot table";
    pub const NO_PIVOTS: &str = "No pivot table yet. Make one on the Pivots page.";

    /// "Rule-based, offline. Every number comes from all 36 rows, not the rows on screen."
    pub fn ae_note(rows: &str) -> String {
        format!("Rule-based, offline. Every number comes from all {rows} rows, not the rows on screen.")
    }

    /// "Delete the page 'Overview' and its 4 cards?"
    pub fn confirm_delete(title: &str, n: usize) -> String {
        format!("Delete the page '{title}' and its {n} cards?")
    }
}

/// A slicer being made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FilterDraft {
    pub tab: Option<u64>,
    pub field: Option<(String, Option<ModelFieldRef>)>,
    pub label: String,
    pub multi: bool,
    /// A pill in the top bar, or a card of its own.
    pub show: ShowAs,
}

impl FilterDraft {
    /// "+ Slicer Card": a list that takes several values.
    pub fn card() -> FilterDraft {
        FilterDraft { multi: true, show: ShowAs::Card(Default::default()), ..Default::default() }
    }
}

/// What is open over the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    Templates,
    Export,
    Layout,
    Bookmarks,
    /// The "+ Bookmark" prompt.
    Bookmark,
    /// A slicer's values (by the filter's place on the page).
    Slicer(usize),
    /// The slicers the top bar has no room for.
    MoreSlicers(Vec<usize>),
    /// A page's right-click menu.
    Page(usize),
    Rename(usize),
    AddFilter(FilterDraft),
    /// "+ Bar Chart Card" (`pivots` false: the visuals) or "+ Pivot Table Card" (`pivots` true: the pivot tables).
    AddVisual { pivots: bool },
}

/// One line of a menu.
#[derive(Clone, Default)]
pub(crate) struct Line {
    pub label: String,
    pub hint: String,
    pub off: Option<&'static str>,
    pub on: bool,
    pub sep: bool,
}

pub(crate) fn line(label: impl Into<String>) -> Line {
    Line { label: label.into(), ..Default::default() }
}

pub(crate) fn sep() -> Line {
    Line { sep: true, ..Default::default() }
}

/// A menu of lines under `anchor` (the prototype's `popMenu`): the line picked this frame, and whether the menu closes.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pop_menu(ctx: &egui::Context, id: &str, anchor: egui::Rect, w: f32, title: Option<&str>, lines: &[Line], m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> (Option<usize>, bool) {
    let c = &m.c;
    let screen = ctx.content_rect();
    let row_h = theme::TEXT_RIBBON_MENU * theme::SHELL_LINE + 2.0 * theme::RIBBON_MENU_ITEM_PAD.y;
    let x = anchor.left().min(screen.right() - w - theme::RIBBON_MENU_SCREEN_PAD).max(screen.left());
    let y = anchor.bottom() + theme::RIBBON_MENU_DROP;
    let max_h = (screen.bottom() - y - theme::RIBBON_MENU_SCREEN_PAD).max(row_h * 3.0);
    let mut picked = None;
    let area = egui::Area::new(egui::Id::unique(("dash6_pop", id))).order(egui::Order::Foreground).fade_in(false).fixed_pos(egui::pos2(x, y)).show(ctx, |ui| {
        egui::Frame::NONE.fill(c.surface).stroke(theme::line(c.border)).corner_radius(theme::RIBBON_MENU_RADIUS).shadow(m.shadow_lg).inner_margin(theme::RIBBON_MENU_PAD).show(ui, |ui| {
            let inner_w = w - 2.0 * theme::RIBBON_MENU_PAD - 2.0;
            ui.set_width(inner_w);
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            if let Some(t) = title {
                let g = caps(ui, t, theme::TEXT_RIBBON_MENU_TITLE, c.muted);
                let th = g.size().y + 2.0 * theme::RIBBON_MENU_TITLE_PAD.y;
                let (r, _) = ui.allocate_exact_size(egui::vec2(inner_w, th + 1.0), egui::Sense::hover());
                ui.painter().galley(egui::pos2(r.left() + theme::RIBBON_MENU_TITLE_PAD.x, r.top() + theme::RIBBON_MENU_TITLE_PAD.y), g, c.muted);
                ui.painter().hline(r.x_range(), r.bottom() - 0.5, theme::line(c.border));
                ui.add_space(theme::RIBBON_MENU_TITLE_GAP);
            }
            // the list's own height (a scroll area sizes itself from last frame's list, too short when the list just grew)
            let tall: f32 = lines.iter().map(|l| if l.sep { 1.0 + 2.0 * theme::RIBBON_MENU_SEP_MARGIN } else { row_h }).sum();
            egui::ScrollArea::vertical().id_salt(("dash6_pop_scroll", id)).max_height(max_h).min_scrolled_height(tall.min(max_h)).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                for (i, l) in lines.iter().enumerate() {
                    if l.sep {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(inner_w, 1.0 + 2.0 * theme::RIBBON_MENU_SEP_MARGIN), egui::Sense::hover());
                        ui.painter().hline(r.x_range(), r.center().y, theme::line(c.border));
                        continue;
                    }
                    let text_w = inner_w - 2.0 * theme::RIBBON_MENU_ITEM_PAD.x;
                    let ink = if l.off.is_some() { c.muted } else { c.text };
                    // a line that starts with one of the prototype's emojis (the bookmark) shows it as a colour picture
                    let (lead, label) = match crate::ui::emoji::lead(&l.label) {
                        Some((ch, rest)) => (Some(ch), rest.to_string()),
                        None => (None, l.label.clone()),
                    };
                    let ew = if lead.is_some() { crate::ui::emoji::width(theme::TEXT_RIBBON_MENU) + theme::EMOJI_GAP } else { 0.0 };
                    let mut job = egui::text::LayoutJob::simple(label, egui::FontId::proportional(theme::TEXT_RIBBON_MENU), ink, text_w - ew);
                    for s in &mut job.sections {
                        s.format.line_height = Some(theme::TEXT_RIBBON_MENU * theme::SHELL_LINE);
                        if l.on {
                            s.format.font_id.family = theme::family_semibold();
                        }
                    }
                    let g = ui.fonts_mut(|f| f.layout_job(job));
                    let h = (g.size().y + 2.0 * theme::RIBBON_MENU_ITEM_PAD.y).max(row_h);
                    let (r, resp) = ui.allocate_exact_size(egui::vec2(inner_w, h), if l.off.is_some() { egui::Sense::hover() } else { egui::Sense::click() });
                    if l.on {
                        ui.painter().rect_filled(r, theme::RIBBON_MENU_ITEM_RADIUS, c.accent_soft);
                    } else if resp.hovered() && l.off.is_none() {
                        ui.painter().rect_filled(r, theme::RIBBON_MENU_ITEM_RADIUS, c.hover);
                    }
                    ui.painter().galley(egui::pos2(r.left() + theme::RIBBON_MENU_ITEM_PAD.x + ew, r.top() + theme::RIBBON_MENU_ITEM_PAD.y), g, ink);
                    if let Some(ch) = lead {
                        let side = crate::ui::emoji::width(theme::TEXT_RIBBON_MENU);
                        crate::ui::emoji::paint(ui, ch, egui::Rect::from_min_size(egui::pos2(r.left() + theme::RIBBON_MENU_ITEM_PAD.x, r.top() + theme::RIBBON_MENU_ITEM_PAD.y + (theme::TEXT_RIBBON_MENU * theme::SHELL_LINE - side) * 0.5), egui::vec2(side, side)));
                    }
                    if !l.hint.is_empty() {
                        let hg = galley(ui, &l.hint, theme::TEXT_RIBBON_MENU, egui::FontFamily::Proportional, c.muted, None);
                        ui.painter().galley(egui::pos2(r.right() - theme::RIBBON_MENU_ITEM_PAD.x - hg.size().x, r.top() + theme::RIBBON_MENU_ITEM_PAD.y), hg, c.muted);
                    }
                    rects.push((l.label.clone(), r));
                    match l.off {
                        Some(why) if !why.is_empty() => {
                            resp.on_hover_text(why);
                        }
                        Some(_) => {}
                        None => {
                            if resp.clicked() {
                                picked = Some(i);
                            }
                        }
                    }
                }
            });
        })
        .response
        .rect
    });
    // the card as drawn this frame
    let card = area.inner;
    rects.push(("Menu".into(), card));
    let (pressed, pos) = ctx.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
    let outside = pressed && pos.is_some_and(|p| !card.contains(p) && !anchor.contains(p));
    let close = picked.is_some() || outside || ctx.input(|i| i.key_pressed(egui::Key::Escape));
    (picked, close)
}

impl MicroParquetApp {
    /// Whatever is open over the page this frame.
    pub(crate) fn dash_menus(&mut self, ctx: &egui::Context, dash: &Dashboard, pi: usize, m: &Mc, acts: &mut Vec<Act>) {
        self.dash_explore_dialog(ctx, m, acts);
        let Some(menu) = self.dashboard_ui.v6.menu.clone() else { return };
        let page = &dash.pages[pi];
        let anchor = self.dashboard_ui.v6.anchor;
        match menu {
            Menu::Templates => {
                let count = |n: usize| n.to_string();
                let mut lines = vec![Line { hint: count(micro_parquet::designs::pages().len()), ..line(words::READY_PAGES) }, Line { hint: count(micro_parquet::designs::all().len()), ..line(words::READY_CHARTS) }, sep()];
                let first = lines.len();
                lines.extend(Starter::ALL.iter().map(|s| line(s.label())));
                lines.push(sep());
                lines.push(line(words::PBI_THEME));
                lines.push(line(words::HOUSE));
                lines.push(sep());
                lines.push(line(words::DESIGN_IMPORT));
                let designs: Vec<String> = dash.template_library.iter().map(|t| t.name.clone()).collect();
                for d in &designs {
                    lines.push(Line { on: page.background.as_ref().is_some_and(|b| &b.name == d), ..line(d.clone()) });
                }
                if page.background.is_some() {
                    lines.push(line(words::DESIGN_NONE));
                }
                if let Some(i) = self.dash_pop(ctx, "Templates", anchor, theme::DASH_MENU_W_TEMPLATES, Some(words::TEMPLATES_TITLE), &lines, m) {
                    let n = first + Starter::ALL.len();
                    acts.push(match i {
                        0 => Act::Gallery(super::gallery::GalleryTab::Pages),
                        i if i < first => Act::Gallery(super::gallery::GalleryTab::Designs),
                        i if i < n => Act::Starter(Starter::ALL[i - first]),
                        i if i == n + 1 => Act::PowerBiTheme,
                        i if i == n + 2 => Act::HouseColours,
                        i if i == n + 4 => Act::ImportDesign,
                        i if i >= n + 5 && i - (n + 5) < designs.len() => Act::UseDesign(Some(designs[i - (n + 5)].clone())),
                        _ => Act::UseDesign(None),
                    });
                }
            }
            Menu::Export if self.shell6.viewer_file.is_some() => {
                // a protected viewer file exports what is on the screen, and nothing that holds more
                use crate::ui::dashboard_export::ExportFormat as F;
                let lines = vec![line(words::PPTX), line(words::PDF), line(words::EXCEL)];
                if let Some(i) = self.dash_pop(ctx, "Export", anchor, theme::DASH_MENU_W_EXPORT, Some(words::EXPORT_TITLE), &lines, m) {
                    acts.push(Act::Export([F::Pptx, F::Pdf, F::Excel].get(i).copied().unwrap_or(F::Pdf)));
                }
            }
            Menu::Export => {
                use crate::ui::dashboard_export::ExportFormat as F;
                let lines = vec![line(words::HTML), Line { hint: "Slides".into(), ..line(words::AS_SLIDES) }, line(words::PPTX), line(words::PDF), line(words::EXCEL), sep(), line(words::JSON_OUT), line(words::JSON_IN)];
                if let Some(i) = self.dash_pop(ctx, "Export", anchor, theme::DASH_MENU_W_EXPORT, Some(words::EXPORT_TITLE), &lines, m) {
                    // the separator is line 5, so the two JSON lines are 6 and 7
                    acts.push(match i {
                        0 => Act::Export(F::Html),
                        1 => Act::AsSlides,
                        2 => Act::Export(F::Pptx),
                        3 => Act::Export(F::Pdf),
                        4 => Act::Export(F::Excel),
                        7 => Act::ImportBlueprint,
                        _ => Act::Export(F::Json),
                    });
                }
            }
            Menu::Layout => {
                let all = layouts();
                let mut lines: Vec<Line> = all.iter().map(|l| Line { on: *l == page.layout, ..line(layout_word(*l)) }).collect();
                // a Free page can let its cards lie over each other
                if page.layout == PageLayout::Free {
                    lines.push(sep());
                    lines.push(Line { on: page.allow_overlap, ..line(dw::OVERLAP) });
                }
                if let Some(i) = self.dash_pop(ctx, "Layout", anchor, anchor.width().max(theme::DASH_MENU_W_PAGE), None, &lines, m) {
                    if let Some(l) = all.get(i) {
                        acts.push(Act::Layout(*l));
                    } else if lines.get(i).is_some_and(|l| l.label == dw::OVERLAP) {
                        acts.push(Act::Overlap);
                    }
                }
            }
            Menu::Bookmarks => {
                let value_of = |id: &str| -> Vec<String> { self.dashboard_ui.values.get(id).map(|v| v.values.clone()).unwrap_or_default() };
                let on: Option<String> = page.views.iter().find(|v| page.view_is_on(v, &value_of)).map(|v| v.name.clone());
                let mut lines: Vec<Line> = page.views.iter().map(|v| Line { on: on.as_deref() == Some(v.name.as_str()), hint: if v.latest.is_empty() { String::new() } else { "latest period".into() }, ..line(format!("{} {}", crate::ui::emoji::BOOKMARK, v.name)) }).collect();
                if lines.is_empty() {
                    lines.push(Line { off: Some(dw::NO_BOOKMARKS), ..line(dw::NO_BOOKMARKS) });
                }
                let author = !self.shell6.mode.is_read_only();
                if let (Some(name), true) = (on.clone(), author) {
                    lines.push(sep());
                    lines.push(line(format!("{} '{}'", words::DELETE_VIEW, name)));
                }
                let views: Vec<String> = page.views.iter().map(|v| v.name.clone()).collect();
                if let Some(i) = self.dash_pop(ctx, "Bookmarks", anchor, anchor.width().max(theme::DASH_MENU_W_PAGE), Some(words::BOOKMARKS_TITLE), &lines, m) {
                    match views.get(i) {
                        Some(v) => acts.push(Act::ApplyView(v.clone())),
                        None => {
                            if let Some(n) = on {
                                acts.push(Act::DeleteView(n));
                            }
                        }
                    }
                }
            }
            Menu::Slicer(fi) => {
                let Some(f) = page.filters.get(fi).cloned() else {
                    self.dashboard_ui.v6.menu = None;
                    return;
                };
                let vals = self.dashboard_ui.values.get(&f.id).cloned().unwrap_or_default();
                let pick = page.state.filter_picks.get(fi).cloned().flatten().unwrap_or_default();
                // (a range is set on its card; in the top bar it can be cleared)
                let vals = if f.kind.is_range() { crate::ui::dashboard::FilterValues { error: vals.error, ..Default::default() } } else { vals };
                let mut lines = vec![Line { on: !slicers::is_active(&f, &pick), ..line(dw::ALL) }];
                // a value picked before that is no longer in the data stays, said so
                let all = dashboard_slicer::listed(&vals, &pick);
                for (v, gone) in &all {
                    let text = if *gone { dashboard_slicer::words::not_in_data(v) } else { v.clone() };
                    lines.push(Line { on: pick.contains(v), ..line(text) });
                }
                if let Some(e) = &vals.error {
                    lines.push(Line { off: Some("The values could not be read."), ..line(e.clone()) });
                }
                if vals.truncated {
                    lines.push(Line { off: Some("Only the first values are listed."), ..line(dashboard_slicer::words::first_only(MAX_FILTER_VALUES)) });
                }
                if !self.shell6.mode.is_read_only() {
                    lines.push(sep());
                    lines.push(line(words::FILTER_REMOVE));
                }
                let w = anchor.width().max(theme::DASH_MENU_W_PAGE);
                if let Some(i) = self.dash_pop(ctx, &format!("Slicer {}", f.id), anchor, w, Some(&f.label), &lines, m) {
                    if i == 0 {
                        acts.push(Act::SetPick(fi, None));
                    } else if let Some((v, _)) = all.get(i - 1) {
                        acts.push(Act::SetPick(fi, if f.multi { dashboard_slicer::toggled(true, &pick, v) } else { Some(vec![v.clone()]) }));
                        if f.multi {
                            // a slicer of several values stays open for the next pick
                            self.dashboard_ui.v6.menu = Some(Menu::Slicer(fi));
                        }
                    } else if lines.get(i).is_some_and(|l| l.label == words::FILTER_REMOVE) {
                        acts.push(Act::RemoveFilter(fi));
                    }
                }
            }
            Menu::MoreSlicers(which) => {
                let some: Vec<(usize, &PageFilter)> = which.iter().filter_map(|i| page.filters.get(*i).map(|f| (*i, f))).collect();
                let lines: Vec<Line> = some
                    .iter()
                    .map(|(i, f)| {
                        let pick = page.state.filter_picks.get(*i).cloned().flatten().filter(|p| slicers::is_active(f, p));
                        Line { on: pick.is_some(), ..line(format!("{}: {}", f.label, pick.map_or(dw::ALL.to_string(), |p| slicers::pick_words(f.kind, &p)))) }
                    })
                    .collect();
                if let Some((i, _)) = self.dash_pop(ctx, "More slicers", anchor, theme::DASH_MENU_W_ADD, None, &lines, m).and_then(|n| some.get(n)) {
                    self.dashboard_ui.v6.menu = Some(Menu::Slicer(*i));
                }
            }
            Menu::Page(i) => {
                if self.dashboard_ui.v6.confirm_page == Some(i) {
                    let n = dash.pages.get(i).map(|p| p.items.len()).unwrap_or(0);
                    let title = dash.pages.get(i).map(|p| p.title.clone()).unwrap_or_default();
                    let lines = vec![Line { off: Some(""), ..line(words::confirm_delete(&title, n)) }, line(words::DELETE), line(words::KEEP)];
                    match self.dash_pop(ctx, "Page confirm", anchor, theme::DASH_MENU_W_PAGE, Some(words::PAGE_TITLE), &lines, m) {
                        Some(1) => acts.push(Act::DeletePage(i)),
                        Some(_) => {}
                        None => return,
                    }
                    self.dashboard_ui.v6.confirm_page = None;
                    return;
                }
                let last = dash.pages.len().saturating_sub(1);
                let lines = vec![
                    line(words::RENAME),
                    line(words::DUPLICATE),
                    Line { off: (i == 0).then_some("This is the first page."), ..line(words::MOVE_UP) },
                    Line { off: (i >= last).then_some("This is the last page."), ..line(words::MOVE_DOWN) },
                    sep(),
                    line(words::DELETE),
                ];
                match self.dash_pop(ctx, "Page", anchor, theme::DASH_MENU_W_PAGE, Some(words::PAGE_TITLE), &lines, m) {
                    Some(0) => {
                        self.dashboard_ui.v6.rename = Some((i, dash.pages.get(i).map(|p| p.title.clone()).unwrap_or_default()));
                        self.dashboard_ui.v6.menu = Some(Menu::Rename(i));
                    }
                    Some(1) => acts.push(Act::Duplicate(i)),
                    Some(2) => acts.push(Act::MovePage(i, true)),
                    Some(3) => acts.push(Act::MovePage(i, false)),
                    Some(5) => {
                        self.dashboard_ui.v6.confirm_page = Some(i);
                        self.dashboard_ui.v6.menu = Some(Menu::Page(i));
                    }
                    _ => {}
                }
            }
            Menu::AddVisual { pivots } => {
                let choices: Vec<(String, String, bool)> = self.dash_source_choices().into_iter().filter(|(_, _, chart)| *chart != pivots).collect();
                let mut lines: Vec<Line> = choices.iter().map(|(_, title, chart)| line(format!("{}  {}", if *chart { theme::ph::CHART_BAR } else { theme::ph::TABLE }, title))).collect();
                let (title, none) = if pivots { (words::PIVOTS_TITLE, words::NO_PIVOTS) } else { (words::VISUALS_TITLE, words::NO_VISUALS) };
                if lines.is_empty() {
                    lines.push(Line { off: Some(none), ..line(none) });
                }
                if let Some(i) = self.dash_pop(ctx, if pivots { "Add pivot" } else { "Add visual" }, anchor, theme::DASH_MENU_W_ADD, Some(title), &lines, m) {
                    if let Some((key, _, chart)) = choices.get(i) {
                        acts.push(Act::Add(if *chart { DashItemKind::Chart(key.clone()) } else { DashItemKind::Pivot(key.clone()) }));
                    }
                }
            }
            Menu::Bookmark => self.dash_bookmark_dialog(ctx, m, acts),
            Menu::Rename(i) => self.dash_rename_dialog(ctx, i, m, acts),
            Menu::AddFilter(d) => self.dash_filter_dialog(ctx, d, dash, m, acts),
        }
    }

    /// popMenu: a card under `anchor` (`w` wide) with an optional title and the lines; returns the line clicked. A click outside the
    /// card and its button, or Esc, closes it.
    #[allow(clippy::too_many_arguments)]
    fn dash_pop(&mut self, ctx: &egui::Context, id: &str, anchor: egui::Rect, w: f32, title: Option<&str>, lines: &[Line], m: &Mc) -> Option<usize> {
        let (picked, close) = pop_menu(ctx, id, anchor, w, title, lines, m, &mut self.dashboard_ui.rects);
        if close {
            self.dashboard_ui.v6.menu = None;
        }
        picked
    }

    /// The small dialog of the prototype (`small-scrim`): a scrim, a 540 px card with a title and ✕, a body, and Cancel / OK.
    /// `body` draws inside; returns (closed, OK pressed).
    #[allow(clippy::too_many_arguments)]
    fn dash_small_dialog(&mut self, ctx: &egui::Context, id: &str, title: &str, ok: &str, ok_off: Option<&'static str>, m: &Mc, body: impl FnOnce(&mut Self, &mut egui::Ui, f32)) -> (bool, bool) {
        let c = &m.c;
        let screen = ctx.content_rect();
        let width = theme::framed_inner_w(theme::KPIS_DLG_W.min(screen.width() - 2.0 * theme::LINK_DLG_SCREEN_PAD), 0.0);
        let mut close = false;
        let mut okd = false;
        egui::Area::new(egui::Id::unique((id, "scrim"))).order(egui::Order::Middle).fade_in(false).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(r, 0.0, theme::search_scrim(m.dark));
            close |= resp.clicked();
        });
        let frame = egui::Frame::NONE.fill(c.surface).stroke(egui::Stroke::new(1.0_f32, c.border)).corner_radius(egui::epaint::CornerRadiusF32::same(theme::PROTO_DIALOG_RADIUS)).shadow(m.shadow_lg);
        let head_h = line_h(theme::KPIS_DLG_TITLE) + 2.0 * theme::KPIS_DLG_HEAD_PAD_Y + 1.0;
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let win = egui::Window::new(id).id(egui::Id::unique(id)).title_bar(false).collapsible(false).resizable(false).order(egui::Order::Foreground).pivot(egui::Align2::CENTER_CENTER).fixed_pos(screen.center()).min_width(width + 2.0 * theme::LINE_W).max_width(width + 2.0 * theme::LINE_W).frame(frame).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.set_width(width);
            let (hr, _) = ui.allocate_exact_size(egui::vec2(width, head_h), egui::Sense::hover());
            let g = galley(ui, title, theme::KPIS_DLG_TITLE, theme::family_semibold(), c.text, None);
            ui.painter().galley(egui::pos2(hr.left() + 1.0 + theme::KPIS_DLG_PAD, hr.center().y - g.size().y * theme::HALF), g, c.text);
            let x = egui::Rect::from_center_size(egui::pos2(hr.right() - 1.0 - theme::KPIS_DLG_PAD - theme::PROTO_CLOSE.x * theme::HALF, hr.center().y), theme::PROTO_CLOSE);
            let xr = ui.interact(x, ui.scope_id().with("x"), egui::Sense::click());
            if xr.hovered() {
                ui.painter().rect_filled(x, theme::XS_BTN_RADIUS, c.hover);
            }
            ui.painter().text(x.center(), egui::Align2::CENTER_CENTER, theme::ph::X, egui::FontId::proportional(theme::XS_BTN_TEXT), if xr.hovered() { c.text } else { c.text2 });
            close |= xr.clicked();
            rects.push(("Dialog close".into(), x));
            ui.painter().hline(hr.x_range(), hr.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
            let pad = theme::KPIS_DLG_PAD;
            let inner_w = width - 2.0 - 2.0 * pad;
            ui.add_space(pad);
            ui.horizontal(|ui| {
                ui.add_space(1.0 + pad);
                ui.vertical(|ui| {
                    ui.set_width(inner_w);
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, theme::KPIS_DLG_GAP);
                    body(self, ui, inner_w);
                });
            });
            ui.add_space(pad);
            let btn = button_size(ui, ok, false);
            let (fr, _) = ui.allocate_exact_size(egui::vec2(width, btn.y + 2.0 * theme::KPIS_DLG_FOOT_PAD_Y + 1.0), egui::Sense::hover());
            ui.painter().hline(fr.x_range(), fr.top() + 0.5, egui::Stroke::new(1.0_f32, c.border));
            let cy = fr.center().y + 0.5;
            let ok_r = egui::Rect::from_min_size(egui::pos2(fr.right() - 1.0 - pad - btn.x, cy - btn.y * theme::HALF), btn);
            let cs = button_size(ui, words::CANCEL, false);
            let cancel_r = egui::Rect::from_min_size(egui::pos2(ok_r.left() - theme::MODEL_BTN_GAP - cs.x, cy - cs.y * theme::HALF), cs);
            okd = button(ui, ok_r, ok, Look::Primary, false, ok_off, m).clicked();
            close |= button(ui, cancel_r, words::CANCEL, Look::Plain, false, None, m).clicked();
            rects.push((ok.to_string(), ok_r));
            rects.push((words::CANCEL.into(), cancel_r));
        });
        if let Some(w) = win.as_ref() {
            rects.push(("Dialog".into(), w.response.rect));
        }
        self.dashboard_ui.rects.extend(rects);
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ctx) {
            close = true;
        }
        (close, okd)
    }

    /// "+ Bookmark": the name (the prototype's prompt) and whether the slicers follow the latest period.
    fn dash_bookmark_dialog(&mut self, ctx: &egui::Context, m: &Mc, acts: &mut Vec<Act>) {
        let (mut name, mut latest) = self.dashboard_ui.v6.bookmark.clone().unwrap_or_default();
        let off = name.trim().is_empty().then_some("Type a name for the bookmark.");
        let (close, ok) = self.dash_small_dialog(ctx, "dash6_bookmark", words::BOOKMARK_TITLE, words::SAVE, off, m, |app, ui, w| {
            let h = line_h(theme::MODEL_FIELD_TEXT) + 2.0 * theme::KPIS_DLG_FIELD_PAD_Y + 2.0;
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
            let resp = text_box(ui, r, egui::Id::unique("dash6_bookmark_name"), &mut name, theme::MODEL_FIELD_TEXT, egui::vec2(theme::MODEL_FIELD_PAD.x, theme::KPIS_DLG_FIELD_PAD_Y), egui::FontFamily::Proportional, "", true, m);
            if !resp.has_focus() && !resp.lost_focus() && ui.memory(|mm| mm.focused().is_none()) {
                resp.request_focus();
            }
            app.dashboard_ui.rects.push(("Bookmark name".into(), r));
            let cb = crate::ui::kit::controls::checkbox(ui, &mut latest, egui::RichText::new(words::BOOKMARK_LATEST).size(theme::KPIS_DLG_INFO));
            app.dashboard_ui.rects.push(("Bookmark latest".into(), cb.rect));
        });
        let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter)) && !name.trim().is_empty();
        if ok || enter {
            acts.push(Act::SaveView(name.clone(), latest));
        }
        if close || ok || enter {
            self.dashboard_ui.v6.menu = None;
            self.dashboard_ui.v6.bookmark = None;
        } else {
            self.dashboard_ui.v6.bookmark = Some((name, latest));
        }
    }

    /// "Rename…" on a page.
    fn dash_rename_dialog(&mut self, ctx: &egui::Context, i: usize, m: &Mc, acts: &mut Vec<Act>) {
        let mut name = self.dashboard_ui.v6.rename.clone().map(|(_, n)| n).unwrap_or_default();
        let off = name.trim().is_empty().then_some("Type a name for the page.");
        let (close, ok) = self.dash_small_dialog(ctx, "dash6_rename", words::RENAME_TITLE, words::SAVE, off, m, |app, ui, w| {
            let h = line_h(theme::MODEL_FIELD_TEXT) + 2.0 * theme::KPIS_DLG_FIELD_PAD_Y + 2.0;
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
            let resp = text_box(ui, r, egui::Id::unique("dash6_rename_name"), &mut name, theme::MODEL_FIELD_TEXT, egui::vec2(theme::MODEL_FIELD_PAD.x, theme::KPIS_DLG_FIELD_PAD_Y), egui::FontFamily::Proportional, "", true, m);
            if !resp.has_focus() && !resp.lost_focus() && ui.memory(|mm| mm.focused().is_none()) {
                resp.request_focus();
            }
            app.dashboard_ui.rects.push(("Page name".into(), r));
        });
        let enter = ctx.input(|inp| inp.key_pressed(egui::Key::Enter)) && !name.trim().is_empty();
        if ok || enter {
            acts.push(Act::Rename(i, name.clone()));
        }
        if close || ok || enter {
            self.dashboard_ui.v6.menu = None;
            self.dashboard_ui.v6.rename = None;
        } else {
            self.dashboard_ui.v6.rename = Some((i, name));
        }
    }

    /// "+ Filter": a column of an open table (or a linked field), its label, and one or several values.
    fn dash_filter_dialog(&mut self, ctx: &egui::Context, mut d: FilterDraft, dash: &Dashboard, m: &Mc, acts: &mut Vec<Act>) {
        let tables: Vec<(u64, String)> = self.tabs.iter().filter(|t| !self.chart_tabs.contains_key(&t.id) && !matches!(t.source, TabSource::Unavailable { .. })).map(|t| (t.id, t.title.clone())).collect();
        if d.tab.is_none() {
            d.tab = (self.active_tab < self.tabs.len()).then_some(self.active_tab).map(|i| self.tabs[i].id).filter(|id| tables.iter().any(|(t, _)| t == id)).or(tables.first().map(|(t, _)| *t));
        }
        let fields = d.tab.map(|t| self.dash_field_choices(t)).unwrap_or_default();
        let ready = d.tab.is_some() && d.field.is_some() && !d.label.trim().is_empty();
        let range = d.field.as_ref().zip(d.tab).filter(|_| d.show == ShowAs::Range).map(|((f, _), t)| self.slicer_range_of(t, f));
        let ready = ready && range != Some(None);
        let off = if range == Some(None) { Some(dashboard_slicer::words::NO_RANGE) } else { (!ready).then_some("Pick a table and a column, and give the slicer a label.") };
        let (close, ok) = self.dash_small_dialog(ctx, "dash6_filter", words::FILTER_TITLE, words::FILTER_ADD, off, m, |app, ui, w| {
            let c = &m.c;
            let info = super::kpis_inspector::galley_wrapped(ui, words::FILTER_INFO, theme::KPIS_DLG_INFO, c.text2, w);
            let (ir, _) = ui.allocate_exact_size(info.size(), egui::Sense::hover());
            ui.painter().galley(ir.min, info, c.text2);
            let field_h = line_h(theme::MODEL_FIELD_TEXT) + 2.0 * theme::KPIS_DLG_FIELD_PAD_Y + 2.0;
            let label_h = line_h(theme::KPIS_INSP_TEXT);
            let labelled = |ui: &mut egui::Ui, label: &str| -> egui::Rect {
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, label_h + field_h), egui::Sense::hover());
                let g = galley(ui, label, theme::KPIS_INSP_TEXT, egui::FontFamily::Proportional, c.text, None);
                ui.painter().galley(r.min, g, c.text);
                egui::Rect::from_min_size(egui::pos2(r.left(), r.top() + label_h), egui::vec2(w, field_h))
            };
            let sel = labelled(ui, words::FILTER_TABLE);
            let id = egui::Id::unique("dash6_filter_table");
            let open = egui::Popup::is_id_open(ui, id);
            let shown = tables.iter().find(|(t, _)| Some(*t) == d.tab).map(|(_, n)| n.clone()).unwrap_or_default();
            field_box(ui, sel, &shown, egui::FontFamily::Proportional, true, open, true, m);
            let resp = ui.interact(sel, id.with("box"), egui::Sense::click());
            if let Some(t) = d.tab.and_then(|cur| select_popup(ui, &resp, id, &tables, &cur)) {
                if Some(t) != d.tab {
                    d.tab = Some(t);
                    d.field = None;
                }
            }
            app.dashboard_ui.rects.push(("Filter data tab".into(), sel));
            let sel = labelled(ui, words::FILTER_FIELD);
            let id = egui::Id::unique("dash6_filter_field");
            let open = egui::Popup::is_id_open(ui, id);
            let cur = d.field.as_ref().map(|(n, _)| n.clone()).unwrap_or_default();
            field_box(ui, sel, &cur, egui::FontFamily::Proportional, true, open, !fields.is_empty(), m);
            let resp = ui.interact(sel, id.with("box"), egui::Sense::click());
            let items: Vec<(String, String)> = fields.iter().map(|(n, _)| (n.clone(), n.clone())).collect();
            if let Some(p) = select_popup(ui, &resp, id, &items, &cur) {
                if let Some(f) = fields.iter().find(|(n, _)| *n == p) {
                    if d.label.trim().is_empty() || d.field.as_ref().is_some_and(|(n, _)| d.label == n.rsplit(" \u{b7} ").next().unwrap_or(n)) {
                        d.label = p.rsplit(" \u{b7} ").next().unwrap_or(&p).to_string();
                    }
                    d.field = Some(f.clone());
                }
            }
            app.dashboard_ui.rects.push(("Filter field".into(), sel));
            let tr = labelled(ui, words::FILTER_LABEL);
            text_box(ui, tr, egui::Id::unique("dash6_filter_label"), &mut d.label, theme::MODEL_FIELD_TEXT, egui::vec2(theme::MODEL_FIELD_PAD.x, theme::KPIS_DLG_FIELD_PAD_Y), egui::FontFamily::Proportional, "", true, m);
            app.dashboard_ui.rects.push(("Filter label".into(), tr));
            let g = galley(ui, dashboard_slicer::words::SHOW_AS, theme::KPIS_INSP_TEXT, egui::FontFamily::Proportional, c.text, None);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w, g.size().y), egui::Sense::hover());
            ui.painter().galley(r.min, g, c.text);
            let segs: Vec<(&str, bool)> = ShowAs::ALL.iter().map(|s| (s.label(), *s == d.show)).collect();
            if let Some(s) = dashboard_slicer::segs_row(ui, w, "dash6_filter_show", &segs, "Filter show as", m, &mut app.dashboard_ui.rects).and_then(|i| ShowAs::ALL.get(i)) {
                d.show = *s;
            }
            if d.show != ShowAs::Range {
                let cb = crate::ui::kit::controls::checkbox(ui, &mut d.multi, egui::RichText::new(dashboard_slicer::words::SEVERAL).size(theme::KPIS_DLG_INFO));
                app.dashboard_ui.rects.push(("Filter several".into(), cb.rect));
            }
        });
        if ok && ready {
            let (tab_id, (field, model)) = (d.tab.unwrap_or(0), d.field.clone().unwrap_or_default());
            let key = self.model_ensure_key(tab_id);
            let taken: Vec<String> = dash.pages.iter().flat_map(|p| p.filters.iter().map(|f| f.id.clone())).collect();
            let id = self.dashboard_ui.fresh_id("f", &taken);
            let kind = range.flatten().unwrap_or_default();
            acts.push(Act::AddFilter(PageFilter { id, label: d.label.trim().to_string(), tab: key, field, model, multi: d.multi && !kind.is_range(), kind }, d.show));
        }
        if close || (ok && ready) {
            self.dashboard_ui.v6.menu = None;
        } else {
            self.dashboard_ui.v6.menu = Some(Menu::AddFilter(d));
        }
    }

    /// The Auto-Explore dialog: the starter page's first four numbers and first four charts, worked out by the engine on every row of
    /// the table, then Close or "Add as a dashboard page".
    fn dash_explore_dialog(&mut self, ctx: &egui::Context, m: &Mc, acts: &mut Vec<Act>) {
        let Some(pv) = self.dashboard_ui.v6.explore.clone() else { return };
        let c = &m.c;
        let items: Vec<(DashPage, DashItem)> = pv.pages.iter().flat_map(|p| p.items.iter().map(move |i| (p.clone(), i.clone()))).collect();
        let numbers: Vec<&(DashPage, DashItem)> = items.iter().filter(|(_, i)| matches!(i.kind, DashItemKind::Kpi(_))).take(4).collect();
        let charts: Vec<&(DashPage, DashItem)> = items.iter().filter(|(_, i)| matches!(i.kind, DashItemKind::TableChart(_) | DashItemKind::Chart(_))).take(4).collect();
        // the numbers and the charts can sit on different starter pages: work out every page they come from, once each
        let mut ticked: Vec<&str> = Vec::new();
        for (p, _) in numbers.iter().chain(charts.iter()) {
            if !ticked.contains(&p.id.as_str()) {
                ticked.push(p.id.as_str());
                self.dash_tick_items(p);
            }
        }
        let screen = ctx.content_rect();
        let w = (screen.width() * theme::DASH_AE_W_SHARE).min(theme::DASH_AE_MAX_W);
        let h = (screen.height() * theme::DASH_AE_H_SHARE).min(theme::DASH_AE_MAX_H);
        let card = egui::Rect::from_center_size(screen.center(), egui::vec2(w, h));
        let mut close = false;
        let mut add = false;
        egui::Area::new(egui::Id::unique("dash6_ae_scrim")).order(egui::Order::Middle).fade_in(false).fixed_pos(screen.min).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(r, 0.0, theme::search_scrim(m.dark));
            close |= resp.clicked();
        });
        egui::Area::new(egui::Id::unique("dash6_ae")).order(egui::Order::Foreground).fade_in(false).fixed_pos(card.min).show(ctx, |ui| {
            ui.set_min_size(card.size());
            let p = ui.painter().clone();
            p.add(m.shadow_lg.as_shape(card, theme::PROTO_DIALOG_RADIUS));
            p.rect(card, theme::PROTO_DIALOG_RADIUS, c.surface, theme::line(c.border), egui::StrokeKind::Middle);
            self.dashboard_ui.rects.push(("Explore dialog".into(), card));
            // head
            let tg = galley(ui, &format!("{} {}{}", theme::ph::SPARKLE, words::AE_TITLE, pv.table), theme::DASH_AE_TITLE, theme::family_semibold(), c.text, Some(w - 80.0));
            let rows = micro_parquet::models::format_with_commas(pv.rows as f64, 0);
            let ng = galley(ui, &words::ae_note(&rows), theme::DASH_AE_NOTE, egui::FontFamily::Proportional, c.muted, Some(w - 80.0));
            let head_h = tg.size().y + ng.size().y + 2.0 * theme::DASH_AE_PAD.y;
            let head = egui::Rect::from_min_size(card.min + egui::vec2(1.0, 1.0), egui::vec2(w - 2.0, head_h));
            p.galley(egui::pos2(head.left() + theme::DASH_AE_PAD.x, head.top() + theme::DASH_AE_PAD.y), tg.clone(), c.text);
            p.galley(egui::pos2(head.left() + theme::DASH_AE_PAD.x, head.top() + theme::DASH_AE_PAD.y + tg.size().y), ng, c.muted);
            p.hline(head.x_range(), head.bottom() + 0.5, theme::line(c.border));
            let xs = button_size(ui, theme::ph::X, false);
            let xr = egui::Rect::from_min_size(egui::pos2(head.right() - theme::DASH_AE_PAD.x - xs.x, head.center().y - xs.y * theme::HALF), xs);
            let xb = ui.interact(xr, egui::Id::unique("dash6_ae_x"), egui::Sense::click());
            if xb.hovered() {
                p.rect_filled(xr, theme::BTN_RADIUS, c.hover);
            }
            p.text(xr.center(), egui::Align2::CENTER_CENTER, theme::ph::X, egui::FontId::proportional(theme::BTN_TEXT), c.text2);
            close |= xb.clicked();
            // foot
            let bs = button_size(ui, words::AE_ADD, false);
            let foot_h = bs.y + 2.0 * theme::DASH_AE_PAD.y;
            let foot = egui::Rect::from_min_max(egui::pos2(card.left() + 1.0, card.bottom() - 1.0 - foot_h), egui::pos2(card.right() - 1.0, card.bottom() - 1.0));
            p.hline(foot.x_range(), foot.top() - 0.5, theme::line(c.border));
            let add_r = egui::Rect::from_min_size(egui::pos2(foot.right() - theme::DASH_AE_PAD.x - bs.x, foot.center().y - bs.y * theme::HALF), bs);
            let cs = button_size(ui, words::AE_CLOSE, false);
            let close_r = egui::Rect::from_min_size(egui::pos2(add_r.left() - theme::MODEL_BTN_GAP - cs.x, foot.center().y - cs.y * theme::HALF), cs);
            // body: a grid of 4 columns
            let body = egui::Rect::from_min_max(egui::pos2(card.left() + 1.0, head.bottom() + 1.0), egui::pos2(card.right() - 1.0, foot.top() - 1.0)).shrink(theme::DASH_AE_BODY_PAD);
            let gap = theme::DASH_AE_GAP;
            let lab_h = line_h(theme::DASH_AE_LABEL);
            let num_h = line_h(theme::DASH_AE_VALUE);
            let box_h = 2.0 * theme::DASH_AE_BOX_PAD + lab_h + theme::DASH_AE_VALUE_TOP + num_h + 2.0;
            // the body scrolls when the window is too short for it, so nothing runs under the buttons
            let mut bui = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
            bui.set_clip_rect(body);
            egui::ScrollArea::vertical().id_salt("dash6_ae_body").auto_shrink([false, false]).show(&mut bui, |ui| {
            let wide = ui.available_width();
            let col = (wide - 3.0 * gap) / 4.0;
            let rows_n = charts.len().div_ceil(2) as f32;
            let bg = super::kpis_inspector::galley_wrapped(ui, &pv.banner, theme::DASH_AE_NOTE, c.muted, wide);
            let total = if numbers.is_empty() { 0.0 } else { box_h + gap } + rows_n * (theme::DASH_AE_CHART_H + gap) + bg.size().y;
            let (area, _) = ui.allocate_exact_size(egui::vec2(wide, total), egui::Sense::hover());
            let body = area;
            let p = ui.painter().clone();
            let mut y = body.top();
            for (k, (_, item)) in numbers.iter().enumerate() {
                let r = egui::Rect::from_min_size(egui::pos2(body.left() + k as f32 * (col + gap), y), egui::vec2(col, box_h));
                p.rect(r, theme::DASH_CARD_RADIUS, c.surface, theme::line(c.border), egui::StrokeKind::Middle);
                let title = item.title_override.clone().unwrap_or_default();
                let lg = caps(ui, &title, theme::DASH_AE_LABEL, c.muted);
                p.galley(r.min + egui::vec2(1.0 + theme::DASH_AE_BOX_PAD, 1.0 + theme::DASH_AE_BOX_PAD), lg, c.muted);
                let value = match (&item.kind, self.dashboard_ui.items.get(&item.id).and_then(|v| v.data.clone())) {
                    (DashItemKind::Kpi(spec), Some(ItemData::Kpi(v))) => micro_parquet::kpi::view(spec, &v, self.project.dashboard.as_ref().map(|d| d.default_kpi_unit).unwrap_or_default()).value_text,
                    _ => dw::CALCULATING.to_string(),
                };
                let vg = galley(ui, &value, theme::DASH_AE_VALUE, theme::family_mono_semibold(), c.text, Some(col - 2.0 * theme::DASH_AE_BOX_PAD));
                p.galley(r.min + egui::vec2(1.0 + theme::DASH_AE_BOX_PAD, 1.0 + theme::DASH_AE_BOX_PAD + lab_h + theme::DASH_AE_VALUE_TOP), vg, c.text);
                self.dashboard_ui.rects.push((format!("Explore number {}", k + 1), r));
            }
            if !numbers.is_empty() {
                y += box_h + gap;
            }
            for (k, (page, item)) in charts.iter().enumerate() {
                let r = egui::Rect::from_min_size(egui::pos2(body.left() + (k % 2) as f32 * 2.0 * (col + gap), y + (k / 2) as f32 * (theme::DASH_AE_CHART_H + gap)), egui::vec2(2.0 * col + gap, theme::DASH_AE_CHART_H));
                p.rect(r, theme::DASH_CARD_RADIUS, c.surface, theme::line(c.border), egui::StrokeKind::Middle);
                let inner = r.shrink(1.0 + theme::DASH_AE_BOX_PAD);
                let tg = galley(ui, &item.title_override.clone().unwrap_or_default(), theme::DASH_AE_TEXT, theme::family_semibold(), c.text, Some(inner.width()));
                let th = tg.size().y;
                p.galley(inner.min, tg, c.text);
                let chart = egui::Rect::from_min_max(egui::pos2(inner.left(), inner.top() + th + theme::DASH_AE_CHART_TOP), inner.max);
                self.dashboard_ui.rects.push((format!("Explore chart {}", k + 1), r));
                // the prototype's preview is a plain bar strip: the engine's numbers, no axes
                if let Some(ItemData::Chart(cd)) = self.dashboard_ui.items.get(&item.id).and_then(|v| v.data.clone()) {
                    let strip = egui::Rect::from_min_size(chart.min, egui::vec2(chart.width(), theme::DASH_AE_BARS_H.min(chart.height())));
                    if preview_bars(&p, strip, &cd, c.accent.gamma_multiply(theme::DASH_AE_BAR_ALPHA)) {
                        continue;
                    }
                }
                let mut cui = ui.new_child(egui::UiBuilder::new().max_rect(chart).layout(egui::Layout::top_down(egui::Align::Min)));
                cui.set_clip_rect(chart.intersect(ui.clip_rect()));
                let resolved = self.dash_resolve(item);
                let mut pacts = Vec::new();
                self.dash_item_body(&mut cui, page, item, &resolved, micro_parquet::kpi::KpiUnit::Auto, "explore", m, &mut pacts);
            }
            y += rows_n * (theme::DASH_AE_CHART_H + gap);
            p.galley(egui::pos2(body.left(), y), bg, c.muted);
            });
            // the buttons last, so nothing drawn after them can take their clicks
            self.dashboard_ui.rects.push((words::AE_ADD.into(), add_r));
            self.dashboard_ui.rects.push((words::AE_CLOSE.into(), close_r));
            let ab = button(ui, add_r, words::AE_ADD, Look::Primary, false, (!self.project.active).then_some(dw::READ_ONLY), m);
            add = ab.clicked();
            close |= button(ui, close_r, words::AE_CLOSE, Look::Plain, false, None, m).clicked();
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        if add {
            acts.push(Act::ExploreAdd);
        } else if close {
            self.dashboard_ui.v6.explore = None;
        }
    }

    /// R2 / B1: Auto-Explore's plan is ready. Its starter page is shown in the dialog first; "Add as a dashboard page" adds it.
    pub(crate) fn apply_explore(&mut self, done: micro_parquet::tab_jobs::ExploreDone) {
        let Some(tab) = self.tabs.iter().find(|t| t.id == done.tab_id) else {
            self.status_message = "The table was closed before it was explored.".to_string();
            return;
        };
        let (tab_id, title) = (tab.id, tab.title.clone());
        self.project.active = true;
        self.model_ensure_key(tab_id);
        let tab_key = self.project.keys.get(&tab_id).cloned().unwrap_or_else(|| format!("tab_{tab_id}"));
        let plan = done.plan;
        let mut pages = micro_parquet::explore::explore_plan_to_dashboard_pages(&plan, &tab_key);
        // the preview's items keep their own ids, so their numbers never mix with the dashboard's
        for p in &mut pages {
            for it in &mut p.items {
                it.id = format!("ae_{}", it.id);
            }
        }
        if self.project.dashboard.is_none() {
            self.project.dashboard = Some(Dashboard { id: "d1".into(), title: "Dashboard".into(), ..Default::default() });
        }
        self.status_message = format!("Explored all {} rows of '{}'.", micro_parquet::models::format_with_commas(plan.total_rows as f64, 0), title);
        self.dashboard_ui.v6.explore = Some(ExplorePreview { table: title, rows: plan.total_rows, banner: plan.banner, pages });
        self.dashboard_ui.open = true;
        self.dashboard_ui.last_tick_fp = None;
        self.activate_panel6(micro_parquet::shell6::Panel6::DashboardStudio);
        self.ws.view = micro_parquet::workspace::View::Dashboard;
    }
}

/// Draws a chart's first series as plain bars from a zero line (the Auto-Explore preview). False when there is nothing to draw,
/// so the caller shows the card's own message instead.
fn preview_bars(p: &egui::Painter, strip: egui::Rect, cd: &micro_parquet::charts::data::ChartData, fill: egui::Color32) -> bool {
    let Some(vals) = cd.values.first() else { return false };
    let vals: Vec<f64> = vals.iter().map(|v| v.unwrap_or(0.0)).collect();
    if vals.is_empty() || vals.iter().any(|v| !v.is_finite()) {
        return false;
    }
    let lo = vals.iter().cloned().fold(0.0_f64, f64::min);
    let hi = vals.iter().cloned().fold(0.0_f64, f64::max);
    let span = hi - lo;
    if span <= 0.0 {
        return false;
    }
    let n = vals.len() as f32;
    let bw = (strip.width() - (n - 1.0) * theme::DASH_AE_BAR_GAP) / n;
    if bw < 1.0 {
        return false;
    }
    let y_of = |v: f64| strip.bottom() - ((v - lo) / span) as f32 * strip.height();
    let zero = y_of(0.0);
    for (i, v) in vals.iter().enumerate() {
        let x = strip.left() + i as f32 * (bw + theme::DASH_AE_BAR_GAP);
        let y = y_of(*v);
        let bar = egui::Rect::from_min_max(egui::pos2(x, y.min(zero)), egui::pos2(x + bw, y.max(zero)));
        let rad = theme::DASH_AE_BAR_RADIUS;
        let round = if *v >= 0.0 { egui::epaint::CornerRadiusF32 { nw: rad, ne: rad, sw: 0.0, se: 0.0 } } else { egui::epaint::CornerRadiusF32 { nw: 0.0, ne: 0.0, sw: rad, se: rad } };
        p.rect_filled(bar, round, fill);
    }
    true
}
