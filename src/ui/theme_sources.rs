//! The sizes of the Sources and next month page. The v6 prototype has no such page, so it is built from the app's other
//! dialogs: the Python packages dialog's look, wider for long file paths.

/// The dialog's width: room for a full Windows path on one line at 125% on the office laptop.
pub const SRC_DIALOG_W: f32 = 900.0;
/// The tallest the list of files gets before it scrolls.
pub const SRC_LIST_MAX_H: f32 = 360.0;
/// The two boxes of "Change in every path".
pub const SRC_FIND_W: f32 = 160.0;
/// Room kept at the right of the next-month box for its Browse button.
pub const SRC_BROWSE_ROOM: f32 = 96.0;
/// The words before each path ("Now", "Next month").
pub const SRC_LABEL_W: f32 = 84.0;
/// The columns of the confirmation's table: the table's name, then rows and totals before and now.
pub const SRC_TABLE_NAME_W: f32 = 260.0;
pub const SRC_TABLE_NUM_W: f32 = 120.0;
