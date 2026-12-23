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

/// Presses the button `name` the page drew this frame.
fn press(r: &mut crate::ui::render_tests_p4::Rig, name: &str) {
    r.draw(2);
    let at = r.app.ws.hint_rects.iter().find(|(n, _)| n == name).map(|(_, x)| x.center()).unwrap_or_else(|| panic!("{}: no '{name}' on the page: {:?}", r.what, r.app.ws.hint_rects.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()));
    r.click(at);
    r.draw(2);
}

/// Every dashboard tile and every report table or chart block finds its tab (none says "Source tab removed").
fn all_found(r: &crate::ui::render_tests_p4::Rig, what: &str) {
    use micro_parquet::report_studio::DesignBlockKind;
    let d = r.app.project.dashboard.clone().expect("a dashboard");
    let tiles: Vec<_> = d.pages.iter().flat_map(|p| p.items.clone()).collect();
    assert_eq!(tiles.len(), 2, "{what}: the visual and the pivot are on the dashboard");
    for it in &tiles {
        if let Err(e) = r.app.dash_resolve(it) {
            panic!("{what}: tile {:?}: {e}", it.kind);
        }
    }
    assert_eq!(r.app.shell6.report.blocks.len(), 2, "{what}: the visual and the pivot are in the report");
    for b in &r.app.shell6.report.blocks {
        let tab = match &b.kind {
            DesignBlockKind::Table { tab } | DesignBlockKind::Chart { tab } => tab.clone(),
            k => panic!("{what}: not a table or chart block: {k:?}"),
        };
        assert!(r.app.dash_index_of_key(&tab).is_some(), "{what}: the block names '{tab}', which is no tab of the project (shown as 'Source tab removed')");
    }
}

/// The owner's way (22 Dec): a saved project from a plain file, a visual made with "+ New Visual" and a pivot, each sent with the
/// Send buttons pressed on the Visuals and Pivots pages, then saved and opened again. The buttons sent the tab's FILE name, which
/// the Dashboard and Report never find; the tests above called `send_visual` with the right key and so missed it.
#[test]
fn v4_the_send_buttons_on_the_pages_name_the_tab_the_dashboard_and_report_find_also_after_reopening() {
    use micro_parquet::models::{PivotAgg, PivotSpec, PivotValue, TransformStep};
    let (mut r, vis_id) = crate::ui::v6_v1_tests::rig("v4_buttons", (1.0, 1536.0, 864.0), false);
    let src = r.app.tabs[0].source.clone();
    let pv = TransformStep::from_pivot_spec(PivotSpec { rows: vec!["Region".into()], values: vec![PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, weight_col: None, time: None, ..Default::default() }], row_totals: true, column_totals: true, ..Default::default() });
    crate::ui::tests::open_tab(&mut r.app, src, vec![pv]);
    // the Visuals page: the visual
    r.app.activate_panel6(Panel6::Visuals);
    r.app.active_tab = r.app.tabs.iter().position(|t| t.id == vis_id).expect("visual tab");
    press(&mut r, crate::ui::v6::visuals::words::TO_DASHBOARD);
    assert_eq!(r.app.shell6.active_panel, Panel6::DashboardStudio, "{}", r.app.status_message);
    r.app.activate_panel6(Panel6::Visuals);
    press(&mut r, crate::ui::v6::visuals::words::TO_REPORT);
    assert_eq!(r.app.shell6.active_panel, Panel6::ReportStudio, "{}", r.app.status_message);
    // the Pivots page: the pivot
    r.app.activate_panel6(Panel6::Pivots);
    press(&mut r, crate::ui::v6::pivots::words::TO_DASHBOARD);
    assert_eq!(r.app.shell6.active_panel, Panel6::DashboardStudio, "{}", r.app.status_message);
    r.app.activate_panel6(Panel6::Pivots);
    press(&mut r, crate::ui::v6::pivots::words::TO_REPORT);
    all_found(&r, "before saving");
    // saved and opened again
    let pfile = r.app.paths.root_dir.join("Sent.mpproj");
    r.app.project.test_pick = Some(pfile.clone());
    r.app.project_save_as(None);
    crate::ui::render_tests_p8::pump_until(&mut r, "the project is saved", &|r| !r.app.project.saving);
    r.app.project_open_path(pfile);
    let draft = r.app.project.sources.take().expect("the Sources dialog");
    r.app.project_start_opening(draft);
    r.app.active_tool = crate::app::ActiveToolModal::None;
    crate::ui::render_tests_p8::pump_until(&mut r, "the project opens", &|r| r.app.project.opening.is_none() && r.app.tabs.len() == 3 && !r.app.jobs.any_busy());
    all_found(&r, "after reopening");
}

/// The Dashboard's own "+ Pivot Table Card" lists the pivots (and only them); "+ Bar Chart Card" lists the visuals.
#[test]
fn v4_the_dashboard_can_place_a_pivot_from_its_own_inspector() {
    let (mut r, _data, _chart, pivot) = rig("v4_dash_pivot");
    r.app.activate_panel6(Panel6::DashboardStudio);
    r.draw(3);
    let at = r.app.dashboard_ui.rects.iter().find(|(n, _)| n == crate::ui::v6::dashboard_inspector::words::ADD_PIVOT).map(|(_, x)| x.center()).expect("+ Pivot Table Card is drawn");
    r.click(at);
    r.draw(3);
    let menu = r.app.dashboard_ui.v6.menu.clone();
    assert!(matches!(menu, Some(crate::ui::v6::dashboard_menus::Menu::AddVisual { pivots: true })), "{menu:?}");
    let pivots: Vec<_> = r.app.dash_source_choices().into_iter().filter(|(_, _, chart)| !chart).collect();
    assert_eq!(pivots.len(), 1, "the pivot is offered");
    assert_eq!(pivots[0].0, pivot);
}

/// A Python chart's toolbar: Copy JSON, Send to Dashboard and Send to Report work, Export offers the PNG picture (its last
/// picture, written as it is) and PowerPoint, and greys HTML, Excel and the chart book with the reason.
#[test]
fn v4_a_python_charts_toolbar_copies_sends_and_exports_its_picture() {
    use crate::ui::v6::visuals::words::{self as vw, Export};
    let (mut r, id) = crate::ui::v6_v1_tests::rig("v4_python_bar", (1.0, 1536.0, 864.0), false);
    let png = r.app.paths.root_dir.join("pic_in.png");
    image::RgbaImage::from_fn(40, 20, |x, _| image::Rgba([x as u8 * 5, 90, 160, 255])).save(&png).expect("a picture");
    let pic = micro_parquet::dashboard::ImageSpec::from_file(&png).expect("read");
    let info = r.app.chart_tabs.get_mut(&id).expect("visual");
    info.data.spec.python = Some(micro_parquet::charts::spec::PythonChart { script: "pivotry.show(fig)".into(), tables: vec![], last: Some(pic.clone()) });
    info.next_spec = None;
    r.app.activate_panel6(Panel6::Visuals);
    r.app.active_tab = r.app.tabs.iter().position(|t| t.id == id).expect("tab");
    assert!(r.app.visual_spec(id).is_some_and(|s| s.python.is_some()));
    // Export: PNG and PowerPoint only
    assert_eq!(vw::export_allowed(Export::Png, true), (true, None));
    assert_eq!(vw::export_allowed(Export::Pptx, true), (true, None));
    for e in [Export::Html, Export::Xlsx, Export::Book] {
        assert_eq!(vw::export_allowed(e, true), (false, Some(vw::PY_PICTURE_ONLY)));
        assert_eq!(vw::export_allowed(e, false), (true, None));
    }
    assert_eq!(vw::export_allowed(Export::Png, false), (false, Some(vw::PNG_LATER)));
    let out = r.app.paths.root_dir.join("pic_out.png");
    r.app.chart.export_path_override = Some(out.clone());
    crate::ui::v6_v1_tests::act(&mut r, id, crate::ui::v6::visuals::VisAct::Export(Export::Png));
    assert_eq!(std::fs::read(&out).expect("written"), pic.png().expect("bytes"), "{}", r.app.status_message);
    // Copy JSON and the Send buttons, pressed on the screen
    press(&mut r, vw::COPY_JSON);
    assert_eq!(r.app.status_message, vw::COPIED);
    press(&mut r, vw::TO_DASHBOARD);
    assert_eq!(r.app.shell6.active_panel, Panel6::DashboardStudio, "{}", r.app.status_message);
    let it = r.app.project.dashboard.as_ref().and_then(|d| d.pages[0].items.first().cloned()).expect("tile");
    assert!(r.app.dash_resolve(&it).is_ok());
    r.app.activate_panel6(Panel6::Visuals);
    press(&mut r, vw::TO_REPORT);
    assert_eq!(r.app.shell6.active_panel, Panel6::ReportStudio, "{}", r.app.status_message);
}
