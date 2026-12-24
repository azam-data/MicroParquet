//! v6 T5: the prototype's blueprint window ("JSON / PBIT Importer"): the JSON at the left, what each name in it becomes in
//! this project at the right, and Apply, which adds the blueprint's pages to the dashboard through the one change path.

use crate::app::MicroParquetApp;
use crate::ui::theme;
use eframe::egui;
use micro_parquet::blueprint::{self as bp, Blueprint, Mapping, Slot, SlotKind, TabName, Targets};

pub mod words {
    pub const TITLE: &str = "Declarative Blueprint & Slot Auto-Mapping";
    pub const CHIP: &str = "JSON / PBIT Importer";
    pub const EXPORT: &str = "Export Current JSON";
    pub const SOURCE: &str = "Blueprint JSON";
    pub const OPEN_FILE: &str = "Open file\u{2026}";
    pub const HINT: &str = "Paste a blueprint here, or open a .json file. Power BI .pbit files can't be read yet.";
    pub const PREVIEW: &str = "2-Column Slot Auto-Mapping Preview";
    pub const NOT_MATCHED: &str = "Not matched";
    pub const MATCH_SAME: &str = "Match: same name";
    pub const MATCH_CLOSE: &str = "Match: name differs in capitals or spaces";
    pub const MATCH_PICKED: &str = "Picked by you";
    pub const MATCH_NONE: &str = "No match";
    pub const NOTE: &str = "Mappings bind automatically to your active local star schema.";
    pub const CANCEL: &str = "Cancel";
    pub const APPLY: &str = "Apply Blueprint to Dashboard";
    pub const ARROW: &str = "\u{2192}";
}

#[derive(Default)]
pub struct BlueprintDlg {
    pub text: String,
    /// What `text` reads as, and the text it was read from.
    parsed: Option<(String, Result<Blueprint, String>)>,
    pub mapping: Mapping,
    pub message: String,
}

impl BlueprintDlg {
    pub fn blueprint(&self) -> Option<&Blueprint> {
        self.parsed.as_ref().and_then(|(_, r)| r.as_ref().ok())
    }

    pub fn error(&self) -> Option<&str> {
        self.parsed.as_ref().and_then(|(_, r)| r.as_ref().err()).map(String::as_str)
    }

    fn read(&mut self, targets: &Targets) {
        if self.parsed.as_ref().is_some_and(|(t, _)| *t == self.text) {
            return;
        }
        self.message.clear();
        if self.text.trim().is_empty() {
            self.parsed = None;
            self.mapping.clear();
            return;
        }
        let r = bp::parse(&self.text).map_err(|e| format!("{e:#}"));
        self.mapping = r.as_ref().map(|b| bp::auto_match(b, targets)).unwrap_or_default();
        self.parsed = Some((self.text.clone(), r));
    }

    /// Sets one slot; a table's fields are matched again in the table it now points to.
    pub fn set(&mut self, targets: &Targets, slot: &Slot, value: Option<String>) {
        match value {
            Some(v) => self.mapping.insert(slot.clone(), v),
            None => self.mapping.remove(slot),
        };
        if slot.kind == SlotKind::Table {
            let Some(b) = self.parsed.as_ref().and_then(|(_, r)| r.as_ref().ok()) else { return };
            for field in b.slots().into_iter().filter(|s| s.kind == SlotKind::Field && s.table == slot.name) {
                self.mapping.remove(&field);
                if let Some((v, _)) = bp::match_of(b, &field, targets, &self.mapping) {
                    self.mapping.insert(field, v);
                }
            }
        }
    }
}

impl MicroParquetApp {
    pub(crate) fn open_blueprint_importer(&mut self) {
        self.dashboard_ui.blueprint = Some(BlueprintDlg::default());
    }

    /// Every tab with its project key (a blueprint names them).
    pub(crate) fn blueprint_tab_names(&self) -> Vec<TabName> {
        self.tabs.iter().filter_map(|t| self.project.keys.get(&t.id).map(|k| TabName { key: k.clone(), title: t.title.clone() })).collect()
    }

    pub(crate) fn blueprint_targets(&mut self) -> Targets {
        let mut t = Targets::default();
        for i in 0..self.tabs.len() {
            let id = self.tabs[i].id;
            let key = self.model_ensure_key(id);
            let tab = &self.tabs[i];
            if self.chart_tabs.contains_key(&id) || tab.steps.iter().any(|s| s.as_pivot_spec().is_some()) {
                t.tabs.push((key, tab.title.clone()));
            } else {
                let cols = tab.cached_slice.get_column_names().iter().map(|c| c.to_string()).collect();
                t.tables.push((key, tab.title.clone(), cols));
            }
        }
        let model = &self.project.model;
        t.measures = model.measures.iter().map(|m| m.name().to_string()).chain(model.formula_measures.iter().map(|m| m.name.clone())).collect();
        t
    }

    /// Adds the matched pages to the dashboard: one undo step, on the step log.
    pub(crate) fn apply_blueprint(&mut self) -> Result<String, String> {
        let dlg = self.dashboard_ui.blueprint.as_ref().ok_or("The blueprint window is closed.")?;
        let (blueprint, mapping) = (dlg.blueprint().ok_or("Open or paste a blueprint first.")?.clone(), dlg.mapping.clone());
        if self.shell6.mode.is_read_only() {
            return Err(crate::ui::v6::dashboard::words::READ_ONLY.to_string());
        }
        if !self.project.active {
            return Err(crate::ui::dashboard::NO_PROJECT.to_string());
        }
        let mut taken: Vec<String> = self.project.dashboard.iter().flat_map(|d| d.pages.iter()).flat_map(|p| std::iter::once(p.id.clone()).chain(p.items.iter().map(|i| i.id.clone())).chain(p.filters.iter().map(|f| f.id.clone()))).collect();
        let ui = &mut self.dashboard_ui;
        let applied = bp::apply(&blueprint, &mapping, &mut |prefix| {
            let id = ui.fresh_id(prefix, &taken);
            taken.push(id.clone());
            id
        })
        .map_err(|e| format!("{e:#}"))?;
        if !self.dashboard_command() {
            return Err(crate::ui::dashboard::NO_PROJECT.to_string());
        }
        let before = self.project.dashboard.clone().unwrap_or_default();
        let mut after = before.clone();
        let first = after.pages.len();
        let (pages, cards, left) = (applied.pages.len(), applied.cards, applied.left_out);
        after.pages.extend(applied.pages);
        after.validate().map_err(|e| format!("{e:#}"))?;
        self.settle_dashboard_edit(before, after, false);
        self.dashboard_ui.page = first;
        self.dashboard_ui.selected = None;
        self.activate_panel6(micro_parquet::shell6::Panel6::DashboardStudio);
        let left = if left == 0 { String::new() } else { format!(" {left} left out: no match.") };
        Ok(format!("Imported the blueprint: {pages} page(s), {cards} card(s).{left}"))
    }

    fn export_current_blueprint(&mut self) -> String {
        let Some(dash) = self.project.dashboard.clone() else { return crate::ui::dashboard::NO_PROJECT.to_string() };
        let picked = self.dashboard_ui.blueprint_file.take().or_else(|| if cfg!(test) { None } else { rfd::FileDialog::new().add_filter("JSON blueprint", &["json"]).set_file_name(format!("{}.json", dash.title)).set_title("Export the dashboard's blueprint").save_file() });
        let Some(path) = picked else { return String::new() };
        bp::export(&dash, &self.blueprint_tab_names(), &path).unwrap_or_else(|e| format!("{e:#}"))
    }

    fn open_blueprint_file(&mut self) -> Option<Result<String, String>> {
        let path = self.dashboard_ui.blueprint_file.take().or_else(|| if cfg!(test) { None } else { rfd::FileDialog::new().add_filter("JSON blueprint", &["json", "pbit"]).set_title("Open a dashboard blueprint").pick_file() })?;
        Some(std::fs::read(&path).map_err(|e| format!("The file {} could not be read: {e}", path.display())).map(|b| String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string()))
    }

    /// The window, over whatever page is open.
    pub(crate) fn render_blueprint_dialog(&mut self, ctx: &egui::Context) {
        if self.dashboard_ui.blueprint.is_none() {
            return;
        }
        let targets = self.blueprint_targets();
        let mut dlg = self.dashboard_ui.blueprint.take().unwrap_or_default();
        dlg.read(&targets);
        let c = super::shell_colours(self.dark_mode);
        let canvas = theme::rgb(micro_parquet::design::active_palette(self.dark_mode).surfaces.canvas);
        let screen = ctx.content_rect().size();
        let size = egui::vec2((screen.x * theme::AC_VW).min(theme::AC_MAX_W), (screen.y * theme::AC_VH).min(theme::AC_MAX_H));
        let (mut close, mut go, mut export, mut open) = (false, false, false, false);
        let mut picked: Option<(Slot, Option<String>)> = None;
        let mut rects: Vec<(String, egui::Rect)> = Vec::new();
        let slots = dlg.blueprint().map(Blueprint::slots).unwrap_or_default();
        let matched = slots.iter().filter(|s| dlg.mapping.contains_key(*s)).count();
        let no_project = !self.project.active;
        theme::sheet(ctx, words::TITLE, size, |ui, size| {
            let (whole, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            rects.push(("Blueprint window".into(), whole));
            let head = egui::Rect::from_min_size(whole.min, egui::vec2(whole.width(), theme::AC_HEAD_H));
            let foot = egui::Rect::from_min_max(egui::pos2(whole.left(), whole.bottom() - theme::AC_FOOT_H), whole.max);
            let body = egui::Rect::from_min_max(egui::pos2(whole.left(), head.bottom()), egui::pos2(whole.right(), foot.top()));
            let left = egui::Rect::from_min_max(body.min, egui::pos2(body.center().x, body.bottom()));
            let right = egui::Rect::from_min_max(egui::pos2(body.center().x, body.top()), body.max);
            let bold = |s: &str, size: f32| egui::RichText::new(s).font(egui::FontId::new(size, theme::family_semibold()));

            let mut h = ui.new_child(egui::UiBuilder::new().max_rect(head.shrink2(egui::vec2(theme::AC_PAD, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
            h.spacing_mut().item_spacing.x = theme::AC_HEAD_GAP;
            let chip = h.painter().layout_no_wrap(words::CHIP.to_string(), egui::FontId::new(theme::AC_SMALL, theme::family_semibold()), c.accent);
            let (cr, _) = h.allocate_exact_size(chip.size() + 2.0 * theme::AC_CHIP_PAD, egui::Sense::hover());
            h.painter().rect_filled(cr, theme::AC_CHIP_RADIUS, c.accent_soft);
            h.painter().galley(cr.min + theme::AC_CHIP_PAD, chip, c.accent);
            h.label(bold(words::TITLE, theme::AC_TITLE).color(c.text));
            h.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(egui::RichText::new(theme::ph::X).color(c.text)).frame(false)).on_hover_text("Close (Esc)").clicked() {
                    close = true;
                }
                let r = ui.add(egui::Button::new(egui::RichText::new(words::EXPORT).size(theme::XS_BTN_TEXT)));
                rects.push((words::EXPORT.into(), r.rect));
                export = r.clicked();
            });
            ui.painter().hline(whole.x_range(), head.bottom() - 0.5, theme::line(c.border));

            ui.painter().rect_filled(right, 0.0, canvas);
            ui.painter().vline(left.right() - 0.5, body.y_range(), theme::line(c.border));
            let mut l = ui.new_child(egui::UiBuilder::new().max_rect(left.shrink(theme::AC_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
            l.set_clip_rect(left);
            l.horizontal(|ui| {
                ui.label(bold(&words::SOURCE.to_uppercase(), theme::AC_SMALL).color(c.muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let r = ui.add(egui::Button::new(egui::RichText::new(words::OPEN_FILE).size(theme::XS_BTN_TEXT)));
                    rects.push((words::OPEN_FILE.into(), r.rect));
                    open = r.clicked();
                });
            });
            l.add_space(theme::AC_PREVIEW_GAP);
            if let Some(e) = dlg.error() {
                theme::error_label(&mut l, e);
                l.add_space(theme::AC_PREVIEW_GAP);
            }
            let h_left = l.available_height();
            egui::ScrollArea::vertical().id_salt("blueprint_json").max_height(h_left).auto_shrink([false, false]).show(&mut l, |ui| {
                let r = ui.add(egui::TextEdit::multiline(&mut dlg.text).code_editor().font(egui::FontId::monospace(theme::BP_CODE)).hint_text(words::HINT).desired_width(f32::INFINITY).min_size(egui::vec2(0.0, h_left - theme::AC_PREVIEW_GAP)));
                rects.push(("Blueprint text".into(), r.rect));
            });

            let mut r = ui.new_child(egui::UiBuilder::new().max_rect(right.shrink(theme::AC_PAD)).layout(egui::Layout::top_down(egui::Align::Min)));
            r.set_clip_rect(right);
            r.horizontal(|ui| {
                ui.label(bold(&words::PREVIEW.to_uppercase(), theme::AC_SMALL).color(c.muted));
                if !slots.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let tick = if matched == slots.len() { " \u{2713}" } else { "" };
                        ui.label(bold(&format!("{matched} / {} Auto-Matched{tick}", slots.len()), theme::AC_SMALL).color(c.accent));
                    });
                }
            });
            r.add_space(theme::AC_PREVIEW_GAP);
            egui::ScrollArea::vertical().id_salt("blueprint_slots").auto_shrink([false, false]).show(&mut r, |ui| {
                ui.spacing_mut().item_spacing.y = theme::BP_SLOT_GAP;
                let Some(b) = dlg.blueprint() else { return };
                for (k, slot) in slots.iter().enumerate() {
                    let shown = match slot.kind {
                        SlotKind::Table | SlotKind::Tab => b.tab_title(&slot.name).to_string(),
                        SlotKind::Field => format!("{}.{}", b.tab_title(&slot.table), slot.name),
                        SlotKind::Measure => slot.name.clone(),
                    };
                    let now = dlg.mapping.get(slot);
                    let how = match (now, bp::match_of(b, slot, &targets, &dlg.mapping)) {
                        (None, _) => words::MATCH_NONE,
                        (Some(v), Some((auto, how))) if *v == auto => {
                            if how == bp::Match::Same {
                                words::MATCH_SAME
                            } else {
                                words::MATCH_CLOSE
                            }
                        }
                        _ => words::MATCH_PICKED,
                    };
                    let choices = bp::choices(slot, &targets, &dlg.mapping);
                    let label = now.and_then(|v| choices.iter().find(|(x, _)| x == v)).map(|(_, s)| s.clone()).unwrap_or_else(|| words::NOT_MATCHED.to_string());
                    egui::Frame::NONE.fill(c.surface).stroke(theme::line(c.border)).corner_radius(theme::AC_CHIP_RADIUS).inner_margin(theme::BP_SLOT_PAD).show(ui, |ui| {
                        let w = ui.available_width();
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(w * theme::BP_NAME_SHARE);
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.add(egui::Label::new(egui::RichText::new(shown).font(egui::FontId::new(theme::AC_SMALL, theme::family_mono_semibold())).color(c.text)).truncate());
                                ui.label(egui::RichText::new(format!("{} \u{b7} {how}", slot.kind.word())).size(theme::BP_SLOT_SUB).color(c.muted));
                            });
                            ui.add_sized([w * theme::BP_ARROW_SHARE, theme::AC_TITLE], egui::Label::new(bold(words::ARROW, theme::AC_TEXT).color(c.accent)));
                            let combo = crate::ui::kit::controls::combo::from_id_salt(("blueprint_slot", k)).width(ui.available_width()).selected_text(label).show_ui(ui, |ui| {
                                if ui.selectable_label(now.is_none(), words::NOT_MATCHED).clicked() {
                                    picked = Some((slot.clone(), None));
                                }
                                for (value, name) in &choices {
                                    if ui.selectable_label(now == Some(value), name).clicked() {
                                        picked = Some((slot.clone(), Some(value.clone())));
                                    }
                                }
                            });
                            rects.push((format!("Slot {}", k), combo.response.rect));
                        });
                    });
                }
            });

            ui.painter().hline(whole.x_range(), foot.top() + 0.5, theme::line(c.border));
            let mut f = ui.new_child(egui::UiBuilder::new().max_rect(foot.shrink2(egui::vec2(theme::AC_PAD, 0.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
            f.spacing_mut().item_spacing.x = theme::AC_BTN_GAP;
            let why = if no_project { Some(crate::ui::dashboard::NO_PROJECT) } else if dlg.blueprint().is_none() { Some(words::HINT) } else { None };
            let resp = f.add_enabled_ui(why.is_none(), |ui| theme::primary_button(ui, words::APPLY)).inner;
            rects.push((words::APPLY.into(), resp.rect));
            go = resp.clicked();
            if let Some(why) = why {
                resp.on_disabled_hover_text(why);
            }
            if f.button(words::CANCEL).clicked() {
                close = true;
            }
            f.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let note = if !dlg.message.is_empty() { dlg.message.as_str() } else if no_project { crate::ui::dashboard::NO_PROJECT } else { words::NOTE };
                ui.add(egui::Label::new(egui::RichText::new(note).size(theme::AC_TABLE_TEXT).color(c.muted)).truncate());
            });
        });
        if let Some((slot, value)) = picked {
            dlg.set(&targets, &slot, value);
        }
        if open {
            match self.open_blueprint_file() {
                Some(Ok(text)) => dlg.text = text,
                Some(Err(e)) => dlg.message = e,
                None => {}
            }
        }
        if export {
            dlg.message = self.export_current_blueprint();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        self.dashboard_ui.blueprint_rects = rects;
        self.dashboard_ui.blueprint = Some(dlg);
        if go {
            match self.apply_blueprint() {
                Ok(msg) => {
                    self.status_message = msg;
                    close = true;
                }
                Err(e) => {
                    if let Some(d) = self.dashboard_ui.blueprint.as_mut() {
                        d.message = e;
                    }
                }
            }
        }
        if close {
            self.dashboard_ui.blueprint = None;
        }
    }
}
