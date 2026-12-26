//! Screen module `status` (moved out of main.rs by Phase 3 R1).

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;

/// What the status bar drew in its last frame (tests read it).
/// Read only by the screen tests (R17: kept out of the zero-warnings count without hiding anything else).
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug)]
pub struct StatusReport {
    /// The bar's content area.
    pub bar: egui::Rect,
    /// What the items and the message may use, left of the Messages button.
    pub left: egui::Rect,
    /// What they used.
    pub content: egui::Rect,
    /// The Messages button.
    pub messages: egui::Rect,
    /// The zoom label left of it (a click opens the Zoom menu).
    pub zoom: egui::Rect,
    /// v6 S1: the units menu ("Units: Crore ▾").
    pub units: egui::Rect,
}

/// v6 S1: the text of the status bar's units menu.
pub fn units_button_text(f: NumberDisplayFormat) -> String {
    format!("{} {} {}", crate::ui::v6::words::UNITS_PREFIX, micro_parquet::numfmt::with_currency(crate::ui::v6::words::unit_short(f)), "\u{25be}")
}

/// The status bar's last frame.
#[cfg(test)]
pub fn status_report(ctx: &egui::Context) -> Option<StatusReport> {
    ctx.data(|d| d.get_temp::<StatusReport>(egui::Id::unique("status_report")))
}

/// How many messages "Messages" keeps.
pub const MESSAGE_LOG_LIMIT: usize = 50;

/// 1536 -> "1.5 KB", 31_000_000 -> "29.6 MB".
pub fn format_bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut u = 0;
    while v >= 1024.0 && u + 1 < UNITS.len() { // not a size: bytes per KB
        v /= 1024.0; // not a size: bytes per KB
        u += 1;
    }
    if u == 0 {
        format!("{} B", n)
    } else {
        format!("{:.1} {}", v, UNITS[u])
    }
}

/// The line-break chip of the status bar (K1).
#[derive(Clone, Debug)]
pub(crate) struct LineChip {
    pub text: String,
    /// A warning (colour) or the quiet grey of a note that is dealt with.
    pub warn: bool,
    pub hover: String,
    /// The "Replace with spaces" button may follow.
    pub can_clean: bool,
}

const MESSAGES_TITLE: &str = "Messages";

impl MicroParquetApp {
    /// "⚠ 34 line breaks" before the tab cleans them, "34 line breaks cleaned (step 1)" after, and the
    /// row-count warning when the counts differ for another reason. `None` when there is nothing to say.
    pub(crate) fn line_break_chip(tab: &TabState) -> Option<LineChip> {
        let rc = tab.row_check.as_ref()?;
        let step = tab.steps.iter().position(|s| matches!(s, TransformStep::CleanLineBreaks { .. }));
        let n = rc.multiline_records;
        let breaks = format!("{} line break{}", format_with_commas(n as f64, 0), if n == 1 { "" } else { "s" });
        let long = rc.status_text().unwrap_or_default();
        if !rc.is_explained() {
            // the counts differ and line breaks do not explain it: the warning stays in words
            let text = theme::icons_in_text(&rc.status_text()?);
            return Some(LineChip { text, warn: true, hover: rc.warning().unwrap_or(long), can_clean: n > 0 && step.is_none() });
        }
        match step {
            Some(i) => Some(LineChip { text: format!("{} cleaned (step {})", breaks, i + 1), warn: false, hover: format!("{long}\nThe step \"Clean line breaks\" replaces them with spaces."), can_clean: false }),
            None => Some(LineChip { text: theme::icons_in_text(&format!("\u{26A0} {}", breaks)), warn: true, hover: long, can_clean: n > 0 }),
        }
    }
}

impl MicroParquetApp {
    /// Status bar (32 px): rows, control total, change against the source file, parse failures,
    /// scale, and the job progress or last message.
    pub(crate) fn render_status_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let tk = theme::active_tokens(self.dark_mode);
        // v6 S1: the prototype's status bar (Pivotry-v6.html, footer): 11 px text in the secondary colour
        let c = crate::ui::v6::shell_colours(self.dark_mode);
        let mut zoom_step: Option<bool> = None;
        let mut reset_baseline_clicked = false;
        let mut open_row_details = false;
        let mut replace_breaks = false;
        let mut open_messages = false;
        let mut status_content = egui::Rect::NOTHING;
        let mut status_bar = egui::Rect::NOTHING;
        let mut status_left = egui::Rect::NOTHING;
        let mut status_button = egui::Rect::NOTHING;
        let mut status_zoom = egui::Rect::NOTHING;
        let mut status_units = egui::Rect::NOTHING;
        let mut pick_units: Option<NumberDisplayFormat> = None;
        let mut pick_currency = false;
        self.log_status_message();
        let mut cancel_job: Option<u64> = None;
        let mut pick_control: Option<Option<String>> = None;
        let mut open_model = false;
        egui::Panel::bottom("status_bar")
            .show_separator_line(false)
            .exact_size(theme::snap_px(ctx, theme::STATUS_BAR_H))
            .frame(egui::Frame::NONE.fill(c.surface).inner_margin(theme::MARGIN_STATUS_BAR))
            .show(ui, |ui| {
                theme::top_border(ui, c.border);
                ui.style_mut().override_text_style = None;
                ui.style_mut().override_font_id = Some(egui::FontId::proportional(theme::TEXT_STATUS));
                ui.visuals_mut().override_text_color = Some(c.text2);
                // The "Messages" button sits at the far right; everything else, ending with the
                // last message, shares the room to its left and is cut with "…" or clipped there,
                // never drawn past the window.
                let full = ui.max_rect();
                let messages_text = format!("{} ({})", crate::ui::v6::words::MESSAGES, self.status_log.len());
                let btn_w = status_text_w(ui, &messages_text) + theme::STATUS_DOT + theme::STATUS_DOT_GAP + theme::STATUS_ITEM_GAP + 1.0;
                // the zoom label ("105%") sits left of it, wide enough for "200%"
                // (in a narrow window it goes first: the message keeps its room)
                let show_zoom = full.width() >= theme::STATUS_ZOOM_MIN_BAR_W;
                let zoom_w = if show_zoom { status_text_w(ui, &format!("\u{2212} {} 200% +", crate::ui::v6::words::APP_ZOOM)) + 2.0 * theme::STATUS_ZOOM_PAD_X + 2.0 * theme::STATUS_ZOOM_PAD_X + theme::STATUS_ITEM_GAP } else { 0.0 };
                // v6 S1: the units menu ("Units: Crore ▾") sits left of the zoom, as wide as its text
                let units_text = units_button_text(self.num_format);
                // (a narrow window drops it with the zoom, so the running job and the last message keep their room; Settings
                // ▸ Units & numbers has the same choice)
                // (and like the old scale label, it shows only while a table is open: before that no number is on screen)
                let show_units = show_zoom && !self.tabs.is_empty();
                let grid_zoom_text = (show_zoom && self.data_page6() && !self.tabs.is_empty()).then(|| format!("{} {}%", crate::ui::v6::data_view::words::ZOOM_STATUS, self.shell6.data.view.zoom)).or_else(|| self.slides_status().filter(|_| show_zoom));
                let units_w = if show_units { status_text_w(ui, &units_text) + 2.0 * theme::STATUS_UNITS_PAD_X + 2.0 + theme::STATUS_ITEM_GAP } else { 0.0 };
                let grid_w = grid_zoom_text.as_ref().map_or(0.0, |t| status_text_w(ui, t) + 2.0 * theme::STATUS_ITEM_GAP + 1.0);
                let right_rect = egui::Rect::from_min_max(egui::pos2(full.right() - btn_w - zoom_w - units_w - grid_w, full.top()), full.max);
                let left_rect = egui::Rect::from_min_max(full.min, egui::pos2(right_rect.left() - theme::STATUS_ITEM_GAP, full.bottom()));
                let bar_w = left_rect.width();
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(left_rect).layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| {
                    ui.set_clip_rect(left_rect.intersect(ui.clip_rect()));
                    ui.spacing_mut().item_spacing.x = theme::STATUS_ITEM_GAP;
                    // an optional item is drawn only when the last message keeps some room
                    // (a running job keeps the room its bar, time and Cancel button need)
                    let job_reserve = if self.jobs.active_long().is_some() { theme::STATUS_JOB_RESERVE } else { 0.0 };
                    let line_chip = self.tabs.get(self.active_tab).and_then(Self::line_break_chip);
                    // the chip is never dropped: the optional items before it leave its room
                    let chip_reserve = line_chip.as_ref().map_or(0.0, |c| {
                        theme::text_width(ui, &c.text, theme::TEXT_SMALL) + theme::status_button_width(ui, "Details") + 2.0 * theme::SPACE_M + 2.0 * theme::STATUS_ITEM_GAP + theme::SPACE_M
                    });
                    let room_for = |ui: &egui::Ui, w: f32| ui.available_width() - w - theme::STATUS_ITEM_GAP - job_reserve - chip_reserve >= theme::STATUS_MESSAGE_ROOM;
                    if let Some(tab) = self.tabs.get(self.active_tab) {
                        let count = |n: Option<usize>| {
                            n.map(|r| format_with_commas(r as f64, 0)).unwrap_or_else(|| "\u{2014}".to_string())
                        };
                        // "36 rows · 12 cols", then a short line
                        let cols = tab.cached_slice.width();
                        let shape = if cols > 0 { format!("{} rows \u{b7} {} cols", count(tab.totals.rows), cols) } else { format!("{} rows", count(tab.totals.rows)) };
                        ui.label(theme::medium(shape).size(theme::TEXT_STATUS).color(c.text));
                        status_divider(ui, &c);
                        // the model: how many links, and how many cannot be used (Phase 9 M0)
                        let (n_links, n_broken) = self.model_counts();
                        if let Some(text) = micro_parquet::model::status_bar_text(n_links, n_broken).filter(|t| room_for(ui, theme::text_width(ui, t, theme::TEXT_SMALL))) {
                            let colour = if n_broken > 0 { tk.danger } else { tk.muted };
                            let r = ui.add(egui::Label::new(egui::RichText::new(text).color(colour)).sense(egui::Sense::click()))
                                .on_hover_text("Click to open Model view (Links & Key check)");
                            if r.clicked() {
                                open_model = true;
                            }
                        }
                        // the as-of date of the model (Phase 9 M2): "As of 24 Nov 2026 (latest data)"
                        if let Some(text) = self.model_as_of_text().filter(|t| room_for(ui, theme::text_width(ui, t, theme::TEXT_SMALL))) {
                            let r = ui.add(egui::Label::new(egui::RichText::new(text).color(tk.muted)).sense(egui::Sense::click()))
                                .on_hover_text("Click to open Model view and change the as-of date");
                            if r.clicked() {
                                open_model = true;
                            }
                        }
                        // (the warnings are cut with "…" before they take the line-break chip's room)
                        let warn_w = |ui: &egui::Ui| (ui.available_width() - chip_reserve - job_reserve - theme::STATUS_MESSAGE_ROOM).max(theme::STATUS_MIN_MESSAGE_W);
                        if micro_parquet::pivot_table::pivot_totals_lost(&tab.steps) {
                            let w = warn_w(ui);
                            let msg = micro_parquet::pivot_table::PIVOT_TOTALS_WARNING;
                            theme::clipped_label(ui, egui::RichText::new(format!("{}  {}", theme::ph::WARNING, msg)).color(tk.warning), w)
                                .on_hover_text(format!("{msg}: a step after the pivot (SQL, another group or pivot, a banking tool) changed its rows, so the pivot's subtotal and Grand total rows can no longer be told apart. The Rows count, the control total and the summary row may count them twice."));
                        }
                        if tab.control_col.is_none() && self.use_shell6_rail && room_for(ui, status_text_w(ui, crate::ui::v6::data_page::words::CONTROL_NONE)) {
                            let r = ui.add(egui::Label::new(crate::ui::v6::data_page::words::CONTROL_NONE).sense(egui::Sense::click())).on_hover_text(crate::ui::v6::data_page::words::CONTROL_TIP);
                            pick_control = crate::ui::v6::data_page::control_menu(ui, &r, tab);
                        }
                        if let (Some(col_name), None) = (&tab.control_col, tab.control_sum) {
                            let w = warn_w(ui);
                            let msg = format!("Control [{}]: \u{2014}", col_name);
                            theme::clipped_label(ui, egui::RichText::new(format!("{}  {}", theme::ph::WARNING, msg)).color(tk.warning), w).on_hover_text(msg);
                        }
                        if let Some(note) = &tab.totals.note {
                            let w = warn_w(ui);
                            theme::clipped_label(ui, egui::RichText::new(format!("{}  {}", theme::ph::WARNING, note)).color(tk.warning), w).on_hover_text(note.clone());
                        }
                        if let (Some(col_name), Some(sum_val)) = (&tab.control_col, tab.control_sum) {
                            ui.spacing_mut().item_spacing.x = theme::STATUS_CONTROL_GAP;
                            let ctl = theme::clipped_label(ui, egui::RichText::new(format!("Control [{}]:", col_name)), bar_w * theme::STATUS_LABEL_SHARE)
                                .on_hover_text(col_name.clone());
                            // v6 D6: the control column is chosen here (the Classic layout keeps its box above the grid)
                            if self.use_shell6_rail {
                                let ctl = ui.interact(ctl.rect, egui::Id::unique("status_control"), egui::Sense::click()).on_hover_text(crate::ui::v6::data_page::words::CONTROL_TIP);
                                pick_control = crate::ui::v6::data_page::control_menu(ui, &ctl, tab);
                            }
                            // in the column's own display format, with thousands separators ("44,940.64 Cr")
                            let spec = tab.col_formats.get(col_name.as_str());
                            let scale = micro_parquet::models::resolved_scale(col_name, spec, self.num_format);
                            ui.label(theme::mono_semibold(micro_parquet::models::format_metric_value(sum_val, col_name, spec, self.num_format, 2)).size(theme::TEXT_STATUS).color(c.text))
                                .on_hover_text(format!("Raw: {}", format_with_commas(sum_val, 2)));
                            ui.spacing_mut().item_spacing.x = theme::STATUS_ITEM_GAP;
                            // the change against the source is in the same unit
                            let delta_text = |d: f64| match scale {
                                Some(sc) => format!("{}{}", if d >= 0.0 { "+" } else { "" }, sc.format(d, 2)),
                                None => format!("{}{}", if d >= 0.0 { "+" } else { "" }, format_with_commas(d, 2)),
                            };
                            // With a filter the total is expected to differ from the source's: say so,
                            // in grey. Only an unfiltered pipeline whose total moved is a warning.
                            let filtered = tab.has_active_filter();
                            let delta_label = if filtered { crate::ui::v6::words::DELTA_FILTERED } else { crate::ui::v6::words::DELTA };
                            if let Some(base) = tab.baseline_control_sum.filter(|_| room_for(ui, 2.0 * theme::STATUS_ITEM_GAP + status_text_w(ui, &format!("{} {} +000.00 Cr", theme::ph::CHECK, delta_label)))) {
                                let diff = sum_val - base;
                                // the prototype's pill: accent when the total matches the source, amber when it moved; grey with filters
                                if filtered {
                                    delta_pill(ui, &format!("{} {}", delta_label, delta_text(diff)), c.elevated, c.muted)
                                        .on_hover_text("The filters remove rows, so the total is expected to differ from the source file's.");
                                } else if diff.abs() > 0.01 { // not a size: a difference below a paisa is none
                                    delta_pill(ui, &format!("{} {} {}", theme::ph::WARNING, delta_label, delta_text(diff)), c.warn_soft, c.warn);
                                    if ui
                                        .small_button(theme::ph::ARROWS_CLOCKWISE)
                                        .on_hover_text("Pin the current total as the new baseline (0.00 Cr)") // not a size: text
                                        .clicked()
                                    {
                                        reset_baseline_clicked = true;
                                    }
                                } else {
                                    delta_pill(ui, &format!("{} {} {}", theme::ph::CHECK, delta_label, delta_text(0.0).trim_start_matches('+')), c.accent_soft, c.accent);
                                }
                            }
                        }
                        // K1: the line-break note is a compact chip that is never cut, with the Details button
                        // inside it. It is drawn after the optional items (which left its room) and before
                        // the last message, which is the only thing that gives way.
                        if let Some(chip) = &line_chip {
                            egui::Frame::NONE
                                .fill(if chip.warn { tk.warning.gamma_multiply(theme::SHADE_AMBER_STRENGTH) } else { tk.surface })
                                .corner_radius(egui::epaint::CornerRadiusF32::same(theme::RADIUS_PILL))
                                .inner_margin(theme::MARGIN_CHIP_PILL)
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.x = theme::SPACE_XS;
                                    let color = if chip.warn { tk.warning } else { tk.muted };
                                    ui.add(egui::Label::new(theme::semibold(chip.text.clone()).color(color)).wrap_mode(egui::TextWrapMode::Extend))
                                        .on_hover_text(chip.hover.clone());
                                    ui.label(egui::RichText::new("\u{b7}").color(tk.muted));
                                    if ui.small_button("Details").on_hover_text("Which lines differ").clicked() {
                                        open_row_details = true;
                                    }
                                });
                            let room_after = |ui: &egui::Ui, w: f32| ui.available_width() - w - theme::STATUS_ITEM_GAP - job_reserve >= theme::STATUS_MESSAGE_ROOM;
                            if chip.can_clean
                                && room_after(ui, theme::status_button_width(ui, "Replace with spaces"))
                                && ui
                                    .small_button("Replace with spaces")
                                    .on_hover_text("Adds the step \"Clean line breaks\": every run of line breaks inside a text value becomes one space. Nothing changes until you click.")
                                    .clicked()
                            {
                                replace_breaks = true;
                            }
                        }
                        // Stays while the page is stale, whatever message came after it.
                        if let Some(e) = &tab.page_error {
                            ui.label(
                                theme::semibold(format!("{}  Page out of date", theme::ph::WARNING)).color(tk.warning),
                            )
                            .on_hover_text(crate::ui::jobs::page_error_message(e));
                        }
                        if let Some(js) = tab.join_status.as_ref().filter(|js| room_for(ui, theme::text_width(ui, &js.summary(), theme::TEXT_SMALL).min(bar_w * theme::STATUS_LABEL_SHARE))) {
                            let warn = js.duplicate_keys > 0 || js.rows != js.left_rows;
                            theme::clipped_label(
                                ui,
                                egui::RichText::new(js.summary()).color(if warn { tk.warning } else { tk.accent }),
                                bar_w * theme::STATUS_LABEL_SHARE,
                            )
                            .on_hover_text(js.summary());
                        }
                        // Parse-failure chip: only when there are failures.
                        let chip_text = format!("\u{26A0} {}", parse_failure_summary(&tab.parse_failures));
                        let chip_w = theme::text_width(ui, &chip_text, theme::TEXT_SMALL).min(bar_w * theme::STATUS_LABEL_SHARE) + 2.0 * theme::SPACE_M;
                        if tab.parse_failures.is_empty() || !room_for(ui, chip_w) {
                        } else {
                            let detail: Vec<String> = tab
                                .parse_failures
                                .iter()
                                .map(|f| format!("{}: {}", f.column, f.examples.join(" | ")))
                                .collect();
                            theme::clipped_label(
                                ui,
                                theme::semibold(theme::icons_in_text(&format!(
                                    "\u{26A0} {}",
                                    parse_failure_summary(&tab.parse_failures)
                                )))
                                .color(tk.warning),
                                bar_w * theme::STATUS_LABEL_SHARE,
                            )
                            .on_hover_text(format!(
                                "Non-blank values that could not be converted and are null. Examples:\n{}",
                                detail.join("\n")
                            ));
                        }
                    }
                    if let Some(job) = self.jobs.active_long() {
                        ui.spinner();
                        // what the job line needs, so that it can shrink before it pushes anything
                        // out of the bar: all stages, then the current stage only, then nothing
                        let small = theme::TEXT_SMALL;
                        let labels = job.stage_labels();
                        let cancel_w = theme::status_button_width(ui, "Cancel");
                        let tail_w = if job.progress.fraction.is_some() { theme::PROGRESS_BAR_W + theme::STATUS_ITEM_GAP } else { 0.0 }
                            + theme::text_width(ui, &micro_parquet::jobs::format_elapsed(job.elapsed()), small)
                            + cancel_w
                            + 2.0 * theme::STATUS_ITEM_GAP;
                        let all_stages_w: f32 = labels.iter().map(|l| theme::text_width(ui, l, small) + 2.0 * theme::STATUS_ITEM_GAP).sum::<f32>()
                            + if job.progress.bytes.is_some() { theme::text_width(ui, &job.progress.text, small) + theme::STATUS_ITEM_GAP } else { 0.0 };
                        let room = ui.available_width() - theme::STATUS_MESSAGE_ROOM - theme::STATUS_JOB_SLACK;
                        let show_all = job.progress.stages.len() > 1 && all_stages_w + tail_w <= room;
                        let show_text = all_stages_w + tail_w <= room || tail_w + theme::STATUS_MIN_MESSAGE_W + theme::STATUS_JOB_SLACK <= ui.available_width();
                        if job.cancelling {
                            ui.label(format!("Cancelling {}\u{2026}", job.label));
                        } else if show_all {
                            // "Reading 1/3 · Parsing 2/3 · Checking 3/3": the current stage stands out
                            for (i, lab) in labels.iter().enumerate() {
                                if i == job.progress.stage {
                                    ui.label(theme::semibold(lab.clone()).color(tk.ink));
                                } else {
                                    ui.label(egui::RichText::new(lab.clone()).color(tk.muted));
                                }
                                if i + 1 < labels.len() {
                                    ui.label(egui::RichText::new("\u{b7}").color(tk.muted));
                                }
                            }
                            // only a loop that reads the file itself has something more to say
                            if job.progress.bytes.is_some() {
                                ui.label(egui::RichText::new(job.progress.text.clone()).color(tk.accent));
                            }
                        } else if show_text {
                            // not enough room for every stage: the current one, the rest on hover
                            let now = labels.get(job.progress.stage).cloned().unwrap_or_else(|| {
                                if job.progress.text.is_empty() { format!("{}\u{2026}", job.label) } else { job.progress.text.clone() }
                            });
                            ui.label(theme::semibold(now)).on_hover_text(labels.join("  \u{b7}  "));
                        }
                        // the bar goes first when the line-break chip and the control total leave too little room
                        let bar_fits = ui.available_width() >= tail_w;
                        if let Some(f) = job.progress.fraction.filter(|_| bar_fits) {
                            let pal = micro_parquet::design::active_palette(self.dark_mode);
                            let mut bar = egui::ProgressBar::new(f.clamp(0.0, 1.0))
                                .fill(theme::rgb(pal.brand.brand))
                                .corner_radius(egui::epaint::CornerRadiusF32::same(micro_parquet::design::radius::PILL))
                                .desired_width(theme::PROGRESS_BAR_W);
                            // a number is written only for bytes really read
                            if let (Some(pct), Some((read, total))) = (job.percent(), job.progress.bytes) {
                                bar = bar.text(format!("{}%", pct));
                                ui.add(bar).on_hover_text(format!("{} of {} read", format_bytes(read), format_bytes(total)));
                            } else {
                                ui.add(bar);
                            }
                        }
                        ui.label(theme::mono(micro_parquet::jobs::format_elapsed(job.elapsed())).color(tk.muted));
                        if ui.add_enabled(!job.cancelling, egui::Button::new("Cancel")).clicked() {
                            cancel_job = Some(job.id);
                        }
                        ctx.request_repaint_after(std::time::Duration::from_millis(200));
                    }
                    let updating = self.tabs.get(self.active_tab).is_some_and(|t| {
                        self.jobs.is_busy(JobKey::tab(JobKind::Refresh, t.id))
                            || self.jobs.is_busy(JobKey::tab(JobKind::Schema, t.id))
                    });
                    if updating {
                        ui.label(theme::semibold("Updating\u{2026}").color(tk.accent));
                    }
                    // the last message: cut with "…" when it does not fit, the whole text on hover
                    let text = theme::icons_in_text(&self.status_message);
                    let room = ui.available_width().max(0.0);
                    if room > theme::STATUS_MIN_MESSAGE_W {
                        let natural = theme::text_width(ui, &text, theme::TEXT_SMALL);
                        let r = ui.add(egui::Label::new(text.clone()).truncate());
                        if natural > room {
                            r.on_hover_text(text);
                        }
                    }
                    status_content = ui.min_rect();
                    },
                );
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(right_rect).layout(egui::Layout::right_to_left(egui::Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = theme::STATUS_ITEM_GAP;
                        // right to left: Messages with its dot, a short line, the app's zoom (− App 100% +), the units
                        let (b, _) = ui.allocate_exact_size(egui::vec2(status_text_w(ui, &messages_text) + theme::STATUS_DOT + theme::STATUS_DOT_GAP, ui.available_height()), egui::Sense::hover());
                        let resp = ui.interact(b, egui::Id::unique("status_messages"), egui::Sense::click()).on_hover_text(crate::ui::v6::words::MESSAGES_TIP);
                        ui.painter().circle_filled(egui::pos2(b.left() + theme::STATUS_DOT * theme::HALF, b.center().y), theme::STATUS_DOT * theme::HALF, c.accent);
                        ui.painter().text(egui::pos2(b.left() + theme::STATUS_DOT + theme::STATUS_DOT_GAP, b.center().y), egui::Align2::LEFT_CENTER, &messages_text, egui::FontId::proportional(theme::TEXT_STATUS), if resp.hovered() { c.text } else { c.text2 });
                        status_button = b;
                        if resp.clicked() {
                            open_messages = true;
                        }
                        if show_zoom {
                            status_divider(ui, &c);
                            ui.spacing_mut().item_spacing.x = 0.0;
                            if status_link(ui, "+", &c).on_hover_text(crate::ui::v6::words::APP_ZOOM_TIP).clicked() {
                                zoom_step = Some(true);
                            }
                            // the label opens the Zoom menu (the same as View > Zoom)
                            let label = egui::RichText::new(format!("{} {}", crate::ui::v6::words::APP_ZOOM, crate::ui::zoom::percent_text(self.ui_zoom))).size(theme::TEXT_STATUS).color(c.text2);
                            let z = ui
                                .scope(|ui| {
                                    ui.spacing_mut().button_padding = egui::vec2(0.0, 0.0);
                                    ui.spacing_mut().interact_size.y = 0.0;
                                    ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
                                    ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::NONE;
                                    crate::ui::kit::overlays::menu_button(ui, label, |ui| self.zoom_menu_contents(ui, ctx))
                                })
                                .inner;
                            status_zoom = z.response.rect;
                            z.response.on_hover_text("Zoom: click for the menu (Ctrl+= / Ctrl+- / Ctrl+0)");
                            if status_link(ui, "\u{2212}", &c).on_hover_text(crate::ui::v6::words::APP_ZOOM_TIP).clicked() {
                                zoom_step = Some(false);
                            }
                            ui.spacing_mut().item_spacing.x = theme::STATUS_ITEM_GAP;
                        }
                        // v6 T2: the Data grid's own zoom, left of the app's (`sb-zoom`); on the Slides page which slide is open
                        if let Some(text) = &grid_zoom_text {
                            status_divider(ui, &c);
                            ui.label(egui::RichText::new(text).size(theme::TEXT_STATUS).color(c.muted));
                        }
                        if show_units {
                            // "Units: Crore ▾" on the elevated colour with a border
                            let u = ui
                                .scope(|ui| {
                                    ui.spacing_mut().button_padding = egui::vec2(theme::STATUS_UNITS_PAD_X, 0.0);
                                    ui.spacing_mut().interact_size.y = 0.0;
                                    let v = ui.visuals_mut();
                                    v.widgets.inactive.weak_bg_fill = c.elevated;
                                    v.widgets.inactive.bg_stroke = theme::line(c.border);
                                    v.widgets.hovered.weak_bg_fill = c.elevated;
                                    v.widgets.hovered.bg_stroke = theme::line(c.border);
                                    v.widgets.inactive.corner_radius = egui::epaint::CornerRadiusF32::same(theme::RADIUS_SMALL).into();
                                    v.widgets.hovered.corner_radius = egui::epaint::CornerRadiusF32::same(theme::RADIUS_SMALL).into();
                                    crate::ui::kit::overlays::menu_button(ui, egui::RichText::new(&units_text).size(theme::TEXT_STATUS).color(c.text2), |ui| {
                                        let cur = match self.settings.currency.as_str() {
                                            "" => format!("{}\u{2026}", crate::ui::v6::words::CURRENCY),
                                            c => format!("{}: {c}", crate::ui::v6::words::CURRENCY),
                                        };
                                        if ui.button(cur).clicked() {
                                            pick_currency = true;
                                            ui.close();
                                        }
                                        ui.separator();
                                        for fmt in NumberDisplayFormat::all() {
                                            if ui.selectable_label(self.num_format == *fmt, fmt.label()).clicked() {
                                                pick_units = Some(*fmt);
                                                ui.close();
                                            }
                                        }
                                    })
                                })
                                .inner;
                            status_units = u.response.rect;
                            u.response.on_hover_text(crate::ui::v6::words::UNITS_TIP);
                        }
                    },
                );
                status_bar = full;
                status_left = left_rect;
            });
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("status_report"), StatusReport { bar: status_bar, left: status_left, content: status_content, messages: status_button, zoom: status_zoom, units: status_units }));
        match zoom_step {
            Some(true) => self.zoom_in(ctx),
            Some(false) => self.zoom_out(ctx),
            None => {}
        }
        if pick_currency {
            self.ws.settings_open = true;
        }
        if let Some(f) = pick_units {
            self.set_units(f);
        }
        if open_messages {
            self.messages_open = true;
        }
        if let Some(id) = cancel_job {
            self.jobs.cancel(id);
        }
        if open_row_details {
            self.row_details_open = true;
        }
        if replace_breaks {
            self.replace_line_breaks_with_spaces();
        }
        if open_model {
            self.open_model_page();
        }
        if let Some(p) = pick_control {
            if self.set_control_column(p) {
                self.refresh_active_tab(true);
            }
        }
        if reset_baseline_clicked {
            if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                tab.baseline_control_sum = tab.control_sum;
            }
        }
    }

    /// "Details": up to 20 physical lines where a record spans several lines (a quoted line break)
    /// or has the wrong number of fields, with the first 80 characters of each.
    pub(crate) fn render_row_details(&mut self, ctx: &egui::Context) {
        if !self.row_details_open {
            return;
        }
        let Some(rc) = self.tabs.get(self.active_tab).and_then(|t| t.row_check.clone()) else {
            self.row_details_open = false;
            return;
        };
        let (mut open, mut close, mut clean) = (true, false, false);
        let can_clean = rc.multiline_records > 0 && !self.tabs.get(self.active_tab).is_some_and(Self::tab_cleans_line_breaks);
        theme::modal("Row count details").medium().beside(self.table_beside()).open(&mut open).show(ctx, |d| {
            d.body(|ui| {
                if let Some(t) = rc.status_text() {
                    ui.label(theme::icons_in_text(&t));
                    kit::gap(ui);
                }
                if rc.multiline_records > 0 {
                    kit::strip(ui, kit::Tone::Look, &format!("{} records have a line break inside quotes ({} extra lines).", format_with_commas(rc.multiline_records as f64, 0), format_with_commas(rc.explained_lines as f64, 0)));
                }
                if rc.malformed_records > 0 {
                    kit::strip(ui, kit::Tone::Stopped, &format!("{} records have another number of fields than the header.", format_with_commas(rc.malformed_records as f64, 0)));
                }
                if rc.details.is_empty() {
                    kit::note(ui, "No single line stands out. Check the separator, title lines and encoding.");
                    return;
                }
                kit::gap(ui);
                let rows: Vec<Vec<kit::Cell>> = rc
                    .details
                    .iter()
                    .map(|e| {
                        let what = match e.issue {
                            micro_parquet::models::LineIssue::QuotedLineBreak => kit::Cell::toned(format!("One record over {} lines", e.span), kit::Tone::Look),
                            micro_parquet::models::LineIssue::WrongFieldCount => kit::Cell::toned(format!("{} fields, the header has {}", e.fields, e.expected_fields), kit::Tone::Stopped),
                        };
                        vec![kit::Cell::number(format_with_commas(e.line as f64, 0)), what, kit::Cell::mono(e.text.clone())]
                    })
                    .collect();
                kit::grid(ui, &["Line", "What", "The line in the file"], &rows, None);
                let (shown, total) = (rc.details.len(), rc.multiline_records + rc.malformed_records);
                if total > shown {
                    kit::note(ui, format!("Showing the first {} of {}.", shown, format_with_commas(total as f64, 0)));
                }
            });
            d.footer_note(if can_clean { "Replacing adds a step you can undo." } else { "" }, |ui| {
                if can_clean {
                    clean = kit::main_button(ui, "Replace with spaces", None);
                }
                close = ui.button("Close").clicked();
            });
        });
        close |= clean || !open;
        if clean {
            self.replace_line_breaks_with_spaces();
        }
        if close {
            self.row_details_open = false;
        }
    }

    /// Keeps every new status message (newest last, at most 50) for the "Messages" list.
    pub(crate) fn log_status_message(&mut self) {
        if self.status_message.is_empty() || self.status_message == self.status_logged {
            return;
        }
        self.status_logged = self.status_message.clone();
        self.status_log.push((chrono::Local::now().format("%H:%M:%S").to_string(), self.status_message.clone()));
        let extra = self.status_log.len().saturating_sub(MESSAGE_LOG_LIMIT);
        self.status_log.drain(..extra);
    }

    /// "Messages": the last 50 status messages, newest first, each in full.
    pub(crate) fn render_messages(&mut self, ctx: &egui::Context) {
        if !self.messages_open {
            return;
        }
        let mut open = true;
        theme::drawer(ctx, MESSAGES_TITLE, &mut open, |ui| {
            if self.status_log.is_empty() {
                kit::empty(ui, "No messages yet.");
            }
            for (time, text) in self.status_log.iter().rev() {
                egui::Frame::NONE.inner_margin(egui::Margin::symmetric(0, theme::LIST_ROW_PAD_Y)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    kit::note(ui, time.clone());
                    ui.add(egui::Label::new(theme::icons_in_text(text)).wrap());
                });
                ui.separator();
            }
        });
        self.messages_open = open;
    }
}

/// The width of `text` in the status bar's 11 px font.
fn status_text_w(ui: &egui::Ui, text: &str) -> f32 {
    theme::text_width(ui, text, theme::TEXT_STATUS)
}

/// The prototype's short line between groups of the status bar (border-l, 12 px high).
fn status_divider(ui: &mut egui::Ui, c: &crate::ui::v6::ShellColours) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(1.0, theme::STATUS_DIVIDER_H), egui::Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), theme::line(c.border));
}

/// A plain text button of the status bar ("−", "+"), with 4 px each side; the text darkens on hover.
fn status_link(ui: &mut egui::Ui, text: &str, c: &crate::ui::v6::ShellColours) -> egui::Response {
    let w = status_text_w(ui, text) + 2.0 * theme::STATUS_ZOOM_PAD_X;
    let (r, resp) = ui.allocate_exact_size(egui::vec2(w, ui.available_height()), egui::Sense::click());
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(theme::TEXT_STATUS), if resp.hovered() { c.text } else { c.text2 });
    resp
}

/// The Δ vs source pill: 10.5 px semibold, round ends, 6 px each side.
fn delta_pill(ui: &mut egui::Ui, text: &str, fill: egui::Color32, ink: egui::Color32) -> egui::Response {
    egui::Frame::NONE
        .fill(fill)
        .corner_radius(egui::epaint::CornerRadiusF32::same(theme::RADIUS_PILL))
        .inner_margin(egui::epaint::MarginF32::symmetric(theme::STATUS_PILL_PAD_X, 0.0))
        .show(ui, |ui| ui.label(theme::semibold(text).size(theme::TEXT_STATUS_PILL).color(ink)))
        .inner
}

impl MicroParquetApp {
    /// Q3b: the status bar's "Model: 1 link" and as-of date open the Model page (the new shell's page; the Classic layout's view).
    /// It used to set the old view only, which the new shell does not show, so the click did nothing.
    pub(crate) fn open_model_page(&mut self) {
        if self.use_shell6_rail {
            self.activate_panel6(micro_parquet::shell6::Panel6::Model);
        } else {
            self.switch_view(micro_parquet::workspace::View::Model);
        }
    }
}
