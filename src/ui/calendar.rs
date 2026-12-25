//! The calendar in force (Phase 8 W0): the first month of the fiscal year and the first day of the week, saved in `settings.json`.
//! Every step or spec that uses a date part copies the settings it was made with, so a change never alters a step that already
//! exists. It is set in Settings > Calendar.

use crate::ui::prelude::*;
use micro_parquet::dates::CalendarSettings;
use micro_parquet::workspace::SettingsSection;

impl MicroParquetApp {
    /// The calendar in force: the one in `settings.json`.
    pub(crate) fn calendar(&self) -> CalendarSettings {
        self.settings.calendar
    }

    pub(crate) fn open_calendar_settings(&mut self) {
        self.open_settings(Some(SettingsSection::Calendar));
    }
}
