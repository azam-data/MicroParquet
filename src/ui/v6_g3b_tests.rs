//! v6 G3b: the step log editor shows the Pivots, Visuals and KPIs pages as commands, Check reads and checks them, and Apply
//! makes the pages match (a pivot or visual is a tab, a card is on the dashboard). The commands themselves are tested in
//! `tests/v6_g3b_page_steps.rs`.

use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::step_editor::Pane;
use crate::ui::v6::words::steplog as w;
use crate::ui::v6_e2_tests::rect_of;
use crate::ui::v6_e4_tests::{pane, press, set_text};
use crate::ui::v6_g3a_tests::{pages_rig, pump};
use micro_parquet::commands::CommandId;

/// Opens the editor again on `page` and returns its text.
fn reopen(r: &mut Rig, page: &str) -> String {
    r.app.run_command(&r.ctx, CommandId::StepEditor);
    r.draw(3);
    let p = rect_of(r, &format!("page:{page}")).center();
    r.click(p);
    r.draw(3);
    r.app.shell6.step_editor.as_ref().expect("open").text.clone()
}

fn refused(r: &Rig, needle: &str) {
    assert!(matches!(pane(r), Pane::Message { ok: false, ref text } if text.contains(needle)), "{:?}", pane(r));
}

const PIVOT: &str = "Pivot.Add(\"Balance by branch\", \"Loans\", rows = [\"Branch\"], values = [{agg = \"Sum\", field = \"Balance\", weight_col = none}])\n";

#[test]
fn g3b_pivots_are_made_changed_and_deleted_from_the_editor() {
    let mut r = pages_rig("g3b_pivots", false, "Pivots");
    let ed = r.app.shell6.step_editor.as_ref().expect("open");
    assert!(ed.text.starts_with("// The Pivots page as it is now. Apply changes makes the page match these lines.\n"), "{}", ed.text);
    set_text(&mut r, PIVOT);
    press(&mut r, w::CHECK);
    assert!(matches!(pane(&r), Pane::Message { ok: true, ref text } if text.contains("Pivots: 1 item(s)")), "{:?}", pane(&r));
    set_text(&mut r, &PIVOT.replace("rows = [\"Branch\"]", "rows = [\"Nope\"]"));
    press(&mut r, w::CHECK);
    refused(&r, "\"Nope\" is not a column of \"Loans\"");
    set_text(&mut r, &PIVOT.replace("\"Loans\"", "\"Nowhere\""));
    press(&mut r, w::CHECK);
    refused(&r, "no open table is named \"Nowhere\"");
    set_text(&mut r, PIVOT);
    press(&mut r, w::APPLY);
    pump(&mut r, "the pivot opens", &|r| r.app.tabs.len() == 3 && r.app.tab_is_pivot(2) && r.app.tabs[2].cached_slice.height() > 0);
    assert_eq!(r.app.tabs[2].title, "Balance by branch");
    assert!(r.app.project.step_log.iter().any(|l| l.page == "Pivots" && l.change == "New pivot 'Balance by branch'"));
    // the page writes the pivot back as it is; a change of a setting is one undoable change of its tab
    let text = reopen(&mut r, "Pivots");
    assert!(text.contains(PIVOT.trim_end()), "{text}");
    set_text(&mut r, &text.replace("rows = [\"Branch\"]", "rows = [\"Branch\"], column_totals = false"));
    press(&mut r, w::APPLY);
    pump(&mut r, "the pivot is made again", &|r| r.app.tabs[2].steps.last().and_then(|s| s.as_pivot_spec()).is_some_and(|p| !p.column_totals));
    assert_eq!(r.app.project.step_log.last().map(|l| l.page.as_str()), Some("Pivots"));
    r.app.active_tab = 2;
    r.app.undo_steps();
    assert!(r.app.tabs[2].steps.last().and_then(|s| s.as_pivot_spec()).is_some_and(|p| p.column_totals), "Undo takes the change back");
    // a line that is gone deletes the pivot
    let _ = reopen(&mut r, "Pivots");
    set_text(&mut r, "");
    press(&mut r, w::APPLY);
    assert_eq!(r.app.tabs.len(), 2, "{}", r.app.status_message);
    assert!(r.app.project.step_log.iter().any(|l| l.change == "Delete pivot 'Balance by branch'"));
}

const VISUAL: &str = "Visual.Add(\"Loans by branch\", \"Loans\", category = \"Branch\", value = \"Balance\", agg = \"Sum\")\n";

#[test]
fn g3b_visuals_are_made_changed_and_deleted_from_the_editor() {
    let mut r = pages_rig("g3b_visuals", false, "Visuals");
    set_text(&mut r, &VISUAL.replace("\"Branch\"", "\"Nope\""));
    press(&mut r, w::CHECK);
    refused(&r, "\"Nope\" is not a column of \"Loans\"");
    set_text(&mut r, VISUAL);
    press(&mut r, w::APPLY);
    pump(&mut r, "the visual opens", &|r| r.app.tabs.len() == 3 && r.app.chart_tabs.contains_key(&r.app.tabs[2].id));
    let id = r.app.tabs[2].id;
    assert_eq!(r.app.tabs[2].title, "Loans by branch");
    let text = reopen(&mut r, "Visuals");
    assert!(text.contains("Visual.Add(\"Loans by branch\", \"Loans\", category = \"Branch\", value = \"Balance\""), "{text}");
    set_text(&mut r, &text.replace("value = \"Balance\"", "value = \"Balance\", horizontal = true"));
    press(&mut r, w::APPLY);
    assert!(r.app.visual_spec(id).is_some_and(|s| s.horizontal), "{}", r.app.status_message);
    r.app.undo_across_panels();
    assert!(r.app.visual_spec(id).is_some_and(|s| !s.horizontal), "Undo takes the change back");
    let _ = reopen(&mut r, "Visuals");
    set_text(&mut r, "");
    press(&mut r, w::APPLY);
    assert_eq!(r.app.tabs.len(), 2);
    assert!(r.app.chart_tabs.is_empty());
}

const CARD: &str = "Kpi.Add(\"Total loans\", \"Page 1\", source = {Measure = \"Total\"}, unit = \"Crore\")\n";

#[test]
fn g3b_kpi_cards_are_made_changed_and_deleted_from_the_editor() {
    let mut r = pages_rig("g3b_kpis", false, "KPIs");
    r.app.project.model.formula_measures.push(micro_parquet::model::SavedFormulaMeasure { name: "Total".into(), formula: "SUM(Loans[Balance])".into(), meta: Default::default() });
    set_text(&mut r, &CARD.replace("\"Total\"", "\"Nope\""));
    press(&mut r, w::CHECK);
    refused(&r, "the model has no measure [Nope]");
    set_text(&mut r, CARD);
    press(&mut r, w::APPLY);
    let titles = |r: &Rig| -> Vec<(String, String)> {
        r.app.project.dashboard.iter().flat_map(|d| d.pages.iter().flat_map(|p| p.items.iter().filter_map(|i| match &i.kind { micro_parquet::dashboard::DashItemKind::Kpi(k) => Some((p.title.clone(), k.title.clone())), _ => None })).collect::<Vec<_>>()).collect()
    };
    assert_eq!(titles(&r), [("Page 1".to_string(), "Total loans".to_string())], "{}", r.app.status_message);
    let text = reopen(&mut r, "KPIs");
    assert!(text.contains(CARD.trim_end().replace(", unit = \"Crore\"", "").as_str()) || text.contains("Kpi.Add(\"Total loans\", \"Page 1\""), "{text}");
    // a page the dashboard does not have is refused; a changed setting is one undoable change
    set_text(&mut r, &text.replace("\"Page 1\"", "\"Page 9\""));
    press(&mut r, w::CHECK);
    refused(&r, "the dashboard has no page called \"Page 9\"");
    set_text(&mut r, &text.replace("Kpi.Add(\"Total loans\", \"Page 1\"", "Kpi.Add(\"Total loans\", \"Page 1\", decimals = 0"));
    press(&mut r, w::APPLY);
    let decimals = |r: &Rig| r.app.project.dashboard.iter().flat_map(|d| d.pages.iter().flat_map(|p| p.items.iter())).find_map(|i| match &i.kind { micro_parquet::dashboard::DashItemKind::Kpi(k) => Some(k.decimals), _ => None });
    assert_eq!(decimals(&r), Some(0));
    r.app.undo_across_panels();
    assert_eq!(decimals(&r), Some(2), "Undo takes the change back");
    let _ = reopen(&mut r, "KPIs");
    set_text(&mut r, "");
    press(&mut r, w::APPLY);
    assert!(titles(&r).is_empty());
}

#[test]
fn g3b_write_shots() {
    if std::env::var("G3B_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("G3B_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-g3b-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        let mut r = pages_rig("g3b_shot", dark, "Pivots");
        set_text(&mut r, PIVOT);
        press(&mut r, w::APPLY);
        pump(&mut r, "the pivot opens", &|r| r.app.tabs.len() == 3 && r.app.tabs[2].cached_slice.height() > 0);
        let _ = reopen(&mut r, "Pivots");
        for _ in 0..20 {
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.1);
            r.draw(1);
        }
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("g3b_{}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("StepLog-Pivots{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}
