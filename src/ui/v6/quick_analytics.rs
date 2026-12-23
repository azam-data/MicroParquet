//! v6 D3: the Quick Analytics drawer ("Data checks drawer"), drawn as the prototype's `renderQuickAnalyticsDrawer`
//! (Pivotry-v6.html): a 460 px panel that slides over the right of the window, with three tiles, the Data checks card, the five
//! biggest contributors and the Benford first-digit check.
//!
//! One job: lay the drawer out. The numbers come from `micro_parquet::quick_analytics` (worked out over the whole result of the
//! tab on a worker); the three data checks open the existing tools.
use super::{shell_colours, ShellColours};
use crate::ui::prelude::*;
use crate::ui::theme as th;
use micro_parquet::commands::CommandId;
use micro_parquet::quick_analytics::{benford_expected, QuickStats};
use micro_parquet::tab_jobs::{compute_tab_quick_stats, QuickStatsRequest, QuickStatsResult};

/// The drawer's wording (one place).
pub mod words {
    pub const TITLE: &str = "Quick Analytics Diagnostics";
    pub const NULLS_DUPES: &str = "Nulls / Dupes";
    pub const OUTLIERS: &str = "Outliers (>2\u{3c3})";
    pub const CHECKS: &str = "Data checks";
    pub const SCORECARD: &str = "Data-quality scorecard";
    #[cfg(feature = "banking")]
    pub const AUDITOR: &str = "Dirty-data auditor";
    pub const MOM: &str = "Month-on-month variance & commentary";
    pub const RUN: &str = "Run";
    pub const BENFORD: &str = "Benford's Law First-Digit Check";
    pub const ACTUAL_VS_EXPECTED: &str = "Actual vs Expected";
    pub const WORKING: &str = "Working out the numbers\u{2026}";
    pub const NO_TABLE: &str = "Open a table to see its diagnostics.";
    pub fn skew(column: &str) -> String {
        format!("{column} Skew")
    }
    pub fn top(share: String) -> String {
        format!("Top 5 Contributors ({share})")
    }
    pub fn tabs(n: usize) -> String {
        format!("{n} tab{}", if n == 1 { "" } else { "s" })
    }
    pub const OUTLIERS_TIP: &str = "Values above the average plus two standard deviations.";
    pub const NULLS_TIP: &str = "Empty cells in the whole table / rows that repeat an earlier row exactly.";
}

/// The drawer's state.
#[derive(Default, Debug)]
pub struct QuickState {
    pub open: bool,
    /// The tab the numbers are of, and the numbers (or the plain reason there are none).
    pub tab_id: Option<u64>,
    pub stats: Option<QuickStats>,
    pub error: Option<String>,
    /// A worker is still calculating.
    pub pending: bool,
    /// Where the panel was drawn last frame (the tests read it).
    pub rect: Option<egui::Rect>,
    /// The three data-check buttons, by name, last frame.
    pub buttons: Vec<(String, egui::Rect)>,
}

impl QuickState {
    pub fn fail(&mut self, msg: String) {
        self.pending = false;
        self.stats = None;
        self.error = Some(msg);
    }
}

/// `0.98`-style number for the skew tile.
fn skew_text(v: Option<f64>) -> String {
    match v {
        Some(x) => format!("{x:.2}"),
        None => micro_parquet::numfmt::NO_NUMBER.to_string(),
    }
}

impl MicroParquetApp {
    /// Opens the drawer and asks for the numbers of the active table.
    pub(crate) fn open_quick_analytics(&mut self) {
        self.shell6.quick.open = true;
        self.shell6.quick.error = None;
        self.submit_quick_stats();
    }

    fn submit_quick_stats(&mut self) {
        let Some(tab) = self.tabs.get(self.active_tab) else {
            self.shell6.quick.stats = None;
            return;
        };
        let exec = tab.exec_steps.min(tab.steps.len());
        let req = QuickStatsRequest {
            tab_id: tab.id,
            source: tab.source.clone(),
            steps: tab.steps[..exec].to_vec(),
            selected: self.selected_column.clone(),
            control: tab.control_col.clone(),
            temp_dir: self.paths.temp_dir.clone(),
        };
        self.shell6.quick.tab_id = Some(tab.id);
        self.shell6.quick.pending = true;
        let key = JobKey::tab(JobKind::Quick, tab.id);
        self.jobs.submit(key, "Quick Analytics", false, move |ctx| compute_tab_quick_stats(req, ctx).map(|r| JobOutput::QuickStats(Box::new(r))));
    }

    /// A finished worker: the numbers (or the reason) go to the drawer when they are of the table it shows.
    pub(crate) fn apply_quick_stats(&mut self, r: QuickStatsResult) {
        let q = &mut self.shell6.quick;
        if q.tab_id != Some(r.tab_id) {
            return;
        }
        q.pending = false;
        match r.outcome {
            Ok(s) => {
                q.stats = Some(s);
                q.error = None;
            }
            Err(e) => {
                q.stats = None;
                q.error = Some(e);
            }
        }
    }

    /// Draws the drawer when it is open. Called once a frame, with the other overlays.
    pub(crate) fn render_quick_analytics(&mut self, ctx: &egui::Context) {
        if !self.shell6.quick.open {
            self.shell6.quick.rect = None;
            return;
        }
        let c = shell_colours(self.dark_mode);
        let screen = ctx.content_rect();
        let mut close = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        // the scrim (--scrim); a click on it closes the drawer
        let scrim = egui::Area::new(egui::Id::unique("qa_scrim")).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
            let (rect, r) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter().rect_filled(rect, 0.0, th::search_scrim(self.dark_mode));
            r
        });
        let width = th::QA_W.min(screen.width() * th::QA_MAX_VW);
        let panel = egui::Rect::from_min_size(egui::pos2(screen.right() - width, screen.top()), egui::vec2(width, screen.height()));
        let mut run: Option<CommandId> = None;
        egui::Area::new(egui::Id::unique("qa_panel")).order(egui::Order::Foreground).fixed_pos(panel.min).show(ctx, |ui| {
            ui.set_clip_rect(panel);
            // --shadow-lg, falling to the left of the panel (stacked tints: egui's blurred shadow does not do a one-sided edge)
            for i in 0..12u8 {
                let w = 3.0 * (i as f32 + 1.0);
                let r = egui::Rect::from_min_max(egui::pos2(panel.left() - w, panel.top()), egui::pos2(panel.left(), panel.bottom()));
                ui.painter().rect_filled(r, 0.0, egui::Color32::from_rgba_unmultiplied(15, 23, 42, 4));
            }
            ui.painter().rect_filled(panel, 0.0, c.surface);
            ui.painter().vline(panel.left() + 0.5, panel.y_range(), th::line(c.border));
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let inner = egui::Rect::from_min_max(egui::pos2(panel.left() + 1.0, panel.top()), panel.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                self.qa_header(ui, inner.width(), &c, &mut close);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                    let body = ui.available_width() - 2.0 * th::QA_BODY_PAD;
                    ui.add_space(th::QA_BODY_PAD);
                    ui.horizontal(|ui| {
                        ui.add_space(th::QA_BODY_PAD);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                            self.qa_body(ui, body, &c, &mut run);
                        });
                    });
                    ui.add_space(th::QA_BODY_PAD);
                });
            });
        });
        self.shell6.quick.rect = Some(panel);
        if scrim.inner.clicked() && !panel.contains(scrim.inner.interact_pointer_pos().unwrap_or_default()) {
            close = true;
        }
        if let Some(cmd) = run {
            close = true;
            self.run_command(ctx, cmd);
        }
        if close {
            self.shell6.quick.open = false;
            self.shell6.quick.rect = None;
        }
    }

    fn qa_header(&mut self, ui: &mut egui::Ui, width: f32, c: &ShellColours, close: &mut bool) {
        let h = th::QA_HEAD_PAD_Y * 2.0 + th::QA_TITLE * 1.5;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, h), egui::Sense::hover());
        let p = ui.painter();
        let font = egui::FontId::new(th::QA_TITLE, th::family_semibold());
        // the prototype's bolt emoji, a colour picture
        let side = crate::ui::emoji::width(th::QA_TITLE);
        let bolt = egui::Rect::from_min_size(egui::pos2(rect.left() + th::QA_HEAD_PAD_X, rect.center().y - side * 0.5), egui::vec2(side, side));
        crate::ui::emoji::paint(ui, crate::ui::emoji::BOLT, bolt);
        ui.painter().text(egui::pos2(bolt.right() + th::QA_TILE_GAP, rect.center().y), egui::Align2::LEFT_CENTER, words::TITLE, font, c.text);
        p.hline(rect.x_range(), rect.bottom() - 0.5, th::line(c.border));
        let x = egui::Rect::from_center_size(egui::pos2(rect.right() - th::QA_HEAD_PAD_X - th::QA_CLOSE.x / 2.0, rect.center().y), th::QA_CLOSE);
        let r = ui.interact(x, egui::Id::unique("qa_close"), egui::Sense::click());
        if r.hovered() {
            ui.painter().rect_filled(x, th::SHELL_BTN_RADIUS, c.hover);
        }
        ui.painter().text(x.center(), egui::Align2::CENTER_CENTER, th::ph::X, egui::FontId::new(th::TEXT_SHELL_BTN, egui::FontFamily::Proportional), c.text);
        if r.clicked() {
            *close = true;
        }
    }

    fn qa_body(&mut self, ui: &mut egui::Ui, w: f32, c: &ShellColours, run: &mut Option<CommandId>) {
        let n_tabs = self.tabs.len();
        let (stats, error, pending) = (self.shell6.quick.stats.clone(), self.shell6.quick.error.clone(), self.shell6.quick.pending);
        if self.tabs.is_empty() {
            qa_note(ui, w, words::NO_TABLE, c.muted);
            return;
        }
        if let Some(e) = &error {
            qa_note(ui, w, e, c.warn);
        } else if stats.is_none() && pending {
            qa_note(ui, w, words::WORKING, c.muted);
        }
        let fmt = |app: &MicroParquetApp, col: &str, v: f64| {
            let spec = app.tabs.get(app.active_tab).and_then(|t| t.col_formats.get(col));
            micro_parquet::models::format_metric_value(v, col, spec, app.num_format, 1)
        };
        if let Some(s) = &stats {
            // three tiles
            let tw = (w - 2.0 * th::QA_TILE_GAP) / 3.0;
            let tiles = [
                (words::NULLS_DUPES.to_string(), format!("{} / {}", s.nulls, s.dupes), s.nulls + s.dupes == 0, words::NULLS_TIP),
                (words::skew(&s.column), skew_text(s.skew), false, ""),
                (words::OUTLIERS.to_string(), s.outliers.to_string(), false, words::OUTLIERS_TIP),
            ];
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = th::QA_TILE_GAP;
                for (label, value, accent, tip) in tiles {
                    let r = qa_tile(ui, tw, &label, &value, if accent { c.accent } else { c.text }, c);
                    if !tip.is_empty() {
                        r.on_hover_text(tip);
                    }
                }
            });
            ui.add_space(th::QA_GAP);
        }
        // Data checks
        let mut buttons = Vec::new();
        qa_card(ui, w, c, |ui, iw| {
            qa_card_title(ui, iw, words::CHECKS, c);
            ui.add_space(th::QA_TILE_GAP);
            let mut checks: Vec<(&str, String, bool, CommandId)> = vec![(words::SCORECARD, words::RUN.to_string(), false, CommandId::DqScorecard)];
            #[cfg(feature = "banking")]
            checks.push((words::AUDITOR, words::RUN.to_string(), false, CommandId::Audit));
            checks.push((words::MOM, words::tabs(n_tabs), true, CommandId::MomVariance));
            for (i, (label, hint, muted, cmd)) in checks.into_iter().enumerate() {
                if i > 0 {
                    ui.add_space(th::QA_ROW_GAP);
                }
                let (rect, r) = ui.allocate_exact_size(egui::vec2(iw, th::QA_BTN_H), egui::Sense::click());
                let p = ui.painter();
                p.rect(rect, th::SHELL_BTN_RADIUS, if r.hovered() { c.hover } else { c.surface }, th::line(c.border), egui::StrokeKind::Middle);
                let font = egui::FontId::new(th::QA_ROW_TEXT, th::family_medium());
                p.text(egui::pos2(rect.left() + 7.8125, rect.center().y), egui::Align2::LEFT_CENTER, label, font, c.text);
                let hfont = egui::FontId::new(th::QA_ROW_TEXT, if muted { th::family_medium() } else { th::family_semibold() });
                p.text(egui::pos2(rect.right() - 7.8125, rect.center().y), egui::Align2::RIGHT_CENTER, hint, hfont, if muted { c.muted } else { c.accent });
                buttons.push((label.to_string(), rect));
                if r.clicked() {
                    *run = Some(cmd);
                }
            }
        });
        self.shell6.quick.buttons = buttons;
        let Some(s) = &stats else { return };
        // Top 5 contributors
        ui.add_space(th::QA_GAP);
        qa_card(ui, w, c, |ui, iw| {
            let share = micro_parquet::models::format_with_commas(s.top_share(), 2);
            qa_card_title(ui, iw, &words::top(format!("{share}%")), c);
            ui.add_space(th::QA_TILE_GAP);
            for (i, t) in s.top.iter().enumerate() {
                if i > 0 {
                    ui.add_space(th::QA_ROW_GAP);
                }
                let row_h = th::QA_ROW_TEXT * 1.5;
                let (rect, _) = ui.allocate_exact_size(egui::vec2(iw, row_h), egui::Sense::hover());
                let font = egui::FontId::new(th::QA_ROW_TEXT, egui::FontFamily::Proportional);
                let value = format!("{} ({:.1}%)", fmt(self, &s.column, t.value), t.pct);
                let p = ui.painter();
                let vr = p.text(egui::pos2(rect.right(), rect.center().y), egui::Align2::RIGHT_CENTER, value, egui::FontId::new(th::QA_ROW_TEXT, egui::FontFamily::Monospace), c.text);
                let max_w = (vr.left() - rect.left() - th::QA_TILE_GAP).max(10.0);
                let label = fit_text(ui, &t.label, &font, max_w);
                ui.painter().text(egui::pos2(rect.left(), rect.center().y), egui::Align2::LEFT_CENTER, label, font, c.text);
                ui.add_space(1.5625);
                let (bar, _) = ui.allocate_exact_size(egui::vec2(iw, th::QA_BAR_H), egui::Sense::hover());
                ui.painter().rect_filled(bar, th::QA_BAR_H / 2.0, c.surface);
                let fill = (t.pct * 5.0).clamp(0.0, 100.0) as f32 / 100.0;
                ui.painter().rect_filled(egui::Rect::from_min_size(bar.min, egui::vec2(bar.width() * fill, bar.height())), th::QA_BAR_H / 2.0, c.accent);
            }
            if s.top.is_empty() {
                ui.label(egui::RichText::new(micro_parquet::numfmt::NO_NUMBER).color(c.muted));
            }
        });
        // Benford
        ui.add_space(th::QA_GAP);
        let expected = benford_expected();
        qa_card(ui, w, c, |ui, iw| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(iw, th::QA_CARD_TITLE * 1.5), egui::Sense::hover());
            let p = ui.painter();
            p.text(egui::pos2(rect.left(), rect.center().y), egui::Align2::LEFT_CENTER, words::BENFORD, egui::FontId::new(th::QA_CARD_TITLE, th::family_semibold()), c.text);
            p.text(egui::pos2(rect.right(), rect.center().y), egui::Align2::RIGHT_CENTER, words::ACTUAL_VS_EXPECTED, egui::FontId::new(th::QA_BENFORD_TEXT, th::family_medium()), c.accent);
            ui.add_space(th::QA_TILE_GAP);
            for d in 0..9usize {
                if d > 0 {
                    ui.add_space(th::QA_ROW_GAP);
                }
                let (row, _) = ui.allocate_exact_size(egui::vec2(iw, th::QA_BENFORD_TEXT * 1.5), egui::Sense::hover());
                let mono = |w| egui::FontId::new(th::QA_BENFORD_TEXT, w);
                let p = ui.painter();
                p.text(egui::pos2(row.left(), row.center().y), egui::Align2::LEFT_CENTER, (d + 1).to_string(), mono(th::family_mono_semibold()), c.text);
                let bar = egui::Rect::from_min_max(
                    egui::pos2(row.left() + th::QA_BENFORD_DIGIT_W + th::QA_TILE_GAP, row.center().y - th::QA_BENFORD_BAR_H / 2.0),
                    egui::pos2(row.right() - th::QA_BENFORD_PCT_W - th::QA_TILE_GAP, row.center().y + th::QA_BENFORD_BAR_H / 2.0),
                );
                p.rect_filled(bar, 3.0, c.surface);
                let act = s.benford[d];
                let aw = (bar.width() * (act * 2.5).min(100.0) as f32 / 100.0).max(0.0);
                p.rect_filled(egui::Rect::from_min_size(bar.min, egui::vec2(aw, bar.height())), 3.0, c.accent.gamma_multiply(0.8));
                let mx = bar.left() + bar.width() * (expected[d] * 2.5).min(98.0) as f32 / 100.0;
                p.rect_filled(egui::Rect::from_min_max(egui::pos2(mx, bar.top()), egui::pos2(mx + th::QA_BENFORD_MARK_W, bar.bottom())), 0.0, c.muted);
                p.text(egui::pos2(row.right(), row.center().y), egui::Align2::RIGHT_CENTER, format!("{act:.0}%"), mono(egui::FontFamily::Monospace), c.text);
            }
        });
    }
}

fn qa_note(ui: &mut egui::Ui, w: f32, text: &str, colour: egui::Color32) {
    ui.add(egui::Label::new(egui::RichText::new(text).size(th::INSP_ROW).color(colour)).wrap());
    ui.add_space(th::QA_GAP);
    let _ = w;
}

/// `p-2.5 rounded-lg pv-elevated border` tile with a 10 px label over a 14 px semibold value.
fn qa_tile(ui: &mut egui::Ui, w: f32, label: &str, value: &str, value_colour: egui::Color32, c: &ShellColours) -> egui::Response {
    let h = 2.0 + 2.0 * th::QA_TILE_PAD + th::QA_TILE_LABEL * 1.5 + th::QA_TILE_VALUE * 1.5;
    let (rect, r) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let p = ui.painter();
    p.rect(rect, th::CARD_RADIUS_LG, c.elevated, th::line(c.border), egui::StrokeKind::Middle);
    let x = rect.left() + 1.0 + th::QA_TILE_PAD;
    let y = rect.top() + 1.0 + th::QA_TILE_PAD;
    p.text(egui::pos2(x, y), egui::Align2::LEFT_TOP, label, egui::FontId::new(th::QA_TILE_LABEL, egui::FontFamily::Proportional), c.muted);
    p.text(egui::pos2(x, y + th::QA_TILE_LABEL * 1.5), egui::Align2::LEFT_TOP, value, egui::FontId::new(th::QA_TILE_VALUE, th::family_semibold()), value_colour);
    r
}

/// `p-3 rounded-lg pv-elevated border`: the content gets the inner width.
fn qa_card(ui: &mut egui::Ui, w: f32, c: &ShellColours, add: impl FnOnce(&mut egui::Ui, f32)) {
    let frame = egui::Frame::NONE.fill(c.elevated).stroke(th::line(c.border)).corner_radius(th::CARD_RADIUS_LG).inner_margin(th::QA_CARD_PAD + 0.0);
    frame.show(ui, |ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let iw = w - 2.0 * (th::QA_CARD_PAD + 1.0);
        ui.set_width(iw);
        add(ui, iw);
    });
}

fn qa_card_title(ui: &mut egui::Ui, w: f32, text: &str, c: &ShellColours) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, th::QA_CARD_TITLE * 1.5), egui::Sense::hover());
    ui.painter().text(egui::pos2(rect.left(), rect.center().y), egui::Align2::LEFT_CENTER, text, egui::FontId::new(th::QA_CARD_TITLE, th::family_semibold()), c.text);
}

/// `text` cut with "…" so it is no wider than `max_w` (a long counterparty name never runs under the amount).
fn fit_text(ui: &egui::Ui, text: &str, font: &egui::FontId, max_w: f32) -> String {
    let width = |t: &str| ui.fonts_mut(|f| f.layout_no_wrap(t.to_string(), font.clone(), egui::Color32::WHITE).size().x);
    if width(text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    for n in (1..chars.len()).rev() {
        let cut: String = chars[..n].iter().collect::<String>().trim_end().to_string() + "\u{2026}";
        if width(&cut) <= max_w {
            return cut;
        }
    }
    "\u{2026}".to_string()
}
