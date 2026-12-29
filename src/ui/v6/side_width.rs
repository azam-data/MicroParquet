//! The width of the side panel on the Pivots and Visuals pages: drag its left edge, double-click the edge for the normal width.
//! The width is kept in `settings.json` on this computer, never in the project (docs/v6-side-width-decisions.md).

use crate::ui::prelude::*;

pub(crate) mod words {
    pub const TIP: &str = "Drag to change the width. Double-click for the normal width.";
}

/// The pages whose side panel can be dragged. A chart and a gallery design share the Visuals width.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum SidePage {
    #[default]
    Pivots,
    Visuals,
}

/// A drag in progress: the page, the width so far, and how far right of the edge the pointer took hold.
#[derive(Clone, Copy, Default)]
struct Drag {
    page: SidePage,
    width: f32,
    hold: f32,
}

fn drag_id() -> egui::Id {
    egui::Id::unique("side_width_drag")
}

/// The width a panel can have on a page `page_w` wide: never under the smallest, never over half the page.
fn fit(width: f32, page_w: f32) -> f32 {
    width.max(theme::SIDE_MIN_W).min(page_w * theme::HALF)
}

impl MicroParquetApp {
    fn side_width_kept(&mut self, page: SidePage) -> &mut Option<f32> {
        match page {
            SidePage::Pivots => &mut self.settings.pivots_panel_width,
            SidePage::Visuals => &mut self.settings.visuals_panel_width,
        }
    }

    /// The width to draw the panel at: the one being dragged, else the one kept, else `normal`.
    pub(crate) fn side_width(&mut self, ctx: &egui::Context, page: SidePage, normal: f32, page_w: f32) -> f32 {
        let drag = ctx.data(|d| d.get_temp::<Drag>(drag_id())).filter(|d| d.page == page);
        match drag.map(|d| d.width).or(*self.side_width_kept(page)) {
            Some(w) => theme::snap_px(ctx, fit(w, page_w)),
            None => normal.min(page_w * theme::HALF),
        }
    }

    /// The panel's left edge. Called after the panel is drawn, so the edge is on top of it.
    pub(crate) fn side_edge(&mut self, ui: &mut egui::Ui, page: SidePage, side: egui::Rect, page_w: f32, m: &super::model::Mc, rects: &mut Vec<(String, egui::Rect)>) {
        let strip = egui::Rect::from_min_max(side.min, egui::pos2(side.left() + theme::RIGHT_PANEL_GRAB, side.bottom()));
        rects.push(("Panel edge".to_string(), strip));
        let r = ui.interact(strip, egui::Id::unique(("side_width_edge", page as u8)), egui::Sense::click_and_drag());
        let ctx = ui.ctx().clone();
        if r.hovered() || r.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            let line = egui::Rect::from_min_max(side.min, egui::pos2(side.left() + theme::LINE_THICK_W, side.bottom()));
            ui.painter().rect_filled(line, 0.0, if r.dragged() { m.c.accent } else { m.c.border });
        }
        let drag = ctx.data(|d| d.get_temp::<Drag>(drag_id())).filter(|d| d.page == page);
        if r.double_clicked() {
            ctx.data_mut(|d| d.remove_temp::<Drag>(drag_id()));
            if self.side_width_kept(page).take().is_some() {
                self.save_settings();
            }
            ctx.request_repaint();
        } else if r.dragged() {
            let hold = drag.map(|d| d.hold).or_else(|| ctx.input(|i| i.pointer.press_origin()).map(|p| p.x - side.left())).unwrap_or(0.0);
            if let Some(p) = r.interact_pointer_pos() {
                let width = fit(side.right() - (p.x - hold), page_w);
                ctx.data_mut(|d| d.insert_temp(drag_id(), Drag { page, width, hold }));
                ctx.request_repaint();
            }
        } else if let Some(d) = drag {
            // let go: the width is kept on this computer
            ctx.data_mut(|m| m.remove_temp::<Drag>(drag_id()));
            *self.side_width_kept(page) = Some(d.width);
            self.save_settings();
        }
        if !r.dragged() {
            r.on_hover_text_at_pointer(words::TIP);
        }
    }
}
