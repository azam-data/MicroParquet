//! The design gallery's sizes, from the approved sample (`design-gallery-sample/gallery.css`, class names in the comments). Its lengths
//! are literal pixels, except on the Visuals page, whose bars are the page's own (`VIS_*`).

use eframe::egui;

/// `#dg-box`: `min(1360px,95vw)` by `min(880px,92vh)`.
pub const DG_MAX: egui::Vec2 = egui::vec2(1360.0, 880.0);
pub const DG_VW: f32 = 0.95;
pub const DG_VH: f32 = 0.92;
/// `.dg-head`: padding 10 16 around tabs of 12 px in 5 11, corners 7, 2 px apart, 14 px after the title; a tab's count 3 px after its word.
pub const DG_HEAD_H: f32 = 48.0;
pub const DG_HEAD_GAP: f32 = 14.0;
pub const DG_TAB_TEXT: f32 = 12.0;
pub const DG_TAB_PAD: egui::Vec2 = egui::vec2(11.0, 5.0);
pub const DG_TAB_RADIUS: f32 = 7.0;
pub const DG_TAB_GAP: f32 = 2.0;
pub const DG_COUNT_GAP: f32 = 3.0;
pub const DG_COUNT_ALPHA: f32 = 0.75;
/// `.dg-left`: 39% wide, at least 440 px.
pub const DG_LEFT: f32 = 0.39;
pub const DG_LEFT_MIN: f32 = 440.0;
/// `.dg-bar`: padding 10 14 8, 8 px apart; the search 148 px, 12 px text in 4 9; its labels 11.5 px, 6 px before their control.
pub const DG_SIDE: f32 = 14.0;
pub const DG_BAR_TOP: f32 = 10.0;
pub const DG_BAR_BOTTOM: f32 = 8.0;
pub const DG_BAR_GAP: f32 = 8.0;
pub const DG_SEARCH_W: f32 = 148.0;
pub const DG_FIELD_TEXT: f32 = 12.0;
pub const DG_SEARCH_PAD: egui::Vec2 = egui::vec2(9.0, 4.0);
pub const DG_LABEL: f32 = 11.5;
pub const DG_LABEL_GAP: f32 = 6.0;
pub const DG_TABLE_W: f32 = 150.0;
/// `.dg-chips`: 11.5 px in 2 9, round, 4 px apart, 9 px over the list.
pub const DG_CHIP_PAD: egui::Vec2 = egui::vec2(9.0, 2.0);
pub const DG_CHIP_GAP: f32 = 4.0;
pub const DG_CHIPS_BOTTOM: f32 = 9.0;
/// `.dg-list`: 10 px apart, 2 px over and 14 px under it; `h4` 11.5 px.
pub const DG_GAP: f32 = 10.0;
pub const DG_LIST_TOP: f32 = 2.0;
/// `.dg-c`: corners 9; the picture (236 by 132) in 9 9 7; the caption in 7 10 9: 12.5 px, 11.5 px and 11 px.
pub const DG_CARD_RADIUS: f32 = 9.0;
pub const DG_PIC: egui::Vec2 = egui::vec2(236.0, 132.0);
pub const DG_PIC_PAGE: egui::Vec2 = egui::vec2(400.0, 250.0);
pub const DG_PIC_ICON: egui::Vec2 = egui::vec2(100.0, 56.0);
pub const DG_PIC_PAD: egui::epaint::MarginF32 = egui::epaint::MarginF32 { left: 9.0, right: 9.0, top: 9.0, bottom: 7.0 };
pub const DG_CAP_PAD: egui::epaint::MarginF32 = egui::epaint::MarginF32 { left: 10.0, right: 10.0, top: 7.0, bottom: 9.0 };
pub const DG_CAP_NAME: f32 = 12.5;
pub const DG_CAP_LINE: f32 = 11.5;
pub const DG_CAP_NEEDS: f32 = 11.0;
pub const DG_CAP_NEEDS_GAP: f32 = 2.0;
/// `.dg-right`: padding 14 16, 11 px apart.
pub const DG_RIGHT_PAD: egui::Vec2 = egui::vec2(16.0, 14.0);
pub const DG_RIGHT_GAP: f32 = 11.0;
/// `.dg-paper`: corners 11, padding 16 18 14; `h3` 19 px bold with 34 px left free; `p` 12 px in 3 0 10; the drawing at least 320 px.
pub const DG_PAPER_RADIUS: f32 = 11.0;
pub const DG_PAPER_PAD: egui::epaint::MarginF32 = egui::epaint::MarginF32 { left: 18.0, right: 18.0, top: 16.0, bottom: 14.0 };
pub const DG_SAY: f32 = 19.0;
pub const DG_SAY_LINE: f32 = 1.2;
pub const DG_SAY_FREE: f32 = 34.0;
pub const DG_SUB: f32 = 12.0;
pub const DG_SUB_TOP: f32 = 3.0;
pub const DG_SUB_BOTTOM: f32 = 10.0;
pub const DG_DRAWING_MIN: f32 = 320.0;
/// The picture of a plain chart on the right: `max-width: 520px`.
pub const DG_ICON_MAX: f32 = 520.0;
/// `.dg-big`: the full size button, 26 px, corners 7, 10 px from the corner.
pub const DG_BIG: f32 = 26.0;
pub const DG_BIG_RADIUS: f32 = 7.0;
pub const DG_BIG_IN: f32 = 10.0;
pub const DG_BIG_TEXT: f32 = 14.0;
/// `.dg-form`: a picker is 128 to 210 px wide, 12 px apart and 9 px under another; its label 11 px, 3 px over a box of 12 px in 5 8.
pub const DG_FORM_MIN: f32 = 128.0;
pub const DG_FORM_MAX: f32 = 210.0;
pub const DG_FORM_GAP: egui::Vec2 = egui::vec2(12.0, 9.0);
pub const DG_FORM_LABEL: f32 = 11.0;
pub const DG_FORM_LABEL_GAP: f32 = 3.0;
pub const DG_SELECT_PAD: egui::Vec2 = egui::vec2(8.0, 5.0);
/// A text column with at most this many names can choose the rows.
pub const DG_FEW: usize = 60;
pub const DG_NOTE: f32 = 11.5;
/// `.dg-warn`: 12 px in 8 11, corners 8.
pub const DG_WARN_PAD: egui::Vec2 = egui::vec2(11.0, 8.0);
pub const DG_WARN_RADIUS: f32 = 8.0;
/// `.dg-foot`: padding 10 16, 8 px apart.
pub const DG_FOOT_PAD: egui::Vec2 = egui::vec2(16.0, 10.0);
pub const DG_FOOT_GAP: f32 = 8.0;
/// `.dg-uses`: four boxes, 8 px apart, padding 7 9, corners 8, 12 px over 11.5 px.
pub const DG_USE_GAP: f32 = 8.0;
pub const DG_USE_PAD: egui::Vec2 = egui::vec2(9.0, 7.0);
pub const DG_USE_NAME: f32 = 12.0;
/// `#dg-full`: padding 34 46 30; 32 px over 15 px (6 px over it, 16 px under); its Close 12 px in 5 11, 20 16 from the corner.
pub const DG_FULL_PAD: egui::epaint::MarginF32 = egui::epaint::MarginF32 { left: 46.0, right: 46.0, top: 34.0, bottom: 30.0 };
pub const DG_FULL_SAY: f32 = 32.0;
pub const DG_FULL_LINE: f32 = 1.1;
pub const DG_FULL_SUB: f32 = 15.0;
pub const DG_FULL_SUB_TOP: f32 = 6.0;
pub const DG_FULL_SUB_BOTTOM: f32 = 16.0;
pub const DG_FULL_CLOSE_AT: egui::Vec2 = egui::vec2(20.0, 16.0);
pub const DG_FULL_CLOSE_PAD: egui::Vec2 = egui::vec2(11.0, 5.0);
/// Space between lines of text, as the page's `line-height`.
pub const DG_LINE: f32 = 1.5;
pub const DG_LINE_TIGHT: f32 = 1.35;
/// The side panel of a design on the Visuals page: `w-[280px] p-3.5`, its name 12.5 px over a line (`pb-2 mb-3`).
pub const DG_SIDE_W: f32 = 280.0;
pub const DG_SIDE_PAD: f32 = 10.9375;
pub const DG_SIDE_NAME: f32 = 12.5;
pub const DG_SIDE_NAME_GAP: egui::Vec2 = egui::vec2(6.25, 9.375);
