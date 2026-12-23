//! DS4.7: Interactive Design Kit gallery (`Help > Design kit`), showcasing every
//! DS4 component in every state (buttons, fields, chips, nav, overlays, dialogs,
//! notices, progress, and skeletons) in light and dark themes.

use crate::ui::kit::{buttons, chips, dialogs, fields, nav, overlays};
use crate::ui::theme;
use eframe::egui;
use micro_parquet::design::{active_palette, spacing, type_scale};

#[derive(Clone, Debug)]
pub struct KitGalleryState {
    pub open: bool,
    pub seg_choice: usize,
    pub check_val: bool,
    pub radio_choice: usize,
    pub switch_val: bool,
    pub text_val: String,
    pub num_val: String,
    pub search_val: String,
    pub date_val: String,
    pub combo_val: usize,
    pub chip_selected: bool,
    pub active_tab: usize,
}

impl Default for KitGalleryState {
    fn default() -> Self {
        Self {
            open: false,
            seg_choice: 0,
            check_val: true,
            radio_choice: 0,
            switch_val: true,
            text_val: "Executive Overview".into(),
            num_val: "124.5".into(),
            search_val: String::new(),
            date_val: "2026-10-31".into(),
            combo_val: 0,
            chip_selected: true,
            active_tab: 0,
        }
    }
}

/// Renders the `Help > Design kit` modal window when `state.open` is true.
pub fn show_gallery(ctx: &egui::Context, state: &mut KitGalleryState, reduce_motion: bool) {
    if !state.open {
        return;
    }
    let mut close = false;
    let out = dialogs::show_dialog(
        ctx,
        egui::Id::unique("ds4_kit_gallery"),
        "Design Kit Gallery",
        dialogs::DialogSize::Large,
        |ui| {
            let pal = active_palette(ui.visuals().dark_mode);
            let section = |ui: &mut egui::Ui, title: &str| {
                ui.add_space(spacing::SM);
                ui.label(
                    theme::semibold(title)
                        .size(type_scale::HEADING)
                        .color(theme::rgb(pal.text.primary)),
                );
                ui.add_space(spacing::XS);
            };

            // DS4.1 Buttons & toggles
            section(ui, "1. Buttons, Segmented Control & Toggles");
            ui.horizontal_wrapped(|ui| {
                let _ = buttons::button(ui, "Primary", buttons::ButtonVariant::Primary, buttons::ButtonOpts::default());
                let _ = buttons::button(ui, "Secondary", buttons::ButtonVariant::Secondary, buttons::ButtonOpts::default());
                let _ = buttons::button(ui, "Ghost", buttons::ButtonVariant::Ghost, buttons::ButtonOpts::default());
                let _ = buttons::button(ui, "Danger", buttons::ButtonVariant::Danger, buttons::ButtonOpts::default());
                let _ = buttons::button(
                    ui,
                    "Disabled",
                    buttons::ButtonVariant::Secondary,
                    buttons::ButtonOpts {
                        disabled_reason: Some("Select a table first"),
                        ..Default::default()
                    },
                );
                let _ = buttons::button(
                    ui,
                    "Saving",
                    buttons::ButtonVariant::Primary,
                    buttons::ButtonOpts { loading: true, ..Default::default() },
                );
                let _ = buttons::icon_button(ui, theme::ph::GEAR, "Settings", false, None);
            });
            ui.add_space(spacing::XS);
            ui.horizontal_wrapped(|ui| {
                buttons::segmented_control(ui, &mut state.seg_choice, &[(0, "Compact"), (1, "Comfortable"), (2, "Present")]);
                let _ = buttons::checkbox(ui, &mut state.check_val, "Show totals", None);
                if buttons::radio(ui, state.radio_choice == 0, "Grid", None).clicked() {
                    state.radio_choice = 0;
                }
                if buttons::radio(ui, state.radio_choice == 1, "Free", None).clicked() {
                    state.radio_choice = 1;
                }
                let _ = buttons::toggle_switch(ui, &mut state.switch_val, "Auto-refresh", None);
            });

            // DS4.2 Fields
            section(ui, "2. Fields & Inputs");
            ui.horizontal_wrapped(|ui| {
                let _ = fields::text_field(
                    ui,
                    "Title",
                    &mut state.text_val,
                    fields::FieldOpts { placeholder: "Page title", width: Some(160.0), ..Default::default() },
                );
                let _ = fields::number_field(ui, "Threshold", &mut state.num_val, "Cr", None);
                let _ = fields::date_field(ui, "As of", &mut state.date_val, None);
                fields::combo_field(ui, "kit_combo", "Scale", &mut state.combo_val, &[(0, "Millions"), (1, "Crores"), (2, "Exact")], 110.0);
            });
            ui.add_space(spacing::XS);
            let _ = fields::search_field(ui, &mut state.search_val, "Search components\u{2026}", 240.0);

            // DS4.3 Chips & badges
            section(ui, "3. Chips, Filter Pills & Status Badges");
            ui.horizontal_wrapped(|ui| {
                if chips::chip(ui, "Selectable chip", state.chip_selected).clicked() {
                    state.chip_selected = !state.chip_selected;
                }
                let _ = chips::filter_pill(ui, "Region", "North, East", true, true);
                let _ = chips::status_badge(ui, "Healthy", chips::BadgeTone::Good);
                let _ = chips::status_badge(ui, "Review", chips::BadgeTone::Warn);
                let _ = chips::status_badge(ui, "Failed", chips::BadgeTone::Bad);
                let _ = chips::delta_pill(ui, "\u{25b2}", "+12.2% vs prior", chips::BadgeTone::Good);
            });

            // DS4.4 Navigation
            section(ui, "4. Navigation & Chrome");
            nav::toolbar_row(ui, |ui| {
                let _ = nav::breadcrumb(ui, &["Project", "Dashboard", "Executive Overview"]);
            });
            ui.add_space(spacing::XS);
            ui.horizontal(|ui| {
                for (i, name) in ["Overview", "Portfolio", "Drilldown"].iter().enumerate() {
                    let (clicked, _) = nav::tab_item(ui, name, state.active_tab == i, i > 0);
                    if clicked {
                        state.active_tab = i;
                    }
                }
                let _ = nav::rail_item(ui, theme::ph::SQUARES_FOUR, "Dashboard", true);
            });

            // DS4.5 Overlays
            section(ui, "5. Overlays & Command Rows");
            overlays::popover_frame(ui.visuals().dark_mode).show(ui, |ui| {
                let _ = overlays::menu_row(ui, "Export PDF pack\u{2026}", Some("Ctrl+P"), true, None);
                let _ = overlays::menu_row(ui, "Add KPI card", Some("Ctrl+K"), false, None);
                let _ = overlays::menu_row(ui, "Delete page", None, false, Some("Cannot delete the last page"));
            });

            // DS4.6 Notices, progress & skeleton
            section(ui, "6. Notices, Progress & Skeleton");
            dialogs::notice_banner(ui, chips::BadgeTone::Info, "Info", "Every component reads one token source in src/design/.");
            ui.add_space(spacing::XS);
            dialogs::progress_bar(ui, 0.68, Some("68% complete"));
            ui.add_space(spacing::XS);
            ui.allocate_ui(egui::vec2(260.0, 72.0), |ui| {
                dialogs::skeleton(ui, reduce_motion);
            });
        },
        |ui| {
            if buttons::button(ui, "Close", buttons::ButtonVariant::Primary, buttons::ButtonOpts::default()).clicked() {
                close = true;
            }
        },
    );
    if close || out.closed_by_esc {
        state.open = false;
    }
}
