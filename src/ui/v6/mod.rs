//! v6 screens: one file per page, plus the shell's top bar. Screen code here only lays out and calls the app and the engine.

pub mod column_inspector;
pub mod column_menu;
pub mod dashboard;
pub mod dashboard_canvas;
pub mod dashboard_inspector;
pub mod dashboard_menus;
pub mod dashboard_slicer;
pub mod data_grid;
pub mod data_page;
pub mod data_steps;
pub mod field_list;
pub mod home;
pub mod kpis;
pub mod kpis_inspector;
pub mod kpis_quick;
pub mod manage_columns;
pub mod measures;
pub mod measures_home;
pub mod model;
pub mod model_link;
pub mod pdf_import;
pub mod pivots;
pub mod pivots_inspector;
pub mod pivots_new;
pub mod pivots_popovers;
pub mod pivots_promote;
pub mod nicknames;
pub mod notebook;
pub mod notebook_send;
pub mod order_menu;
pub mod page_tabs;
pub mod report;
pub mod report_format;
pub mod report_inspector;
pub mod report_pdf;
pub mod data_tools;
pub mod data_view;
pub mod editor_window;
pub mod add_column;
pub mod rich_copy;
pub mod blueprint;
pub mod ribbon;
pub mod project_name;
pub mod quick_analytics;
pub mod rail;
pub mod derived;
pub mod recovery;
pub mod refresh;
pub mod saved_code;
pub mod settings;
pub mod settings_profile;
pub mod slides;
pub mod slides_numbers;
pub mod slides_panel;
pub mod slides_present;
pub mod slides_windows;
pub mod python_editor;
pub mod chart_gallery;
pub mod chart_recipes;
pub mod design_view;
pub mod design_work;
pub mod gallery;
pub mod gallery_designs;
pub mod gallery_pages;
pub mod gallery_parts;
pub mod import_windows;
pub mod file_open;
pub mod side_width;
pub mod small_window;
pub mod whats_new;
pub mod python_ask;
pub mod python_help;
pub mod python_packages;
pub mod sources;
pub mod split_tables;
pub mod sql_editor;
pub mod step_editor;
pub mod step_editor_dash;
pub mod step_editor_helper;
pub mod step_editor_pages;
pub mod step_editor_records;
pub mod top_bar;
#[cfg(feature = "banking")]
pub mod bb_fetch;
pub mod project_data_save;
pub mod web_import;
pub mod viewer_file_page;
pub mod viewer_file_save;
pub mod viewer_share;
pub mod visuals;
pub mod visuals_fields;
pub mod visuals_filters;
pub mod visuals_inspector;
pub mod visuals_format;
pub mod visuals_looks;
pub mod visuals_more;
pub mod visuals_python;

/// v6 S1: the prototype's colour roles (Pivotry-v6.html, :root and html.dark), read from the one palette.
#[derive(Clone, Copy, Debug)]
pub struct ShellColours {
    /// Dark palette in use (for the few colours the palette has no role for, like the red of a danger button).
    pub dark: bool,
    pub surface: egui::Color32,
    /// --bg-elevated: the search box, the switches, the units button.
    pub elevated: egui::Color32,
    /// --bg-hover.
    pub hover: egui::Color32,
    pub border: egui::Color32,
    pub border_strong: egui::Color32,
    pub text: egui::Color32,
    pub text2: egui::Color32,
    pub muted: egui::Color32,
    pub accent: egui::Color32,
    pub accent_soft: egui::Color32,
    pub warn: egui::Color32,
    pub warn_soft: egui::Color32,
    /// --shadow-sm (the active switch button).
    pub shadow: egui::Color32,
}

pub fn shell_colours(dark: bool) -> ShellColours {
    use crate::ui::theme::rgb;
    let p = micro_parquet::design::active_palette(dark);
    ShellColours {
        dark,
        surface: rgb(p.surfaces.surface),
        elevated: rgb(p.surfaces.surface_sunken),
        hover: rgb(if dark { p.surfaces.surface_raised } else { p.surfaces.surface_sunken }),
        border: rgb(p.lines.border_subtle),
        border_strong: rgb(p.lines.border_strong),
        text: rgb(p.text.primary),
        text2: rgb(p.text.secondary),
        muted: rgb(p.text.tertiary),
        accent: rgb(p.brand.brand),
        accent_soft: rgb(p.brand.soft),
        warn: rgb(p.status.warn.fg),
        warn_soft: rgb(p.status.warn.soft),
        shadow: if dark { egui::Color32::from_black_alpha(64) } else { egui::Color32::from_rgba_unmultiplied(15, 23, 42, 13) },
    }
}

/// The wording of the v6 shell, in one place.
pub mod words {
    pub const SAVED: &str = "Saved";
    pub const UNSAVED: &str = "Unsaved";
    pub const NOT_SAVED: &str = "Not saved";
    pub const SAVED_TIP: &str = "Every change is saved in the project file";
    pub const UNSAVED_TIP: &str = "The project has changes that are not saved yet (Ctrl+S)";
    pub const NOT_SAVED_TIP: &str = "This work is not in a project yet. Save keeps it as one (Ctrl+S)";
    pub const PROJECTS_TIP: &str = "New, open, recent and save projects";
    pub const SAVE: &str = "Save";
    pub const SAVE_TIP: &str = "Save the project (Ctrl+S)";
    pub const UNDO_TIP: &str = "Undo the last change on this page (Ctrl+Z)";
    pub const REDO_TIP: &str = "Redo (Ctrl+Y)";
    pub const NOTHING_TO_UNDO: &str = "Nothing to undo on this page";
    pub const NOTHING_TO_REDO: &str = "Nothing to redo on this page";
    pub const CURRENCY: &str = "Currency";
    pub const UNITS_TIP: &str = "The unit of every money value on screen";
    pub const UNITS_PREFIX: &str = "Units:";
    pub const HOME_TIP: &str = "Home";
    /// v6 M2: the group words of a field of another table and of a measure in Ctrl+K.
    pub const PALETTE_FIELD: &str = "Field";
    pub const PALETTE_MEASURE: &str = "Measure";
    pub const PALETTE_HINT: &str = "Type a command, workspace, Add Column dialog, editor, or measure\u{2026}";
    pub const SEARCH: &str = "Search\u{2026}";
    pub const SEARCH_KEY: &str = "Ctrl+K";
    pub const SEARCH_TIP: &str = "Search commands, fields, measures (Ctrl+K)";
    pub const AUTHOR_TIP: &str = "Author mode. Click for Viewer mode (read-only)";
    pub const VIEWER_TIP: &str = "Viewer mode (read-only). Click for Author mode";
    pub const AUTHOR: &str = "Author";
    pub const VIEWER: &str = "Viewer";
    pub const LIGHT_TIP: &str = "Light theme. Click for dark";
    pub const DARK_TIP: &str = "Dark theme. Click for light";
    pub const SETTINGS_TIP: &str = "Settings, zoom, Assistant, Python packages, About";
    pub const NAME_TIP: &str = "The project's name. Click to rename it (the project file is renamed too)";
    /// The name box of a project that has no name yet (Auto-Explore on a plain file starts one).
    pub const UNTITLED_PROJECT: &str = "Untitled project";
    pub const NAME_NO_PROJECT_TIP: &str = "Not a project yet. Save keeps this work as a project, with a name of your own";
    pub const NAME_EMPTY: &str = "Type a name for the project.";
    pub const NAME_BAD_CHARS: &str = "A project name can't hold any of \\ / : * ? \" < > |";
    pub const NAME_SAVING: &str = "The project is being saved. Rename it when the save is done.";
    pub const RAIL_TOGGLE: &str = "Navigation";
    pub const RAIL_TOGGLE_TIP: &str = "Expand / Collapse Rail";
    pub const ASK_AI: &str = "Ask AI";
    pub const ASK_AI_TIP: &str = "Ask AI Co-Analyst (F1): answers from the guide book, offline";
    pub const MESSAGES: &str = "Messages";
    pub const MESSAGES_TIP: &str = "The last 50 messages";
    pub const APP_ZOOM: &str = "App";
    pub const APP_ZOOM_TIP: &str = "Whole-app zoom (Ctrl + / Ctrl \u{2212})";
    pub const DELTA: &str = "\u{394} vs source:";
    pub const DELTA_FILTERED: &str = "\u{394} vs source (after filters):";

    /// The short name of a unit, for the status bar ("Crore").
    pub fn unit_short(f: micro_parquet::models::NumberDisplayFormat) -> &'static str {
        use micro_parquet::models::NumberDisplayFormat as F;
        match f {
            F::Raw => "Raw",
            F::StandardCommas => "Plain",
            F::BdtThousand => "Thousand",
            F::BdtMillion => "Million",
            F::BdtBillion => "Billion",
            F::BdtLakh => "Lakh",
            F::BdtCrore => "Crore",
        }
    }

    /// The Model page (v6 M1): wording as in the prototype's renderModelWorkspace and openRelationshipDialog.
    pub mod model {
        pub const TITLE: &str = "Star-Schema Data Model";
        pub const HINT: &str = "Drag cards freely \u{b7} Click any connector line to edit relationship";
        pub const NEW_CONNECTION: &str = "+ New Connection";
        pub const AUTO_LAYOUT: &str = "Auto-Layout";
        pub const AUTO_LAYOUT_DONE: &str = "Star schema arranged cleanly";
        pub const NO_TABLES: &str = "No tables yet. Open a file from Home and its table shows here.";
        pub const FACT: &str = "Fact";
        pub const LOOKUP: &str = "Lookup";
        pub const DATE: &str = "Date";
        pub const TABLE: &str = "Table";
        pub const ACTIVE_LINKS: &str = "Active Links";
        pub const ADD: &str = "+ Add";
        pub const NO_LINKS: &str = "No links yet. + Add joins a lookup to a data table.";
        pub const CARDINALITY: &str = "1:*";
        pub const PILL: &str = "1\u{2192}*";
        pub const SINGLE: &str = "Single";
        pub const KEY_CHECK: &str = "Key Uniqueness Check";
        pub const UNMATCHED_IN: &str = "Unmatched keys in";
        pub const UNMATCHED_TIP: &str = "Data keys with no row in the lookup, and the sum of the value column they carry. Open key check\u{2026} lists them and picks the value column.";
        pub const NO_VALUE_COLUMN_TIP: &str = "Pick the value column in Open key check\u{2026} to see the sum these keys carry.";
        pub const OPEN_KEY_CHECK: &str = "Open key check\u{2026}";
        pub const UNIQUE: &str = "Unique";
        pub const DUPLICATES: &str = "Duplicates";
        pub const CHECKING: &str = "Checking\u{2026}";
        pub const CANT_CHECK: &str = "Can't check";
        pub const CALENDAR: &str = "Calendar & As-Of Date";
        pub const AS_OF: &str = "Reporting As-Of Date (D/M/Y)";
        pub const AS_OF_LATEST_TIP: &str = "The latest date in the data. Type a date (day/month/year) and press Enter to fix it; clear the box and press Enter to follow the latest data again.";
        pub const AS_OF_NEEDS_CALENDAR: &str = "Needs the calendar";
        pub const NEEDS_CALENDAR_TIP: &str = "Turn the model calendar on first: Calendar set-up\u{2026}";
        pub const CALENDAR_SETUP: &str = "Calendar set-up\u{2026}";
        pub const FY_START: &str = "Fiscal Year Start";
        pub const FY_MONTHS: [u32; 4] = [1, 4, 7, 10];
        pub const SETUP_STEPS: &str = "Set-up steps";
        pub const STEP_BY_STEP: &str = "Step-by-step set-up\u{2026}";
        pub const TODO: &str = "To do";
        pub const OPTIONAL: &str = "Optional";
        pub const DLG_EDIT: &str = "Edit Relationship";
        pub const DLG_NEW: &str = "New Relationship Connection";
        pub const FROM_TABLE: &str = "From Table (Lookup / 1)";
        pub const FROM_COLUMN: &str = "From Column";
        pub const TO_TABLE: &str = "To Table (Fact / *)";
        pub const TO_COLUMN: &str = "To Column";
        pub const CARDINALITY_LABEL: &str = "Cardinality";
        pub const ONE_TO_MANY: &str = "One-to-Many (1:*)";
        pub const CARDINALITY_TIP: &str = "A link always joins one lookup row to many data rows.";
        pub const CROSS_FILTER: &str = "Cross-Filter Direction";
        pub const CROSS_FILTER_TIP: &str = "Filters on the lookup's fields narrow the data table. Filtering the other way is not offered.";
        pub const KEY_VALIDATION: &str = "Key Validation";
        pub const DUPLICATE_WARNING: &str = "Duplicate Warning";
        pub const CHECKED_ON_SAVE: &str = "Checked when you save";
        pub const MORE_KEYS: &str = "Also matched on";
        pub const DELETE: &str = "Delete Connection";
        pub const CANCEL: &str = "Cancel";
        pub const SAVE: &str = "Save Connection";
        pub const SAME_TABLE: &str = "From and To tables must be different";
        pub const PICK_TABLES: &str = "Open at least two tables in Data to link them.";
    }

    /// The Share menu of Viewer mode (v6 S3): wording as in the prototype's openViewerShare.
    pub mod viewer {
        pub const BUTTON: &str = "Share \u{25be}";
        pub const MENU_TITLE: &str = "Share what you see";
        pub const PDF: &str = "Export to PDF (current filters)";
        pub const PPTX: &str = "Export to PowerPoint";
        pub const HTML: &str = "Export to HTML (opens in any browser)";
        pub const XLSX: &str = "Export the numbers to Excel";
        pub const COPY: &str = "Save a viewer copy of the project";
        pub const COPY_SUFFIX: &str = "(viewer copy)";
        pub const SHOW_FOLDER: &str = "Show the saved file in its folder";
        pub const NEED_PROJECT: &str = "There is no saved project to copy. Ask the author to save the project first.";
        pub const NEED_SAVED: &str = "The project has changes that are not saved. Save it first (in Author mode).";
        pub const COPY_DONE: &str = "Viewer copy saved. It holds no data, so send the data files too:";
        /// The window that comes before the copy is made (the owner's ask, 27 Dec: say what the copy is and is not).
        pub const WINDOW: &str = "Save a viewer copy";
        pub const WINDOW_LEAD: &str = "A viewer copy is a second project file that opens in Viewer mode: only Dashboard, KPIs, Report and Slides, read-only.";
        pub const WINDOW_NO_DATA: &str = "The copy holds no data. The other person also needs the project's data files, and can switch to Author mode.";
        pub const WINDOW_ONLY_FIGURES: &str = "To send only the figures, export the dashboard or report to PDF, PowerPoint or HTML instead.";
        pub const WINDOW_NAME: &str = "Saved beside the project as";
        pub const WINDOW_SAVES_FIRST: &str = "The project has changes that are not saved. They are saved first.";
        pub const WINDOW_NEW_FIRST: &str = "This work is not a project yet. You choose the project's name first, then the copy is saved beside it.";
        pub const WINDOW_SAVE: &str = "Save viewer copy";
        pub const WINDOW_SAVE_BOTH: &str = "Save project and viewer copy";
        pub const COPY_FAILED: &str = "The copy could not be saved:";
        pub const FOLDER_DONE: &str = "Folder opened. The project file holds no data, so send the data files too:";
        pub const FOLDER_FAILED: &str = "The folder could not be opened:";
    }

    /// The protected viewer file: the window that saves one, the password window and the page that shows one.
    pub mod viewer_file {
        pub const SAVE_WINDOW: &str = "Save a protected viewer file";
        pub const LEAD: &str = "One locked file with the dashboard pages you tick and only the totals they need. The reader needs no data files, can go down and up your levels, and can't switch to Author mode.";
        pub const PAGES: &str = "Pages";
        pub const FILTERS: &str = "Filters the reader can use";
        pub const FILTERS_NOTE: &str = "A filter you leave out stays as it is set now, and only those figures are in the file. The reader isn't told, so say it in a title or a note on the page.";
        pub const AMOUNTS_NOTE: &str = "A range of amounts can't be the reader's: every single amount would be in the file. It stays as it is set now.";
        pub const NO_FILTERS: &str = "The ticked pages have no filters.";
        pub const ALL: &str = "All";
        pub const EXPORTS: &str = "The reader may export to PDF, PowerPoint and Excel";
        pub const PASSWORD: &str = "Password";
        pub const PASSWORD_AGAIN: &str = "Password again";
        pub const NO_RECOVERY: &str = "A forgotten password can't be recovered, by you or by us. Keep it safe and send it separately from the file.";
        pub const NOT_COVERED: &str = "Anyone with the password sees every figure in the file and can photograph or retype it, even with exports off. A file already sent can't be taken back.";
        pub const NOT_IN_FILE: &str = "Report and Slides are not in the file.";
        pub const CHECK: &str = "Check contents and size";
        pub const SAVE: &str = "Save file\u{2026}";
        pub const WORKING: &str = "Working\u{2026}";
        pub const SIZE: &str = "File size:";
        pub const NOTHING_FOUND: &str = "No names of customers or accounts were found.";
        pub const WARNINGS: &str = "Look at these before you save";
        pub const LIMITS: &str = "What the reader can't do or see";
        pub const PICK_PAGE: &str = "Tick at least one page.";
        pub const TYPE_PASSWORD: &str = "Type a password first.";
        pub const SHORT: &str = "Use at least 8 characters.";
        pub const NOT_SAME: &str = "The two passwords are not the same.";
        pub const NO_DASHBOARD: &str = "There is no dashboard to save. Add a page on the Dashboard page first.";
        pub const AUTHOR_ONLY: &str = "Switch to Author mode to save a protected viewer file.";
        pub const FILE_TYPE: &str = "Protected viewer file";
        pub const SAVED: &str = "Protected viewer file saved:";
        pub const OPEN_WINDOW: &str = "Open a protected viewer file";
        pub const OPEN: &str = "Open";
        pub const OPENING: &str = "Opening\u{2026}";
        pub const OPENED: &str = "Viewer file opened.";
        pub const CLOSED: &str = "Viewer file closed.";
        pub const ASK_AUTHOR: &str = "Ask the person who sent you the file for its password.";
        pub const BADGE: &str = "Viewer file, saved";
        pub const BADGE_TIP: &str = "The figures are as they were when the file was saved.";
        pub const CLOSE: &str = "Close file";
        pub const NO_EDIT: &str = "A viewer file can't be changed.";
        pub const NOTHING_OPEN: &str = "Nothing in this file can be shown.";
        pub const THEME_TIP: &str = "Light or dark";
        pub const FAILED: &str = "The viewer file was not made:";
    }

    /// "Bangladesh Bank reports": the window that fetches them.
    #[cfg(feature = "banking")]
    pub mod bb_fetch {
        pub const TITLE: &str = "Bangladesh Bank reports";
        pub const LEAD: &str = "Fetches published reports from www.bb.org.bd into tables in your folder: one for each report, and a master with all of them that grows with every fetch. Nothing of yours is sent.";
        pub const ANALYSIS: &str = "Bangladesh Bank analysis";
        pub const ANALYSIS_NOTE: &str = "A project with pivots, charts, a dashboard and a report over the master file. Once you save it with changes of your own, the next fetch renews only its data.";
        pub const READY: &str = "Ready";
        pub const NO_ANALYSIS: &str = "The reports were fetched, but the master file or the analysis could not be made.";
        pub const REPORTS: &str = "Reports";
        pub const BACK: &str = "How far back";
        pub const NEWEST: &str = "Only the newest issue";
        pub const MONTHS_3: &str = "The last 3 months";
        pub const MONTHS_12: &str = "The last 12 months";
        pub const YEARS_3: &str = "The last 3 years";
        pub const EVERYTHING: &str = "Everything (auctions from 2015)";
        pub const OLDER: &str = "Only auctions and remittance go back for years. The PDF reports are read from these issues on: weekly March 2026, major indicators January 2026, borrowing July 2025.";
        pub const FOLDER: &str = "Folder for the tables";
        pub const FETCH: &str = "Fetch";
        pub const OPEN: &str = "Open";
        pub const CLOSE: &str = "Close";
        pub const BUSY: &str = "A fetch is running";
        pub const NO_REPORT: &str = "Tick a report first";
        pub const NO_FOLDER: &str = "Choose the folder first";
        pub const RUNNING: &str = "Fetching\u{2026} The bar below shows how far it is and has Cancel. You can close this window.";
        pub const FETCHED: &str = "Fetched";
        pub const PARTLY: &str = "Fetched, with gaps";
        pub const NOT_FETCHED: &str = "Not fetched";
        pub const LEFT_OUT: &str = "Left out";
        pub const CHANGES: &str = "Changed figures";
        pub const CHANGES_NOTE: &str = "Figures the bank has revised, with the old and the new value";
        pub const ALL_DONE: &str = "Bangladesh Bank reports fetched.";
        pub const STALE: &str = "Press Refresh on the open table to see the new figures:";
    }

    /// The project saved with its data: the window that saves one, and the password window.
    pub mod project_data {
        pub const SAVE_WINDOW: &str = "Save project with its data";
        pub const LEAD: &str = "One locked file with the whole project and its data files. A colleague opens it with the password, without your files, and can keep working on it.";
        pub const COPY_NOTE: &str = "This is a copy to send. The project you have open stays as it is, small and without data.";
        pub const AGAIN_NOTE: &str = "This project has its data inside. The new file becomes the one you have open, with the password you type here.";
        pub const FILES: &str = "Data in the file";
        pub const ALL_ROWS: &str = "Every row and column of these files goes in, also what your steps and filters leave out.";
        pub const MASKED: &str = "Columns you masked are in the file unmasked, because the original data files go in. Whoever has the password can read them:";
        pub const GONE: &str = "not there now, so not saved";
        pub const WHILE_OPEN: &str = "While the project is open, its data is unpacked in the app's temporary folder, and it is deleted when the project closes. Whoever has the password can see and copy everything.";
        pub const SAVE: &str = "Save file\u{2026}";
        pub const AUTHOR_ONLY: &str = "Switch to Author mode to save the project with its data.";
        pub const NOTHING: &str = "There is no table to save. Open a data file on Home first.";
        pub const BUSY: &str = "The project is being saved. Wait for it to finish.";
        pub const QUIT_AFTER: &str = "The project is being saved with its data. The app closes when that is done.";
        pub const FILE_TYPE: &str = "Project with its data";
        pub const SAVED: &str = "Project saved with its data:";
        pub const NOT_THERE: &str = "Not in it, because the file is not there:";
        pub const OPEN_WINDOW: &str = "Open a project with its data";
        pub const NO_VIEWER_COPY: &str = "This project has its data inside, and a viewer copy holds none. For a reader, use \u{201C}Save a protected viewer file\u{2026}\u{201D}.";
        pub const FOLDER_DONE: &str = "Folder opened. The file has its data inside; send the password separately:";
    }

    /// The Settings dialog (v6 S3): wording as in the prototype's openSettingsModal.
    pub mod settings {
        use micro_parquet::models::NumberDisplayFormat as F;
        pub const THEME: &str = "Theme";
        pub const LIGHT: &str = "Light";
        pub const DARK: &str = "Dark";
        pub const ZOOM_NOW: &str = "Zoom now";
        pub const ZOOM_OUT: &str = "\u{2212}";
        pub const ZOOM_OUT_TIP: &str = "Zoom out (Ctrl+-)";
        pub const ZOOM_IN: &str = "+";
        pub const ZOOM_IN_TIP: &str = "Zoom in (Ctrl+=)";
        pub const ZOOM_RESET: &str = "Back to default";
        pub const ZOOM_RESET_TIP: &str = "Go back to the default zoom (Ctrl+0)";
        pub const ZOOM_KEEP: &str = "Make default";
        pub const ZOOM_KEEP_TIP: &str = "Start the app at this zoom";
        /// Tools & help (the owner's ask, 27 Dec): the entries of the old gear menu.
        pub const ASSISTANT: &str = "Assistant (F1)";
        pub const ASSISTANT_NOTE: &str = "Answers from the guide book, offline";
        pub const PACKAGES: &str = "Python packages";
        pub const PACKAGES_NOTE: &str = "Libraries for Python steps and charts";
        pub const KIT: &str = "Design kit";
        pub const KIT_NOTE: &str = "The app's colours, buttons and text styles";
        pub const OPEN: &str = "Open";
        pub const ZOOM: &str = "Default app zoom";
        pub const ZOOM_OFFICE: &str = "125% (office laptop)";
        pub const ZOOM_CHOICES: [i32; 3] = [100, 125, 150];
        pub const RAIL_FOLDED: &str = "Rail starts folded";
        pub const MAXIMISED: &str = "Open the window maximised";
        pub const REDUCE_MOTION: &str = "Reduce motion";
        pub const REDUCE_MOTION_TIP: &str = "Disable transitions, chart draw-ins, and loading shimmers";
        pub const DENSITY: &str = "Density";
        pub const COMPACT: &str = "Compact";
        pub const COMFORTABLE: &str = "Comfortable";
        pub const CURRENCY_ROW: &str = "Currency";
        pub const CURRENCY_HINT: &str = "None, or type USD, BDT…";
        pub const MONEY_IN: &str = "Money shown in";
        pub const DECIMALS: &str = "Decimal places";
        pub const UNITS_NOTE: &str = "Units change how numbers look, never the data. No currency is shown unless you type one.";
        /// The order and wording of the prototype's units list, with the two the app also has (Raw numbers).
        pub const UNIT_ORDER: [F; 7] = [F::StandardCommas, F::BdtThousand, F::BdtLakh, F::BdtMillion, F::BdtCrore, F::BdtBillion, F::Raw];
        pub fn unit_choice(f: F) -> &'static str {
            match f {
                F::StandardCommas => "Plain numbers",
                F::BdtThousand => "Thousand",
                F::BdtLakh => "Lakh",
                F::BdtMillion => "Million",
                F::BdtCrore => "Crore",
                F::BdtBillion => "Billion",
                F::Raw => "Raw numbers (no commas)",
            }
        }
        pub const FY_STARTS: &str = "Fiscal year starts";
        pub const WEEK_STARTS: &str = "Week starts";
        pub const CALENDAR_NOTE: &str = "Used by Split date, the date parts of pivots, charts and filters, and the Calendar sort order. A step keeps the calendar it was made with, so a change here does not change steps you already have.";
        pub const CALENDAR_DEFAULTS: &str = "Back to January and Saturday";
        pub const CALENDAR_WEEKS: &str = "Week of year: W01 is the week that contains 1 January, so it can start in December. Fiscal year: FY2026 with a January start, FY2026-27 with any other.";
        pub const OPEN_FOLDER: &str = "Open folder";
        pub const ABOUT_FONTS: &str = "Source Sans 3 and JetBrains Mono, both under the SIL Open Font License 1.1 (OFL). The licence texts are in assets/fonts and THIRD_PARTY_NOTICES.md.";
        pub const AS_OF_NONE: &str = "Not set: the model has no calendar yet.";
        pub const AS_OF_NOTE: &str = "The date the model reports as of: balances, windows and the status bar use it. It is saved in the project.";
        pub const AS_OF_BUTTON: &str = "Change the as-of date\u{2026}";
        pub const AS_OF_RECT: &str = "Change the as-of date";
        pub const EDIT_COLOURS: &str = "Edit colours\u{2026}";
        pub const IMPORT_PBI: &str = "Import Power BI theme\u{2026}";
        pub const HOUSE_HEAD: &str = "House colours";
        pub const HOUSE_NOTE: &str = "One colour for one name, such as a product or a bank, on every chart.";
        pub const PROFILE_HEAD: &str = "Colour profile";
        pub const PROFILE_NOTE: &str = "The colours of the whole app and its charts. Pick one, or make your own from five colours.";
        pub const PROFILE_NEW: &str = "+ New profile\u{2026}";
        pub const PROFILE_EDIT: &str = "Change\u{2026}";
        pub const PROFILE_DELETE: &str = "Delete";
        pub const PROFILE_DELETE_YES: &str = "Yes, delete";
        pub const PROFILE_KEEP: &str = "Keep it";
        pub const PROFILE_START: &str = "Start from a copy of";
        pub const PROFILE_NAME: &str = "Name";
        pub const PROFILE_FIVE: &str = "Five colours";
        pub const PROFILE_FIVE_NOTE: &str = "Click a square to pick any colour, or type its code, such as #FF69B4.";
        pub const PROFILE_ROLES: [&str; 5] = ["Main: buttons, links and the first chart colour", "Second chart colour", "Third chart colour", "Fourth chart colour", "Fifth chart colour"];
        pub const PROFILE_PREVIEW: &str = "Preview";
        pub const PROFILE_SAVE: &str = "Save and use";
        pub const CANCEL: &str = "Cancel";
        pub const SAMPLE_LIGHT: &str = "Light";
        pub const SAMPLE_DARK: &str = "Dark";
        pub const SAMPLE_BUTTON: &str = "Button";
        pub const SAMPLE_LINK: &str = "Link";
        pub const SAMPLE_WARNING: &str = "Over the limit";
        pub const NO_SORT_LISTS: &str = "No sort lists yet. A sort list puts values in your own order (tenors, risk grades) wherever a table or chart sorts.";
        pub const NEW_LIST: &str = "+ New list";
        pub const SUMMARY_STRIP: &str = "Show the summary strip";
        pub const TABS_HEAD: &str = "TABS OF THE SIDE PANEL";
        pub const EDITION_NOTE: &str = "The same shell runs both apps. This one is chosen when the program is built, so it is shown here and cannot be switched.";
        pub const EDITION_PIVOTRY: &str = "Pivotry (teal)";
        pub const EDITION_MP: &str = "MicroParquet (royal blue)";
        pub const EDITION_OTHER_TIP: &str = "This is the other program: install it to use it";
        pub const EDITION_MP_NOTE: &str = "MicroParquet adds the Analyse tab to Data with all banking tools and uses Crore by default.";
        pub const EDITION_PIVOTRY_NOTE: &str = "Pivotry has no banking tools and shows plain numbers by default.";
        #[cfg(feature = "banking")]
        pub const ABOUT_OFFLINE: &str = "Works fully offline. Assistant uses a local model. Only \"From web\" and \"Bangladesh Bank reports\" go online, when you press Load, Fetch, Update or Refresh all, or Refresh on a table from the web.";
        #[cfg(not(feature = "banking"))]
        pub const ABOUT_OFFLINE: &str = "Works fully offline. Assistant uses a local model. Only \"From web\" goes online, when you press Load, Update or Refresh all, or Refresh on a table from the web.";
    }

    /// The Home page (v6 S2): wording as in the prototype's renderHomeWorkspace.
    pub mod home {
        pub const GOOD_MORNING: &str = "Good morning";
        pub const GOOD_AFTERNOON: &str = "Good afternoon";
        pub const GOOD_EVENING: &str = "Good evening";
        pub const EYEBROW: &str = "Local-First Analytical Workspace";
        pub const TITLE_TAIL: &str = "open a file and start.";
        // the owner's shorter endings (29 Dec 2026) stand where the prototype says .mpproj
        pub const SUB: &str = if micro_parquet::edition::HAS_BANKING {
            "No project needed to start: everything works on an unsaved session, and Save turns it into a project (.mpbi)."
        } else {
            "No project needed to start: everything works on an unsaved session, and Save turns it into a project (.pvbi)."
        };
        pub const NEW_PROJECT: &str = "New Project";
        pub const NEW_PROJECT_TIP: &str = "Start a new, empty project";
        pub const OPEN_PROJECT: &str = "Open Project";
        pub const OPEN_PROJECT_TIP: &str = if micro_parquet::edition::HAS_BANKING { "Open a saved project (.mpbi)" } else { "Open a saved project (.pvbi)" };
        pub const IMPORT_BLUEPRINT: &str = "Import Power BI / JSON Blueprint";
        pub const IMPORT_BLUEPRINT_TIP: &str = "Add dashboard pages from a JSON blueprint";
        pub const BRING: &str = "Bring Data In";
        pub const PILL_CSV: &str = "CSV / Parquet";
        pub const PILL_CSV_TIP: &str = "Open a CSV or Parquet file";
        pub const PILL_EXCEL: &str = "Excel";
        pub const PILL_EXCEL_TIP: &str = "Open an Excel workbook (.xlsx)";
        pub const PILL_JSON: &str = "JSON";
        pub const PILL_JSON_TIP: &str = "Open a JSON or NDJSON file";
        pub const PILL_HTML: &str = "HTML table";
        pub const PILL_HTML_TIP: &str = "Open the first table of an HTML file";
        pub const PILL_WEB: &str = "From web";
        pub const PILL_WEB_TIP: &str = "Bring in a table from a web page by its address, and update it later";
        pub const PILL_PDF: &str = "PDF publication";
        pub const PILL_PDF_TIP: &str = "Read a table or values from a PDF publication";
        #[cfg(feature = "banking")]
        pub const PILL_BB: &str = "BB reports";
        #[cfg(feature = "banking")]
        pub const PILL_BB_TIP: &str = "Fetch Bangladesh Bank's published reports from its website into tables";
        pub const PILL_PASTE: &str = "Paste clipboard";
        pub const PILL_PASTE_TIP: &str = "Paste a table from the clipboard";
        pub const PILL_APPEND: &str = "Append folder";
        pub const PILL_APPEND_TIP: &str = "Stack every file of a folder into one table";
        pub const PILL_STACK: &str = "Stack / merge files";
        pub const PILL_STACK_TIP: &str = "Stack files with the same columns into one table";
        pub const PILL_BATCH: &str = "Batch folder converter";
        pub const PILL_BATCH_TIP: &str = "Convert a whole folder tree between CSV and Parquet";
        pub const PILL_DIRECT: &str = "CSV \u{2192} Parquet (direct)";
        pub const PILL_DIRECT_TIP: &str = "Convert one CSV to Parquet without opening it";
        pub const AUTO_EXPLORE: &str = "Auto-Explore this file";
        pub const AUTO_EXPLORE_OFF: &str = "Open a file first: Auto-Explore builds the dashboard from it";
        pub const AUTO_EXPLORE_HINT: &str = "Builds a starter dashboard from any open file: KPI cards and charts, all from the full table.";
        pub const WHATS_NEW_LINK: &str = "What's new in this version \u{25b8}";
        pub const RECENT: &str = "Recent Projects";
        pub const LOCAL_NOTE: &str = "All files stay 100% local on disk";
        pub const NO_RECENT: &str = "No recent projects yet. Save a project and it is listed here.";
        pub const BADGE_OPEN: &str = "Open";
        pub const BADGE_SAVED: &str = "Saved";
        pub const BADGE_MISSING: &str = "Missing";
        pub const OPEN: &str = "Open";
        pub const ACTIVE_NOW: &str = "Active now";
        pub const JUST_NOW: &str = "Just now";
        pub const MISSING_META: &str = "The file is no longer there";
        pub const MISSING_TIP: &str = "This project file was moved or deleted";
        pub const STAT_TABLES: &str = "Open tables";
        pub const STAT_ROWS: &str = "Rows";
        pub const STAT_CONTROL: &str = "Control";
        pub const STAT_RECON: &str = "Reconciliation";
        pub const STATS_NONE: &str = "No table open yet. Open a file and its totals show here.";
        pub const OPEN_PIVOTS: &str = "Open Pivots";
        pub const OPEN_VISUALS: &str = "Open Visuals";
        pub const OPEN_DASHBOARD: &str = "Open Dashboard";
        pub const SAMPLES: &str = "Try sample projects";
        pub const SAMPLE_TIP: &str = "Load this sample table (offline)";
        pub const WHATS_NEW_TITLE: &str = "What's new in this version";
        pub const WHATS_NEW_HEAD: &str = "The main changes";
        pub const ADDED: &[(&str, &str)] = &[
            ("Tables from the web", "Give the address of a page and pick a table. Refresh reads the page again and adds or corrects rows."),
            #[cfg(feature = "banking")]
            ("Bangladesh Bank reports", "Fetch five published reports into tables that grow each month, with a ready project of charts and a dashboard."),
            ("Refresh on every page", "Refresh works the open page out again. Refresh all reads every file and web table, and names what it could not update."),
            ("Steps you can edit", "Bin, Index, Rank, Split, Keep rows and Unpivot steps open filled in and are saved in place."),
            ("Recovery after a crash", "Unsaved work is copied about once a minute. If the app stops, the next start offers it."),
            ("Division by zero is blank", "It was \"inf\" before. In SQL, a sum of only blanks is blank too, not 0."),
        ];
    }


    /// v6 E4: the full-screen SQL editor (prototype `renderIdeModal` for 'sql', `runIdeCode`, `saveIdeAsStep`,
    /// `openSqlResultInNewTab`). The prototype says DuckDB; this app runs Polars SQL, so the title says Polars.
    pub mod sqleditor {
        pub const BADGE: &str = "SQL IDE";
        pub const TITLE: &str = "Polars Local SQL Editor";
        /// What a table without saved code starts with.
        pub const STARTER: &str = "SELECT * FROM self LIMIT 100";
        pub const IMPORT: &str = "Import .sql";
        pub const EXPORT: &str = "Export .sql";
        pub const RUN: &str = "\u{25b6} Run Query";
        pub const SAVE_STEP: &str = "Save as Step";
        pub const OPEN_TAB: &str = "Open Result in New Tab";
        pub const RES_TITLE: &str = "Live result";
        pub const RES_META: &str = "Ctrl+Enter runs";
        pub const BUSY: &str = "Running the query\u{2026}";
        pub const NO_TABLE: &str = "Open a table first. The query runs on the open table, which it calls self.";
        pub fn table_closed(table: &str) -> String {
            format!("The table \"{table}\" this editor was opened on is closed, so nothing was run. Open the table again, then open the editor on it.")
        }
        pub const EMPTY: &str = "Type a query first. The table is called self, for example SELECT * FROM self LIMIT 100.";
        pub fn ready(table: &str, rows: &str) -> String {
            format!("Ready. The query runs on the open table \"{table}\" ({rows} rows), which it calls self. Another table is read by its nickname, or by its tab name when it is linked in the Model (see Tables and columns).")
        }
        /// v6 G2: the snippet that reads a table linked in the Model.
        pub fn read_linked(table: &str) -> String {
            format!("Read linked table {table}")
        }
        pub fn meta(ms: u128, total: usize, shown: usize) -> String {
            if total > shown { format!("Executed in {ms} ms \u{b7} {total} rows returned \u{b7} first {shown} shown") } else { format!("Executed in {ms} ms \u{b7} {total} rows returned") }
        }
        pub fn exported(path: &str) -> String {
            format!("Exported the query to {path}.")
        }
        pub fn imported(path: &str) -> String {
            format!("Imported {path}. Press Run Query.")
        }
        pub fn step_added(table: &str) -> String {
            format!("Added the query as the next step of \"{table}\".")
        }
        pub fn tab_opened(table: &str) -> String {
            format!("Opened the result as a new tab made from \"{table}\" with the query as its last step.")
        }
    }

    /// v6 P2: the full-screen Python editor (prototype `renderIdeModal` for 'python').
    pub mod pyeditor {
        pub const BADGE: &str = "Python IDE";
        /// Script | Notebook, in place of the prototype's title (the owner's choice).
        pub const SCRIPT: &str = "Script";
        pub const NOTEBOOK: &str = "Notebook";
        pub const STYLE_TIP: &str = "Script: one text with its live result beside it. Notebook: cells, each with its result under it.";
        pub const TO_SCRIPT: &str = "Copy code to Script";
        pub const NO_CODE: &str = "This notebook has no code cells to copy yet.";
        pub const RES_META: &str = "Ctrl+Enter runs";
        pub fn to_script(name: &str) -> String {
            format!("This is the new script \"{name}\": the notebook's code cells, without its text. The notebook stays as it was.\n\nPress Run Script to check it. To say which table Save as Step keeps, end the script with pivotry.output(table); without that line it keeps df.")
        }
        pub const IMPORT: &str = "Import .py / .ipynb";
        pub const EXPORT: &str = "Export .py";
        pub const EXPORT_JUPYTER: &str = "Export .ipynb";
        pub const HELP: &str = "Python help";
        pub const HELP_TIP: &str = "Show or hide what a script can use, and how to add a library with no internet";
        pub const RUN: &str = "\u{25b6} Run Script";
        pub const CANCEL: &str = "\u{25a0} Cancel";
        pub const SAVE_STEP: &str = "Save as Step";
        pub const PRINTED: &str = "Printed output";
        pub const BUSY: &str = "Running the script in Python\u{2026}";
        pub const CANCELLED: &str = "Cancelled. Python was stopped; nothing was changed.";
        pub const NO_TABLE: &str = "Open a table first. The script runs on the open table, which it gets as df.";
        pub fn ran_line(script: &str) -> String {
            let first = micro_parquet::python::runner::first_line(script);
            let first: String = first.chars().take(60).collect();
            format!("Ran Python script: {first}")
        }
        pub fn ready(table: &str, rows: &str) -> String {
            format!("Ready. The open table \"{table}\" ({rows} rows) is df, in Python from the Python pack. Another table is read by its nickname, or as pivotry.table(\"tab name\") when it is linked in the Model (see Tables and columns).\n\nRun Script runs the whole script in a fresh Python and shows here what Save as Step would keep: what is handed to pivotry.output(...), or df.")
        }
        pub fn meta(ms: u128, total: usize, shown: usize, reused: bool) -> String {
            let again = if reused { " \u{b7} same as the last run" } else { "" };
            if total > shown { format!("Ran in {ms} ms \u{b7} {total} rows returned \u{b7} first {shown} shown{again}") } else { format!("Ran in {ms} ms \u{b7} {total} rows returned{again}") }
        }
        pub fn exported(path: &str) -> String {
            format!("Exported the script to {path}.")
        }
        pub fn exported_jupyter(path: &str, table: &str) -> String {
            format!("Exported the notebook to {path}. To run it in Jupyter, export the table as {table}.parquet into the same folder.")
        }
        pub fn not_tidied(line: usize, why: &str) -> String {
            format!("Tidy left the script as it was. Line {line}: {why}.")
        }
        pub fn not_tidied_cell(cell: usize, line: usize, why: &str) -> String {
            format!("Tidy left the notebook as it was. Cell {cell} from the top, its line {line}: {why}.")
        }
        pub fn in_cell(cell: usize, line: usize) -> String {
            format!(" (cell {cell} from the top, its line {line})")
        }
        pub fn imported(path: &str, notebook: bool) -> String {
            format!("Imported {path}. {}", if notebook { "Press Run all cells." } else { "Press Run Script." })
        }
        pub fn step_added(table: &str) -> String {
            format!("Added the script as the next step of \"{table}\". It runs again whenever the steps before it change.")
        }
        // v6 P3: Python charts
        pub const SAVE_AS_CHART: &str = "Save as Chart";
        pub const SAVE_CHART: &str = "Save Chart";
        pub const CHART_SNIPPET: &str = "Chart (pivotry.show)";
        pub const CHART_NO_TABLE: &str = "The chart's table is not open. Reopen it on the Visuals page first.";
        pub const SHOW_IN_STEP: &str = "This script draws a chart (pivotry.show), so it can't be a step. Press Save as Chart instead, or take pivotry.show out.";
        pub const NOT_A_PYTHON_CHART: &str = "This visual is not a Python chart any more.";
        pub const CHART_SAVED: &str = "Saved the chart's script. The chart is drawn again with it.";
        pub fn chart_ready(table: &str, rows: &str) -> String {
            format!("Ready. The chart's script runs on \"{table}\" ({rows} rows) as df, in Python from the Python pack. Draw with matplotlib or seaborn and end with pivotry.show(fig); press Run Script to see it, then Save Chart.")
        }
        pub fn chart_title(n: usize) -> String {
            format!("Python chart {n}")
        }
        pub fn chart_added(title: &str) -> String {
            format!("Added the Python chart \"{title}\" on the Visuals page. It runs again when its table or a dashboard filter changes.")
        }
    }

    /// The Python editor's cells.
    pub mod notebook {
        pub const ADD_CODE: &str = "+ Code";
        pub const ADD_TEXT: &str = "+ Text";
        pub const RUN_CELL: &str = "Run cell";
        pub const RUN_ALL: &str = "Run all cells";
        pub const STOP: &str = "Stop";
        pub const RESTART: &str = "Restart Python";
        pub const UNDO_DELETE: &str = "Undo delete";
        pub const RUN_CELL_TIP: &str = "Run this cell (Shift+Enter runs it and goes to the next, Ctrl+Enter stays)";
        pub const RUN_ALL_TIP: &str = "Run every code cell from the top, in the Python that is open";
        pub const RESTART_TIP: &str = "Close Python and start it again: every variable is forgotten and the table is read afresh";
        pub const NOT_RUNNING: &str = "No cell is running.";
        pub const UP: &str = "Move up";
        pub const DOWN: &str = "Move down";
        pub const TO_TEXT: &str = "Make this a text cell";
        pub const TO_CODE: &str = "Make this a code cell";
        pub const DELETE: &str = "Delete this cell";
        pub const EMPTY_TEXT: &str = "Text cell. Double-click to write.";
        pub const OFF: &str = "Python starts with the first cell you run";
        pub const STARTING: &str = "Starting Python\u{2026}";
        pub const READY: &str = "Python is ready";
        pub const RUNNING: &str = "Running\u{2026}";
        pub const CLOSED: &str = "Python is closed";
        pub const STALE: &str = "The table has changed since Python read it. Press Restart Python to use it as it is now.";
        pub const NO_CODE: &str = "There is no code cell to run.";
        pub const CLOSE_MESSAGE: &str = "Close this message";
        // what can be done with a cell's result
        pub const SEND: &str = "Send to:";
        pub const TO_TABLE: &str = "Table";
        pub const TO_PIVOT: &str = "Pivot";
        pub const TO_CHART: &str = "Chart";
        pub const TO_TABLE_TIP: &str = "Open this table as a new tab. It stays live: the notebook's code down to here becomes its last step.";
        pub const TO_PIVOT_TIP: &str = "Open this table as a new tab and start a pivot from it";
        pub const TO_CHART_TIP: &str = "Open this table as a new tab and start a chart from it";
        pub const PICTURE_TIP: &str = "Keep this chart on the Visuals page, for dashboards, reports and slides";
        pub const NOT_ALONE: &str = "This was made inside a loop or a function. Put it alone on the last line of a cell to send it.";
        pub const SENDING: &str = "Running the notebook from the top down to this result\u{2026}";
        pub const DIFFERENT: &str = "It is not the same as the table shown under the cell: the app ran the cells from the top, and you may have run them in another order or changed one since. Check it on the Data page before you use it. (A pivot or chart was not started.)";
        pub fn sent_title(table: &str) -> String {
            format!("{table} result")
        }
        pub fn sent(title: &str) -> String {
            format!("Added the table \"{title}\" to the Data page.")
        }
        pub fn table_meta(shown: usize, total: usize, columns: usize) -> String {
            let first = if total > shown { format!("First {shown} of ") } else { String::new() };
            format!("{first}{total} rows, {columns} columns")
        }
        pub fn error_at(line: usize, message: &str) -> String {
            format!("Line {line}: {message}")
        }
    }

    /// The list of saved queries and notebooks beside the SQL and Python editors.
    pub mod savedcode {
        use micro_parquet::saved_code::CodeKind;
        pub const TITLE: &str = "Saved code";
        pub const LIST_TIP: &str = "Show or hide the saved code";
        pub const USED: &str = "Used in steps and charts";
        pub const NEW: &str = "+ New";
        pub const RENAME: &str = "Rename";
        pub const DUPLICATE: &str = "Duplicate";
        pub const DELETE: &str = "Delete\u{2026}";
        pub const DELETE_NOW: &str = "Delete";
        pub const KEEP: &str = "Keep";
        pub const SAVE: &str = "Save";
        pub const DELETE_BUTTON: &str = "Delete";
        pub const NEW_TIP: &str = "Start new code. It is saved at once; type its name.";
        pub const SAVE_TIP: &str = "Keep what you have typed. Ctrl+S saves the project file.";
        pub const NOTHING_TO_DELETE: &str = "This code is not saved yet, so there is nothing to delete.";
        pub fn saved(name: &str, in_project: bool) -> String {
            format!("Saved \"{name}\". {}", if in_project { "Save the project (Ctrl+S) to write it to the file." } else { "Save your work as a project (Ctrl+S) to keep it after you close the app." })
        }
        pub const MORE: &str = "Rename, duplicate or delete";
        pub const NOT_SAVED: &str = "New, not saved yet";
        pub const USED_TIP: &str = "Open a copy. The step or chart itself does not change.";
        pub const NOTE: &str = "Saved in the project file. What you type is kept by itself.";
        pub const NOTE_NO_PROJECT: &str = "Save your work as a project to keep this code.";
        /// The name new code gets by itself.
        pub fn draft(table: &str, kind: CodeKind) -> String {
            format!("{table} {}", word(kind))
        }
        /// The script made of a notebook's code cells.
        pub fn script_of(notebook: &str) -> String {
            let stem = notebook.strip_suffix(word(CodeKind::Notebook)).map(str::trim_end).filter(|s| !s.is_empty()).unwrap_or(notebook);
            format!("{stem} {}", word(CodeKind::Script))
        }
        fn word(kind: CodeKind) -> &'static str {
            match kind {
                CodeKind::Sql => "query",
                CodeKind::Notebook => "notebook",
                CodeKind::Script => "script",
            }
        }
        pub fn copy_of(name: &str) -> String {
            format!("{name} copy")
        }
        pub fn step(table: &str, n: usize) -> String {
            format!("{table}, step {n}")
        }
        pub fn what(kind: CodeKind) -> &'static str {
            match kind {
                CodeKind::Sql => "SQL query",
                CodeKind::Notebook => "Python notebook",
                CodeKind::Script => "Python script",
            }
        }
    }

    /// v6 E2: the step log editor (prototype `renderIdeModal` for 'steps', `renderStepLogSidebar`, `validateStepScript`,
    /// `replayStepLog`).
    pub mod steplog {
        pub fn step_no(n: usize) -> String {
            format!("Step {n}")
        }
        pub const BADGE: &str = "Project step log";
        pub const TITLE: &str = "Every change in this project, on every page";
        pub const CHECK: &str = "\u{2713} Check";
        pub const EXPORT: &str = "Export log";
        pub const IMPORT: &str = "Import log";
        pub const AUDIT: &str = "Audit CSV";
        pub const TIDY: &str = "\u{2728} Tidy / Format";
        pub const COPY: &str = "Copy";
        pub const PASTE: &str = "Paste";
        pub const PASTE_EMPTY: &str = "The clipboard has no text to paste. Copy some text first.";
        pub const PASTE_BLOCKED: &str = "Windows would not let the app read the clipboard. Click in the editor and press Ctrl+V instead, or ask IT if clipboard access is blocked.";
        pub const HELPER: &str = "? Helper";
        /// The owner's panel buttons (not in the prototype): each shows or hides one panel round the text.
        pub const SHOW_RESULT: &str = "Result";
        pub const LIST_TIP: &str = "Show or hide the pages list";
        pub const HELPER_TIP: &str = "Show or hide the snippets, tables and columns under the text";
        pub const RESULT_TIP: &str = "Show or hide the result at the right. It opens by itself when there is something to show.";
        pub const POP_OUT: &str = "Pop out";
        pub const POP_OUT_TIP: &str = "Pop out: move the editor to a window of its own";
        pub const DOCK: &str = "Dock back";
        pub const DOCK_TIP: &str = "Dock back: bring the editor back into the app window";
        pub fn window_title(app: &str, what: &str, table: &str) -> String {
            if table.is_empty() { format!("{app} \u{2014} {what}") } else { format!("{app} \u{2014} {what}: {table}") }
        }
        pub fn page_title(page: &str) -> String {
            format!("{page} page")
        }
        pub const UNAPPLIED: &str = "The step editor has changes that are not applied. Apply them, or close the editor to drop them, first.";
        /// Apply on text written before the project was changed in the app window.
        pub const PROJECT_CHANGED: &str = "The project was changed in the app window after this text was written, so applying it would undo that change. Nothing was applied. Copy your lines if you need them, then press Load the project as it is now, and make your change again.";
        pub const RELOAD: &str = "Load the project as it is now";
        pub const REPLAY: &str = "Replay on another file\u{2026}";
        pub const APPLY: &str = "Apply changes";
        /// The close button's name (it is drawn as the Phosphor X).
        pub const CLOSE: &str = "Close";
        pub const PAGES: &str = "Pages";
        pub const SIDE_NOTE: &str = "Saved in the project file. Undo and Redo add their own line.";
        pub const REF_TITLE: &str = "Syntax reference and snippets";
        pub const HIDE: &str = "Hide";
        pub const SNIPPETS: &str = "Snippets (click to insert)";
        pub const TABLES: &str = "Tables and columns";
        /// The snippets: a title and the command whose guide example is inserted.
        /// E5: the reference panel's two modes (the prototype has the snippets only), the guide's headings, and what a page
        /// without commands says.
        pub const MODE_SNIPPETS: &str = "Snippets";
        pub const MODE_GUIDE: &str = "Guide";
        pub const COMMANDS: &str = "Commands";
        pub const GUIDE_GENERAL: &str = "How every command is written";
        pub const SUGGESTIONS: &str = "Suggestions";
        pub fn page_note(page: &str) -> String {
            format!("The {page} page has no commands yet: what you change on it is saved as a note (what, when, who) and cannot be edited or replayed here. Change it on the page itself; Undo and Redo work as on every page.")
        }
        pub const RES_TITLE: &str = "Check and audit";
        pub const RES_META: &str = "Press \u{2713} Check";
        pub const INTRO: &str = "This log is saved inside the project file. Every change on every page adds one line: who, when, which page and what changed.\n\nExport it, import it into another project, replay it on next month's file, or hand it to audit as a CSV.";
        pub const REPLAY_TITLE: &str = "Replay this log on another file";
        pub const REPLAY_STEPS: &[&str] = &[
            "Pick next month's file (same columns).",
            "The app runs the open table's steps in order.",
            "It stops at the first step that cannot run (a missing column, a value of the wrong type) and says which one.",
            "You get a new tab with the same steps. The model, measures, pivots, visuals, KPIs, dashboard and report stay as they are.",
        ];
        pub const CHOOSE_FILE: &str = "Choose file\u{2026}";
        pub const CHECKING: &str = "Checking every step on its table\u{2026}";
        pub const REPLAYING: &str = "Running the steps on the file\u{2026}";
        pub const PAGE_HEAD: &str = "Page";
        pub const STEPS_HEAD: &str = "Steps";
        pub const DIRTY_PAGE: &str = "You have changes that are not applied. Apply them, or close the editor to drop them, before you pick another page.";
        pub const NO_TABLES: &str = "There is no Data.Table line, so there are no steps to check. Open a table first.";
        pub const NO_CHANGE: &str = "No step changed.";
    }
}
