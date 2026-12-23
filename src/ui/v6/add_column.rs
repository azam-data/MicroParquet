//! v6 T2: the Add Column windows (Bin / Bucket, Index, Duplicate, Window / Rank) as the v6 prototype draws them
//! (`renderAddColumnDialog`): a large window with a header chip, labelled fields on the left and the live 6-row preview on the right.
//! What each window makes, and the preview's figures, come from `data_tools` and the engine.

use super::data_tools::{words, DataToolState, Preview, BIN_PRESETS};
use crate::app::MicroParquetApp;
use crate::ui::theme;
use crate::ui::ModalOutcome;
use micro_parquet::commands::CommandId;
use micro_parquet::models::TransformStep;
use micro_parquet::table_steps::WindowFunc;

/// The prototype's names for the two bin presets and what they say they make.
const PRESET_TEXT: [(&str, &str); 2] = [("ALCO Balance Tiers", "<25M \u{b7} 25M\u{2013}50M \u{b7} 50M\u{2013}100M \u{b7} \u{2265}100M"), ("Pricing Rate Bands", "<6% \u{b7} 6\u{2013}9% \u{b7} \u{2265}9%")];

pub fn is_add_column(kind: CommandId) -> bool {
    matches!(kind, CommandId::BinColumn | CommandId::IndexColumn | CommandId::DuplicateColumn | CommandId::WindowColumn)
}

fn heading(kind: CommandId) -> &'static str {
    match kind {
        CommandId::BinColumn => "Bin / Bucket Column",
        CommandId::IndexColumn => "Index Column",
        CommandId::DuplicateColumn => "Duplicate Column",
        _ => "Window / Rank Function",
    }
}

struct Ink {
    surface: egui::Color32,
    elevated: egui::Color32,
    canvas: egui::Color32,
    border: egui::Color32,
    text: egui::Color32,
    muted: egui::Color32,
    accent: egui::Color32,
    accent_soft: egui::Color32,
}

fn small_bold(text: impl Into<String>, colour: egui::Color32) -> egui::RichText {
    egui::RichText::new(text).font(egui::FontId::new(theme::AC_SMALL, theme::family_semibold())).color(colour)
}

fn label(ui: &mut egui::Ui, text: &str, ink: &Ink) {
    ui.label(small_bold(text, ink.muted));
    ui.add_space(theme::AC_LABEL_GAP);
}

fn input(ui: &mut egui::Ui, value: &mut String, mono: bool) -> egui::Response {
    let font = if mono { egui::FontId::monospace(theme::AC_TEXT) } else { egui::FontId::proportional(theme::AC_TEXT) };
    ui.add(egui::TextEdit::singleline(value).font(font).margin(theme::AC_INPUT_PAD).desired_width(f32::INFINITY))
}

fn text_field(ui: &mut egui::Ui, name: &str, value: &mut String, mono: bool, ink: &Ink) {
    label(ui, name, ink);
    input(ui, value, mono);
}

fn select(ui: &mut egui::Ui, id: &str, name: &str, value: &mut String, options: &[String], ink: &Ink) {
    label(ui, name, ink);
    let width = ui.available_width();
    crate::ui::kit::controls::combo::from_id_salt(id).width(width).selected_text(if value.is_empty() { "(none)" } else { value.as_str() }).show_ui(ui, |ui| {
        for o in options {
            ui.selectable_value(value, o.clone(), if o.is_empty() { "(none)" } else { o.as_str() });
        }
    });
}

fn fields(ui: &mut egui::Ui, s: &mut DataToolState, kind: CommandId, ink: &Ink) {
    let (names, numbers) = (s.names(), s.numbers());
    let gap = |ui: &mut egui::Ui| ui.add_space(theme::AC_FIELD_GAP);
    match kind {
        CommandId::BinColumn => {
            ui.columns(2, |cols| {
                if let [a, b] = cols {
                    text_field(a, "New Column Name", &mut s.new_col, false, ink);
                    select(b, "bin_column", "Source Numeric Column", &mut s.column, &numbers, ink);
                }
            });
            gap(ui);
            label(ui, "Financial Bucket Preset", ink);
            for (i, ((title, note), (_, edges))) in PRESET_TEXT.iter().zip(BIN_PRESETS.iter()).enumerate() {
                let card = egui::Frame::NONE.fill(ink.elevated).stroke(theme::line(ink.border)).corner_radius(theme::AC_CARD_RADIUS).inner_margin(theme::AC_CARD_PAD).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = theme::AC_BTN_GAP;
                        let picked = crate::ui::kit::controls::radio(ui, s.preset == i, "").clicked();
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(*title).font(egui::FontId::new(theme::AC_TEXT, theme::family_medium())).color(ink.text));
                            ui.label(egui::RichText::new(*note).size(theme::AC_SMALL).color(ink.muted));
                        });
                        picked
                    })
                    .inner
                });
                let whole = ui.interact(card.response.rect, egui::Id::unique(("bin_preset", i)), egui::Sense::click()).clicked();
                if card.inner || whole {
                    s.preset = i;
                    s.edges = (*edges).to_string();
                }
                ui.add_space(theme::AC_BTN_GAP);
            }
            ui.add_space(theme::AC_BTN_GAP);
            // the app's extra: the band edges can be changed
            text_field(ui, "Edges", &mut s.edges, true, ink);
        }
        CommandId::IndexColumn => {
            text_field(ui, "Column Name", &mut s.new_col, false, ink);
            gap(ui);
            ui.columns(2, |cols| {
                if let [a, b] = cols {
                    text_field(a, "Starting Index", &mut s.start, true, ink);
                    text_field(b, "Step Increment", &mut s.step, true, ink);
                }
            });
        }
        CommandId::DuplicateColumn => {
            let before = s.column.clone();
            select(ui, "dup_column", "Source Column", &mut s.column, &names, ink);
            if before != s.column {
                s.new_col = super::data_tools::unused(&s.columns, &format!("{}_Copy", s.column));
            }
            gap(ui);
            text_field(ui, "New Column Name", &mut s.new_col, false, ink);
        }
        _ => {
            text_field(ui, "New Column Name", &mut s.new_col, false, ink);
            gap(ui);
            let mut groups = vec![String::new()];
            groups.extend(names.clone());
            ui.columns(3, |cols| {
                if let [a, b, c] = cols {
                    select(a, "win_part", "Partition By", &mut s.partition, &groups, ink);
                    select(b, "win_order", "Order By (Desc)", &mut s.column, &names, ink);
                    label(c, "Function", ink);
                    let width = c.available_width();
                    crate::ui::kit::controls::combo::from_id_salt("win_func").width(width).selected_text(s.func.label()).show_ui(c, |ui| {
                        for f in WindowFunc::ALL {
                            ui.selectable_value(&mut s.func, f, f.label());
                        }
                    });
                }
            });
        }
    }
}

fn table(ui: &mut egui::Ui, p: &Preview, ink: &Ink) {
    let Some(head) = p.rows.first() else {
        ui.label(egui::RichText::new(words::NO_ROWS).color(ink.muted));
        return;
    };
    egui::Frame::NONE.fill(ink.surface).stroke(theme::line(ink.border)).corner_radius(theme::AC_CARD_RADIUS).show(ui, |ui| {
        let width = ui.available_width();
        egui::ScrollArea::horizontal().id_salt("add_column_preview").show(ui, |ui| {
            let text_w = |ui: &egui::Ui, t: &str| ui.fonts_mut(|f| f.layout_no_wrap(t.to_owned(), egui::FontId::monospace(theme::AC_TABLE_TEXT), ink.text).size().x);
            let mut widths: Vec<f32> = (0..head.len()).map(|i| p.rows.iter().filter_map(|r| r.get(i)).map(|t| text_w(ui, t)).fold(0.0, f32::max) + 2.0 * theme::AC_CELL_PAD).collect();
            let total: f32 = widths.iter().sum();
            if total < width && total > 0.0 {
                widths.iter_mut().for_each(|w| *w *= width / total);
            }
            let row_h = theme::AC_TABLE_TEXT * theme::DP_LINE + 2.0 * theme::AC_CELL_PAD;
            let (all, _) = ui.allocate_exact_size(egui::vec2(widths.iter().sum(), row_h * p.rows.len() as f32), egui::Sense::hover());
            for (r, row) in p.rows.iter().enumerate() {
                let top = all.top() + row_h * r as f32;
                if r == 0 {
                    ui.painter().rect_filled(egui::Rect::from_min_size(all.min, egui::vec2(all.width(), row_h)), 0.0, ink.elevated);
                }
                let mut x = all.left();
                for (i, (cell, w)) in row.iter().zip(&widths).enumerate() {
                    let rect = egui::Rect::from_min_size(egui::pos2(x, top), egui::vec2(*w, row_h));
                    let new = i >= p.new_from;
                    if new {
                        ui.painter().rect_filled(rect, 0.0, ink.accent_soft);
                    }
                    let numeric = p.numeric.get(i).copied().unwrap_or(false);
                    let family = match (r, numeric || new) {
                        (0, _) => theme::family_semibold(),
                        (_, true) => egui::FontFamily::Monospace,
                        _ => egui::FontFamily::Proportional,
                    };
                    let (at, align) = if numeric { (egui::pos2(rect.right() - theme::AC_CELL_PAD, rect.center().y), egui::Align2::RIGHT_CENTER) } else { (egui::pos2(rect.left() + theme::AC_CELL_PAD, rect.center().y), egui::Align2::LEFT_CENTER) };
                    ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())).text(at, align, cell, egui::FontId::new(theme::AC_TABLE_TEXT, family), if new { ink.accent } else { ink.text });
                    x += w;
                }
                ui.painter().hline(all.x_range(), top + row_h - 0.5, theme::line(ink.border));
            }
        });
    });
}

impl MicroParquetApp {
    pub(crate) fn render_add_column(&mut self, ctx: &egui::Context, kind: CommandId) -> ModalOutcome {
        let c = super::shell_colours(self.dark_mode);
        let ink = Ink { surface: c.surface, elevated: c.elevated, canvas: theme::rgb(micro_parquet::design::active_palette(self.dark_mode).surfaces.canvas), border: c.border, text: c.text, muted: c.muted, accent: c.accent, accent_soft: c.accent_soft };
        let mut state = std::mem::take(&mut self.data_tool);
        let table_name = self.tabs.get(self.active_tab).map(|t| t.title.clone()).unwrap_or_default();
        let built: Result<TransformStep, String> = state.build();
        if let Ok(step) = &built {
            let key = format!("{step:?}");
            if state.preview.as_ref().is_none_or(|(k, _)| *k != key) {
                let rows = state.rows_for(step, self);
                state.preview = Some((key, rows));
            }
        }
        let screen = ctx.content_rect().size();
        let size = egui::vec2((screen.x * theme::AC_VW).min(theme::AC_MAX_W), (screen.y * theme::AC_VH).min(theme::AC_MAX_H));
        let (mut close, mut go) = (false, false);
        let title = format!("Add Column \u{b7} {}", heading(kind));
        theme::sheet(ctx, &title, size, |ui, size| {
            let (whole, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let head = egui::Rect::from_min_size(whole.min, egui::vec2(whole.width(), theme::AC_HEAD_H));
            let foot = egui::Rect::from_min_max(egui::pos2(whole.left(), whole.bottom() - theme::AC_FOOT_H), whole.max);
            let body = egui::Rect::from_min_max(egui::pos2(whole.left(), head.bottom()), egui::pos2(whole.right(), foot.top()));
            let left = egui::Rect::from_min_max(body.min, egui::pos2(body.center().x, body.bottom()));
            let right = egui::Rect::from_min_max(egui::pos2(body.center().x, body.top()), body.max);

            // header: the chip, the window's name, the table, ✕
            let mut h = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(egui::vec2(theme::AC_PAD, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
            h.spacing_mut().item_spacing.x = theme::AC_HEAD_GAP;
            let chip = h.painter().layout_no_wrap("Add Column".to_string(), egui::FontId::new(theme::AC_SMALL, theme::family_semibold()), ink.accent);
            let (cr, _) = h.allocate_exact_size(chip.size() + 2.0 * theme::AC_CHIP_PAD, egui::Sense::hover());
            h.painter().rect_filled(cr, theme::AC_CHIP_RADIUS, ink.accent_soft);
            h.painter().galley(cr.min + theme::AC_CHIP_PAD, chip, ink.accent);
            h.label(egui::RichText::new(heading(kind)).font(egui::FontId::new(theme::AC_TITLE, theme::family_semibold())).color(ink.text));
            h.label(egui::RichText::new(format!("Table: {table_name}")).size(theme::AC_SMALL).color(ink.muted));
            h.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(egui::RichText::new(theme::ph::X).color(ink.text)).frame(false)).on_hover_text("Close (Esc)").clicked() {
                    close = true;
                }
            });
            ui.painter().hline(whole.x_range(), head.bottom() - 0.5, theme::line(ink.border));

            // the two halves
            ui.painter().rect_filled(right, 0.0, ink.canvas);
            ui.painter().vline(left.right() - 0.5, body.y_range(), theme::line(ink.border));
            let mut l = ui.new_child(egui::UiBuilder::new().max_rect(left.shrink(theme::AC_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
            l.set_clip_rect(left);
            egui::ScrollArea::vertical().id_salt("add_column_fields").auto_shrink([false, false]).show(&mut l, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(theme::AC_GRID_GAP, 0.0);
                fields(ui, &mut state, kind, &ink);
                if let Err(why) = &built {
                    ui.add_space(theme::AC_FIELD_GAP);
                    theme::error_label(ui, why);
                }
            });
            let mut r = ui.new_child(egui::UiBuilder::new().max_rect(right.shrink(theme::AC_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
            r.set_clip_rect(right);
            r.horizontal(|ui| {
                ui.label(small_bold(words::PREVIEW, ink.muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(&state.new_col).font(egui::FontId::new(theme::AC_SMALL, theme::family_mono_semibold())).color(ink.accent));
                });
            });
            r.add_space(theme::AC_PREVIEW_GAP);
            match (&built, &state.preview) {
                (Err(why), _) => theme::error_label(&mut r, why),
                (Ok(_), Some((_, Ok(p)))) => table(&mut r, p, &ink),
                (Ok(_), Some((_, Err(why)))) => theme::error_label(&mut r, why),
                _ => {
                    r.label(egui::RichText::new(words::NO_ROWS).color(ink.muted));
                }
            }

            // footer
            ui.painter().hline(whole.x_range(), foot.top() + 0.5, theme::line(ink.border));
            let mut f = ui.new_child(egui::UiBuilder::new().max_rect(foot.shrink2(egui::vec2(theme::AC_PAD, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
            f.spacing_mut().item_spacing.x = theme::AC_BTN_GAP;
            if f.add_enabled_ui(built.is_ok(), |ui| theme::primary_button(ui, words::APPLY_COLUMN)).inner.clicked() {
                go = true;
            }
            if f.button(words::CANCEL).clicked() {
                close = true;
            }
            f.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(words::NOTE).size(theme::AC_TABLE_TEXT).color(ink.muted)).truncate());
            });
        });
        let mut step = None;
        if go {
            close = true;
            if let Ok(s) = built {
                self.data_tool_format(&s);
                step = Some((s, false));
            }
        }
        self.data_tool = if close { DataToolState::default() } else { state };
        ModalOutcome { close, step }
    }
}
