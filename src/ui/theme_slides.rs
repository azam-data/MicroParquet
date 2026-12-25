//! The sizes of the Slides page, from its design sample (`slides.css`, `slides.js`). Tailwind units are 3.125 px, because the
//! prototype's root font is 12.5 px; `h-[42px]`, `w-[280px]` and what `slides.css` says are literal pixels. The slide itself is laid out
//! in points by the engine (`micro_parquet::slides`), 1 px to 1 pt at full size.

use eframe::egui;

/// The toolbar: `h-[42px] px-3 gap-2`; its right group `gap-1.5`.
pub const SLD_BAR_H: f32 = 42.0;
pub const SLD_BAR_PAD: f32 = 9.375;
pub const SLD_BAR_GAP: f32 = 6.25;
pub const SLD_BAR_GAP_RIGHT: f32 = 4.6875;
/// `.sd-strip`: 176 px, `p-1.5`.
pub const SLD_STRIP_W: f32 = 176.0;
pub const SLD_STRIP_PAD: f32 = 4.6875;
/// `.sd-th`: padding 5 6 5 4, gap 6, radius 8; `.n` 14 px wide, 10.5 px; the picture 134 px wide with a 1 px border, radius 4.
pub const SLD_ROW_PAD_Y: f32 = 5.0;
pub const SLD_ROW_PAD_L: f32 = 4.0;
pub const SLD_ROW_PAD_R: f32 = 6.0;
pub const SLD_ROW_GAP: f32 = 6.0;
pub const SLD_ROW_RADIUS: f32 = 8.0;
pub const SLD_ROW_N_W: f32 = 14.0;
pub const SLD_ROW_N: f32 = 10.5;
pub const SLD_THUMB_W: f32 = 134.0;
pub const SLD_THUMB_RADIUS: f32 = 4.0;
/// `.sd-th.off .box { opacity: .4 }`
pub const SLD_THUMB_OFF: f32 = 0.4;
/// `.tag`: right 9, bottom 8, padding 0 5, radius 4, 10 px semibold.
pub const SLD_TAG_AT: egui::Vec2 = egui::vec2(9.0, 8.0);
pub const SLD_TAG_PAD: f32 = 5.0;
pub const SLD_TAG_TEXT: f32 = 10.0;
pub const SLD_TAG_RADIUS: f32 = 4.0;
/// `.act button`: 18 × 18, gap 2, radius 4, 10 px.
pub const SLD_ROW_BTN: f32 = 18.0;
pub const SLD_ROW_BTN_GAP: f32 = 2.0;
/// The bar where a dragged slide would go: 3 px, radius 2, 2 px outside the row.
pub const SLD_DROP_H: f32 = 3.0;
pub const SLD_DROP_OUT: f32 = 2.0;
/// The stage: 48 px of the width and 40 px of the height stay free, and the slide is never smaller than a fifth.
pub const SLD_STAGE_FREE: egui::Vec2 = egui::vec2(48.0, 40.0);
pub const SLD_STAGE_MIN: f32 = 0.2;
/// `.sd-notes`: 84 px, `px-3 py-2`; its box `px-2 py-1 text-[12px]`.
pub const SLD_NOTES_H: f32 = 84.0;
pub const SLD_NOTES_PAD: egui::Vec2 = egui::vec2(9.375, 6.25);
pub const SLD_TEXT: f32 = 12.0;
pub const SLD_AREA_PAD: egui::Vec2 = egui::vec2(6.25, 3.125);
/// The side panel: `w-[280px]`, its head `p-3.5 pb-2.5`, its body `p-3.5 space-y-4`.
pub const SLD_SIDE_W: f32 = 280.0;
pub const SLD_SIDE_PAD: f32 = 10.9375;
pub const SLD_SIDE_HEAD_B: f32 = 7.8125;
pub const SLD_SIDE_GAP: f32 = 12.5;
/// `.sd-cap` 10.5 px under .05em tracking and 6 px over its content; `.sd-lab` 11 px and 4 px.
pub const SLD_CAP: f32 = 10.5;
pub const SLD_CAP_GAP: f32 = 6.0;
pub const SLD_LAB: f32 = 11.0;
pub const SLD_LAB_GAP: f32 = 4.0;
/// `space-y-1.5`, and `space-y-2` between the ticks of "On every slide".
pub const SLD_LIST_GAP: f32 = 4.6875;
pub const SLD_TICK_GAP: f32 = 6.25;
/// The text boxes of the panel: `px-2.5 py-1`; the words of a text box `p-2`, nine lines.
pub const SLD_FIELD_PAD: egui::Vec2 = egui::vec2(7.8125, 3.125);
pub const SLD_WORDS_PAD: f32 = 6.25;
pub const SLD_WORDS_ROWS: usize = 9;
/// `.sd-lib`: padding 5 7, gap 8, radius 7, a 16 px icon, 10.5 px where it is from.
pub const SLD_LIB_PAD: egui::Vec2 = egui::vec2(7.0, 5.0);
pub const SLD_LIB_GAP: f32 = 8.0;
pub const SLD_LIB_RADIUS: f32 = 7.0;
pub const SLD_LIB_ICON: f32 = 16.0;
pub const SLD_LIB_FROM: f32 = 10.5;
/// `.sd-lay`: three columns, gap 6; a button's padding 5 4 4, radius 7, 10.5 px at 1.2, the picture 4 px over its name.
pub const SLD_LAY_GAP: f32 = 6.0;
pub const SLD_LAY_PAD: egui::Vec2 = egui::vec2(4.0, 5.0);
pub const SLD_LAY_TEXT: f32 = 10.5;
pub const SLD_LAY_LINE: f32 = 1.2;
pub const SLD_LAY_ICON_GAP: f32 = 4.0;
/// `SD.layIcon`, in the slide's own 960 × 540: the frame, the title and the places.
pub const SLD_ICON_FRAME: (f32, f32, f32) = (6.0, 30.0, 12.0);
pub const SLD_ICON_TITLE: [f32; 5] = [50.0, 40.0, 430.0, 36.0, 12.0];
pub const SLD_ICON_PLAIN: [[f32; 5]; 2] = [[110.0, 210.0, 560.0, 64.0, 14.0], [110.0, 310.0, 380.0, 36.0, 12.0]];
pub const SLD_ICON_CLOSING_UP: f32 = 70.0;
pub const SLD_ICON_SPACE: [f32; 5] = [6.0, 16.0, 12.0, 14.0, 16.0];
pub const SLD_ICON_INK: (f32, f32) = (0.75, 0.3);
pub const SLD_ICON_SUB: f32 = 0.35;
/// The "New slide" menu: 286 px, 10 px around.
pub const SLD_MENU_NEW_W: f32 = 286.0;
pub const SLD_MENU_NEW_PAD: f32 = 10.0;
pub const SLD_MENU_DECKS_W: f32 = 250.0;
pub const SLD_MENU_SLIDE_W: f32 = 190.0;
/// The note boxes: `p-2.5 rounded-lg text-[11.5px]`.
pub const SLD_BOX_PAD: f32 = 7.8125;
pub const SLD_BOX_RADIUS: f32 = 6.25;
pub const SLD_BOX_TEXT: f32 = 11.5;
pub const SLD_SMALL: f32 = 11.0;
pub const SLD_ITEM_NAME: f32 = 12.5;
/// `flex items-start gap-2` of a radio and its words.
pub const SLD_RADIO_GAP: f32 = 6.25;
/// The live numbers: `mono text-[10px] px-1.5 py-0.5 rounded`, `gap-1`.
pub const SLD_CHIP_TEXT: f32 = 10.0;
pub const SLD_CHIP_PAD: egui::Vec2 = egui::vec2(4.6875, 1.5625);
pub const SLD_CHIP_GAP: f32 = 3.125;
pub const SLD_CHIP_RADIUS: f32 = 3.125;
/// `.sd-sw button`: 26 px, radius 6, gap 6, a 2 px border in the surface colour, a 1 px ring (2 px in the accent when on).
pub const SLD_SWATCH: f32 = 26.0;
pub const SLD_SWATCH_GAP: f32 = 6.0;
pub const SLD_SWATCH_RADIUS: f32 = 6.0;
pub const SLD_SWATCH_NAME_GAP: f32 = 7.8125;
/// The start screen: 18 px bold, 12.5 px under it, `gap-5`; `.sd-start button` 230 px, padding 16, radius 12, `gap-3`.
pub const SLD_START_TITLE: f32 = 18.0;
pub const SLD_START_SUB: f32 = 12.5;
pub const SLD_START_GAP: f32 = 15.625;
pub const SLD_START_CARD_W: f32 = 230.0;
pub const SLD_START_CARD_PAD: f32 = 16.0;
pub const SLD_START_CARD_RADIUS: f32 = 12.0;
pub const SLD_START_CARD_GAP: f32 = 9.375;
pub const SLD_START_CARD_TITLE: f32 = 13.0;
pub const SLD_START_LINE_GAP: f32 = 3.125;
/// The marks on the slide while it is edited (`.sd.edit`), in points of the slide.
pub const SLD_EDGE_OUT: f32 = 5.0;
pub const SLD_EDGE_HOVER: f32 = 1.0;
pub const SLD_EDGE_SEL: f32 = 2.0;
pub const SLD_EDGE_OVER: f32 = 3.0;
pub const SLD_OVER_TINT: f32 = 0.08;
pub const SLD_SLOT_RADIUS: f32 = 6.0;
pub const SLD_EMPTY_LINE: f32 = 1.5;
pub const SLD_EMPTY_DASH: f32 = 4.5;
pub const SLD_EMPTY_TEXT: f32 = 13.0;
pub const SLD_EMPTY_SMALL: f32 = 11.0;
pub const SLD_EMPTY_GAP: f32 = 2.0;
/// `.tools`: 4 px above the item, its button 22 × 20, 11 px, radius 5.
pub const SLD_TOOLS_UP: f32 = 4.0;
pub const SLD_TOOLS_BTN: egui::Vec2 = egui::vec2(22.0, 20.0);
pub const SLD_TOOLS_TEXT: f32 = 11.0;
pub const SLD_TOOLS_RADIUS: f32 = 5.0;
/// The Build and Save windows: 720 px, 440 and 380 px high inside, a 250 px left column, `gap-5`; the small one 540 px.
pub const SLD_WIN_BODY_BUILD: f32 = 440.0;
pub const SLD_WIN_BODY_SAVE: f32 = 380.0;
pub const SLD_WIN_LEFT: f32 = 250.0;
pub const SLD_WIN_GAP: f32 = 15.625;
/// `.sd-prev`: padding 10, gap 8, radius 8, two columns of 184 px pictures, 10.5 px names 2 px under them.
pub const SLD_PREV_PAD: f32 = 10.0;
pub const SLD_PREV_GAP: f32 = 8.0;
pub const SLD_PREV_RADIUS: f32 = 8.0;
pub const SLD_PREV_W: f32 = 184.0;
pub const SLD_PREV_NAME: f32 = 10.5;
pub const SLD_PREV_NAME_GAP: f32 = 2.0;
/// Present: the controls `bottom-3 right-3 gap-1.5`, gone after two seconds without a move, over .2 s.
pub const SLD_CTL_AT: f32 = 9.375;
pub const SLD_CTL_GAP: f32 = 4.6875;
pub const SLD_CTL_SECS: f64 = 2.0;
pub const SLD_CTL_FADE: f32 = 0.2;

/// Black, behind a slide that is shown full screen.
pub const SLD_PRESENT_BACK: egui::Color32 = egui::Color32::BLACK;

/// The inks of the slide's own marks: the paper is white in the dark theme too.
pub fn slide_ink(hex: u32) -> egui::Color32 {
    micro_parquet::slides::scene::rgb(hex)
}

/// `.tag`: #0F172A under #F8FAFC.
pub fn slide_tag() -> (egui::Color32, egui::Color32) {
    (slide_ink(0x0F172A), slide_ink(0xF8FAFC))
}
