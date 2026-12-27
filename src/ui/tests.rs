//! Tests of the app state the screens draw (Phase 3 fixes). The app is built without a window:
//! its job queue runs inline, so a submitted job's result is ready for the next `poll_jobs`.

use crate::ui::export::PendingExport;
use crate::ui::prelude::*;

/// The App zoom the screen tests run at (the default before the egui 0.38 upgrade set it to 100%).
pub(crate) const SCREEN_TEST_ZOOM: f32 = 1.05;

/// A fresh data folder under the system temp folder (one per test).
pub(crate) fn temp_root(name: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mp_ui_{}_{}_{}", name, std::process::id(), n));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("temp_scratch")).expect("test folder");
    dir
}

/// An app on a temporary data folder with an inline job queue.
pub(crate) fn test_app(name: &str) -> MicroParquetApp {
    let root = temp_root(name);
    let paths = PortablePaths {
        macros_dir: root.join("macros"),
        schemas_dir: root.join("schemas"),
        curves_dir: root.join("curves"),
        buckets_file: root.join("buckets.json"),
        temp_dir: root.join("temp_scratch"),
        root_dir: root,
    };
    let mut app = MicroParquetApp::new(paths, egui::Context::default());
    app.jobs = JobQueue::inline();
    // These screen tests were written for Crore figures; the edition default is tested in tests/r5_units.rs.
    app.num_format = NumberDisplayFormat::BdtCrore;
    // the screen tests were written at App 105%, the default before the egui 0.38 upgrade
    app.ui_zoom = SCREEN_TEST_ZOOM;
    // the screen tests were written with the side panel open (U2: the app starts with it folded)
    app.show_steps_sidebar = true;
    // R4: the plain-file balances are opted into by the tests that check them
    app.plain_time_scope = false;
    app.shell6.active_panel = crate::ui::shell6::panel_from_view(app.ws.view);
    app
}

/// The old pivot dialog on the active table. In the app a saved pivot's "Re-run with changes" opens it; new pivots are built on the Pivots page.
pub(crate) fn open_pivot_dialog(app: &mut MicroParquetApp) {
    app.init_tool_defaults_from_active_tab();
    app.open_pivot_builder(None, false);
    app.active_tool = ActiveToolModal::PivotBuilder;
}

fn failing(msg: &'static str) -> impl FnOnce(&micro_parquet::jobs::JobCtx) -> anyhow::Result<JobOutput> + Send {
    move |_| Err(anyhow::anyhow!(msg))
}

#[test]
fn inspector_failure_does_not_stop_a_pending_export() {
    let ctx = egui::Context::default();
    let mut app = test_app("fix1");
    app.export.pending = Some(PendingExport { token: 1, kind: GuardedExport::Csv, sidecar: None });
    app.jobs.submit(JobKey::tab(JobKind::Stats, 1), "Column statistics", false, failing("column 'Balance' not found"));
    app.poll_jobs(&ctx);
    assert!(app.export.pending.is_some(), "an inspector failure must not drop the export");
    assert!(!app.status_message.contains("Export stopped"), "{}", app.status_message);
    assert_eq!(app.status_message, "Column statistics failed: column 'Balance' not found");

    app.jobs.submit(JobKey::unique(JobKind::TextCheck), "Checking Text columns", true, failing("file is gone"));
    app.poll_jobs(&ctx);
    assert!(app.export.pending.is_none(), "a failed Text check stops the export");
    assert_eq!(app.status_message, "Export stopped: could not check the Text columns: file is gone");
}

#[test]
fn cancelled_text_check_drops_the_export_but_cancelled_stats_does_not() {
    let ctx = egui::Context::default();
    let mut app = test_app("fix1b");
    app.export.pending = Some(PendingExport { token: 1, kind: GuardedExport::Csv, sidecar: None });
    app.jobs.submit(JobKey::tab(JobKind::Stats, 1), "Column statistics", false, |_| {
        Err(micro_parquet::jobs::Cancelled.into())
    });
    app.poll_jobs(&ctx);
    assert!(app.export.pending.is_some());
    app.jobs.submit(JobKey::unique(JobKind::TextCheck), "Checking Text columns", true, |_| {
        Err(micro_parquet::jobs::Cancelled.into())
    });
    app.poll_jobs(&ctx);
    assert!(app.export.pending.is_none());
    assert_eq!(app.status_message, "Checking Text columns cancelled.");
}

// ------------------------------------------------------------------ helpers for tab tests

use polars::prelude::{NamedFrom, ParquetWriter, Series};

/// Writes `df` as a Parquet file in `dir` and returns it as a tab source.
pub(crate) fn parquet_source(dir: &Path, name: &str, mut df: DataFrame) -> TabSource {
    let p = dir.join(format!("{}.parquet", name));
    let f = std::fs::File::create(&p).expect("create parquet");
    ParquetWriter::new(f).finish(&mut df).expect("write parquet");
    TabSource::SingleFile { path: p, is_parquet: true, config: IngestionConfig::default() }
}

/// Branch / Amount (text, one value with "Dr") / Balance.
pub(crate) fn loans_frame() -> DataFrame {
    DataFrame::new(vec![
        Series::new("Branch".into(), &["DHK", "CTG", "SYL"]).into(),
        Series::new("Amount".into(), &["100", "200 Dr", "300"]).into(),
        Series::new("Balance".into(), &[10_000_000.0f64, 20_000_000.0, 30_000_000.0]).into(),
    ])
    .expect("frame")
}

/// Applies job results until none are left (each result may submit more inline jobs).
pub(crate) fn settle(app: &mut MicroParquetApp) {
    let ctx = egui::Context::default();
    for _ in 0..20 {
        if !app.jobs.any_busy() {
            return;
        }
        app.poll_jobs(&ctx);
    }
}

/// Opens a tab on `source` with `steps` and returns its index (it becomes active).
pub(crate) fn open_tab(app: &mut MicroParquetApp, source: TabSource, steps: Vec<TransformStep>) -> usize {
    app.create_tab_from_source("Loans".into(), source, steps, HashMap::new());
    settle(app);
    assert!(!app.tabs.is_empty(), "tab did not open: {}", app.status_message);
    app.active_tab
}

#[test]
fn unreadable_page_is_said_dimmed_and_marked_out_of_date() {
    let mut app = test_app("fix2");
    let src = parquet_source(&app.paths.root_dir.clone(), "loans", loans_frame());
    let idx = open_tab(&mut app, src, vec![]);
    assert_eq!(app.tabs[idx].cached_slice.height(), 3);
    assert!(app.tabs[idx].page_error.is_none());
    assert!(!app.tabs[idx].summary_cells.is_empty());
    assert!(app.tabs[idx].summary_error.is_none());

    // "200 Dr" cannot be read without a sign convention: the step builds, reading the rows fails.
    app.push_step_to_active_tab(TransformStep::ConvertToNumber { columns: vec!["Amount".into()] }, false);
    settle(&mut app);
    let tab = &app.tabs[idx];
    let err = tab.page_error.clone().expect("page error kept on the tab");
    assert!(err.contains("Amount"), "{}", err);
    assert_eq!(tab.cached_slice.height(), 3, "the last page stays on screen");
    // The summary job ran after the refresh, so the last message is its failure; both name the cause.
    assert!(app.status_message.contains("Dr/Cr"), "{}", app.status_message);

    // The summary job failed too: no old values, "—" with the reason on hover.
    assert!(tab.summary_cells.is_empty());
    let reason = tab.summary_error.clone().expect("summary error");
    assert!(reason.contains("Amount"), "{}", reason);
    let view = crate::ui::table::SummaryView { cells: &tab.summary_cells, overrides: &tab.summary, error: tab.summary_error.as_deref(), control_col: None };
    let (text, hover) = crate::ui::table::summary_band_text(&view, "Balance", true, None, NumberDisplayFormat::BdtCrore, 2);
    assert_eq!(text, "\u{2014}");
    assert!(hover.unwrap_or_default().starts_with("The summary row could not be computed:"));
    let (text, _) = crate::ui::table::summary_band_text(&view, "Balance", false, None, NumberDisplayFormat::BdtCrore, 2);
    assert_eq!(text, "", "a column without a summary stays empty");

    // Undo: the page reads again and the marks go.
    app.undo_steps();
    settle(&mut app);
    let tab = &app.tabs[idx];
    assert!(tab.page_error.is_none());
    assert!(tab.summary_error.is_none());
    assert!(!tab.summary_cells.is_empty());
}

#[test]
fn summary_result_for_another_pipeline_with_the_same_step_count_is_dropped() {
    use micro_parquet::summary::{SummaryCell, SummaryValue};
    use micro_parquet::tab_jobs::SummaryResult;
    let ctx = egui::Context::default();
    let mut app = test_app("fix3");
    let src = parquet_source(&app.paths.root_dir.clone(), "loans", loans_frame());
    let dhk = TransformStep::FilterRows { column: "Branch".into(), operator: FilterOp::Eq, value: "DHK".into(), keep_matching: true };
    let ctg = TransformStep::FilterRows { column: "Branch".into(), operator: FilterOp::Eq, value: "CTG".into(), keep_matching: true };
    let idx = open_tab(&mut app, src.clone(), vec![dhk.clone()]);
    let good = app.tabs[idx].summary_cells.clone();
    assert!(!good.is_empty());
    let tab_id = app.tabs[idx].id;
    let fake = vec![SummaryCell { column: "Balance".into(), agg: SummaryAgg::Sum, weight_col: None, value: Some(SummaryValue::Number(1.0)), note: None }];

    // one step either way, but a different filter value: dropped
    let stale = micro_parquet::steps_edit::pipeline_hash(&src, &[ctg]);
    let cells = fake.clone();
    app.jobs.submit(JobKey::tab(JobKind::Summary, tab_id), "Summary row", false, move |_| {
        Ok(JobOutput::Summary(Box::new(SummaryResult { tab_id, pipeline: stale, cells })))
    });
    app.poll_jobs(&ctx);
    assert_eq!(app.tabs[idx].summary_cells, good);

    // the same filter turned off: dropped too
    let mut off = vec![dhk.clone()];
    micro_parquet::steps_edit::toggle_skip(&mut off, 0);
    let stale = micro_parquet::steps_edit::pipeline_hash(&src, &off);
    let cells = fake.clone();
    app.jobs.submit(JobKey::tab(JobKind::Summary, tab_id), "Summary row", false, move |_| {
        Ok(JobOutput::Summary(Box::new(SummaryResult { tab_id, pipeline: stale, cells })))
    });
    app.poll_jobs(&ctx);
    assert_eq!(app.tabs[idx].summary_cells, good);

    // the current pipeline: applied
    let current = micro_parquet::steps_edit::pipeline_hash(&src, &[dhk]);
    let cells = fake.clone();
    app.jobs.submit(JobKey::tab(JobKind::Summary, tab_id), "Summary row", false, move |_| {
        Ok(JobOutput::Summary(Box::new(SummaryResult { tab_id, pipeline: current, cells })))
    });
    app.poll_jobs(&ctx);
    assert_eq!(app.tabs[idx].summary_cells, fake);
}

/// Tests that write output files or delete `.part` files take this lock (the list of unfinished
/// outputs is per process).
pub(crate) static FILE_OUTPUT_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn closing_during_an_export_asks_then_cancels_and_deletes_the_part_file() {
    use crate::ui::jobs::CloseDecision;
    let _guard = FILE_OUTPUT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app("fix5");
    app.jobs = JobQueue::new(|| {});
    let out = app.paths.root_dir.join("Loans.xlsx");
    let (started_tx, started_rx) = std::sync::mpsc::channel::<PathBuf>();
    let (release_tx, release_rx) = std::sync::mpsc::channel::<()>();
    // An export stuck in a write that cannot be interrupted (like an Excel workbook build).
    app.jobs.submit(JobKey::unique(JobKind::Export), "Export Loans.xlsx", true, move |_ctx| {
        let tmp = micro_parquet::jobs::TempOutput::new(&out);
        std::fs::write(tmp.path(), b"partial").map_err(anyhow::Error::from)?;
        let _ = started_tx.send(tmp.path().to_path_buf());
        let _ = release_rx.recv_timeout(std::time::Duration::from_secs(30));
        anyhow::bail!("stopped")
    });
    let part = started_rx.recv_timeout(std::time::Duration::from_secs(10)).expect("export started");
    assert!(part.exists() && part.to_string_lossy().ends_with(".part"));

    // First close: the question, nothing cancelled.
    assert_eq!(app.close_requested(), CloseDecision::Ask);
    assert!(app.quit_guard);
    assert!(app.export_running());
    assert!(part.exists());

    // "Cancel export and quit": jobs cancelled, the part file deleted, then exit.
    app.quit_guard = false;
    app.quit_confirmed = true;
    assert_eq!(app.close_requested(), CloseDecision::Exit);
    assert!(!part.exists(), "the .part file is deleted before the program ends");
    assert!(app.status_message.contains("1 unfinished output file(s) deleted"), "{}", app.status_message);
    assert!(!micro_parquet::jobs::part_files().contains(&part));
    let _ = release_tx.send(());
}

#[test]
fn a_part_file_that_cannot_be_deleted_is_recorded_for_the_next_start() {
    let _guard = FILE_OUTPUT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app("fixb");
    let out = app.paths.root_dir.join("Loans.xlsx");
    // A temporary output whose file cannot be deleted (a directory stands in for a file that
    // Windows still holds open).
    let tmp = micro_parquet::jobs::TempOutput::new(&out);
    std::fs::create_dir_all(tmp.path()).unwrap();
    std::fs::write(tmp.path().join("inner"), b"x").unwrap();
    let part = tmp.path().to_path_buf();

    let msg = app.shutdown_jobs();
    assert!(msg.contains("Could not delete now") && msg.contains("deleted at the next start"), "{msg}");
    assert!(msg.contains(".part"), "the path is named: {msg}");
    let list = std::fs::read_to_string(app.paths.root_dir.join(micro_parquet::jobs::PENDING_PARTS_FILE)).unwrap();
    assert_eq!(list.trim(), part.display().to_string());

    // the lock goes away; the next start's sweep deletes it
    std::fs::remove_dir_all(&part).unwrap();
    std::fs::write(&part, b"partial").unwrap();
    let rep = micro_parquet::jobs::sweep_pending_parts(&app.paths.root_dir);
    assert_eq!(rep.deleted, 1);
    assert!(!part.exists());
    drop(tmp);
}

#[test]
fn closing_without_an_export_does_not_ask() {
    use crate::ui::jobs::CloseDecision;
    let _guard = FILE_OUTPUT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut app = test_app("fix5b");
    app.jobs = JobQueue::new(|| {});
    let (started_tx, started_rx) = std::sync::mpsc::channel::<()>();
    // A refresh that stops at its next safe point.
    app.jobs.submit(JobKey::tab(JobKind::Refresh, 1), "Refreshing view", false, move |ctx| {
        let _ = started_tx.send(());
        loop {
            ctx.check()?;
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    });
    started_rx.recv_timeout(std::time::Duration::from_secs(10)).expect("job started");
    assert!(!app.export_running());
    assert_eq!(app.close_requested(), CloseDecision::Exit);
    assert!(!app.quit_guard);
    assert!(app.jobs.wait_idle(std::time::Duration::from_millis(10)), "the job stopped");
}

#[test]
fn row_counts_are_recounted_when_the_file_changes_under_the_same_steps() {
    let mut app = test_app("fix6");
    let root = app.paths.root_dir.clone();
    let src = parquet_source(&root, "loans", loans_frame());
    let idx = open_tab(&mut app, src.clone(), vec![]);
    app.push_step_to_active_tab(TransformStep::FilterRows { column: "Branch".into(), operator: FilterOp::NotEq, value: "SYL".into(), keep_matching: true }, false);
    settle(&mut app);
    assert_eq!(app.tabs[idx].step_counts, vec![Some(3), Some(2)]);
    // The file is replaced by one with five rows; the steps are the same.
    std::thread::sleep(std::time::Duration::from_millis(20));
    let five = DataFrame::new(vec![
        Series::new("Branch".into(), &["DHK", "CTG", "SYL", "DHK", "KHL"]).into(),
        Series::new("Amount".into(), &["1", "2", "3", "4", "5"]).into(),
        Series::new("Balance".into(), &[1.0f64, 2.0, 3.0, 4.0, 5.0]).into(),
    ])
    .expect("frame");
    parquet_source(&root, "loans", five);
    app.refresh_tab_at(idx, false, None);
    settle(&mut app);
    assert_eq!(app.tabs[idx].step_counts, vec![Some(5), Some(4)], "no count of the old file is kept");
}

#[test]
fn undo_and_redo_restore_steps_control_column_summary_and_formats_together() {
    let mut app = test_app("fix7");
    let df = DataFrame::new(vec![
        Series::new("Branch".into(), &["DHK", "CTG", "DHK"]).into(),
        Series::new("Balance".into(), &[10.0f64, 20.0, 30.0]).into(),
        Series::new("Limit".into(), &[100.0f64, 200.0, 300.0]).into(),
    ])
    .expect("frame");
    let src = parquet_source(&app.paths.root_dir.clone(), "loans", df);
    let idx = open_tab(&mut app, src, vec![]);
    assert_eq!(app.tabs[idx].control_col.as_deref(), Some("Balance"));

    // 1: control column; 2: a summary choice; 3: a pivot step that brings its formats
    assert!(app.set_control_column(Some("Limit".into())));
    settle(&mut app);
    app.set_summary("Balance", SummarySpec { agg: SummaryAgg::Average, weight_col: None });
    settle(&mut app);
    let fmt = ColumnFormatSpec { fmt_type: MetricFormatType::BdtLakh, decimals: 1 };
    let pivot = TransformStep::GroupByPivot {
        group_cols: vec!["Branch".into()],
        pivot_col: None,
        aggs: vec![AggSpec { target_col: "Balance".into(), func: AggFunc::Sum, weight_col: None, alias: "Bal_Sum".into(), format_spec: fmt }],
        sort_by_col: None,
        top_n: None,
    };
    app.push_step_to_active_tab(pivot, false);
    settle(&mut app);
    let after = app.tabs[idx].snapshot();
    assert_eq!(after.steps.len(), 1);
    assert!(after.col_formats.contains_key("Bal_Sum"));

    // undo the pivot: its step and its format go together; the earlier changes stay
    app.undo_steps();
    settle(&mut app);
    let t = &app.tabs[idx];
    assert!(t.steps.is_empty());
    assert!(!t.col_formats.contains_key("Bal_Sum"));
    assert_eq!(t.summary.get("Balance").map(|s| s.agg), Some(SummaryAgg::Average));
    assert_eq!(t.control_col.as_deref(), Some("Limit"));
    // undo the summary choice, then the control column (its baseline is recomputed)
    app.undo_steps();
    settle(&mut app);
    assert!(app.tabs[idx].summary.is_empty());
    app.undo_steps();
    settle(&mut app);
    let t = &app.tabs[idx];
    assert_eq!(t.control_col.as_deref(), Some("Balance"));
    assert_eq!(t.control_sum, Some(60.0));
    assert_eq!(t.baseline_control_sum, Some(60.0));
    assert!(!t.history.can_undo());

    // redo all three: back to the same state
    for _ in 0..3 {
        app.redo_steps();
        settle(&mut app);
    }
    let t = &app.tabs[idx];
    assert_eq!(format!("{:?}", t.snapshot().steps), format!("{:?}", after.steps));
    assert_eq!(t.control_col, after.control_col);
    assert_eq!(t.summary.get("Balance").map(|s| s.agg), Some(SummaryAgg::Average));
    assert_eq!(t.col_formats.get("Bal_Sum").map(|f| f.fmt_type), Some(MetricFormatType::BdtLakh));
}

#[test]
fn columns_dialog_formats_are_undone_with_their_step() {
    let mut app = test_app("fix7b");
    let src = parquet_source(&app.paths.root_dir.clone(), "loans", loans_frame());
    let idx = open_tab(&mut app, src, vec![]);
    let spec = ColumnFormatSpec { fmt_type: MetricFormatType::BdtCrore, decimals: 3 };
    app.columns.apply_formats = Some(vec![("Balance".into(), spec)]);
    app.push_step_to_active_tab(TransformStep::SelectAndReorderColumns { cols: vec!["Balance".into(), "Branch".into()] }, false);
    settle(&mut app);
    assert_eq!(app.tabs[idx].col_formats.get("Balance").map(|f| f.decimals), Some(3));
    app.undo_steps();
    settle(&mut app);
    assert!(app.tabs[idx].steps.is_empty());
    assert!(app.tabs[idx].col_formats.get("Balance").is_none(), "one undo takes back the step and its formats");
}

// ---------------------------------------------------------------------------------- fix 10

/// One step of every type that a tool modal makes, with settings other than the modals' defaults.
fn one_step_per_modal() -> Vec<TransformStep> {
    #[cfg(feature = "banking")]
    let bucket = CustomBucketDef::default_presets().into_iter().nth(1).expect("a second preset");
    vec![
        TransformStep::SelectAndReorderColumns { cols: vec!["Balance".into(), "Branch".into()] },
        TransformStep::RenameColumn { old_name: "Branch".into(), new_name: "Brancd".into() },
        TransformStep::ConditionalColumn {
            new_col: "Big".into(),
            rules: vec![CondRule { col_name: "Balance".into(), op: FilterOp::Gt, compare_val: "15".into(), output_val: "Y".into(), compare_is_col: false, ..Default::default() }],
            fallback: "N".into(),
            output_as_float: false,
            blank_result: BlankRule::FallThrough,
        },
        TransformStep::MathFormula { new_col: "Bal_K".into(), left_col: "Balance".into(), op: MathOp::Mul, right_is_col: false, right_val_or_col: "0.001".into() },
        TransformStep::NormalizeEntity { source_col: "Branch".into(), new_col: "Branch_N".into() },
        #[cfg(feature = "banking")]
        TransformStep::MaturityBucket { mat_col: "Matdat".into(), cutoff_date: "2026-06-30".into(), bucket_def: bucket, null_as_sight: false, new_col: "Bkt".into() },
        #[cfg(feature = "banking")]
        TransformStep::RateShockSim { bal_col: "Balance".into(), rate_col: "Rate".into(), mat_col: "Matdat".into(), cutoff_date: "2026-06-30".into(), shock_bps: -150.0, side_col: Some("Side".into()), reprice_col: None, beta_file: None, product_col: None, floor_pct: None, },
        #[cfg(feature = "banking")]
        TransformStep::FtpCurveMap {
            opndat_col: "Opndat".into(),
            matdat_col: "Matdat".into(),
            bal_col: "Balance".into(),
            rate_col: "Rate".into(),
            curve: vec![FtpPoint { tenor_days: 30, ftp_rate: 6.5 }, FtpPoint { tenor_days: 365, ftp_rate: 8.25 }],
            is_liability: false,
            interpolation: FtpInterpolation::NextPointUp,

            curve_mode: Default::default(), currency: "BDT".into(),
        },
        #[cfg(feature = "banking")]
        TransformStep::BankingHygieneAudit {
            opndat_col: "Opndat".into(),
            matdat_col: "Matdat".into(),
            clsdat_col: "Clsdat".into(),
            acstat_col: "Acstat".into(),
            bal_col: "Balance".into(),
            rate_col: "Rate".into(),
            actnum_col: "Actnum".into(),
            cutoff_date: "2026-06-30".into(),
            only_exceptions: false,
            active_statuses: vec!["ACT".into(), "DMT".into()],
            rate_min_pct: 1.5,
            rate_max_pct: 22.0,
        },
        #[cfg(feature = "banking")]
        TransformStep::DurationAnalysis {
            bal_col: "Balance".into(),
            rate_col: "Rate".into(),
            mat_col: "Matdat".into(),
            cutoff_date: "2026-06-30".into(),
            compounding_freq: 12,
            shock_bps: 300.0,
            default_sight_years: 0.25,
            side_col: None,
        },
        #[cfg(feature = "banking")]
        TransformStep::LoanClassificationProvision {
            bal_col: "Balance".into(),
            cl_status_col: "CL".into(),
            segment_col: Some("Sector".into()),
            suspense_col: None,
            security_col: Some("Security".into()),
            cutoff_date: "2026-06-30".into(),
            collateral_type_col: Some("Collateral".into()),
        },
        #[cfg(feature = "banking")]
        TransformStep::LoanLimitUtilization { limit_col: "Limit".into(), bal_col: "Balance".into(), ccf_pct: 50.0 },
        TransformStep::GroupByPivot {
            group_cols: vec!["Branch".into()],
            pivot_col: None,
            aggs: vec![AggSpec {
                target_col: "Balance".into(),
                func: AggFunc::Sum,
                weight_col: None,
                alias: "Bal".into(),
                format_spec: ColumnFormatSpec { fmt_type: MetricFormatType::BdtCrore, decimals: 2 },
            }],
            sort_by_col: Some("Bal".into()),
            top_n: Some(5),
        },
    ]
}

#[test]
fn every_modal_step_reopens_prefilled_and_saves_back_unchanged() {
    use crate::ui::step_edit::{step_is_editable, step_modal};
    let mut app = test_app("fix10a");
    let columns: Vec<String> = ["Branch", "Balance", "Rate", "Matdat", "Opndat", "Side"].iter().map(|s| s.to_string()).collect();
    for step in one_step_per_modal() {
        assert!(step_is_editable(&step), "{:?}", step);
        let tool = app.prefill_from_step(&step, &columns).expect("has a modal");
        assert_eq!(Some(tool), step_modal(&step));
        let rebuilt = match &step {
            TransformStep::RenameColumn { .. } => app.rename_step(),
            _ => app.tool_step(&tool),
        }
        .expect("the modal makes a step");
        assert_eq!(format!("{:?}", rebuilt), format!("{:?}", step), "round trip through {:?}", tool);
    }
    // no modal: not editable in place
    assert!(!step_is_editable(&TransformStep::ConvertToNumber { columns: vec!["A".into()] }));
    assert!(!step_is_editable(&TransformStep::SqlQuery { query: "SELECT * FROM self".into(), tables: vec![] }));
    assert!(!step_is_editable(&TransformStep::Skipped { step: Box::new(one_step_per_modal().remove(3)) }));
}

#[test]
fn editing_a_step_replaces_it_and_checks_the_later_steps_again() {
    let mut app = test_app("fix10b");
    let src = parquet_source(&app.paths.root_dir.clone(), "loans", loans_frame());
    let calc = TransformStep::MathFormula { new_col: "Bal_Cr".into(), left_col: "Balance".into(), op: MathOp::Div, right_is_col: false, right_val_or_col: "10000000".into() };
    let later = TransformStep::FilterRows { column: "Bal_Cr".into(), operator: FilterOp::Gt, value: "1.5".into(), keep_matching: true };
    let idx = open_tab(&mut app, src, vec![calc, later]);
    assert_eq!(app.tabs[idx].total_rows, 2);

    // reopen step 1: the Calc modal, prefilled, listing the columns that step sees
    assert!(app.open_step_editor(0));
    assert_eq!(app.active_tool, ActiveToolModal::MathFormula);
    assert_eq!(app.calc.new_col, "Bal_Cr");
    assert_eq!(app.calc.right_val, "10000000");
    let ed = app.editing.clone().expect("editing");
    assert_eq!(ed.index, 0);
    assert_eq!(ed.columns, vec!["Branch".to_string(), "Amount".into(), "Balance".into()], "not Bal_Cr, which the step itself makes");

    // change the divisor and save: same position, history recorded, later filter re-run
    app.calc.right_val = "1000000".into();
    let step = app.tool_step(&ActiveToolModal::MathFormula).expect("step");
    app.save_edited_step(step);
    settle(&mut app);
    let t = &app.tabs[idx];
    assert_eq!(t.steps.len(), 2);
    assert!(matches!(&t.steps[0], TransformStep::MathFormula { right_val_or_col, .. } if right_val_or_col == "1000000"));
    assert_eq!(t.total_rows, 3, "the later filter ran on the edited values");
    assert!(t.history.can_undo());

    // rename the new column: the later filter needs Bal_Cr, so it is now marked broken
    assert!(app.open_step_editor(0));
    app.calc.new_col = "Bal_M".into();
    let step = app.tool_step(&ActiveToolModal::MathFormula).expect("step");
    app.save_edited_step(step);
    settle(&mut app);
    let t = &app.tabs[idx];
    assert_eq!(t.issues.first().map(|i| i.index), Some(1));
    assert!(app.status_message.contains("Step 2"), "{}", app.status_message);
}

#[test]
fn an_edited_pivot_keeps_what_its_modal_cannot_show() {
    use crate::ui::step_edit::keep_uneditable;
    let agg = |alias: &str| AggSpec { target_col: "Balance".into(), func: AggFunc::Sum, weight_col: None, alias: alias.into(), format_spec: ColumnFormatSpec::default() };
    let original = TransformStep::GroupByPivot {
        group_cols: vec!["Branch".into()],
        pivot_col: Some("Product".into()),
        aggs: vec![agg("Bal"), agg("Bal2")],
        sort_by_col: Some("Bal2".into()),
        top_n: Some(3),
    };
    let edited = TransformStep::GroupByPivot { group_cols: vec!["Branch".into()], pivot_col: None, aggs: vec![agg("Bal"), agg("Bal2")], sort_by_col: Some("Bal".into()), top_n: Some(3) };
    match keep_uneditable(&original, edited) {
        TransformStep::GroupByPivot { pivot_col, sort_by_col, .. } => {
            assert_eq!(pivot_col.as_deref(), Some("Product"));
            assert_eq!(sort_by_col.as_deref(), Some("Bal2"), "the Top-N keeps its order");
        }
        other => panic!("{:?}", other),
    }
    // the old sort column is gone: the modal's choice is used
    let edited = TransformStep::GroupByPivot { group_cols: vec!["Branch".into()], pivot_col: None, aggs: vec![agg("Bal")], sort_by_col: Some("Bal".into()), top_n: None };
    match keep_uneditable(&original, edited) {
        TransformStep::GroupByPivot { sort_by_col, .. } => assert_eq!(sort_by_col.as_deref(), Some("Bal")),
        other => panic!("{:?}", other),
    }
}

#[test]
fn export_dialog_totals_default_on_for_pdf_and_off_for_excel() {
    let app = test_app("fix11");
    assert!(app.export.totals_pdf);
    assert!(!app.export.totals_xlsx);
}

// ---------------------------------------------------------------------------------- fix 14

/// Every piece of text painted in one frame of the status bar (a 2400 px wide window, no display).
fn painted_status_bar_text(app: &mut MicroParquetApp) -> String {
    fn collect(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, out)),
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    // as the app starts: its fonts (mono-semibold and the rest) and theme
    theme::load_fonts(&ctx);
    theme::apply_ui_theme(&ctx, false, 1.05);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(2400.0, 600.0))),
        ..Default::default()
    };
    let mut texts = Vec::new();
    // two frames: the first one only measures some widgets
    for _ in 0..2 {
        let out = ctx.run_ui(input.clone(), |ctx| app.render_status_bar(ctx));
        texts.clear();
        for clipped in &out.shapes {
            collect(&clipped.shape, &mut texts);
        }
    }
    texts.join(" | ")
}

#[test]
fn a_failed_job_is_painted_in_the_status_bar() {
    let ctx = egui::Context::default();
    let mut app = test_app("fix14");
    // a job of no tab: an export that fails
    app.jobs.submit(JobKey::unique(JobKind::Export), "Excel export Loans.xlsx", true, failing("the disk is full"));
    app.poll_jobs(&ctx);
    let painted = painted_status_bar_text(&mut app);
    assert!(painted.contains("Excel export Loans.xlsx failed: the disk is full"), "{painted}");

    // a tab whose page cannot be read: the message and the chip that stays after later messages
    let src = parquet_source(&app.paths.root_dir.clone(), "loans", loans_frame());
    open_tab(&mut app, src, vec![]);
    app.push_step_to_active_tab(TransformStep::ConvertToNumber { columns: vec!["Amount".into()] }, false);
    settle(&mut app);
    let painted = painted_status_bar_text(&mut app);
    assert!(painted.contains("Summary row failed:") && painted.contains("Dr/Cr"), "{painted}");
    assert!(painted.contains("Page out of date"), "{painted}");
    // a later, unrelated message replaces the text, but the chip stays
    app.status_message = "Copied formatted table to clipboard.".into();
    let painted = painted_status_bar_text(&mut app);
    assert!(painted.contains("Page out of date") && !painted.contains("Summary row failed"), "{painted}");
}
