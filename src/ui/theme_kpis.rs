//! v6 V3: the sizes of the KPIs page, from the prototype (`renderKpiStudio`, `openQuickKpi`; Tailwind units are 3.125 px here, because the
//! prototype's root font is 12.5 px; `h-[42px]`, `w-[300px]` and `text-[26px]` are literal pixels).

use eframe::egui;

/// The prototype's body `line-height: 1.4` (the app's `SHELL_LINE` is 1.5; this page is measured with the prototype's own 1.4).
pub const KPIS_LINE: f32 = 1.4;
/// The toolbar: `h-[42px] shrink-0 border-b px-3 flex items-center gap-2`, its title `text-[12px] font-semibold`, buttons `gap-1.5`.
pub const KPIS_BAR_H: f32 = 42.0;
pub const KPIS_BAR_PAD_X: f32 = 9.375;
pub const KPIS_BAR_GAP: f32 = 6.25;
pub const KPIS_BAR_TEXT: f32 = 12.0;
pub const KPIS_BAR_BTN_GAP: f32 = 4.6875;
/// The canvas: `flex-1 overflow-auto p-5`; the grid `grid-cols-3 gap-3.5 max-w-[1000px] mx-auto`.
pub const KPIS_CANVAS_PAD: f32 = 15.625;
pub const KPIS_GRID_COLS: usize = 3;
pub const KPIS_GRID_GAP: f32 = 10.9375;
pub const KPIS_GRID_MAX_W: f32 = 1000.0;
/// A card: `border rounded-xl p-4 shadow-sm`, selected (Author) `border-[var(--accent)] ring-1 ring-[var(--accent-ring)]`.
pub const KPIS_CARD_PAD: f32 = 12.5;
pub const KPIS_CARD_RADIUS: f32 = 9.375;
pub const KPIS_CARD_RING: f32 = 1.0;
/// Its title `text-[12px] font-semibold leading-tight` (1.25), the band dot `w-2.5 h-2.5 mt-1`, the gap between them `gap-2`.
pub const KPIS_TITLE_TEXT: f32 = 12.0;
pub const KPIS_TITLE_LEADING: f32 = 1.25;
pub const KPIS_DOT: f32 = 7.8125;
pub const KPIS_DOT_TOP: f32 = 3.125;
pub const KPIS_TITLE_GAP: f32 = 6.25;
/// The number `text-[26px] font-bold mono mt-1`, the change line `text-[11px] mt-0.5`.
pub const KPIS_VALUE_TEXT: f32 = 26.0;
pub const KPIS_VALUE_TOP: f32 = 3.125;
pub const KPIS_DELTA_TEXT: f32 = 11.0;
pub const KPIS_DELTA_TOP: f32 = 1.5625;
/// The sparkline: `<svg viewBox="0 0 100 30" class="w-full h-7">` (h-7 = 21.875 px; the drawing keeps its 100 : 30 shape, centred), the
/// line `stroke-width="2"` in viewBox units.
pub const KPIS_SPARK_H: f32 = 21.875;
pub const KPIS_SPARK_VIEW: egui::Vec2 = egui::vec2(100.0, 30.0);
pub const KPIS_SPARK_STROKE: f32 = 2.0;
/// The line's top and bottom in the viewBox (the prototype's own points run from about 3 to 27).
pub const KPIS_SPARK_TOP: f32 = 3.0;
pub const KPIS_SPARK_BOTTOM: f32 = 27.0;
/// The band colours of `bandCol` (the same in the light and the dark theme).
pub const KPIS_GREEN: egui::Color32 = egui::Color32::from_rgb(0x15, 0x80, 0x3D);
pub const KPIS_AMBER: egui::Color32 = egui::Color32::from_rgb(0xB4, 0x53, 0x09);
pub const KPIS_RED: egui::Color32 = egui::Color32::from_rgb(0xB9, 0x1C, 0x1C);
/// `--shadow-sm`: `0 1px 2px` at 5 % black-blue (light) or 25 % black (dark).
pub const KPIS_SHADOW_Y: f32 = 1.0;
pub const KPIS_SHADOW_BLUR: f32 = 2.0;
pub const KPIS_SHADOW_LIGHT: u8 = 13;
pub const KPIS_SHADOW_DARK: u8 = 64;
/// The inspector: `aside w-[300px] border-l p-3.5 space-y-3 text-[12px]`; its head `text-[10.5px] font-semibold uppercase`; the note box
/// `p-2.5 rounded-lg border text-[11px]`; the target line `text-[11px]`.
pub const KPIS_INSP_W: f32 = 300.0;
pub const KPIS_INSP_PAD: f32 = 10.9375;
pub const KPIS_INSP_GAP: f32 = 9.375;
pub const KPIS_INSP_TEXT: f32 = 12.0;
pub const KPIS_INSP_HEAD: f32 = 10.5;
pub const KPIS_INSP_SMALL: f32 = 11.0;
pub const KPIS_INSP_NOTE_PAD: f32 = 7.8125;
/// The "KPI from a column" dialog: `max-w-[540px]`, header `px-4 py-3` with a 13 px title, body `p-4 space-y-3`, its fields `py-1.5`.
pub const KPIS_DLG_W: f32 = 540.0;
pub const KPIS_DLG_PAD: f32 = 12.5;
pub const KPIS_DLG_GAP: f32 = 9.375;
pub const KPIS_DLG_TITLE: f32 = 13.0;
pub const KPIS_DLG_INFO: f32 = 11.5;
pub const KPIS_DLG_FIELD_PAD_Y: f32 = 4.6875;
pub const KPIS_DLG_HEAD_PAD_Y: f32 = 9.375;
pub const KPIS_DLG_FOOT_PAD_Y: f32 = 7.8125;
