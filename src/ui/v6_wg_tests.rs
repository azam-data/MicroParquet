//! The windows the prototype does not draw, on the approved window guide (docs/v6-window-guide-decisions.md): each stands in the centre
//! at every screen size, its preview shows what the button then makes, and four old windows are pages of Settings.

use super::v6_walk_tests::Walk;
use crate::ui::layout_tests::Painted;
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use micro_parquet::commands::CommandId;

const OPEN: &str = "project $T/Book.mpproj\npick $D/branch_master.csv\ntap CSV / Parquet\ntap Lock schema & open\npage Home\npick $D/alco_deposits.csv\ntap CSV / Parquet\ntap Lock schema & open\n";

fn two_tables(name: &str) -> Walk {
    let mut w = Walk::new(name, false, std::env::temp_dir());
    w.run(OPEN).expect("two tables open");
    w
}

fn shows(p: &Painted, text: &str) -> bool {
    p.boxes.iter().any(|(t, _)| t.contains(text))
}

fn windows() -> Vec<CommandId> {
    let all = [
        CommandId::Filter,
        CommandId::Sort,
        CommandId::SplitDate,
        CommandId::SplitColumn,
        CommandId::Unpivot,
        CommandId::KeepTopRows,
        CommandId::CleanBreaks,
        CommandId::Normaliser,
        CommandId::AppendTabs,
        CommandId::JoinTabs,
        CommandId::ExportXlsx,
        CommandId::ExportPdf,
        CommandId::ExportSplit,
        CommandId::SaveMacro,
        CommandId::PythonExport,
        CommandId::SavedRuns,
        CommandId::Packs,
        CommandId::DqScorecard,
        CommandId::MomVariance,
        CommandId::TopMovers,
        CommandId::SplitTables,
        CommandId::ChartBook,
        CommandId::ChartOpenSaved,
        CommandId::ProjectRecent,
    ];
    #[cfg(not(feature = "banking"))]
    let banking = [];
    #[cfg(feature = "banking")]
    let banking = [
        CommandId::Buckets,
        CommandId::GapLadder,
        CommandId::IrrbbLadder,
        CommandId::IrrbbSix,
        CommandId::Liquidity,
        CommandId::BehaviourProfile,
        CommandId::RateProfile,
        CommandId::RateShock,
        CommandId::Duration,
        CommandId::Ftp,
        CommandId::YieldCurves,
        CommandId::Provision,
        CommandId::ClassifyOverdue,
        CommandId::IfrsEcl,
        CommandId::Cl1Summary,
        CommandId::Limits,
        CommandId::Reconcile,
        CommandId::ClMigration,
        CommandId::Audit,
        CommandId::Mudaraba,
    ];
    all.into_iter().chain(banking).collect()
}

#[test]
fn wg_every_window_stands_in_the_centre_and_inside_the_screen_at_each_size() {
    let mut w = two_tables("wg_centre");
    let mut wrong = Vec::new();
    for (scale, width, height) in [(1.0, 1920.0, 1040.0), (1.25, 1536.0 / 1.25, 820.0), (1.0, 1024.0, 700.0)] {
        let (ctx, input) = screen(scale, width, height);
        theme::apply_ui_theme(&ctx, false, 1.0);
        w.r.ctx = ctx;
        w.r.input = input;
        for id in windows() {
            let ctx = w.r.ctx.clone();
            w.r.app.run_command(&ctx, id);
            w.r.draw(5);
            theme::clear_dialog_log(&ctx);
            w.r.draw(1);
            let log = theme::dialog_log(&ctx);
            let Some((title, d)) = log.last() else {
                wrong.push(format!("{id:?} opened no window"));
                continue;
            };
            let off = d.window.center() - d.bounds.center();
            if off.length() > 3.0 || !d.bounds.expand(1.0).contains_rect(d.window) {
                wrong.push(format!("{width}x{height} '{title}': {:?} in {:?}", d.window, d.bounds));
            }
            w.r.app.active_tool = ActiveToolModal::None;
            w.r.draw(1);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn wg_the_preview_says_what_the_button_then_makes() {
    let mut w = two_tables("wg_preview");
    let file = w.r.app.paths.root_dir.join("long.csv");
    std::fs::write(&file, format!("Account,Balance\n{}", (0..250).map(|i| format!("A{i},{i}\n")).collect::<String>())).expect("file");
    w.run(&format!("page Home\npick {}\ntap CSV / Parquet\ntap Lock schema & open\ncmd KeepTopRows\n", file.display())).expect("the window");
    let p = w.r.draw(6);
    assert!(shows(&p, "100 of 250 rows stay"), "the preview counts the rows: {:?}", p.boxes.iter().filter(|(t, _)| t.contains("rows")).collect::<Vec<_>>());
    assert_eq!(w.r.app.tabs[2].total_rows, 250, "a preview changes nothing");
    w.run("tap Keep rows\nwait 100\n").expect("the button");
    assert_eq!(w.r.app.tabs[2].total_rows, 100, "the button makes what the preview said");
}

#[test]
fn wg_sort_lists_calendar_house_colours_and_about_open_their_page_of_settings_and_esc_closes_it() {
    use micro_parquet::workspace::SettingsSection as S;
    let mut w = two_tables("wg_settings");
    for (id, section) in [(CommandId::SortLists, S::SortLists), (CommandId::CalendarSettings, S::Calendar), (CommandId::HouseColours, S::Colours), (CommandId::About, S::About)] {
        let ctx = w.r.ctx.clone();
        w.r.app.run_command(&ctx, id);
        w.r.draw(3);
        assert!(w.r.app.ws.settings_open && w.r.app.ws.settings_section == section, "{id:?}");
        assert_eq!(w.r.app.active_tool, ActiveToolModal::None, "{id:?} opens no window of its own");
        w.act("key", "Escape").expect("Esc");
        assert!(!w.r.app.ws.settings_open, "{id:?}: Esc closes Settings");
    }
}

#[cfg(feature = "banking")]
#[test]
fn wg_the_loan_provision_preview_shows_the_provision_first_and_reconcile_opens_on_two_tables() {
    let mut w = two_tables("wg_bank");
    let file = w.r.app.paths.root_dir.join("loans.csv");
    std::fs::write(&file, "Account,Outstanding,CL_Status\nA1,1000000,BL\nA2,2000000,BL\n").expect("file");
    w.run(&format!("page Home\npick {}\ntap CSV / Parquet\ntap Lock schema & open\ncmd Provision\n", file.display())).expect("the window");
    let p = w.r.draw(6);
    let x = |t: &str| p.boxes.iter().rev().find(|(b, _)| b.as_str() == t).map(|(_, r)| r.left()).unwrap_or_else(|| panic!("the preview shows {t}"));
    assert!(x("Required_Provision_BDT") < x("Statutory_Prov_Rate_Pct"), "the provision stands first");
    assert!(shows(&p, "100.00%"), "a bad loan needs its whole base");
    w.r.app.active_tool = ActiveToolModal::None;
    w.run("cmd Reconcile\n").expect("the window");
    assert_eq!((w.r.app.recon.prev_tab, w.r.app.recon.curr_tab), (1, 2), "the open table is the current period, the one before it the previous");
}
