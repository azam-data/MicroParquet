//! v6 D2: the "Manage columns" dialog, drawn as the prototype's `renderColumnsDialog` (Pivotry-v6.html).
//!
//! One job: lay the dialog out and report what the owner chose. Numbers and steps come from the engine; the dialog only edits
//! `ColumnsState` and hands the steps to the one change path (`push_step_to_active_tab` / `ModalOutcome`).
use super::settings::{pv_button, pv_button_xs};
use super::{shell_colours, ShellColours};
use crate::ui::prelude::*;
use crate::ui::theme::{self as th};

/// The dialog's wording (one place).
pub mod words {
    pub const TITLE: &str = "Manage columns";
    pub const CLOSE: &str = "Close";
    pub const APPLY: &str = "\u{2713} Apply";
    pub const FIND: &str = "Find a column\u{2026}";
    pub const KEEP_ALL: &str = "Keep all";
    pub const DROP_ALL: &str = "Drop all";
    pub const SORT: &str = "Sort A\u{2013}Z";
    pub const NOTE: &str = "Format and decimals change how values look, never the data.";
    pub const KEEP_THE_NAME: &str = "keep the name";
    pub const HEADS: [&str; 6] = ["Order", "Keep", "Column", "Rename to", "Display format", "Decimals"];
    pub fn subtitle(kept: usize, all: usize) -> String {
        format!("Keep or drop, reorder with the arrows, rename, and set how each column is shown. {kept} of {all} kept.")
    }
}

/// What the owner did this frame.
#[derive(Default)]
pub struct Reply {
    pub close: bool,
    pub apply: bool,
}

/// The renames the owner typed: (column in the file, new name), in column order, blanks left out.
pub fn typed_renames(list: &[(String, bool, ColumnFormatSpec)], renames: &HashMap<String, String>) -> Vec<(String, String)> {
    list.iter()
        .filter_map(|(n, keep, _)| {
            let new = renames.get(n).map(|s| s.trim()).filter(|s| !s.is_empty() && *s != n)?;
            keep.then(|| (n.clone(), new.to_string()))
        })
        .collect()
}

/// Why the dialog can't be applied yet (two columns left with the same name), or none.
pub fn rename_problem(list: &[(String, bool, ColumnFormatSpec)], renames: &HashMap<String, String>) -> Option<String> {
    let mut seen: Vec<String> = Vec::new();
    for (n, keep, _) in list.iter().filter(|(_, k, _)| *k) {
        let _ = keep;
        let shown = renames.get(n).map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or(n).to_string();
        if seen.contains(&shown) {
            return Some(format!("Two columns would be called \"{shown}\". Give one of them another name."));
        }
        seen.push(shown);
    }
    None
}

impl MicroParquetApp {
    /// Draws the dialog and returns what was clicked. `can_rename` is false while an existing step is being edited (a rename is
    /// its own step, added after the selection).
    pub(crate) fn draw_manage_columns(&mut self, ctx: &egui::Context, can_rename: bool) -> Reply {
        let c = shell_colours(self.dark_mode);
        let mut reply = Reply::default();
        let screen = ctx.content_rect();
        let size = egui::vec2(
            (screen.width() * th::SET_DIALOG_VW).min(th::SET_DIALOG_MAX_W),
            (screen.height() * th::SET_DIALOG_VH).min(th::SET_DIALOG_MAX_H),
        );
        let bounds = th::dialog_bounds(th::dialog_area(ctx));
        let size = egui::vec2(size.x.min(bounds.width()), size.y.min(bounds.height()));
        let frame = egui::Frame::window(&ctx.global_style()).inner_margin(egui::epaint::MarginF32::ZERO).corner_radius(th::PROTO_DIALOG_RADIUS);
        // egui 0.38: a window's size is its outer size, so the content is the size less the frame's line on each side
        let inner = size - egui::Vec2::splat(2.0 * th::LINE_W);
        let problem = rename_problem(&self.columns.list, &self.columns.renames);
        let out = egui::Window::new(words::TITLE)
            .id(egui::Id::unique(("proto_dialog", words::TITLE)))
            .title_bar(false)
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .fixed_pos(bounds.center())
            .fixed_size(size)
            .frame(frame)
            .show(ctx, |ui| {
                let size = inner;
                ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                self.mc_header(ui, size.x, &c, problem.as_deref(), &mut reply);
                self.mc_toolbar(ui, size.x, &c);
                self.mc_table(ui, size.x, size.y - th::MC_HEADER_H - th::MC_TOOLBAR_H, &c, can_rename);
            });
        if let Some(o) = out {
            th::report_proto_dialog(ctx, words::TITLE, o.response.rect, bounds);
        }
        reply
    }

    fn mc_header(&mut self, ui: &mut egui::Ui, width: f32, c: &ShellColours, problem: Option<&str>, reply: &mut Reply) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, th::MC_HEADER_H), egui::Sense::hover());
        let kept = self.columns.list.iter().filter(|(_, k, _)| *k).count();
        let sub = words::subtitle(kept, self.columns.list.len());
        let p = ui.painter();
        p.text(
            egui::pos2(rect.left() + th::MC_PAD_X, rect.top() + th::MC_PAD_Y),
            egui::Align2::LEFT_TOP,
            words::TITLE,
            egui::FontId::new(th::PROTO_TITLE_SIZE, th::family_semibold()),
            c.text,
        );
        p.text(
            egui::pos2(rect.left() + th::MC_PAD_X, rect.top() + th::MC_PAD_Y + th::PROTO_TITLE_SIZE * 1.5),
            egui::Align2::LEFT_TOP,
            sub,
            egui::FontId::new(th::MC_SUB_SIZE, egui::FontFamily::Proportional),
            c.muted,
        );
        p.hline(rect.x_range(), rect.bottom(), th::line(c.border));
        // Close, ✓ Apply: right-aligned, vertically centred
        let mut buttons = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_max(
                    egui::pos2(rect.left(), rect.top()),
                    egui::pos2(rect.right() - th::MC_PAD_X, rect.bottom()),
                ))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        buttons.spacing_mut().item_spacing.x = th::MC_BTN_GAP;
        buttons.spacing_mut().button_padding = th::MC_BTN_PAD;
        buttons.spacing_mut().interact_size.y = th::MC_BTN_H;
        let apply = buttons
            .add_enabled(
                problem.is_none(),
                egui::Button::new(egui::RichText::new(words::APPLY).size(th::TEXT_HOME_BTN).family(th::family_semibold()).color(egui::Color32::WHITE))
                    .fill(c.accent)
                    .stroke(th::line(c.accent))
                    .corner_radius(th::HOME_BTN_RADIUS),
            )
            .on_disabled_hover_text(problem.unwrap_or_default());
        if apply.clicked() {
            reply.apply = true;
        }
        if pv_button(&mut buttons, words::CLOSE, c).clicked() {
            reply.close = true;
        }
    }

    fn mc_toolbar(&mut self, ui: &mut egui::Ui, width: f32, c: &ShellColours) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, th::MC_TOOLBAR_H), egui::Sense::hover());
        ui.painter().hline(rect.x_range(), rect.bottom(), th::line(c.border));
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(egui::vec2(th::MC_PAD_X, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        row.spacing_mut().item_spacing.x = th::MC_BTN_GAP;
        row.spacing_mut().interact_size.y = th::MC_XS_H;
        row.spacing_mut().button_padding = egui::vec2(7.0, 2.0);
        row.add(
            egui::TextEdit::singleline(&mut self.columns.query)
                .hint_text(words::FIND)
                .desired_width(th::MC_SEARCH_W)
                .font(egui::FontId::proportional(th::MC_TEXT)),
        );
        if pv_button_xs(&mut row, words::KEEP_ALL, c).clicked() {
            self.columns.list.iter_mut().for_each(|x| x.1 = true);
        }
        if pv_button_xs(&mut row, words::DROP_ALL, c).clicked() {
            self.columns.list.iter_mut().for_each(|x| x.1 = false);
        }
        if pv_button_xs(&mut row, words::SORT, c).clicked() {
            self.columns.list.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        }
        row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(words::NOTE).size(th::MC_SUB_SIZE).color(c.muted));
        });
    }

    fn mc_table(&mut self, ui: &mut egui::Ui, width: f32, height: f32, c: &ShellColours, can_rename: bool) {
        let q = self.columns.query.to_lowercase();
        let mut mv: Option<(usize, usize)> = None;
        egui::ScrollArea::vertical().max_height(height).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(th::MC_CELL_PAD * 2.0, 0.0);
            ui.spacing_mut().interact_size.y = th::MC_INPUT_H;
            ui.spacing_mut().button_padding = egui::vec2(8.0, 2.0);
            for f in ui.style_mut().text_styles.values_mut() {
                f.size = th::MC_TEXT;
            }
            let inner = width - 2.0 * th::MC_PAD_X;
            ui.add_space(th::MC_CELL_PAD);
            ui.horizontal(|ui| {
                ui.add_space(th::MC_PAD_X);
                egui::Grid::new("mc_grid")
                    .min_col_width(0.0)
                    .min_row_height(th::MC_ROW_H)
                    .spacing(egui::vec2(th::MC_CELL_PAD * 2.0, 0.0))
                    .striped(false)
                    .show(ui, |ui| {
                        for (i, h) in words::HEADS.iter().enumerate() {
                            let w = [th::MC_W_ORDER, th::MC_W_KEEP, inner * 0.15, inner * 0.27, inner * 0.32, th::MC_W_DEC][i];
                            ui.allocate_ui_with_layout(egui::vec2(w, th::MC_HEAD_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_width(w);
                                ui.label(egui::RichText::new(h.to_uppercase()).size(th::MC_HEAD_SIZE).color(c.muted));
                            });
                        }
                        ui.end_row();
                        let n = self.columns.list.len();
                        for i in 0..n {
                            if !q.is_empty() && !self.columns.list[i].0.to_lowercase().contains(&q) {
                                continue;
                            }
                            let name = self.columns.list[i].0.clone();
                            let keep = self.columns.list[i].1;
                            let first = ui.horizontal(|ui| {
                                ui.set_width(th::MC_W_ORDER);
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.spacing_mut().button_padding = egui::vec2(2.0, 0.0);
                                ui.spacing_mut().interact_size.x = 0.0;
                                let arrow = |ui: &mut egui::Ui, g: &str| ui.add(egui::Button::new(egui::RichText::new(g).size(th::MC_TEXT).color(c.text2)).frame(false));
                                if arrow(ui, "\u{2191}").on_hover_text("Move up").clicked() && i > 0 {
                                    mv = Some((i, i - 1));
                                }
                                if arrow(ui, "\u{2193}").on_hover_text("Move down").clicked() && i + 1 < n {
                                    mv = Some((i, i + 1));
                                }
                            });
                            // `border-t pv-border` of the row
                            ui.painter().hline(first.response.rect.left()..=first.response.rect.left() + inner, first.response.rect.top() - th::MC_CELL_PAD, th::line(c.border));
                            crate::ui::kit::controls::checkbox(ui, &mut self.columns.list[i].1, "");
                            ui.add_enabled(keep, egui::Label::new(egui::RichText::new(&name).size(th::MC_TEXT).family(th::family_medium())));
                            let ren = self.columns.renames.entry(name.clone()).or_default();
                            ui.add_enabled(
                                keep && can_rename,
                                egui::TextEdit::singleline(ren).hint_text(words::KEEP_THE_NAME).desired_width(inner * 0.27),
                            )
                            .on_disabled_hover_text("A rename is its own step. Open Manage columns again after saving this one.");
                            ui.add_enabled_ui(keep, |ui| {
                                let spec = &mut self.columns.list[i].2;
                                crate::ui::kit::controls::combo::from_id_salt(("mc_fmt", i))
                                    .width(inner * 0.32 - 16.0)
                                    .selected_text(spec.fmt_type.label())
                                    .show_ui(ui, |ui| {
                                        for ft in MetricFormatType::all() {
                                            ui.selectable_value(&mut spec.fmt_type, *ft, ft.label());
                                        }
                                    });
                                ui.add(egui::DragValue::new(&mut spec.decimals).range(0..=6)).on_hover_text("Drag or type 0 to 6");
                            });
                            ui.end_row();
                        }
                    });
            });
        });
        if let Some((a, b)) = mv {
            self.columns.list.swap(a, b);
        }
    }
}
