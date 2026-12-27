//! UI revamp render tests: headless egui renders at 1219×686, 1600×900 and 1291×700 pt, by real clicks.
//!
//! The rail and the three views, "Send to report", the empty-screen hints, Ctrl+K with nothing typed, the Settings dialog, the model's
//! step flow and the Model view, and the dashboard editor's toolbar, floating tile panel and empty-page cards.

use crate::ui::layout_tests::Painted;
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::render_tests_p7::SIZES3;
use crate::ui::tests::{parquet_source, settle, test_app};
use micro_parquet::commands::CommandId;
use micro_parquet::dashboard::*;
use micro_parquet::workspace::{ModelStep, SettingsSection, View};
use polars::prelude::{DataFrame, NamedFrom, Series};
use std::collections::HashMap;

fn book(n: usize, regions: &[&str]) -> DataFrame {
    DataFrame::new(vec![
        Series::new("Risk".into(), (0..n).map(|i| ["High", "Medium", "Low"][i % 3].to_string()).collect::<Vec<_>>()).into(),
        Series::new("Region".into(), (0..n).map(|i| regions[i % regions.len()].to_string()).collect::<Vec<_>>()).into(),
        Series::new("Balance".into(), (0..n).map(|i| ((10 + i as i64) * 1_000_000) as f64).collect::<Vec<f64>>()).into(),
    ])
    .expect("frame")
}

fn sum_by(field: &str) -> TransformStep {
    TransformStep::from_pivot_spec(PivotSpec { rows: vec![field.into()], values: vec![PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, weight_col: None, time: None, ..Default::default() }], row_totals: true, column_totals: true, ..Default::default() })
}

/// A project with the data tab "Book", a chart tab on it, a second data tab "Other" and a pivot tab "Other by region".
pub(crate) fn rig_ui(name: &str, ppp: f32, w: f32, h: f32) -> Rig {
    let mut app = test_app(name);
    // this rig runs the dashboard as the edition ships it (units included)
    app.num_format = micro_parquet::edition::default_number_format();
    micro_parquet::paths::set_data_dir_override(Some(app.paths.root_dir.clone()));
    let root = app.paths.root_dir.clone();
    let book_src = parquet_source(&root, "book", book(60, &["Dhaka", "Ctg"]));
    app.create_tab_from_source("Book".into(), book_src, vec![], HashMap::new());
    settle(&mut app);
    app.set_side_tab_visible(crate::ui::steps::RightTab::Chart, true);
    let (ctx, input) = screen(ppp, w, h);
    let mut rig = Rig { app, ctx, input, what: format!("ppp {ppp} {w}x{h}") };
    rig.draw(8);
    rig.app.chart_open_as_chart_tab();
    settle(&mut rig.app);
    let other = parquet_source(&root, "other", book(30, &["Sylhet", "Khulna"]));
    rig.app.create_tab_from_source("Other".into(), other.clone(), vec![], HashMap::new());
    rig.app.create_tab_from_source("Other by region".into(), other, vec![sum_by("Region")], HashMap::new());
    settle(&mut rig.app);
    rig.app.project.active = true;
    for i in 0..rig.app.tabs.len() {
        let id = rig.app.tabs[i].id;
        rig.app.model_ensure_key(id);
    }
    rig.app.switch_view(View::Report);
    rig.draw(5);
    rig
}

fn rect_in(list: &[(String, egui::Rect)], name: &str, what: &str) -> egui::Rect {
    list.iter().find(|(n, _)| n == name).map(|(_, r)| *r).unwrap_or_else(|| panic!("{what}: '{name}' in {:?}", list.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()))
}

pub(crate) fn rail_rect(rig: &Rig, v: View) -> egui::Rect {
    rig.app.ws.rail_rects.iter().find(|(x, _)| *x == v).map(|(_, r)| *r).unwrap_or_else(|| panic!("{}: the rail has {v:?}", rig.what))
}

fn click_name(rig: &mut Rig, list: &[(String, egui::Rect)], name: &str) -> Painted {
    let r = rect_in(list, name, &rig.what.clone());
    rig.click_later(r.center())
}

// ------------------------------------------------------------------------------------------------ the rail and the views

#[test]
fn ui2_a_banking_command_takes_the_window_to_the_data_view_and_a_command_that_cannot_run_leaves_it_where_it_was() {
    let mut rig = rig_ui("ui2_home", SIZES3[0].0, SIZES3[0].1, SIZES3[0].2);
    let what = rig.what.clone();
    assert_eq!(rig.app.view(), View::Report, "{what}");
    rig.app.run_command(&rig.ctx.clone(), CommandId::Filter);
    rig.draw(4);
    assert_eq!(rig.app.view(), View::Data, "{what}: Filter works on a table, so Data is where it opens");
    assert_eq!(rig.app.active_tool, ActiveToolModal::FilterRows, "{what}");
    rig.app.active_tool = ActiveToolModal::None;
    // with no tab at all a command that needs one says so and the view stays
    let mut empty = test_app("ui2_empty");
    let (ctx, input) = screen(SIZES3[0].0, SIZES3[0].1, SIZES3[0].2);
    empty.ws.view = View::Report;
    #[cfg(feature = "banking")]
    empty.run_command(&ctx, CommandId::GapLadder);
    #[cfg(not(feature = "banking"))]
    empty.run_command(&ctx, CommandId::Pivot);
    assert_eq!(empty.ws.view, View::Report, "{what}: the command cannot run with nothing open, and the owner is where they were");
    assert!(empty.status_message.contains("Open a file first"), "{}", empty.status_message);
    let _ = input;
}

// ------------------------------------------------------------------------------------------------ empty screens

#[test]
fn ui5_the_empty_data_page_says_what_to_do_and_its_buttons_work() {
    for (ppp, w, h) in SIZES3 {
        let mut app = test_app("ui5_hints");
        let (ctx, input) = screen(ppp, w, h);
        let mut rig = Rig { app: std::mem::replace(&mut app, test_app("ui5_spare")), ctx, input, what: format!("ppp {ppp} {w}x{h}") };
        let what = rig.what.clone();
        // Data: three cards with the buttons the first screen always had
        let p = rig.draw(4);
        let texts: Vec<String> = p.boxes.iter().map(|(t, _)| t.clone()).collect();
        assert!(texts.iter().any(|t| t == "No data yet"), "{what}: {texts:?}");
        let names: Vec<String> = rig.app.ws.hint_rects.iter().map(|(n, _)| n.clone()).collect();
        assert_eq!(names, vec!["Open file\u{2026}", "Stack files\u{2026}", "Batch convert\u{2026}"], "{what}");
        let old: Vec<(String, egui::Rect)> = rig.ctx.data(|d| d.get_temp(egui::Id::unique("empty_state_rects"))).unwrap_or_default();
        assert_eq!(old.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(), vec!["open", "stack", "batch"], "{what}");
        let rail = rail_rect(&rig, View::Data).right() - 0.5;
        for (_, r) in &rig.app.ws.hint_rects {
            assert!(r.left() >= rail && r.right() <= rig.ctx.content_rect().right() && r.bottom() <= rig.ctx.content_rect().bottom(), "{what}: a card button {r:?} is inside the window");
        }
        // Stack opens the stack dialog
        let list = rig.app.ws.hint_rects.clone();
        click_name(&mut rig, &list, "Stack files\u{2026}");
        assert_eq!(rig.app.active_tool, ActiveToolModal::StackFiles, "{what}");
        rig.app.active_tool = ActiveToolModal::None;
        // v6 M1: the Model page has no empty screen: it draws the open tables and its set-up (src/ui/v6_m1_tests.rs)
    }
}

// ------------------------------------------------------------------------------------------------ Ctrl+K

#[test]
fn ui6_the_empty_search_lists_what_you_used_last_first_then_every_action_and_typing_finds_a_command() {
    // v6 S4: the prototype's search has no RECENT / TRY TYPING headings; the recently used simply come first
    let mut rig = rig_ui("ui6_k", SIZES3[0].0, SIZES3[0].1, SIZES3[0].2);
    let what = rig.what.clone();
    rig.app.recent_commands = vec![CommandId::Pivot, CommandId::Sort];
    rig.app.open_command_palette();
    let p = rig.draw(4);
    let area = rig.ctx.memory(|m| m.area_rect(egui::Id::unique("command_palette"))).expect("the search was drawn");
    let texts: Vec<String> = p.boxes.iter().filter(|(_, b)| area.contains_rect(*b)).map(|(t, _)| t.clone()).collect();
    let pivot = texts.iter().position(|t| t.contains("Pivot")).expect("pivot is listed");
    let sort = texts.iter().position(|t| t.contains("Sort")).expect("sort is listed");
    assert!(pivot < sort, "{what}: the recent commands come first, newest first: {:?}", texts.iter().take(12).collect::<Vec<_>>());
    for gone in ["RECENT", "TRY TYPING", "ALL ACTIONS"] {
        assert!(!texts.iter().any(|t| t == gone), "{what}: the prototype has no '{gone}' heading");
    }
    // the group word at the left of a row is upper case, as in the prototype
    assert!(texts.iter().any(|t| t == "DATA"), "{what}: rows carry their group in capitals");
    for (q, want) in [("as of", "Set the as-of date"), ("settings", "Settings"), ("go to kpis", "Go to KPIs")] {
        rig.app.command_query = q.to_string();
        let p = rig.draw(3);
        assert!(p.boxes.iter().any(|(t, _)| t.contains(want)), "{what}: '{q}' finds '{want}'");
    }
    rig.app.command_query = "zzzz".to_string();
    let p = rig.draw(3);
    assert!(p.boxes.iter().any(|(t, _)| t.contains("No matching commands for \"zzzz\"")), "{what}: says nothing matches");
    rig.app.command_query.clear();
}

// ------------------------------------------------------------------------------------------------ Settings

#[test]
fn ui7_one_settings_dialog_holds_units_and_calendar_choices_and_opens_the_as_of_date() {
    for (ppp, w, h) in SIZES3 {
        let mut rig = rig_ui("ui7_settings", ppp, w, h);
        let what = rig.what.clone();
        rig.app.run_command(&rig.ctx.clone(), CommandId::Settings);
        let p = rig.draw(5);
        assert!(rig.app.ws.settings_open, "{what}");
        crate::ui::render_tests::assert_dialog_fits(&rig.ctx, crate::ui::v6::settings::SETTINGS_TITLE, &what);
        let list = rig.app.ws.settings_rects.clone();
        for s in SettingsSection::ALL {
            assert!(list.iter().any(|(n, _)| n == s.label()), "{what}: the list has '{}'", s.label());
        }
        assert!(p.boxes.iter().any(|(t, _)| t == "Zoom now"), "{what}: it opens on Display, as in the prototype");
        click_name(&mut rig, &list, "Units");
        let p = rig.draw(3);
        assert!(p.boxes.iter().any(|(t, _)| t == "Money shown in"), "{what}: Units has the money unit");
        // Calendar: the fiscal year and the week start are chosen here, and apply at once
        click_name(&mut rig, &list, "Calendar");
        rig.draw(3);
        let list = rig.app.ws.settings_rects.clone();
        for n in ["Fiscal year starts", "Week starts"] {
            assert!(list.iter().any(|(t, _)| t == n), "{what}: Calendar has '{n}'");
        }
        rig.app.switch_view(View::Data);
        rig.draw(2);
        // the as-of section opens the set-up at its step
        let list = rig.app.ws.settings_rects.clone();
        click_name(&mut rig, &list, "As-of date");
        // (the dialog settles its size and place as time passes)
        rig.input.time = Some(rig.input.time.unwrap_or(0.0) + 1.0);
        rig.draw(3);
        let list = rig.app.ws.settings_rects.clone();
        // (the pointer arrives first: egui hit-tests a press against the widgets of the frame before it)
        rig.step(vec![egui::Event::PointerMoved(rect_in(&list, "Change the as-of date", &what).center())]);
        click_name(&mut rig, &list, "Change the as-of date");
        assert!(!rig.app.ws.settings_open, "{what}: the dialog closed");
        assert_eq!(rig.app.active_tool, ActiveToolModal::ModelAsOf, "{what}");
        assert_eq!(rig.app.view(), View::Data, "{what}");
    }
}

// ------------------------------------------------------------------------------------------------ the model's set-up

#[test]
fn ui9_the_model_setup_is_one_window_with_a_strip_of_steps_and_back_and_next() {
    for (ppp, w, h) in SIZES3 {
        let mut rig = rig_ui("ui9_flow", ppp, w, h);
        let what = rig.what.clone();
        rig.app.run_command(&rig.ctx.clone(), CommandId::ModelLinks);
        rig.draw(5);
        assert_eq!(rig.app.view(), View::Model, "{what}: a model command opens in the Model view");
        assert_eq!(rig.app.active_tool, ActiveToolModal::ModelLinks, "{what}");
        let r1 = crate::ui::render_tests::assert_dialog_fits(&rig.ctx, crate::ui::model_flow::MODEL_SETUP_TITLE, &what);
        let flow = rig.app.ws.flow_rects.clone();
        for s in ModelStep::ALL {
            assert!(flow.iter().any(|(n, _)| n == s.label()), "{what}: the strip has '{}': {:?}", s.label(), flow.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>());
        }
        assert!(flow.iter().any(|(n, _)| n == "Back") && flow.iter().any(|(n, _)| n == "Next"), "{what}");
        // Next: Key check, in the same window
        click_name(&mut rig, &flow, "Next");
        rig.draw(4);
        assert_eq!(rig.app.active_tool, ActiveToolModal::ModelKeyCheck, "{what}");
        let r2 = crate::ui::render_tests::assert_dialog_fits(&rig.ctx, crate::ui::model_flow::MODEL_SETUP_TITLE, &what);
        assert!((r1.window.center() - r2.window.center()).length() < 1.5, "{what}: the window stays in the middle: {:?} then {:?}", r1.window, r2.window);
        // a step of the strip: Measures, then Back goes to As-of date
        let flow = rig.app.ws.flow_rects.clone();
        click_name(&mut rig, &flow, "Measures");
        rig.draw(4);
        assert_eq!(rig.app.active_tool, ActiveToolModal::ModelMeasures, "{what}");
        let flow = rig.app.ws.flow_rects.clone();
        assert!(!flow.iter().any(|(n, _)| n == "Next"), "{what}: the last step has no Next");
        click_name(&mut rig, &flow, "Back");
        rig.draw(4);
        assert_eq!(rig.app.active_tool, ActiveToolModal::ModelAsOf, "{what}");
        // without a project the first thing said is that one is needed
        rig.app.active_tool = ActiveToolModal::None;
        rig.app.project.active = false;
        rig.app.run_command(&rig.ctx.clone(), CommandId::ModelSetup);
        assert_eq!(rig.app.active_tool, ActiveToolModal::ModelNoProject, "{what}");
    }
}

// ------------------------------------------------------------------------------------------------ the right panel

#[test]
fn ui11_the_right_panel_has_analytics_and_the_analytics_pane_changes_nothing() {
    let mut rig = rig_ui("ui11_panel", SIZES3[0].0, SIZES3[0].1, SIZES3[0].2);
    let what = rig.what.clone();
    rig.app.switch_view(View::Data);
    let data: Vec<&str> = rig.app.visible_side_tabs().iter().map(|t| t.name()).collect();
    assert!(data.contains(&"Chart") && data.contains(&"Analytics") && !data.contains(&"SQL"), "{what}: v6 P2, the SQL tab is gone: {data:?}");
    // Analytics: the four placeholders, drawn, and no step or setting changed by showing it
    let steps_before: Vec<usize> = rig.app.tabs.iter().map(|t| t.steps.len()).collect();
    rig.app.run_command(&rig.ctx.clone(), CommandId::ToggleAnalytics);
    rig.app.right_tab = crate::ui::steps::RightTab::Analytics;
    let p = rig.draw(4);
    for (name, _) in crate::ui::shell::ANALYTICS_PLACEHOLDERS {
        assert!(p.boxes.iter().any(|(t, _)| t == name), "{what}: the placeholder '{name}' is drawn");
    }
    assert_eq!(rig.app.tabs.iter().map(|t| t.steps.len()).collect::<Vec<_>>(), steps_before, "{what}: nothing changed");
    // the Model view has no right panel
    rig.app.switch_view(View::Model);
    let p = rig.draw(3);
    assert!(!p.boxes.iter().any(|(t, _)| t == "Analytics"), "{what}: no side panel in Model");
}

// ------------------------------------------------------------------------------------------------ the dashboard editor

fn open_dashboard(rig: &mut Rig) {
    rig.app.run_command(&rig.ctx.clone(), CommandId::Dashboard);
    rig.draw(6);
}

fn dash_rects(rig: &Rig) -> Vec<(String, egui::Rect)> {
    rig.app.dashboard_ui.rects.clone()
}

#[test]
fn ui12_the_dashboard_bar_holds_the_prototypes_controls_in_one_row_and_export_opens_each_format_at_three_sizes() {
    for (ppp, w, h) in SIZES3 {
        let mut rig = rig_ui("ui12_dash", ppp, w, h);
        let what = rig.what.clone();
        rig.app.switch_view(View::Data);
        open_dashboard(&mut rig);
        assert_eq!(rig.app.view(), View::Dashboard, "{what}: the dashboard is a view of its own");
        let list = dash_rects(&rig);
        let names = ["Bookmarks", "Bookmark", "Aspect", "Layout", "Templates", "Auto-Explore", "Export", "Present", "Add filter"];
        let row = names.map(|n| rect_in(&list, n, &what));
        let rail = rail_rect(&rig, View::Data).right() - 0.5;
        for r in row {
            assert!(r.right() <= rig.ctx.content_rect().right() + 0.5 && r.left() >= rail, "{what}: {r:?}");
        }
        assert!(row.windows(2).all(|p| (p[0].center().y - p[1].center().y).abs() < 2.0), "{what}: one row");
        assert!(row.windows(2).all(|p| !p[0].intersects(p[1].shrink(0.5))), "{what}: nothing overlaps");
        // Export opens a menu with the three files, each opening the export dialog on that format
        for (item, format) in [("HTML (offline, interactive)", crate::ui::dashboard_export::ExportFormat::Html), ("PowerPoint (.pptx)", crate::ui::dashboard_export::ExportFormat::Pptx), ("PDF", crate::ui::dashboard_export::ExportFormat::Pdf)] {
            let r = rect_in(&dash_rects(&rig), "Export", &what);
            rig.click_later(r.center());
            let list = dash_rects(&rig);
            let r = rect_in(&list, item, &what);
            rig.click_later(r.center());
            let dlg = rig.app.dashboard_ui.export.as_ref().unwrap_or_else(|| panic!("{what}: '{item}' opens the export dialog"));
            assert_eq!(dlg.format, format, "{what}: {item}");
            rig.app.dashboard_ui.export = None;
            rig.draw(2);
        }
    }
}

#[test]
fn ui13_an_empty_page_offers_cards_and_the_card_inspector_sits_right_of_the_page_and_lets_go_on_a_click_elsewhere() {
    for (ppp, w, h) in SIZES3 {
        let mut rig = rig_ui("ui13_tile", ppp, w, h);
        let what = rig.what.clone();
        open_dashboard(&mut rig);
        let list = dash_rects(&rig);
        for n in ["Hint Add chart", "Hint Add table", "Hint Add KPI", "Hint Import design"] {
            assert!(list.iter().any(|(x, _)| x == n), "{what}: the empty page has '{n}': {:?}", list.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>());
        }
        // a KPI card from the card
        let b = rect_in(&list, "Hint Add KPI", &what);
        rig.click_later(b.center());
        rig.draw(4);
        let d = rig.app.project.dashboard.clone().expect("a dashboard");
        assert_eq!(d.pages[0].items.len(), 1, "{what}");
        assert!(matches!(d.pages[0].items[0].kind, DashItemKind::Kpi(_)), "{what}");
        // the new card is selected; the Card Inspector is the right column, inside the window, beside the page
        let list = dash_rects(&rig);
        let panel = rect_in(&list, "Card inspector", &what);
        let area = rect_in(&list, "Page area", &what);
        let screen = rig.ctx.content_rect();
        assert!(panel.right() <= screen.right() + 0.5 && panel.left() >= area.right() - 0.5, "{what}: the inspector {panel:?} is right of the page {area:?}");
        assert!(list.iter().any(|(n, _)| n == "Item title"), "{what}: the inspector has the title box");
        // the pages column is on the left
        assert!(rect_in(&list, "Page 1", &what).right() <= area.left() + 0.5, "{what}: the pages are left of the page");
        // a click on the canvas, away from the card, lets it go
        let tile = rect_in(&list, &format!("Item {}", d.pages[0].items[0].id), &what);
        let away = egui::pos2(area.right() - theme::SPACE_L, area.bottom() - theme::SPACE_L);
        assert!(!tile.contains(away), "{what}: the click is away from the card");
        rig.click_later(away);
        assert!(rig.app.dashboard_ui.selected.is_none(), "{what}: the card is let go");
        let area2 = rect_in(&dash_rects(&rig), "Page area", &what);
        assert!((area2.width() - area.width()).abs() < 1.0, "{what}: the page keeps its width: {area:?} {area2:?}");
    }
}

#[test]
fn ui14_a_chart_item_and_a_pivot_item_side_by_side_show_money_in_the_same_unit() {
    let mut rig = rig_ui("ui14_units", SIZES3[0].0, SIZES3[0].1, SIZES3[0].2);
    let what = rig.what.clone();
    open_dashboard(&mut rig);
    for (menu, title) in [("+ Bar Chart Card", "Chart: "), ("+ Pivot Table Card", "Other by region")] {
        let r = rect_in(&dash_rects(&rig), menu, &what);
        rig.click_later(r.center());
        let p = rig.draw(3);
        let (_, b) = p.boxes.iter().rev().find(|(t, _)| t.contains(title)).cloned().unwrap_or_else(|| panic!("{what}: '{title}' in the list"));
        rig.click_later(b.center());
        rig.draw(8);
    }
    let d = rig.app.project.dashboard.clone().expect("dashboard");
    assert_eq!(d.pages[0].items.len(), 2, "{what}");
    let chart = &rig.app.dashboard_ui.items[&d.pages[0].items[0].id];
    let (divisor, _, unit) = chart.scale.clone().expect("the chart item has its scale");
    let pivot_unit = d.pages[0].items[1].unit.unwrap_or_default();
    let expected = if micro_parquet::edition::HAS_BANKING { "Crore" } else { "" };
    assert_eq!((divisor, unit.as_str()), (pivot_unit.divisor(), expected), "{what}: both are in the edition's unit");
}

#[test]
fn ui13_esc_lets_a_card_go_and_present_hides_the_studio() {
    let (ppp, w, h) = SIZES3[0];
    let mut rig = rig_ui("ui13_panel_close", ppp, w, h);
    let what = rig.what.clone();
    open_dashboard(&mut rig);
    let b = rect_in(&dash_rects(&rig), "Hint Add KPI", &what);
    rig.click_later(b.center());
    rig.draw(4);
    assert!(rig.app.dashboard_ui.selected.is_some(), "{what}: the new card is selected");
    rig.step(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    rig.draw(3);
    assert!(rig.app.dashboard_ui.selected.is_none(), "{what}: Esc lets the card go");
    // Present: the page alone over the window, no inspector; Esc ends it
    let present = rect_in(&dash_rects(&rig), "Present", &what);
    rig.click_later(present.center());
    rig.draw(4);
    assert!(rig.app.dashboard_ui.presentation_mode, "{what}");
    assert!(!dash_rects(&rig).iter().any(|(n, _)| n == "Card inspector"), "{what}: no inspector over the presentation");
    rig.step(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    rig.draw(3);
    assert!(!rig.app.dashboard_ui.presentation_mode, "{what}: Esc ends Present");
}
