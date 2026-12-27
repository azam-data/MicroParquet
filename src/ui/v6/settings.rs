//! v6 S3: the Settings dialog, as the prototype draws it (Pivotry-v6.html, `openSettingsModal`): a header "Settings", a 190 px list
//! on the left (Display, Units, Calendar, As-of date, House colours, Sort lists, Toolbar & panels, Edition, Tools & help, About) and the section
//! on the right (560 px at most). Edits go through the step log (`log_settings_changes`, the one change path of F2).
//! Wording is in `ui::v6::words::settings`, sizes in `theme` (`SET_*`, with the prototype's class in the comment).

use super::{shell_colours, small_window, words::settings as w, ShellColours};
use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::dates::{Weekday, MONTHS_LONG};
use micro_parquet::workspace::{ModelStep, SettingsSection};

pub const SETTINGS_TITLE: &str = "Settings";

type Rects<'a> = &'a mut Vec<(String, egui::Rect)>;

impl MicroParquetApp {
    /// Opens the dialog at a section (none: the one it had).
    pub(crate) fn open_settings(&mut self, section: Option<SettingsSection>) {
        if let Some(s) = section {
            self.ws.settings_section = s;
        }
        self.ws.settings_open = true;
    }

    pub(crate) fn render_settings_dialog(&mut self, ctx: &egui::Context) {
        if !self.ws.settings_open {
            return;
        }
        // what the dialog changed this frame goes to the step log
        let before = self.logged_settings();
        self.render_settings_dialog_inner(ctx);
        self.log_settings_changes(before);
    }

    fn render_settings_dialog_inner(&mut self, ctx: &egui::Context) {
        let c = shell_colours(self.dark_mode);
        // Esc closes it, unless another window or the search stands over it (Esc is theirs then)
        let mut open = self.active_tool != ActiveToolModal::None || self.command_open || !small_window::esc_closes(ctx);
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let mut select: Option<SettingsSection> = None;
        let mut leave: Option<SettingsSection> = None;
        let section = self.ws.settings_section;
        // the prototype's semi dialog: 78vw at most 1180, 76vh at most 820
        let screen = ctx.content_rect();
        let width = (screen.width() * theme::SET_DIALOG_VW).min(theme::SET_DIALOG_MAX_W);
        let height = (screen.height() * theme::SET_DIALOG_VH).min(theme::SET_DIALOG_MAX_H);
        theme::dialog_scrim(ctx, SETTINGS_TITLE, self.dark_mode);
        theme::modal(SETTINGS_TITLE).open(&mut open).show_prototype(
            ctx,
            egui::vec2(width, height),
            (c.text, c.border, c.hover),
            |ui, inner| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                    // the list: `w-[190px] border-r p-2 space-y-0.5`
                    let (nav_rect, _) = ui.allocate_exact_size(
                        egui::vec2(theme::SET_NAV_W, inner.y),
                        egui::Sense::hover(),
                    );
                    ui.painter()
                        .vline(nav_rect.right(), nav_rect.y_range(), theme::line(c.border));
                    let mut nav_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(nav_rect.shrink(theme::SET_NAV_OUTER))
                            .layout(egui::Layout::top_down(egui::Align::Min)),
                    );
                    nav_ui.spacing_mut().item_spacing.y = theme::SET_NAV_GAP;
                    for s in SettingsSection::ALL {
                        let r = nav_item(&mut nav_ui, s.label(), s == section, &c);
                        rects.push((s.label().to_string(), r.rect));
                        if r.clicked() {
                            select = Some(s);
                        }
                    }
                    // the section: `flex-1 p-5 space-y-3 max-w-[560px] text-[12px]`
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .max_height(inner.y)
                        .show(ui, |ui| {
                            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                egui::Frame::NONE
                                    .inner_margin(egui::epaint::MarginF32::same(theme::SET_BODY_PAD))
                                    .show(ui, |ui| {
                                        // (a narrow window gives the body what is left of the list and the scroll bar)
                                        ui.set_max_width(theme::SET_BODY_MAX_W.min(
                                            inner.x
                                                - theme::SET_NAV_W
                                                - 2.0 * theme::SET_BODY_PAD
                                                - 14.0,
                                        ));
                                        ui.spacing_mut().item_spacing =
                                            egui::vec2(8.0, theme::SET_BODY_GAP);
                                        for st in [egui::TextStyle::Body, egui::TextStyle::Button] {
                                            if let Some(f) = ui.style_mut().text_styles.get_mut(&st)
                                            {
                                                f.size = theme::SET_TEXT;
                                            }
                                        }
                                        match section {
                                            SettingsSection::Display => {
                                                self.settings_display(ui, ctx, &c, &mut rects)
                                            }
                                            SettingsSection::Units => {
                                                self.settings_units(ui, &c, &mut rects)
                                            }
                                            SettingsSection::Calendar => {
                                                self.settings_calendar(ui, &mut rects)
                                            }
                                            SettingsSection::AsOf => {
                                                let text = self
                                                    .model_as_of_text()
                                                    .unwrap_or_else(|| w::AS_OF_NONE.to_string());
                                                ui.label(theme::semibold(text).color(c.text));
                                                ui.add(
                                                    egui::Label::new(
                                                        egui::RichText::new(w::AS_OF_NOTE)
                                                            .color(c.muted)
                                                            .size(theme::SET_TEXT_NOTE),
                                                    )
                                                    .wrap(),
                                                );
                                                let b = pv_button(ui, w::AS_OF_BUTTON, &c);
                                                rects.push((w::AS_OF_RECT.to_string(), b.rect));
                                                if b.clicked() {
                                                    leave = Some(section);
                                                }
                                            }
                                            SettingsSection::Colours => {
                                                self.settings_house(ui, ctx, &c, &mut rects)
                                            }
                                            SettingsSection::SortLists => {
                                                self.settings_sort_lists(ui, &c, &mut rects)
                                            }
                                            SettingsSection::Toolbar => {
                                                self.settings_toolbar(ui, &c, &mut rects)
                                            }
                                            SettingsSection::Edition => {
                                                settings_edition(ui, &c, &mut rects)
                                            }
                                            SettingsSection::Tools => {
                                                self.settings_tools(ui, &c, &mut rects)
                                            }
                                            SettingsSection::About => self.settings_about(ui, &c, &mut rects),
                                        }
                                    });
                            });
                        });
                });
            },
        );
        self.ws.settings_rects = rects;
        if let Some(s) = select {
            self.ws.settings_section = s;
        }
        if !open {
            self.ws.settings_open = false;
        }
        if let Some(s) = leave {
            self.ws.settings_open = false;
            if s == SettingsSection::AsOf {
                self.open_model_flow(Some(ModelStep::AsOf));
            }
        }
    }

    fn settings_display(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        c: &ShellColours,
        rects: Rects,
    ) {
        row(ui, w::THEME, |ui| {
            for (name, dark) in [(w::LIGHT, false), (w::DARK, true)].into_iter().rev() {
                let r = seg_button(ui, name, self.dark_mode == dark, c);
                rects.push((format!("Theme {name}"), r.rect));
                if r.clicked() && self.dark_mode != dark {
                    self.dark_mode = dark;
                    theme::apply_ui_theme(ctx, self.dark_mode, self.ui_zoom);
                }
            }
        });
        // the whole-app zoom now, as in the zoom menu of the status bar
        row(ui, w::ZOOM_NOW, |ui| {
            let plus = pv_button_xs(ui, w::ZOOM_IN, c).on_hover_text(w::ZOOM_IN_TIP);
            rects.push(("Zoom in".to_string(), plus.rect));
            ui.label(crate::ui::zoom::percent_text(self.ui_zoom));
            let minus = pv_button_xs(ui, w::ZOOM_OUT, c).on_hover_text(w::ZOOM_OUT_TIP);
            rects.push(("Zoom out".to_string(), minus.rect));
            if plus.clicked() {
                self.zoom_in(ctx);
            } else if minus.clicked() {
                self.zoom_out(ctx);
            }
            // (left of + and −, which stay where they are)
            let same = (self.ui_zoom - self.default_zoom()).abs() < 0.001; // not a size: two zooms that are the same
            if !same {
                let keep = pv_button_xs(ui, w::ZOOM_KEEP, c).on_hover_text(w::ZOOM_KEEP_TIP);
                rects.push((w::ZOOM_KEEP.to_string(), keep.rect));
                let reset = pv_button_xs(ui, w::ZOOM_RESET, c).on_hover_text(w::ZOOM_RESET_TIP);
                rects.push((w::ZOOM_RESET.to_string(), reset.rect));
                if keep.clicked() {
                    self.zoom_set_default(self.ui_zoom);
                } else if reset.clicked() {
                    self.zoom_reset(ctx);
                }
            }
        });
        // the whole-app zoom the app starts at
        let current = (self.default_zoom() * 100.0).round() as i32;
        row(ui, w::ZOOM, |ui| {
            let mut picked: Option<f32> = None;
            let shown = zoom_option(current);
            let r = crate::ui::kit::controls::combo::from_id_salt("settings_zoom")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for pct in w::ZOOM_CHOICES {
                        if ui
                            .selectable_label(pct == current, zoom_option(pct))
                            .clicked()
                        {
                            picked = Some(pct as f32 / 100.0);
                        }
                    }
                });
            rects.push((w::ZOOM.to_string(), r.response.rect));
            if let Some(z) = picked {
                self.zoom_set_default(z);
                self.set_zoom(ctx, z);
            }
        });
        row(ui, w::RAIL_FOLDED, |ui| {
            let mut folded = !self.settings.rail_starts_open;
            let r = crate::ui::kit::controls::checkbox(ui, &mut folded, "");
            rects.push((w::RAIL_FOLDED.to_string(), r.rect));
            if r.changed() {
                self.settings.rail_starts_open = !folded;
                self.save_settings();
            }
        });
        row(ui, w::MAXIMISED, |ui| {
            let mut on = self
                .settings
                .open_maximised
                .or(self.settings.window_maximized)
                .unwrap_or(true);
            let r = crate::ui::kit::controls::checkbox(ui, &mut on, "");
            rects.push((w::MAXIMISED.to_string(), r.rect));
            if r.changed() {
                self.settings.open_maximised = Some(on);
                self.save_settings();
            }
        });
        // the two options the app already had and the prototype's Display section does not show
        row(ui, w::REDUCE_MOTION, |ui| {
            let r = crate::ui::kit::controls::checkbox(ui, &mut self.settings.reduce_motion, "")
                .on_hover_text(w::REDUCE_MOTION_TIP);
            rects.push(("Reduce motion".to_string(), r.rect));
            if r.changed() {
                self.save_settings();
            }
        });
        row(ui, w::DENSITY, |ui| {
            for (compact, name) in [(true, w::COMPACT), (false, w::COMFORTABLE)] {
                let r = seg_button(ui, name, self.settings.compact_density == compact, c);
                if r.clicked() && self.settings.compact_density != compact {
                    self.settings.compact_density = compact;
                    self.save_settings();
                }
            }
        });
    }

    /// Assistant, Python packages and Design kit: each opens its own window, and this one closes.
    fn settings_tools(&mut self, ui: &mut egui::Ui, c: &ShellColours, rects: Rects) {
        for (name, note) in [(w::ASSISTANT, w::ASSISTANT_NOTE), (w::PACKAGES, w::PACKAGES_NOTE), (w::KIT, w::KIT_NOTE)] {
            row(ui, name, |ui| {
                let b = pv_button_xs(ui, w::OPEN, c);
                rects.push((format!("Open {name}"), b.rect));
                ui.label(egui::RichText::new(note).color(c.muted).size(theme::SET_TEXT_NOTE));
                if b.clicked() {
                    self.ws.settings_open = false;
                    match name {
                        w::ASSISTANT => self.set_assistant_open(true),
                        w::PACKAGES => self.open_python_packages(),
                        _ => self.kit_gallery.open = true,
                    }
                }
            });
        }
    }

    fn settings_units(&mut self, ui: &mut egui::Ui, c: &ShellColours, rects: Rects) {
        row(ui, w::MONEY_IN, |ui| {
            let r = crate::ui::kit::controls::combo::from_id_salt("settings_units")
                .selected_text(w::unit_choice(self.num_format))
                .show_ui(ui, |ui| {
                    for fmt in w::UNIT_ORDER {
                        ui.selectable_value(&mut self.num_format, fmt, w::unit_choice(fmt));
                    }
                });
            rects.push(("Money shown in".to_string(), r.response.rect));
        });
        row(ui, w::CURRENCY_ROW, |ui| {
            let mut text = self.settings.currency.clone();
            let edit = egui::TextEdit::singleline(&mut text)
                .hint_text(w::CURRENCY_HINT)
                .char_limit(micro_parquet::numfmt::MAX_CURRENCY_CHARS)
                .desired_width(theme::SET_CURRENCY_W);
            let r = ui.add(edit);
            rects.push((w::CURRENCY_ROW.to_string(), r.rect));
            let was = egui::Id::unique("settings_currency_before");
            if r.gained_focus() {
                ui.data_mut(|d| d.insert_temp(was, self.settings.currency.trim().to_string()));
            }
            if r.changed() {
                // the box keeps what is typed (a space between words); what is shown is trimmed
                self.set_currency(&text);
                self.settings.currency = text;
            }
            if r.lost_focus() && ui.data(|d| d.get_temp::<String>(was)).is_some_and(|b| b != micro_parquet::numfmt::currency()) {
                self.log_currency();
            }
        });
        row(ui, w::DECIMALS, |ui| {
            let mut d = self.global_decimals as u32;
            let r = ui.add(egui::DragValue::new(&mut d).range(0..=6).speed(0.05));
            rects.push(("Decimal places".to_string(), r.rect));
            self.global_decimals = d as usize;
        });
        ui.add(
            egui::Label::new(
                egui::RichText::new(w::UNITS_NOTE)
                    .color(c.muted)
                    .size(theme::SET_TEXT_NOTE),
            )
            .wrap(),
        );
    }

    fn settings_calendar(&mut self, ui: &mut egui::Ui, rects: Rects) {
        let mut cal = self.settings.calendar;
        row(ui, w::FY_STARTS, |ui| {
            let r = crate::ui::kit::controls::combo::from_id_salt("settings_fy")
                .height(theme::CHART_PICKER_POPUP_H)
                .selected_text(MONTHS_LONG[(cal.fy_start_month.clamp(1, 12) - 1) as usize])
                .show_ui(ui, |ui| {
                    for (i, m) in MONTHS_LONG.iter().enumerate() {
                        ui.selectable_value(&mut cal.fy_start_month, i as u32 + 1, *m);
                    }
                });
            rects.push((w::FY_STARTS.to_string(), r.response.rect));
        });
        row(ui, w::WEEK_STARTS, |ui| {
            let r = crate::ui::kit::controls::combo::from_id_salt("settings_week")
                .height(theme::CHART_PICKER_POPUP_H)
                .selected_text(cal.week_start.long())
                .show_ui(ui, |ui| {
                    for day in Weekday::ALL {
                        ui.selectable_value(&mut cal.week_start, day, day.long());
                    }
                });
            rects.push((w::WEEK_STARTS.to_string(), r.response.rect));
        });
        if cal != self.settings.calendar {
            self.settings.calendar = cal;
            self.save_settings();
            self.status_message = format!(
                "Calendar saved: {}. Steps you already have keep their own calendar.",
                cal.status_line()
            );
        }
        let tk = shell_colours(self.dark_mode);
        let b = pv_button_xs(ui, w::CALENDAR_DEFAULTS, &tk).on_hover_text("January and Saturday");
        rects.push((w::CALENDAR_DEFAULTS.to_string(), b.rect));
        if b.clicked() {
            self.settings.calendar = Default::default();
            self.save_settings();
            self.status_message = format!("Calendar saved: {}. Steps you already have keep their own calendar.", self.settings.calendar.status_line());
        }
        kit::strip(ui, kit::Tone::Good, &self.settings.calendar.status_line());
        kit::note(ui, w::CALENDAR_WEEKS);
        ui.add(
            egui::Label::new(
                egui::RichText::new(w::CALENDAR_NOTE)
                    .color(tk.muted)
                    .size(theme::SET_TEXT_NOTE),
            )
            .wrap(),
        );
    }

    /// House colours, the colour theme (presets, Power BI import) and their preview; "Edit colours" opens the names in place.
    fn settings_house(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        c: &ShellColours,
        rects: Rects,
    ) {
        let house = micro_parquet::charts::colours::house::list();
        if !house.is_empty() {
            ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::SET_BODY_GAP * 0.85;
            let dark = self.dark_mode;
            for h in house
                .iter()
                .take(theme::SET_SWATCHES)
            {
                let (r, resp) = ui.allocate_exact_size(
                    egui::Vec2::splat(theme::SET_SWATCH),
                    egui::Sense::hover(),
                );
                let hex = h.pick.colour().hex(dark);
                let col = egui::Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
                ui.painter()
                    .rect(r, theme::SET_SWATCH_RADIUS, col, theme::line(c.border), egui::StrokeKind::Middle);
                resp.on_hover_text(&h.name);
            }
            });
        }
        ui.horizontal(|ui| {
            let b = pv_button_xs(ui, w::EDIT_COLOURS, c);
            rects.push(("Edit house colours".to_string(), b.rect));
            if b.clicked() {
                self.open_house_colours();
            }
            if pv_button_xs(ui, w::IMPORT_PBI, c).clicked() {
                self.import_powerbi_theme(ctx);
            }
        });
        if self.house_dialog.editing {
            self.house_colour_editor(ui);
        }
        // colour theme presets (named by colour, never by bank) and a live preview
        ui.label(
            theme::semibold(w::COLOUR_THEME)
                .size(theme::SET_TEXT)
                .color(c.text),
        );
        let active_name = self.settings.theme_preset.clone().unwrap_or_else(|| {
            micro_parquet::design::default_edition_preset()
                .label()
                .to_string()
        });
        ui.horizontal_wrapped(|ui| {
            for preset in micro_parquet::design::ThemePreset::ALL {
                let resp =
                    crate::ui::kit::chips::chip(ui, preset.label(), active_name == preset.label());
                rects.push((format!("Preset {}", preset.label()), resp.rect));
                if resp.clicked() {
                    let _ = micro_parquet::design::set_active_theme(preset.to_spec());
                    crate::ui::chart_render::clear_chart_layout_cache();
                    theme::apply_ui_theme(ctx, self.dark_mode, self.ui_zoom);
                    self.settings.theme_preset = Some(preset.label().to_string());
                    self.save_settings();
                }
            }
        });
        let pal = micro_parquet::design::active_palette(self.dark_mode);
        let (prev_rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width().min(320.0), 42.0),
            egui::Sense::hover(),
        );
        let p = ui.painter();
        p.rect_filled(
            prev_rect,
            egui::epaint::CornerRadiusF32::same(micro_parquet::design::radius::CONTROL),
            theme::rgb(pal.surfaces.canvas),
        );
        let card = prev_rect.shrink(5.0);
        p.rect(
            card,
            egui::epaint::CornerRadiusF32::same(micro_parquet::design::radius::CHIP),
            theme::rgb(pal.surfaces.surface),
            egui::Stroke::new(1.0_f32, theme::rgb(pal.lines.border_subtle)), egui::StrokeKind::Middle,
        );
        for (i, col) in pal.data.series.iter().take(5).enumerate() {
            let h = 8.0 + (i as f32 * 3.0).min(16.0);
            let x = card.left() + 8.0 + i as f32 * 24.0;
            let r = egui::Rect::from_min_max(
                egui::pos2(x, card.bottom() - 4.0 - h),
                egui::pos2(x + 18.0, card.bottom() - 4.0),
            );
            p.rect_filled(r, egui::epaint::CornerRadiusF32::same(2.0), theme::rgb(*col));
        }
    }

    pub(crate) fn import_powerbi_theme(&mut self, ctx: &egui::Context) {
        #[cfg(not(test))]
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("Power BI Theme JSON", &["json"])
            .pick_file()
        {
            match std::fs::read_to_string(&p)
                .map_err(|e| anyhow::anyhow!(e))
                .and_then(|raw| micro_parquet::design::import_powerbi_theme(&raw))
            {
                Ok(imp) => {
                    let name = imp.spec.name.clone();
                    let _ = micro_parquet::design::set_active_theme(imp.spec);
                    crate::ui::chart_render::clear_chart_layout_cache();
                    theme::apply_ui_theme(ctx, self.dark_mode, self.ui_zoom);
                    self.settings.theme_preset = Some(name.clone());
                    self.save_settings();
                    self.status_message = if imp.unsupported_keys.is_empty() {
                        format!("Imported Power BI theme '{name}'.")
                    } else {
                        format!("Imported Power BI theme '{name}' (ignored {} unsupported setting(s): {}).", imp.unsupported_keys.len(), imp.unsupported_keys.iter().take(4).cloned().collect::<Vec<_>>().join(", "))
                    };
                }
                Err(e) => self.status_message = format!("Power BI theme import failed: {e}"),
            }
        }
        #[cfg(test)]
        let _ = ctx;
    }

    /// The saved sort lists as cards, and "New list"; a card (or New list) opens the editor under them.
    fn settings_sort_lists(&mut self, ui: &mut egui::Ui, c: &ShellColours, rects: Rects) {
        let mut drawn = crate::ui::sort_lists::SortListRects::default();
        let mut open: Option<String> = None;
        let from = ui.cursor().min;
        if self.sort_lists.lists.is_empty() {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(w::NO_SORT_LISTS)
                        .color(c.muted)
                        .size(theme::SET_TEXT_NOTE),
                )
                .wrap(),
            );
        }
        for l in &self.sort_lists.lists {
            let shown: Vec<&str> = l.values.iter().map(|s| s.as_str()).collect();
            let picked = self.sort_lists.editing && self.sort_lists.editor.opened_from.as_deref() == Some(l.name.as_str());
            let card = egui::Frame::NONE
                .fill(c.elevated)
                .stroke(theme::line(if picked { theme::tokens(self.dark_mode).accent } else { c.border }))
                .corner_radius(theme::SET_CARD_RADIUS)
                .inner_margin(theme::SET_CARD_PAD)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(theme::medium(&l.name).color(c.text));
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(shown.join(", "))
                                .color(c.muted)
                                .size(theme::SET_TEXT_NOTE)
                                .family(egui::FontFamily::Monospace),
                        )
                        .truncate()
                        .selectable(false),
                    );
                });
            let r = ui.interact(card.response.rect, ui.scope_id().with(("sort_list_card", &l.name)), egui::Sense::click()).on_hover_text("Edit this list");
            drawn.list_rows.push((l.name.clone(), r.rect));
            if r.clicked() {
                open = Some(l.name.clone());
            }
        }
        let b = pv_button_xs(ui, w::NEW_LIST, c);
        rects.push(("Edit sort lists".to_string(), b.rect));
        drawn.buttons.push(("New list".to_string(), b.rect));
        if b.clicked() {
            self.open_sort_lists();
            self.sort_lists.new_list();
        }
        if let Some(name) = open {
            self.open_sort_lists();
            self.sort_lists.open(&name);
        }
        drawn.list = egui::Rect::from_min_max(from, ui.min_rect().max);
        if self.sort_lists.editing {
            divider(ui, c);
            self.sort_list_editor(ui, drawn);
        }
    }

    fn settings_toolbar(&mut self, ui: &mut egui::Ui, c: &ShellColours, rects: Rects) {
        let r = crate::ui::kit::controls::checkbox(ui, &mut self.show_summary_row, w::SUMMARY_STRIP);
        rects.push(("Summary row".to_string(), r.rect));
        ui.label(theme::label_text(w::TABS_HEAD).color(c.muted));
        for t in crate::ui::steps::RightTab::ALL {
            let mut on = !self.settings.side_panel_hidden.iter().any(|n| n == t.name());
            let r = crate::ui::kit::controls::checkbox(ui, &mut on, t.name());
            rects.push((format!("Tab {}", t.name()), r.rect));
            if r.changed() {
                self.set_side_tab_visible(t, on);
            }
        }
    }

    /// About: the version, what the app is, its data folder, the masking key and the fonts.
    fn settings_about(&mut self, ui: &mut egui::Ui, c: &ShellColours, rects: Rects) {
        use micro_parquet::edition;
        let mut out = crate::app::AboutRects::default();
        let line = |ui: &mut egui::Ui, text: String| ui.add(egui::Label::new(egui::RichText::new(text).color(c.muted).size(theme::SET_TEXT_NOTE)).wrap()).rect;
        out.version = ui.label(theme::semibold(format!("{} \u{2014} {}", edition::APP_NAME, edition::APP_VERSION)).color(c.text)).rect;
        out.build = line(ui, format!("Built {}", env!("MP_BUILD_DATE")));
        line(ui, edition::APP_ABOUT.to_string());
        line(ui, w::ABOUT_OFFLINE.to_string());
        kit::label(ui, &format!("Data folder ({})", edition::PORTABLE_DIR_NAME));
        let folder = self.paths.root_dir.display().to_string();
        out.folder = ui.add(egui::Label::new(theme::mono(folder.clone())).truncate()).on_hover_text(folder).rect;
        let b = pv_button_xs(ui, w::OPEN_FOLDER, c);
        out.open_folder = b.rect;
        rects.push((w::OPEN_FOLDER.to_string(), b.rect));
        if b.clicked() {
            self.open_data_folder();
        }
        kit::label(ui, "Masking key");
        let key = match micro_parquet::engine::read_pii_key(&micro_parquet::engine::pii_key_path()) {
            Ok(Some(k)) => micro_parquet::engine::pii_key_fingerprint(&k),
            Ok(None) => "not created yet (it is made the first time a column is masked)".to_string(),
            Err(e) => format!("could not be read: {:#}", e),
        };
        out.key = ui.add(egui::Label::new(theme::mono(key)).wrap()).rect;
        kit::label(ui, "Fonts");
        out.fonts = line(ui, w::ABOUT_FONTS.to_string());
        self.about_rects = out;
    }
}

/// Edition: which program this is. The edition is chosen when the app is built, so this shows it and cannot switch it.
fn settings_edition(ui: &mut egui::Ui, c: &ShellColours, rects: Rects) {
    ui.add(
        egui::Label::new(
            egui::RichText::new(w::EDITION_NOTE)
                .color(c.text2)
                .size(theme::SET_TEXT_NOTE),
        )
        .wrap(),
    );
    let mp = micro_parquet::edition::HAS_BANKING;
    ui.horizontal(|ui| {
        for (name, is_mp) in [(w::EDITION_PIVOTRY, false), (w::EDITION_MP, true)] {
            let r = seg_button(ui, name, mp == is_mp, c);
            rects.push((format!("Edition {name}"), r.rect));
            if mp != is_mp {
                r.on_hover_text(w::EDITION_OTHER_TIP);
            }
        }
    });
    let note = if mp {
        w::EDITION_MP_NOTE
    } else {
        w::EDITION_PIVOTRY_NOTE
    };
    ui.add(
        egui::Label::new(
            egui::RichText::new(note)
                .color(c.muted)
                .size(theme::SET_TEXT_NOTE),
        )
        .wrap(),
    );
}

fn zoom_option(pct: i32) -> String {
    match pct {
        125 => w::ZOOM_OFFICE.to_string(),
        p => format!("{p}%"),
    }
}

/// The prototype's `flex justify-between items-center`: the label on the left, the control on the right, 560 px at most.
fn row(ui: &mut egui::Ui, label: &str, controls: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.set_width(ui.available_width().min(theme::SET_BODY_MAX_W));
        ui.label(label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), controls);
    });
}

fn divider(ui: &mut egui::Ui, c: &ShellColours) {
    let (r, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(theme::SET_BODY_MAX_W), 1.0),
        egui::Sense::hover(),
    );
    ui.painter().rect_filled(r, 0.0, c.border);
}

/// A list entry: `px-2.5 py-1.5 rounded-lg`, the open one in the accent colour on its soft fill, semibold.
fn nav_item(ui: &mut egui::Ui, label: &str, on: bool, c: &ShellColours) -> egui::Response {
    let font = egui::FontId::new(
        theme::SET_TEXT,
        if on {
            theme::family_semibold()
        } else {
            egui::FontFamily::Proportional
        },
    );
    let h = theme::SET_TEXT * theme::SHELL_LINE + 2.0 * theme::SET_NAV_PAD.y;
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(theme::SET_NAV_W - 2.0 * theme::SET_NAV_OUTER, h),
        egui::Sense::click(),
    );
    if on {
        ui.painter()
            .rect_filled(rect, theme::SET_NAV_RADIUS, c.accent_soft);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, theme::SET_NAV_RADIUS, c.hover);
    }
    ui.painter().text(
        egui::pos2(rect.left() + theme::SET_NAV_PAD.x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        if on { c.accent } else { c.text },
    );
    resp
}

/// One button of a pv-seg switch.
fn seg_button(ui: &mut egui::Ui, label: &str, on: bool, c: &ShellColours) -> egui::Response {
    let b = egui::Button::new(
        egui::RichText::new(label)
            .size(theme::TEXT_SHELL_BTN)
            .family(theme::family_medium())
            .color(if on { c.text } else { c.text2 }),
    )
    .fill(if on { c.surface } else { c.elevated })
    .stroke(if on {
        theme::line(c.border)
    } else {
        egui::Stroke::NONE
    })
    .corner_radius(theme::SHELL_SEG_BTN_RADIUS);
    ui.add(b)
}

/// `pv-btn`: 11.5 px, bordered.
pub(super) fn pv_button(ui: &mut egui::Ui, label: &str, c: &ShellColours) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(theme::TEXT_HOME_BTN)
                .family(theme::family_medium())
                .color(c.text),
        )
        .fill(c.surface)
        .stroke(theme::line(c.border))
        .corner_radius(theme::HOME_BTN_RADIUS),
    )
}

/// `pv-btn pv-btn-xs`: 11 px.
pub(super) fn pv_button_xs(ui: &mut egui::Ui, label: &str, c: &ShellColours) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(theme::TEXT_SHELL_BTN)
                .family(theme::family_medium())
                .color(c.text),
        )
        .fill(c.surface)
        .stroke(theme::line(c.border))
        .corner_radius(theme::SHELL_BTN_RADIUS),
    )
}
