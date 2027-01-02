//! "Bangladesh Bank reports" on the screen: opened from Home, its choices, a fetch from a made-up website, the result and its tables.

use crate::ui::prelude::*;
use crate::ui::render_tests::{assert_dialog_fits, screen};
use crate::ui::render_tests_p4::{click_text, Rig};
use crate::ui::tests::test_app;
use crate::ui::v6::bb_fetch::Back;
use crate::ui::v6::words::{bb_fetch as w, home};
use crate::ui::v6_viewer_tests::{shot, wait};
use micro_parquet::bb_data::net::{Source, Unreachable, Want};
use micro_parquet::bb_data::run::Report;
use micro_parquet::shell6::Panel6;

pub(super) struct Fake;
impl Source for Fake {
    fn get(&self, url: &str, _: Option<(&str, &str)>, _: Want, _: &dyn Fn() -> bool) -> anyhow::Result<Vec<u8>> {
        if !url.contains("treasury") {
            return Err(Unreachable("www.bb.org.bd did not answer. Check the internet connection.".into()).into());
        }
        let row = |cells: &str, t: &str| format!("<tr>{}</tr>", cells.split('|').map(|c| format!("<{t}>{c}</{t}>")).collect::<String>());
        Ok(format!(
            "<html><table>{}{}{}</table></html>",
            row("Issue date *|ISIN Number|Remaining Maturity (aprx)|Tenor and name|Bids received|Bids accepted", "th"),
            row("No of bids|Face value (Cr.Tk.)|Range of yields (%)|No of bids|Face value (Cr.Tk.)|Sale value (Cr.Tk.)|Range of yields (%)|Weighted average Price (taka)|Cut off yield (%)|Standard/ Devolvement Yield (%)", "th"),
            row("28/12/2026|BD0909127278|91 days|91 days T.Bill|352|9113.57|8.6402-9.9996|291|3000.00|2935.21|8.6402-8.9602|97.8402|8.9602|", "td"),
        )
        .into_bytes())
    }
}

fn rig(name: &str) -> Rig {
    let mut app = test_app(name);
    app.dark_mode = false;
    let (ctx, input) = screen(1.0, 1400.0, 860.0);
    theme::apply_ui_theme(&ctx, false, 1.0);
    let mut rig = Rig { app, ctx, input, what: name.to_string() };
    rig.app.activate_panel6(Panel6::Home);
    let p = rig.draw(3);
    click_text(&mut rig, &p, home::PILL_BB, egui::Rect::EVERYTHING);
    rig.draw(3);
    assert!(rig.app.shell6.bb_fetch.open, "the button on Home opens the window");
    rig
}

/// The picture in both themes (`VIEWER_WRITE_SHOTS=1`).
fn both(r: &mut Rig, name: &str) {
    r.input.time = Some(r.input.time.unwrap_or(10.0));
    for dark in [true, false] {
        r.app.dark_mode = dark;
        theme::apply_ui_theme(&r.ctx, dark, 1.0);
        r.draw(2);
        shot(r, name);
    }
}

fn press(r: &mut Rig, name: &str) {
    let all = r.app.shell6.bb_fetch.rects.clone();
    let p = all.iter().find(|(n, _)| n == name).map(|(_, x)| x.center()).unwrap_or_else(|| panic!("no '{name}' in {all:?}"));
    r.step(vec![egui::Event::PointerMoved(p)]);
    r.click_later(p);
    r.draw(2);
}

#[test]
fn bb_the_window_fetches_says_how_it_went_and_opens_a_table() {
    let mut r = rig("bb_fetch");
    assert_dialog_fits(&r.ctx, w::TITLE, "at first");
    both(&mut r, "bb-fetch-start");
    press(&mut r, "Main");
    assert!(!r.app.jobs.any_busy(), "no folder yet: the button is greyed");
    let folder = r.app.paths.root_dir.join("BB");
    r.app.shell6.bb_fetch.folder = Some(folder.clone());
    r.app.shell6.bb_fetch.site = Some(|| Box::new(Fake));
    r.app.shell6.bb_fetch.back = Back::Months(3);
    press(&mut r, Report::Borrowing.name());
    press(&mut r, "Main");
    wait(&mut r);
    let d = &r.app.shell6.bb_fetch;
    assert_eq!(d.done.iter().map(|d| (d.report, d.error.is_none())).collect::<Vec<_>>(), [(Report::Auctions, true), (Report::Remittance, false), (Report::Weekly, false), (Report::Major, false)]);
    assert_eq!(r.app.settings.bb_folder, Some(folder.display().to_string()), "the folder is kept for next time");
    // nothing was open, so the ready project opens by itself, behind the window with the result
    opened(&mut r);
    let analysis = folder.join("Bangladesh Bank analysis").with_extension(micro_parquet::edition::PROJECT_EXT);
    assert_eq!(r.app.project.path.as_deref(), Some(analysis.as_path()));
    assert_eq!(r.app.shell6.active_panel, Panel6::DashboardStudio);
    assert!(r.app.shell6.bb_fetch.open && r.app.project.dashboard.is_some());
    assert_dialog_fits(&r.ctx, w::TITLE, "with its result");
    both(&mut r, "bb-fetch-result");
    press(&mut r, &format!("Open {}", Report::Auctions.name()));
    wait(&mut r);
    assert!(!r.app.shell6.bb_fetch.open);
    let tabs = r.app.tabs.len();
    // fetched again with the table added to the project: the work is not closed, and the status line says to refresh the table
    r.app.open_bb_fetch();
    r.draw(3);
    press(&mut r, "Main");
    wait(&mut r);
    assert!(r.app.status_message.contains(w::STALE), "{}", r.app.status_message);
    assert_eq!(r.app.tabs.len(), tabs);
    // the button for the project asks first
    press(&mut r, &format!("Open {}", w::ANALYSIS));
    assert!(r.app.project.prompt.is_some(), "{}", r.app.status_message);
}

fn opened(r: &mut Rig) {
    for _ in 0..50 {
        wait(r);
        if r.app.status_message.contains("opened") {
            return;
        }
    }
    panic!("the project did not open: {}", r.app.status_message);
}
