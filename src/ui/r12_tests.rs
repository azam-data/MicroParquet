//! R12: the Report studio designer. An A4 page takes blocks (heading, text with live tokens, KPI strip, table, chart, page
//! break) that are added, moved and deleted, each one undo step; the report is saved in the project and comes back the same;
//! tokens and KPI strips show measure values worked out by the engine on the whole table; Viewer mode refuses edits.

use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::render_tests_p8::pump_until;
use crate::ui::shell6::MeasuresAction;
use micro_parquet::dashboard::ItemData;
use micro_parquet::model::SavedFormulaMeasure;
use micro_parquet::models::{PivotAgg, PivotSpec, PivotValue, TransformStep};
use micro_parquet::report_studio::{DesignBlockKind, Orientation, ReportDesign};
use micro_parquet::shell6::{AppMode, Panel6};
use polars::prelude::{col, lit, DataFrame, IntoLazy, NamedFrom, Series};

const BRANCHES: [&str; 4] = ["Dhaka", "Chattogram", "Sylhet", "Khulna"];

/// 900 accounts: Branch, Region, Balance, Revenue, Rate (both editions' chart columns are there).
fn accounts() -> DataFrame {
    let n = 900usize;
    DataFrame::new(vec![
        Series::new("Branch".into(), (0..n).map(|i| BRANCHES[i % 4]).collect::<Vec<_>>()).into(),
        Series::new("Region".into(), (0..n).map(|i| if i % 4 < 2 { "North" } else { "South" }).collect::<Vec<_>>()).into(),
        Series::new("Balance".into(), (0..n).map(|i| ((i * 7_919) % 100_000) as f64 * 100.0 + 0.25).collect::<Vec<f64>>()).into(),
        Series::new("Revenue".into(), (0..n).map(|i| ((i * 31) % 1_000) as f64).collect::<Vec<f64>>()).into(),
        Series::new("Rate".into(), (0..n).map(|i| 4.0 + ((i * 37) % 900) as f64 / 100.0).collect::<Vec<f64>>()).into(),
    ])
    .expect("frame")
}

fn sum(df: &DataFrame, pred: polars::prelude::Expr, e: polars::prelude::Expr) -> f64 {
    df.clone().lazy().filter(pred).select([e.alias("v")]).collect().expect("sum").column("v").expect("v").f64().expect("f64").get(0).expect("a value")
}

/// A project with a data tab, a chart tab and a pivot tab (by branch), and two formula measures. Returns the three keys.
pub(crate) fn rig(name: &str) -> (Rig, String, String, String) {
    let mut app = crate::ui::tests::test_app(name);
    app.use_shell6_rail = true;
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "accounts", accounts());
    crate::ui::tests::open_tab(&mut app, src.clone(), vec![]);
    let base_id = app.tabs[0].id;
    let chart_id = crate::ui::ds0_harness::add_chart_tab(&mut app, &src, base_id);
    let pv = TransformStep::from_pivot_spec(PivotSpec {
        rows: vec!["Branch".into()],
        values: vec![PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, weight_col: None, time: None }],
        row_totals: true,
        column_totals: true,
        ..Default::default()
    });
    crate::ui::tests::open_tab(&mut app, src, vec![pv]);
    let pivot_id = app.tabs.last().expect("pivot").id;
    app.project.active = true;
    let keys: Vec<String> = [base_id, chart_id, pivot_id].iter().map(|id| app.model_ensure_key(*id)).collect();
    for (n, f) in [("Total balance", "SUM(Balance)"), ("Avg rate", "WAVG(Rate, Balance)")] {
        app.project.model.formula_measures.push(SavedFormulaMeasure { name: n.into(), formula: f.into(), meta: Default::default() });
    }
    app.active_tab = 0;
    let (ctx, input) = screen(1.25, 1536.0, 864.0);
    let mut rig = Rig { app, ctx, input, what: name.to_string() };
    rig.draw(2);
    (rig, keys[0].clone(), keys[1].clone(), keys[2].clone())
}

/// The three-page report of the pass check.
fn three_pages(data: &str, chart: &str, pivot: &str) -> ReportDesign {
    let mut d = ReportDesign { title: "Monthly deposit brief".into(), data_tab: data.into(), ..Default::default() };
    d.add(DesignBlockKind::Heading { text: "Summary".into() }, None);
    d.add(DesignBlockKind::Text { template: "Deposits stand at {{Total balance}} at a weighted rate of {{Avg rate}}% over {{row_count}} accounts.".into() }, None);
    d.add(DesignBlockKind::KpiStrip { measures: vec!["Total balance".into(), "Avg rate".into()] }, None);
    d.add(DesignBlockKind::PageBreak, None);
    d.add(DesignBlockKind::Heading { text: "By branch".into() }, None);
    d.add(DesignBlockKind::Table { tab: pivot.into() }, None);
    d.add(DesignBlockKind::PageBreak, None);
    d.add(DesignBlockKind::Chart { tab: chart.into() }, None);
    d.add(DesignBlockKind::Text { template: "Prepared from the whole table.".into() }, None);
    d
}

pub(crate) fn engine_ready(r: &Rig) -> bool {
    let items = &r.app.dashboard_ui.items;
    let done = r.app.shell6.report.blocks.iter().filter(|b| matches!(b.kind, DesignBlockKind::Table { .. } | DesignBlockKind::Chart { .. })).all(|b| items.get(&crate::app::report_item_id(&b.id)).is_some_and(|v| v.pending.is_none() && (v.data.is_some() || v.error.is_some())));
    done && !r.app.shell6.report_live_loading && r.app.shell6.report_live_values.contains_key("Total balance")
}

#[test]
fn r12_a_three_page_report_saves_and_reopens_identical_with_tokens_from_the_engine() {
    let (mut rig, data, chart, pivot) = rig("r12_roundtrip");
    let df = accounts();
    let design = three_pages(&data, &chart, &pivot);
    rig.app.shell6.report = design.clone();
    rig.app.activate_panel6(Panel6::ReportStudio);
    pump_until(&mut rig, "the report's numbers are worked out", &engine_ready);
    assert_eq!(rig.app.shell6.report.pages().len(), 3, "two page breaks make three pages");

    // tokens: the measures over every row of the data tab, by the engine (the rate weighted by balance)
    let total = sum(&df, lit(true), col("Balance").sum());
    let wavg = sum(&df, lit(true), (col("Rate") * col("Balance")).sum()) / total;
    // the worker gives two decimals; the report shows them with thousands separators
    assert_eq!(rig.app.shell6.report_live_values.get("Total balance"), Some(&format!("{total:.2}")));
    let want_total = micro_parquet::models::format_with_commas(format!("{total:.2}").parse().expect("number"), 2);
    let want_rate = format!("{wavg:.2}");
    assert!(want_total.contains(','), "{want_total}");
    let live = rig.app.shell6.report_live_with(Some((900, 5)));
    assert_eq!(live.get("Total balance"), Some(&want_total));
    assert_eq!(live.get("Avg rate"), Some(&want_rate));
    let (text, missing) = micro_parquet::report_studio::resolve_live_text("{{Total balance}} at {{Avg rate}}% over {{row_count}}", &live);
    assert!(missing.is_empty(), "{missing:?}");
    assert_eq!(text, format!("{want_total} at {want_rate}% over 900"));
    assert!(rig.app.shell6.report_errors.is_empty(), "{:?}", rig.app.shell6.report_errors);

    // the table block: the pivot tab's numbers, from the engine (Dhaka's sum of balance)
    let table_id = rig.app.shell6.report.blocks.iter().find(|b| matches!(b.kind, DesignBlockKind::Table { .. })).expect("table").id.clone();
    let view = rig.app.dashboard_ui.items.get(&crate::app::report_item_id(&table_id)).expect("worked out").clone();
    let Some(ItemData::Table(t)) = view.data else { panic!("a table: {:?}", view.error) };
    let branch = t.df.column("Branch").expect("Branch").str().expect("str").clone();
    let at = (0..t.df.height()).find(|&i| branch.get(i) == Some("Dhaka")).expect("a Dhaka row");
    let value_col = t.df.get_columns()[t.label_columns].f64().expect("f64").clone();
    let dhaka = sum(&df, col("Branch").eq(lit("Dhaka")), col("Balance").sum());
    assert!((value_col.get(at).expect("value") - dhaka).abs() < 1e-6);
    let chart_id = rig.app.shell6.report.blocks.iter().find(|b| matches!(b.kind, DesignBlockKind::Chart { .. })).expect("chart").id.clone();
    let cv = rig.app.dashboard_ui.items.get(&crate::app::report_item_id(&chart_id)).expect("chart worked out");
    assert!(matches!(cv.data, Some(ItemData::Chart(_))), "the chart block draws the chart tab: {:?}", cv.error);

    // save, then open the file again: the report comes back the same, block for block
    let pfile = rig.app.paths.root_dir.join("Brief.mpproj");
    rig.app.project.test_pick = Some(pfile.clone());
    rig.app.project_save_as(None);
    pump_until(&mut rig, "the project is saved", &|r| !r.app.project.saving);
    let saved = micro_parquet::project::load_project(&pfile).expect("the project reads");
    assert_eq!(saved.report_design.as_ref(), Some(&design), "the file holds the report");
    rig.app.project_open_path(pfile.clone());
    let draft = rig.app.project.sources.take().expect("the Sources dialog");
    rig.app.project_start_opening(draft);
    rig.app.active_tool = crate::app::ActiveToolModal::None;
    assert_eq!(rig.app.shell6.report, design, "the report is the one in the file");
    pump_until(&mut rig, "the project opens", &|r| r.app.project.opening.is_none() && r.app.tabs.len() == 3 && !r.app.jobs.any_busy());
    rig.app.activate_panel6(Panel6::ReportStudio);
    rig.app.shell6.report_live_sig.clear();
    pump_until(&mut rig, "the reopened report's numbers are worked out", &engine_ready);
    assert_eq!(rig.app.shell6.report, design, "identical after reopening");
    let again = rig.app.shell6.report_live_with(Some((900, 5)));
    assert_eq!((again.get("Total balance"), again.get("Avg rate")), (Some(&want_total), Some(&want_rate)), "the same numbers");
    assert!(!rig.app.project.dirty && rig.app.project.saved_fp == rig.app.project_fingerprint(), "a project that was just opened has nothing unsaved");

    // an old project (no report in the file) opens with an empty report; a blank report adds nothing to the file
    let mut old = saved.clone();
    old.report_design = None;
    let json = serde_json::to_string(&old).expect("json");
    assert!(!json.contains("report_design"), "an old project's bytes stay as they were");
    let back: micro_parquet::project::Project = serde_json::from_str(&json).expect("an old project opens");
    assert!(back.report_design.is_none());
}

#[test]
fn r12_adding_moving_and_deleting_blocks_are_each_one_undo_step_and_viewer_mode_refuses_them() {
    let (mut rig, _data, _chart, pivot) = rig("r12_undo");
    rig.app.activate_panel6(Panel6::ReportStudio);
    let s = &mut rig.app.shell6;
    let blank = s.report.clone();
    let pre = s.capture_undo_snapshot();
    let h = s.report.add(DesignBlockKind::Heading { text: "One".into() }, None);
    assert!(s.settle_report_edit(pre, false));
    let pre = s.capture_undo_snapshot();
    let t = s.report.add(DesignBlockKind::Table { tab: pivot.clone() }, None);
    assert!(s.settle_report_edit(pre, false));
    let two = s.report.clone();
    let pre = s.capture_undo_snapshot();
    assert!(s.report.shift(&t, true));
    assert!(s.settle_report_edit(pre, false));
    assert_eq!(s.report.blocks[0].id, t, "moved up");
    let moved = s.report.clone();
    let pre = s.capture_undo_snapshot();
    assert!(s.report.remove(&h));
    assert!(s.settle_report_edit(pre, false));
    assert_eq!(s.report.blocks.len(), 1);

    rig.app.undo_across_panels();
    assert_eq!(rig.app.shell6.report, moved, "the delete is undone");
    rig.app.undo_across_panels();
    assert_eq!(rig.app.shell6.report, two, "the move is undone");
    rig.app.undo_across_panels();
    rig.app.undo_across_panels();
    assert_eq!(rig.app.shell6.report, blank, "both adds are undone");
    rig.app.redo_across_panels();
    rig.app.redo_across_panels();
    assert_eq!(rig.app.shell6.report, two, "Ctrl+Y puts them back");
    rig.draw(2);

    // Send to ▸ Report text puts the measure's token into the report's text
    let msg = rig.app.apply_measures_action(MeasuresAction::SendToReport("Total balance".into())).expect("sent");
    assert!(msg.contains("Total balance"), "{msg}");
    assert_eq!(rig.app.shell6.report.tokens(), vec!["Total balance".to_string()]);
    let sent = rig.app.shell6.report.clone();

    // Viewer mode: every block edit is put back, Send to is refused, and the panel draws without a change
    rig.app.set_shell_mode(AppMode::Viewer);
    let s = &mut rig.app.shell6;
    for k in 0..4 {
        let pre = s.capture_undo_snapshot();
        match k {
            0 => drop(s.report.add(DesignBlockKind::PageBreak, None)),
            1 => drop(s.report.shift(&t, false)),
            2 => drop(s.report.remove(&t)),
            _ => s.report.orientation = Orientation::Landscape,
        }
        assert!(!s.settle_report_edit(pre, false), "edit {k} is refused");
        assert_eq!(s.report, sent, "edit {k} is put back");
    }
    assert!(rig.app.apply_measures_action(MeasuresAction::SendToReport("Avg rate".into())).is_err(), "Send to is refused in Viewer mode");
    assert_eq!(rig.app.shell6.report, sent);
    rig.draw(3);
    assert_eq!(rig.app.shell6.report, sent);
}

fn galleys(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
    match shape {
        egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
        egui::Shape::Vec(v) => v.iter().for_each(|s| galleys(s, out)),
        _ => {}
    }
}

#[test]
fn r12_long_text_wraps_inside_the_a4_portrait_page_r11_fix_kept() {
    let (mut rig, data, chart, pivot) = rig("r12_wrap");
    let mut d = three_pages(&data, &chart, &pivot);
    let long = "This paragraph is long on purpose so that it has to wrap many times inside the portrait page and never runs past the page's right edge, which is what happened before. ".repeat(3);
    d.add(DesignBlockKind::Text { template: long.clone() }, Some("b1"));
    rig.app.shell6.report = d;
    rig.app.activate_panel6(Panel6::ReportStudio);
    for orientation in [Orientation::Portrait, Orientation::Landscape] {
        rig.app.shell6.report.orientation = orientation;
        let mut shown = Vec::new();
        for _ in 0..3 {
            crate::ui::tests::settle(&mut rig.app);
            let out = rig.ctx.run(rig.input.clone(), |c| rig.app.frame_ui(c));
            shown.clear();
            for s in &out.shapes {
                galleys(&s.shape, &mut shown);
            }
        }
        let max_w = if orientation == Orientation::Portrait { crate::ui::shell6::REPORT_PAGE_W_PORTRAIT } else { crate::ui::shell6::REPORT_PAGE_W_LANDSCAPE };
        let para: Vec<&(String, egui::Rect)> = shown.iter().filter(|(t, _)| t.starts_with("This paragraph is long")).collect();
        assert!(!para.is_empty(), "{orientation:?}: the paragraph is drawn");
        for (_, r) in para {
            assert!(r.width() <= max_w, "{orientation:?}: the paragraph ({}) is narrower than the page ({max_w})", r.width());
            assert!(r.height() > 40.0, "{orientation:?}: it wraps onto several lines");
        }
    }
}

/// `R12_WRITE_SHOTS=1`: the Report studio with the three-page report (the KPI strip's measures and the text block open for
/// editing), light and dark, at 1536 × 864 at 125 %, to `target/r12-shots/<edition>/`.
#[test]
fn r12_write_shots() {
    if std::env::var("R12_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("R12_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/r12-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("shots dir");
    for dark in [false, true] {
        let (mut rig, data, chart, pivot) = rig(&format!("r12_shot_{dark}"));
        rig.app.dark_mode = dark;
        crate::ui::theme::apply_ui_theme(&rig.ctx, dark, 1.0);
        rig.app.shell6.report = three_pages(&data, &chart, &pivot);
        rig.app.shell6.report_selected = Some("b2".into());
        rig.app.activate_panel6(Panel6::ReportStudio);
        pump_until(&mut rig, "the report's numbers are worked out", &engine_ready);
        rig.draw(3);
        let out = rig.ctx.run(rig.input.clone(), |c| rig.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("r12_{}_{dark}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&rig.ctx, out, &json, dark);
        let png = out_dir.join(format!("report{}.png", if dark { "-dark" } else { "" }));
        let r = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }
}

#[test]
fn the_report_never_works_its_measures_out_on_a_pivot_or_a_table_without_their_columns() {
    let (mut rig, _data, _chart, _pivot) = rig("r12_auto_table");
    let what = rig.what.clone();
    assert!(rig.app.shell6.report.data_tab.is_empty(), "{what}: the report has no table of its own");
    // the pivot is the open tab: the measures still read the data table
    let pivot_i = rig.app.tabs.len() - 1;
    assert!(rig.app.tab_is_pivot(pivot_i), "{what}");
    rig.app.active_tab = pivot_i;
    assert_eq!(rig.app.report_data_tab_index(), Some(0), "{what}: a pivot is skipped");
    // a data table without Balance and Rate is open: the first table that has them is used
    let src = crate::ui::tests::parquet_source(&rig.app.paths.root_dir.clone(), "other", DataFrame::new(vec![Series::new("Branch".into(), vec!["Dhaka"]).into()]).expect("frame"));
    crate::ui::tests::open_tab(&mut rig.app, src, vec![]);
    rig.app.active_tab = rig.app.tabs.len() - 1;
    assert_eq!(rig.app.report_data_tab_index(), Some(0), "{what}: a table without the measures' columns is skipped");
    // the report's own table still wins
    let key = rig.app.model_ensure_key(rig.app.tabs[rig.app.tabs.len() - 1].id);
    rig.app.shell6.report.data_tab = key;
    assert_eq!(rig.app.report_data_tab_index(), Some(rig.app.tabs.len() - 1), "{what}: a chosen table is used as it is");
}
