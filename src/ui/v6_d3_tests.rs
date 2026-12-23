//! v6 D3: the Column inspector and the Quick Analytics drawer (prototype `renderDataRightInspector`,
//! `renderQuickAnalyticsDrawer`). `D3_WRITE_SHOTS=1` writes the pictures to `target/v6-d3-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::layout_tests::Painted;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::{click_text, Rig};
use crate::ui::steps::inspector_report;
use crate::ui::tests::{open_tab, parquet_source, settle, test_app};
use crate::ui::v6::column_inspector::{dtype_name, words as iw};
use crate::ui::v6::quick_analytics::words as qw;
use micro_parquet::commands::CommandId;
use micro_parquet::treat_as::TreatAs;
use polars::prelude::{NamedFrom, Series};

fn deposits() -> DataFrame {
    DataFrame::new(vec![
        Series::new("Account_ID".into(), &["A1", "A2", "A3", "A4", "A5", "A6"]).into(),
        Series::new("Counterparty".into(), &["Apex", "Bengal", "Apex", "Capital", "Delta", "Echo"]).into(),
        Series::new("Balance".into(), &[100.0f64, 200.0, 300.0, 400.0, 1000.0, 120.0]).into(),
        Series::new("Rate_Pct".into(), &[6.5f64, 7.0, 6.5, 8.0, 9.5, 7.25]).into(),
        Series::new("Note".into(), &[None, Some("x"), None, Some("y"), Some("z"), Some("w")]).into(),
    ])
    .expect("frame")
}

pub(crate) fn rig(name: &str, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    let src = parquet_source(&app.paths.root_dir.clone(), "deposits", deposits());
    open_tab(&mut app, src, vec![]);
    app.activate_panel6(micro_parquet::shell6::Panel6::Data);
    let (ctx, input) = screen(1.0, 1536.0, 864.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut r = Rig { app, ctx, input, what: name.into() };
    r.draw(3);
    r
}

fn text_on(p: &Painted, t: &str) -> bool {
    p.boxes.iter().any(|(s, _)| s.contains(t))
}

#[test]
fn d3_the_drawer_opens_over_the_right_460_px_with_the_prototype_blocks() {
    let mut r = rig("d3_drawer", false);
    r.app.run_command(&r.ctx, CommandId::QuickAnalytics);
    let p = r.draw(6);
    let q = &r.app.shell6.quick;
    let panel = q.rect.expect("the drawer is drawn");
    assert_eq!(panel.width(), 460.0, "w-[460px]");
    assert_eq!(panel.right(), 1536.0, "it slides in at the right edge");
    assert_eq!(panel.height(), 864.0);
    for t in [qw::TITLE, qw::NULLS_DUPES, "Balance Skew", qw::OUTLIERS, qw::CHECKS, qw::SCORECARD, qw::MOM, "Top 5 Contributors", qw::BENFORD, qw::ACTUAL_VS_EXPECTED] {
        assert!(text_on(&p, t), "'{t}' is in the drawer");
    }
    let s = q.stats.as_ref().expect("the numbers are there");
    assert_eq!((s.rows, s.nulls, s.dupes), (6, 2, 0), "of the whole table");
    assert_eq!(s.top[0].label, "Delta");
    assert!(text_on(&p, "Delta"), "the biggest contributor is listed by name");
    assert_eq!(q.buttons.len(), if cfg!(feature = "banking") { 3 } else { 2 }, "the Dirty-data auditor is a banking tool");
    for (_, b) in &q.buttons {
        assert_eq!(b.height(), 22.5, "pv-btn-xs");
        assert!(panel.contains_rect(*b), "a check button stays inside the drawer");
    }
}

#[test]
fn d3_the_drawer_closes_with_escape_the_cross_and_a_click_on_the_scrim() {
    // Escape
    let mut r = rig("d3_esc", false);
    r.app.run_command(&r.ctx, CommandId::QuickAnalytics);
    r.draw(4);
    let mut i = r.input.clone();
    i.events = vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }];
    let _ = r.ctx.run_ui(i, |c| r.app.frame_ui(c));
    assert!(!r.app.shell6.quick.open, "Esc closes it");
    // the cross
    let mut r = rig("d3_x", false);
    r.app.run_command(&r.ctx, CommandId::QuickAnalytics);
    let p = r.draw(4);
    click_text(&mut r, &p, theme::ph::X, egui::Rect::ZERO);
    assert!(!r.app.shell6.quick.open, "the cross closes it");
    // the scrim
    let mut r = rig("d3_scrim", false);
    r.app.run_command(&r.ctx, CommandId::QuickAnalytics);
    r.draw(4);
    r.click(egui::pos2(200.0, 400.0));
    assert!(!r.app.shell6.quick.open, "a click outside the panel closes it");
    // a click inside does not
    let mut r = rig("d3_inside", false);
    r.app.run_command(&r.ctx, CommandId::QuickAnalytics);
    r.draw(4);
    r.click(egui::pos2(1400.0, 700.0));
    assert!(r.app.shell6.quick.open, "a click inside the panel keeps it open");
}

#[test]
fn d3_a_data_check_opens_its_tool_and_the_drawer_steps_aside() {
    let mut r = rig("d3_check", false);
    r.app.run_command(&r.ctx, CommandId::QuickAnalytics);
    let p = r.draw(5);
    click_text(&mut r, &p, qw::SCORECARD, egui::Rect::ZERO);
    r.draw(3);
    assert!(!r.app.shell6.quick.open);
    assert_eq!(r.app.active_tool, ActiveToolModal::DqScorecard);
}

#[test]
fn d3_a_table_without_numbers_says_so_in_plain_words() {
    let mut app = test_app("d3_text_only");
    app.use_shell6_rail = true;
    let df = DataFrame::new(vec![Series::new("Name".into(), &["a", "b"]).into()]).expect("frame");
    let src = parquet_source(&app.paths.root_dir.clone(), "names", df);
    open_tab(&mut app, src, vec![]);
    app.activate_panel6(micro_parquet::shell6::Panel6::Data);
    let (ctx, input) = screen(1.0, 1536.0, 864.0);
    let mut r = Rig { app, ctx, input, what: "text only".into() };
    r.draw(3);
    r.app.run_command(&r.ctx, CommandId::QuickAnalytics);
    let p = r.draw(6);
    assert!(text_on(&p, "no number column"), "the drawer names the reason");
    assert!(r.app.shell6.quick.stats.is_none());
}

#[test]
fn d3_the_ribbon_button_and_the_search_both_reach_the_drawer() {
    let cmd = micro_parquet::commands::command(CommandId::QuickAnalytics).expect("registered");
    assert_eq!(cmd.title, "Open Quick Analytics drawer");
    assert!(micro_parquet::ribbon::reachable_commands().contains(&CommandId::QuickAnalytics), "the View tab's Quick Analytics button reaches it");
    assert_eq!(micro_parquet::ribbon::tab_of(CommandId::QuickAnalytics), Some(micro_parquet::ribbon::RibbonTab::View));
}

#[test]
fn d3_the_inspector_shows_the_prototype_blocks_for_a_number_column() {
    let mut r = rig("d3_insp", false);
    r.app.num_format = NumberDisplayFormat::StandardCommas;
    r.app.select_column("Balance");
    let p = r.draw(8);
    for t in ["SELECTED COLUMN", "Balance", "Float64", "TREAT THIS COLUMN AS", iw::PLAIN, iw::BALANCE, iw::RATE, "NUMERIC PROFILE", "QUICK ACTIONS", iw::SORT_ASC, iw::SORT_DESC, iw::REMOVE] {
        assert!(text_on(&p, t), "'{t}' is in the inspector");
    }
    let rep = inspector_report(&r.ctx).expect("reported");
    let get = |k: &str| rep.tiles.iter().find(|(n, _, _)| n == k).map(|(_, v, _)| v.clone()).unwrap_or_else(|| panic!("tile {k}"));
    assert_eq!(get("Distinct"), "6");
    assert_eq!(get("Nulls"), "0 (0%)");
    assert!(get("Sum").contains("2,120"), "{}", get("Sum"));
    let sum = rep.tiles.iter().find(|(n, _, _)| n == "Sum").unwrap().2;
    let mean = rep.tiles.iter().find(|(n, _, _)| n == "Mean").unwrap().2;
    assert!((mean.top() - sum.bottom() - 4.6875).abs() < 0.5, "space-y-1.5 between the profile rows");
    let panel = r.app.ws.panel_toggle_rect.is_some();
    assert!(panel, "the side panel is shown");
}

#[test]
fn d3_nulls_are_counted_with_their_share_for_a_text_column() {
    let mut r = rig("d3_nulls", false);
    r.app.select_column("Note");
    r.draw(8);
    let rep = inspector_report(&r.ctx).expect("reported");
    let n = rep.tiles.iter().find(|(k, _, _)| k == "Nulls").map(|(_, v, _)| v.clone()).expect("nulls tile");
    assert_eq!(n, "2 (33%)");
    assert!(rep.tiles.iter().all(|(k, _, _)| k != "Sum"), "no numeric profile for text");
    assert_eq!(iw::nulls(0, 0), "0 (0%)");
    assert_eq!(iw::nulls(1, 1000), "1 (<1%)");
}

#[test]
fn d3_polars_type_names_read_like_the_prototypes() {
    assert_eq!(dtype_name("i64"), "Int64");
    assert_eq!(dtype_name("f64"), "Float64");
    assert_eq!(dtype_name("str"), "String");
    assert_eq!(dtype_name("date"), "Date");
    assert_eq!(dtype_name("datetime[ms]"), "Datetime[ms]");
    assert_eq!(dtype_name("Weird"), "Weird");
}

#[test]
fn d3_treating_a_column_as_a_rate_sets_a_weighted_summary_and_undo_takes_it_back() {
    use micro_parquet::models::SummaryAgg;
    let mut r = rig("d3_treat", false);
    r.app.select_column("Balance");
    r.draw(6);
    let before = r.app.tabs[r.app.active_tab].summary.get("Balance").cloned();
    r.app.tabs[r.app.active_tab].control_col = Some("Rate_Pct".to_string());
    r.app.set_treat_as("Balance", TreatAs::Rate, None);
    let sp = r.app.tabs[r.app.active_tab].summary.get("Balance").cloned().expect("a summary");
    assert_eq!((sp.agg, sp.weight_col.as_deref()), (SummaryAgg::WeightedAvg, Some("Rate_Pct")), "a rate is averaged with the weight, never added");
    // the owner's weight wins over the control column
    r.app.set_treat_as("Balance", TreatAs::Rate, Some("Account_ID".to_string()));
    assert_eq!(r.app.tabs[r.app.active_tab].summary["Balance"].weight_col.as_deref(), Some("Account_ID"));
    // the file's schema remembers a choice that differs from the guess
    if let TabSource::SingleFile { config, .. } = &r.app.tabs[r.app.active_tab].source {
        if let Some(k) = config.columns.iter().find(|k| k.final_name() == "Balance") {
            assert_eq!(k.treat_as, Some(TreatAs::Rate));
        }
    }
    r.app.undo_or_redo(false);
    r.app.undo_or_redo(false);
    assert_eq!(r.app.tabs[r.app.active_tab].summary.get("Balance").cloned().map(|s| s.agg), before.map(|s| s.agg), "undo restores the summary");
}

#[test]
fn d3_remove_column_adds_a_selection_step_and_never_removes_the_control_column() {
    let mut r = rig("d3_remove", false);
    r.app.tabs[r.app.active_tab].control_col = Some("Balance".to_string());
    r.app.remove_selected_column("Balance");
    assert!(r.app.tabs[r.app.active_tab].steps.is_empty(), "nothing was added");
    assert_eq!(r.app.status_message, iw::CONTROL_KEPT);
    r.app.remove_selected_column("Note");
    let steps = &r.app.tabs[r.app.active_tab].steps;
    assert!(matches!(steps.last(), Some(TransformStep::SelectAndReorderColumns { cols }) if cols.len() == 4 && !cols.contains(&"Note".to_string())));
}

#[test]
fn d3_the_side_panel_is_290_wide_and_names_its_tab_steps_in_brackets() {
    assert_eq!(theme::INSP_W, 290.0);
    let mut r = rig("d3_panel", false);
    r.app.select_column("Balance");
    let p = r.draw(6);
    assert_eq!(r.app.right_panel_w, 290.0, "the Column tab is the prototype's 290 px");
    assert!(!p.boxes.iter().any(|(t, _)| t == "SQL" || t == "Analytics"), "SQL and Analytics are not in the switch until opened");
    // (v6 P2: the SQL tab is gone; the Analytics tab shows the same rule)
    r.app.set_side_tab_visible(crate::ui::steps::RightTab::Analytics, true);
    let p = r.draw(6);
    assert_eq!(r.app.right_panel_w, 316.0, "an open Analytics tab keeps today's width");
    assert!(p.boxes.iter().any(|(t, _)| t == "Analytics"), "the open tab joins the switch");
    r.app.select_column("Balance");
    let p = r.draw(6);
    assert!(p.boxes.iter().any(|(t, _)| t.starts_with("Steps (")), "Steps (n)");
    let _ = settle;
}

#[test]
fn d3_write_shots() {
    if std::env::var("D3_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("D3_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-d3-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        for name in ["inspector", "drawer"] {
            let mut r = rig("d3_shot", dark);
            r.app.select_column("Balance");
            r.draw(8);
            if name == "drawer" {
                r.app.run_command(&r.ctx, CommandId::QuickAnalytics);
            }
            r.draw(6);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("d3_{}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        }
    }
}
