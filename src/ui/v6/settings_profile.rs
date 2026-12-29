//! Settings ▸ House colours ▸ Colour profile: the ready-made profiles, the user's own, and the editor of the five colours of one.
//! The colours, the names and the files are `micro_parquet::design::profiles`; this only lays them out. Not in the prototype: it
//! uses the Settings dialog's own sizes, buttons and cards.

use super::settings::pv_button_xs;
use super::{words::settings as w, ShellColours};
use crate::ui::kit::chips::chip;
use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use micro_parquet::design::{self, profiles, Rgb, ThemePreset, ThemeSpec};

/// The profile being made or changed.
#[derive(Clone, Debug, Default)]
pub struct ProfileEditor {
    pub open: bool,
    /// The name of the profile being changed (none: a new one).
    pub was: Option<String>,
    /// The profile a new one is a copy of.
    pub start: String,
    pub base: ThemeSpec,
    pub name: String,
    /// The five colours as last read, and the text in their boxes.
    pub colours: [Rgb; profiles::COLOURS],
    pub codes: [String; profiles::COLOURS],
    pub error: Option<String>,
    /// "Delete" was pressed for this profile: it asks once more.
    pub deleting: Option<String>,
}

impl ProfileEditor {
    /// Fills the five boxes from `spec`; the name stays.
    fn copy_colours(&mut self, spec: ThemeSpec) {
        self.colours = profiles::five(&spec);
        self.codes = self.colours.map(|c| c.hex());
        self.start = spec.name.clone();
        self.base = spec;
        self.error = None;
    }

    pub(crate) fn spec(&self) -> ThemeSpec {
        profiles::with_five(&self.base, &self.name, &self.colours)
    }

    /// The first box whose text is not a colour.
    fn code_problem(&self) -> Option<String> {
        self.codes.iter().enumerate().find(|(_, t)| profiles::parse_colour(t).is_none()).map(|(i, t)| format!("Colour {}: '{}' is not a colour code. Write it like #FF69B4.", i + 1, t.trim()))
    }
}

impl MicroParquetApp {
    fn profiles_dir(&self) -> std::path::PathBuf {
        design::themes_dir(&self.paths.root_dir)
    }

    /// Draws the app and its charts in a profile, and keeps the choice for the next start.
    fn use_profile(&mut self, ctx: &egui::Context, spec: ThemeSpec) {
        self.settings.theme_preset = Some(spec.name.clone());
        let _ = design::set_active_theme(spec);
        crate::ui::chart_render::clear_chart_layout_cache();
        theme::apply_ui_theme(ctx, self.dark_mode, self.ui_zoom);
        self.save_settings();
    }

    /// Keeps an imported Power BI theme among the user's profiles and uses it. Returns the name it got.
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn keep_imported_profile(&mut self, ctx: &egui::Context, mut spec: ThemeSpec) -> anyhow::Result<String> {
        let dir = self.profiles_dir();
        spec.name = spec.name.trim().chars().take(profiles::MAX_NAME).collect();
        // the same theme imported again replaces itself; a ready-made profile is never replaced
        if profiles::name_problem(&dir, &spec.name, Some(&spec.name)).is_some() {
            spec.name = profiles::copy_name(&dir, &spec.name);
        }
        profiles::save(&dir, &spec, Some(&spec.name))?;
        let name = spec.name.clone();
        self.use_profile(ctx, spec);
        Ok(name)
    }

    pub(super) fn settings_profile(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, c: &ShellColours, rects: &mut Vec<(String, egui::Rect)>) {
        let dir = self.profiles_dir();
        let (own, problems) = profiles::list(&dir);
        ui.label(theme::semibold(w::PROFILE_HEAD).size(theme::SET_TEXT).color(c.text));
        kit::note(ui, w::PROFILE_NOTE);
        let active = design::active_theme_spec().name;
        let all: Vec<ThemeSpec> = ThemePreset::ALL.into_iter().map(|p| p.to_spec()).chain(own.iter().cloned()).collect();
        let mut picked = None;
        ui.horizontal_wrapped(|ui| {
            for spec in &all {
                let r = chip(ui, &spec.name, active == spec.name);
                rects.push((format!("Preset {}", spec.name), r.rect));
                if r.clicked() {
                    picked = Some(spec.clone());
                }
            }
        });
        if let Some(spec) = picked {
            self.profile_editor.deleting = None;
            self.use_profile(ctx, spec);
        }
        for p in &problems {
            kit::strip(ui, kit::Tone::Look, p);
        }
        if self.profile_editor.open {
            self.profile_editor_card(ui, ctx, c, &all, rects);
            return;
        }
        samples(ui, &design::active_theme_spec(), rects);
        let mine = own.iter().find(|s| s.name == design::active_theme_spec().name).cloned();
        ui.horizontal_wrapped(|ui| {
            let mut button = |ui: &mut egui::Ui, label: &str| {
                let r = pv_button_xs(ui, label, c);
                rects.push((label.to_string(), r.rect));
                r.clicked()
            };
            if button(ui, w::PROFILE_NEW) {
                let spec = design::active_theme_spec();
                self.profile_editor = ProfileEditor { open: true, name: profiles::copy_name(&dir, &spec.name), ..Default::default() };
                self.profile_editor.copy_colours(spec);
            }
            if let Some(spec) = mine {
                if button(ui, w::PROFILE_EDIT) {
                    self.profile_editor = ProfileEditor { open: true, was: Some(spec.name.clone()), name: spec.name.clone(), ..Default::default() };
                    self.profile_editor.copy_colours(spec);
                } else if self.profile_editor.deleting.as_deref() != Some(spec.name.as_str()) {
                    if button(ui, w::PROFILE_DELETE) {
                        self.profile_editor.deleting = Some(spec.name);
                    }
                } else {
                    ui.label(egui::RichText::new(format!("Delete '{}'?", spec.name)).size(theme::SET_TEXT_NOTE).color(c.text));
                    if button(ui, w::PROFILE_DELETE_YES) {
                        self.profile_editor.deleting = None;
                        match profiles::delete(&dir, &spec.name) {
                            Ok(()) => {
                                self.use_profile(ctx, ThemeSpec::default());
                                self.status_message = format!("The colour profile '{}' was deleted.", spec.name);
                            }
                            Err(e) => self.status_message = format!("{e:#}"),
                        }
                    }
                    if button(ui, w::PROFILE_KEEP) {
                        self.profile_editor.deleting = None;
                    }
                }
            }
            if button(ui, w::IMPORT_PBI) {
                self.import_powerbi_theme(ctx);
            }
        });
    }

    fn profile_editor_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, c: &ShellColours, all: &[ThemeSpec], rects: &mut Vec<(String, egui::Rect)>) {
        let dir = self.profiles_dir();
        let mut ed = std::mem::take(&mut self.profile_editor);
        let mut save = false;
        kit::card(ui, |ui| {
            ui.set_width(ui.available_width());
            if ed.was.is_none() {
                let options: Vec<(String, String)> = all.iter().map(|s| (s.name.clone(), s.name.clone())).collect();
                let (before, usual_name) = (ed.start.clone(), profiles::copy_name(&dir, &ed.start));
                let r = kit::choice_box(ui, "profile_start", w::PROFILE_START, &mut ed.start, &options);
                rects.push((w::PROFILE_START.to_string(), r.rect));
                if ed.start != before {
                    if let Some(spec) = all.iter().find(|s| s.name == ed.start) {
                        // a name the user typed stays
                        if ed.name == usual_name {
                            ed.name = profiles::copy_name(&dir, &spec.name);
                        }
                        ed.copy_colours(spec.clone());
                    }
                }
                kit::gap(ui);
            }
            let r = kit::text_box(ui, w::PROFILE_NAME, &mut ed.name);
            rects.push((w::PROFILE_NAME.to_string(), r.rect));
            kit::gap(ui);
            kit::label(ui, w::PROFILE_FIVE);
            kit::note(ui, w::PROFILE_FIVE_NOTE);
            for (i, role) in w::PROFILE_ROLES.iter().enumerate() {
                ui.horizontal(|ui| {
                    let mut rgb = [ed.colours[i].r, ed.colours[i].g, ed.colours[i].b];
                    let r = ui
                        .scope(|ui| {
                            ui.spacing_mut().interact_size = theme::SET_PROFILE_SWATCH;
                            ui.color_edit_button_srgb(&mut rgb)
                        })
                        .inner;
                    rects.push((format!("Colour {}", i + 1), r.rect));
                    let now = Rgb::new(rgb[0], rgb[1], rgb[2]);
                    if now != ed.colours[i] {
                        ed.colours[i] = now;
                        ed.codes[i] = now.hex();
                    }
                    let r = ui.add(egui::TextEdit::singleline(&mut ed.codes[i]).font(egui::TextStyle::Monospace).desired_width(theme::SET_PROFILE_CODE_W));
                    rects.push((format!("Code {}", i + 1), r.rect));
                    if r.changed() {
                        if let Some(typed) = profiles::parse_colour(&ed.codes[i]) {
                            ed.colours[i] = typed;
                        }
                    }
                    ui.add(egui::Label::new(egui::RichText::new(*role).size(theme::SET_TEXT_NOTE).color(c.muted)).truncate());
                });
            }
            kit::gap(ui);
            kit::label(ui, w::PROFILE_PREVIEW);
            let spec = ed.spec();
            samples(ui, &spec, rects);
            for line in profiles::advice(&spec) {
                kit::note(ui, line);
            }
            if let Some(e) = &ed.error {
                kit::strip(ui, kit::Tone::Stopped, e);
            }
            ui.horizontal(|ui| {
                let r = theme::primary_button(ui, w::PROFILE_SAVE);
                rects.push((w::PROFILE_SAVE.to_string(), r.rect));
                save = r.clicked();
                let r = pv_button_xs(ui, w::CANCEL, c);
                rects.push((w::CANCEL.to_string(), r.rect));
                if r.clicked() {
                    ed.open = false;
                }
            });
        });
        if save {
            let spec = ed.spec();
            let saved = match ed.code_problem() {
                Some(p) => Err(anyhow::anyhow!(p)),
                None => profiles::save(&dir, &spec, ed.was.as_deref()),
            };
            match saved {
                Ok(()) => {
                    ed = ProfileEditor::default();
                    self.status_message = format!("The colour profile '{}' is saved and in use.", spec.name);
                    self.use_profile(ctx, spec);
                }
                Err(e) => ed.error = Some(format!("{e:#}")),
            }
        }
        self.profile_editor = ed;
    }
}

/// What a profile looks like: a button, a link, a warning and the five chart colours, in the light theme and in the dark one.
fn samples(ui: &mut egui::Ui, spec: &ThemeSpec, rects: &mut Vec<(String, egui::Rect)>) {
    let gap = theme::SET_BODY_GAP;
    let (whole, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::SET_SAMPLE_H), egui::Sense::hover());
    let wide = (whole.width() - gap) / 2.0;
    for (i, (dark, word)) in [(false, w::SAMPLE_LIGHT), (true, w::SAMPLE_DARK)].into_iter().enumerate() {
        let card = egui::Rect::from_min_size(whole.min + egui::vec2(i as f32 * (wide + gap), 0.0), egui::vec2(wide, whole.height()));
        rects.push((format!("Sample {word}"), card));
        sample(&ui.painter_at(card.expand(1.0)), card, &design::derive_palette(spec, dark).0, word);
    }
}

fn sample(p: &egui::Painter, card: egui::Rect, pal: &design::Palette, word: &str) {
    use egui::{Align2, FontId, Rect};
    p.rect(card, theme::SET_CARD_RADIUS, theme::rgb(pal.surfaces.surface), theme::line(theme::rgb(pal.lines.border_subtle)), egui::StrokeKind::Inside);
    let area = card.shrink(theme::SET_SAMPLE_PAD);
    let small = FontId::new(theme::SET_TEXT_NOTE, theme::family_medium());
    let button = Rect::from_min_size(area.min, theme::SET_SAMPLE_BUTTON);
    p.rect_filled(button, theme::SHELL_BTN_RADIUS, theme::rgb(pal.brand.brand));
    p.text(button.center(), Align2::CENTER_CENTER, w::SAMPLE_BUTTON, small.clone(), theme::rgb(pal.text.on_brand));
    p.text(egui::pos2(button.right() + theme::SET_SAMPLE_PAD, button.center().y), Align2::LEFT_CENTER, w::SAMPLE_LINK, small.clone(), theme::rgb(pal.text.link));
    p.text(egui::pos2(area.right(), button.center().y), Align2::RIGHT_CENTER, word, small.clone(), theme::rgb(pal.text.tertiary));
    let line = theme::SET_TEXT_NOTE * theme::SHELL_LINE;
    p.text(egui::pos2(area.left(), button.bottom() + theme::SET_SAMPLE_BAR_GAP), Align2::LEFT_TOP, format!("{}  {}", theme::ph::WARNING, w::SAMPLE_WARNING), small, theme::rgb(pal.status.bad.fg));
    // five bars, each a little higher than the one before, on the bottom of the card
    let n = profiles::COLOURS as f32;
    let tall = theme::SET_SAMPLE_BAR_H.min(area.bottom() - button.bottom() - line - 2.0 * theme::SET_SAMPLE_BAR_GAP);
    let each = (area.width() - (n - 1.0) * theme::SET_SAMPLE_BAR_GAP) / n;
    for (i, colour) in pal.data.series.iter().take(profiles::COLOURS).enumerate() {
        let x = area.left() + i as f32 * (each + theme::SET_SAMPLE_BAR_GAP);
        let h = tall * (0.5 + 0.5 * i as f32 / (n - 1.0));
        p.rect_filled(Rect::from_min_max(egui::pos2(x, area.bottom() - h), egui::pos2(x + each, area.bottom())), theme::SET_SAMPLE_BAR_GAP / 2.0, theme::rgb(*colour));
    }
}
