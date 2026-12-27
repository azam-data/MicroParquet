//! The gallery's "Whole pages" tab: four figures and the designs under them, as one page of the dashboard.

use super::gallery::{bar, boxed_full, found, Full, GalleryUi, Room};
use super::gallery_parts::{cards, note, paint, text, words as parts, Caption, Pic};
use super::visuals::select;
use crate::app::MicroParquetApp;
use crate::ui::theme;
use eframe::egui;
use micro_parquet::designs::gallery::{self, TableIn};
use micro_parquet::designs::picture::{self, Shown};
use micro_parquet::designs::{self, DesignUse, LookKind, Page};

pub mod words {
    pub const NOTE: &str = "A page takes its columns from all the tables in the project. Where no table fits, the place stays empty and says what it needs. Click a chart on the page later to change its columns.";
    pub const NOTHING: &str = "None of your tables can fill this page yet. Open a table with the columns it needs first.";
    pub const NO_TABLES: &str = "Open a table first. The picture shows made-up numbers.";
}

/// The page picked in the list.
fn page_of(g: &GalleryUi) -> Option<&'static Page> {
    designs::pages().iter().find(|p| p.id == g.page)
}

/// The first of the tables that can fill the design, with its columns; one whose numbers can't be worked out only when no other can.
fn place(ctx: &egui::Context, g: &mut GalleryUi, tables: &[TableIn], id: &str) -> Result<(TableIn, DesignUse), Vec<String>> {
    let Some(d) = designs::find(id) else { return Err(Vec::new()) };
    let mut lack: Option<Vec<String>> = None;
    let mut faulty = None;
    for t in tables {
        match g.work.fit(ctx, t, d) {
            Some(Ok(u)) => {
                let u = DesignUse { look: g.base.look, ..u };
                if !matches!(g.work.on_table(ctx, t, &u), Some(Err(_))) {
                    return Ok((t.clone(), u));
                }
                faulty.get_or_insert((t.clone(), u));
            }
            Some(Err(e)) if lack.as_ref().is_none_or(|l| e.len() < l.len()) => lack = Some(e),
            _ => {}
        }
    }
    faulty.ok_or(lack.unwrap_or_default())
}

impl MicroParquetApp {
    pub(super) fn page_off(&self, ctx: &egui::Context, g: &mut GalleryUi) -> Option<String> {
        let page = page_of(g)?;
        let tables = self.gallery_tables();
        let any = page.tiles.iter().map(|t| &t.design).chain(&page.figures).any(|d| place(ctx, g, &tables, d).is_ok());
        (!any).then(|| if tables.is_empty() { words::NO_TABLES } else { words::NOTHING }.to_string())
    }

    pub(super) fn gallery_pages(&mut self, l: &mut egui::Ui, r: &mut egui::Ui, g: &mut GalleryUi, room: &mut Room) {
        let m = room.m;
        let mut search = std::mem::take(&mut g.search);
        bar(l, &mut search, room, |ui, _| {
            let say = "4 figures and 4 designs on one dashboard page";
            let t = text(ui, say, theme::DG_NOTE, egui::FontFamily::Proportional, m.c.muted, f32::INFINITY, theme::DG_LINE);
            let h = theme::DG_FIELD_TEXT * theme::DG_LINE + 2.0 * theme::DG_SEARCH_PAD.y + 2.0;
            let (at, _) = ui.allocate_exact_size(egui::vec2(t.size().x, h), egui::Sense::hover());
            ui.painter().galley(egui::pos2(at.left(), at.center().y - t.size().y * 0.5), t, m.c.muted);
        });
        g.search = search;
        let list: Vec<&'static Page> = designs::pages().iter().filter(|p| found(&g.search, &[p.name(), p.ask()])).collect();
        let caps: Vec<Caption> = list.iter().map(|p| Caption { name: p.name().into(), line: p.ask().into(), needs: String::new() }).collect();
        let on = list.iter().position(|p| p.id == g.page);
        let mut clicked = super::gallery_parts::Clicked::default();
        egui::ScrollArea::vertical().id_salt(("dg_pages", g.opened)).auto_shrink([false, false]).show(l, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.add_space(theme::DG_LIST_TOP);
            if list.is_empty() {
                note(ui, super::gallery_designs::words::NONE, m);
            }
            let ctx = ui.ctx().clone();
            clicked = cards(ui, 2, &Pic { shape: theme::DG_PIC_PAGE, pad: egui::epaint::MarginF32::ZERO }, &caps, on, m, &mut room.rects, &mut |ui, i, r| {
                let shown = shown_samples(&ctx, g, list[i]);
                paint(ui, r, || picture::page(list[i], r, r.size(), LookKind::App, m.dark, true, &|id| shown.iter().find(|(k, _)| k == id).map(|(_, s)| Shown { drawing: s.drawing.clone(), faint: false })));
            });
            ui.add_space(theme::DG_SIDE - theme::DG_GAP);
        });
        if let Some(i) = clicked.one {
            g.page = list[i].id.clone();
            g.message = None;
            if clicked.twice && !self.shell6.mode.is_read_only() && self.page_off(l.ctx(), g).is_none() {
                room.acts.push(super::gallery::Do::AddPage);
            }
        }
        self.page_side(r, g, room);
    }

    fn page_side(&mut self, ui: &mut egui::Ui, g: &mut GalleryUi, room: &mut Room) {
        let m = room.m;
        let Some(page) = page_of(g) else { return };
        let tables = self.gallery_tables();
        egui::ScrollArea::vertical().id_salt(("dg_page", g.opened)).auto_shrink([false, false]).show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin::symmetric(theme::DG_RIGHT_PAD.x as i8, theme::DG_RIGHT_PAD.y as i8)).show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                let w = ui.available_width();
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, w * picture::LARGE.y / picture::LARGE.x), egui::Sense::hover());
                room.rects.push(("Page picture".into(), r));
                self.gallery_page_picture(ui, r, g, false);
                ui.painter().rect_stroke(r, egui::epaint::CornerRadiusF32::same(theme::DG_CARD_RADIUS), theme::line(m.c.border), egui::StrokeKind::Inside);
                if boxed_full(ui, r, room) {
                    g.full = Some(Full::Page);
                }
                ui.add_space(theme::DG_RIGHT_GAP);
                self.page_uses(ui, g, page, &tables, room);
                ui.add_space(theme::DG_RIGHT_GAP);
                look_field(ui, g, room);
                ui.add_space(theme::DG_RIGHT_GAP);
                note(ui, if tables.is_empty() { words::NO_TABLES } else { words::NOTE }, m);
            });
        });
    }

    /// `.dg-uses`: each design of the page with the table and columns it takes, or what it needs.
    fn page_uses(&mut self, ui: &mut egui::Ui, g: &mut GalleryUi, page: &'static Page, tables: &[TableIn], room: &mut Room) {
        let m = room.m;
        let n = page.tiles.len().max(1) as f32;
        let w = (ui.available_width() - (n - 1.0) * theme::DG_USE_GAP) / n;
        let inner = w - 2.0 * theme::DG_USE_PAD.x;
        let mut parts = Vec::new();
        for t in &page.tiles {
            let Some(d) = designs::find(&t.design) else { continue };
            let (say, ink) = match place(ui.ctx(), g, tables, &t.design) {
                Ok((t, u)) if matches!(g.work.on_table(ui.ctx(), &t, &u), Some(Err(_))) => (format!("{}: {}", t.title, g.work.on_table(ui.ctx(), &t, &u).and_then(Result::err).unwrap_or_default()), m.c.warn),
                Ok((t, u)) => (format!("{}: {}", t.title, u.picks.iter().map(|p| p.column.as_str()).collect::<Vec<_>>().join(", ")), m.c.muted),
                Err(l) if l.is_empty() => (String::new(), m.c.muted),
                Err(l) => (format!("Needs {}", l.join(" and ")), m.c.warn),
            };
            parts.push((text(ui, d.name(), theme::DG_USE_NAME, theme::family_semibold(), m.c.text, inner, theme::DG_LINE), text(ui, &say, theme::DG_NOTE, egui::FontFamily::Proportional, ink, inner, theme::DG_LINE)));
        }
        let h = parts.iter().map(|(a, b)| a.size().y + b.size().y).fold(0.0, f32::max) + 2.0 * theme::DG_USE_PAD.y;
        let (area, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
        for (i, (a, b)) in parts.into_iter().enumerate() {
            let r = egui::Rect::from_min_size(area.min + egui::vec2(i as f32 * (w + theme::DG_USE_GAP), 0.0), egui::vec2(w, h));
            ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::DG_WARN_RADIUS), m.c.surface, theme::line(m.c.border), egui::StrokeKind::Inside);
            let at = r.min + theme::DG_USE_PAD;
            let under = at + egui::vec2(0.0, a.size().y);
            ui.painter().galley(at, a, m.c.text);
            ui.painter().galley(under, b, m.c.muted);
        }
    }

    /// The page in `rect` with the user's numbers; a design no table fills shows the sample's, pale.
    pub(super) fn gallery_page_picture(&mut self, ui: &egui::Ui, rect: egui::Rect, g: &mut GalleryUi, full: bool) {
        let Some(page) = page_of(g) else { return };
        let ctx = ui.ctx().clone();
        let tables = self.gallery_tables();
        let mut shown: Vec<(String, Shown)> = Vec::new();
        let mut waiting = false;
        for id in page.tiles.iter().map(|t| &t.design).chain(&page.figures) {
            let mine = match place(&ctx, g, &tables, id) {
                Ok((t, u)) => {
                    let d = g.work.on_table(&ctx, &t, &u);
                    waiting |= d.is_none();
                    d.and_then(Result::ok).map(|drawing| Shown { drawing, faint: false })
                }
                Err(_) => designs::find(id).and_then(|d| g.work.sample(&ctx, d)).and_then(Result::ok).map(|drawing| Shown { drawing, faint: !tables.is_empty() }),
            };
            if let Some(s) = mine {
                shown.push((id.clone(), s));
            }
        }
        let (dark, look) = (self.dark_mode, g.base.look);
        let size = if full { rect.size() } else { picture::LARGE };
        paint(ui, rect, || picture::page(page, rect, size, look, dark, false, &|id| shown.iter().find(|(k, _)| k == id).map(|(_, s)| Shown { drawing: s.drawing.clone(), faint: s.faint })));
        if waiting {
            let c = super::shell_colours(dark);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, parts::DRAWING, egui::FontId::proportional(theme::DG_FIELD_TEXT), c.muted);
        }
    }

    /// "Add as a dashboard page".
    pub(super) fn gallery_add_page(&mut self, ctx: &egui::Context) -> Result<(), String> {
        let mut g = std::mem::take(&mut self.shell6.gallery);
        let page = page_of(&g);
        let tables = self.gallery_tables();
        let look = g.base.look;
        let mut places: Vec<(String, (DesignUse, String))> = Vec::new();
        for id in page.iter().flat_map(|p| p.tiles.iter().map(|t| &t.design).chain(&p.figures)) {
            if let Ok((t, u)) = place(ctx, &mut g, &tables, id) {
                places.push((id.clone(), (u, self.model_ensure_key(t.tab))));
            }
        }
        self.shell6.gallery = g;
        let page = page.ok_or(words::NOTHING)?;
        if places.is_empty() {
            return Err(words::NOTHING.to_string());
        }
        self.add_design_page(page, look, &|id| places.iter().find(|(k, _)| k == id).map(|(_, p)| p.clone()))
    }

    /// Adds the page after the dashboard's last one and opens it.
    fn add_design_page(&mut self, page: &Page, look: LookKind, place: &dyn Fn(&str) -> Option<(DesignUse, String)>) -> Result<(), String> {
        if self.shell6.mode.is_read_only() {
            return Err(super::visuals::words::READ_ONLY.to_string());
        }
        let prev = self.project.dashboard.clone();
        let mut dash = prev.clone().unwrap_or_default();
        let pages: Vec<String> = dash.pages.iter().map(|p| p.id.clone()).collect();
        let mut items: Vec<String> = dash.pages.iter().flat_map(|p| p.items.iter().map(|i| i.id.clone())).collect();
        let id = self.dashboard_ui.fresh_id("p", &pages);
        let mut next = || {
            let n = self.dashboard_ui.fresh_id("i", &items);
            items.push(n.clone());
            n
        };
        // a second page of the same design gets a number
        let taken = |t: &str| dash.pages.iter().any(|p| p.title == t);
        let title = (1..).map(|n| if n == 1 { page.name().to_string() } else { format!("{} ({n})", page.name()) }).find(|t| !taken(t)).unwrap_or_default();
        let new = gallery::dash_page(page, &id, &title, look, place, &mut next);
        dash.pages.push(new);
        self.dashboard_ui.page = dash.pages.len() - 1;
        self.dashboard_ui.selected = None;
        self.project.active = true;
        self.project.dashboard = Some(dash);
        self.apply_dashboard_change(format!("Add the page '{title}'"), &prev.unwrap_or_default());
        self.dashboard_ui.last_tick_fp = None;
        self.project.dirty = true;
        self.activate_panel6(micro_parquet::shell6::Panel6::DashboardStudio);
        self.status_message = format!("{title} added as a new page.");
        Ok(())
    }
}

fn shown_samples(ctx: &egui::Context, g: &mut GalleryUi, page: &Page) -> Vec<(String, Shown)> {
    let ids = page.tiles.iter().map(|t| &t.design).chain(&page.figures);
    ids.filter_map(|id| Some((id.clone(), Shown { drawing: g.work.sample(ctx, designs::find(id)?)?.ok()?, faint: false }))).collect()
}

/// The page's look, as the designs' pickers draw it.
fn look_field(ui: &mut egui::Ui, g: &mut GalleryUi, room: &mut Room) {
    let m = room.m;
    let h = theme::DG_FIELD_TEXT * theme::DG_LINE + 2.0 * theme::DG_SELECT_PAD.y + 2.0;
    let top = theme::DG_FORM_LABEL * theme::DG_LINE + theme::DG_FORM_LABEL_GAP;
    let (r, _) = ui.allocate_exact_size(egui::vec2(theme::DG_FORM_MAX, top + h), egui::Sense::hover());
    let t = text(ui, parts::LOOK, theme::DG_FORM_LABEL, theme::family_semibold(), m.c.text2, r.width(), theme::DG_LINE);
    ui.painter().galley(r.min, t, m.c.text2);
    let b = egui::Rect::from_min_max(r.min + egui::vec2(0.0, top), r.max);
    room.rects.push((format!("Pick {}", parts::LOOK), b));
    let items = [LookKind::App, LookKind::RoyalBlue].map(|l| (l, l.label().to_string()));
    if let Some(l) = select(ui, "dg page look", b, g.base.look.label(), &items, &g.base.look, theme::DG_FIELD_TEXT, theme::DG_SELECT_PAD, None, m) {
        g.base.look = l;
    }
}
