//! v6 D6: the Data page's body as the prototype draws it (grid, Queries & Sources, Filter Bar, Steps cards).
//! `D6_WRITE_SHOTS=1` writes full-window pictures (1920 x 1040, as the owner's screen) to `target/v6-d6-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use micro_parquet::shell6::Panel6;
use polars::prelude::{NamedFrom, Series};

/// The prototype's `alco_deposits` table: 36 rows, 12 columns, the same names and kinds of value.
pub(crate) fn alco_deposits() -> DataFrame {
    let n = 36usize;
    let segs = ["Institutional", "Corporate", "Corporate", "Corporate", "Public Sector", "Commercial", "SME", "Retail Affluent"];
    let prods = ["PRD-TD12", "PRD-TD06", "PRD-SND", "PRD-TD03", "PRD-SAV", "PRD-CUR", "PRD-TD24"];
    let buckets = ["91-180D", "31-90D", "181-365D", "0-30D", ">365D"];
    let names = [
        "Apex Sovereign Fund", "Eastern Grid Corp", "Delta Petrochem Ltd", "Maritime Logistics PLC", "Northstar Textiles", "Premier Pension Trust",
        "National Telecom Holdings", "Bengal Pharma Group", "Port Authority Reserve", "Metro Power Utility", "Sylhet Tea Estates Ltd", "Urban Infrastructure Dev",
    ];
    let col = |f: &dyn Fn(usize) -> String| -> Vec<String> { (0..n).map(f).collect() };
    let date = chrono::NaiveDate::from_ymd_opt(2026, 12, 18).expect("date");
    let dates: Vec<chrono::NaiveDate> = vec![date; n];
    DataFrame::new(vec![
        Series::new("Account_ID".into(), col(&|i| format!("DEP-{}", 1001 + i))).into(),
        Series::new("As_Of_Date".into(), dates).into(),
        Series::new("Branch_Code".into(), col(&|i| format!("BR-0{}", 1 + (i * 3) % 8))).into(),
        Series::new("Product_Code".into(), col(&|i| prods[i % prods.len()].to_string())).into(),
        Series::new("Counterparty".into(), col(&|i| names[i % names.len()].to_string())).into(),
        Series::new("Segment".into(), col(&|i| segs[i % segs.len()].to_string())).into(),
        Series::new("Currency".into(), col(&|_| "BDT".to_string())).into(),
        Series::new("Maturity_Bucket".into(), col(&|i| buckets[i % buckets.len()].to_string())).into(),
        Series::new("Balance".into(), (0..n).map(|i| 24_680_290.08 + (i as f64 * 3_456_789.37) % 120_000_000.0).collect::<Vec<f64>>()).into(),
        Series::new("Rate_Pct".into(), (0..n).map(|i| 5.25 + ((i * 7) % 20) as f64 * 0.25).collect::<Vec<f64>>()).into(),
        Series::new("Cost_Of_Funds".into(), (0..n).map(|i| 4.9 + ((i * 3) % 14) as f64 * 0.25).collect::<Vec<f64>>()).into(),
        Series::new("Tenor_Days".into(), (0..n).map(|i| (30 + (i * 17) % 360) as i64).collect::<Vec<i64>>()).into(),
    ])
    .expect("frame")
}

fn lookup(name: &str, rows: usize) -> DataFrame {
    DataFrame::new(vec![
        Series::new(format!("{name}_Code").as_str().into(), (0..rows).map(|i| format!("{}-{:02}", &name[..2].to_uppercase(), i + 1)).collect::<Vec<String>>()).into(),
        Series::new("Name".into(), (0..rows).map(|i| format!("{name} {}", i + 1)).collect::<Vec<String>>()).into(),
    ])
    .expect("frame")
}

/// The Data page with the prototype's three tables open, the deposits table active.
pub(crate) fn data_rig(name: &str, ppp: f32, w: f32, h: f32, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    // the real app's start: the edition's money format and App 100%, not the screen tests' Crore
    app.num_format = micro_parquet::edition::default_number_format();
    app.ui_zoom = 1.0;
    app.dark_mode = dark;
    let root = app.paths.root_dir.clone();
    let deposits = alco_deposits();
    let total: f64 = deposits.column("Balance").ok().and_then(|c| c.f64().ok().map(|f| f.into_iter().flatten().sum::<f64>())).unwrap_or(0.0);
    let steps = vec![
        TransformStep::TrimText { columns: vec!["Counterparty".into(), "Segment".into()] },
        TransformStep::CheckTotal { column: "Balance".into(), expected: total, tolerance: 0.005 },
    ];
    for (title, df, steps) in [("branch_master", lookup("Branch", 8), vec![]), ("product_master", lookup("Product", 7), vec![]), ("alco_deposits", deposits, steps)] {
        let src = parquet_source(&root, title, df);
        let i = open_tab(&mut app, src, steps);
        if let Some(t) = app.tabs.get_mut(i) {
            t.title = title.to_string();
        }
    }
    app.activate_panel6(Panel6::Data);
    app.show_steps_sidebar = true;
    let (ctx, input) = screen(ppp, w, h);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut r = Rig { app, ctx, input, what: name.to_string() };
    r.draw(4);
    r
}

/// Writes the rig's next frame as a PNG (the font atlas and the meshes as egui hands them to the renderer).
pub(crate) fn write_png(r: &mut Rig, out: &std::path::Path) {
    let py = crate::ui::ds0_harness::python_bin().expect("shots need python3 with numpy and Pillow");
    crate::ui::tests::settle(&mut r.app);
    let frame = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
    let json = std::env::temp_dir().join(format!("d6_{}_{}.json", std::process::id(), out.file_stem().and_then(|s| s.to_str()).unwrap_or("x")));
    crate::ui::render_tests_r::dump_output(&r.ctx, frame, &json, r.app.dark_mode);
    let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(out).output().expect("rasteriser");
    let _ = std::fs::remove_file(&json);
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
}

fn shot_dir() -> std::path::PathBuf {
    let d = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-d6-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&d).expect("shot dir");
    d
}

#[test]
fn d6_write_shots() {
    if std::env::var("D6_WRITE_SHOTS").is_err() {
        return;
    }
    let dir = shot_dir();
    for dark in [false, true] {
        let mut r = data_rig("d6_shot", 1.0, 1920.0, 1040.0, dark);
        write_png(&mut r, &dir.join(format!("Data{}.png", if dark { "-dark" } else { "" })));
    }
}

/// The same page at the office laptop's 125% (1536 x 832 points = 1920 x 1040 pixels), for the size comparison.
#[test]
fn d6_write_shot_125() {
    if std::env::var("D6_WRITE_SHOTS").is_err() {
        return;
    }
    let mut r = data_rig("d6_shot125", 1.0, 1920.0, 1040.0, false);
    // App zoom 125% on a 100% screen: what Windows' 125% scaling does to the office laptop
    theme::apply_ui_theme(&r.ctx, false, 1.25);
    r.app.ui_zoom = 1.25;
    r.draw(3);
    write_png(&mut r, &shot_dir().join("Data-125.png"));
}

fn active_steps(r: &Rig) -> usize {
    r.app.tabs.get(r.app.active_tab).map(|t| t.steps.len()).unwrap_or(0)
}

/// The grid: one heading row (34 px) and one summary row (24.8 px) under it, one cell of each for every column; no
/// column picked means the control column is the tinted one.
#[test]
fn the_grid_has_one_heading_row_and_one_summary_row() {
    let mut r = data_rig("d6_grid", 1.0, 1920.0, 1040.0, false);
    crate::ui::tests::settle(&mut r.app);
    r.draw(3);
    let tab = r.app.tabs.get(r.app.active_tab).expect("tab");
    assert_eq!(tab.title, "alco_deposits");
    let rep = crate::ui::table::grid_report(&r.ctx, tab.id).expect("the v6 grid drew");
    assert_eq!(rep.header.len(), 12, "a heading for each column");
    assert_eq!(rep.summary.len(), 12, "one summary row, a cell for each column");
    let (h, s) = (rep.header[0].1.layout, rep.summary[0].1.layout);
    assert!((h.height() - theme::DP_HEAD_H).abs() < 0.5, "heading {}", h.height());
    assert!((s.height() - theme::DP_SUM_H).abs() < 0.5, "summary {}", s.height());
    assert!((s.top() - h.bottom()).abs() < 0.5, "the summary row sits right under the headings");
    assert!(rep.header.iter().zip(&rep.summary).all(|(a, b)| (a.1.layout.left() - b.1.layout.left()).abs() < 0.5), "summary cells line up with their columns");
}

/// Queries & Sources lists every open table with the Model's kind word, and a click opens that table.
#[test]
fn queries_and_sources_lists_the_tables_and_opens_one() {
    let mut r = data_rig("d6_sources", 1.0, 1920.0, 1040.0, false);
    crate::ui::tests::settle(&mut r.app);
    link_branches(&mut r);
    r.draw(3);
    let kinds: Vec<(String, crate::ui::v6::model::CardKind)> = r.app.model_cards().into_iter().map(|c| (c.title, c.kind)).collect();
    assert!(kinds.contains(&("branch_master".to_string(), crate::ui::v6::model::CardKind::Lookup)), "{kinds:?}");
    assert!(kinds.contains(&("alco_deposits".to_string(), crate::ui::v6::model::CardKind::Fact)), "{kinds:?}");
    let rows: Vec<(usize, egui::Rect)> = r.app.shell6.data.source_rects.iter().copied().filter(|(i, _)| *i != usize::MAX).collect();
    assert_eq!(rows.len(), 3, "one entry per open table");
    let (idx, rect) = rows.iter().copied().find(|(i, _)| r.app.tabs.get(*i).is_some_and(|t| t.title == "branch_master")).expect("branch_master listed");
    r.click(rect.center());
    r.draw(2);
    assert_eq!(r.app.active_tab, idx, "a click opens the table");
    // the ribbon's Sources button hides the pane
    r.app.shell6.data.sources = false;
    r.draw(2);
    assert!(r.app.shell6.data.source_rects.is_empty() || !r.app.shell6.data.sources);
}

/// Steps: the source card plus one card per step, and one Edit Full Pipeline Script button.
#[test]
fn the_steps_panel_shows_numbered_cards_and_one_pipeline_button() {
    let mut r = data_rig("d6_steps", 1.0, 1920.0, 1040.0, false);
    crate::ui::tests::settle(&mut r.app);
    r.draw(3);
    let rep = crate::ui::steps::steps_report(&r.ctx).expect("steps report");
    assert_eq!(rep.cards.len(), active_steps(&r) + 1, "the source card and one card per step");
    let pipeline: Vec<_> = rep.named_buttons.iter().filter(|(n, _)| n == "pipeline").collect();
    assert_eq!(pipeline.len(), 1, "one Edit Full Pipeline Script button");
}

/// Enter in the Filter Bar adds one filter step (undoable) and leaves the box empty.
#[test]
fn the_filter_bar_adds_a_filter_step() {
    let mut r = data_rig("d6_filter", 1.0, 1920.0, 1040.0, false);
    crate::ui::tests::settle(&mut r.app);
    r.app.shell6.data.filter_bar = true;
    r.draw(3);
    let before = active_steps(&r);
    r.app.shell6.data.filter_text = "SME".into();
    r.app.filter_bar_submit("Segment", "SME");
    crate::ui::tests::settle(&mut r.app);
    r.draw(2);
    assert_eq!(active_steps(&r), before + 1);
    let last = r.app.tabs.get(r.app.active_tab).and_then(|t| t.steps.last().cloned());
    assert!(matches!(last, Some(TransformStep::FilterGroup { ref conditions, .. }) if conditions.first().is_some_and(|c| c.column == "Segment" && c.value == "SME")), "{last:?}");
    assert!(r.app.shell6.data.filter_text.is_empty());
    r.app.undo_steps();
    assert_eq!(active_steps(&r), before, "Undo takes the step back");
}

/// Auto-Explore on a plain file starts a project with no name: the name box says so instead of going blank.
#[test]
fn an_unnamed_project_is_called_untitled() {
    let mut app = test_app("d6_untitled");
    app.project.active = true;
    app.project.name.clear();
    assert_eq!(app.shell_project_label(), crate::ui::v6::words::UNTITLED_PROJECT);
}

/// With no links yet the Model page lays the tables side by side, not stacked in one column.
#[test]
fn unlinked_tables_are_laid_side_by_side() {
    use crate::ui::v6::model::{star_layout, CardKind};
    let cards: Vec<(String, CardKind, f32)> = ["a", "b", "c"].iter().map(|k| (k.to_string(), CardKind::Table, 120.0)).collect();
    let at = star_layout(&cards);
    let ys: Vec<f32> = cards.iter().filter_map(|c| at.get(&c.0).map(|p| p.y)).collect();
    let xs: Vec<f32> = cards.iter().filter_map(|c| at.get(&c.0).map(|p| p.x)).collect();
    assert!(ys.iter().all(|y| (*y - ys[0]).abs() < 0.1), "one row: {ys:?}");
    assert!(xs.windows(2).all(|w| w[1] - w[0] >= theme::MODEL_CARD_W), "no overlap: {xs:?}");
}

/// The prototype's model: branch_master looks up alco_deposits by Branch_Code.
fn link_branches(r: &mut Rig) {
    use micro_parquet::model::{KeyPair, Link};
    r.app.project.active = true;
    let id_of = |r: &Rig, t: &str| r.app.tabs.iter().find(|x| x.title == t).map(|x| x.id).expect("tab");
    let (dep, br) = (id_of(r, "alco_deposits"), id_of(r, "branch_master"));
    let (dk, bk) = (r.app.model_ensure_key(dep), r.app.model_ensure_key(br));
    r.app.project.model.links = vec![Link { data_tab: dk, lookup_tab: bk, keys: vec![KeyPair { data: "Branch_Code".into(), lookup: "Branch_Code".into() }], unmatched_value: None }];
}

fn frame_with_native(app: &mut MicroParquetApp, ctx: &egui::Context, native: f32) {
    let mut input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1040.0))), ..Default::default() };
    if let Some(v) = input.viewports.get_mut(&egui::ViewportId::ROOT) {
        v.native_pixels_per_point = Some(native);
    }
    let _ = ctx.run_ui(input, |c| app.frame_ui(c));
}

#[test]
fn first_start_zoom_is_100_percent_on_every_screen_and_a_saved_choice_stays() {
    // the owner's side-by-side shots (22 Dec): at App 100% the app is the size of the prototype in the browser, at any
    // Windows scaling, so the app starts there (egui 0.38 upgrade; it was 125% on a 100% screen, 105% at 125%)
    assert_eq!(theme::UI_ZOOM_DEFAULT, 1.0);
    for native in [1.0f32, 1.25, 1.5] {
        let mut app = test_app("d6_zoom");
        assert_eq!(app.default_zoom(), 1.0, "with nothing saved, Ctrl+0 goes to 100%");
        app.ui_zoom = app.default_zoom();
        let ctx = screen(1.0, 1920.0, 1040.0).0;
        frame_with_native(&mut app, &ctx, native);
        assert!((app.ui_zoom - 1.0).abs() < 1e-4, "native {native}: zoom {}", app.ui_zoom);
        assert!(app.settings.default_zoom.is_none(), "nothing is saved");
    }
    // a zoom the user saved stays as it is
    let mut app = test_app("d6_zoom_saved");
    app.settings.default_zoom = Some(1.1);
    app.ui_zoom = 1.1;
    let ctx = screen(1.0, 1920.0, 1040.0).0;
    frame_with_native(&mut app, &ctx, 1.0);
    assert_eq!(app.ui_zoom, 1.1);
    assert!((app.default_zoom() - 1.1).abs() < 1e-4);
}

/// Every page at the owner's window, with a plain file and after Auto-Explore (a project with KPIs, visuals and a dashboard),
/// for the page-by-page comparison with the prototype.
#[test]
fn d6_write_pages() {
    if std::env::var("D6_WRITE_PAGES").is_err() {
        return;
    }
    let dir = shot_dir().join("pages");
    std::fs::create_dir_all(&dir).expect("dir");
    let pages = [
        ("home", Panel6::Home),
        ("data", Panel6::Data),
        ("model", Panel6::Model),
        ("measures", Panel6::Measures),
        ("pivots", Panel6::Pivots),
        ("visuals", Panel6::Visuals),
        ("kpis", Panel6::Kpis),
        ("dashboard", Panel6::DashboardStudio),
        ("report", Panel6::ReportStudio),
    ];
    for (explored, dark) in [(false, false), (true, false), (false, true), (true, true)] {
        for (name, panel) in pages {
            let mut r = data_rig("d6_pages", 1.0, 1920.0, 1040.0, dark);
            if explored {
                link_branches(&mut r);
                let at = r.app.active_tab;
                r.app.explore_tab(at);
                for _ in 0..6 {
                    r.draw(2);
                }
            }
            r.app.activate_panel6(panel);
            for _ in 0..3 {
                r.draw(2);
            }
            write_png(&mut r, &dir.join(format!("{}{}{}.png", name, if explored { "-project" } else { "-plain" }, if dark { "-dark" } else { "" })));
        }
    }
}
