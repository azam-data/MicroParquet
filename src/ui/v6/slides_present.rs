//! Present: the slides of the file, full screen on black (`SD.present` in the sample). A click, →, Space or Page Down goes on; ← or
//! Page Up goes back; Esc leaves. The controls at the bottom right go away after two seconds without a move.

use super::model::{button, button_size, colours, Look};
use crate::ui::prelude::*;
use micro_parquet::slides::SlideBook;

pub mod words {
    pub const BACK: &str = "\u{2039} Back";
    pub const NEXT: &str = "Next \u{203a}";
    pub const EXIT: &str = "Exit (Esc)";
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Show {
    /// The slide shown, by its place in the file.
    pub at: usize,
    /// When the pointer moved last (the app's clock); `None` before the first frame.
    pub moved: Option<f64>,
}

impl MicroParquetApp {
    pub(crate) fn slides_present(&mut self) {
        let p = &mut self.shell6.slides_page;
        if p.work.view.out.is_empty() {
            self.status_message = super::slides_windows::words::NO_SLIDES.to_string();
            return;
        }
        let at = p.work.view.out.iter().position(|(i, _)| *i == p.cur).unwrap_or(0);
        p.window = None;
        p.show = Some(Show { at, moved: None });
    }

    pub(crate) fn slides_show(&mut self, ctx: &egui::Context, book: &SlideBook) {
        let Some(mut show) = self.shell6.slides_page.show else { return };
        let out = self.shell6.slides_page.work.view.out.clone();
        let (Some(d), Some(last)) = (book.deck(), out.len().checked_sub(1)) else {
            self.shell6.slides_page.show = None;
            return;
        };
        show.at = show.at.min(last);
        let m = colours(self.dark_mode);
        let screen = ctx.content_rect();
        let (now, moved) = ctx.input(|i| (i.time, i.pointer.delta() != egui::Vec2::ZERO || i.pointer.any_down()));
        let since = match show.moved {
            Some(t) if !moved => now - t,
            _ => {
                show.moved = Some(now);
                0.0
            }
        };
        let (mut step, mut exit) = (0_i32, false);
        ctx.input_mut(|i| {
            use egui::{Key, Modifiers};
            for (k, by) in [(Key::ArrowRight, 1), (Key::Space, 1), (Key::PageDown, 1), (Key::ArrowLeft, -1), (Key::PageUp, -1)] {
                if i.consume_key(Modifiers::NONE, k) {
                    step += by;
                }
            }
            exit = i.consume_key(Modifiers::NONE, Key::Escape);
        });
        let mut rects = Vec::new();
        egui::Area::new(egui::Id::unique("slides_present")).order(egui::Order::Foreground).fade_in(false).fixed_pos(screen.min).show(ctx, |ui| {
            ui.set_min_size(screen.size());
            ui.painter().rect_filled(screen, 0.0, theme::SLD_PRESENT_BACK);
            if ui.interact(screen, egui::Id::unique("slides_present_next"), egui::Sense::click()).clicked() {
                step += 1;
            }
            let (w, h) = d.size.points();
            let k = (screen.width() / w).min(screen.height() / h);
            let paper = egui::Rect::from_center_size(screen.center(), egui::vec2(w, h) * k);
            if let Some((i, part)) = out.get(show.at) {
                let p = ui.painter().with_clip_rect(paper);
                self.paint_slide(&p, d, *i, *part, paper.min, k);
            }
            rects.push(("Presented slide".to_string(), paper));
            // the controls: gone after two seconds, over a fifth of a second, unless the pointer rests on them
            let of = format!("{} of {}", show.at + 1, out.len());
            let labels = [words::EXIT, words::NEXT, of.as_str(), words::BACK];
            let mut x = screen.right() - theme::SLD_CTL_AT;
            let places: Vec<egui::Rect> = labels
                .iter()
                .map(|l| {
                    let s = button_size(ui, l, true);
                    let r = egui::Rect::from_min_size(egui::pos2(x - s.x, screen.bottom() - theme::SLD_CTL_AT - s.y), s);
                    x = r.left() - theme::SLD_CTL_GAP;
                    r
                })
                .collect();
            let bar = places.iter().fold(egui::Rect::NOTHING, |a, r| a.union(*r));
            let on = ui.rect_contains_pointer(bar);
            if on {
                show.moved = Some(now);
            }
            let left = if on { theme::SLD_CTL_SECS } else { theme::SLD_CTL_SECS - since };
            let seen = (1.0 + left as f32 / theme::SLD_CTL_FADE).clamp(0.0, 1.0);
            if seen > 0.0 {
                ui.set_opacity(seen);
                for (l, r) in labels.iter().zip(&places) {
                    rects.push((l.to_string(), *r));
                    if button(ui, *r, l, Look::Plain, true, None, &m).clicked() {
                        match *l {
                            words::EXIT => exit = true,
                            words::NEXT => step += 1,
                            words::BACK => step -= 1,
                            _ => {}
                        }
                    }
                }
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(if left > 0.0 { left } else { 0.0 }));
            } else {
                ctx.set_cursor_icon(egui::CursorIcon::None);
            }
        });
        self.shell6.slides_page.rects.extend(rects);
        show.at = show.at.saturating_add_signed(step as isize).min(last);
        self.shell6.slides_page.show = if exit { None } else { Some(show) };
    }
}
