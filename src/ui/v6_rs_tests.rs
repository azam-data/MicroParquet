//! v6 RS: the restyle of the shared controls (dropdowns, tick boxes, radio buttons, buttons, text boxes, the dialog frame) that
//! every old window is built from. `RS_WRITE_SHOTS=1` writes whole-screen pictures (1920 x 1040) of the old windows in light and
//! dark to `target/v6-rs-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use polars::prelude::{NamedFrom, Series};

fn deposits() -> DataFrame {
    DataFrame::new(vec![
        Series::new("Account_ID".into(), &["DEP-1001", "DEP-1002", "DEP-1003", "DEP-1004"]).into(),
        Series::new("Branch".into(), &["Gulshan", "Motijheel", "Agrabad", "Sylhet"]).into(),
        Series::new("Balance".into(), &[142_500_000.0f64, 98_450_250.5, 76_320_100.25, 950_000.0]).into(),
        Series::new("Rate_Pct".into(), &[9.45f64, 8.9, 9.35, 7.0]).into(),
        Series::new("Cost_Of_Funds".into(), &[8.1f64, 7.85, 8.05, 6.2]).into(),
    ])
    .expect("frame")
}

pub(crate) fn rig(name: &str, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    let src = parquet_source(&app.paths.root_dir.clone(), "alco_deposits", deposits());
    open_tab(&mut app, src, vec![]);
    app.activate_panel6(micro_parquet::shell6::Panel6::Data);
    let (ctx, input) = screen(1.0, 1920.0, 1040.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut r = Rig { app, ctx, input, what: name.into() };
    r.draw(3);
    r
}

/// The windows the pictures show, each opened on a fresh rig.
fn open(r: &mut Rig, name: &str) {
    match name {
        "schema" => r.app.open_schema_modal_for_active_tab(),
        "column-panel" => r.app.select_column("Balance"),
        "filter" => r.app.active_tool = ActiveToolModal::FilterRows,
        "sort" => r.app.active_tool = ActiveToolModal::SortRows,
        "conditional" => r.app.active_tool = ActiveToolModal::ConditionalCol,
        "stack" => r.app.active_tool = ActiveToolModal::StackFiles,
        "split-date" => r.app.active_tool = ActiveToolModal::SplitDate,
        "math" => r.app.active_tool = ActiveToolModal::MathFormula,
        "join" => r.app.active_tool = ActiveToolModal::JoinTabs,
        #[cfg(feature = "banking")]
        "maturity" => r.app.active_tool = ActiveToolModal::MaturityBucket,
        #[cfg(feature = "banking")]
        "rate-band" => r.app.active_tool = ActiveToolModal::RateBand,
        #[cfg(feature = "banking")]
        "rate-shock" => r.app.active_tool = ActiveToolModal::RateShockSim,
        #[cfg(feature = "banking")]
        "ftp" => r.app.active_tool = ActiveToolModal::FtpCurveMap,
        #[cfg(feature = "banking")]
        "audit" => r.app.active_tool = ActiveToolModal::BankingAudit,
        #[cfg(feature = "banking")]
        "provision" => r.app.active_tool = ActiveToolModal::LoanProvision,
        "calendar" => r.app.open_settings(Some(micro_parquet::workspace::SettingsSection::Calendar)),
        "sort-lists" => r.app.open_sort_lists(),
        "group-by" => r.app.active_tool = ActiveToolModal::GroupByPivot,
        "top-movers" => r.app.active_tool = ActiveToolModal::TopMovers,
        _ => {}
    }
}

pub(crate) const SHOTS: [&str; 19] = [
    "schema", "column-panel", "filter", "sort", "conditional", "stack", "split-date", "math", "join", "maturity", "rate-band", "rate-shock", "ftp", "audit", "provision", "calendar", "sort-lists", "group-by", "top-movers",
];

#[test]
fn rs_write_shots() {
    let Ok(which) = std::env::var("RS_WRITE_SHOTS") else {
        return;
    };
    let py = crate::ui::ds0_harness::python_bin().expect("RS_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-rs-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("folder");
    for name in SHOTS.iter().filter(|n| which == "1" || which.split(',').any(|w| w == **n)) {
        for dark in [false, true] {
            let mut r = rig("rs_shot", dark);
            open(&mut r, name);
            r.draw(4);
            crate::ui::tests::settle(&mut r.app);
            // let the windows finish fading in
            for _ in 0..10 {
                r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.1);
                r.draw(1);
            }
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("rs_{}_{name}_{dark}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        }
    }
}

mod pivot_card {
    use super::*;
    use micro_parquet::shell6::Panel6;
    use polars::prelude::df;

    fn deposits() -> DataFrame {
        let n = 60usize;
        df!(
            "Account_ID" => (0..n).map(|i| format!("AC{:05}", i + 1)).collect::<Vec<_>>(),
            "Region" => (0..n).map(|i| format!("Branch {:02}", i % 40)).collect::<Vec<_>>(),
            "Balance" => (0..n).map(|i| 1_000_000.0 + i as f64 * 57_375_000.0).collect::<Vec<f64>>()
        )
        .expect("deposits")
    }

    pub(crate) fn pump(r: &mut Rig, what: &str, done: &dyn Fn(&Rig) -> bool) {
        for _ in 0..800 {
            if done(r) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.05);
            r.draw(1);
        }
        panic!("{}: timed out waiting for {what} ({})", r.what, r.app.status_message);
    }

    fn hint(r: &Rig, name: &str) -> egui::Rect {
        let rs = &r.app.ws.hint_rects;
        rs.iter().find(|(n, _)| n == name).map(|(_, x)| *x).unwrap_or_else(|| panic!("no '{name}'"))
    }

    /// A pivot of the 60 accounts, sent to the Dashboard; the page is shown.
    fn dashboard_with_a_long_pivot() -> Rig {
        let mut app = test_app("rs_pivot_card");
        app.use_shell6_rail = true;
        app.shell6.rail_collapsed = true;
        let (ctx, input) = screen(1.0, 1536.0, 864.0);
        theme::apply_ui_theme(&ctx, false, 1.0);
        let src = parquet_source(&app.paths.root_dir.clone(), "deposits", deposits());
        let t = open_tab(&mut app, src, vec![]);
        app.tabs[t].title = "Deposits".into();
        app.project.active = true;
        app.activate_panel6(Panel6::Pivots);
        let mut r = Rig { app, ctx, input, what: "rs_pivot_card".into() };
        r.input.time = Some(1.0);
        r.draw(4);
        let b = hint(&r, crate::ui::v6::pivots::words::NEW_PIVOT);
        r.click_later(b.center());
        pump(&mut r, "the new pivot", &|r| r.app.tab_is_pivot(r.app.active_tab) && r.app.tabs[r.app.active_tab].cached_slice.height() > 0);
        crate::ui::v6_u2_tests::fill_pivot(&mut r.app, "Region", "Balance");
        r.draw(3);
        let send = hint(&r, crate::ui::v6::pivots::words::TO_DASHBOARD);
        r.click_later(send.center());
        r.draw(3);
        r.app.activate_panel6(Panel6::DashboardStudio);
        pump(&mut r, "the card's numbers", &|r| r.app.dashboard_ui.rects.iter().any(|(n, _)| n.starts_with("Cell ")));
        r.draw(3);
        r
    }

    pub(crate) fn dashboard_with_a_long_pivot_pub() -> Rig {
        dashboard_with_a_long_pivot()
    }

    fn first_cell_top(r: &Rig) -> f32 {
        r.app.dashboard_ui.rects.iter().filter(|(n, _)| n.starts_with("Cell ")).map(|(_, x)| x.top()).fold(f32::INFINITY, f32::min)
    }

    #[test]
    fn rs_a_long_pivot_card_scrolls_with_the_wheel() {
        wheel_scrolls(false);
    }

    #[test]
    fn rs_a_long_pivot_card_scrolls_in_viewer_mode() {
        wheel_scrolls(true);
    }

    fn wheel_scrolls(viewer: bool) {
        let mut r = dashboard_with_a_long_pivot();
        if viewer {
            r.app.shell6.mode = micro_parquet::shell6::AppMode::Viewer;
            r.draw(3);
        }
        let rows = r.app.dashboard_ui.rects.iter().filter(|(n, _)| n.starts_with("Cell ")).count();
        let card = r.app.dashboard_ui.rects.iter().find(|(n, _)| n.starts_with("Item ")).map(|(_, x)| *x).expect("the card");
        let before = first_cell_top(&r);
        let at = card.center();
        for _ in 0..6 {
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.05);
            r.step(vec![egui::Event::PointerMoved(at), egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, -120.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: egui::Modifiers::NONE }]);
        }
        for _ in 0..10 {
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.05);
            r.draw(1);
        }
        let after = first_cell_top(&r);
        assert!(after < before - 50.0, "the card's rows moved up ({rows} cells; first cell top {before} -> {after}; card {card:?})");
    }
}

#[test]
fn rs_write_pivot_card_shot() {
    if std::env::var("RS_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("python");
    let mut r = pivot_card::dashboard_with_a_long_pivot_pub();
    let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
    let json = std::env::temp_dir().join("rs_pivot_card.json");
    crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, false);
    let png = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-rs-shots/pivot-card.png");
    let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
}

/// RS: a rate column whose name doesn't say so (Cost_Of_Funds), marked "Treat as: Rate %", shows as a percent in the grid, the
/// tab's formats and a pivot of it, never divided into Crore; unmarked again, it goes back to money.
mod treat_as_rate {
    use super::*;
    use micro_parquet::models::{grid_cell_text, ColDataType, ColumnSchemaConfig, MetricFormatType};
    use micro_parquet::treat_as::TreatAs;

    fn marked_rig() -> Rig {
        let mut app = test_app("rs_treat_rate");
        let mut src = parquet_source(&app.paths.root_dir.clone(), "alco_deposits", deposits());
        if let TabSource::SingleFile { config, .. } = &mut src {
            for (n, t) in [("Account_ID", ColDataType::Utf8), ("Branch", ColDataType::Utf8), ("Balance", ColDataType::Float64), ("Rate_Pct", ColDataType::Float64), ("Cost_Of_Funds", ColDataType::Float64)] {
                let treat_as = (n == "Cost_Of_Funds").then_some(TreatAs::Rate);
                config.columns.push(ColumnSchemaConfig { name: n.into(), dtype: t, treat_as, ..Default::default() });
            }
        }
        open_tab(&mut app, src, vec![]);
        let (ctx, input) = screen(1.0, 1536.0, 864.0);
        let mut r = Rig { app, ctx, input, what: "rs_treat_rate".into() };
        r.draw(4);
        r
    }

    fn cell(r: &Rig, col: &str) -> String {
        let tab = &r.app.tabs[r.app.active_tab];
        let c = tab.cached_slice.column(col).expect("column").clone();
        grid_cell_text(&c, 0, &tab.col_formats, r.app.num_format, 2).expect("a value")
    }

    #[test]
    fn rs_a_column_marked_rate_shows_as_a_percent_and_unmarked_goes_back_to_money() {
        let mut r = marked_rig();
        assert_eq!(cell(&r, "Cost_Of_Funds"), "8.10%", "marked Rate %: shown as it is, with a percent sign");
        assert!(cell(&r, "Balance").ends_with("Cr"), "money stays money: {}", cell(&r, "Balance"));
        // a pivot's average of it is a percent too
        let spec = micro_parquet::models::PivotSpec {
            rows: vec!["Branch".into()],
            values: vec![micro_parquet::models::PivotValue { field: "Cost_Of_Funds".into(), agg: micro_parquet::models::PivotAgg::WeightedAvg, ..Default::default() }],
            ..Default::default()
        };
        let roles = micro_parquet::treat_as::Roles::of_source(&r.app.tabs[0].source);
        let f = micro_parquet::pivot_table::pivot_value_format(&spec.values[0], 2, &|c| roles.marked_rate(c));
        assert_eq!(f.fmt_type, MetricFormatType::PercentAsIs);
        // unmarked (Plain): money again, and Ctrl+Z gives the percent back
        r.app.set_treat_as("Cost_Of_Funds", TreatAs::Plain, None);
        r.draw(3);
        assert!(cell(&r, "Cost_Of_Funds").ends_with("Cr"), "{}", cell(&r, "Cost_Of_Funds"));
        // a number format the owner picked wins over the mark
        r.app.set_treat_as("Cost_Of_Funds", TreatAs::Rate, None);
        r.draw(3);
        assert_eq!(cell(&r, "Cost_Of_Funds"), "8.10%");
        r.app.tabs[0].col_formats.insert("Cost_Of_Funds".into(), micro_parquet::models::ColumnFormatSpec { fmt_type: MetricFormatType::StandardCommas, decimals: 1 });
        r.draw(3);
        assert_eq!(cell(&r, "Cost_Of_Funds"), "8.1");
    }
}
