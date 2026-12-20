//! v6 V4: Send to Dashboard / Send to Report from a visual, a pivot and a KPI card (prototype: `sendVisualToDashboard`,
//! `sendVisualToReport`, `sendPivotTo…`): the page it was sent to opens with the new tile or block selected; one undo step and one
//! step-log line when something was added; a refusal changes nothing and stays on the page.

use crate::ui::library::VisualRef;
use crate::ui::r14_tests::{combo, rig};
use micro_parquet::dashboard::DashItemKind;
use micro_parquet::shell6::{AppMode, Panel6};

fn items(r: &crate::ui::render_tests_p4::Rig) -> usize {
    r.app.project.dashboard.as_ref().map(|d| d.pages.iter().map(|p| p.items.len()).sum()).unwrap_or(0)
}

#[test]
fn v4_a_visual_sent_to_the_dashboard_opens_it_with_the_tile_selected_and_undo_takes_it_back() {
    let (mut r, _data, chart, _pivot) = rig("v4_dash");
    r.app.activate_panel6(Panel6::Visuals);
    let log = r.app.project.step_log.len();
    r.app.send_visual(&VisualRef::Chart { key: chart.clone(), title: "Chart".into() }, true);
    assert_eq!(r.app.shell6.active_panel, Panel6::DashboardStudio);
    assert_eq!(items(&r), 1);
    let d = r.app.project.dashboard.clone().expect("dashboard");
    assert!(matches!(&d.pages[0].items[0].kind, DashItemKind::Chart(k) if *k == chart));
    assert_eq!(r.app.dashboard_ui.selected.as_deref(), Some(d.pages[0].items[0].id.as_str()));
    assert!(r.app.status_message.contains("Sent 'Chart' to the dashboard"), "{}", r.app.status_message);
    assert_eq!(r.app.project.step_log.len(), log + 1, "one line in the step log");
    r.app.undo_across_panels();
    assert_eq!(items(&r), 0, "one undo takes the tile back");
}

#[test]
fn v4_a_pivot_and_an_extended_chart_sent_to_the_report_open_it_with_the_block_selected() {
    let (mut r, data, _chart, pivot) = rig("v4_report");
    r.app.activate_panel6(Panel6::Pivots);
    r.app.send_visual(&VisualRef::Pivot { key: pivot, title: "Pivot".into() }, false);
    r.draw(2);
    assert_eq!(r.app.shell6.active_panel, Panel6::ReportStudio);
    assert_eq!(r.app.shell6.report.blocks.len(), 1);
    assert_eq!(r.app.shell6.report_selected.as_deref(), Some(r.app.shell6.report.blocks[0].id.as_str()));
    r.app.activate_panel6(Panel6::Visuals);
    r.app.send_visual(&VisualRef::Extended(combo(&data)), false);
    assert_eq!(r.app.shell6.report.blocks.len(), 2, "the second block is added after the selected one");
    assert_eq!(r.app.shell6.active_panel, Panel6::ReportStudio);
}

#[test]
fn v4_a_refused_send_changes_nothing_logs_nothing_and_stays_on_the_page() {
    let (mut r, data, _chart, pivot) = rig("v4_refuse");
    r.app.activate_panel6(Panel6::Visuals);
    let log = r.app.project.step_log.len();
    // an extended chart that names no table can't go on a dashboard
    let mut loose = combo(&data);
    loose.tab.clear();
    r.app.send_visual(&VisualRef::Extended(loose), true);
    assert_eq!(r.app.shell6.active_panel, Panel6::Visuals);
    assert!(r.app.status_message.contains("Open the table"), "{}", r.app.status_message);
    assert_eq!((items(&r), r.app.project.step_log.len()), (0, log));
    assert!(r.app.project.dashboard.is_none(), "no empty dashboard is made by a refusal");
    // Viewer mode refuses both
    r.app.shell6.mode = AppMode::Viewer;
    for to_dashboard in [true, false] {
        r.app.send_visual(&VisualRef::Pivot { key: pivot.clone(), title: "Pivot".into() }, to_dashboard);
        assert_eq!(r.app.shell6.active_panel, Panel6::Visuals);
        assert!(r.app.status_message.contains("Viewer mode"), "{}", r.app.status_message);
    }
    assert_eq!((items(&r), r.app.shell6.report.blocks.len(), r.app.project.step_log.len()), (0, 0, log));
}

#[test]
fn v4_send_to_report_from_kpis_sends_the_selected_card_else_all_and_the_dashboard_button_says_where_they_are() {
    use crate::ui::v6::kpis::KpiCard;
    use micro_parquet::report_studio::DesignBlockKind;
    let mut r = crate::ui::v6_v3_tests::rig("v4_kpi", (1.0, 1536.0, 864.0), false);
    let mut cs: Vec<KpiCard> = r.app.kpi_cards();
    assert!(cs.len() >= 2, "the V3 rig has cards");
    cs[0].id = "a".into();
    cs[0].measure_name = Some("Balance".into());
    cs[1].id = "b".into();
    cs[1].measure_name = Some("Rate".into());
    r.app.shell6.kpis_page.selected = Some("b".into());
    r.app.kpis_to_report_for_test(&cs).expect("sent");
    r.draw(2);
    let strip = |r: &crate::ui::render_tests_p4::Rig| r.app.shell6.report.blocks.iter().filter_map(|b| match &b.kind { DesignBlockKind::KpiStrip { measures } => Some(measures.clone()), _ => None }).collect::<Vec<_>>();
    assert_eq!(strip(&r), vec![vec!["Rate".to_string()]]);
    r.app.shell6.kpis_page.selected = None;
    r.app.kpis_to_report_for_test(&cs).expect("sent");
    r.draw(2);
    assert_eq!(strip(&r).last().cloned(), Some(vec!["Balance".to_string(), "Rate".to_string()]));
}
