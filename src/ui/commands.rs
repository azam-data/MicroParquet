//! The command list in the UI (Phase 3 T6): running a command by id, icons, and the Ctrl+K
//! search overlay. The toolbar and the menus draw their items from the same list.

use crate::ui::prelude::*;
use micro_parquet::commands::{self as cmds, CommandId};
use micro_parquet::shell6::Panel6;

/// The icon of a command (an icon-font glyph).
pub fn command_icon(id: CommandId) -> &'static str {
    use theme::ph;
    match id {
        CommandId::OpenFile => ph::FOLDER_OPEN,
        CommandId::DirectConvert => ph::LIGHTNING,
        CommandId::Batch => ph::ARROWS_CLOCKWISE,
        CommandId::Stack => ph::STACK,
        CommandId::SplitTables => ph::TREE_STRUCTURE,
        CommandId::SaveMacro => ph::FLOPPY_DISK,
        CommandId::LoadMacro | CommandId::LoadMacroNewTab => ph::PLAY,
        CommandId::PythonExport => ph::FILE_PY,
        CommandId::StepEditor => ph::LIST_CHECKS,
        CommandId::Quit => ph::X,
        CommandId::Undo | CommandId::Redo => ph::ARROWS_LEFT_RIGHT,
        CommandId::Filter => ph::FUNNEL,
        CommandId::Sort => ph::SORT_ASCENDING,
        CommandId::Columns => ph::COLUMNS,
        CommandId::CalcColumn => ph::CALCULATOR,
        CommandId::Pivot => ph::TABLE,
        CommandId::Conditional => ph::PLUS,
        CommandId::Normaliser => ph::BUILDINGS,
        CommandId::CleanBreaks => ph::BROOM,
        CommandId::SplitDate => ph::CALENDAR,
        CommandId::JoinTabs => ph::LINK,
        CommandId::ColumnsTypes => ph::COLUMNS,
        CommandId::TextToNumber => ph::CALCULATOR,
        CommandId::Round => ph::CALCULATOR,
        CommandId::TrimClean => ph::BROOM,
        CommandId::Uppercase => ph::TEXT_AA,
        CommandId::CheckTotal => ph::CHECK_CIRCLE,
        CommandId::RefreshData => ph::ARROWS_CLOCKWISE,
        CommandId::Parameters => ph::SLIDERS,
        CommandId::ToggleQuality | CommandId::ToggleDistribution => ph::CHART_BAR,
        CommandId::ToggleFormulaBar => ph::FUNCTION,
        CommandId::AppendTabs => ph::STACK,
        CommandId::RemoveBlankRows | CommandId::RemoveDuplicates | CommandId::KeepTopRows | CommandId::KeepBottomRows | CommandId::KeepRowRange => ph::ROWS,
        CommandId::PromoteHeaders | CommandId::DetectTypes => ph::TEXT_AA,
        CommandId::Unpivot | CommandId::SplitColumn | CommandId::BinColumn | CommandId::IndexColumn | CommandId::DuplicateColumn | CommandId::WindowColumn | CommandId::FillDown => ph::COLUMNS,
        CommandId::CopyTable => ph::CLIPBOARD_TEXT,
        #[cfg(feature = "banking")]
        CommandId::Buckets => ph::CALENDAR,
        #[cfg(feature = "banking")]
        CommandId::GapLadder => ph::CHART_BAR,
        #[cfg(feature = "banking")]
        CommandId::IrrbbLadder => ph::CHART_BAR,
        #[cfg(feature = "banking")]
        CommandId::IrrbbSix => ph::CHART_LINE,
        #[cfg(feature = "banking")]
        CommandId::BehaviourProfile => ph::CALCULATOR,
        #[cfg(feature = "banking")]
        CommandId::RateProfile => ph::PERCENT,
        #[cfg(feature = "banking")]
        CommandId::RateShock => ph::CHART_LINE,
        #[cfg(feature = "banking")]
        CommandId::Duration => ph::TIMER,
        #[cfg(feature = "banking")]
        CommandId::Ftp => ph::CALCULATOR,
        #[cfg(feature = "banking")]
        CommandId::YieldCurves => ph::CHART_LINE,
        #[cfg(feature = "banking")]
        CommandId::Provision => ph::BANK,
        #[cfg(feature = "banking")]
        CommandId::ClassifyOverdue => ph::CALENDAR,
        #[cfg(feature = "banking")]
        CommandId::Cl1Summary => ph::TABLE,
        #[cfg(feature = "banking")]
        CommandId::IfrsEcl => ph::CHART_LINE,
        #[cfg(feature = "banking")]
        CommandId::Liquidity => ph::CHART_BAR,
        #[cfg(feature = "banking")]
        CommandId::ExportCl1 => ph::TABLE,
        #[cfg(feature = "banking")]
        CommandId::Limits => ph::CREDIT_CARD,
        #[cfg(feature = "banking")]
        CommandId::Reconcile => ph::SCALES,
        #[cfg(feature = "banking")]
        CommandId::ClMigration => ph::ARROWS_LEFT_RIGHT,
        #[cfg(feature = "banking")]
        CommandId::Audit => ph::SHIELD_CHECK,
        CommandId::ExportParquet | CommandId::ExportCsv => ph::EXPORT,
        CommandId::ExportXlsx => ph::FILE_XLS,
        CommandId::ExportPdf => ph::FILE_PDF,
        CommandId::ExportSplit => ph::FILES,
        CommandId::ParquetArchive | CommandId::ParquetSnappy => ph::GEAR,
        CommandId::ToggleTheme => ph::MOON,
        CommandId::ZoomIn | CommandId::ZoomOut | CommandId::ZoomReset | CommandId::ZoomSetDefault => ph::MAGNIFYING_GLASS,
        CommandId::ScaleCrore
        | CommandId::ScaleLakh
        | CommandId::ScaleMillion
        | CommandId::ScaleThousand
        | CommandId::ScaleBillion
        | CommandId::ScalePlain
        | CommandId::ScaleRaw => ph::HASH,
        CommandId::DecimalsUp | CommandId::DecimalsDown => ph::PERCENT,
        CommandId::TogglePanel => ph::SIDEBAR_SIMPLE,
        CommandId::ToggleFilterBar => ph::FUNNEL,
        CommandId::ToggleSources => ph::LIST,
        CommandId::SqlEditor => ph::TERMINAL_WINDOW,
        CommandId::PythonEditor => ph::CODE,
        CommandId::ToggleChart => ph::CHART_BAR,
        CommandId::ChartNew | CommandId::ChartThis => ph::CHART_BAR,
        CommandId::ChartOpenSaved => ph::FOLDER_OPEN,
        CommandId::ChartBook => ph::FILES,
        CommandId::Dashboard => ph::CHART_BAR,
        CommandId::ExportChartHtml => ph::FILE_HTML,
        CommandId::ExportChartXlsx => ph::FILE_XLS,
        CommandId::ExportTabPptx => ph::FILE_PPT,
        CommandId::ToggleSummary => ph::SIGMA,
        CommandId::SortLists => ph::SORT_ASCENDING,
        CommandId::CalendarSettings => ph::CALENDAR,
        CommandId::HouseColours => ph::PALETTE,
        CommandId::SavedRuns => ph::CLOCK_COUNTER_CLOCKWISE,
        CommandId::ProjectNew => ph::FILE_PLUS,
        CommandId::ProjectOpen => ph::FOLDER_OPEN,
        CommandId::ProjectRecent => ph::CLOCK_COUNTER_CLOCKWISE,
        CommandId::ProjectSave | CommandId::ProjectSaveAs => ph::FLOPPY_DISK,
        CommandId::ProjectClose => ph::X_CIRCLE,
        CommandId::ProjectNextMonth => ph::FOLDER_OPEN,
        CommandId::Packs => ph::TABLE,
        #[cfg(feature = "banking")]
        CommandId::Mudaraba => ph::SCALES,
        CommandId::DqScorecard => ph::SCALES,
        CommandId::MomVariance => ph::CHART_LINE,
        CommandId::TopMovers => ph::TREND_UP,
        CommandId::About => ph::INFO,
        CommandId::Settings => ph::GEAR,
        CommandId::GoHome => ph::HOUSE,
        CommandId::GoVisuals => ph::SQUARES_FOUR,
        CommandId::GoDashboard => ph::CHART_PIE_SLICE,
        CommandId::GoData | CommandId::GoPivots => ph::TABLE,
        CommandId::GoModel | CommandId::ModelSetup => ph::TREE_STRUCTURE,
        CommandId::GoMeasures => ph::CALCULATOR,
        CommandId::GoKpis => ph::GAUGE,
        CommandId::GoReport => ph::FILE_TEXT,
        CommandId::GoSlides => ph::PRESENTATION_CHART,
        CommandId::ImportPdf => ph::FILE_PDF,
        CommandId::AutoExplore => ph::LIGHTNING,
        CommandId::WhatsNew => ph::INFO,
        CommandId::SendToReport => ph::PAPER_PLANE_TILT,
        CommandId::ToggleAnalytics => ph::CHART_LINE_UP,
        CommandId::QuickAnalytics => ph::LIGHTNING,
        CommandId::ModelLinks => ph::LINK,
        CommandId::ModelKeyCheck => ph::KEY,
        CommandId::ModelCalendar => ph::CALENDAR,
        CommandId::ModelAsOf => ph::CLOCK,
        CommandId::ModelMeasures => ph::CALCULATOR,
    }
}

/// The short toolbar text of a command.
pub fn toolbar_label(id: CommandId) -> &'static str {
    match id {
        CommandId::OpenFile => "Open",
        CommandId::Stack => "Stack",
        CommandId::Batch => "Batch",
        CommandId::Filter => "Filter",
        CommandId::Sort => "Sort",
        CommandId::Columns => "Columns",
        CommandId::CalcColumn => "Calc column",
        CommandId::Pivot => "Pivot",
        #[cfg(feature = "banking")]
        CommandId::RateProfile => "Rate profile",
        CommandId::ToggleChart => "Chart",
        CommandId::SendToReport => "Send to report",
        CommandId::ToggleAnalytics => "Analytics",
        CommandId::QuickAnalytics => "Quick Analytics",
        CommandId::Dashboard => "Dashboard",
        CommandId::ModelSetup => "Set up the model",
        CommandId::ModelLinks => "Links",
        CommandId::ModelKeyCheck => "Key check",
        CommandId::ModelCalendar => "Calendar",
        CommandId::ModelAsOf => "As-of date",
        CommandId::ModelMeasures => "Measures",
        other => cmds::command(other).map(|c| c.title).unwrap_or(""),
    }
}

/// One line of the search results.
struct Item {
    /// A command, or `None` for a column, a field of another table or a measure.
    id: Option<CommandId>,
    column: Option<String>,
    /// v6 M2: a field of another open table (its tab id and column), or a measure (by name).
    field: Option<(u64, String)>,
    measure: Option<String>,
    /// v6 M2: the grey words on the right (a measure's folder and kind, a field's table), when nothing greys the row.
    note: Option<String>,
    label: String,
    words: String,
    group: &'static str,
    reason: Option<&'static str>,
    /// The whole reason, when the short one is not all of it (a chart tab names its source tab): the hover and the status line.
    full_reason: Option<String>,
    recent: Option<usize>,
}

const PROJECT_KEYS: [(CommandId, egui::Modifiers, egui::Key); 5] = [
    (CommandId::ProjectSaveAs, egui::Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: true }, egui::Key::S),
    (CommandId::ProjectSave, egui::Modifiers::COMMAND, egui::Key::S),
    (CommandId::ProjectNew, egui::Modifiers::COMMAND, egui::Key::N),
    (CommandId::ProjectOpen, egui::Modifiers::COMMAND, egui::Key::O),
    (CommandId::Quit, egui::Modifiers::COMMAND, egui::Key::Q),
];

impl MicroParquetApp {
    pub(crate) fn command_state(&self) -> cmds::CommandState {
        let tab = self.tabs.get(self.active_tab);
        cmds::CommandState {
            tabs: self.tabs.len(),
            result_tab: tab.is_some_and(|t| is_result_source(&t.source) && !self.chart_tabs.contains_key(&t.id)),
            can_undo: tab.is_some_and(|t| t.history.can_undo()),
            can_redo: tab.is_some_and(|t| t.history.can_redo()),
            project: self.project.active,
            chart_tab: self.active_is_chart_tab(),
        }
    }

    /// The whole text of a short reason: on a chart tab the note of the steps panel, which names the source tab.
    fn full_reason_of(&self, short: &'static str) -> String {
        if short == cmds::CHART_TAB_STEP_REASON {
            if let Some(note) = self.chart_tab_steps_note() {
                return note;
            }
        }
        short.to_string()
    }

    /// Why a command cannot run now (shown greyed in the search and the menus).
    pub(crate) fn command_unavailable(&self, id: CommandId) -> Option<String> {
        if self.shell6.mode.is_read_only() {
            let is_mutating = matches!(
                id,
                CommandId::ProjectSave
                    | CommandId::ProjectSaveAs
                    | CommandId::ProjectNextMonth
                    | CommandId::Undo
                    | CommandId::Redo
                    | CommandId::Filter
                    | CommandId::Sort
                    | CommandId::Columns
                    | CommandId::CalcColumn
                    | CommandId::Pivot
                    | CommandId::Conditional
                    | CommandId::Normaliser
                    | CommandId::SplitDate
                    | CommandId::CleanBreaks
                    | CommandId::JoinTabs
                    | CommandId::LoadMacro
                    | CommandId::LoadMacroNewTab
                    | CommandId::Stack
                    | CommandId::ModelSetup
                    | CommandId::ModelLinks
                    | CommandId::ModelCalendar
                    | CommandId::ModelAsOf
                    | CommandId::ModelMeasures
                    | CommandId::SaveMacro
                    | CommandId::ColumnsTypes
                    | CommandId::TextToNumber
                    | CommandId::Round
                    | CommandId::TrimClean
                    | CommandId::Uppercase
                    | CommandId::CheckTotal
                    | CommandId::AppendTabs
            ) || micro_parquet::commands::adds_step_to_active_tab(id);
            if is_mutating {
                return Some("Viewer mode is read-only. Switch to Author mode to edit or save.".to_string());
            }
        }
        // a tab of a project that did not open has no rows: nothing to export, copy or script
        #[cfg(feature = "banking")]
        let is_export_or_macro = matches!(
            id,
            CommandId::ExportParquet | CommandId::ExportCsv | CommandId::ExportXlsx | CommandId::ExportCl1 | CommandId::ExportPdf | CommandId::ExportSplit | CommandId::CopyTable | CommandId::PythonExport | CommandId::SaveMacro
        );
        #[cfg(not(feature = "banking"))]
        let is_export_or_macro = matches!(
            id,
            CommandId::ExportParquet | CommandId::ExportCsv | CommandId::ExportXlsx | CommandId::ExportPdf | CommandId::ExportSplit | CommandId::CopyTable | CommandId::PythonExport | CommandId::SaveMacro
        );
        if self.active_is_unavailable() && is_export_or_macro {
            return Some("This tab could not be opened, so it has nothing to export. Its reason is in the main area.".to_string());
        }
        if id == CommandId::ColumnsTypes && !self.tabs.get(self.active_tab).is_some_and(|t| matches!(t.source, TabSource::SingleFile { .. })) {
            return Some("Columns & types works on a tab read from one CSV or Parquet file.".to_string());
        }
        if matches!(id, CommandId::TextToNumber | CommandId::TrimClean | CommandId::Uppercase | CommandId::CheckTotal | CommandId::FillDown) && self.tabs.get(self.active_tab).is_some() {
            if let Some(why) = self.column_step_block(id) {
                return Some(why);
            }
        }
        // Q3b: in the new shell "Chart this result" also charts a plain table (as a new visual)
        if id == CommandId::ChartThis && self.use_shell6_rail && !self.active_is_result_tab() {
            return if self.shell6.mode.is_read_only() { Some(crate::ui::v6::visuals::words::READ_ONLY.to_string()) } else if self.table_to_start_from().is_none() { Some(crate::ui::v6::visuals::words::NEED_TABLE.to_string()) } else { None };
        }
        if id == CommandId::ExportTabPptx && !(self.active_is_chart_tab() || self.tab_is_pivot(self.active_tab)) {
            return Some("Open a chart tab or a pivot tab first: the slide shows that one. A plain table goes to PowerPoint from the Dashboard view.".to_string());
        }
        cmds::command(id).and_then(|c| cmds::unavailable_reason(c, self.command_state())).map(|r| self.full_reason_of(r))
    }

    /// A menu or toolbar item for a command: disabled with the reason when it cannot run.
    pub(crate) fn command_menu_item(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, id: CommandId) {
        let Some(c) = cmds::command(id) else {
            return;
        };
        self.command_menu_item_titled(ui, ctx, id, c.title);
    }

    /// A menu item that runs a command under a shorter name than its title in the Ctrl+K search.
    pub(crate) fn command_menu_item_titled(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, id: CommandId, title: &str) {
        let reason = self.command_unavailable(id);
        let mut item = egui::Button::new(format!("{}  {}", command_icon(id), title));
        if let Some((_, modifiers, key)) = PROJECT_KEYS.iter().find(|k| k.0 == id) {
            item = item.shortcut_text(ui.ctx().format_shortcut(&egui::KeyboardShortcut::new(*modifiers, *key)));
        }
        let resp = ui.add_enabled(reason.is_none(), item);
        let resp = match reason {
            Some(r) => resp.on_disabled_hover_text(r),
            None => resp,
        };
        if resp.clicked() {
            ui.close();
            self.run_command(ctx, id);
        }
    }

    /// Runs a command and remembers it as recently used.
    pub(crate) fn run_command(&mut self, ctx: &egui::Context, id: CommandId) {
        // a command of one view takes the window there first; if it still cannot run, the owner is back where they were
        let before = self.ws.view;
        self.enter_home_view(id);
        if let Some(why) = self.command_unavailable(id) {
            self.switch_view(before);
            self.status_message = why.to_string();
            return;
        }
        cmds::note_used(&mut self.recent_commands, id, 12);
        let _ = std::fs::write(self.paths.root_dir.join("recent_commands.txt"), cmds::recent_to_text(&self.recent_commands));
        // v6 S1: a command that changes a logged setting (units, decimals) writes its step-log line
        let settings_before = self.logged_settings();
        self.run_command_inner(ctx, id);
        self.log_settings_changes(settings_before);
    }

    fn run_command_inner(&mut self, ctx: &egui::Context, id: CommandId) {
        match id {
            CommandId::OpenFile => self.initiate_file_open(false),
            CommandId::DirectConvert => self.initiate_file_open(true),
            CommandId::Batch => self.batch_modal.open = true,
            CommandId::Stack => self.active_tool = ActiveToolModal::StackFiles,
            CommandId::SaveMacro => self.active_tool = ActiveToolModal::SaveMacro,
            CommandId::LoadMacro => self.load_and_apply_macro_interactive(false),
            CommandId::LoadMacroNewTab => self.load_and_apply_macro_interactive(true),
            CommandId::PythonExport => self.prepare_python_preview_for_active_tab(),
            CommandId::StepEditor => self.open_step_log_editor(),
            CommandId::SqlEditor => self.open_sql_editor(),
            CommandId::PythonEditor => self.open_python_editor(),
            CommandId::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            CommandId::ProjectNew | CommandId::ProjectOpen | CommandId::ProjectRecent | CommandId::ProjectSave | CommandId::ProjectSaveAs | CommandId::ProjectClose | CommandId::ProjectNextMonth => self.run_project_command(id),
            CommandId::Undo => self.undo_or_redo(false),
            CommandId::Redo => self.undo_or_redo(true),
            CommandId::Filter => self.open_filter_editor_default(),
            CommandId::Sort => self.open_sort_editor(None),
            CommandId::Columns => {
                self.init_tool_defaults_from_active_tab();
                self.active_tool = ActiveToolModal::ManageColumns;
            }
            CommandId::CalcColumn => self.open_data_tool(CommandId::CalcColumn),
            // v6: a pivot is made and built on the Pivots page, never in the Classic layout's dialog
            CommandId::Pivot if self.use_shell6_rail => {
                self.new_pivot();
            }
            CommandId::Pivot => {
                self.init_tool_defaults_from_active_tab();
                self.open_pivot_builder(None, false);
                self.active_tool = ActiveToolModal::PivotBuilder;
            }
            CommandId::Conditional => self.open_conditional(),
            CommandId::Normaliser => self.active_tool = ActiveToolModal::NormalizeEntity,
            CommandId::SplitDate => {
                let inspected = self.selected_column.clone().filter(|c| {
                    self.tabs.get(self.active_tab).and_then(|t| t.cached_slice.column(c).ok()).is_some_and(|s| micro_parquet::dates::is_date_type(s.dtype()))
                });
                self.open_split_date(inspected);
            }
            CommandId::CleanBreaks => {
                self.clean_breaks = CleanBreaksState::default();
                self.active_tool = ActiveToolModal::CleanLineBreaks;
            }
            CommandId::JoinTabs => self.open_join(),
            CommandId::SplitTables => self.open_split_tables(),
            CommandId::ColumnsTypes => self.open_schema_modal_for_active_tab(),
            CommandId::TextToNumber => self.text_to_number_selected(),
            CommandId::Round => self.open_round_menu(),
            CommandId::TrimClean | CommandId::Uppercase | CommandId::CheckTotal => self.column_step_selected(id),
            CommandId::RemoveBlankRows => self.push_step_to_active_tab(TransformStep::RemoveBlankRows {}, false),
            CommandId::RemoveDuplicates => self.push_step_to_active_tab(TransformStep::RemoveDuplicateRows { columns: Vec::new() }, false),
            CommandId::PromoteHeaders => self.push_step_to_active_tab(TransformStep::PromoteHeaders {}, false),
            CommandId::FillDown => self.fill_down_selected(),
            CommandId::DetectTypes => self.detect_types(),
            CommandId::AppendTabs
            | CommandId::KeepTopRows
            | CommandId::KeepBottomRows
            | CommandId::KeepRowRange
            | CommandId::Unpivot
            | CommandId::SplitColumn
            | CommandId::BinColumn
            | CommandId::IndexColumn
            | CommandId::DuplicateColumn
            | CommandId::WindowColumn => self.open_data_tool(id),
            CommandId::RefreshData => self.refresh_data(),
            CommandId::Parameters => self.open_parameters(),
            CommandId::ToggleQuality => self.shell6.data.view.quality ^= true,
            CommandId::ToggleDistribution => self.shell6.data.view.distribution ^= true,
            CommandId::ToggleFormulaBar => self.shell6.data.view.formula_bar ^= true,
            CommandId::CopyTable => self.copy_table_to_clipboard(ctx),
            #[cfg(feature = "banking")]
            CommandId::GapLadder => self.open_gap_ladder(),
            #[cfg(feature = "banking")]
            CommandId::IrrbbLadder => self.open_cf_ladder(),
            #[cfg(feature = "banking")]
            CommandId::IrrbbSix => self.open_irrbb(),
            #[cfg(feature = "banking")]
            CommandId::BehaviourProfile => self.open_behaviour_profile(),
            #[cfg(feature = "banking")]
            CommandId::Buckets => {
                self.buckets.presets = CustomBucketDef::load_all_presets(&self.paths.buckets_file);
                self.active_tool = ActiveToolModal::MaturityBucket;
            }
            #[cfg(feature = "banking")]
            CommandId::RateProfile => {
                self.rate_band.presets = RateBandDef::load_all_presets(&self.paths.rate_bands_file());
                self.active_tool = ActiveToolModal::RateBand;
            }
            #[cfg(feature = "banking")]
            CommandId::RateShock => {
                self.shock.reload_beta_files();
                self.active_tool = ActiveToolModal::RateShockSim;
            }
            #[cfg(feature = "banking")]
            CommandId::Duration => self.active_tool = ActiveToolModal::DurationAnalysis,
            #[cfg(feature = "banking")]
            CommandId::Ftp => {
                self.ftp.reload_store();
                self.ftp.choose_default_source();
                self.active_tool = ActiveToolModal::FtpCurveMap;
            }
            #[cfg(feature = "banking")]
            CommandId::YieldCurves => self.open_yield_curves(),
            #[cfg(feature = "banking")]
            CommandId::Provision => self.active_tool = ActiveToolModal::LoanProvision,
            #[cfg(feature = "banking")]
            CommandId::ClassifyOverdue => self.open_classify_overdue(),
            #[cfg(feature = "banking")]
            CommandId::Cl1Summary => self.open_cl1_summary(),
            #[cfg(feature = "banking")]
            CommandId::IfrsEcl => self.open_ifrs9(),
            #[cfg(feature = "banking")]
            CommandId::Liquidity => self.open_liquidity(),
            #[cfg(feature = "banking")]
            CommandId::ExportCl1 => self.export_cl1_excel(),
            #[cfg(feature = "banking")]
            CommandId::Limits => self.active_tool = ActiveToolModal::LoanLimitUtil,
            #[cfg(feature = "banking")]
            CommandId::Reconcile => self.open_reconcile(),
            #[cfg(feature = "banking")]
            CommandId::ClMigration => self.open_cl_migration(),
            #[cfg(feature = "banking")]
            CommandId::Audit => self.active_tool = ActiveToolModal::BankingAudit,
            CommandId::ExportParquet => self.run_guarded_export(GuardedExport::Parquet),
            CommandId::ExportCsv => self.run_guarded_export(GuardedExport::Csv),
            CommandId::ExportXlsx | CommandId::ExportPdf => {
                self.export.multi_pdf = id == CommandId::ExportPdf;
                self.export.multi_checks = vec![true; self.tabs.len()];
                self.active_tool = ActiveToolModal::MultiTabExport;
            }
            CommandId::ExportSplit => {
                self.init_tool_defaults_from_active_tab();
                self.active_tool = ActiveToolModal::SplitByColumn;
            }
            CommandId::ParquetArchive => self.parquet_dialect = ParquetDialect::ArchiveZstd,
            CommandId::ParquetSnappy => self.parquet_dialect = ParquetDialect::PowerBiSnappy,
            CommandId::ToggleTheme => {
                self.dark_mode = !self.dark_mode;
                theme::apply_ui_theme(ctx, self.dark_mode, self.ui_zoom);
            }
            CommandId::ZoomIn => self.zoom_in(ctx),
            CommandId::ZoomOut => self.zoom_out(ctx),
            CommandId::ZoomReset => self.zoom_reset(ctx),
            CommandId::ZoomSetDefault => {
                let z = self.ui_zoom;
                self.zoom_set_default(z);
            }
            CommandId::ScaleCrore => {
                self.num_format = NumberDisplayFormat::BdtCrore;
                self.refresh_chart_scales();
            }
            CommandId::ScaleLakh => {
                self.num_format = NumberDisplayFormat::BdtLakh;
                self.refresh_chart_scales();
            }
            CommandId::ScaleMillion => {
                self.num_format = NumberDisplayFormat::BdtMillion;
                self.refresh_chart_scales();
            }
            CommandId::ScaleThousand => {
                self.num_format = NumberDisplayFormat::BdtThousand;
                self.refresh_chart_scales();
            }
            CommandId::ScaleBillion => {
                self.num_format = NumberDisplayFormat::BdtBillion;
                self.refresh_chart_scales();
            }
            CommandId::ScalePlain => {
                self.num_format = NumberDisplayFormat::StandardCommas;
                self.refresh_chart_scales();
            }
            CommandId::ScaleRaw => {
                self.num_format = NumberDisplayFormat::Raw;
                self.refresh_chart_scales();
            }
            CommandId::DecimalsUp => self.global_decimals = (self.global_decimals + 1).min(6),
            CommandId::DecimalsDown => self.global_decimals = self.global_decimals.saturating_sub(1),
            CommandId::TogglePanel => self.show_steps_sidebar = !self.show_steps_sidebar,
            CommandId::ToggleFilterBar => self.shell6.data.filter_bar = !self.shell6.data.filter_bar,
            CommandId::ToggleSources => self.shell6.data.sources = !self.shell6.data.sources,
            // U3: the Chart button opens the chart dialog (closes it when it is open); it no longer goes to the Data side panel
            CommandId::ToggleChart => self.toggle_chart_builder(),
            CommandId::ToggleSummary => self.show_summary_row = !self.show_summary_row,
            CommandId::SortLists => self.open_sort_lists(),
            CommandId::CalendarSettings => self.open_calendar_settings(),
            CommandId::HouseColours => self.open_house_colours(),
            CommandId::ChartNew => self.open_chart_gallery(),
            CommandId::ChartThis => self.chart_this_result(),
            CommandId::ChartOpenSaved => self.open_chart_open(),
            CommandId::ChartBook => self.open_chart_book(),
            CommandId::Dashboard => self.switch_view(micro_parquet::workspace::View::Dashboard),
            CommandId::ExportChartHtml => self.chart_export_html(),
            CommandId::ExportChartXlsx => self.chart_export_xlsx(),
            CommandId::ExportTabPptx => self.export_tab_pptx(),
            CommandId::SavedRuns => self.open_saved_runs(),
            CommandId::Packs => self.open_packs(),
            #[cfg(feature = "banking")]
            CommandId::Mudaraba => self.open_mudaraba(),
            CommandId::DqScorecard => self.open_dq(),
            CommandId::MomVariance => self.open_mom(),
            CommandId::TopMovers => self.open_movers(),
            CommandId::About => self.open_settings(Some(micro_parquet::workspace::SettingsSection::About)),
            CommandId::Settings => self.open_settings(None),
            CommandId::GoHome => self.activate_panel6(Panel6::Home),
            CommandId::GoData => self.activate_panel6(Panel6::Data),
            CommandId::GoModel => self.activate_panel6(Panel6::Model),
            CommandId::GoMeasures => self.activate_panel6(Panel6::Measures),
            CommandId::GoPivots => self.activate_panel6(Panel6::Pivots),
            CommandId::GoVisuals => self.activate_panel6(Panel6::Visuals),
            CommandId::GoKpis => self.activate_panel6(Panel6::Kpis),
            CommandId::GoDashboard => self.activate_panel6(Panel6::DashboardStudio),
            CommandId::GoReport => self.activate_panel6(Panel6::ReportStudio),
            CommandId::GoSlides => self.activate_panel6(Panel6::Slides),
            CommandId::ImportPdf => self.open_pdf_wizard(),
            CommandId::AutoExplore => {
                self.explore_tab(self.table_to_explore().unwrap_or(self.active_tab));
                self.activate_panel6(Panel6::DashboardStudio);
            }
            CommandId::WhatsNew => self.shell6.whats_new_open = true,
            CommandId::SendToReport => self.send_to_report(),
            CommandId::ToggleAnalytics => self.toggle_analytics(),
            CommandId::QuickAnalytics => self.open_quick_analytics(),
            CommandId::ModelSetup => self.open_model_flow(None),
            CommandId::ModelLinks => self.open_model_flow(Some(micro_parquet::workspace::ModelStep::Links)),
            CommandId::ModelKeyCheck => self.open_model_flow(Some(micro_parquet::workspace::ModelStep::KeyCheck)),
            CommandId::ModelCalendar => self.open_model_flow(Some(micro_parquet::workspace::ModelStep::Calendar)),
            CommandId::ModelAsOf => self.open_model_flow(Some(micro_parquet::workspace::ModelStep::AsOf)),
            CommandId::ModelMeasures => self.open_model_flow(Some(micro_parquet::workspace::ModelStep::Measures)),
        }
    }

    /// Opens the search overlay with an empty query.
    pub(crate) fn open_command_palette(&mut self) {
        self.command_open = true;
        self.command_query.clear();
        self.command_cursor = 0;
        self.command_focus = true;
        // (a click that opens it must not count as a click outside in the same frame)
        self.command_opened_pass = u64::MAX;
    }

    /// Ctrl+K opens or closes the search.
    /// The Projects menu's keys (v6 T5): New, Open, Save, Save as, Quit.
    pub(crate) fn handle_project_shortcuts(&mut self, ctx: &egui::Context) {
        if self.active_tool != ActiveToolModal::None || self.command_open {
            return;
        }
        // Save as first: a plain Ctrl+S would take Ctrl+Shift+S too
        for (id, modifiers, key) in PROJECT_KEYS {
            if ctx.input_mut(|i| i.consume_key(modifiers, key)) {
                self.run_command(ctx, id);
            }
        }
    }

    pub(crate) fn handle_palette_shortcut(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K)) {
            if self.command_open {
                self.command_open = false;
            } else {
                self.open_command_palette();
            }
        }
    }

    /// The commands the search lists (tests: R6 checks none is lost with the old menus).
    #[cfg(test)]
    pub(crate) fn palette_command_ids(&self) -> Vec<micro_parquet::commands::CommandId> {
        self.palette_items().iter().filter_map(|i| i.id).collect()
    }

    /// v6 M2: every row the search lists, as (group, label) (tests).
    #[cfg(test)]
    pub(crate) fn palette_rows(&self) -> Vec<(String, String)> {
        self.palette_items().into_iter().map(|i| (i.group.to_string(), i.label)).collect()
    }

    fn palette_items(&self) -> Vec<Item> {
        let state = self.command_state();
        let mut items: Vec<Item> = cmds::COMMANDS
            .iter()
            .map(|c| Item {
                id: Some(c.id),
                column: None,
                field: None,
                measure: None,
                note: None,
                label: c.title.to_string(),
                words: format!("{} {} {}", c.words, c.group.label(), micro_parquet::workspace::workflow_of(c.id)),
                group: micro_parquet::workspace::workflow_of(c.id),
                reason: cmds::unavailable_reason(c, state),
                full_reason: cmds::unavailable_reason(c, state).map(|r| self.full_reason_of(r)),
                recent: self.recent_commands.iter().position(|r| *r == c.id),
            })
            .collect();
        if let Some(tab) = self.tabs.get(self.active_tab) {
            for name in tab.available_columns() {
                items.push(Item {
                    id: None,
                    label: format!("Column: {}", name),
                    words: "column field inspector statistics".to_string(),
                    group: "Column",
                    reason: None,
                    full_reason: None,
                    recent: None,
                    column: Some(name),
                    field: None,
                    measure: None,
                    note: None,
                });
            }
        }
        // v6 M2: the fields of the other open tables, and every measure
        for (i, tab) in self.tabs.iter().enumerate() {
            if i == self.active_tab || self.chart_tabs.contains_key(&tab.id) {
                continue;
            }
            for name in tab.available_columns() {
                items.push(Item {
                    id: None,
                    column: None,
                    label: format!("{} \u{b7} {}", tab.title, name),
                    words: format!("field column {}", tab.title),
                    group: crate::ui::v6::words::PALETTE_FIELD,
                    reason: None,
                    full_reason: None,
                    recent: None,
                    field: Some((tab.id, name)),
                    measure: None,
                    note: Some(tab.title.clone()),
                });
            }
        }
        for e in self.project.model.measure_list() {
            let folder = if e.folder().is_empty() { String::new() } else { format!("{} \u{b7} ", e.folder()) };
            items.push(Item {
                id: None,
                column: None,
                label: e.name.clone(),
                words: format!("measure {} {} {}", e.folder(), e.kind.word(), e.source.label()),
                group: crate::ui::v6::words::PALETTE_MEASURE,
                reason: None,
                full_reason: None,
                recent: None,
                field: None,
                note: Some(format!("{}{}", folder, e.kind.word())),
                measure: Some(e.name),
            });
        }
        items
    }

    /// The Ctrl+K search: type to find an action or a column, Up / Down to move, Enter to run,
    /// Esc to close. Actions that cannot run now are listed greyed with the reason.
    pub(crate) fn render_command_palette(&mut self, ctx: &egui::Context) {
        if !self.command_open {
            return;
        }
        let items = self.palette_items();
        let entries: Vec<cmds::Entry> = items
            .iter()
            .map(|i| cmds::Entry { label: &i.label, words: &i.words, recent: i.recent })
            .collect();
        let mut results: Vec<usize> = cmds::rank(&self.command_query, &entries);
        // With nothing typed: the recently used first, then the actions in menu order.
        results.truncate(if self.command_query.trim().is_empty() { usize::MAX } else { 60 });

        let (down, up, enter, esc) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
            )
        });
        if down && !results.is_empty() {
            self.command_cursor = (self.command_cursor + 1).min(results.len() - 1);
        }
        if up {
            self.command_cursor = self.command_cursor.saturating_sub(1);
        }
        self.command_cursor = self.command_cursor.min(results.len().saturating_sub(1));

        let mut run: Option<usize> = None;
        if enter {
            run = results.get(self.command_cursor).copied();
        }
        let mut close = esc;
        // the frame it opened in: a click that was meant to open it is not "outside"
        let pass = ctx.cumulative_pass_nr();
        if self.command_opened_pass == u64::MAX {
            self.command_opened_pass = pass;
        }
        let c = crate::ui::v6::shell_colours(self.dark_mode);
        let screen = ctx.content_rect();
        // the scrim (--scrim): a plain tint over the whole window, as in the prototype (no blur in egui)
        ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("command_palette_scrim"))).rect_filled(screen, 0.0, theme::search_scrim(self.dark_mode));
        let width = theme::SEARCH_W.min(screen.width() - 2.0 * theme::SEARCH_SCRIM_PAD);
        let area = egui::Area::new(egui::Id::unique("command_palette"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(screen.center().x - width / 2.0, screen.top() + screen.height() * theme::SEARCH_TOP_VH))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(c.surface)
                    .stroke(theme::line(c.border))
                    .corner_radius(egui::epaint::CornerRadiusF32::same(theme::SEARCH_RADIUS))
                    .shadow(theme::palette_shadow())
                    .show(ui, |ui| {
                        ui.set_width(theme::framed_inner_w(width, 0.0));
                        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
                        // header row: the search icon, the box, the ESC key
                        egui::Frame::NONE.inner_margin(theme::SEARCH_HEAD_MARGIN).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = theme::SEARCH_HEAD_GAP;
                                ui.label(egui::RichText::new(theme::ph::MAGNIFYING_GLASS).size(theme::SEARCH_ICON).color(c.accent));
                                let esc_w = theme::SEARCH_KEY_W;
                                let edit = ui.add(
                                    egui::TextEdit::singleline(&mut self.command_query)
                                        .hint_text(egui::RichText::new(crate::ui::v6::words::PALETTE_HINT).size(theme::SEARCH_INPUT).color(c.muted))
                                        .font(egui::FontId::proportional(theme::SEARCH_INPUT))
                                        .frame(egui::Frame::NONE)
                                        .desired_width((ui.available_width() - esc_w - 2.0 * theme::SEARCH_HEAD_GAP).max(theme::SEARCH_INPUT_MIN_W)),
                                );
                                if self.command_focus {
                                    edit.request_focus();
                                    self.command_focus = false;
                                }
                                if edit.changed() {
                                    self.command_cursor = 0;
                                }
                                egui::Frame::NONE
                                    .fill(c.elevated)
                                    .stroke(theme::line(c.border))
                                    .corner_radius(egui::epaint::CornerRadiusF32::same(theme::SEARCH_KEY_RADIUS))
                                    .inner_margin(theme::SEARCH_KEY_MARGIN)
                                    .show(ui, |ui| {
                                        ui.label(theme::mono("ESC").size(theme::SEARCH_KEY_TEXT).color(c.muted));
                                    });
                            });
                        });
                        let sep = ui.max_rect().left()..=ui.max_rect().right();
                        ui.painter().hline(sep, ui.cursor().top(), theme::line(c.border));
                        // the list
                        egui::Frame::NONE.inner_margin(theme::SEARCH_LIST_PAD).show(ui, |ui| {
                            egui::ScrollArea::vertical().max_height(theme::SEARCH_LIST_MAX_H).auto_shrink([false, true]).show(ui, |ui| {
                                if results.is_empty() {
                                    ui.add_space(theme::SEARCH_EMPTY_PAD);
                                    ui.vertical_centered(|ui| {
                                        ui.label(egui::RichText::new(format!("No matching commands for \"{}\"", self.command_query)).size(theme::SEARCH_LABEL).color(c.muted));
                                    });
                                    ui.add_space(theme::SEARCH_EMPTY_PAD);
                                }
                                for (row, idx) in results.iter().enumerate() {
                                    let it = &items[*idx];
                                    let on_cursor = row == self.command_cursor;
                                    let row_w = ui.available_width();
                                    let dim = it.reason.is_some();
                                    let text_col = if dim { c.muted } else { c.text };
                                    let group = ui.painter().layout_no_wrap(it.group.to_uppercase(), egui::FontId::new(theme::SEARCH_GROUP, theme::family_semibold()), c.accent);
                                    let gw = group.size().x;
                                    let label = ui.painter().layout_no_wrap(it.label.clone(), egui::FontId::new(theme::SEARCH_LABEL, theme::family_medium()), text_col);
                                    let label_w = label.size().x;
                                    let name_x = theme::SEARCH_ROW_PAD_X + gw + theme::SEARCH_GROUP_GAP;
                                    // the reason, in the prototype's hint place on the right when it fits beside the name; when it does not it
                                    // wraps under the name (the whole reason stays readable, as Phase 8 W6 asked)
                                    let hint_text: Option<String> = it.reason.map(str::to_string).or_else(|| it.note.clone());
                                    let hint = hint_text.as_ref().map(|why| ui.painter().layout_no_wrap(why.clone(), egui::FontId::proportional(theme::SEARCH_HINT), c.muted));
                                    let hint_fits = hint.as_ref().is_some_and(|h| row_w - theme::SEARCH_ROW_PAD_X - h.size().x > name_x + label_w + theme::SEARCH_GROUP_GAP);
                                    let wrapped = match (&hint, hint_fits) {
                                        (Some(_), false) => hint_text.as_ref().map(|why| ui.painter().layout(why.clone(), egui::FontId::proportional(theme::SEARCH_HINT), c.muted, (row_w - name_x - theme::SEARCH_ROW_PAD_X).max(theme::SEARCH_INPUT_MIN_W))),
                                        _ => None,
                                    };
                                    let row_h = theme::SEARCH_ROW_H + wrapped.as_ref().map_or(0.0, |g| g.size().y);
                                    let (rect, r) = ui.allocate_exact_size(egui::vec2(row_w, row_h), egui::Sense::click());
                                    if on_cursor || r.hovered() {
                                        ui.painter().rect_filled(rect, theme::SEARCH_ROW_RADIUS, c.hover);
                                    }
                                    let x = rect.left() + theme::SEARCH_ROW_PAD_X;
                                    let line_y = rect.top() + theme::SEARCH_ROW_H / 2.0;
                                    ui.painter().galley(egui::pos2(x, line_y - group.size().y / 2.0), group, c.accent);
                                    ui.painter().galley(egui::pos2(rect.left() + name_x, line_y - label.size().y / 2.0), label, text_col);
                                    match (hint, wrapped) {
                                        (Some(h), None) => {
                                            let hx = rect.right() - theme::SEARCH_ROW_PAD_X - h.size().x;
                                            ui.painter().galley(egui::pos2(hx, line_y - h.size().y / 2.0), h, c.muted);
                                        }
                                        (_, Some(g)) => {
                                            ui.painter().galley(egui::pos2(rect.left() + name_x, rect.top() + theme::SEARCH_ROW_H - theme::SEARCH_ROW_PAD_Y), g, c.muted);
                                        }
                                        _ => {}
                                    }
                                    let r = match &it.full_reason {
                                        Some(full) => r.on_hover_text(full),
                                        None => r,
                                    };
                                    if on_cursor && (down || up) {
                                        r.scroll_to_me(None);
                                    }
                                    if r.clicked() {
                                        run = Some(*idx);
                                    }
                                }
                            });
                        });
                    });
            });
        // a click anywhere else (the search box in the bar counts as inside: it toggles), or the
        // window losing focus, closes it
        let (pressed_at, focused) = ctx.input(|i| (if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }, i.focused));
        let outside = pressed_at.is_some_and(|p| !area.response.rect.contains(p) && !self.command_box_rect.contains(p));
        if (outside && self.command_opened_pass != pass) || !focused {
            close = true;
        }

        if let Some(idx) = run {
            let it = &items[idx];
            if let Some(why) = it.reason {
                self.status_message = it.full_reason.clone().unwrap_or_else(|| why.to_string());
            } else {
                close = true;
                match (&it.id, &it.column) {
                    (Some(id), _) => {
                        let id = *id;
                        self.command_open = false;
                        self.run_command(ctx, id);
                    }
                    (None, Some(col)) => {
                        let col = col.clone();
                        self.select_column(&col);
                    }
                    _ => {}
                }
                if let Some((tab_id, col)) = it.field.clone() {
                    self.open_palette_field(tab_id, &col);
                }
                if let Some(name) = it.measure.clone() {
                    self.open_palette_measure(&name);
                }
            }
        }
        if close {
            self.command_open = false;
        }
    }
}

/// True for a tab a tool made (gap ladder, IRRBB, MoM variance, …) rather than a file, a stack or a join.
pub fn is_result_source(s: &TabSource) -> bool {
    !matches!(s, TabSource::SingleFile { .. } | TabSource::VerticalStack { .. } | TabSource::JoinedTabs { .. })
}
