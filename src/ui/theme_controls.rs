//! v6 RS: sizes and colours of the shared form controls and the dialog frame, from Pivotry-v6.html's CSS
//! (`.pv-btn`, `input[type=checkbox]`, `input[type=radio]`, `select`, `input[type=text]`, `#semi-dialog`, `.pv-scrim`).

use eframe::egui::{self, Color32};

/// Text in controls and old windows: the dialogs' `text-[12px]` (the page body is 12.5 px, buttons 11.5 px; egui draws a
/// button's text in the body style, so one size serves both).
pub const TEXT_CONTROL: f32 = 12.0;
/// Small text (`text-[11px]` hints).
pub const TEXT_CONTROL_SMALL: f32 = 11.0;
/// `.pv-btn`: `padding: 4px 10px`.
pub const BUTTON_PAD: egui::Vec2 = egui::vec2(10.0, 4.0);
/// `.pv-btn` height: 11.5 px text at line height 1.4, 4 px padding above and below, 1 px border.
pub const CONTROL_H: f32 = 26.0;

/// `input[type=checkbox]` / `input[type=radio]`: `width: 14px; height: 14px`.
pub const CHECK_BOX: f32 = 14.0;
/// `border-radius: 3px`.
pub const CHECK_RADIUS: f32 = 3.0;
/// `border: 1.5px solid var(--border-strong)`.
pub const CHECK_STROKE: f32 = 1.5;
/// The tick: `border-left/bottom: 1.8px solid #fff`.
pub const CHECK_TICK: f32 = 1.8;
/// `label.flex.items-center.gap-1.5`: 0.375 rem at the prototype's 12.5 px root.
pub const CHECK_GAP: f32 = 4.6875;
/// A tick box line: 12 px text at line height 1.4, plus a little room.
pub const CHECK_ROW_H: f32 = 18.0;
/// A control that can't be used is drawn at half strength.
pub const CHECK_DISABLED_ALPHA: f32 = 0.5;
/// `input[type=radio]:checked::after`: a 7 px dot.
pub const RADIO_DOT: f32 = 7.0;

/// A `select`'s chevron (Chrome on Windows): 8 x 4 px, 1.5 px line.
pub const CHEVRON_W: f32 = 8.0;
pub const CHEVRON_H: f32 = 4.0;
pub const CHEVRON_STROKE: f32 = 1.5;

/// A section caption / table heading: `text-[10.5px]` with `tracking-wider` (0.05 em).
pub const CAPTION_PT: f32 = 10.5;
pub const CAPTION_TRACKING: f32 = 0.525;

/// `#semi-dialog`: `rounded-xl` at the 12.5 px root.
pub const DIALOG_RADIUS: f32 = 9.375;
/// The header row: `px-5 py-3` around a 14 px semibold title.
pub const DIALOG_HEADER_H: f32 = 40.0;
/// With a subtitle (`text-[11px]`) under the title.
pub const DIALOG_HEADER_SUB_H: f32 = 54.0;
/// `gap-2` between the header's buttons.
pub const DIALOG_HEADER_GAP: f32 = 6.25;
pub const DIALOG_HEADER_PAD_X: f32 = 15.625;
pub const DIALOG_TITLE_PT: f32 = 14.0;
/// `#small-dialog`: `max-w-[540px]`, its title `text-[13px]`.
pub const SMALL_DIALOG_W: f32 = 540.0;
pub const SMALL_DIALOG_TITLE_PT: f32 = 13.0;
/// The medium window (owner, 25 Dec 2026; the prototype has no size between 540 and 1180).
pub const MEDIUM_DIALOG_W: f32 = 720.0;
/// The steps at the left of a set-up window (`openSettingsModal`: `nav w-[190px] p-2`).
pub const NAV_W: f32 = 190.0;
/// A list window's line: the room above and under it, and its height with a small line under the name.
pub const LIST_ROW_PAD_Y: i8 = 6;
pub const LIST_ROW_TWO_H: f32 = 34.0;
/// A report pack's sheet name box.
pub const PACK_SHEET_W: f32 = 110.0;
/// The chart book's first chart, beside the list.
pub const BOOK_PREVIEW_H: f32 = 300.0;
pub const NAV_PAD: f32 = 6.25;
/// The result line (`p-2.5 rounded-lg border text-[11.5px]`, the prototype's Key Validation).
pub const STRIP_PAD: egui::Vec2 = egui::vec2(7.8125, 6.25);
/// How strong the border of a coloured line is (`border-[var(--accent)]/40`) and its fill (`/10`).
pub const STRIP_LINE: f32 = 0.40;
pub const STRIP_FILL: f32 = 0.10;
/// Its blocks: `space-y-3`; a label sits right over its box; a box is `px-2.5 py-1.5`.
pub const SMALL_BLOCK_GAP: f32 = 9.375;
pub const SMALL_LABEL_GAP: f32 = 2.0;
pub const SMALL_BOX_PAD: egui::Margin = egui::Margin::symmetric(8, 5);
/// Stack files, a file's line: `p-1.5 rounded border`, `space-y-1` between two, the name `mono text-[11px]`.
pub const STACK_ROW_PAD: f32 = 4.6875;
pub const STACK_ROW_RADIUS: f32 = 3.125;
pub const STACK_ROW_GAP: f32 = 3.125;
/// `text-[11.5px]` lead lines.
pub const SMALL_LEAD_PT: f32 = 11.5;
/// The chart gallery (`openChartGallery`): `p-5 space-y-4`; a caption `text-[11px] mb-2`; `grid-cols-6 gap-2`; a card `p-2.5
/// rounded-lg`, its picture `h-8 rounded mb-1.5`, its name `font-medium` 12 px, its note `text-[10px]`.
pub const GAL_PAD: f32 = 15.625;
pub const GAL_GROUP_GAP: f32 = 12.5;
pub const GAL_CAPTION_PT: f32 = 11.0;
pub const GAL_CAPTION_GAP: f32 = 6.25;
pub const GAL_COLS: usize = 6;
pub const GAL_GAP: f32 = 6.25;
pub const GAL_CARD_PAD: f32 = 7.8125;
pub const GAL_CARD_RADIUS: f32 = 6.25;
pub const GAL_THUMB_H: f32 = 25.0;
pub const GAL_THUMB_RADIUS: f32 = 3.125;
pub const GAL_THUMB_GAP: f32 = 4.6875;
/// A card's picture is a chart of this width to height, drawn this much past the grey box (its own margin falls outside).
pub const GAL_THUMB_SHAPE: f32 = 2.4;
pub const GAL_THUMB_BLEED: f32 = 5.0;
pub const GAL_ICON_PT: f32 = 16.0;
pub const GAL_NOTE_PT: f32 = 10.0;
/// A text line of the cards (`line-height: 1.5`).
pub const GAL_LINE: f32 = 1.5;

/// The list of chart recipes: the part with the cards, cards in a row, a card's picture, the picked one's, and the search box.
pub const REC_LIST_W: f32 = 560.0;
pub const REC_COLS: usize = 4;
pub const REC_THUMB_H: f32 = 74.0;
pub const REC_PICTURE_H: f32 = 190.0;
pub const REC_SEARCH_W: f32 = 170.0;
/// What's new (`#drawer-panel` with `p-4 text-[12px]`): a heading's `mb-1.5`, bullets `pl-4 space-y-1`.
pub const NEW_HEAD_GAP: f32 = 4.6875;
pub const NEW_BULLET_X: f32 = 12.5;
pub const NEW_BULLET_GAP: f32 = 3.125;
/// The footer: `py-2.5` between its rule and the buttons.
pub const DIALOG_FOOTER_GAP: f32 = 7.8125;
/// Inside the dialog: `p-4`.
pub const DIALOG_PAD: f32 = 12.5;

/// `--shadow-lg`: `0 18px 48px rgba(15,23,42,.18)` light, `0 20px 54px rgba(0,0,0,.55)` dark.
pub fn dialog_shadow(dark: bool) -> egui::Shadow {
    if dark {
        egui::Shadow { offset: [0, 20], blur: 54, spread: 0, color: Color32::from_black_alpha(140) }
    } else {
        egui::Shadow { offset: [0, 18], blur: 48, spread: 0, color: Color32::from_rgba_unmultiplied(15, 23, 42, 46) }
    }
}

/// `--shadow-md`: `0 6px 20px rgba(15,23,42,.09)` light, `0 8px 24px rgba(0,0,0,.35)` dark (menus, popups).
pub fn popup_shadow(dark: bool) -> egui::Shadow {
    if dark {
        egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(89) }
    } else {
        egui::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_rgba_unmultiplied(15, 23, 42, 23) }
    }
}

/// `--bg-hover`: `#F1F5F9` light, `#1C2938` dark.
pub fn hover_fill(dark: bool) -> Color32 {
    let p = micro_parquet::design::active_palette(dark);
    crate::ui::theme::rgb(if dark { p.surfaces.surface_raised } else { p.surfaces.surface_sunken })
}

/// `.pv-btn-xs`: `padding: 2px 7px; font-size: 11px; border-radius: 5px`.
pub const XS_PAD: egui::Vec2 = egui::vec2(7.0, 2.0);
pub const XS_PT: f32 = 11.0;
pub const XS_RADIUS: f32 = 5.0;
/// 11 px text at line height 1.4, 2 px padding above and below, 1 px border.
pub const XS_H: f32 = 21.0;

/// A small button (`pv-btn pv-btn-xs`).
pub fn xs_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    xs_button_if(ui, text, true)
}

/// `xs_button`, greyed when not `enabled`.
pub fn xs_button_if(ui: &mut egui::Ui, text: &str, enabled: bool) -> egui::Response {
    // (added to `ui` itself, not to a scope inside it, so that a row of them wraps button by button)
    let usual = ui.spacing().clone();
    ui.spacing_mut().button_padding = XS_PAD;
    ui.spacing_mut().interact_size.y = XS_H;
    let r = ui.add_enabled(enabled, egui::Button::new(egui::RichText::new(text).size(XS_PT)).corner_radius(XS_RADIUS).wrap_mode(egui::TextWrapMode::Extend));
    *ui.spacing_mut() = usual;
    r
}

// ---- the Columns and types dialog (`openSchemaDialog`)
/// `grid grid-cols-12 gap-3`: the gap, and the Reading options card's 8 of 12 columns.
pub const SCHEMA_CARD_GAP: f32 = 9.375;
pub const SCHEMA_READING_SHARE: f32 = 8.0 / 12.0;
/// `flex flex-wrap gap-x-4 gap-y-2`.
pub const SCHEMA_OPTION_GAP: f32 = 12.5;
pub const SCHEMA_OPTION_GAP_Y: f32 = 6.25;
/// Title lines: `w-14`.
pub const SCHEMA_NUMBER_W: f32 = 43.75;
/// The nickname box of the import windows.
pub const NICKNAME_W: f32 = 180.0;
/// `gap-1.5` between the small buttons.
pub const SCHEMA_XS_GAP: f32 = 4.6875;
/// The list: `text-[11.5px]`, cells `p-2`, a select `px-1.5 py-0.5`, the rename box `w-[130px] px-2 py-0.5`.
pub const SCHEMA_LIST_PT: f32 = 11.5;
pub const SCHEMA_CELL_PAD: f32 = 6.25;
pub const SCHEMA_SELECT_PAD: egui::Vec2 = egui::vec2(4.6875, 1.5625);
pub const SCHEMA_SELECT_H: f32 = 22.0;
pub const SCHEMA_RENAME_W: f32 = 130.0;
/// A row: `p-2` around a 22 px select, and its 1 px top line.
pub const SCHEMA_ROW_H: f32 = 35.0;
/// The heading row: `p-2` around 10.5 px text at line height 1.4.
pub const SCHEMA_HEAD_H: f32 = 28.0;
/// The samples: `mono text-[11px] pv-text-2`.
pub const SCHEMA_SAMPLE_PT: f32 = 11.0;

/// How strongly a dashboard card's scroll bar shows while the pointer is elsewhere, so a card cut off at its edge
/// shows that it scrolls (the prototype's card is a browser box whose scroll bar Windows always draws).
pub const DASH_SCROLL_DORMANT: f32 = 0.35;
/// The columns list's frame top and bottom: a 1 px border and a 1 px inner margin on each side.
pub const SCHEMA_LIST_EDGE: f32 = 4.0;

/// The picture of a yield curve in its window (window guide): its height, its line and its dots.
pub const CURVE_PICTURE_H: f32 = 200.0;
pub const CURVE_LINE_W: f32 = 1.8;
pub const CURVE_DOT_R: f32 = 2.5;
