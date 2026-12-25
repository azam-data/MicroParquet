//! DS0.1: 16-screen canonical screenshot harness (light & dark) for both MicroParquet and Pivotry.
//!
//! Renders S01..S16 at the baseline 1320×740 window size and writes PNGs + 4×4 contact sheets to
//! `docs/design/shots/ds0/<edition>/` when `DS0_WRITE_SHOTS=1` is set. Without the env var, the
//! test still runs all 16 screens in headless egui to guarantee zero panics and valid meshes.

use crate::ui::layout_tests::schema_modal;
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_r::dump_output;
use crate::ui::tests::{parquet_source, test_app};
use micro_parquet::chart::{ChartAgg, ChartKind, ChartSpec};
use micro_parquet::dashboard::{DashItem, DashItemKind, DashPage, Dashboard, PageLayout};
use micro_parquet::edition;
use micro_parquet::kpi::{KpiSource, KpiSpec};
use micro_parquet::workspace::View;
#[cfg(not(feature = "banking"))]
use polars::prelude::*;
use std::path::{Path, PathBuf};

const SHOT_W: f32 = 1320.0;
const SHOT_H: f32 = 740.0;

pub(crate) fn python_bin() -> Option<&'static str> {
    for bin in ["python3", "/usr/bin/python3"] {
        if std::process::Command::new(bin)
            .args(["-I", "-c", "import numpy, PIL"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return Some(bin);
        }
    }
    None
}

/// Sample dataset for the canonical screens: banking loan book in MicroParquet, general retail
/// sales dataset in Pivotry (no banking terms).
pub(crate) fn canonical_frame() -> DataFrame {
    #[cfg(feature = "banking")]
    {
        crate::ui::tests::loans_frame()
    }
    #[cfg(not(feature = "banking"))]
    {
        DataFrame::new(vec![
            Series::new("OrderID".into(), &["ORD-01", "ORD-02", "ORD-03", "ORD-04", "ORD-05", "ORD-06"]).into(),
            Series::new("Region".into(), &["North", "South", "East", "West", "North", "South"]).into(),
            Series::new("Category".into(), &["Hardware", "Software", "Services", "Hardware", "Services", "Software"]).into(),
            Series::new("Revenue".into(), &[145_000.0, 230_000.0, 98_500.0, 176_200.0, 310_400.0, 128_900.0]).into(),
            Series::new("MarginF32".into(), &[24.5, 62.0, 41.2, 26.8, 43.5, 59.4]).into(),
            Series::new("OrderDate".into(), &["2026-01-15", "2026-02-18", "2026-03-10", "2026-04-22", "2026-05-09", "2026-06-27"]).into(),
        ])
        .expect("canonical sales frame")
    }
}

pub(crate) fn value_col() -> &'static str {
    if edition::HAS_BANKING { "Balance" } else { "Revenue" }
}

pub(crate) fn category_col() -> &'static str {
    if edition::HAS_BANKING { "Branch" } else { "Region" }
}

pub(crate) fn add_chart_tab(app: &mut MicroParquetApp, src: &TabSource, base_id: u64) -> u64 {
    let spec = ChartSpec {
        category: category_col().into(),
        value: Some(value_col().into()),
        agg: ChartAgg::Sum,
        kind: ChartKind::Bar,
        ..Default::default()
    };
    let lf = micro_parquet::engine::compile_tab_lazy(src, &[], &app.paths.temp_dir).expect("compile base");
    let data = micro_parquet::charts::calc::compute(lf, &spec).expect("compute chart");
    let (_, chart_src) = micro_parquet::project::chart_tab_source(src, &[], &spec, &app.paths.temp_dir).expect("chart tab src");
    open_named(app, &format!("{} by {}", value_col(), category_col()), chart_src, vec![]);
    let chart_id = app.tabs.last().expect("chart tab").id;
    let unit = if edition::HAS_BANKING { "BDT Crore" } else { "USD" }.to_string();
    app.chart_tabs.insert(
        chart_id,
        crate::ui::chart::ChartTabInfo::linked(data, 1.0, 2, unit, Some(base_id), String::new()),
    );
    chart_id
}

pub(crate) fn build_12_tile_dashboard(app: &mut MicroParquetApp, src: &TabSource) {
    let base_id = app.tabs[0].id;
    let chart_id = add_chart_tab(app, src, base_id);

    let pv_step = TransformStep::from_pivot_spec(PivotSpec {
        rows: vec![category_col().into()],
        values: vec![PivotValue { field: value_col().into(), agg: PivotAgg::Sum, weight_col: None, time: None, ..Default::default() }],
        row_totals: true,
        column_totals: true,
        ..Default::default()
    });
    open_named(app, &format!("{} summary", value_col()), src.clone(), vec![pv_step]);
    let pivot_id = app.tabs.last().expect("pivot tab").id;

    app.project.active = true;
    for id in [base_id, chart_id, pivot_id] {
        app.model_ensure_key(id);
    }
    let base_key = app.project.keys[&base_id].clone();
    let chart_key = app.project.keys[&chart_id].clone();
    let pivot_key = app.project.keys[&pivot_id].clone();

    let mut items = Vec::new();
    for i in 0..4 {
        items.push(DashItem {
            id: format!("k{}", i + 1),
            title_override: Some(format!("KPI {}", i + 1)),
            // R19: the card a user makes on a plain file ("Quick measure from a column"): the whole table, no model calendar.
            kind: DashItemKind::Kpi(KpiSpec {
                source: KpiSource::Value {
                    tab: base_key.clone(),
                    value: PivotValue { field: value_col().into(), agg: PivotAgg::Sum, weight_col: None, time: None, ..Default::default() },
                },
                table_stat: Some(micro_parquet::kpi::TableStat::Value),
                ..Default::default()
            }),
            rect: None,
            slot: None,
            unit: None,
            span: None,
            immune: false,
        });
    }
    for i in 0..6 {
        items.push(DashItem {
            id: format!("c{}", i + 1),
            title_override: Some(format!("Chart {}", i + 1)),
            kind: DashItemKind::Chart(chart_key.clone()),
            rect: None,
            slot: None,
            unit: None,
            span: None,
            immune: false,
        });
    }
    for i in 0..2 {
        items.push(DashItem {
            id: format!("p{}", i + 1),
            title_override: Some(format!("Summary {}", i + 1)),
            kind: DashItemKind::Pivot(pivot_key.clone()),
            rect: None,
            slot: None,
            unit: None,
            span: None,
            immune: false,
        });
    }

    let page = DashPage {
        id: "p1".into(),
        title: if edition::HAS_BANKING { "ALCO Overview".into() } else { "Executive Overview".into() },
        layout: PageLayout::Grid { per_row: 4 },
        grid_rows: Some(3),
        items,
        ..Default::default()
    };
    app.project.dashboard = Some(Dashboard {
        id: "d1".into(),
        title: format!("{} Baseline", edition::APP_NAME),
        pages: vec![page],
        ..Default::default()
    });
    app.dashboard_ui.open = true;
    app.dashboard_ui.page = 0;
}

/// Opens the canonical table under its own name ("Loans" or "Sales"), as the app names a tab after its file.
fn open_table(app: &mut MicroParquetApp, src: TabSource) {
    open_named(app, if edition::HAS_BANKING { "Loans" } else { "Sales" }, src, Vec::new());
}

pub(crate) fn open_named(app: &mut MicroParquetApp, title: &str, src: TabSource, steps: Vec<TransformStep>) {
    app.create_tab_from_source(title.into(), src, steps, std::collections::HashMap::new());
    crate::ui::tests::settle(app);
    assert!(!app.tabs.is_empty(), "tab did not open: {}", app.status_message);
}

fn setup_screen(stem: &str, dark: bool) -> (MicroParquetApp, egui::Context, egui::RawInput) {
    let mut app = test_app(&format!("ds0_{stem}_{}", if dark { "d" } else { "l" }));
    // R19: show the app as a user gets it, not the screen-test defaults: the new shell, the edition's own units and
    // the edition's plain-file rules (test_app pins Crore and the old shell for older screen tests).
    app.use_shell6_rail = true;
    app.num_format = edition::default_number_format();
    app.plain_time_scope = !edition::HAS_BANKING;
    // U2: a new app starts with the Data side panel folded (the chart-studio screen opens it)
    app.show_steps_sidebar = false;
    app.dark_mode = dark;
    let (ctx, input) = screen(1.0, SHOT_W, SHOT_H);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    app.ui_zoom = 1.0;

    let df = canonical_frame();
    let table_name = if edition::HAS_BANKING { "loans" } else { "sales" };
    let src = parquet_source(&app.paths.root_dir.clone(), table_name, df);

    match stem {
        "s01_start" => {
            // Empty app: start screen
        }
        "s02_data_table" => {
            open_table(&mut app, src);
            app.ws.view = View::Data;
        }
        "s03_schema_dialog" => {
            open_table(&mut app, src);
            app.pending_csv_modal = Some(schema_modal(5, 16, false));
        }
        "s04_pivot_builder" => {
            open_table(&mut app, src);
            app.active_tool = ActiveToolModal::PivotBuilder;
        }
        "s05_chart_studio" => {
            open_table(&mut app, src);
            app.show_steps_sidebar = true;
            app.right_tab = RightTab::Chart;
        }
        "s06_chart_tab" => {
            open_table(&mut app, src.clone());
            let base_id = app.tabs[0].id;
            let _ = add_chart_tab(&mut app, &src, base_id);
            app.active_tab = app.tabs.len() - 1;
        }
        "s07_dashboard_12" => {
            open_table(&mut app, src.clone());
            build_12_tile_dashboard(&mut app, &src);
            app.ws.view = View::Dashboard;
        }
        "s08_report_view" => {
            open_table(&mut app, src);
            app.ws.view = View::Report;
        }
        "s09_model" => {
            open_table(&mut app, src);
            app.ws.view = View::Model;
        }
        "s10_assistant" => {
            open_table(&mut app, src);
            app.assistant.open = true;
        }
        "s11_settings" => {
            open_table(&mut app, src);
            app.ws.settings_open = true;
        }
        "s12_command_palette" => {
            open_table(&mut app, src);
            app.open_command_palette();
        }
        "s13_export_dialog" => {
            open_table(&mut app, src);
            app.active_tool = ActiveToolModal::MultiTabExport;
        }
        "s14_notices" => {
            open_table(&mut app, src);
            app.status_message = "\u{E4E0} Baseline notice: 3 unreadable rows in source file".into();
            app.status_log.push(("09:00:00".into(), "Loaded dataset successfully".into()));
            app.status_log.push(("09:00:02".into(), "\u{E4E0} 3 rows had unreadable numeric values".into()));
            app.messages_open = true;
        }
        "s15_explore_result" => {
            // R19: the real Auto-Explore result (DS0 had a placeholder: the column inspector).
            open_table(&mut app, src);
            app.explore_tab(0);
            crate::ui::tests::settle(&mut app);
            assert!(app.project.dashboard.is_some(), "Auto-Explore made no dashboard: {}", app.status_message);
            app.ws.view = View::Dashboard;
        }
        "s16_kit_gallery" => {
            // R19: the real Design kit gallery (DS0 had a placeholder: the Manage columns dialog).
            open_table(&mut app, src);
            app.kit_gallery.open = true;
        }
        other => panic!("unknown canonical screen: {other}"),
    }
    app.shell6.active_panel = if stem == "s01_start" { micro_parquet::shell6::Panel6::Home } else { crate::ui::shell6::panel_from_view(app.ws.view) };

    (app, ctx, input)
}

pub(crate) const CANONICAL_SCREENS: [&str; 16] = [
    "s01_start",
    "s02_data_table",
    "s03_schema_dialog",
    "s04_pivot_builder",
    "s05_chart_studio",
    "s06_chart_tab",
    "s07_dashboard_12",
    "s08_report_view",
    "s09_model",
    "s10_assistant",
    "s11_settings",
    "s12_command_palette",
    "s13_export_dialog",
    "s14_notices",
    "s15_explore_result",
    "s16_kit_gallery",
];

fn rasterise_frame(ctx: &egui::Context, out: egui::FullOutput, png_path: &Path, dark: bool, py: &str) {
    let tmp = std::env::temp_dir().join(format!(
        "mp_ds0_{}_{}.json",
        std::process::id(),
        png_path.file_stem().unwrap_or_default().to_string_lossy()
    ));
    dump_output(ctx, out, &tmp, dark);
    let r = std::process::Command::new(py)
        .args(["-I", "tools/egui_mesh_png.py"])
        .arg(&tmp)
        .arg(png_path)
        .output()
        .expect("python rasteriser runs");
    let _ = std::fs::remove_file(&tmp);
    assert!(
        r.status.success(),
        "egui_mesh_png failed for {}: {}",
        png_path.display(),
        String::from_utf8_lossy(&r.stderr)
    );
    assert!(
        png_path.metadata().map(|m| m.len() > 2_000).unwrap_or(false),
        "empty PNG: {}",
        png_path.display()
    );
}

#[test]
fn ds0_capture_16_canonical_screens() {
    let write_shots = std::env::var("DS0_WRITE_SHOTS").is_ok();
    let py = if write_shots {
        Some(python_bin().expect("DS0_WRITE_SHOTS=1 requires python3 with numpy and Pillow"))
    } else {
        None
    };

    // R18: DS0_SHOTS_SUBDIR=r18 writes the after-pictures next to the DS0 baseline, not over it.
    let sub = std::env::var("DS0_SHOTS_SUBDIR").unwrap_or_else(|_| "ds0".to_string());
    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("docs/design/shots")
        .join(sub)
        .join(edition::EDITION_ID);
    if write_shots {
        std::fs::create_dir_all(&out_dir).expect("create shots dir");
    }

    for stem in CANONICAL_SCREENS {
        for dark in [false, true] {
            let (mut app, ctx, input) = setup_screen(stem, dark);
            // Warm up 4 frames so layout and dialogs settle.
            let mut last_out = None;
            for _ in 0..4 {
                last_out = Some(ctx.run_ui(input.clone(), |c| app.frame_ui(c)));
            }
            let out = last_out.expect("frame output");
            assert!(!out.shapes.is_empty(), "{stem} (dark={dark}): produced no egui shapes");
            if let Some(py_bin) = py {
                let suffix = if dark { "-dark" } else { "" };
                let png = out_dir.join(format!("{stem}{suffix}.png"));
                rasterise_frame(&ctx, out, &png, dark, py_bin);
            }
        }
    }

    if let Some(py_bin) = py {
        for (suffix, name) in [("", "contact-light.png"), ("-dark", "contact-dark.png")] {
            let sheet = out_dir.join(name);
            let r = std::process::Command::new(py_bin)
                .args(["-I", "tools/contact_sheet.py"])
                .arg(&out_dir)
                .arg(suffix)
                .arg(&sheet)
                .output()
                .expect("contact_sheet.py runs");
            assert!(
                r.status.success(),
                "contact_sheet.py failed: {}",
                String::from_utf8_lossy(&r.stderr)
            );
            assert!(sheet.metadata().map(|m| m.len() > 10_000).unwrap_or(false));
        }
    }
}
