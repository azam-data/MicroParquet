//! "From web" on the screen: opened from Home, a made-up page loaded, a table picked and brought in, then updated by Refresh and from
//! the list. `VIEWER_WRITE_SHOTS=1` writes the pictures.

use crate::ui::prelude::*;
use crate::ui::render_tests::{assert_dialog_fits, screen};
use crate::ui::render_tests_p4::{click_text, Rig};
use crate::ui::tests::test_app;
use crate::ui::v6::web_import::words as w;
use crate::ui::v6::words::home;
use crate::ui::v6_viewer_tests::{shot, wait};
use micro_parquet::jobs::JobCtx;
use micro_parquet::shell6::Panel6;
use micro_parquet::web_import::browser::Browser;
use micro_parquet::web_import::net::{Answer, Source};
use micro_parquet::web_import::saved::Keep;

pub(super) struct Page(pub &'static str);

impl Source for Page {
    fn get(&self, url: &str, _: &JobCtx) -> anyhow::Result<Answer> {
        if self.0.is_empty() {
            anyhow::bail!("www.example.com could not be reached.");
        }
        let row = |c: &str, v: &str| format!("<tr><td>{c}</td><td>{v}</td><td>1,234.5678</td></tr>");
        let head = |t: &str| format!("<thead><tr><th colspan=3>{t}</th></tr><tr><th>Currency</th><th>Bid</th><th>Turnover</th></tr></thead>");
        let more = if self.0 == "126.5" { row("GBP", "159.64") } else { String::new() };
        let page = format!(
            "<html><title>Rates</title><body><table>{}{}</table><table>{}{}{}{more}{}</table></body></html>",
            head("A. Dollar"), row("USD", "125.45"), head("B. Cross rates"), row("EUR", self.0), row("JPY", "0.7707"), "<tr><td colspan=3>Source: a made-up bank</td></tr>"
        );
        Ok(Answer { url: url.into(), kind: "text/html".into(), data: page.into_bytes() })
    }
}

impl Browser for Page {
    fn page(&self, _: &str, _: &JobCtx) -> anyhow::Result<String> {
        anyhow::bail!("no browser")
    }
}

fn press(r: &mut Rig, name: &str) {
    let all = r.app.shell6.web.rects.clone();
    let p = all.iter().find(|(n, _)| n == name).map(|(_, x)| x.center()).unwrap_or_else(|| panic!("no '{name}' in {all:?}"));
    r.step(vec![egui::Event::PointerMoved(p)]);
    r.click_later(p);
    r.draw(2);
}

/// The picture in both themes.
fn both(r: &mut Rig, name: &str) {
    r.input.time = Some(r.input.time.unwrap_or(10.0));
    for dark in [true, false] {
        r.app.dark_mode = dark;
        theme::apply_ui_theme(&r.ctx, dark, 1.0);
        r.draw(2);
        shot(r, name);
    }
}

fn rows(r: &Rig) -> Option<usize> {
    r.app.tabs.first().and_then(|t| t.totals.rows)
}

#[test]
fn web_import_from_home_to_a_table_that_refresh_brings_up_to_date() {
    let mut app = test_app("web_import");
    app.dark_mode = false;
    let (ctx, input) = screen(1.0, 1400.0, 860.0);
    theme::apply_ui_theme(&ctx, false, 1.0);
    let mut r = Rig { app, ctx, input, what: "web_import".into() };
    r.app.activate_panel6(Panel6::Home);
    let p = r.draw(3);
    click_text(&mut r, &p, home::PILL_WEB, egui::Rect::EVERYTHING);
    r.draw(3);
    assert!(r.app.shell6.web.open, "the button on Home opens the window");
    assert_dialog_fits(&r.ctx, w::TITLE, "at first");
    both(&mut r, "web-start");

    r.app.shell6.web.made = Some(|| (Box::new(Page("")), Box::new(Page(""))));
    r.app.shell6.web.address = "www.example.com/rates".into();
    press(&mut r, w::LOAD);
    wait(&mut r);
    assert!(r.app.shell6.web.error.as_ref().is_some_and(|e| e.contains("could not be reached")));
    assert!(r.app.shell6.web.found.is_none());

    r.app.shell6.web.made = Some(|| (Box::new(Page("133.27")), Box::new(Page(""))));
    press(&mut r, w::LOAD);
    wait(&mut r);
    press(&mut r, "Table 2");
    let d = &r.app.shell6.web;
    assert_eq!((d.at, d.name.as_str(), d.heads, d.groups), (1, "B. Cross rates", 1, false));
    r.app.shell6.web.keep = Keep::Rows;
    r.draw(2);
    press(&mut r, w::IMPORT);
    assert!(!r.app.jobs.any_busy(), "no key yet: the button is greyed");
    r.app.shell6.web.keys = vec!["Currency".into()];
    r.draw(3);
    assert_dialog_fits(&r.ctx, w::TITLE, "with a page");
    both(&mut r, "web-page");
    press(&mut r, w::IMPORT);
    wait(&mut r);
    assert!(!r.app.shell6.web.open, "{:?}", r.app.shell6.web.error);
    assert_eq!((r.app.tabs.len(), rows(&r)), (1, Some(2)), "{}", r.app.status_message);
    assert_eq!(r.app.tabs[0].title, "B. Cross rates");
    assert_eq!(r.app.settings.web_tables.len(), 1);

    // Refresh reads the page first
    r.app.shell6.web.made = Some(|| (Box::new(Page("126.5")), Box::new(Page(""))));
    r.app.refresh_data();
    wait(&mut r);
    assert_eq!(rows(&r), Some(3), "{}", r.app.status_message);
    assert!(r.app.status_message.contains("1 added, 1 value changed"), "{}", r.app.status_message);

    // without the internet it keeps what it had, and says so
    r.app.shell6.web.made = Some(|| (Box::new(Page("")), Box::new(Page(""))));
    r.app.refresh_data();
    wait(&mut r);
    assert_eq!(rows(&r), Some(3));
    assert!(r.app.status_message.contains("was not updated") && r.app.status_message.contains("could not be reached"), "{}", r.app.status_message);

    // the list updates it too
    r.app.shell6.web.made = Some(|| (Box::new(Page("127")), Box::new(Page(""))));
    r.app.open_web_import();
    r.app.shell6.web.mine = true;
    r.app.shell6.web.updated.clear();
    r.draw(3);
    press(&mut r, w::UPDATE_ALL);
    wait(&mut r);
    r.draw(2);
    assert_dialog_fits(&r.ctx, w::TITLE, "the list");
    both(&mut r, "web-mine");
    assert!(r.app.shell6.web.updated.iter().all(|(_, o)| o.as_ref().is_ok_and(|o| (o.after, o.changed) == (3, 1))), "{:?}", r.app.shell6.web.updated);
    press(&mut r, &format!("{} B. Cross rates", w::REMOVE));
    assert!(r.app.settings.web_tables.is_empty());
}
