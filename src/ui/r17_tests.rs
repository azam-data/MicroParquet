//! R17: the banking and ALM tools sit in Data's Analyse menu (the plan's item #11). v6 D1: in the new shell they are the Data
//! ribbon's Analyse tab (MicroParquet only), never in the top bar or in another panel; every banking command is in it, grouped
//! under its heading; running one from anywhere takes the window to Data. Pivotry's general tools are in View ▸ Quick Analytics.

use crate::ui::ds0_harness::canonical_frame;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use crate::ui::theme;
use micro_parquet::commands::{self as cmds, CommandGroup, CommandId};
use micro_parquet::shell6::Panel6;
use micro_parquet::workspace::{menu_entries, shell_panel_bar, BarItem, MenuEntry, MenuKind};

fn rig(name: &str) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    let src = parquet_source(&app.paths.root_dir.clone(), if micro_parquet::edition::HAS_BANKING { "loans" } else { "sales" }, canonical_frame());
    open_tab(&mut app, src, vec![]);
    let (ctx, input) = screen(1.25, 1536.0 / 1.25, 864.0 / 1.25);
    let mut rig = Rig { app, ctx, input, what: name.to_string() };
    rig.draw(2);
    rig
}

/// The commands a panel's toolbar reaches: its buttons and everything in its menus.
fn panel_commands(panel: Panel6) -> Vec<CommandId> {
    let mut v = Vec::new();
    for (item, _) in shell_panel_bar(panel).unwrap_or_default() {
        match item {
            BarItem::Cmd(id) => v.push(id),
            BarItem::Menu(m) => {
                for e in menu_entries(m) {
                    match e {
                        MenuEntry::Cmd(id) => v.push(id),
                        MenuEntry::Sub(_, ids) => v.extend(ids),
                        MenuEntry::Separator => {}
                    }
                }
            }
        }
    }
    v
}

fn analyse_commands() -> Vec<CommandId> {
    let mut v = Vec::new();
    for e in menu_entries(MenuKind::Analyse) {
        match e {
            MenuEntry::Cmd(id) => v.push(id),
            MenuEntry::Sub(_, ids) => v.extend(ids),
            MenuEntry::Separator => {}
        }
    }
    v
}

/// The commands of the ribbon tab `tab` (its buttons and the lines of its menus).
fn ribbon_tab_commands(tab: micro_parquet::ribbon::RibbonTab) -> Vec<CommandId> {
    use micro_parquet::ribbon::{Act, Item, Line};
    let mut v = Vec::new();
    let mut add = |a: &Act| match a {
        Act::Cmd(id) => v.push(*id),
        Act::Cmds(ids) => v.extend_from_slice(ids),
        Act::Later(_) => {}
    };
    for item in micro_parquet::ribbon::items(tab) {
        match &item {
            Item::Button { act, .. } | Item::Check { act, .. } => add(act),
            Item::Menu { lines, .. } => lines.iter().for_each(|l| if let Line::Item(_, a) = l { add(a) }),
            _ => {}
        }
    }
    v
}

#[test]
fn r17_the_analyse_menu_is_in_the_data_toolbar_only_and_holds_every_banking_tool() {
    use micro_parquet::ribbon::RibbonTab;
    assert_eq!(RibbonTab::all().contains(&RibbonTab::Analyse), micro_parquet::edition::HAS_BANKING, "Analyse is a Data ribbon tab in MicroParquet only");
    assert!(shell_panel_bar(Panel6::Visuals).unwrap_or_default().iter().all(|(i, _)| *i != BarItem::Menu(MenuKind::Analyse)));
    assert!(shell_panel_bar(Panel6::Model).unwrap_or_default().iter().all(|(i, _)| *i != BarItem::Menu(MenuKind::Analyse)));
    // (Pivotry's general tools of the group sit in View ▸ Quick Analytics)
    let analyse = ribbon_tab_commands(if micro_parquet::edition::HAS_BANKING { RibbonTab::Analyse } else { RibbonTab::View });
    for c in cmds::in_group(CommandGroup::Banking) {
        assert!(analyse.contains(&c.id), "{:?} ({}) is in Data ▸ Analyse (Pivotry: View ▸ Quick Analytics)", c.id, c.title);
        for panel in [Panel6::Visuals, Panel6::Model] {
            assert!(!panel_commands(panel).contains(&c.id), "{:?} is not in the {panel:?} toolbar", c.id);
        }
        assert_eq!(micro_parquet::workspace::home_view(c.id), Some(micro_parquet::workspace::View::Data), "{:?} works in Data", c.id);
    }
    // the headings: the banking sections (MicroParquet), or the general tools in View ▸ Quick Analytics (Pivotry)
    let menus: Vec<&str> = micro_parquet::ribbon::items(RibbonTab::Analyse).iter().filter_map(|i| if let micro_parquet::ribbon::Item::Menu { title, .. } = i { Some(*title) } else { None }).collect();
    if micro_parquet::edition::HAS_BANKING {
        assert_eq!(menus, ["Treasury & ALM", "Loans & credit", "Islamic window", "Reports", "Data checks"]);
        assert!(analyse.contains(&CommandId::SavedRuns));
    } else {
        let view = ribbon_tab_commands(RibbonTab::View);
        for id in [CommandId::MomVariance, CommandId::TopMovers, CommandId::Packs, CommandId::DqScorecard, CommandId::SavedRuns] {
            assert!(view.contains(&id), "{id:?} is in Pivotry's View ▸ Quick Analytics");
        }
    }
    let _ = analyse_commands();
}

#[test]
fn r17_running_a_banking_tool_from_another_panel_takes_the_window_to_data() {
    let mut rig = rig("r17_run_from_visuals");
    for c in cmds::in_group(CommandGroup::Banking) {
        rig.app.active_tool = crate::app::ActiveToolModal::None;
        rig.app.activate_panel6(Panel6::Visuals);
        rig.draw(2);
        assert_eq!(rig.app.shell6.active_panel, Panel6::Visuals);
        // a tool that cannot run on this table (MoM needs two months) says why and leaves the window where it was
        rig.app.activate_panel6(Panel6::Data);
        let why = rig.app.command_unavailable(c.id).map(|s| s.to_string());
        rig.app.activate_panel6(Panel6::Visuals);
        rig.draw(1);
        let ctx = rig.ctx.clone();
        rig.app.run_command(&ctx, c.id);
        rig.draw(2);
        match why {
            None => assert_eq!(rig.app.shell6.active_panel, Panel6::Data, "{:?} ({}) opens in Data", c.id, c.title),
            Some(why) => {
                assert_eq!(rig.app.shell6.active_panel, Panel6::Visuals, "{:?}: refused, the window stays", c.id);
                assert_eq!(rig.app.status_message, why, "{:?}: the refusal is said", c.id);
            }
        }
    }
}

#[test]
fn r17_the_analyse_menu_is_drawn_in_the_data_toolbar_not_in_the_top_bar() {
    let mut rig = rig("r17_drawn");
    // MicroParquet: the Analyse tab of the Data ribbon; Pivotry: View ▸ Quick Analytics ▾
    let name = if micro_parquet::edition::HAS_BANKING { "Tab Analyse" } else { "Tab View" };
    for panel in [Panel6::Data, Panel6::Visuals, Panel6::Model, Panel6::Home] {
        rig.app.activate_panel6(panel);
        rig.draw(3);
        let at = rig.app.ws.bar_rects.iter().find(|(n, _)| n == name).map(|(_, r)| *r);
        if panel == Panel6::Data {
            let r = at.unwrap_or_else(|| panic!("Data draws {name}: {:?}", rig.app.ws.bar_rects.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>()));
            assert!(r.top() >= theme::SHELL_TOP_BAR_H - 0.5, "it is in the ribbon, under the top bar: {r:?}");
        } else {
            assert!(at.is_none(), "{panel:?} has no Data ribbon");
        }
    }
}

#[cfg(feature = "banking")]
#[test]
fn r17_a_click_through_data_analyse_opens_the_gap_ladder_in_data() {
    let mut rig = rig("r17_click_gap_ladder");
    rig.app.activate_panel6(Panel6::Data);
    rig.draw(3);
    let at = |rig: &Rig, name: &str| rig.app.ws.ribbon.rects.iter().find(|(n, _)| n == name).map(|(_, r)| r.center()).unwrap_or_else(|| panic!("{name} is drawn"));
    let p = at(&rig, "Tab Analyse");
    rig.click_later(p);
    rig.draw(2);
    for head in ["Treasury & ALM \u{25be}", "Loans & credit \u{25be}", "Islamic window \u{25be}", "Reports \u{25be}", "Data checks \u{25be}"] {
        assert!(rig.app.ws.ribbon.rects.iter().any(|(n, _)| n == head), "the Analyse tab shows {head}");
    }
    let p = at(&rig, "Treasury & ALM \u{25be}");
    rig.click_later(p);
    rig.draw(2);
    let p = at(&rig, "Liquidity gap ladder\u{2026}");
    rig.click_later(p);
    rig.draw(2);
    assert_eq!(rig.app.shell6.active_panel, Panel6::Data, "the tool opens in Data");
    assert_ne!(rig.app.active_tool, crate::app::ActiveToolModal::None, "the gap ladder dialog is open");
}

#[test]
fn r17_auto_explore_is_one_step_of_the_shared_undo() {
    // (v6 B1: Auto-Explore shows its plan first; "Add as a dashboard page" adds it, and Ctrl+Z, or Undo, takes it away again)
    let mut rig = rig("r17_explore_undo");
    assert!(rig.app.project.dashboard.is_none());
    rig.app.explore_tab(0);
    let start = std::time::Instant::now();
    while !rig.app.dashboard_ui.rects.iter().any(|(n, _)| n == "Add as a dashboard page") {
        assert!(start.elapsed() < std::time::Duration::from_secs(60), "Auto-Explore timed out");
        rig.draw(1);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let at = rig.app.dashboard_ui.rects.iter().find(|(n, _)| n == "Add as a dashboard page").map(|(_, r)| r.center()).expect("the button");
    rig.step(vec![egui::Event::PointerMoved(at)]);
    rig.draw(2);
    rig.click_later(at);
    rig.draw(3);
    let pages = |r: &Rig| r.app.project.dashboard.as_ref().map(|d| d.pages.iter().map(|p| p.items.len()).sum::<usize>()).unwrap_or(0);
    assert!(pages(&rig) > 0, "the plan's cards are on the dashboard");
    rig.app.undo_across_panels();
    assert_eq!(pages(&rig), 0, "undo takes the explored page away: {}", rig.app.status_message);
    rig.app.redo_across_panels();
    assert!(pages(&rig) > 0, "redo brings it back");
}
