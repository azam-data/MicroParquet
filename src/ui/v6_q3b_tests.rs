//! Q3b: buttons that were there but broken (the 22 Dec controls audit): the Data heading menu, Text → number on text, formula
//! measures that name their table or are worked out from another page, KPI cards of formula measures, Chart this result, Send
//! to report, the status bar's Model link, and a dimmed ribbon button that now says why when pressed.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::shell6::MeasuresAction;
use crate::ui::tests::{open_tab, parquet_source, settle, test_app};
use crate::ui::v6::column_menu::{self, words as cm, ColPick};
use micro_parquet::commands::CommandId;
use micro_parquet::kpi::{KpiSource, KpiSpec};
use micro_parquet::model::SavedFormulaMeasure;
use micro_parquet::models::PivotAgg;
use micro_parquet::report_studio::DesignBlockKind;
use micro_parquet::shell6::Panel6;
use polars::prelude::{NamedFrom, Series};

fn deposits() -> DataFrame {
    DataFrame::new(vec![
        Series::new("Branch".into(), &["Gulshan", "Motijheel", "Agrabad", "Sylhet"]).into(),
        Series::new("Balance".into(), &[12_500_000.0f64, 8_400_000.0, 3_100_000.0, 950_000.0]).into(),
        Series::new("Rate_Pct".into(), &[6.25f64, 9.5, 4.0, 7.0]).into(),
        Series::new("Amount_Text".into(), &["1,200", "300", "45.5", "10"]).into(),
        Series::new("Segment_Code".into(), &["A1", "B2", "C3", "D4"]).into(),
    ])
    .expect("frame")
}

const TOTAL: f64 = 12_500_000.0 + 8_400_000.0 + 3_100_000.0 + 950_000.0;

fn pump(rig: &mut Rig, what: &str, done: &dyn Fn(&Rig) -> bool) {
    for _ in 0..600 {
        rig.input.time = Some(rig.input.time.unwrap_or(0.0) + 1.0);
        rig.draw(1);
        if done(rig) && !rig.app.jobs.any_busy() {
            rig.draw(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("{}: '{what}' timed out (status: {})", rig.what, rig.app.status_message);
}

/// The new shell on the Data page with "alco_deposits" open as table t1 of a project.
fn rig(name: &str) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    let src = parquet_source(&app.paths.root_dir.clone(), "alco_deposits", deposits());
    open_tab(&mut app, src, vec![]);
    if let Some(t) = app.tabs.get_mut(0) {
        t.title = "alco_deposits".to_string();
    }
    app.project.active = true;
    let id = app.tabs[0].id;
    app.project.keys.insert(id, "t1".to_string());
    app.activate_panel6(Panel6::Data);
    let (ctx, input) = screen(1.0, 1440.0, 900.0);
    let mut r = Rig { app, ctx, input, what: name.to_string() };
    r.draw(3);
    r
}

fn with_measure(r: &mut Rig, name: &str, formula: &str) {
    r.app.project.model.formula_measures.push(SavedFormulaMeasure { name: name.into(), formula: formula.into(), meta: Default::default() });
    r.draw(2);
}

fn explain(r: &mut Rig, name: &str) -> Result<micro_parquet::formula_measures::Explanation, String> {
    r.app.shell6.explain_for = name.into();
    r.app.shell6.measure_explain = None;
    r.app.apply_measures_action(MeasuresAction::Explain(name.into()))?;
    settle(&mut r.app);
    r.app.shell6.measure_explain.clone().unwrap_or_else(|| Err("no answer".into()))
}

fn number(x: &micro_parquet::formula_measures::Explanation) -> f64 {
    x.value.as_number().expect("a number")
}

#[test]
fn q3b_heading_menu_has_the_prototypes_lines_and_they_run() {
    let mut r = rig("q3b_menu");
    let tab_id = r.app.tabs[0].id;
    // the menu opens and draws (the old ▾ popup panicked a debug build: a negative width)
    column_menu::open(&r.ctx, tab_id, "Balance", egui::pos2(300.0, 200.0));
    r.draw(2);
    assert!(column_menu::current(&r.ctx).is_some_and(|m| m.column == "Balance"), "open");
    // Fill Down and Unpivot are dimmed with a hint; Remove refuses nothing here (no control column)
    assert_eq!(r.app.column_pick_block("Balance", ColPick::FillDown).as_deref(), Some(cm::NOT_BUILT));
    assert_eq!(r.app.column_pick_block("Balance", ColPick::Unpivot).as_deref(), Some(cm::NOT_BUILT));
    assert!(r.app.column_pick_block("Balance", ColPick::ToNumber).is_some_and(|m| m.contains("not text")));
    assert!(r.app.column_pick_block("Amount_Text", ColPick::ToNumber).is_none());
    // a dimmed line only says why
    let ctx = r.ctx.clone();
    r.app.run_column_pick(&ctx, "Balance", ColPick::FillDown);
    assert_eq!(r.app.status_message, cm::NOT_BUILT);
    assert!(r.app.tabs[0].steps.is_empty());
    // Sort Descending, Change Type ▸ Number, Remove Column: one step each
    r.app.run_column_pick(&ctx, "Balance", ColPick::SortDesc);
    assert!(matches!(r.app.tabs[0].steps.last(), Some(TransformStep::SortRows { levels }) if levels.len() == 1 && levels[0].column == "Balance"), "{:?}", r.app.tabs[0].steps);
    r.app.run_column_pick(&ctx, "Amount_Text", ColPick::ToNumber);
    assert!(matches!(r.app.tabs[0].steps.last(), Some(TransformStep::ConvertToNumber { columns }) if columns == &vec!["Amount_Text".to_string()]));
    r.app.run_column_pick(&ctx, "Segment_Code", ColPick::Remove);
    assert!(matches!(r.app.tabs[0].steps.last(), Some(TransformStep::SelectAndReorderColumns { cols }) if !cols.contains(&"Segment_Code".to_string()) && cols.len() == 4));
    // Esc closes the menu
    column_menu::open(&r.ctx, tab_id, "Branch", egui::pos2(300.0, 200.0));
    r.draw(1);
    r.input.events.push(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() });
    r.draw(2);
    assert!(column_menu::current(&r.ctx).is_none(), "closed by Esc");
}

#[test]
fn q3b_text_to_number_on_words_stops_and_names_the_value() {
    let mut r = rig("q3b_to_number");
    let ctx = r.ctx.clone();
    r.app.run_column_pick(&ctx, "Branch", ColPick::ToNumber);
    pump(&mut r, "the step runs", &|r| r.app.tabs[0].page_error.is_some());
    let e = r.app.tabs[0].page_error.clone().unwrap_or_default();
    assert!(e.contains("'Branch' has 'Gulshan' in row 1") && e.contains("no value was turned blank"), "{e}");
}

#[test]
fn q3b_a_dimmed_ribbon_button_says_why_when_pressed() {
    let mut r = rig("q3b_ribbon_why");
    r.app.selected_column = None;
    r.app.ws.ribbon.tab = micro_parquet::ribbon::RibbonTab::Transform;
    r.draw(2);
    let at = r.app.ws.ribbon.rects.iter().find(|(n, _)| n == "Text \u{2192} number").map(|(_, r)| r.center()).expect("drawn");
    r.app.status_message.clear();
    r.click_later(at);
    r.draw(2);
    assert_eq!(r.app.status_message, micro_parquet::ribbon::TEXT_NUMBER_NO_COLUMN);
}

#[test]
fn q3b_a_formula_may_name_its_own_table() {
    let mut r = rig("q3b_own_table");
    with_measure(&mut r, "Total_Balance", "SUM(alco_deposits[Balance])");
    let x = explain(&mut r, "Total_Balance").unwrap_or_else(|e| panic!("{e}"));
    assert!((number(&x) - TOTAL).abs() < 1e-6, "{}", number(&x));
    // a name that is no table of the project is still refused
    with_measure(&mut r, "Typo", "SUM(alco_deposit[Balance])");
    assert!(explain(&mut r, "Typo").is_err());
}

#[test]
fn q3b_a_formula_on_plain_columns_works_from_a_visual_tab() {
    let mut r = rig("q3b_from_visual");
    with_measure(&mut r, "Total_Balance", "SUM(Balance)");
    r.app.new_visual();
    pump(&mut r, "the visual opens", &|r| !r.app.chart_tabs.is_empty());
    let vis = r.app.tabs.iter().position(|t| r.app.chart_tabs.contains_key(&t.id)).expect("a visual tab");
    r.app.active_tab = vis;
    r.draw(2);
    let x = explain(&mut r, "Total_Balance").unwrap_or_else(|e| panic!("from the visual tab: {e}"));
    assert!((number(&x) - TOTAL).abs() < 1e-6);
    assert!(x.notes.iter().any(|n| n.contains("Worked out on 'alco_deposits'")), "says which table: {:?}", x.notes);
}

#[test]
fn q3b_a_kpi_card_reads_a_formula_measure() {
    let mut r = rig("q3b_kpi");
    with_measure(&mut r, "Total_Balance", "SUM(alco_deposits[Balance])");
    let card = KpiSpec { title: "Deposits".into(), source: KpiSource::Measure("Total_Balance".into()), ..Default::default() };
    let spec = r.app.kpi_formula_spec(&card).expect("resolves").expect("a formula card");
    assert!(matches!(&spec.source, KpiSource::Value { tab, value } if tab == "t1" && value.agg == PivotAgg::Formula && value.field == "Total_Balance"), "{:?}", spec.source);
    assert_eq!(spec.title, "Deposits", "the card keeps its own title");
    // the Dashboard (and the KPIs page, which draws its cards the same way) resolve it instead of "not in the model"
    let item = micro_parquet::dashboard::DashItem { id: "k1".into(), kind: micro_parquet::dashboard::DashItemKind::Kpi(card), ..Default::default() };
    assert!(r.app.dash_resolve(&item).is_ok(), "{:?}", r.app.dash_resolve(&item).err());
    // the report's measures are worked out on the table they name
    assert_eq!(r.app.report_data_tab_index(), Some(0));
}

#[test]
fn q3b_chart_this_result_and_send_to_report_work_on_a_plain_table() {
    let mut r = rig("q3b_chart_send");
    let ctx = r.ctx.clone();
    assert!(r.app.command_unavailable(CommandId::ChartThis).is_none(), "{:?}", r.app.command_unavailable(CommandId::ChartThis));
    r.app.run_command(&ctx, CommandId::ChartThis);
    pump(&mut r, "the visual opens", &|r| !r.app.chart_tabs.is_empty());
    // Send to report from the table: a Live Table block, on the Report page
    r.app.active_tab = 0;
    r.app.activate_panel6(Panel6::Data);
    r.draw(2);
    r.app.run_command(&ctx, CommandId::SendToReport);
    assert!(r.app.shell6.report.blocks.iter().any(|b| matches!(&b.kind, DesignBlockKind::Table { tab } if tab == "t1")), "{}", r.app.status_message);
    assert_eq!(r.app.shell6.active_panel, Panel6::ReportStudio);
}

#[test]
fn q3b_status_bar_model_link_opens_the_model_page() {
    let mut r = rig("q3b_model_link");
    r.app.open_model_page();
    assert_eq!(r.app.shell6.active_panel, Panel6::Model);
}

/// `Q3B_WRITE_SHOTS=1` writes the column menu (Change Type ▸ open) in light and dark to `target/v6-q3b-shots/<edition>/`.
#[test]
fn q3b_write_shots() {
    if std::env::var("Q3B_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("Q3B_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-q3b-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("folder");
    for dark in [false, true] {
        let mut r = rig("q3b_shot");
        r.app.dark_mode = dark;
        theme::apply_ui_theme(&r.ctx, dark, 1.0);
        r.draw(3);
        let tab_id = r.app.tabs[0].id;
        column_menu::open(&r.ctx, tab_id, "Amount_Text", egui::pos2(420.0, 190.0));
        if let Some(mut m) = column_menu::current(&r.ctx) {
            m.sub = true;
            m.frame = u64::MAX;
            r.ctx.data_mut(|d| d.insert_temp(egui::Id::unique("v6_column_menu"), m));
        }
        r.draw(3);
        settle(&mut r.app);
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("q3b_{}_{dark}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("column-menu{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}
