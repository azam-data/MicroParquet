//! v6 G3d: one text can make a pivot or visual and put it on the dashboard or report (two passes), and a page's delete line also
//! takes its KPI cards when the KPIs lines no longer list them. The commands are tested in the G3b and G3c files.

use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::step_editor::Pane;
use crate::ui::v6::words::steplog as w;
use crate::ui::v6_e4_tests::{pane, press, set_text};
use crate::ui::v6_e2_tests::rect_of;
use crate::ui::v6_g3a_tests::{pages_rig, pump};
use micro_parquet::commands::CommandId;

fn reopen(r: &mut Rig) {
    r.app.run_command(&r.ctx, CommandId::StepEditor);
    r.draw(3);
    let p = rect_of(r, "page:All").center();
    r.click(p);
    r.draw(3);
}

fn refused(r: &Rig, needle: &str) {
    assert!(matches!(pane(r), Pane::Message { ok: false, ref text } if text.contains(needle)), "{:?}", pane(r));
}

const PIVOT: &str = "Pivot.Add(\"Balance by branch\", \"Loans\", rows = [\"Branch\"], values = [{agg = \"Sum\", field = \"Balance\", weight_col = none}])\n";
const MEAS: &str = "Measure.Add(\"Total\", \"SUM(Loans[Balance])\")\n";
const DASH: &str = "Dashboard.Settings(\"Board\")\nDashboard.AddPage(\"Overview\", layout = \"Columns\")\n";
const CARD: &str = "Dashboard.AddCard(\"Branches\", \"Overview\", kind = \"Pivot\", content = \"Balance by branch\")\n";

#[test]
fn g3d_a_card_can_show_a_pivot_made_by_the_same_text() {
    let mut r = pages_rig("g3d_two_pass", false, "All");
    // the card comes before nothing: the pivot is not open yet, and the kind is checked against the line that makes it
    set_text(&mut r, &format!("{DASH}{CARD}"));
    press(&mut r, w::CHECK);
    refused(&r, "no open table is named \"Balance by branch\"");
    set_text(&mut r, &format!("{PIVOT}{DASH}{}", CARD.replace("kind = \"Pivot\"", "kind = \"Chart\"")));
    press(&mut r, w::CHECK);
    refused(&r, "its tab is a pivot made by this text");
    set_text(&mut r, &format!("{PIVOT}{DASH}{CARD}"));
    press(&mut r, w::CHECK);
    assert!(matches!(pane(&r), Pane::Message { ok: true, .. }), "{:?}", pane(&r));
    press(&mut r, w::APPLY);
    pump(&mut r, "the card is put on the page once the pivot is open", &|r| r.app.project.dashboard.as_ref().is_some_and(|d| d.pages.first().is_some_and(|p| !p.items.is_empty())));
    let d = r.app.project.dashboard.clone().expect("a dashboard");
    assert_eq!(d.pages[0].items.len(), 1, "{}", r.app.status_message);
    let key = match &d.pages[0].items[0].kind {
        micro_parquet::dashboard::DashItemKind::Pivot(k) => k.clone(),
        other => panic!("{other:?}"),
    };
    assert!(!key.contains('\u{1}') && r.app.project.keys.values().any(|k| *k == key), "the card holds the pivot tab's real key: {key:?}");
}

#[test]
fn g3d_deleting_a_page_takes_its_kpi_cards_when_the_kpis_lines_drop_them() {
    let mut r = pages_rig("g3d_delete_page", false, "All");
    r.app.project.model.formula_measures.push(micro_parquet::model::SavedFormulaMeasure { name: "Total".into(), formula: "SUM(Loans[Balance])".into(), meta: Default::default() });
    set_text(&mut r, &format!("{MEAS}{DASH}Kpi.Add(\"Total loans\", \"Overview\", source = {{Measure = \"Total\"}})\n"));
    press(&mut r, w::APPLY);
    let cards = |r: &Rig| r.app.project.dashboard.as_ref().map_or(0, |d| d.pages.iter().map(|p| p.items.len()).sum::<usize>());
    assert_eq!(cards(&r), 1, "{}", r.app.status_message);
    reopen(&mut r);
    // the page goes but its KPI line stays: refused
    set_text(&mut r, "Measure.Add(\"Total\", \"SUM(Loans[Balance])\")\nDashboard.Settings(\"Board\")\nKpi.Add(\"Total loans\", \"Overview\", source = {Measure = \"Total\"})\n");
    press(&mut r, w::CHECK);
    refused(&r, "KPI cards the KPIs lines still list");
    // both go: the page and its card
    set_text(&mut r, &format!("{MEAS}Dashboard.Settings(\"Board\")\n"));
    press(&mut r, w::CHECK);
    assert!(matches!(pane(&r), Pane::Message { ok: true, .. }), "{:?}", pane(&r));
    press(&mut r, w::APPLY);
    assert_eq!((r.app.project.dashboard.as_ref().map(|d| d.pages.len()), cards(&r)), (Some(0), 0), "{}", r.app.status_message);
    r.app.undo_across_panels();
    assert_eq!(cards(&r), 1, "Undo brings the page and its card back");
}
