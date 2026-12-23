//! v6 R1: the Report page's inspector (Author mode), as the prototype draws it: the note on plain-text marks, the slash command
//! cards, the live `{{measure}}` tokens (a click copies one) and the running header and footer. Below them, what the prototype
//! leaves out but the app needs: the header's logo, as-of date and page numbers, the table the measures are worked out on, and the
//! settings of the selected block (what a table or chart shows, a table's unit, a KPI strip's measures, the sign-off's names,
//! and the freeform width and height of U4/U5).

use super::model::{galley, line_h, Mc};
use super::report::{card_label, RepAct};
use super::report_format::fold_head;
use crate::ui::prelude::*;
use micro_parquet::dashboard::ItemUnit;
use micro_parquet::report_studio::DesignBlockKind;

/// The wording of the inspector, in one place.
pub mod words {
    pub const NOTE_TITLE: &str = "Formatting text";
    pub const NOTE: &str = "Select words and use the buttons above the page: font, size, bold, colour, alignment, lists. With nothing selected they change the whole block. You can also type **bold**, _italic_ and [link](url). The PDF looks the same. A page ends at a page break; a page longer than the paper runs on in the PDF.";
    pub const SLASH: &str = "Slash Commands (Click or Type /)";
    pub const TOKENS: &str = "Live {{measure}} Tokens";
    pub const NO_MEASURES: &str = "No measures yet: make one on the Measures page.";
    pub const HEADER_FOOTER: &str = "Running Header & Footer";
    pub const HEADER_HINT: &str = "Header words (the report's name)";
    pub const FOOTER_HINT: &str = "Footer words, e.g. Confidential: management only";
    pub const LOGO: &str = "Logo: ";
    pub const REMOVE_LOGO: &str = "Remove";
    pub const AS_OF: &str = "As-of date in the header";
    pub const PAGE_NUMBERS: &str = "Page n of N in the footer";
    pub const MEASURES_ON: &str = "Measures worked out on";
    pub const AUTOMATIC: &str = "Automatic (the open data table, else the first that fits)";
    pub const SELECTED: &str = "Selected block: ";
    pub const SHOWS: &str = "Shows";
    pub const PICK: &str = "Pick\u{2026}";
    pub const NO_TABS: &str = "No pivot or data tabs yet.";
    pub const NO_CHARTS: &str = "No chart tabs yet.";
    pub const UNIT: &str = "Unit";
    pub const APP_UNIT: &str = "App setting";
    pub const DATA_TAB_UNIT: &str = "A data tab prints every row in its grid's number format.";
    pub const ADD_MEASURE: &str = "Add a measure\u{2026}";
    pub const INSERT_MEASURE: &str = "Insert a measure\u{2026}";
    pub const PREPARED_BY: &str = "Prepared by";
    pub const APPROVED_BY: &str = "Approved by";
    pub const DATE: &str = "Date";
    pub const WIDTH: &str = "Width";
    pub const FULL_WIDTH: &str = "100% (full width)";
    pub const BESIDE: &str = "Beside the block before";
    pub const BESIDE_TIP: &str = "Put this block on the same line as the block before it. Blocks that would not fit share the line equally.";
    pub const HEIGHT: &str = "Height";
    pub const AUTO: &str = "Auto (as tall as its content)";
    pub const SAME_HEIGHT: &str = "Same height as the line";
    pub const MOVE_UP: &str = "Move up";
    pub const MOVE_DOWN: &str = "Move down";
    pub const SENT_CHART: &str = "Sent from Visuals: ";
}

/// The widths the Width list offers (percent) and the heights the Height list offers (mm of the printed page), besides Auto.
const WIDTHS: [u8; 6] = [100, 75, 60, 50, 40, 25];
const HEIGHTS: [u16; 7] = [40, 60, 80, 100, 120, 150, 200];

/// A section head: `text-[10.5px] font-semibold uppercase tracking-wider` in the muted ink.
fn head(ui: &mut egui::Ui, s: &str, m: &Mc) {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &s.to_uppercase(),
        0.0,
        egui::TextFormat { font_id: egui::FontId::new(theme::REP_INSP_HEAD, theme::family_semibold()), color: m.c.muted, extra_letter_spacing: theme::REP_INSP_HEAD * theme::REP_TRACKING_WIDER, line_height: Some(line_h(theme::REP_INSP_HEAD)), ..Default::default() },
    );
    job.wrap.max_width = ui.available_width();
    let g = ui.fonts_mut(|f| f.layout_job(job));
    ui.add(egui::Label::new(g).selectable(false));
    ui.add_space(theme::REP_INSP_HEAD_GAP);
}

/// The rule between sections (`pt-3 border-t`).
fn rule(ui: &mut egui::Ui, m: &Mc) {
    ui.add_space(theme::REP_INSP_GAP);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, theme::line(m.c.border));
    ui.add_space(theme::REP_INSP_RULE_PAD);
}

/// A boxed one-line text field (`w-full px-2 py-1 text-[11px]`).
fn field(ui: &mut egui::Ui, text: &mut String, hint: &str, m: &Mc) -> egui::Response {
    let c = &m.c;
    egui::Frame::NONE
        .fill(c.surface)
        .stroke(theme::line(c.border))
        .corner_radius(egui::epaint::CornerRadiusF32::same(theme::VIS_SELECT_RADIUS))
        .inner_margin(egui::epaint::MarginF32::symmetric(theme::REP_FIELD_PAD.x, theme::REP_FIELD_PAD.y))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .frame(egui::Frame::NONE)
                    .margin(egui::epaint::MarginF32::ZERO)
                    .desired_width(ui.available_width())
                    .font(egui::FontId::proportional(theme::REP_INSP_SMALL))
                    .text_color(c.text)
                    .hint_text(egui::RichText::new(hint).size(theme::REP_INSP_SMALL).color(c.muted)),
            )
        })
        .inner
}

fn small(s: &str, m: &Mc) -> egui::RichText {
    egui::RichText::new(s).size(theme::REP_INSP_SMALL).color(m.c.text2)
}

impl MicroParquetApp {
    /// The inspector at `side` (280 px at the right of the canvas).
    pub(crate) fn report_inspector(&mut self, ui: &mut egui::Ui, side: egui::Rect, m: &Mc, rc: &crate::ui::shell6::ReportCtx, acts: &mut Vec<RepAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        ui.painter().rect_filled(side, 0.0, c.surface);
        ui.painter().vline(side.left() + 0.5, side.y_range(), theme::line(c.border));
        rects.push(("Report inspector".into(), side));
        let inner = egui::Rect::from_min_max(side.min + egui::vec2(1.0, 0.0), side.max);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(inner.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("rep_inspector").auto_shrink([false, false]).show(&mut child, |ui| {
            egui::Frame::NONE.inner_margin(egui::epaint::MarginF32::same(theme::REP_INSP_PAD)).show(ui, |ui| {
                ui.set_width(inner.width() - 2.0 * theme::REP_INSP_PAD);
                ui.spacing_mut().item_spacing.y = 0.0;
                self.report_insp_body(ui, m, rc, acts, rects);
            });
        });
    }

    fn report_insp_body(&mut self, ui: &mut egui::Ui, m: &Mc, rc: &crate::ui::shell6::ReportCtx, acts: &mut Vec<RepAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        let w = ui.available_width();
        // the note and the slash commands fold (the owner's request), and start folded so that the parts below move up
        if fold_head(ui, "note", words::NOTE_TITLE, theme::REP_INSP_HEAD, m, rects) {
            ui.add_space(theme::REP_INSP_HEAD_GAP);
            let note = egui::Frame::NONE.fill(c.elevated).stroke(theme::line(c.border)).corner_radius(egui::epaint::CornerRadiusF32::same(theme::REP_ROUNDED_LG)).inner_margin(egui::epaint::MarginF32::same(theme::REP_INSP_NOTE_PAD)).show(ui, |ui| {
                ui.set_width(w - 2.0 * theme::REP_INSP_NOTE_PAD - 2.0);
                ui.add(egui::Label::new(small(words::NOTE, m)).wrap());
            });
            rects.push(("Report note".into(), note.response.rect));
        }
        ui.add_space(theme::REP_INSP_GAP);

        // the slash commands: a card per block, two to a line
        if fold_head(ui, "slash", words::SLASH, theme::REP_INSP_HEAD, m, rects) {
            ui.add_space(theme::REP_INSP_HEAD_GAP);
            let cw = (w - theme::REP_SLASH_GAP) * 0.5;
            let ch = 2.0 * theme::REP_SLASH_PAD + 2.0 + line_h(theme::REP_SLASH_CMD) + line_h(theme::REP_INSP_SMALL);
            let kinds = DesignBlockKind::starters();
            let lines = kinds.len().div_ceil(2);
            let (grid, _) = ui.allocate_exact_size(egui::vec2(w, lines as f32 * ch + (lines - 1) as f32 * theme::REP_SLASH_GAP), egui::Sense::hover());
            for (k, kind) in kinds.into_iter().enumerate() {
                let r = egui::Rect::from_min_size(grid.min + egui::vec2((k % 2) as f32 * (cw + theme::REP_SLASH_GAP), (k / 2) as f32 * (ch + theme::REP_SLASH_GAP)), egui::vec2(cw, ch));
                let resp = ui.interact(r, egui::Id::unique(("rep_slash", k)), egui::Sense::click());
                ui.painter().rect(r.shrink(0.5), egui::epaint::CornerRadiusF32::same(theme::REP_ROUNDED_LG), c.elevated, theme::line(if resp.hovered() { c.accent } else { c.border }), egui::StrokeKind::Middle);
                let at = r.min + egui::vec2(1.0 + theme::REP_SLASH_PAD, 1.0 + theme::REP_SLASH_PAD);
                ui.painter().galley(at, galley(ui, kind.command(), theme::REP_SLASH_CMD, theme::family_mono_semibold(), c.accent, None), c.accent);
                ui.painter().galley(at + egui::vec2(0.0, line_h(theme::REP_SLASH_CMD)), galley(ui, card_label(&kind), theme::REP_INSP_SMALL, egui::FontFamily::Proportional, c.text, None), c.text);
                rects.push((format!("Slash {}", kind.command()), r));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    acts.push(RepAct::Insert { kind, after: self.shell6.report.blocks.last().map(|b| b.id.clone()) });
                }
        }
        }

        // the live tokens: a click copies one
        rule(ui, m);
        head(ui, words::TOKENS, m);
        if rc.measures.is_empty() {
            ui.add(egui::Label::new(small(words::NO_MEASURES, m)).wrap());
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(theme::REP_CHIP_GAP, theme::REP_CHIP_GAP);
            for name in &rc.measures {
                let token = format!("{{{{{name}}}}}");
                let g = galley(ui, &token, theme::REP_CHIP_TEXT, egui::FontFamily::Monospace, c.text, None);
                let (r, resp) = ui.allocate_exact_size(g.size() + 2.0 * theme::REP_CHIP_PAD, egui::Sense::click());
                ui.painter().rect_filled(r, egui::epaint::CornerRadiusF32::same(theme::REP_CHIP_RADIUS), c.accent_soft);
                if resp.hovered() {
                    ui.painter().rect_stroke(r, egui::epaint::CornerRadiusF32::same(theme::REP_CHIP_RADIUS), egui::Stroke::new(1.0_f32, c.accent), egui::StrokeKind::Middle);
                }
                ui.painter().galley(r.min + theme::REP_CHIP_PAD, g, c.text);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    ui.ctx().copy_text(token.clone());
                    acts.push(RepAct::CopyToken(name.clone()));
                }
            }
        });

        // the running header and footer, and the header's logo, as-of date and page numbers
        rule(ui, m);
        head(ui, words::HEADER_FOOTER, m);
        let r = field(ui, &mut self.shell6.report.title, words::HEADER_HINT, m);
        rects.push(("Header words".into(), r.rect));
        ui.add_space(theme::REP_FIELD_GAP);
        let r = field(ui, &mut self.shell6.report.footer, words::FOOTER_HINT, m);
        rects.push(("Footer words".into(), r.rect));
        ui.add_space(theme::REP_FIELD_GAP);
        let mut remove_logo = false;
        if let Some(l) = &self.shell6.report.logo {
            ui.horizontal(|ui| {
                ui.label(small(&format!("{}{}", words::LOGO, l.name), m));
                remove_logo = ui.small_button(words::REMOVE_LOGO).clicked();
            });
        }
        if remove_logo {
            self.set_report_logo(None);
        }
        let as_of_label = match &rc.as_of {
            Ok(d) => format!("{} ({d})", words::AS_OF),
            Err(_) => words::AS_OF.to_string(),
        };
        let mut show = !self.shell6.report.hide_as_of;
        if crate::ui::kit::controls::checkbox(ui, &mut show, small(&as_of_label, m)).changed() {
            self.shell6.report.hide_as_of = !show;
        }
        if let (Err(why), false) = (&rc.as_of, self.shell6.report.hide_as_of) {
            if why != "being worked out" {
                ui.add(egui::Label::new(egui::RichText::new(format!("No as-of date in the header: {why}.")).size(theme::REP_HEAD_TEXT).color(c.muted)).wrap());
            }
        }
        let mut pages = !self.shell6.report.hide_page_numbers;
        if crate::ui::kit::controls::checkbox(ui, &mut pages, small(words::PAGE_NUMBERS, m)).changed() {
            self.shell6.report.hide_page_numbers = !pages;
        }
        ui.add_space(theme::REP_FIELD_GAP);
        ui.label(small(words::MEASURES_ON, m));
        let open = rc.active_info.as_ref().map(|(t, _, _)| format!("Automatic ({t})")).unwrap_or_else(|| words::AUTOMATIC.to_string());
        let report = &mut self.shell6.report;
        let shown = if report.data_tab.is_empty() { open.clone() } else { rc.data_tabs.iter().find(|(k, _)| *k == report.data_tab).map(|(_, t)| t.clone()).unwrap_or_else(|| format!("{} (not open)", report.data_tab)) };
        crate::ui::kit::controls::combo::from_id_salt("rep_data_tab").width(ui.available_width()).selected_text(egui::RichText::new(shown).size(theme::REP_INSP_SMALL)).show_ui(ui, |ui| {
            ui.selectable_value(&mut report.data_tab, String::new(), open);
            for (k, t) in &rc.data_tabs {
                ui.selectable_value(&mut report.data_tab, k.clone(), t);
            }
        });

        // the selected block's settings
        let Some(sel) = self.shell6.report_selected.clone() else { return };
        let Some(bi) = self.shell6.report.index_of(&sel) else { return };
        let app_unit = micro_parquet::report_studio::item_unit_of(self.num_format);
        let is_data = matches!(&self.shell6.report.blocks[bi].kind, DesignBlockKind::Table { tab } if self.report_data_table_index(tab).is_some());
        let line = self.shell6.report.rows().into_iter().find(|r| r.contains(&bi)).unwrap_or_else(|| vec![bi]);
        let first_in_report = bi == 0;
        let n_blocks = self.shell6.report.blocks.len();
        rule(ui, m);
        let block = &mut self.shell6.report.blocks[bi];
        head(ui, &format!("{}{}", words::SELECTED, block.kind.label()), m);
        let id = block.id.clone();
        let pick_tab = |ui: &mut egui::Ui, tab: &mut String, choices: &[(String, String)], none: &str| {
            ui.label(small(words::SHOWS, m));
            let shown = choices.iter().find(|(k, _)| k == tab).map(|(_, t)| t.clone()).unwrap_or_else(|| if tab.is_empty() { words::PICK.to_string() } else { format!("{tab} (not open)") });
            crate::ui::kit::controls::combo::from_id_salt(("rep_tab", id.as_str())).width(ui.available_width()).selected_text(egui::RichText::new(shown).size(theme::REP_INSP_SMALL)).show_ui(ui, |ui| {
                for (k, t) in choices {
                    ui.selectable_value(tab, k.clone(), t);
                }
            });
            if choices.is_empty() {
                ui.label(small(none, m));
            }
        };
        let insert_token = |ui: &mut egui::Ui, text: &mut String| {
            crate::ui::kit::controls::combo::from_id_salt(("rep_token", id.as_str())).width(ui.available_width()).selected_text(egui::RichText::new(words::INSERT_MEASURE).size(theme::REP_INSP_SMALL)).show_ui(ui, |ui| {
                if rc.measures.is_empty() {
                    ui.label(words::NO_MEASURES);
                }
                for name in &rc.measures {
                    if ui.selectable_label(false, name).clicked() {
                        let t = text.trim_end().to_string();
                        *text = if t.is_empty() { format!("{{{{{name}}}}}") } else { format!("{t} {{{{{name}}}}}") };
                    }
                }
            });
        };
        match &mut block.kind {
            DesignBlockKind::Table { tab } => {
                let choices: Vec<(String, String)> = rc.pivot_tabs.iter().chain(rc.data_tabs.iter()).cloned().collect();
                pick_tab(ui, tab, &choices, words::NO_TABS);
                ui.add_space(theme::REP_FIELD_GAP);
                if is_data {
                    ui.add(egui::Label::new(small(words::DATA_TAB_UNIT, m)).wrap());
                } else {
                    ui.label(small(words::UNIT, m));
                    let label = |u: Option<ItemUnit>| match u {
                        None => format!("{} ({})", words::APP_UNIT, app_unit.label()),
                        Some(u) => u.label().to_string(),
                    };
                    crate::ui::kit::controls::combo::from_id_salt(("rep_unit", id.as_str())).width(ui.available_width()).selected_text(egui::RichText::new(label(block.unit)).size(theme::REP_INSP_SMALL)).show_ui(ui, |ui| {
                        ui.selectable_value(&mut block.unit, None, label(None));
                        for u in ItemUnit::ALL {
                            ui.selectable_value(&mut block.unit, Some(u), label(Some(u)));
                        }
                    });
                }
            }
            DesignBlockKind::Chart { tab } => pick_tab(ui, tab, &rc.chart_tabs, words::NO_CHARTS),
            DesignBlockKind::Extended { chart } => {
                ui.add(egui::Label::new(small(&format!("{}{}", words::SENT_CHART, chart.title), m)).wrap());
            }
            DesignBlockKind::KpiStrip { measures } => {
                let mut drop = None;
                for (k, name) in measures.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(small(name, m));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button(theme::ph::X).on_hover_text("Take this measure off the strip").clicked() {
                                drop = Some(k);
                            }
                        });
                    });
                }
                if let Some(k) = drop {
                    measures.remove(k);
                }
                crate::ui::kit::controls::combo::from_id_salt(("rep_kpi_add", id.as_str())).width(ui.available_width()).selected_text(egui::RichText::new(words::ADD_MEASURE).size(theme::REP_INSP_SMALL)).show_ui(ui, |ui| {
                    if rc.measures.is_empty() {
                        ui.label(words::NO_MEASURES);
                    }
                    for name in &rc.measures {
                        if ui.selectable_label(measures.contains(name), name).clicked() && !measures.contains(name) {
                            measures.push(name.clone());
                        }
                    }
                });
            }
            DesignBlockKind::SignOff { prepared_by, approved_by, date } => {
                for (label, text) in [(words::PREPARED_BY, prepared_by), (words::APPROVED_BY, approved_by), (words::DATE, date)] {
                    ui.label(small(label, m));
                    field(ui, text, label, m);
                    ui.add_space(theme::REP_FIELD_GAP);
                }
            }
            DesignBlockKind::Heading { text } | DesignBlockKind::Callout { text } => insert_token(ui, text),
            DesignBlockKind::Text { template } => insert_token(ui, template),
            DesignBlockKind::Columns { left, .. } => insert_token(ui, left),
            DesignBlockKind::PageBreak => {}
        }

        // the freeform layout: width, beside the block before, height, same height as the line; and moving it
        ui.add_space(theme::REP_FIELD_GAP);
        if !block.kind.full_width_only() {
            let pct = block.width_pct();
            ui.label(small(words::WIDTH, m));
            crate::ui::kit::controls::combo::from_id_salt(("rep_width_list", id.as_str())).width(ui.available_width()).selected_text(egui::RichText::new(format!("{pct}%")).size(theme::REP_INSP_SMALL)).show_ui(ui, |ui| {
                for p in WIDTHS {
                    let label = if p == 100 { words::FULL_WIDTH.to_string() } else { format!("{p}%") };
                    if ui.selectable_label(p == pct, label).clicked() {
                        acts.push(RepAct::Width(id.clone(), p as f32));
                    }
                }
            });
            let in_line = line.len() > 1;
            let mut beside = in_line && line.first() != Some(&bi);
            if ui.add_enabled_ui(!first_in_report, |ui| crate::ui::kit::controls::checkbox(ui, &mut beside, small(words::BESIDE, m))).inner.on_hover_text(words::BESIDE_TIP).changed() {
                acts.push(RepAct::Beside(id.clone(), beside));
            }
            ui.label(small(words::HEIGHT, m));
            let shown = if block.height_mm == 0 { "Auto".to_string() } else { format!("{} mm", block.height_mm) };
            crate::ui::kit::controls::combo::from_id_salt(("rep_height_list", id.as_str())).width(ui.available_width()).selected_text(egui::RichText::new(shown).size(theme::REP_INSP_SMALL)).show_ui(ui, |ui| {
                if ui.selectable_label(block.height_mm == 0, words::AUTO).clicked() {
                    acts.push(RepAct::Height(id.clone(), None));
                }
                for h in HEIGHTS {
                    if ui.selectable_label(block.height_mm == h, format!("{h} mm")).clicked() {
                        acts.push(RepAct::Height(id.clone(), Some(h as f32)));
                    }
                }
            });
            if in_line {
                let mut same = block.same_height;
                if crate::ui::kit::controls::checkbox(ui, &mut same, small(words::SAME_HEIGHT, m)).changed() {
                    acts.push(RepAct::SameHeight(id.clone(), same));
                }
            }
        }
        ui.add_space(theme::REP_FIELD_GAP);
        ui.horizontal(|ui| {
            if ui.add_enabled(bi > 0, egui::Button::new(small(&format!("{} {}", theme::ph::ARROW_UP, words::MOVE_UP), m))).clicked() {
                acts.push(RepAct::Shift(id.clone(), true));
            }
            if ui.add_enabled(bi + 1 < n_blocks, egui::Button::new(small(&format!("{} {}", theme::ph::ARROW_DOWN, words::MOVE_DOWN), m))).clicked() {
                acts.push(RepAct::Shift(id.clone(), false));
            }
        });
    }
}
