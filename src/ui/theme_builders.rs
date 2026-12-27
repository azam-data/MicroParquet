//! The sizes of the older builders (chart window, pivot builder, group and summarise), on the window guide
//! (docs/v6-old-builders-decisions.md).

/// The settings at the left of the chart window and of the pivot builder.
pub const BUILDER_LEFT_W: f32 = 290.0;
/// The columns to group by, before their list scrolls.
pub const GROUP_LIST_H: f32 = 170.0;
/// A folded group of settings: its line and the room of its mark.
pub const FOLD_H: f32 = 28.0;
pub const FOLD_MARK_W: f32 = 14.0;
/// The pivot builder's field list keeps at least this many lines above its options.
pub const PIVOT_FIELDS_MIN_LINES: f32 = 4.0;
/// The height of the pivot builder's options before they have been drawn once.
pub const PIVOT_OPTIONS_H: f32 = 150.0;
/// A field's name in a chip of Values, at the least, with the chip's and the area's margins.
pub const PIVOT_CHIP_NAME_MIN_W: f32 = 100.0;
