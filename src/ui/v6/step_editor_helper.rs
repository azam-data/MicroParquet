//! v6 E3/E5: the reference panel under the step editor (prototype `ide-ref-pane`): snippets and the tables' columns, and
//! the guide of each page's commands. Both columns scroll. Which commands and snippets a page has comes from
//! `steps_lang::complete`, so the panel cannot fall behind the language.

use super::nicknames::words as nick;
use super::step_editor::{Act, EditorTables, Kind, StepEditor};
use crate::ui::prelude::*;
use crate::ui::theme_steplog as t;
use crate::ui::v6::model::{button, button_size, caps, galley, Mc};
use crate::ui::v6::words::steplog as w;
use micro_parquet::steps_lang::{self, complete};

/// A column that scrolls: `body` draws from `origin` and gives back the height it used.
fn scroll_col(ui: &mut egui::Ui, rect: egui::Rect, id: &str, body: impl FnOnce(&mut egui::Ui, egui::Pos2) -> f32) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]).show(&mut child, |ui| {
        let origin = ui.cursor().min;
        let h = body(ui, origin);
        ui.allocate_exact_size(egui::vec2(rect.width(), h), egui::Sense::hover());
    });
}

/// A mode button of the header: accent-soft with an accent border while it is the mode shown.
fn mode_button(ui: &mut egui::Ui, r: egui::Rect, label: &str, on: bool, m: &Mc) -> bool {
    let c = &m.c;
    if on {
        ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(theme::XS_BTN_RADIUS), c.accent_soft, egui::Stroke::new(1.0_f32, c.accent), egui::StrokeKind::Middle);
        let g = galley(ui, label, theme::XS_BTN_TEXT, theme::family_medium(), c.accent, None);
        ui.painter().galley(r.center() - g.size() * 0.5, g, c.accent);
        ui.interact(r, ui.scope_id().with(("slog_mode_on", label)), egui::Sense::click()).clicked()
    } else {
        button(ui, r, label, crate::ui::v6::model::Look::Plain, true, None, m).clicked()
    }
}

pub(super) fn helper(ui: &mut egui::Ui, pane: egui::Rect, ed: &StepEditor, tables: &EditorTables, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
    let c = &m.c;
    let hg = galley(ui, w::REF_TITLE, t::SLOG_PANE_HEAD_TEXT, theme::family_semibold(), c.text, None);
    let hs = button_size(ui, w::HIDE, true);
    let head = egui::Rect::from_min_size(pane.min, egui::vec2(pane.width(), hg.size().y.max(hs.y) + 2.0 * t::SLOG_PANE_HEAD_PAD.y));
    ui.painter().hline(head.x_range(), head.bottom() - 0.5, egui::Stroke::new(1.0_f32, c.border));
    ui.painter().galley(egui::pos2(head.left() + t::SLOG_PANE_HEAD_PAD.x, head.center().y - hg.size().y * 0.5), hg, c.text);
    let hide = egui::Rect::from_min_size(egui::pos2(head.right() - t::SLOG_PANE_HEAD_PAD.x - hs.x, head.center().y - hs.y * 0.5), hs);
    let hot = ui.rect_contains_pointer(hide);
    ui.painter().rect_filled(hide, egui::epaint::CornerRadiusF32::same(theme::XS_BTN_RADIUS), if hot { c.hover } else { egui::Color32::TRANSPARENT });
    let g = galley(ui, w::HIDE, theme::XS_BTN_TEXT, theme::family_medium(), if hot { c.text } else { c.text2 }, None);
    ui.painter().galley(hide.center() - g.size() * 0.5, g, c.text);
    if ui.interact(hide, ui.scope_id().with("slog_hide"), egui::Sense::click()).clicked() {
        acts.push(Act::Panel(super::editor_window::Panel::Helper));
    }
    // E5: Snippets | Guide (the prototype has the snippets only)
    let mut x = hide.left() - t::SLOG_BTN_GAP;
    // the guide is the step language's: the SQL editor has the snippets only
    let modes: &[(&str, bool)] = if ed.kind != Kind::Steps { &[] } else { &[(w::MODE_GUIDE, true), (w::MODE_SNIPPETS, false)] };
    for &(label, guide) in modes {
        let s = button_size(ui, label, true);
        let r = egui::Rect::from_min_size(egui::pos2(x - s.x, head.center().y - s.y * 0.5), s);
        if mode_button(ui, r, label, ed.guide == guide, m) && ed.guide != guide {
            acts.push(Act::Guide(guide));
        }
        rects.push((label.to_string(), r));
        x = r.left() - t::SLOG_BTN_GAP;
    }
    let body = egui::Rect::from_min_max(head.left_bottom(), pane.max);
    let inner = body.shrink(t::SLOG_REF_PAD);
    let col_w = (inner.width() - t::SLOG_REF_GAP) * 0.5;
    let left = egui::Rect::from_min_size(inner.min, egui::vec2(col_w, inner.height()));
    let right = egui::Rect::from_min_max(egui::pos2(left.right() + t::SLOG_REF_GAP, inner.top()), inner.max);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(body));
    child.set_clip_rect(body.intersect(ui.clip_rect()));
    let ui = &mut child;
    let commands = complete::page_commands(&ed.page);
    if ed.guide && ed.kind == Kind::Steps {
        guide_columns(ui, left, right, ed, &commands, m, acts, rects);
    } else {
        snippet_column(ui, left, ed, m, acts, rects);
        tables_column(ui, right, tables, m, acts, rects);
    }
}

/// The note that stands where a page has no commands.
fn note(ui: &mut egui::Ui, rect: egui::Rect, text: &str, m: &Mc) {
    let mut job = egui::text::LayoutJob::simple(text.to_string(), egui::FontId::new(t::SLOG_REF_TEXT, egui::FontFamily::Proportional), m.c.muted, rect.width());
    for s in &mut job.sections {
        s.format.line_height = Some(t::SLOG_REF_TEXT * t::SLOG_RELAXED);
    }
    let g = ui.fonts_mut(|f| f.layout_job(job));
    ui.painter().galley(rect.min, g, m.c.muted);
}

/// The snippets of the page: a title and the command's example, a click puts it in the text.
fn snippet_column(ui: &mut egui::Ui, rect: egui::Rect, ed: &StepEditor, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
    let page = ed.page.as_str();
    let c = &m.c;
    let heading = caps(ui, w::SNIPPETS, t::SLOG_REF_HEADING, c.muted);
    ui.painter().galley(rect.min, heading.clone(), c.muted);
    let top = rect.top() + heading.size().y + t::SLOG_REF_HEADING_MB;
    let list = egui::Rect::from_min_max(egui::pos2(rect.left(), top), rect.max);
    let snippets = if ed.kind != Kind::Steps { ed.snippets.clone() } else { complete::snippets(page).into_iter().map(|(a, b)| (a, b.to_string())).collect() };
    if snippets.is_empty() {
        note(ui, list, &w::page_note(page), m);
        return;
    }
    scroll_col(ui, list, "slog_ref_snip", |ui, o| {
        let mut y = o.y;
        for (title, code) in &snippets {
            let tg = galley(ui, title, t::SLOG_REF_TEXT, theme::family_semibold(), c.accent, Some(list.width() - 2.0 * t::SLOG_SNIP_PAD));
            let cg = galley(ui, code, t::SLOG_SNIP_CODE, egui::FontFamily::Monospace, c.muted, Some(list.width() - 2.0 * t::SLOG_SNIP_PAD));
            let r = egui::Rect::from_min_size(egui::pos2(o.x, y), egui::vec2(list.width(), tg.size().y + t::SLOG_SNIP_CODE_MT + cg.size().y + 2.0 * t::SLOG_SNIP_PAD));
            let resp = ui.interact(r, ui.scope_id().with(("slog_snip", title.as_str())), egui::Sense::click());
            ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(t::SLOG_SNIP_RADIUS), c.elevated, egui::Stroke::new(1.0_f32, if resp.hovered() { c.accent } else { c.border }), egui::StrokeKind::Middle);
            ui.painter().galley(r.min + egui::vec2(t::SLOG_SNIP_PAD, t::SLOG_SNIP_PAD), tg.clone(), c.accent);
            ui.painter().galley(r.min + egui::vec2(t::SLOG_SNIP_PAD, t::SLOG_SNIP_PAD + tg.size().y + t::SLOG_SNIP_CODE_MT), cg, c.muted);
            if resp.clicked() {
                acts.push(Act::Insert(format!("{code}\n")));
            }
            rects.push((format!("snippet:{title}"), r));
            y = r.bottom() + t::SLOG_SNIP_GAP;
        }
        y - o.y
    });
}

/// The tables the code can read and their columns: a click puts the name in the text. Under them the open tables it can't read
/// yet, each with a button that gives it a nickname.
fn tables_column(ui: &mut egui::Ui, rect: egui::Rect, tables: &EditorTables, m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
    let c = &m.c;
    let heading = caps(ui, w::TABLES, t::SLOG_REF_HEADING, c.muted);
    ui.painter().galley(rect.min, heading.clone(), c.muted);
    let list = egui::Rect::from_min_max(egui::pos2(rect.left(), rect.top() + heading.size().y + t::SLOG_REF_HEADING_MB), rect.max);
    scroll_col(ui, list, "slog_ref_tables", |ui, o| {
        let mut y = o.y;
        for (i, (table, cols)) in tables.list.iter().enumerate() {
            // the open table's nickname stands beside `self`, not as a table of its own
            if i > 0 && tables.own.as_ref() == Some(table) {
                continue;
            }
            let shown = match (&tables.own, i) {
                (Some(own), 0) => format!("{table}  ({own})"),
                _ => table.clone(),
            };
            let ng = galley(ui, &shown, t::SLOG_TABLE_NAME, theme::family_mono_semibold(), c.text, Some(list.width()));
            ui.painter().galley(egui::pos2(o.x, y), ng.clone(), c.text);
            y += ng.size().y + t::SLOG_CHIP_GAP;
            let mut x = o.x;
            let mut row_h: f32 = 0.0;
            for col in cols {
                let g = galley(ui, col, t::SLOG_CHIP_TEXT, egui::FontFamily::Monospace, c.text, None);
                let s = g.size() + 2.0 * t::SLOG_CHIP_PAD + egui::vec2(2.0, 2.0);
                if x + s.x > o.x + list.width() && x > o.x {
                    x = o.x;
                    y += row_h + t::SLOG_CHIP_GAP;
                }
                let r = egui::Rect::from_min_size(egui::pos2(x, y), s);
                let resp = ui.interact(r, ui.scope_id().with(("slog_chip", table.as_str(), col.as_str())), egui::Sense::click());
                ui.painter().rect(r, egui::epaint::CornerRadiusF32::same(t::SLOG_CHIP_RADIUS), c.elevated, egui::Stroke::new(1.0_f32, if resp.hovered() { c.accent } else { c.border }), egui::StrokeKind::Middle);
                ui.painter().galley(r.center() - g.size() * 0.5, g, c.text);
                if resp.clicked() {
                    acts.push(Act::Insert(format!("\"{col}\"")));
                }
                x = r.right() + t::SLOG_CHIP_GAP;
                row_h = row_h.max(s.y);
            }
            y += row_h + t::SLOG_TABLE_MB;
        }
        for (id, title) in &tables.unnamed {
            let s = button_size(ui, nick::GIVE, true);
            let g = galley(ui, title, t::SLOG_TABLE_NAME, egui::FontFamily::Proportional, c.muted, Some((list.width() - s.x - t::SLOG_BTN_GAP).max(1.0)));
            let mid = y + s.y * 0.5;
            ui.painter().galley(egui::pos2(o.x, mid - g.size().y * 0.5), g.clone(), c.muted);
            let r = egui::Rect::from_min_size(egui::pos2(o.x + g.size().x + t::SLOG_BTN_GAP, y), s);
            if button(ui, r, nick::GIVE, crate::ui::v6::model::Look::Plain, true, None, m).on_hover_text(nick::GIVE_TIP).clicked() {
                acts.push(Act::Nickname(*id));
            }
            rects.push((format!("nickname:{title}"), r));
            y += s.y + t::SLOG_CHIP_GAP;
        }
        y - o.y
    });
}

/// The guide of the page: its commands on the left, the chosen one (or the rules every command shares) on the right.
#[allow(clippy::too_many_arguments)]
fn guide_columns(ui: &mut egui::Ui, left: egui::Rect, right: egui::Rect, ed: &StepEditor, commands: &[&'static steps_lang::guide::CommandGuide], m: &Mc, acts: &mut Vec<Act>, rects: &mut Vec<(String, egui::Rect)>) {
    let c = &m.c;
    let heading = caps(ui, w::COMMANDS, t::SLOG_REF_HEADING, c.muted);
    ui.painter().galley(left.min, heading.clone(), c.muted);
    let list = egui::Rect::from_min_max(egui::pos2(left.left(), left.top() + heading.size().y + t::SLOG_REF_HEADING_MB), left.max);
    if commands.is_empty() {
        note(ui, list, &w::page_note(&ed.page), m);
        return;
    }
    scroll_col(ui, list, "slog_ref_cmds", |ui, o| {
        let mut y = o.y;
        for cmd in commands {
            let on = ed.guide_cmd.as_deref() == Some(cmd.name);
            let g = galley(ui, cmd.name, t::SLOG_TABLE_NAME, if on { theme::family_mono_semibold() } else { egui::FontFamily::Monospace }, if on { c.accent } else { c.text }, Some(list.width() - 2.0 * t::SLOG_ROW_PAD.x));
            let r = egui::Rect::from_min_size(egui::pos2(o.x, y), egui::vec2(list.width(), g.size().y + 2.0 * t::SLOG_CHIP_PAD.y));
            let resp = ui.interact(r, ui.scope_id().with(("slog_cmd", cmd.name)), egui::Sense::click());
            if on {
                ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(t::SLOG_ROW_RADIUS), c.accent_soft);
            } else if resp.hovered() {
                ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(t::SLOG_ROW_RADIUS), c.elevated);
            }
            ui.painter().galley(egui::pos2(r.left() + t::SLOG_ROW_PAD.x, r.center().y - g.size().y * 0.5), g, if on { c.accent } else { c.text });
            if resp.clicked() {
                acts.push(Act::GuideCmd(cmd.name.to_string()));
            }
            rects.push((format!("cmd:{}", cmd.name), r));
            y = r.bottom();
        }
        y - o.y
    });
    let heading = caps(ui, ed.guide_cmd.as_deref().unwrap_or(w::GUIDE_GENERAL), t::SLOG_REF_HEADING, c.muted);
    ui.painter().galley(right.min, heading.clone(), c.muted);
    let text = match ed.guide_cmd.as_deref().and_then(steps_lang::command) {
        Some(cmd) => steps_lang::guide::command_text(cmd),
        None => steps_lang::guide::GENERAL.to_string(),
    };
    let box_ = egui::Rect::from_min_max(egui::pos2(right.left(), right.top() + heading.size().y + t::SLOG_REF_HEADING_MB), right.max);
    scroll_col(ui, box_, "slog_ref_text", |ui, o| {
        let family = if ed.guide_cmd.is_some() { egui::FontFamily::Monospace } else { egui::FontFamily::Proportional };
        let mut job = egui::text::LayoutJob::simple(text, egui::FontId::new(if ed.guide_cmd.is_some() { t::SLOG_SNIP_CODE } else { t::SLOG_REF_TEXT }, family), c.text, box_.width());
        for s in &mut job.sections {
            s.format.line_height = Some(s.format.font_id.size * t::SLOG_RELAXED);
        }
        let g = ui.fonts_mut(|f| f.layout_job(job));
        let h = g.size().y;
        ui.painter().galley(o, g, c.text);
        h
    });
}
