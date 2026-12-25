//! v6 S1: the left rail, drawn as the v6 prototype draws it (Pivotry-v6.html, #left-rail): 48 px folded, 172 px open; the
//! Navigation toggle, Home, the Prepare / Analyse / Present groups with their pages, and Ask AI at the bottom. Each item is 32 px
//! high with a 16 px line icon; the page that is open has the accent's soft fill, its colour and a 3 px bar at the rail's edge.

use super::words as w;
use crate::ui::prelude::*;
use micro_parquet::shell6::{Panel6, RailGroup};
use micro_parquet::workspace::View;

/// The rail's icons: the prototype's 24-unit line drawings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RailIcon {
    Toggle,
    Home,
    Data,
    Model,
    Measures,
    Pivots,
    Visuals,
    Kpis,
    Dashboard,
    Report,
    Slides,
    AskAi,
}

pub fn panel_icon(p: Panel6) -> RailIcon {
    match p {
        Panel6::Home => RailIcon::Home,
        Panel6::Data => RailIcon::Data,
        Panel6::Model => RailIcon::Model,
        Panel6::Measures => RailIcon::Measures,
        Panel6::Pivots => RailIcon::Pivots,
        Panel6::Visuals => RailIcon::Visuals,
        Panel6::Kpis => RailIcon::Kpis,
        Panel6::DashboardStudio => RailIcon::Dashboard,
        Panel6::ReportStudio => RailIcon::Report,
        Panel6::Slides => RailIcon::Slides,
    }
}

/// What a folded rail's item says on hover (the prototype's data-tip).
pub fn panel_tip(p: Panel6) -> &'static str {
    match p {
        Panel6::Home => "Home",
        Panel6::Data => "Data Studio",
        Panel6::Model => "Data Model",
        Panel6::Measures => "Measures",
        Panel6::Pivots => "Pivot Studio",
        Panel6::Visuals => "Visuals Studio",
        Panel6::Kpis => "KPI cards",
        Panel6::DashboardStudio => "Dashboard Studio",
        Panel6::ReportStudio => "Report Studio",
        Panel6::Slides => "Slides",
    }
}

/// Draws `icon` in the square `r` with the prototype's 1.8-unit stroke.
pub fn paint_rail_icon(p: &egui::Painter, r: egui::Rect, icon: RailIcon, colour: egui::Color32) {
    let s = r.width() / 24.0;
    let pt = |x: f32, y: f32| r.min + egui::vec2(x * s, y * s);
    let stroke = egui::Stroke::new(1.8 * s, colour);
    let rect = |x: f32, y: f32, wd: f32, h: f32, rx: f32| p.rect_stroke(egui::Rect::from_min_max(pt(x, y), pt(x + wd, y + h)), rx * s, stroke, egui::StrokeKind::Middle);
    let line = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::line(pts.iter().map(|&(x, y)| pt(x, y)).collect(), stroke));
    };
    let closed = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::closed_line(pts.iter().map(|&(x, y)| pt(x, y)).collect(), stroke));
    };
    match icon {
        RailIcon::Toggle => {
            rect(3.0, 4.0, 18.0, 16.0, 2.0);
            line(&[(9.0, 4.0), (9.0, 20.0)]);
        }
        RailIcon::Home => {
            line(&[(3.0, 10.5), (12.0, 3.0), (21.0, 10.5)]);
            line(&[(5.0, 9.5), (5.0, 20.0), (19.0, 20.0), (19.0, 9.5)]);
        }
        RailIcon::Data => {
            rect(3.0, 4.0, 18.0, 16.0, 2.0);
            line(&[(3.0, 10.0), (21.0, 10.0)]);
            line(&[(9.0, 4.0), (9.0, 20.0)]);
        }
        RailIcon::Model => {
            rect(2.0, 3.0, 7.0, 6.0, 1.2);
            rect(15.0, 3.0, 7.0, 6.0, 1.2);
            rect(8.5, 15.0, 7.0, 6.0, 1.2);
            line(&[(9.0, 6.0), (15.0, 6.0)]);
            line(&[(12.0, 6.0), (12.0, 15.0)]);
        }
        RailIcon::Measures => line(&[(6.0, 4.0), (18.0, 4.0), (13.0, 12.0), (18.0, 20.0), (6.0, 20.0)]),
        RailIcon::Pivots => {
            rect(3.0, 3.0, 18.0, 18.0, 2.0);
            line(&[(3.0, 9.0), (21.0, 9.0)]);
            line(&[(9.0, 3.0), (9.0, 21.0)]);
            line(&[(14.0, 14.0), (18.0, 14.0)]);
            line(&[(16.5, 12.5), (18.0, 14.0), (16.5, 15.5)]);
        }
        RailIcon::Visuals => {
            line(&[(4.0, 20.0), (4.0, 10.0)]);
            line(&[(10.0, 20.0), (10.0, 4.0)]);
            line(&[(16.0, 20.0), (16.0, 13.0)]);
            line(&[(20.0, 20.0), (2.0, 20.0)]);
        }
        RailIcon::Kpis => {
            rect(3.0, 5.0, 18.0, 14.0, 2.0);
            line(&[(7.0, 15.0), (10.0, 12.0), (12.0, 14.0), (17.0, 9.0)]);
        }
        RailIcon::Dashboard => {
            rect(3.0, 3.0, 8.0, 8.0, 1.5);
            rect(13.0, 3.0, 8.0, 5.0, 1.5);
            rect(13.0, 10.0, 8.0, 11.0, 1.5);
            rect(3.0, 13.0, 8.0, 8.0, 1.5);
        }
        RailIcon::Report => {
            closed(&[(6.0, 2.0), (15.0, 2.0), (20.0, 7.0), (20.0, 22.0), (6.0, 22.0)]);
            line(&[(14.0, 2.0), (14.0, 8.0), (20.0, 8.0)]);
            line(&[(9.0, 13.0), (15.0, 13.0)]);
            line(&[(9.0, 17.0), (15.0, 17.0)]);
        }
        RailIcon::Slides => {
            rect(3.0, 4.0, 18.0, 12.0, 1.5);
            line(&[(12.0, 16.0), (12.0, 19.0)]);
            line(&[(8.0, 21.0), (12.0, 19.0), (16.0, 21.0)]);
            line(&[(7.5, 12.5), (7.5, 10.5)]);
            line(&[(12.0, 12.5), (12.0, 7.5)]);
            line(&[(16.5, 12.5), (16.5, 9.0)]);
        }
        RailIcon::AskAi => {
            closed(&[(12.0, 3.0), (13.9, 8.1), (19.0, 10.0), (13.9, 11.9), (12.0, 17.0), (10.1, 11.9), (5.0, 10.0), (10.1, 8.1)]);
            closed(&[(19.0, 16.0), (19.8, 18.2), (22.0, 19.0), (19.8, 19.8), (19.0, 22.0), (18.2, 19.8), (16.0, 19.0), (18.2, 18.2)]);
        }
    }
}

/// How one rail item looks.
struct ItemLook<'a> {
    icon: RailIcon,
    label: &'a str,
    active: bool,
    /// Ask AI: always in the accent colour, its label semibold.
    accent: bool,
    /// The Navigation toggle: an 11 px uppercase muted label.
    caption: bool,
}

/// One rail item (32 px high, 6 px in from each side, 1 px above and below). Returns its clickable rect and whether it was clicked.
fn rail_item(ui: &mut egui::Ui, id: egui::Id, look: ItemLook, folded: bool, tip: &str, c: &super::ShellColours) -> (egui::Rect, bool) {
    let (outer, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::RAIL6_ITEM_H + 2.0 * theme::RAIL6_ITEM_MARGIN.y), egui::Sense::hover());
    let r = outer.shrink2(theme::RAIL6_ITEM_MARGIN);
    let resp = ui.interact(r, id, egui::Sense::click());
    let resp = if folded || look.caption { resp.on_hover_text(tip) } else { resp };
    let p = ui.painter();
    if look.active {
        p.rect_filled(r, theme::RAIL6_ITEM_RADIUS, c.accent_soft);
        let bar = egui::Rect::from_min_max(egui::pos2(outer.left(), r.top() + theme::RAIL6_BAR_INSET), egui::pos2(outer.left() + theme::RAIL6_BAR_W, r.bottom() - theme::RAIL6_BAR_INSET));
        p.rect_filled(bar, egui::epaint::CornerRadiusF32 { nw: 0.0, sw: 0.0, ne: theme::RAIL6_BAR_W, se: theme::RAIL6_BAR_W }, c.accent);
    } else if resp.hovered() {
        p.rect_filled(r, theme::RAIL6_ITEM_RADIUS, c.hover);
    }
    let colour = if look.active || look.accent { c.accent } else if resp.hovered() { c.text } else { c.text2 };
    let icon = egui::Rect::from_min_size(egui::pos2(r.left() + theme::RAIL6_ITEM_PAD_X, r.center().y - theme::RAIL6_ICON * theme::HALF), egui::Vec2::splat(theme::RAIL6_ICON));
    paint_rail_icon(p, icon, look.icon, colour);
    if !folded {
        let (text, size, family, col) = if look.caption {
            (look.label.to_uppercase(), theme::TEXT_RAIL6_CAPTION, theme::family_semibold(), c.muted)
        } else if look.active || look.accent {
            (look.label.to_string(), theme::TEXT_RAIL6, theme::family_semibold(), colour)
        } else {
            (look.label.to_string(), theme::TEXT_RAIL6, theme::family_medium(), colour)
        };
        let mut fmt = egui::TextFormat::simple(egui::FontId::new(size, family), col);
        if look.caption {
            fmt.extra_letter_spacing = size * theme::RAIL6_TRACKING;
        }
        let g = ui.fonts_mut(|f| f.layout_job(egui::text::LayoutJob::single_section(text, fmt)));
        let x = icon.right() + theme::RAIL6_ICON_GAP;
        ui.painter_at(r).galley(egui::pos2(x, r.center().y - g.size().y * theme::HALF), g, col);
    }
    (r, resp.clicked())
}

impl MicroParquetApp {
    /// The v6 rail: the toggle and the pages (they scroll when the window is too short), Ask AI at the bottom.
    pub(crate) fn render_v6_rail(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let c = super::shell_colours(self.dark_mode);
        self.shell6.rail_narrow = ctx.content_rect().width() < crate::ui::shell6::RAIL_AUTO_FOLD_W;
        let folded = self.shell6.rail_collapsed || self.shell6.rail_narrow;
        let rail_w = if folded { micro_parquet::shell6::RAIL_COLLAPSED_W } else { micro_parquet::shell6::RAIL_EXPANDED_W };
        let mut view_rects: Vec<(View, egui::Rect)> = Vec::new();
        let mut clicked: Option<Panel6> = None;
        let mut ask = false;
        egui::Panel::left("view_rail")
            .exact_size(theme::snap_px(ctx, rail_w))
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.fill(c.surface).inner_margin(egui::epaint::MarginF32 { left: 0.0, right: 1.0, top: theme::RAIL6_PAD_Y, bottom: theme::RAIL6_PAD_Y }))
            .show(ui, |ui| {
                theme::right_border(ui, c.border);
                ui.spacing_mut().item_spacing = egui::vec2(0.0, theme::RAIL6_GAP);
                let full = ui.available_rect_before_wrap();
                let ask_h = theme::RAIL6_ITEM_H + 2.0 * theme::RAIL6_ITEM_MARGIN.y;
                let foot = egui::Rect::from_min_max(egui::pos2(full.left(), full.bottom() - ask_h - theme::RAIL6_FOOT_PAD), full.max);
                let list = egui::Rect::from_min_max(full.min, egui::pos2(full.right(), foot.top()));
                ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
                    egui::ScrollArea::vertical().id_salt("rail_scroll").auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, theme::RAIL6_GAP);
                        let look = ItemLook { icon: RailIcon::Toggle, label: w::RAIL_TOGGLE, active: false, accent: false, caption: true };
                        if rail_item(ui, egui::Id::unique("rail_toggle"), look, folded, w::RAIL_TOGGLE_TIP, &c).1 && !self.shell6.rail_narrow {
                            self.shell6.rail_collapsed = !self.shell6.rail_collapsed;
                        }
                        ui.add_space(theme::RAIL6_TOGGLE_GAP);
                        let mut last = RailGroup::Top;
                        for panel in Panel6::ALL {
                            if !panel.visible_in(self.shell6.mode) {
                                continue;
                            }
                            let grp = panel.group();
                            if grp != last {
                                last = grp;
                                if !folded {
                                    group_header(ui, grp, &c);
                                }
                            }
                            let look = ItemLook { icon: panel_icon(panel), label: panel.label(), active: self.shell6.active_panel == panel, accent: false, caption: false };
                            let (r, hit) = rail_item(ui, egui::Id::unique(("rail", panel.label())), look, folded, panel_tip(panel), &c);
                            if let Some(v) = crate::ui::shell6::view_for_panel(panel) {
                                view_rects.push((v, r));
                            }
                            if hit {
                                clicked = Some(panel);
                            }
                        }
                    });
                });
                // Ask AI, under a line
                ui.painter().hline(foot.x_range(), foot.top(), theme::line(c.border));
                ui.scope_builder(egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(egui::pos2(foot.left(), foot.top() + theme::RAIL6_FOOT_PAD), foot.max)), |ui| {
                    let look = ItemLook { icon: RailIcon::AskAi, label: w::ASK_AI, active: self.assistant.open, accent: true, caption: false };
                    let (r, hit) = rail_item(ui, egui::Id::unique("rail_ask_ai"), look, folded, w::ASK_AI_TIP, &c);
                    self.assistant.rail_rect = Some(r);
                    ask = hit;
                });
            });
        self.ws.rail_rects = view_rects;
        if ask {
            self.toggle_assistant();
        }
        if let Some(panel) = clicked {
            self.shell6.active_panel = panel;
            self.activate_panel6(panel);
        }
    }
}

/// A group's heading (PREPARE, ANALYSE, PRESENT): 10 px semibold, uppercase, spaced, muted; 12 px above it, 4 px below.
fn group_header(ui: &mut egui::Ui, grp: RailGroup, c: &super::ShellColours) {
    let mut fmt = egui::TextFormat::simple(egui::FontId::new(theme::TEXT_RAIL6_GROUP, theme::family_semibold()), c.muted);
    fmt.extra_letter_spacing = theme::TEXT_RAIL6_GROUP * theme::RAIL6_TRACKING;
    let g = ui.fonts_mut(|f| f.layout_job(egui::text::LayoutJob::single_section(grp.label().to_uppercase(), fmt)));
    let h = theme::RAIL6_GROUP_PAD_TOP + g.size().y + theme::RAIL6_GROUP_PAD_BOTTOM;
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::hover());
    ui.painter().galley(egui::pos2(r.left() + theme::RAIL6_GROUP_PAD_X, r.top() + theme::RAIL6_GROUP_PAD_TOP), g, c.muted);
}
