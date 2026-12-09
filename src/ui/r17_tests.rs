//! R17: the banking and ALM tools sit in Data's Analyse menu (the plan's item #11). In the new shell the Analyse menu is drawn in
//! the Data panel's toolbar only, never in the top bar or in another panel; every banking command is in it, grouped under its
//! heading; running one from anywhere takes the window to Data. Pivotry's Analyse menu has the general tools only.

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

#[test]
fn r17_the_analyse_menu_is_in_the_data_toolbar_only_and_holds_every_banking_tool() {
    let has = |panel: Panel6| shell_panel_bar(panel).unwrap_or_default().iter().any(|(i, _)| *i == BarItem::Menu(MenuKind::Analyse));
    assert!(has(Panel6::Data), "Data's toolbar has the Analyse menu");
    assert!(!has(Panel6::Visuals) && !has(Panel6::Model), "only Data has the Analyse menu");
    let analyse = analyse_commands();
    for c in cmds::in_group(CommandGroup::Banking) {
        assert!(analyse.contains(&c.id), "{:?} ({}) is in Data ▸ Analyse", c.id, c.title);
        for panel in [Panel6::Visuals, Panel6::Model] {
            assert!(!panel_commands(panel).contains(&c.id), "{:?} is not in the {panel:?} toolbar", c.id);
        }
        assert_eq!(micro_parquet::workspace::home_view(c.id), Some(micro_parquet::workspace::View::Data), "{:?} works in Data", c.id);
    }
    // the headings: the banking sections (MicroParquet) or the general tools (Pivotry), then the data checks
    let subs: Vec<&str> = menu_entries(MenuKind::Analyse).iter().filter_map(|e| if let MenuEntry::Sub(n, _) = e { Some(*n) } else { None }).collect();
    if micro_parquet::edition::HAS_BANKING {
        assert_eq!(subs, ["Treasury & ALM", "Loans & credit", "Islamic window", "Reports", "Data checks"]);
    } else {
        assert!(subs.is_empty(), "Pivotry's Analyse menu is a plain list: {subs:?}");
        for id in [CommandId::MomVariance, CommandId::TopMovers, CommandId::Packs, CommandId::DqScorecard, CommandId::SavedRuns] {
            assert!(analyse.contains(&id), "{id:?} is in Pivotry's Analyse menu");
        }
    }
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
    for panel in [Panel6::Data, Panel6::Visuals, Panel6::Model, Panel6::Home] {
        rig.app.activate_panel6(panel);
        rig.draw(3);
        let at = rig.app.ws.bar_rects.iter().find(|(n, _)| n == "Analyse").map(|(_, r)| *r);
        if panel == Panel6::Data {
            let r = at.unwrap_or_else(|| panic!("Data draws Analyse: {:?}", rig.app.ws.bar_rects.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>()));
            assert!(r.top() >= theme::SHELL_TOP_BAR_H - 0.5, "Analyse is in the panel's toolbar row, under the top bar: {r:?}");
        } else {
            assert!(at.is_none(), "{panel:?} has no Analyse menu");
        }
    }
}

#[cfg(feature = "banking")]
#[test]
fn r17_a_click_through_data_analyse_opens_the_gap_ladder_in_data() {
    use crate::ui::render_tests_p4::click_text;
    use eframe::egui;
    let mut rig = rig("r17_click_gap_ladder");
    rig.app.activate_panel6(Panel6::Data);
    let p = rig.draw(3);
    let analyse = rig.app.ws.bar_rects.iter().find(|(n, _)| n == "Analyse").map(|(_, r)| *r).expect("Analyse is drawn");
    let p = click_text(&mut rig, &p, "Analyse", analyse);
    for head in ["Treasury & ALM", "Loans & credit", "Islamic window", "Reports", "Data checks"] {
        assert!(p.boxes.iter().any(|(t, _)| t.contains(head)), "the menu shows {head}");
    }
    // hover the heading to open its list, then pick the tool
    let head = p.boxes.iter().filter(|(t, _)| t.contains("Treasury & ALM")).map(|(_, b)| *b).last().expect("heading");
    rig.step(vec![egui::Event::PointerMoved(head.center())]);
    let p = rig.draw(3);
    let p = click_text(&mut rig, &p, "Liquidity gap ladder", egui::Rect::EVERYTHING);
    let _ = p;
    rig.draw(2);
    assert_eq!(rig.app.shell6.active_panel, Panel6::Data, "the tool opens in Data");
    assert_ne!(rig.app.active_tool, crate::app::ActiveToolModal::None, "the gap ladder dialog is open");
}

#[test]
fn r17_auto_explore_is_one_step_of_the_shared_undo() {
    // (it had its own one-step undo that nothing called; now Ctrl+Z, or Undo in Visuals, puts the old dashboard back)
    let mut rig = rig("r17_explore_undo");
    assert!(rig.app.project.dashboard.is_none());
    rig.app.explore_tab(0);
    let start = std::time::Instant::now();
    while rig.app.project.dashboard.is_none() {
        assert!(start.elapsed() < std::time::Duration::from_secs(60), "Auto-Explore timed out");
        rig.draw(1);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    rig.app.undo_across_panels();
    assert!(rig.app.project.dashboard.is_none(), "undo takes the explored dashboard away: {}", rig.app.status_message);
    assert_eq!(rig.app.status_message, "Undid: Auto-Explore.");
    rig.app.redo_across_panels();
    assert!(rig.app.project.dashboard.as_ref().is_some_and(|d| d.title.starts_with("Explore: ")), "redo brings it back");
}
