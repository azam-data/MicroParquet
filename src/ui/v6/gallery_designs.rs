//! The gallery's "Designs" tab: the designs as cards, those that fit the user's table first, and the one that is picked with the user's
//! own numbers and its columns to change.

use super::gallery::{bar, found, small, Full, GalleryUi, Replaces, Room};
use super::gallery_parts::{cards, credit, note, paint, paper, text, words as parts, Caption, Pic, Pickers};
use super::model::{button, button_size, Look};
use super::visuals::select;
use crate::app::MicroParquetApp;
use crate::ui::theme;
use eframe::egui;
use micro_parquet::designs::fit::{pick_with, Profile};
use micro_parquet::designs::gallery::{self, as_chart, Mine, TableIn};
use micro_parquet::designs::{self, picture, Design, DesignUse, LookKind};
use micro_parquet::treat_as::Roles;
use std::sync::Arc;

pub mod words {
    pub const ALL: &str = "All";
    pub const MINE: &str = "Mine";
    pub const YOUR_TABLE: &str = "Your table";
    pub const EVERY_TABLE: &str = "All in the project";
    pub const ONLY_FITS: &str = "Only what fits it";
    pub const NONE: &str = "No design matches.";
    pub const NO_MINE: &str = "You have not saved a design yet. Add a design to Visuals, then press Save as my design there.";
    pub const SAVED: &str = "Saved by you";
    pub const PICKED: &str = "Change any column and the picture follows.";
    pub const READING: &str = "Reading your table\u{2026}";
    pub const NO_TABLE: &str = "Open a table first. The picture shows made-up numbers.";
    pub const DELETE: &str = "Delete from my designs";
}

/// A design standing on a table of the user's.
pub(super) struct Standing {
    pub table: TableIn,
    pub profile: Arc<Profile>,
    pub roles: Roles,
    pub design: DesignUse,
}

pub(super) enum Stand {
    Reading,
    On(Box<Standing>),
    /// What the tables lack.
    Not(Vec<String>),
}

fn joined(what: &[String]) -> String {
    match what {
        [] => String::new(),
        [one] => one.clone(),
        [a, b, ..] => format!("{a} and {b}"),
    }
}

impl MicroParquetApp {
    /// The project's tables, the open one first.
    pub(super) fn gallery_tables(&self) -> Vec<TableIn> {
        let mut t = self.design_tables();
        let first = self.tabs.get(self.active_tab).filter(|_| self.design_table(self.active_tab).is_some()).or_else(|| self.table_to_start_from().and_then(|i| self.tabs.get(i))).map(|t| t.id);
        t.sort_by_key(|x| Some(x.tab) != first);
        t
    }

    /// What `d` stands on: the first of `tables` that holds its columns, with `base`'s picks kept.
    fn stand(&self, ctx: &egui::Context, g: &mut GalleryUi, d: &'static Design, base: &DesignUse, tables: &[TableIn]) -> Stand {
        let mut lack: Option<Vec<String>> = None;
        for t in tables {
            let Some(p) = g.work.profile(ctx, t) else { return Stand::Reading };
            let found = match &p {
                Err(e) => Err(vec![e.clone()]),
                Ok(p) => pick_with(d, p, &t.roles(), base),
            };
            match (found, p) {
                (Ok(design), Ok(profile)) => return Stand::On(Box::new(Standing { table: t.clone(), profile, roles: t.roles(), design })),
                (Err(e), _) if lack.as_ref().is_none_or(|l| e.len() < l.len()) => lack = Some(e),
                _ => {}
            }
        }
        Stand::Not(lack.unwrap_or_default())
    }

    /// The design on show and what it stands on.
    pub(super) fn design_on_show(&self, ctx: &egui::Context, g: &mut GalleryUi) -> Option<(&'static Design, Stand)> {
        let d = designs::find(&g.base.id)?;
        let mut tables = self.gallery_tables();
        if let Some(id) = g.on.or(g.table) {
            tables.retain(|t| t.tab == id);
        }
        let base = g.base.clone();
        Some((d, self.stand(ctx, g, d, &base, &tables)))
    }

    /// Why the design on show can't be added.
    pub(super) fn design_off(&self, ctx: &egui::Context, g: &mut GalleryUi) -> Option<String> {
        match self.design_on_show(ctx, g) {
            Some((_, Stand::On(s))) => match g.work.on_table(ctx, &s.table, &s.design) {
                Some(Ok(_)) => None,
                Some(Err(e)) => Some(e),
                None => Some(parts::DRAWING.to_string()),
            },
            Some((_, Stand::Not(l))) if !l.is_empty() => Some(format!("It needs {}.", joined(&l))),
            Some((_, Stand::Reading)) => Some(words::READING.to_string()),
            _ => Some(super::visuals::words::NEED_TABLE.to_string()),
        }
    }

    pub(super) fn gallery_designs(&mut self, l: &mut egui::Ui, r: &mut egui::Ui, g: &mut GalleryUi, room: &mut Room) {
        let tables = self.gallery_tables();
        if g.table.is_some_and(|id| !tables.iter().any(|t| t.tab == id)) {
            g.table = None;
        }
        self.designs_list(l, g, room, &tables);
        self.design_paper(r, g, room, &tables);
    }

    fn designs_list(&mut self, ui: &mut egui::Ui, g: &mut GalleryUi, room: &mut Room, tables: &[TableIn]) {
        let m = room.m;
        let mut search = std::mem::take(&mut g.search);
        bar(ui, &mut search, room, |ui, room| {
            let label = |ui: &mut egui::Ui, s: &str| {
                let t = text(ui, s, theme::DG_LABEL, egui::FontFamily::Proportional, m.c.text2, f32::INFINITY, theme::DG_LINE);
                let h = theme::DG_FIELD_TEXT * theme::DG_LINE + 2.0 * theme::DG_SEARCH_PAD.y + 2.0;
                let (r, resp) = ui.allocate_exact_size(egui::vec2(t.size().x, h), egui::Sense::click());
                ui.painter().galley(egui::pos2(r.left(), r.center().y - t.size().y * 0.5), t, m.c.text2);
                (h, resp)
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::DG_LABEL_GAP;
                let (h, _) = label(ui, words::YOUR_TABLE);
                let (r, _) = ui.allocate_exact_size(egui::vec2(theme::DG_TABLE_W, h), egui::Sense::hover());
                room.rects.push((words::YOUR_TABLE.into(), r));
                let mut items: Vec<(Option<u64>, String)> = vec![(None, words::EVERY_TABLE.to_string())];
                items.extend(tables.iter().map(|t| (Some(t.tab), t.title.clone())));
                let shown = items.iter().find(|(v, _)| *v == g.table).map(|(_, l)| l.clone()).unwrap_or_default();
                if let Some(v) = select(ui, "dg table", r, &shown, &items, &g.table, theme::DG_FIELD_TEXT, theme::DG_SELECT_PAD, None, m) {
                    self.pick_table(ui.ctx(), g, v);
                }
            });
            // on the next line where it has no room: a part that is wider than the list widens the cards with it
            let word = text(ui, words::ONLY_FITS, theme::DG_LABEL, egui::FontFamily::Proportional, m.c.text2, f32::INFINITY, theme::DG_LINE).size().x;
            if ui.available_size_before_wrap().x < theme::CHECK_BOX + theme::CHECK_GAP + word.ceil() {
                ui.end_row();
            }
            ui.horizontal(|ui| {
                let b = crate::ui::kit::controls::checkbox(ui, &mut g.only_fits, egui::RichText::new(words::ONLY_FITS).size(theme::DG_LABEL).color(m.c.text2));
                room.rects.push((words::ONLY_FITS.into(), b.rect));
            });
        });
        g.search = search;

        let mine: Vec<Mine> = g.mine().to_vec();
        let mut topics: Vec<&str> = vec![words::ALL];
        for d in designs::all() {
            if !topics.contains(&d.topic()) {
                topics.push(d.topic());
            }
        }
        topics.push(words::MINE);
        if !topics.contains(&g.topic.as_str()) {
            g.topic = words::ALL.to_string();
        }
        self.chips(ui, &topics, g, room);

        // the user's own first, then the designs that fit, then the rest
        enum Card {
            Mine(Mine),
            Of(&'static Design),
        }
        let looked: Vec<TableIn> = tables.iter().filter(|t| g.table.is_none_or(|id| t.tab == id)).cloned().collect();
        let mut list: Vec<(Card, Caption)> = Vec::new();
        if g.topic == words::ALL || g.topic == words::MINE {
            for x in mine.iter().filter(|x| found(&g.search, &[&x.name])) {
                list.push((Card::Mine(x.clone()), Caption { name: x.name.clone(), line: words::SAVED.into(), needs: String::new() }));
            }
        }
        let mut late = Vec::new();
        for d in designs::all().iter().filter(|d| (g.topic == words::ALL || g.topic == d.topic()) && found(&g.search, &[d.name(), d.ask(), d.topic()])) {
            let mut fits = looked.is_empty();
            let mut lack: Option<Vec<String>> = None;
            for t in &looked {
                match g.work.fit(ui.ctx(), t, d) {
                    // not known yet: it keeps its place
                    None | Some(Ok(_)) => {
                        fits = true;
                        break;
                    }
                    Some(Err(e)) if lack.as_ref().is_none_or(|l| e.len() < l.len()) => lack = Some(e),
                    Some(Err(_)) => {}
                }
            }
            let mut cap = Caption { name: d.name().into(), line: d.ask().into(), needs: String::new() };
            if fits {
                list.push((Card::Of(d), cap));
            } else if !g.only_fits {
                cap.needs = format!("Needs {}", joined(&lack.unwrap_or_default()));
                late.push((Card::Of(d), cap));
            }
        }
        list.append(&mut late);
        let on = list.iter().position(|(c, _)| match c {
            Card::Mine(x) => g.mine_on.as_ref() == Some(&x.file),
            Card::Of(d) => g.mine_on.is_none() && d.id == g.base.id,
        });
        let caps: Vec<Caption> = list.iter().map(|(_, c)| c.clone()).collect();
        let dark = m.dark;
        let mut clicked = super::gallery_parts::Clicked::default();
        egui::ScrollArea::vertical().id_salt(("dg_designs", g.opened)).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.add_space(theme::DG_LIST_TOP);
            if list.is_empty() {
                note(ui, if g.topic == words::MINE && mine.is_empty() { words::NO_MINE } else { words::NONE }, m);
            }
            let ctx = ui.ctx().clone();
            clicked = cards(ui, 2, &Pic { shape: theme::DG_PIC, pad: theme::DG_PIC_PAD }, &caps, on, m, &mut room.rects, &mut |ui, i, r| {
                let (d, look) = match &list[i].0 {
                    Card::Mine(x) => (designs::find(&x.design.id), x.design.look),
                    Card::Of(d) => (Some(*d), LookKind::App),
                };
                let Some(Some(Ok(pic))) = d.map(|d| g.work.sample(&ctx, d)) else { return };
                let faint = !caps[i].needs.is_empty();
                paint(ui, r, || {
                    let mut l = if look == pic.look { pic.small(r, dark) } else { pic.in_look(look).small(r, dark) };
                    if faint {
                        picture::fade(&mut l, m.c.surface);
                    }
                    l
                });
            });
            ui.add_space(theme::DG_SIDE - theme::DG_GAP);
        });
        if let Some(i) = clicked.one {
            g.message = None;
            // a design that is being changed stays on its table
            g.on = g.on.filter(|_| g.replaces.is_some());
            match &list[i].0 {
                Card::Mine(x) => {
                    g.base = x.design.clone();
                    g.mine_on = Some(x.file.clone());
                }
                Card::Of(d) => {
                    if g.mine_on.is_some() || g.base.id != d.id {
                        g.base = DesignUse { id: d.id.clone(), look: g.base.look, ..Default::default() };
                    }
                    g.mine_on = None;
                }
            }
            if clicked.twice && self.design_off(ui.ctx(), g).is_none() && !self.shell6.mode.is_read_only() {
                room.acts.push(super::gallery::Do::ToVisuals);
            }
        }
    }

    /// Another table: the design on show stays when the table can fill it, else the first one that it can.
    fn pick_table(&self, ctx: &egui::Context, g: &mut GalleryUi, table: Option<u64>) {
        g.table = table;
        g.on = None;
        g.base = DesignUse { id: g.base.id.clone(), look: g.base.look, ..Default::default() };
        g.mine_on = None;
        let Some(t) = self.design_tables().into_iter().find(|t| Some(t.tab) == table) else { return };
        if designs::find(&g.base.id).is_some_and(|d| matches!(g.work.fit(ctx, &t, d), Some(Err(_)))) {
            if let Some(d) = designs::all().iter().find(|d| matches!(g.work.fit(ctx, &t, d), Some(Ok(_)))) {
                g.base.id = d.id.clone();
            }
        }
    }

    /// `.dg-chips`: the topics.
    fn chips(&self, ui: &mut egui::Ui, topics: &[&str], g: &mut GalleryUi, room: &mut Room) {
        let c = &room.m.c;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::splat(theme::DG_CHIP_GAP);
            for t in topics {
                let on = g.topic == *t;
                let family = if on { theme::family_semibold() } else { egui::FontFamily::Proportional };
                let size = text(ui, t, theme::DG_LABEL, family.clone(), c.text2, f32::INFINITY, theme::DG_LINE).size() + 2.0 * theme::DG_CHIP_PAD + egui::Vec2::splat(2.0);
                let (r, resp) = ui.allocate_exact_size(size, egui::Sense::click());
                let ink = if on { c.accent } else if resp.hovered() { c.text } else { c.text2 };
                let edge = if on { c.accent } else if resp.hovered() { c.border_strong } else { c.border };
                ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(r.height() * 0.5), if on { c.accent_soft } else { c.surface }, theme::line(edge), egui::StrokeKind::Inside);
                let gal = text(ui, t, theme::DG_LABEL, family, ink, f32::INFINITY, theme::DG_LINE);
                ui.painter().galley(r.center() - gal.size() * 0.5, gal, ink);
                room.rects.push((format!("Topic {t}"), r));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    g.topic = t.to_string();
                }
            }
        });
        ui.add_space(theme::DG_CHIPS_BOTTOM);
    }

    /// The right side: what is wrong, the design on its paper, its pickers and a note.
    fn design_paper(&mut self, ui: &mut egui::Ui, g: &mut GalleryUi, room: &mut Room, tables: &[TableIn]) {
        let m = room.m;
        let ctx = ui.ctx().clone();
        let Some((d, stand)) = self.design_on_show(&ctx, g) else { return };
        // the user's numbers; the sample's while the table can't fill it
        let (drawn, problem) = match &stand {
            Stand::On(s) => match g.work.on_table(&ctx, &s.table, &s.design) {
                Some(Ok(p)) => (Some(p), None),
                Some(Err(e)) => (None, Some(e)),
                None => (None, None),
            },
            Stand::Reading => (None, None),
            Stand::Not(l) => {
                let why = if l.is_empty() {
                    words::NO_TABLE.to_string()
                } else {
                    let who = g.on.or(g.table).and_then(|id| tables.iter().find(|t| t.tab == id)).map_or("No table of the project".to_string(), |t| format!("\u{201c}{}\u{201d}", t.title));
                    let verb = if g.on.or(g.table).is_some() { "can\u{2019}t fill this design: it has no" } else { "can fill this design. Missing:" };
                    format!("{who} {verb} {}. The picture shows made-up numbers.", l.join(", "))
                };
                let sample = g.work.sample(&ctx, d).and_then(Result::ok).map(|p| if p.look == g.base.look { p } else { Arc::new(p.in_look(g.base.look)) });
                (sample, Some(why))
            }
        };
        let other: Vec<TableIn> = match &stand {
            Stand::Not(_) => tables.iter().filter(|t| matches!(g.work.fit(&ctx, t, d), Some(Ok(_)))).cloned().collect(),
            _ => Vec::new(),
        };
        let said = match &stand {
            Stand::On(s) => format!("Table: {}. {} {}", s.table.title, words::PICKED, credit(d)),
            _ => credit(d).to_string(),
        };
        let mut change: Option<(DesignUse, Option<u64>)> = None;
        let mut table = None;
        let mut delete = false;
        egui::ScrollArea::vertical().id_salt(("dg_paper", g.opened)).auto_shrink([false, false]).show(ui, |ui| {
            let view = ui.available_height();
            egui::Frame::new().inner_margin(egui::Margin::symmetric(theme::DG_RIGHT_PAD.x as i8, theme::DG_RIGHT_PAD.y as i8)).show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                let w = ui.available_width();
                let start = ui.cursor().top();
                if let Some(why) = &problem {
                    warning(ui, why, &other, room, &mut table);
                    ui.add_space(theme::DG_RIGHT_GAP);
                }
                let pick = match &stand {
                    Stand::On(s) => Some((Pickers { design: d, profile: &s.profile, roles: &s.roles, now: &s.design, stacked: false }, s.table.tab)),
                    _ => None,
                };
                let below = pick.as_ref().map_or(0.0, |(p, _)| p.height(w) + theme::DG_RIGHT_GAP) + theme::DG_RIGHT_GAP + theme::DG_NOTE * theme::DG_LINE * 2.0;
                let least = theme::DG_DRAWING_MIN + theme::DG_PAPER_PAD.top + theme::DG_PAPER_PAD.bottom + theme::DG_SAY * theme::DG_SAY_LINE + theme::DG_SUB * theme::DG_LINE + theme::DG_SUB_TOP + theme::DG_SUB_BOTTOM;
                let h = (view - 2.0 * theme::DG_RIGHT_PAD.y - (ui.cursor().top() - start) - below).max(least);
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
                room.rects.push(("Paper".into(), r));
                match &drawn {
                    Some(p) => {
                        if paper(ui, egui::Id::unique("dg_paper_tips"), r, p, m, true, &mut room.rects) {
                            g.full = Some(Full::Design(p.clone()));
                        }
                    }
                    None => empty_paper(ui, r, if problem.is_some() { "" } else { parts::DRAWING }, room),
                }
                ui.add_space(theme::DG_RIGHT_GAP);
                if let Some((p, tab)) = pick {
                    change = p.show(ui, m, &mut room.rects).map(|u| (u, Some(tab)));
                    ui.add_space(theme::DG_RIGHT_GAP);
                }
                note(ui, &said, m);
                if g.mine_on.is_some() {
                    ui.add_space(theme::DG_RIGHT_GAP);
                    delete = small(ui, words::DELETE, room);
                }
            });
        });
        if let Some((u, on)) = change {
            g.base = u;
            g.on = on;
            g.message = None;
        }
        if table.is_some() {
            g.table = table;
            g.on = None;
        }
        if let Some(file) = g.mine_on.clone().filter(|_| delete) {
            match gallery::forget(&g.dir(), &file) {
                Ok(()) => {
                    g.mine = None;
                    g.mine_on = None;
                }
                Err(e) => g.message = Some(format!("{e:#}")),
            }
        }
    }

    // ------------------------------------------------------------------------------------------------ adding it

    /// Puts the design on show where the button says.
    pub(super) fn gallery_design_to(&mut self, ctx: &egui::Context, dashboard: bool) -> Result<(), String> {
        let mut g = std::mem::take(&mut self.shell6.gallery);
        let on = self.design_on_show(ctx, &mut g);
        let name = g.mine_on.as_ref().and_then(|f| g.mine.as_ref()?.iter().find(|m| m.file == *f)).map(|m| m.name.clone());
        let replaces = g.replaces.clone();
        self.shell6.gallery = g;
        let Some((d, Stand::On(s))) = on else { return Err(super::visuals::words::NEED_TABLE.to_string()) };
        let mut chart = as_chart(s.design.clone(), self.model_ensure_key(s.table.tab));
        chart.title = name.unwrap_or_else(|| d.name().to_string());
        match replaces {
            Some(Replaces::Visual(id)) => self.design_change(&id, format!("Change the design to {}", chart.title), |c| {
                let id = std::mem::take(&mut c.id);
                *c = chart;
                c.id = id;
            }),
            Some(Replaces::Card(id)) => self.design_card_change(&id, chart),
            None => {
                if dashboard { self.design_to_dashboard(chart) } else { self.design_to_visuals(chart) }?;
                self.drop_blank_visual();
                Ok(())
            }
        }
    }

    /// "+ New Visual", then "More charts…": the design takes the place of the visual that asked, if nothing was put on it yet.
    fn drop_blank_visual(&mut self) {
        use micro_parquet::charts::visual::{missing, Missing};
        let Some(id) = self.shell6.visuals_page.gallery_for.take() else { return };
        if self.visual_spec(id).as_ref().and_then(missing) == Some(Missing::All) {
            if let Some(i) = self.tab_position(id) {
                self.close_tab_by_user(i);
            }
        }
    }
}

/// `.dg-warn`: what the table lacks, and the tables that have it.
fn warning(ui: &mut egui::Ui, why: &str, other: &[TableIn], room: &mut Room, table: &mut Option<u64>) {
    let m = room.m;
    let w = ui.available_width();
    let inner = w - 2.0 * theme::DG_WARN_PAD.x;
    let g = text(ui, why, theme::DG_FIELD_TEXT, egui::FontFamily::Proportional, m.c.text, inner, theme::DG_LINE);
    let labels: Vec<(String, u64)> = other.iter().take(3).map(|t| (format!("Use \u{201c}{}\u{201d}", t.title), t.tab)).collect();
    let bh = button_size(ui, "Use", true).y;
    let h = g.size().y + 2.0 * theme::DG_WARN_PAD.y + if labels.is_empty() { 0.0 } else { bh + theme::DG_LABEL_GAP };
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::DG_WARN_RADIUS), m.c.warn_soft, theme::line(m.c.warn), egui::StrokeKind::Inside);
    let y = r.top() + theme::DG_WARN_PAD.y + g.size().y + theme::DG_LABEL_GAP;
    ui.painter().galley(r.min + theme::DG_WARN_PAD, g, m.c.text);
    room.rects.push(("Warning".into(), r));
    let mut x = r.left() + theme::DG_WARN_PAD.x;
    for (label, id) in labels {
        let b = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(button_size(ui, &label, true).x.min(r.right() - theme::DG_WARN_PAD.x - x), bh));
        if b.width() < bh {
            break;
        }
        x = b.right() + theme::DG_LABEL_GAP;
        room.rects.push((label.clone(), b));
        if button(ui, b, &label, Look::Plain, true, None, m).clicked() {
            *table = Some(id);
        }
    }
}

/// The paper with nothing on it but a word.
pub(super) fn empty_paper(ui: &egui::Ui, r: egui::Rect, say: &str, room: &Room) {
    let c = &room.m.c;
    ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::DG_PAPER_RADIUS), c.surface, theme::line(c.border), egui::StrokeKind::Inside);
    let g = text(ui, say, theme::DG_FIELD_TEXT, egui::FontFamily::Proportional, c.muted, r.width(), theme::DG_LINE);
    ui.painter().galley(r.center() - g.size() * 0.5, g, c.muted);
}
