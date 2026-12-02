//! Names shared by every UI module, so each screen file starts with one `use` line.

pub use eframe::egui;
pub use egui_extras::{Column, TableBuilder};
pub use egui_plot::{Bar, BarChart, Plot};
pub use micro_parquet::batch::BatchReport;
pub use micro_parquet::engine::{
    adapt_schema_to_parquet, auto_detect_parquet_schema, auto_detect_smart_schema,
    auto_detect_smart_schema_with, blank_balance_notes, collect_masked_columns, compile_tab_lazy,
    detect_file_schema, ensure_pii_key_for, export_pii_key, hoist_clean_line_breaks, is_box_clean_step,
    import_pii_key, parse_failure_summary, pii_key_fingerprint, pii_key_path,
    preview_csv_raw, preview_csv_with, preview_parquet_raw, read_pii_key, source_masks_pii,
    source_parse_failures, source_row_check, stack_file_configs, take_pii_key_created_note,
    weighted_mixed_sign_notes,
};
pub use micro_parquet::exporters::{
    copy_table_text, PdfOptions, export_tabs_to_pdf, export_tabs_to_xlsx, format_df_for_clipboard, CopyKind,
};
pub use micro_parquet::macros::{
    generate_python_polars_code, load_macro_from_file, python_pii_refusal,
    python_untranslated_steps, save_macro_to_file,
};
pub use micro_parquet::models::{
    PivotAgg, PivotFilter, PivotLayout, PivotScale, PivotShowAs, PivotSortByValue, PivotSpec, PivotValue,
    column_name_tokens, format_metric_value, format_with_commas, resolved_scale, sort_marks, parquet_native_type,
    AggFunc, AggSpec, BatchDirection, BlankRule, BatchSchemaStrategy, ColDataType, ColumnFormatSpec, CondRule,
    CsvTextEncoding, CondOp, FilterCondition, FilterOp, GroupJoin, PivotFieldOrder, SortLevel, SummaryAgg,
    SummarySpec, IngestionConfig, MacroRecipe, MathOp, MetricFormatType, NumberDisplayFormat, ParquetDialect,
    ParseFailure, PiiMaskMode, PortablePaths, SignConvention, SplitExportFormat, SqlJoinKind, TabSource, TabState,
    TransformStep,
};
#[cfg(feature = "banking")]
pub use micro_parquet::models::{
    default_active_statuses, default_bd_ftp_curve, default_rate_max_pct, fmt_pct, parse_rate_edges,
    BucketRuleItem, CfTabInput, CustomBucketDef, FtpCurveMode, FtpInterpolation, FtpPoint, GapTabInput,
    IrrbbView, RateBandDef, RateBandMode,
};
pub use micro_parquet::sort_lists::SortOrder;
pub use micro_parquet::jobs::{JobKey, JobKind, JobQueue, Outcome};
pub use micro_parquet::tab_jobs::{
    check_schema_for_tab, check_text_columns, compute_step_counts, compute_tab_column_stats,
    compute_tab_summary, export_tabs_pdf_with, ColumnStatsRequest, stats_key, convert_csv_to_parquet, export_split, export_tab_csv, export_tab_parquet,
    export_tabs_pdf, export_tabs_xlsx, load_tab, refresh_tab, ExportTab, JobOutput, LoadRequest,
    LoadedTab, RefreshRequest, SchemaApplied, SchemaRequest, TabTextFindings, TextCheckRequest,
    TextCheckResult, StepCountsRequest, SummaryRequest, compute_pivot_preview, compute_pivot_values, FieldKind,
    PivotPreviewRequest, PivotValuesRequest, SqlCheckRequest, ChartRequest, PickerRequest,
};
pub use polars::datatypes::AnyValue;
pub use polars::prelude::DataFrame;
pub use std::collections::HashMap;
pub use std::path::{Path, PathBuf};

#[cfg(feature = "banking")]
pub use crate::ui::audit::AuditState;
pub use crate::ui::batch::BatchModalState;
#[cfg(feature = "banking")]
pub use crate::ui::behaviour_profile::BehaviourState;
#[cfg(feature = "banking")]
pub use crate::ui::buckets::BucketState;
pub use crate::ui::calc_column::CalcState;
#[cfg(feature = "banking")]
pub use crate::ui::cashflow_ladder::CfLadderState;
pub use crate::ui::chart::ChartState;
#[cfg(feature = "banking")]
pub use crate::ui::cl1_summary::Cl1State;
#[cfg(feature = "banking")]
pub use crate::ui::cl_migration::ClMigrationState;
#[cfg(feature = "banking")]
pub use crate::ui::classify_overdue::OverdueState;
pub use crate::ui::clean_breaks::CleanBreaksState;
pub use crate::ui::columns::ColumnsState;
pub use crate::ui::conditional::CondState;
#[cfg(feature = "banking")]
pub use crate::ui::curves::CurvesState;
pub use crate::ui::dq::DqState;
#[cfg(feature = "banking")]
pub use crate::ui::duration::DurationState;
pub use crate::ui::export::{ExportState, GuardedExport};
pub use crate::ui::filter::FilterState;
#[cfg(feature = "banking")]
pub use crate::ui::ftp::FtpState;
#[cfg(feature = "banking")]
pub use crate::ui::gap_ladder::GapState;
#[cfg(feature = "banking")]
pub use crate::ui::ifrs9::EclState;
#[cfg(feature = "banking")]
pub use crate::ui::irrbb::IrrbbState;
pub use crate::ui::jobs::PendingRefresh;
pub use crate::ui::join::JoinState;
#[cfg(feature = "banking")]
pub use crate::ui::limits::LimitState;
#[cfg(feature = "banking")]
pub use crate::ui::liquidity::LiqState;
pub use crate::ui::mom::MomState;
pub use crate::ui::movers::MoversState;
#[cfg(feature = "banking")]
pub use crate::ui::mudaraba::MudState;
pub use crate::ui::normaliser::NormState;
pub use crate::ui::packs::PacksState;
pub use crate::ui::pivot::PivotState;
pub use crate::ui::pivot_bar::PivotBarState;
pub use crate::ui::pivot_builder::PivotBuilderState;
#[cfg(feature = "banking")]
pub use crate::ui::provision::ProvisionState;
#[cfg(feature = "banking")]
pub use crate::ui::rate_band::RateBandState;
#[cfg(feature = "banking")]
pub use crate::ui::rate_shock::ShockState;
#[cfg(feature = "banking")]
pub use crate::ui::reconcile::ReconcileState;
pub use crate::ui::runs::RunsState;
pub use crate::ui::schema::PendingCsvModal;
pub use crate::ui::sort::SortState;
pub use crate::ui::sort_lists::SortListsState;
pub use crate::ui::stack::StackState;
pub use crate::ui::steps::{MacroState, RightTab};
pub use crate::ui::theme;
pub use crate::ui::value_picker::PickerPanel;
pub use crate::ui::ModalOutcome;
pub use crate::{ActiveToolModal, MicroParquetApp};
