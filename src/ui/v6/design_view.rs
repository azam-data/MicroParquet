//! A design on the Visuals page: its bar, its paper, its tab and its side panel, as the approved sample draws them. The designs of a
//! project are kept among its extended charts, and every change to one goes through `design_change`, with Undo.

use super::design_work::DesignWork;
use super::gallery::{Full, Replaces};
use super::gallery_parts::{credit, note, paper, words as parts, Pickers, FULL_SIGN};
use super::model::{button, button_size, galley, Look, Mc};
use super::visuals::words as vw;
use crate::app::MicroParquetApp;
use crate::ui::dashboard_export::ExportFormat;
use crate::ui::library::VisualRef;
use crate::ui::theme;
use eframe::egui;
use micro_parquet::charts::extended::is_design;
use micro_parquet::dashboard::{DashItemKind, DashPage};
use micro_parquet::designs::draw::DesignDrawing;
use micro_parquet::designs::{self, gallery, DesignUse, LookKind};
use micro_parquet::project::SavedExtendedChart;
use micro_parquet::shell6::Panel6;
use std::sync::Arc;

pub mod words {
    pub const CHANGE: &str = "Change design\u{2026}";
    pub const SAVE_MINE: &str = "Save as my design";
    pub const RATE_NOTE: &str = "A rate is weighted by its balance. The heading is worked out from the numbers, and changes with them.";
    pub const NO_TABLE: &str = "The table of this design is closed. Open it again, or press Change design to pick another table.";
    pub const GONE: &str = "This design is not in the project any more.";
    /// A card of a whole page that no table could fill.
    pub const PICK_TABLE: &str = "Open a table that has them, then press Change design in the card's settings.";
}

/// The files a design can be written to.
const EXPORTS: [(ExportFormat, &str); 4] = [(ExportFormat::Html, "HTML (interactive)"), (ExportFormat::Pptx, "PowerPoint (.pptx)"), (ExportFormat::Pdf, "PDF"), (ExportFormat::Excel, "Excel")];

enum Act {
    Change,
    SaveMine,
    Full(Arc<DesignDrawing>),
    Export(ExportFormat),
    ToDashboard,
    ToReport,
    ToSlides,
    Edit(DesignUse),
}

/// What a design needs that its table does not have, for a card with no table.
pub(crate) fn needs_of(u: &DesignUse) -> String {
    let Ok(d) = u.design() else { return u.design().err().unwrap_or_default() };
    let mut what: Vec<String> = Vec::new();
    for r in &d.roles {
        let n = designs::needs(r.kind);
        if !what.contains(&n) {
            what.push(n);
        }
    }
    format!("\u{201c}{}\u{201d} needs {}. {}", d.name(), what.join(", "), words::PICK_TABLE)
}

impl MicroParquetApp {
    /// The designs of the project, as (id, name).
    pub(crate) fn design_entries(&self) -> Vec<(String, String)> {
        self.project.extended_charts.iter().filter(|c| is_design(&c.kind)).map(|c| (c.id.clone(), c.title.clone())).collect()
    }

    /// The design the Visuals page shows, if it shows one.
    pub(crate) fn design_shown(&self) -> Option<&SavedExtendedChart> {
        let id = self.shell6.visuals_page.design.as_ref()?;
        self.project.extended_charts.iter().find(|c| is_design(&c.kind) && c.id == *id)
    }

    /// The one way a design of the project is changed; `edit` changes it, Undo brings it back.
    pub(crate) fn design_change(&mut self, id: &str, label: String, edit: impl FnOnce(&mut SavedExtendedChart)) -> Result<(), String> {
        let at = self.project.extended_charts.iter().position(|c| c.id == id && is_design(&c.kind)).ok_or(words::GONE)?;
        let mut chart = self.project.extended_charts[at].clone();
        edit(&mut chart);
        if chart == self.project.extended_charts[at] {
            return Ok(());
        }
        self.designs_edit(label, |all| all[at] = chart)
    }

    /// Changes the project's list of extended charts as one step.
    fn designs_edit(&mut self, label: String, edit: impl FnOnce(&mut Vec<SavedExtendedChart>)) -> Result<(), String> {
        if self.shell6.mode.is_read_only() {
            return Err(vw::READ_ONLY.to_string());
        }
        let mut snap = self.shell6.capture_undo_snapshot();
        snap.extended = Some(self.project.extended_charts.clone());
        self.apply(crate::ui::change::Change::pages(Panel6::Visuals, label, snap));
        edit(&mut self.project.extended_charts);
        self.project.active = true;
        self.project.dirty = true;
        Ok(())
    }

    /// Puts a design among the project's charts and opens it on the Visuals page.
    pub(super) fn design_to_visuals(&mut self, mut chart: SavedExtendedChart) -> Result<(), String> {
        let all = &self.project.extended_charts;
        let name = chart.title.clone();
        chart.title = (1..).map(|n| if n == 1 { name.clone() } else { format!("{name} ({n})") }).find(|t| !all.iter().any(|c| c.title == *t)).unwrap_or(name);
        chart.id = (1..).map(|n| format!("design_{n}")).find(|i| !all.iter().any(|c| c.id == *i)).unwrap_or_default();
        let (id, title) = (chart.id.clone(), chart.title.clone());
        self.designs_edit(format!("New design '{title}'"), |all| all.push(chart))?;
        self.shell6.visuals_page.design = Some(id);
        self.shell6.charts_abc.open = false;
        self.activate_panel6(Panel6::Visuals);
        self.status_message = format!("{title} added to Visuals.");
        Ok(())
    }

    /// Puts a design on the dashboard's open page.
    pub(crate) fn design_to_dashboard(&mut self, chart: SavedExtendedChart) -> Result<(), String> {
        if let Some(why) = chart.missing() {
            return Err(why);
        }
        let title = chart.title.clone();
        // no title of its own: the card says what the numbers say
        self.dashboard_add_kind(DashItemKind::Extended(chart), None)?;
        self.activate_panel6(Panel6::DashboardStudio);
        self.status_message = format!("{title} added to the dashboard.");
        Ok(())
    }

    /// Another design, other columns or another look on a card of the open page.
    pub(crate) fn design_card_change(&mut self, item: &str, chart: SavedExtendedChart) -> Result<(), String> {
        if self.shell6.mode.is_read_only() {
            return Err(vw::READ_ONLY.to_string());
        }
        let Some(prev) = self.project.dashboard.clone() else { return Err(words::GONE.to_string()) };
        let mut dash = prev.clone();
        let it = dash.pages.iter_mut().flat_map(|p| p.items.iter_mut()).find(|i| i.id == item).ok_or(words::GONE)?;
        let label = format!("Change the design {}", chart.title);
        it.kind = DashItemKind::Extended(chart);
        self.project.dashboard = Some(dash);
        self.apply_dashboard_change(label, &prev);
        self.dashboard_ui.last_tick_fp = None;
        self.project.dirty = true;
        Ok(())
    }

    /// The pickers of a design with a table, in a side panel. Returns the design after a change, or what there is to say.
    pub(crate) fn design_side(&mut self, ui: &mut egui::Ui, chart: &SavedExtendedChart, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> Option<DesignUse> {
        let u = chart.design.as_ref()?;
        let d = u.design().ok()?;
        let table = self.design_table_of(&chart.tab);
        let ctx = ui.ctx().clone();
        let work: &mut DesignWork = &mut self.shell6.gallery.work;
        work.take_answers();
        let mut out = None;
        match table.as_ref().map(|t| (t, work.profile(&ctx, t))) {
            None => note(ui, words::NO_TABLE, m),
            Some((_, None)) => note(ui, super::gallery_designs::words::READING, m),
            Some((_, Some(Err(e)))) => note(ui, &e, m),
            Some((t, Some(Ok(p)))) => {
                out = Pickers { design: d, profile: &p, roles: &t.roles(), now: u, stacked: true }.show(ui, m, rects);
                ui.add_space(theme::DG_FORM_GAP.y);
                note(ui, &format!("Table: {}. {} {}", t.title, words::RATE_NOTE, credit(d)), m);
            }
        }
        out
    }

    /// The Visuals page while a design is open: `bar` is its toolbar, `body` the page under it without the tab bar.
    pub(super) fn design_page(&mut self, ui: &mut egui::Ui, bar: egui::Rect, body: egui::Rect, side: Option<egui::Rect>, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) {
        let Some(chart) = self.design_shown().cloned() else { return };
        let Some(u) = chart.design.clone() else { return };
        let ctx = ui.ctx().clone();
        let table = self.design_table_of(&chart.tab);
        let work = &mut self.shell6.gallery.work;
        work.take_answers();
        let drawn = match &table {
            Some(t) => work.on_table(&ctx, t, &u),
            None => Some(Err(words::NO_TABLE.to_string())),
        };
        let mut acts: Vec<Act> = Vec::new();
        self.design_bar(ui, bar, m, drawn.as_ref().and_then(|d| d.as_ref().ok()), &mut acts, rects);
        ui.painter().rect_filled(body, 0.0, m.canvas);
        let card = body.shrink(theme::VIS_CANVAS_PAD);
        rects.push(("Design paper".into(), card));
        match &drawn {
            Some(Ok(d)) => {
                paper(ui, egui::Id::unique("design_page_tips"), card, d, m, false, rects);
            }
            other => {
                let (say, ink) = match other {
                    Some(Err(e)) => (e.as_str(), m.bad),
                    _ => (parts::DRAWING, m.c.muted),
                };
                ui.painter().rect(card, egui::epaint::CornerRadiusF32::same(theme::DG_PAPER_RADIUS), m.c.surface, theme::line(m.c.border), egui::StrokeKind::Inside);
                let g = super::gallery_parts::text(ui, say, theme::DG_FIELD_TEXT, egui::FontFamily::Proportional, ink, card.width() - theme::DG_PAPER_PAD.left - theme::DG_PAPER_PAD.right, theme::DG_LINE);
                ui.painter().galley(card.center() - g.size() * 0.5, g, ink);
            }
        }
        if let Some(side) = side {
            ui.painter().rect_filled(side, 0.0, m.c.surface);
            ui.painter().vline(side.left() + 0.5, side.y_range(), theme::line(m.c.border));
            // the scroll bar runs in the padding beside the fields
            let inner = side.shrink(theme::DG_SIDE_PAD);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(inner.min, egui::pos2(side.right(), inner.bottom()))).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(side.intersect(ui.clip_rect()));
            egui::ScrollArea::vertical().id_salt("design_side").auto_shrink([false, false]).show(&mut child, |ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                ui.set_max_width(inner.width());
                let name = u.design().map(|d| d.name()).unwrap_or(&chart.title);
                let g = galley(ui, name, theme::DG_SIDE_NAME, theme::family_semibold(), m.c.text, Some(ui.available_width()));
                let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), g.size().y + theme::DG_SIDE_NAME_GAP.x + 1.0), egui::Sense::hover());
                ui.painter().galley(r.min, g, m.c.text);
                ui.painter().hline(r.x_range(), r.bottom() - 0.5, theme::line(m.c.border));
                ui.add_space(theme::DG_SIDE_NAME_GAP.y);
                if let Some(u) = self.design_side(ui, &chart, m, rects) {
                    acts.push(Act::Edit(u));
                }
            });
        }
        for a in acts {
            if let Err(e) = self.design_act(&chart, &u, table.as_ref().map(|t| t.tab), a) {
                self.status_message = e;
            }
        }
    }

    fn design_bar(&mut self, ui: &mut egui::Ui, bar: egui::Rect, m: &Mc, drawn: Option<&Arc<DesignDrawing>>, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        ui.painter().rect_filled(bar, 0.0, c.surface);
        ui.painter().hline(bar.x_range(), bar.bottom() - 0.5, theme::line(c.border));
        let cy = bar.center().y;
        let read_only = self.shell6.mode.is_read_only().then_some(vw::READ_ONLY);
        let undrawn = drawn.is_none().then_some(parts::DRAWING);
        let mut put = |ui: &mut egui::Ui, x: f32, from_right: bool, label: &str, look: Look, off: Option<&str>| {
            let size = button_size(ui, label, true);
            let r = egui::Rect::from_min_size(egui::pos2(if from_right { x - size.x } else { x }, cy - size.y * 0.5), size);
            rects.push((label.to_string(), r));
            (r, button(ui, r, label, look, true, off, m))
        };
        let mut x = bar.left() + theme::VIS_TOOLBAR_PAD_X;
        for (label, act) in [(words::CHANGE, Act::Change), (words::SAVE_MINE, Act::SaveMine)] {
            let (r, resp) = put(ui, x, false, label, Look::Plain, read_only);
            x = r.right() + theme::VIS_TOOLBAR_GAP;
            if resp.clicked() {
                acts.push(act);
            }
        }
        let mut x = bar.right() - theme::VIS_TOOLBAR_PAD_X;
        let full = format!("{FULL_SIGN} {}", parts::FULL);
        let send = undrawn.or(read_only);
        for (label, look, off, act) in [
            (super::slides::words::SEND, Look::Plain, send, Some(Act::ToSlides)),
            (vw::TO_REPORT, Look::Plain, send, Some(Act::ToReport)),
            (vw::TO_DASHBOARD, Look::Primary, send, Some(Act::ToDashboard)),
            (vw::EXPORT, Look::Plain, undrawn, None),
            (full.as_str(), Look::Plain, undrawn, drawn.map(|d| Act::Full(d.clone()))),
        ] {
            let (r, resp) = put(ui, x, true, label, look, off);
            x = r.left() - theme::VIS_RIGHT_GAP;
            if let Some(act) = act {
                if resp.clicked() {
                    acts.push(act);
                }
                continue;
            }
            let id = ui.scope_id().with("design_export_menu");
            if resp.clicked() {
                egui::Popup::toggle_id(ui, id);
            }
            crate::ui::kit::overlays::popup_beside(id, &resp, false, egui::PopupCloseBehavior::CloseOnClick, |ui| {
                ui.set_min_width(theme::VIS_EXPORT_MENU_W);
                for (f, text) in EXPORTS {
                    if ui.add(egui::Button::new(text).frame(false)).clicked() {
                        acts.push(Act::Export(f));
                    }
                }
            });
        }
    }

    fn design_act(&mut self, chart: &SavedExtendedChart, u: &DesignUse, table: Option<u64>, a: Act) -> Result<(), String> {
        match a {
            Act::Change => self.open_gallery_for(u, table, Replaces::Visual(chart.id.clone())),
            Act::SaveMine => {
                let kept = gallery::keep(&self.shell6.gallery.dir(), &chart.title, u).map_err(|e| format!("{e:#}"))?;
                self.shell6.gallery.mine = None;
                self.status_message = format!("'{}' is saved in the gallery, under Mine.", kept.name);
            }
            Act::Full(d) => self.shell6.gallery.full = Some(Full::Design(d)),
            Act::Edit(n) => {
                let label = change_label(u, &n);
                return self.design_change(&chart.id, label, |c| c.design = Some(n));
            }
            Act::ToDashboard => return self.design_to_dashboard(chart.clone()),
            Act::ToReport => self.send_visual(&VisualRef::Extended(chart.clone()), false),
            Act::ToSlides => self.send_to_slides(DashItemKind::Extended(chart.clone()), &chart.title),
            Act::Export(f) => {
                let mut page = DashPage { id: "p1".into(), title: chart.title.clone(), layout: micro_parquet::dashboard::PageLayout::Grid { per_row: 1 }, ..Default::default() };
                page.items.push(micro_parquet::dashboard::DashItem { id: "i1".into(), kind: DashItemKind::Extended(chart.clone()), ..Default::default() });
                return self.export_one_page(page, f);
            }
        }
        Ok(())
    }

    /// Takes a design off the Visuals page. Cards and slides made from it stay.
    pub(crate) fn design_close(&mut self, id: &str) {
        let Some((_, title)) = self.design_entries().into_iter().find(|(i, _)| i == id) else { return };
        let done = self.designs_edit(format!("Delete the design '{title}'"), |all| all.retain(|c| c.id != id));
        match done {
            Ok(()) => self.status_message = format!("Deleted '{title}'. Ctrl+Z brings it back."),
            Err(e) => self.status_message = e,
        }
    }

    /// Renames a design; another chart of that name keeps its own.
    pub(crate) fn design_rename(&mut self, id: &str, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if self.project.extended_charts.iter().any(|c| c.id != id && c.title == name) {
            self.status_message = format!("The project already has a chart called '{name}'. Give this one another name.");
            return;
        }
        if let Err(e) = self.design_change(id, format!("Rename the design to '{name}'"), |c| c.title = name.to_string()) {
            self.status_message = e;
        }
    }
}

/// What the change to a design did, for Undo and the step log.
pub(crate) fn change_label(was: &DesignUse, now: &DesignUse) -> String {
    if was.look != now.look {
        return format!("Design look: {}", if now.look == LookKind::RoyalBlue { LookKind::RoyalBlue.label() } else { LookKind::App.label() });
    }
    if was.only != now.only {
        return match now.only.as_ref().filter(|o| !o.column.is_empty()) {
            Some(o) => format!("Design rows: {} is {}", o.column, o.value),
            None => "Design rows: all".to_string(),
        };
    }
    let new = now.picks.iter().find(|p| !was.picks.contains(p));
    new.map_or_else(|| "Change the design".to_string(), |p| {
        let label = now.design().ok().and_then(|d| d.role(&p.role)).map_or(p.role.clone(), |r| r.label.clone());
        format!("Design column: {label} is {}", p.column)
    })
}

impl MicroParquetApp {
    /// The designs' tabs, after the visuals' in the bar under the page: the same pill, with Rename and Delete. Returns where the next
    /// thing goes.
    pub(super) fn design_tabs(&mut self, ui: &mut egui::Ui, bar: egui::Rect, mut x: f32, m: &Mc, read_only: bool, rects: &mut Vec<(String, egui::Rect)>) -> f32 {
        let c = &m.c;
        let cy = bar.center().y;
        let shown = self.design_shown().map(|d| d.id.clone()).filter(|_| !self.shell6.charts_abc.open);
        for (id, title) in self.design_entries() {
            let on = shown.as_ref() == Some(&id);
            let family = if on { theme::family_semibold() } else { theme::family_medium() };
            let ink = if on { c.accent } else { c.text2 };
            let renaming = self.shell6.visuals_page.design_name.as_ref().is_some_and(|(i, _)| *i == id);
            let g = galley(ui, &title, theme::PIV_TAB_TEXT, family.clone(), ink, Some(theme::PIV_TAB_MAX_TEXT_W));
            let text_w = if renaming { g.size().x.max(theme::PIV_TAB_RENAME_W) } else { g.size().x };
            let close_w = if read_only || renaming { 0.0 } else { theme::PIV_TAB_GAP + theme::PIV_TAB_CLOSE };
            let r = egui::Rect::from_min_size(egui::pos2(x, cy - theme::PIV_TAB_H * 0.5), egui::vec2(text_w + 2.0 * theme::PIV_TAB_PAD_X + close_w + 2.0, theme::PIV_TAB_H));
            x = r.right() + theme::PIV_TABS_GAP;
            if x > bar.right() {
                break;
            }
            let resp = ui.interact(r, ui.scope_id().with(("design_tab", &id)), egui::Sense::click());
            let round = egui::epaint::CornerRadiusF32::same(theme::PIV_TAB_RADIUS);
            if on {
                let border = egui::Color32::from_rgba_unmultiplied(c.accent.r(), c.accent.g(), c.accent.b(), (theme::PIV_TAB_ACTIVE_BORDER_ALPHA * 255.0) as u8);
                ui.painter().rect(r, round, c.accent_soft, theme::line(border), egui::StrokeKind::Middle);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, round, c.hover);
            }
            rects.push((format!("Design {title}"), r));
            let at = egui::pos2(r.left() + theme::PIV_TAB_PAD_X + 1.0, cy - g.size().y * 0.5);
            if renaming {
                self.design_name_box(ui, egui::Rect::from_min_size(at, egui::vec2(text_w, g.size().y)), &id, egui::FontId::new(theme::PIV_TAB_TEXT, family), ink);
                continue;
            }
            ui.painter().galley(at, g, ink);
            if close_w > 0.0 {
                let cr = egui::Rect::from_center_size(egui::pos2(r.right() - theme::PIV_TAB_PAD_X - theme::PIV_TAB_CLOSE * 0.5 - 1.0, cy), egui::Vec2::splat(theme::PIV_TAB_CLOSE + 4.0));
                let close = ui.interact(cr, ui.scope_id().with(("design_tab_x", &id)), egui::Sense::click());
                ui.painter().text(cr.center(), egui::Align2::CENTER_CENTER, theme::ph::X, egui::FontId::proportional(theme::PIV_TAB_CLOSE), ink.gamma_multiply(if close.hovered() { 1.0 } else { 0.6 }));
                rects.push((format!("Close design {title}"), cr));
                if close.clicked() {
                    self.design_close(&id);
                    continue;
                }
            }
            let resp = resp.on_hover_text(format!("{title}\n{}", super::page_tabs::words::TIP));
            let menu = super::page_tabs::tab_menu(&resp, !read_only, &[]);
            if menu == Some(super::page_tabs::TabMenuPick::Delete) {
                self.design_close(&id);
            } else if menu == Some(super::page_tabs::TabMenuPick::Rename) || (resp.double_clicked() && !read_only) {
                self.shell6.visuals_page.design_name = Some((id.clone(), title));
                self.shell6.visuals_page.design = Some(id);
            } else if resp.clicked() {
                self.shell6.visuals_page.design = Some(id);
                self.shell6.charts_abc.open = false;
            }
        }
        x
    }

    /// The tab's name while it is typed: Enter or a click elsewhere keeps it, Esc does not.
    fn design_name_box(&mut self, ui: &mut egui::Ui, r: egui::Rect, id: &str, font: egui::FontId, ink: egui::Color32) {
        let Some((_, name)) = &mut self.shell6.visuals_page.design_name else { return };
        let box_id = egui::Id::unique(("design_name", id));
        let resp = ui.put(r, egui::TextEdit::singleline(name).id(box_id).font(font).text_color(ink).frame(egui::Frame::NONE).margin(egui::epaint::MarginF32::ZERO).desired_width(r.width()));
        let first = ui.data(|d| d.get_temp::<bool>(box_id)).is_none();
        if first {
            resp.request_focus();
            ui.data_mut(|d| d.insert_temp(box_id, true));
        } else if resp.lost_focus() || !resp.has_focus() {
            ui.data_mut(|d| d.remove::<bool>(box_id));
            let given_up = ui.input(|i| i.key_pressed(egui::Key::Escape));
            if let Some((id, name)) = self.shell6.visuals_page.design_name.take().filter(|_| !given_up) {
                self.design_rename(&id, &name);
            }
        }
    }
}
