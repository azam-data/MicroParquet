//! v6 D6: the Steps tab of the Data page as the v6 prototype draws it (`renderDataRightInspector`): numbered cards, each with
//! its step's name and its written line in the step language, the source first; a ✕ on a hovered card deletes the step (Undo
//! brings it back); one "Edit Full Pipeline Script" button at the foot opens the step log editor.
//!
//! What the old list did and the prototype has no place for (edit, move, turn off, duplicate, insert after) is on the card's
//! right-click menu; a double-click edits the step. A broken step's card is red with its reason under it.

use crate::ui::prelude::*;
use micro_parquet::commands::CommandId;

pub mod words {
    /// Under a greyed-out "Edit…": why, and what to do.
    pub const EDIT_AS_TEXT: &str = "No window for this step: change it with Edit Full Pipeline Script";
    pub const TURN_ON_TO_EDIT: &str = "Turn the step on to edit it";
    pub const EDIT_PIPELINE: &str = "Edit Full Pipeline Script";
    pub const EDIT_PIPELINE_TIP: &str = "Open every step of this table as text in the step editor";
    pub const DELETE_TIP: &str = "Delete step (Ctrl+Z brings it back)";
    pub const NOT_RUN: &str = "Not run: an earlier step is broken.";
    pub const OFF: &str = "(off)";
    pub const SOURCE: &str = "Source";
    pub const SOURCE_TIP: &str = "The file this table is read from. Right-click for its columns and types.";
}

/// What the cards asked for this frame.
enum CardAct {
    Edit(usize),
    Up(usize),
    Down(usize),
    Skip(usize),
    Duplicate(usize),
    Delete(usize),
    InsertAfter(usize),
    Select(usize),
    Schema,
    Pipeline,
}

impl MicroParquetApp {
    /// The Steps tab in the new shell.
    pub(crate) fn render_step_cards6(&mut self, ui: &mut egui::Ui, panel_h: f32, ctx: &egui::Context) {
        let c = super::shell_colours(self.dark_mode);
        let mut act: Option<CardAct> = None;
        let mut card_rects: Vec<egui::Rect> = Vec::new();
        let mut named: Vec<(String, egui::Rect)> = Vec::new();
        let top = ui.min_rect().top();
        let Some(tab) = self.tabs.get(self.active_tab) else { return };
        let selected = self.selected_step;
        egui::Frame::NONE.inner_margin(egui::epaint::MarginF32::same(theme::DP_STEPS_PAD)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = theme::DP_STEPS_GAP;
            let w = ui.available_width();
            // the source, as the step language names its table
            let source_name = match &tab.source {
                TabSource::SingleFile { path, .. } => std::path::Path::new(path).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_else(|| tab.title.clone()),
                _ => tab.title.clone(),
            };
            let header = micro_parquet::steps_lang::log::write_header(&micro_parquet::steps_lang::log::bare_recipe(&tab.title, Vec::new()), false);
            let src = card(ui, w, &c, None, &format!("{} ({})", words::SOURCE, source_name), &header, None, false, false, false);
            card_rects.push(src.rect);
            let src = src.on_hover_text(words::SOURCE_TIP);
            crate::ui::kit::overlays::context_menu_keep_open(&src, |ui| {
                if ui.button("Columns & types\u{2026}").clicked() {
                    act = Some(CardAct::Schema);
                    ui.close();
                }
            });
            for (i, step) in tab.steps.iter().enumerate() {
                let issue = tab.issues.iter().find(|x| x.index == i);
                let beyond = tab.issues.first().is_some_and(|f| i > f.index);
                let skipped = step.is_skipped();
                let unavailable = step.is_unavailable();
                let (code, note) = if let TransformStep::Unavailable { kind, .. } = step.inner() {
                    (format!("Unavailable step (needs the Banking add-on): {}", kind), None)
                } else {
                    (micro_parquet::steps_lang::write_step(step), issue.map(|x| x.reason.clone()).or(if beyond { Some(words::NOT_RUN.to_string()) } else { None }))
                };
                let mut title = step.title().to_string();
                if skipped {
                    title = format!("{title} {}", words::OFF);
                }
                let resp = card(ui, w, &c, Some(i + 1), &title, &code, note.as_deref(), issue.is_some(), skipped || beyond || unavailable, selected == Some(i));
                card_rects.push(resp.rect);
                // ✕ on the hovered card
                if resp.hovered() || ui.rect_contains_pointer(resp.rect) {
                    let x_rect = egui::Rect::from_min_size(egui::pos2(resp.rect.right() - theme::DP_CARD_PAD - theme::DP_CARD_X, resp.rect.top() + theme::DP_CARD_PAD), egui::vec2(theme::DP_CARD_X, theme::DP_CARD_X * theme::DP_LINE));
                    let x = ui.interact(x_rect, ui.scope_id().with(("step6_x", i)), egui::Sense::click());
                    ui.painter().text(x_rect.center(), egui::Align2::CENTER_CENTER, theme::ph::X, egui::FontId::proportional(theme::DP_CARD_X), if x.hovered() { theme::tokens(self.dark_mode).danger } else { c.muted });
                    named.push((format!("delete {i}"), x_rect));
                    if x.on_hover_text(words::DELETE_TIP).clicked() {
                        act = Some(CardAct::Delete(i));
                    }
                }
                if act.is_none() {
                    if resp.double_clicked() && !skipped && !unavailable && crate::ui::step_edit::step_is_editable(step) {
                        act = Some(CardAct::Edit(i));
                    } else if resp.clicked() {
                        act = Some(CardAct::Select(i));
                    }
                }
                let n = tab.steps.len();
                crate::ui::kit::overlays::context_menu_keep_open(&resp, |ui| {
                    let editable = !skipped && !unavailable && crate::ui::step_edit::step_is_editable(step);
                    let mut item = |ui: &mut egui::Ui, on: bool, label: &str, a: CardAct| {
                        if ui.add_enabled(on, egui::Button::new(label)).clicked() {
                            act = Some(a);
                            ui.close();
                        }
                    };
                    item(ui, editable, "Edit\u{2026}", CardAct::Edit(i));
                    if !editable {
                        ui.label(egui::RichText::new(if skipped { words::TURN_ON_TO_EDIT } else { words::EDIT_AS_TEXT }).size(theme::TEXT_CONTROL_SMALL).color(c.muted));
                    }
                    item(ui, i > 0, "Move up", CardAct::Up(i));
                    item(ui, i + 1 < n, "Move down", CardAct::Down(i));
                    item(ui, !unavailable, if skipped { "Turn on" } else { "Turn off (skip)" }, CardAct::Skip(i));
                    item(ui, !unavailable, "Duplicate", CardAct::Duplicate(i));
                    item(ui, true, "Insert the next step after this one", CardAct::InsertAfter(i));
                    ui.separator();
                    item(ui, true, "Delete", CardAct::Delete(i));
                });
            }
            // the foot: one button, at the bottom of the panel when there is room
            let used = ui.min_rect().bottom() - top;
            let foot_h = theme::DP_FOOT_BTN_H + 2.0 * theme::DP_FOOT_PAD;
            let left = panel_h - used - foot_h - theme::DP_STEPS_PAD;
            if left > 0.0 {
                ui.add_space(left);
            }
            let line_y = ui.cursor().top() - theme::DP_STEPS_GAP * 0.5;
            let full = ui.max_rect();
            ui.painter().hline((full.left() - theme::DP_STEPS_PAD)..=(full.right() + theme::DP_STEPS_PAD), line_y, egui::Stroke::new(1.0_f32, c.border));
            ui.add_space(theme::DP_FOOT_PAD - theme::DP_STEPS_GAP);
            let (r, resp) = ui.allocate_exact_size(egui::vec2(w, theme::DP_FOOT_BTN_H), egui::Sense::click());
            ui.painter().rect(r, theme::DP_CARD_RADIUS * 0.8, if resp.hovered() { c.hover } else { c.surface }, egui::Stroke::new(1.0_f32, if resp.hovered() { c.border_strong } else { c.border }), egui::StrokeKind::Middle);
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, words::EDIT_PIPELINE, egui::FontId::new(theme::TEXT_RIBBON_BTN, theme::family_medium()), c.text);
            named.push(("pipeline".to_string(), r));
            if resp.on_hover_text(words::EDIT_PIPELINE_TIP).clicked() {
                act = Some(CardAct::Pipeline);
            }
        });
        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("steps_report"), crate::ui::steps::StepsReport { cards: card_rects, named_buttons: named }));
        match act {
            Some(CardAct::Select(i)) => {
                self.selected_step = if self.selected_step == Some(i) { None } else { Some(i) };
                self.confirm_delete_step = None;
            }
            Some(CardAct::Edit(i)) => self.edit_step_dialog(i),
            Some(CardAct::Up(i)) => self.edit_steps("Step moved up.", |s| micro_parquet::steps_edit::move_up(s, i).map(Some)),
            Some(CardAct::Down(i)) => self.edit_steps("Step moved down.", |s| micro_parquet::steps_edit::move_down(s, i).map(Some)),
            Some(CardAct::Skip(i)) => self.edit_steps("Step turned on or off.", |s| micro_parquet::steps_edit::toggle_skip(s, i).map(|_| Some(i))),
            Some(CardAct::Duplicate(i)) => self.edit_steps("Step duplicated.", |s| micro_parquet::steps_edit::duplicate_step(s, i).map(Some)),
            Some(CardAct::Delete(i)) => self.edit_steps("Step deleted.", |s| micro_parquet::steps_edit::delete_step(s, i).map(|_| None)),
            Some(CardAct::InsertAfter(i)) => {
                self.selected_step = Some(i);
                self.insert_after = Some(i);
                self.status_message = "The next step you apply from the ribbon goes after this one.".to_string();
            }
            Some(CardAct::Schema) => self.open_schema_modal_for_active_tab(),
            Some(CardAct::Pipeline) => self.run_command(ctx, CommandId::StepEditor),
            None => {}
        }
    }
}

/// One card (`p-2 rounded-lg pv-elevated border`): "n." in the accent and the name, then the written line, cut with "…".
#[allow(clippy::too_many_arguments)]
fn card(ui: &mut egui::Ui, w: f32, c: &super::ShellColours, n: Option<usize>, title: &str, code: &str, note: Option<&str>, error: bool, dim: bool, selected: bool) -> egui::Response {
    let danger = theme::tokens(c.dark).danger;
    let pad = theme::DP_CARD_PAD;
    let title_h = theme::DP_CARD_TITLE * theme::DP_LINE;
    let code_h = theme::DP_CARD_NUM * theme::DP_LINE;
    let inner_w = w - 2.0 * pad - theme::DP_CARD_X - theme::DP_CARD_NUM_GAP;
    let note_g = note.map(|t| ui.painter().layout(t.to_string(), egui::FontId::proportional(theme::DP_CARD_NUM), if error { danger } else { c.muted }, inner_w));
    let h = 2.0 + 2.0 * pad + title_h + theme::DP_CARD_CODE_GAP + code_h + note_g.as_ref().map_or(0.0, |g| g.size().y + theme::DP_CARD_CODE_GAP);
    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    let border = if error { danger } else if selected { c.accent } else { c.border };
    ui.painter().rect(r, theme::DP_CARD_RADIUS, c.elevated, egui::Stroke::new(1.0_f32, border), egui::StrokeKind::Middle);
    let p = ui.painter().with_clip_rect(r.shrink(1.0));
    let x0 = r.left() + pad;
    let mut y = r.top() + 1.0 + pad;
    // the step's number, as the messages, the preview of a broken step and the Advanced Step Editor give it; the source is
    // not a step, so it has none
    let num_w = n.map_or(0.0, |n| {
        let ng = p.layout_no_wrap(format!("{n}."), egui::FontId::monospace(theme::DP_CARD_NUM), c.accent);
        let num_w = ng.size().x;
        p.galley(egui::pos2(x0, y + (title_h - ng.size().y) * 0.5), ng, c.accent);
        num_w + theme::DP_CARD_NUM_GAP
    });
    let title_col = if error { danger } else if dim { c.muted } else { c.text };
    let tx = x0 + num_w;
    let tg = elided(ui, title, egui::FontId::new(theme::DP_CARD_TITLE, theme::family_medium()), title_col, r.right() - pad - theme::DP_CARD_X - theme::DP_CARD_NUM_GAP - tx);
    p.galley(egui::pos2(tx, y + (title_h - tg.size().y) * 0.5), tg, title_col);
    y += title_h + theme::DP_CARD_CODE_GAP;
    let cg = elided(ui, code, egui::FontId::monospace(theme::DP_CARD_NUM), c.muted, r.right() - pad - x0);
    p.galley(egui::pos2(x0, y + (code_h - cg.size().y) * 0.5), cg, c.muted);
    y += code_h + theme::DP_CARD_CODE_GAP;
    if let Some(g) = note_g {
        p.galley(egui::pos2(x0, y), g, danger);
    }
    resp
}

/// The text on one line, cut with "…" to fit `max_w` (the prototype's `truncate`).
fn elided(ui: &egui::Ui, text: &str, font: egui::FontId, color: egui::Color32, max_w: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_w.max(1.0));
    ui.fonts_mut(|f| f.layout_job(job))
}

impl MicroParquetApp {
    /// The Steps / Column switch at the top of the side panel (`.pv-seg w-full grid grid-cols-2` in `p-2 border-b`); SQL,
    /// Chart and Analytics join it only while one of them is open. Returns the tab clicked.
    pub(crate) fn side_switch6(&self, ui: &mut egui::Ui, visible: &[crate::ui::steps::RightTab], n_steps: usize) -> Option<crate::ui::steps::RightTab> {
        use crate::ui::steps::RightTab;
        let c = super::shell_colours(self.dark_mode);
        let shown: Vec<RightTab> = visible.iter().copied().filter(|t| matches!(t, RightTab::Steps | RightTab::Column) || *t == self.right_tab).collect();
        let font = egui::FontId::new(theme::DP_SEG_TEXT, theme::family_medium());
        let seg_h = theme::DP_SEG_TEXT * theme::DP_LINE + 2.0 * theme::DP_SEG_BTN_PAD_Y + 2.0 * theme::DP_SEG_PAD + 2.0;
        let (head, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), seg_h + 2.0 * theme::DP_SEG_HEAD_PAD + 1.0), egui::Sense::hover());
        ui.painter().hline(head.x_range(), head.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
        let seg = egui::Rect::from_min_size(head.min + egui::vec2(theme::DP_SEG_HEAD_PAD, theme::DP_SEG_HEAD_PAD), egui::vec2(head.width() - 2.0 * theme::DP_SEG_HEAD_PAD, seg_h));
        ui.painter().rect(seg, theme::DP_SEG_RADIUS, c.elevated, egui::Stroke::new(1.0_f32, c.border), egui::StrokeKind::Middle);
        let n = shown.len().max(1) as f32;
        let inner = seg.shrink(1.0 + theme::DP_SEG_PAD);
        let bw = (inner.width() - (n - 1.0) * theme::DP_SEG_PAD) / n;
        let mut picked = None;
        for (i, t) in shown.iter().enumerate() {
            let r = egui::Rect::from_min_size(egui::pos2(inner.left() + i as f32 * (bw + theme::DP_SEG_PAD), inner.top()), egui::vec2(bw, inner.height()));
            let on = *t == self.right_tab;
            let resp = ui.interact(r, egui::Id::unique(("side_switch6", i)), egui::Sense::click());
            if on {
                ui.painter().rect_filled(r.translate(egui::vec2(0.0, 1.0)), theme::DP_SEG_BTN_RADIUS, c.shadow);
                ui.painter().rect_filled(r, theme::DP_SEG_BTN_RADIUS, c.surface);
            }
            let label = if *t == RightTab::Steps { format!("Steps ({})", n_steps) } else { t.name().to_string() };
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, label, font.clone(), if on || resp.hovered() { c.text } else { c.text2 });
            if resp.clicked() {
                picked = Some(*t);
            }
        }
        picked
    }
}
