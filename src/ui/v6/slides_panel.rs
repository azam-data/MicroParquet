//! The side panel of the Slides page (`SD.panel` in the sample): what can go on the slide, the slide itself, the picked item and the deck.
//! It only lays out and asks; `slides.rs` makes the changes.

use super::dashboard_inspector::slider;
use super::measures::{input_h, text_box, ticked};
use super::model::{button, button_size, galley, line_h, mono, Look as Btn, Mc};
use super::slides::{Act, Field, SideTab, SlideDrag};
use super::top_bar::{seg, seg_height, seg_width};
use super::visuals_inspector::seg_even;
use crate::ui::prelude::*;
use std::sync::Arc;
use micro_parquet::dashboard::{DashItem, DashItemKind, PageFilter};
use micro_parquet::slides::{self as deck, spec, Cover, Deck, LayoutKind, LongTable, Look, ShowOnly, Slide, SlideItem, SlideSize, TitleFrom, What, WordSize};

pub mod words {
    pub const TABS: [&str; 4] = ["Content", "Slide", "Item", "Deck"];
    pub const PLAIN: &str = "This slide has words only. Click the title on the slide to change it, or pick another layout under Slide.";
    pub const SEARCH: &str = "Search charts, tables and cards";
    pub const TEXT_BOX: &str = "Text box";
    pub const TEXT_FROM: &str = "Words";
    pub const CHARTS: &str = "Charts";
    pub const TABLES: &str = "Tables";
    pub const CARDS: &str = "KPI cards";
    pub const NOTHING: &str = "Nothing in this project has that name.";
    pub const EMPTY: &str = "This project has no charts, tables or KPI cards yet. Make one under Visuals, Pivots or KPIs.";
    pub const VISUALS: &str = "Visuals";
    pub const PIVOTS: &str = "Pivots";
    pub const DASHBOARD: &str = "Dashboard";
    pub const LAYOUT: &str = "Layout";
    pub const LEFT_SIDE: &str = "Width of the left side";
    pub const TITLE_CAP: &str = "Title from the numbers";
    pub const OWN: &str = "My own title";
    pub const FOLLOW: &str = "These follow the data, so next month they change by themselves.";
    pub const ADD_FIRST: &str = "Add a chart or a table first.";
    pub const ONLY: &str = "Show only";
    pub const ONLY_ALL: &str = "Everything";
    pub const ONLY_PICK: &str = "Pick a value";
    pub const ONLY_WAIT: &str = "Reading the values\u{2026}";
    pub const ONLY_NOTE: &str = "Changes every item on this slide. The footer says so.";
    pub const IN_FILE: &str = "Put this slide in the file";
    pub const WORDS_HINT: &str = "Start a line with - for a bullet";
    pub const SIZE: &str = "Size";
    pub const LIVE: &str = "Add a live number";
    pub const NO_MEASURES: &str = "This project has no measures yet.";
    pub const HEAD: &str = "Show its name above it";
    pub const NAME: &str = "Name on the slide";
    pub const LONG: &str = "When the table is too long for the slide";
    pub const LONG_TOP: &str = "Show the largest, add up the rest as Other";
    pub const LONG_NEXT: &str = "Go on over the next slides";
    pub const LONG_WHOLE: &str = "The total is always the whole table.";
    pub const LONG_FITS: &str = "This table fits the slide.";
    pub const IS_CHART: &str = "In PowerPoint this is a real chart: right-click it and choose Edit Data.";
    pub const IS_TABLE: &str = "In PowerPoint this is a real table that you can edit.";
    pub const IS_CARD: &str = "In PowerPoint this is shapes and text that you can edit.";
    pub const IS_PICTURE: &str = "In PowerPoint this is a picture.";
    pub const OPEN: &str = "Open where it was made";
    pub const DECK_NAME: &str = "Deck name";
    pub const COLOURS: &str = "Colours";
    pub const THEME_FILE: &str = "Take colours from a PowerPoint file\u{2026}";
    pub const COVER: &str = "Title slides";
    pub const COVERS: [&str; 2] = ["Full colour", "White"];
    pub const FONT: &str = "Font";
    pub const FONT_NOTE: &str = "Only fonts that office computers already have.";
    pub const EVERY: &str = "On every slide";
    pub const LOGO: &str = "Logo";
    pub const AS_OF: &str = "As-of date";
    pub const NUMBER: &str = "Slide number";
    pub const FOOTER: &str = "Footer words";

    pub fn row_tip(name: &str) -> String {
        format!("{name}: drag onto the slide, or click to add")
    }

    pub fn makes(n: usize) -> String {
        format!("This makes {n} slides in the file.")
    }
}

// ------------------------------------------------------------------------------------------------ parts

/// A row of the panel, as wide as it is.
fn row(ui: &mut egui::Ui, h: f32) -> egui::Rect {
    ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover()).0
}

/// Words over as many lines as they need.
pub(crate) fn para(ui: &egui::Ui, s: &str, size: f32, family: egui::FontFamily, ink: egui::Color32, width: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), egui::FontId::new(size, family), ink, width.max(1.0));
    job.sections.iter_mut().for_each(|x| x.format.line_height = Some(line_h(size)));
    ui.fonts_mut(|f| f.layout_job(job))
}

pub(crate) fn text(ui: &mut egui::Ui, s: &str, size: f32, family: egui::FontFamily, ink: egui::Color32) {
    let g = para(ui, s, size, family, ink, ui.available_width());
    let r = row(ui, g.size().y);
    ui.painter().galley(r.min, g, ink);
}

fn small(ui: &mut egui::Ui, s: &str, m: &Mc) {
    text(ui, s, theme::SLD_SMALL, egui::FontFamily::Proportional, m.c.muted);
}

/// `.sd-cap`
pub(crate) fn cap(ui: &mut egui::Ui, s: &str, m: &Mc) {
    let g = super::model::caps(ui, s, theme::SLD_CAP, m.c.muted);
    let r = row(ui, g.size().y);
    ui.painter().galley(r.min, g, m.c.muted);
    ui.add_space(theme::SLD_CAP_GAP);
}

/// `.sd-lab`
pub(crate) fn lab(ui: &mut egui::Ui, s: &str, m: &Mc) {
    text(ui, s, theme::SLD_LAB, theme::family_semibold(), m.c.muted);
    ui.add_space(theme::SLD_LAB_GAP);
}

/// `p-2.5 rounded-lg pv-elevated border text-[11.5px] pv-text-2`; in another ink its border has it too.
pub(crate) fn note_box(ui: &mut egui::Ui, s: &str, warn: Option<egui::Color32>, m: &Mc) -> egui::Rect {
    let pad = theme::SLD_BOX_PAD + 1.0;
    let g = para(ui, s, theme::SLD_BOX_TEXT, egui::FontFamily::Proportional, warn.unwrap_or(m.c.text2), ui.available_width() - 2.0 * pad);
    let r = row(ui, g.size().y + 2.0 * pad);
    let fill = if warn.is_some() { m.c.surface } else { m.c.elevated };
    ui.painter().rect(r, theme::SLD_BOX_RADIUS, fill, theme::line(warn.unwrap_or(m.c.border)), egui::StrokeKind::Inside);
    ui.painter().galley(r.min + egui::Vec2::splat(pad), g, m.c.text2);
    r
}

pub(crate) fn tick(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, label: &str, on: bool, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> bool {
    let r = row(ui, line_h(theme::SLD_TEXT));
    let label_g = galley(ui, label, theme::SLD_TEXT, egui::FontFamily::Proportional, m.c.text, Some(r.width() - theme::MEAS_TICK - theme::MEAS_TICK_GAP));
    let (hit, clicked) = ticked(ui, r.left(), r.center().y, label_g.text(), theme::SLD_TEXT, egui::FontFamily::Proportional, on, false, true, egui::Id::unique(("slides_tick", id)), m);
    rects.push((label.to_string(), hit.intersect(r)));
    clicked
}

/// A radio with words over several lines (`flex items-start gap-2`), and a small line under them.
pub(crate) fn radio(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, label: &str, under: Option<&str>, on: bool, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> bool {
    let from = theme::MEAS_TICK + theme::SLD_RADIO_GAP;
    let w = ui.available_width() - from;
    let family = if under.is_some() { theme::family_medium() } else { egui::FontFamily::Proportional };
    let g = para(ui, label, theme::SLD_TEXT, family, m.c.text, w);
    let u = under.map(|s| para(ui, s, theme::SLD_SMALL, egui::FontFamily::Proportional, m.c.muted, w));
    let r = row(ui, g.size().y + u.as_ref().map_or(0.0, |g| g.size().y));
    let resp = ui.interact(r, egui::Id::unique(("slides_radio", id)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    ticked(ui, r.left(), r.top() + line_h(theme::SLD_TEXT) * theme::HALF, "", theme::SLD_TEXT, egui::FontFamily::Proportional, on, true, true, resp.id.with("mark"), m);
    let gh = g.size().y;
    ui.painter().galley(r.min + egui::vec2(from, 0.0), g, m.c.text);
    if let Some(u) = u {
        ui.painter().galley(r.min + egui::vec2(from, gh), u, m.c.muted);
    }
    rects.push((label.to_string(), r));
    // (the mark lies over the row and takes the click there)
    resp.clicked() || ui.ctx().read_response(resp.id.with("mark")).is_some_and(|x| x.clicked())
}

fn wide_button(ui: &mut egui::Ui, label: &str, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> bool {
    let h = button_size(ui, label, true).y;
    let r = row(ui, h);
    rects.push((label.to_string(), r));
    button(ui, r, label, Btn::Plain, true, None, m).clicked()
}

/// `SD.layIcon`: a small drawing of the layout.
fn layout_icon(ui: &egui::Ui, l: LayoutKind, r: egui::Rect, ink: egui::Color32, m: &Mc) {
    let k = r.width() / spec::W_WIDE;
    let p = ui.painter();
    let (at, corner, line) = theme::SLD_ICON_FRAME;
    p.rect(r.shrink(at * k), corner * k, m.c.elevated, egui::Stroke::new(line * k, m.c.border_strong), egui::StrokeKind::Middle);
    let bar = |b: [f32; 5], up: f32, alpha: f32| {
        let [x, y, w, h, c] = b;
        p.rect_filled(egui::Rect::from_min_size(r.min + egui::vec2(x, y - up) * k, egui::vec2(w, h) * k), c * k, ink.gamma_multiply(alpha));
    };
    let (strong, light) = theme::SLD_ICON_INK;
    if l.is_plain() {
        let up = if l == LayoutKind::Closing { theme::SLD_ICON_CLOSING_UP } else { 0.0 };
        bar(theme::SLD_ICON_PLAIN[0], up, strong);
        bar(theme::SLD_ICON_PLAIN[1], up, theme::SLD_ICON_SUB);
        return;
    }
    bar(theme::SLD_ICON_TITLE, 0.0, strong);
    let [dx, dy, dw, dh, c] = theme::SLD_ICON_SPACE;
    for s in deck::slot_rects(l, 50, false, SlideSize::Wide) {
        let q = s.rect;
        bar([q.left() + dx, q.top() + dy, q.width() - dw, q.height() - dh, c], 0.0, light);
    }
}

/// `.sd-lay`: the layouts, three beside each other. Returns the one clicked.
pub(crate) fn layout_grid(ui: &mut egui::Ui, on: Option<LayoutKind>, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> Option<LayoutKind> {
    let c = &m.c;
    let cols = 3;
    let w = (ui.available_width() - theme::SLD_LAY_GAP * (cols - 1) as f32) / cols as f32;
    let inner = w - 2.0 * theme::SLD_LAY_PAD.x - 2.0;
    let icon_h = inner * spec::H / spec::W_WIDE;
    let line = theme::SLD_LAY_TEXT * theme::SLD_LAY_LINE;
    let h = icon_h + theme::SLD_LAY_ICON_GAP + line + theme::SLD_LAY_PAD.y + theme::SLD_LAY_PAD.x + 2.0;
    let mut picked = None;
    let rows = LayoutKind::ALL.len().div_ceil(cols);
    let all = row(ui, rows as f32 * (h + theme::SLD_LAY_GAP) - theme::SLD_LAY_GAP);
    for (i, l) in LayoutKind::ALL.into_iter().enumerate() {
        let r = egui::Rect::from_min_size(all.min + egui::vec2((i % cols) as f32 * (w + theme::SLD_LAY_GAP), (i / cols) as f32 * (h + theme::SLD_LAY_GAP)), egui::vec2(w, h));
        let resp = ui.interact(r, ui.scope_id().with(("slides_layout", i)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        let here = on == Some(l);
        let ink = if here { c.accent } else { c.text2 };
        ui.painter().rect(r, theme::SLD_LIB_RADIUS, if here { c.accent_soft } else { c.surface }, theme::line(if here || resp.hovered() { c.accent } else { c.border }), egui::StrokeKind::Inside);
        let icon = egui::Rect::from_min_size(r.min + theme::SLD_LAY_PAD + egui::Vec2::splat(1.0), egui::vec2(inner, icon_h));
        layout_icon(ui, l, icon, ink, m);
        let g = galley(ui, l.label(), theme::SLD_LAY_TEXT, if here { theme::family_semibold() } else { egui::FontFamily::Proportional }, ink, Some(inner));
        ui.painter().galley(egui::pos2(r.center().x - g.size().x * theme::HALF, icon.bottom() + theme::SLD_LAY_ICON_GAP + (line - g.size().y) * theme::HALF), g, ink);
        rects.push((format!("Layout {}", l.label()), r));
        if resp.clicked() {
            picked = Some(l);
        }
    }
    picked
}

#[derive(Clone, Copy)]
enum LibIcon {
    Chart,
    Table,
    Kpi,
    Text,
}

/// The four line icons of the list (24 × 24, 1.8 px lines).
fn lib_icon(p: &egui::Painter, which: LibIcon, r: egui::Rect, ink: egui::Color32) {
    let k = r.width() / 24.0;
    let s = egui::Stroke::new(1.8 * k, ink);
    let at = |x: f32, y: f32| r.min + egui::vec2(x, y) * k;
    let line = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::line(pts.iter().map(|(x, y)| at(*x, *y)).collect(), s));
    };
    match which {
        LibIcon::Chart => [&[(4.0, 20.0), (4.0, 10.0)], &[(10.0, 20.0), (10.0, 4.0)], &[(16.0, 20.0), (16.0, 13.0)], &[(20.0, 20.0), (2.0, 20.0)]].iter().for_each(|l| line(*l)),
        LibIcon::Table => {
            p.rect_stroke(egui::Rect::from_min_max(at(3.0, 4.0), at(21.0, 20.0)), 2.0 * k, s, egui::StrokeKind::Middle);
            line(&[(3.0, 10.0), (21.0, 10.0)]);
            line(&[(9.0, 4.0), (9.0, 20.0)]);
        }
        LibIcon::Kpi => {
            p.rect_stroke(egui::Rect::from_min_max(at(3.0, 5.0), at(21.0, 19.0)), 2.0 * k, s, egui::StrokeKind::Middle);
            line(&[(7.0, 15.0), (10.0, 12.0), (12.0, 14.0), (17.0, 9.0)]);
        }
        LibIcon::Text => [&[(4.0, 6.0), (20.0, 6.0)], &[(4.0, 12.0), (20.0, 12.0)], &[(4.0, 18.0), (14.0, 18.0)]].iter().for_each(|l| line(*l)),
    }
}

/// Something of the project that can go on a slide.
struct Lib {
    icon: LibIcon,
    name: String,
    from: &'static str,
    what: What,
}

/// `.sd-lib`: drag it onto the slide, or click to add it.
fn lib_row(ui: &mut egui::Ui, l: &Lib, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
    let c = &m.c;
    let r = row(ui, line_h(theme::SLD_TEXT) + 2.0 * theme::SLD_LIB_PAD.y + 2.0);
    rects.push((format!("Add {}", l.name), r));
    let id = ui.scope_id().with(("slides_lib", &l.name, l.from, format!("{:?}", l.what)));
    let resp = ui.interact(r, id, egui::Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::Grab);
    ui.painter().rect(r, theme::SLD_LIB_RADIUS, c.surface, theme::line(if resp.hovered() { c.accent } else { c.border }), egui::StrokeKind::Inside);
    let inner = r.shrink2(theme::SLD_LIB_PAD + egui::Vec2::splat(1.0));
    let icon = egui::Rect::from_min_size(egui::pos2(inner.left(), r.center().y - theme::SLD_LIB_ICON * theme::HALF), egui::Vec2::splat(theme::SLD_LIB_ICON));
    lib_icon(ui.painter(), l.icon, icon, c.accent);
    let from = galley(ui, l.from, theme::SLD_LIB_FROM, egui::FontFamily::Proportional, c.muted, None);
    let fx = inner.right() - from.size().x;
    let x = icon.right() + theme::SLD_LIB_GAP;
    let g = galley(ui, &l.name, theme::SLD_TEXT, egui::FontFamily::Proportional, c.text, Some(fx - theme::SLD_LIB_GAP - x));
    ui.painter().galley(egui::pos2(x, r.center().y - g.size().y * theme::HALF), g, c.text);
    ui.painter().galley(egui::pos2(fx, r.center().y - from.size().y * theme::HALF), from, c.muted);
    if resp.dragged() && ui.input(|i| i.pointer.is_decidedly_dragging()) && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
        egui::DragAndDrop::set_payload(ui.ctx(), SlideDrag::New(l.what.clone(), l.name.clone()));
    }
    if resp.clicked() {
        acts.push(Act::Add(l.what.clone(), if matches!(l.what, What::Words { .. }) { String::new() } else { l.name.clone() }));
    }
    resp.on_hover_text(words::row_tip(&l.name));
}

fn rows(ui: &mut egui::Ui, n: usize, mut add: impl FnMut(&mut egui::Ui, usize)) {
    for i in 0..n {
        if i > 0 {
            ui.add_space(theme::SLD_LIST_GAP);
        }
        add(ui, i);
    }
}

impl MicroParquetApp {
    /// The charts, tables and KPI cards of the project.
    fn slides_library(&mut self) -> [Vec<Lib>; 3] {
        let (mut charts, mut tables, mut cards) = (Vec::new(), Vec::new(), Vec::new());
        for (key, name, chart) in self.dash_source_choices() {
            if chart {
                charts.push(Lib { icon: LibIcon::Chart, name, from: words::VISUALS, what: What::Item(DashItemKind::Chart(key)) });
            } else {
                tables.push(Lib { icon: LibIcon::Table, name, from: words::PIVOTS, what: What::Item(DashItemKind::Pivot(key)) });
            }
        }
        let made: Vec<DashItem> = self
            .project
            .dashboard
            .iter()
            .flat_map(|d| d.pages.iter().flat_map(|p| p.items.iter()))
            .filter(|i| matches!(i.kind, DashItemKind::Kpi(_) | DashItemKind::TableChart(_) | DashItemKind::Extended(_)))
            .cloned()
            .collect();
        for item in made {
            // (an item whose table is gone can't be put on a slide)
            let Some(name) = self.slides_dash_name(&item) else { continue };
            let what = What::Item(item.kind);
            let (list, icon, from) = if matches!(what, What::Item(DashItemKind::Kpi(_))) { (&mut cards, LibIcon::Kpi, "") } else { (&mut charts, LibIcon::Chart, words::DASHBOARD) };
            if !list.iter().any(|l: &Lib| l.what == what) {
                list.push(Lib { icon, name, from, what });
            }
        }
        [charts, tables, cards]
    }

    /// The name a dashboard item has there; `None` when what it shows is gone.
    pub(crate) fn slides_dash_name(&self, item: &DashItem) -> Option<String> {
        let own = item.title_override.clone().filter(|t| !t.trim().is_empty());
        match &item.kind {
            DashItemKind::Text(_) => Some(own.unwrap_or_else(|| words::TEXT_BOX.to_string())),
            DashItemKind::Image(i) => Some(own.unwrap_or_else(|| i.name.clone())),
            // a slide can't be clicked: a slicer has no place on one
            DashItemKind::Slicer(_) => None,
            _ => self.dash_resolve(item).ok().map(|r| own.unwrap_or(r.title)),
        }
    }

    pub(crate) fn slides_side(&mut self, ui: &mut egui::Ui, side: egui::Rect, d: &Deck, m: &Mc, acts: &mut Vec<Act>) {
        let c = &m.c;
        ui.painter().rect_filled(side, 0.0, c.surface);
        ui.painter().vline(side.left() + 0.5, side.y_range(), theme::line(c.border));
        let cur = self.shell6.slides_page.cur;
        let Some(s) = d.slides.get(cur) else { return };
        let picked = self.shell6.slides_page.sel.and_then(|i| Some((i, s.item(i)?)));
        if self.shell6.slides_page.tab == SideTab::Item && picked.is_none() {
            self.shell6.slides_page.tab = SideTab::Content;
        }
        let tab = self.shell6.slides_page.tab;
        let mut rects = Vec::new();
        let head = egui::Rect::from_min_size(side.min + egui::vec2(1.0 + theme::SLD_SIDE_PAD, theme::SLD_SIDE_PAD), egui::vec2(side.width() - 1.0 - 2.0 * theme::SLD_SIDE_PAD, seg_height()));
        let tabs: Vec<(SideTab, &str)> = [SideTab::Content, SideTab::Slide, SideTab::Item, SideTab::Deck].into_iter().zip(words::TABS).filter(|(t, _)| *t != SideTab::Item || picked.is_some()).collect();
        let items: Vec<(&str, bool)> = tabs.iter().map(|(t, l)| (*l, *t == tab)).collect();
        if let Some((t, _)) = seg_even(ui, "slides_side_tabs", head, &items, c).and_then(|i| tabs.get(i)) {
            acts.push(Act::Tab(*t));
        }
        let each = head.width() / tabs.len() as f32;
        rects.extend(tabs.iter().enumerate().map(|(i, (_, l))| (format!("Tab {l}"), egui::Rect::from_min_size(head.min + egui::vec2(i as f32 * each, 0.0), egui::vec2(each, head.height())))));
        let y = head.bottom() + theme::SLD_SIDE_HEAD_B;
        ui.painter().hline(egui::Rangef::new(side.left() + 1.0, side.right()), y + 0.5, theme::line(c.border));
        let area = egui::Rect::from_min_max(egui::pos2(side.left() + 1.0, y + 1.0), side.max);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(area.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt(("slides_side", tab as u8)).auto_shrink([false, false]).show(&mut child, |ui| {
            egui::Frame::NONE.inner_margin(egui::epaint::MarginF32::same(theme::SLD_SIDE_PAD)).show(ui, |ui| {
                ui.set_width(area.width() - 2.0 * theme::SLD_SIDE_PAD);
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                match (tab, picked) {
                    (SideTab::Slide, _) => self.slides_slide_tab(ui, cur, s, m, acts, &mut rects),
                    (SideTab::Item, Some((i, it))) => self.slides_item_tab(ui, cur, i, it, m, acts, &mut rects),
                    (SideTab::Deck, _) => self.slides_deck_tab(ui, d, m, acts, &mut rects),
                    _ => self.slides_content_tab(ui, s, m, acts, &mut rects),
                }
            });
        });
        self.shell6.slides_page.rects.extend(rects);
    }

    fn slides_content_tab(&mut self, ui: &mut egui::Ui, s: &Slide, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
        if s.layout.is_plain() {
            note_box(ui, words::PLAIN, None, m);
            return;
        }
        let r = row(ui, input_h(theme::SLD_TEXT, theme::SLD_FIELD_PAD));
        rects.push(("Search content".into(), r));
        text_box(ui, r, egui::Id::unique("slides_search"), &mut self.shell6.slides_page.search, theme::SLD_TEXT, theme::SLD_FIELD_PAD, egui::FontFamily::Proportional, words::SEARCH, true, m);
        ui.add_space(theme::SLD_SIDE_GAP);
        lib_row(ui, &Lib { icon: LibIcon::Text, name: words::TEXT_BOX.into(), from: words::TEXT_FROM, what: What::Words { text: String::new(), size: WordSize::Medium } }, m, acts, rects);
        let q = self.shell6.slides_page.search.trim().to_lowercase();
        let groups = self.slides_library();
        let none = groups.iter().all(|g| g.is_empty());
        let mut hits = 0;
        for (name, g) in [words::CHARTS, words::TABLES, words::CARDS].into_iter().zip(groups) {
            let g: Vec<Lib> = g.into_iter().filter(|l| l.name.to_lowercase().contains(&q)).collect();
            if g.is_empty() {
                continue;
            }
            hits += g.len();
            ui.add_space(theme::SLD_SIDE_GAP);
            cap(ui, name, m);
            rows(ui, g.len(), |ui, i| lib_row(ui, &g[i], m, acts, rects));
        }
        if hits == 0 {
            ui.add_space(theme::SLD_SIDE_GAP);
            text(ui, if none { words::EMPTY } else { words::NOTHING }, theme::SLD_TEXT, egui::FontFamily::Proportional, m.c.muted);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn slides_slide_tab(&mut self, ui: &mut egui::Ui, cur: usize, s: &Slide, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
        cap(ui, words::LAYOUT, m);
        if let Some(l) = layout_grid(ui, Some(s.layout), m, rects).filter(|l| *l != s.layout) {
            acts.push(Act::Layout(l));
        }
        if s.layout == LayoutKind::Two {
            ui.add_space(theme::SLD_SIDE_GAP);
            let v = self.shell6.slides_page.split.unwrap_or(s.split);
            if let Some(n) = slider(ui, ui.available_width(), "slides_split", words::LEFT_SIDE, &format!("{v}%"), f32::from(v), f32::from(deck::SPLIT_MIN), f32::from(deck::SPLIT_MAX), 1.0, m, rects) {
                self.shell6.slides_page.split = Some(n.round() as u8);
            }
            // one undo step for the whole drag
            if !ui.input(|i| i.pointer.any_down()) {
                if let Some(v) = self.shell6.slides_page.split.take().filter(|v| *v != s.split) {
                    acts.push(Act::Split(v));
                }
            }
        }
        if !s.layout.is_plain() {
            ui.add_space(theme::SLD_SIDE_GAP);
            cap(ui, words::TITLE_CAP, m);
            let view = self.shell6.slides_page.work.view.clone();
            let ideas = view.ideas.get(cur).cloned().unwrap_or_default();
            if ideas.iter().all(|t| t.is_none()) {
                text(ui, words::ADD_FIRST, theme::SLD_BOX_TEXT, egui::FontFamily::Proportional, m.c.muted);
            } else {
                for (i, t) in ideas.iter().enumerate() {
                    let Some(t) = t else { continue };
                    let from = TitleFrom::Idea(i as u8);
                    if radio(ui, ("idea", i), t, None, s.title_from == from, m, rects) && s.title_from != from {
                        acts.push(Act::Title(from));
                    }
                    ui.add_space(theme::SLD_LIST_GAP);
                }
                if radio(ui, "own", words::OWN, None, s.title_from == TitleFrom::Own, m, rects) && s.title_from != TitleFrom::Own {
                    acts.push(Act::Title(TitleFrom::Own));
                }
                ui.add_space(theme::SLD_LIST_GAP);
                small(ui, words::FOLLOW, m);
            }
            ui.add_space(theme::SLD_SIDE_GAP);
            cap(ui, words::ONLY, m);
            self.slides_only(ui, s, m, acts, rects);
            small(ui, words::ONLY_NOTE, m);
        }
        ui.add_space(theme::SLD_SIDE_GAP);
        let r = row(ui, 1.0);
        ui.painter().rect_filled(r, 0.0, m.c.border);
        ui.add_space(theme::SLD_BAR_PAD);
        if tick(ui, "in_file", words::IN_FILE, !s.left_out, m, rects) {
            acts.push(Act::LeaveOut(cur));
        }
    }

    /// "Show only": a field, then one of its values.
    fn slides_only(&mut self, ui: &mut egui::Ui, s: &Slide, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
        let h = input_h(theme::SLD_TEXT, theme::SLD_FIELD_PAD);
        let started = self.shell6.slides_page.only.clone().filter(|(id, _)| *id == s.id).map(|(_, f)| f);
        let field = started.or_else(|| s.filter.as_ref().map(|f| f.field.clone()));
        let same = |a: &PageFilter, b: &PageFilter| a.tab == b.tab && a.field == b.field && a.model == b.model;
        let mut list: Vec<(Option<PageFilter>, String)> = vec![(None, words::ONLY_ALL.to_string())];
        list.extend(self.slide_filter_fields(s).into_iter().map(|f| (Some(f.clone()), f.label.clone())));
        // (the field in use, spelled as the list has it)
        let now = field.as_ref().map(|f| list.iter().filter_map(|(x, _)| x.as_ref()).find(|x| same(x, f)).unwrap_or(f).clone());
        let r = row(ui, h);
        rects.push(("Show only".into(), r));
        let shown = field.as_ref().map_or(words::ONLY_ALL.to_string(), |f| f.label.clone());
        if let Some(p) = super::visuals::select(ui, "slides_only", r, &shown, &list, &now, theme::SLD_TEXT, theme::SLD_FIELD_PAD, None, m) {
            match p {
                None if s.filter.is_some() => acts.push(Act::Only(None)),
                None => self.shell6.slides_page.only = None,
                Some(f) => self.shell6.slides_page.only = Some((s.id.clone(), f)),
            }
        }
        ui.add_space(theme::SLD_LIST_GAP);
        let Some(f) = now else { return };
        let v = self.slide_filter_values(&f);
        let on = s.filter.as_ref().filter(|x| same(&x.field, &f)).and_then(|x| x.values.first().cloned());
        let r = row(ui, h);
        rects.push(("Show only value".into(), r));
        let off = if let Some(e) = &v.error { Some(e.as_str()) } else { (v.values.is_empty() && v.pending.is_some()).then_some(words::ONLY_WAIT) };
        let items: Vec<(Option<String>, String)> = v.values.iter().map(|x| (Some(x.clone()), x.clone())).collect();
        let shown = on.clone().unwrap_or_else(|| off.unwrap_or(words::ONLY_PICK).to_string());
        if let Some(Some(x)) = super::visuals::select(ui, "slides_only_value", r, &shown, &items, &on, theme::SLD_TEXT, theme::SLD_FIELD_PAD, off, m) {
            acts.push(Act::Only(Some(ShowOnly { field: f, values: vec![x] })));
        }
        ui.add_space(theme::SLD_LIST_GAP);
    }

    #[allow(clippy::too_many_arguments)]
    fn slides_item_tab(&mut self, ui: &mut egui::Ui, cur: usize, i: usize, it: &SlideItem, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
        let view = self.shell6.slides_page.work.view.clone();
        let name = if it.is_words() { words::TEXT_BOX.to_string() } else { view.name(it) };
        text(ui, &name, theme::SLD_ITEM_NAME, theme::family_semibold(), m.c.text);
        ui.add_space(theme::SLD_SIDE_GAP);
        match &it.what {
            What::Words { text: held, size } => {
                lab(ui, words::TEXT_FROM, m);
                let r = row(ui, theme::SLD_WORDS_ROWS as f32 * line_h(theme::SLD_TEXT) + 2.0 * theme::SLD_WORDS_PAD + 2.0);
                rects.push(("Words".into(), r));
                self.slides_area(ui, r, Field::Words(it.id.clone()), held, words::WORDS_HINT, egui::Vec2::splat(theme::SLD_WORDS_PAD), m);
                ui.add_space(theme::SLD_SIDE_GAP);
                lab(ui, words::SIZE, m);
                if let Some(z) = self::seg_row(ui, "slides_words_size", &WordSize::ALL.map(|z| (z.label(), z == *size)), m, rects).and_then(|i| WordSize::ALL.get(i)) {
                    acts.push(Act::Size(*z));
                }
                ui.add_space(theme::SLD_SIDE_GAP);
                cap(ui, words::LIVE, m);
                let names = self.kpi_measure_names();
                if names.is_empty() {
                    small(ui, words::NO_MEASURES, m);
                } else if let Some(n) = chips(ui, &names, m, rects) {
                    acts.push(Act::Token(n));
                }
            }
            What::Item(kind) => {
                if !it.is_kpi() {
                    if tick(ui, "head", words::HEAD, it.head, m, rects) {
                        acts.push(Act::Head(!it.head));
                    }
                    ui.add_space(theme::SLD_SIDE_GAP);
                    if it.head {
                        lab(ui, words::NAME, m);
                        self.slides_field(ui, Field::ItemName(it.id.clone()), &name, "Name on the slide", m, rects);
                        ui.add_space(theme::SLD_SIDE_GAP);
                    }
                }
                if it.is_table() {
                    lab(ui, words::LONG, m);
                    for (l, label) in [(LongTable::Top, words::LONG_TOP), (LongTable::Next, words::LONG_NEXT)] {
                        if radio(ui, ("long", label), label, None, it.long == l, m, rects) && it.long != l {
                            acts.push(Act::Long(l));
                        }
                        ui.add_space(theme::SLD_LIST_GAP);
                    }
                    let long = view.long.get(&it.id);
                    let parts = view.parts.get(cur).copied().unwrap_or(1);
                    let says = match (long, it.long) {
                        (None, _) => words::LONG_FITS.to_string(),
                        (Some(Some(why)), _) => why.to_string(),
                        (_, LongTable::Next) => words::makes(parts),
                        (_, LongTable::Top) => words::LONG_WHOLE.to_string(),
                    };
                    small(ui, &says, m);
                    ui.add_space(theme::SLD_SIDE_GAP);
                }
                let says = match kind {
                    DashItemKind::Pivot(_) => words::IS_TABLE,
                    DashItemKind::Kpi(_) => words::IS_CARD,
                    DashItemKind::Image(_) => words::IS_PICTURE,
                    _ => words::IS_CHART,
                };
                note_box(ui, says, None, m);
                ui.add_space(theme::SLD_SIDE_GAP);
                if !matches!(kind, DashItemKind::Image(_)) {
                    if wide_button(ui, words::OPEN, m, rects) {
                        acts.push(Act::OpenSource);
                    }
                    ui.add_space(theme::SLD_SIDE_GAP);
                }
            }
        }
        if it.is_words() {
            ui.add_space(theme::SLD_SIDE_GAP);
        }
        if wide_button(ui, super::slides::words::TAKE_OFF, m, rects) {
            acts.push(Act::TakeOff(i));
        }
    }

    /// A one-line box; what is typed goes into the deck when it loses the keyboard.
    fn slides_field(&mut self, ui: &mut egui::Ui, field: Field, held: &str, name: &str, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) {
        let r = row(ui, input_h(theme::SLD_TEXT, theme::SLD_FIELD_PAD));
        rects.push((name.to_string(), r));
        let id = egui::Id::unique(("slides_text", &field));
        let page = &mut self.shell6.slides_page;
        let mut text = page.text_of(&field, held);
        if page.focus.as_ref() == Some(&field) {
            page.focus = None;
            ui.memory_mut(|x| x.request_focus(id));
            // the whole name is picked, ready to be typed over
            let mut st = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()))));
            st.store(ui.ctx(), id);
        }
        let resp = text_box(ui, r, id, &mut text, theme::SLD_TEXT, theme::SLD_FIELD_PAD, egui::FontFamily::Proportional, "", true, m);
        page.typed(&resp, field, text);
    }

    fn slides_deck_tab(&mut self, ui: &mut egui::Ui, d: &Deck, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        lab(ui, words::DECK_NAME, m);
        self.slides_field(ui, Field::DeckName(d.id.clone()), &d.name, "Deck name", m, rects);
        ui.add_space(theme::SLD_SIDE_GAP);
        cap(ui, words::COLOURS, m);
        let mut looks: Vec<Look> = Look::built_in().to_vec();
        if !looks.contains(&d.look) {
            looks.push(d.look.clone());
        }
        let r = row(ui, theme::SLD_SWATCH);
        let mut x = r.left();
        for l in &looks {
            let b = egui::Rect::from_min_size(egui::pos2(x, r.top()), egui::Vec2::splat(theme::SLD_SWATCH));
            x = b.right() + theme::SLD_SWATCH_GAP;
            let resp = ui.interact(b, ui.scope_id().with(("slides_look", &l.name)), egui::Sense::click()).on_hover_text(&l.name).on_hover_cursor(egui::CursorIcon::PointingHand);
            let on = *l == d.look;
            let ring = if on { egui::Stroke::new(theme::SLD_EDGE_SEL, c.accent) } else { theme::line(c.border) };
            ui.painter().rect(b, theme::SLD_SWATCH_RADIUS, theme::slide_ink(l.main()), egui::Stroke::new(theme::SLD_EDGE_SEL, c.surface), egui::StrokeKind::Inside);
            ui.painter().rect_stroke(b, theme::SLD_SWATCH_RADIUS, ring, egui::StrokeKind::Outside);
            rects.push((format!("Colours {}", l.name), b));
            if resp.clicked() && !on {
                acts.push(Act::Colours(l.clone()));
            }
        }
        let x = x - theme::SLD_SWATCH_GAP + theme::SLD_SWATCH_NAME_GAP;
        let g = galley(ui, &d.look.name, theme::SLD_TEXT, egui::FontFamily::Proportional, c.text, Some(r.right() - x));
        ui.painter().galley(egui::pos2(x, r.center().y - g.size().y * theme::HALF), g, c.text);
        ui.add_space(theme::SLD_TICK_GAP);
        if wide_button(ui, words::THEME_FILE, m, rects) {
            acts.push(Act::ThemeFile);
        }
        ui.add_space(theme::SLD_SIDE_GAP);
        lab(ui, words::COVER, m);
        if let Some(i) = seg_row(ui, "slides_cover", &[(words::COVERS[0], d.cover == Cover::Colour), (words::COVERS[1], d.cover == Cover::White)], m, rects) {
            acts.push(Act::Cover(if i == 0 { Cover::Colour } else { Cover::White }));
        }
        ui.add_space(theme::SLD_SIDE_GAP);
        lab(ui, words::FONT, m);
        let mut fonts: Vec<(String, String)> = deck::FONTS.iter().map(|f| (f.to_string(), f.to_string())).collect();
        if !fonts.iter().any(|(f, _)| *f == d.font) {
            fonts.push((d.font.clone(), d.font.clone()));
        }
        let r = row(ui, input_h(theme::SLD_TEXT, theme::SLD_FIELD_PAD));
        rects.push(("Font".into(), r));
        if let Some(f) = super::visuals::select(ui, "slides_font", r, &d.font, &fonts, &d.font, theme::SLD_TEXT, theme::SLD_FIELD_PAD, None, m) {
            acts.push(Act::Font(f));
        }
        ui.add_space(theme::SLD_LAB_GAP);
        small(ui, words::FONT_NOTE, m);
        ui.add_space(theme::SLD_SIDE_GAP);
        cap(ui, words::EVERY, m);
        for (label, on, act) in [(words::LOGO, d.show_logo, Act::ShowLogo(!d.show_logo)), (words::AS_OF, d.as_of, Act::ShowDate(!d.as_of)), (words::NUMBER, d.number, Act::ShowNumber(!d.number))] {
            if tick(ui, label, label, on, m, rects) {
                acts.push(act);
            }
            ui.add_space(theme::SLD_TICK_GAP);
        }
        lab(ui, words::FOOTER, m);
        self.slides_field(ui, Field::Footer(d.id.clone()), &d.footer, "Footer words", m, rects);
    }
}

/// A `pv-seg` on a row of its own.
pub(crate) fn seg_row(ui: &mut egui::Ui, id: &str, items: &[(&str, bool)], m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> Option<usize> {
    let labels: Vec<&str> = items.iter().map(|(l, _)| *l).collect();
    let r = row(ui, seg_height());
    let r = egui::Rect::from_min_size(r.min, egui::vec2(seg_width(ui, &labels), r.height()));
    rects.push((id.to_string(), r));
    // where each button stands, for the tests
    let mut x = r.left();
    for l in &labels {
        let w = seg_width(ui, &[l]);
        rects.push((l.to_string(), egui::Rect::from_min_size(egui::pos2(x, r.top()), egui::vec2(w, r.height()))));
        x += w;
    }
    seg(ui, id, r, items, "", &m.c)
}

/// `mono text-[10px] px-1.5 py-0.5 rounded pv-bg-accent-soft`, wrapping. Returns the measure clicked.
fn chips(ui: &mut egui::Ui, names: &[String], m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> Option<String> {
    let w = ui.available_width();
    let h = line_h(theme::SLD_CHIP_TEXT) + 2.0 * theme::SLD_CHIP_PAD.y;
    let (mut x, mut y) = (0.0_f32, 0.0_f32);
    let mut placed = Vec::new();
    for n in names {
        let g = galley(ui, &format!("{{{{{n}}}}}"), theme::SLD_CHIP_TEXT, mono(), m.c.text, Some(w - 2.0 * theme::SLD_CHIP_PAD.x));
        let cw = g.size().x + 2.0 * theme::SLD_CHIP_PAD.x;
        if x > 0.0 && x + cw > w {
            (x, y) = (0.0, y + h + theme::SLD_CHIP_GAP);
        }
        placed.push((n, g, egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(cw, h))));
        x += cw + theme::SLD_CHIP_GAP;
    }
    let all = row(ui, y + h);
    let mut hit = None;
    for (n, g, r) in placed {
        let r = r.translate(all.min.to_vec2());
        let resp = ui.interact(r, ui.scope_id().with(("slides_chip", n)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.painter().rect_filled(r, theme::SLD_CHIP_RADIUS, m.c.accent_soft);
        ui.painter().galley(r.min + theme::SLD_CHIP_PAD, g, m.c.text);
        rects.push((format!("Live {n}"), r));
        if resp.clicked() {
            hit = Some(n.clone());
        }
    }
    hit
}
