//! Slicer cards on the Dashboard (docs/v6-slicers-decisions.md): made, clicked, typed in and dragged as a person does, and the numbers of
//! the page's cards after each. `SLICER_WRITE_SHOTS=1` writes pictures to `target/v6-slicer-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, test_app};
use crate::ui::v6::dashboard_slicer::{toggled, words};
use crate::ui::v6_b1_tests::{click, has, rect};
use micro_parquet::dash_columns::CardSpan;
use micro_parquet::dashboard::*;
use micro_parquet::shell6::{AppMode, Panel6};
use micro_parquet::slicers::{SlicerKind, SlicerLook};
use polars::prelude::{col, df, DataType, IntoLazy};

const ROWS: usize = 36;

fn balance(i: usize) -> f64 {
    10_000.0 * (i + 1) as f64
}

fn day(i: usize) -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2026, 1, 1).expect("day") + chrono::Duration::days(10 * i as i64)
}

fn region(i: usize) -> &'static str {
    ["Dhaka", "Khulna", "Sylhet"][i % 3]
}

/// Payments (a flow: a plain sum): 36 rows ten days apart in three regions, with one card that adds up `Amount`.
fn rig(name: &str, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.dark_mode = dark;
    app.shell6.rail_collapsed = true;
    let (ctx, input) = screen(1.0, 1536.0, 864.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).expect("epoch");
    let d = df!(
        "Paid_On" => (0..ROWS).map(|i| (day(i) - epoch).num_days() as i32).collect::<Vec<_>>(),
        "Region" => (0..ROWS).map(region).collect::<Vec<_>>(),
        "Branch" => (0..ROWS).map(|i| format!("Branch {:02}", i % 18 + 1)).collect::<Vec<_>>(),
        "Amount" => (0..ROWS).map(balance).collect::<Vec<f64>>()
    )
    .expect("payments");
    let d = d.lazy().with_column(col("Paid_On").cast(DataType::Date)).collect().expect("dates");
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "Payments", d);
    open_tab(&mut app, src, vec![]);
    app.project.active = true;
    app.open_quick_kpi();
    let mut q = app.shell6.kpis_page.quick.take().expect("the dialog opens on an open table");
    app.quick_pick_column(&mut q, Some("Amount".to_string()));
    app.quick_add(&q).expect("the card is added");
    app.activate_panel6(Panel6::DashboardStudio);
    app.ws.view = micro_parquet::workspace::View::Dashboard;
    app.dashboard_ui.open = true;
    let mut r = Rig { app, ctx, input, what: name.to_string() };
    settle(&mut r);
    r
}

fn page(r: &Rig) -> DashPage {
    r.app.project.dashboard.as_ref().expect("a dashboard").pages[r.app.dashboard_ui.page].clone()
}

/// Until every card and every slicer has its answer.
fn settle(r: &mut Rig) {
    for _ in 0..600 {
        r.draw(1);
        let p = page(r);
        let ui = &r.app.dashboard_ui;
        let items = p.items.iter().filter(|i| !matches!(i.kind, DashItemKind::Slicer(_))).all(|i| ui.items.get(&i.id).is_some_and(|v| v.pending.is_none() && (v.data.is_some() || v.error.is_some())));
        if items && p.filters.iter().all(|f| ui.values.get(&f.id).is_some_and(|v| v.pending.is_none() && !v.sig.is_empty())) {
            r.draw(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("{}: the page never settled", r.what);
}

/// The card's number.
fn total(r: &Rig) -> f64 {
    let id = page(r).items.iter().find(|i| matches!(i.kind, DashItemKind::Kpi(_))).expect("the card").id.clone();
    let Some(ItemData::Kpi(k)) = r.app.dashboard_ui.items[&id].data.as_ref() else { panic!("{}: {:?}", r.what, r.app.dashboard_ui.items[&id].error) };
    k.current.expect("a number")
}

fn sum(keep: impl Fn(usize) -> bool) -> f64 {
    (0..ROWS).filter(|i| keep(*i)).map(balance).sum()
}

fn pick(r: &Rig, i: usize) -> Option<Vec<String>> {
    page(r).state.filter_picks[i].clone()
}

fn choose(r: &mut Rig, select: &str, item: &str) {
    click(r, select);
    let p = r.draw(2);
    let at = p.boxes.iter().rev().find(|(t, _)| t == item).unwrap_or_else(|| panic!("no '{item}' in {select}")).1.center();
    r.click_later(at);
    r.draw(3);
}

/// Presses the `n`th of `of` equal-ish parts of a row of choices by its words.
fn segment(r: &mut Rig, row: &str, label: &str) {
    let area = rect(r, row);
    let p = r.draw(1);
    let at = p.boxes.iter().rev().find(|(t, b)| t == label && area.contains(b.center())).unwrap_or_else(|| panic!("no '{label}' in {row}")).1.center();
    r.click_later(at);
    r.draw(3);
}

/// "+ Slicer Card" on the inspector: the column, how it shows, Add. Returns the card's id.
fn add_card(r: &mut Rig, field: &str, show: &str) -> String {
    click(r, words::ADD);
    choose(r, "Filter field", field);
    segment(r, "Filter show as", show);
    click(r, "Add slicer");
    settle(r);
    page(r).items.last().expect("the new card").id.clone()
}

fn type_end(r: &mut Rig, name: &str, text: &str) {
    click(r, name);
    r.step(vec![egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }]);
    r.step(vec![egui::Event::Text(text.into())]);
    r.step(vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    settle(r);
}

fn drag(r: &mut Rig, from: egui::Pos2, to: egui::Pos2) {
    let b = |pressed, pos| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    r.step(vec![egui::Event::PointerMoved(from)]);
    r.step(vec![b(true, from)]);
    for k in 1..=6 {
        r.step(vec![egui::Event::PointerMoved(from + (to - from) * (k as f32 / 6.0))]); // pointer travel, not a size
    }
    r.step(vec![b(false, to)]);
    settle(r);
}

#[test]
fn slicer_a_click_adds_a_value_takes_it_off_or_replaces_it() {
    let p = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(toggled(true, &p(&["A"]), "B"), Some(p(&["A", "B"])));
    assert_eq!(toggled(true, &p(&["A", "B"]), "A"), Some(p(&["B"])));
    assert_eq!(toggled(true, &p(&["A"]), "A"), None, "none ticked is All");
    assert_eq!(toggled(false, &p(&["A"]), "B"), Some(p(&["B"])));
    assert_eq!(toggled(false, &p(&["A"]), "A"), None, "a second click lets it go");
}

#[test]
fn slicer_a_list_card_filters_the_page_and_changes_its_look() {
    let mut r = rig("slicer_list", false);
    assert_eq!(total(&r), sum(|_| true));
    let id = add_card(&mut r, "Region", "List");
    let p = page(&r);
    assert_eq!((p.filters.len(), p.filters[0].multi, p.has_slicer_card(&p.filters[0].id)), (1, true, true));
    assert!(!has(&r, "Filter Region"), "a slicer with a card is not in the top bar too");
    click(&mut r, &format!("Slicer {id} = Dhaka"));
    settle(&mut r);
    assert_eq!((pick(&r, 0), total(&r)), (Some(vec!["Dhaka".to_string()]), sum(|i| region(i) == "Dhaka")));
    click(&mut r, &format!("Slicer {id} = Sylhet"));
    settle(&mut r);
    assert_eq!(total(&r), sum(|i| region(i) != "Khulna"));
    // the looks: the pick stays, and each look can change it
    segment(&mut r, "Slicer style", "Buttons");
    assert!(matches!(&page(&r).items[1].kind, DashItemKind::Slicer(s) if s.look == SlicerLook::Buttons));
    assert_eq!(pick(&r, 0).map(|p| p.len()), Some(2));
    click(&mut r, &format!("Slicer {id} = Dhaka"));
    settle(&mut r);
    assert_eq!(total(&r), sum(|i| region(i) == "Sylhet"));
    segment(&mut r, "Slicer style", "Dropdown");
    click(&mut r, &format!("Slicer {id}"));
    click(&mut r, "Khulna");
    settle(&mut r);
    assert_eq!(total(&r), sum(|i| region(i) != "Dhaka"));
    r.step(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    r.draw(2);
    // one value at a time keeps the first pick
    click(&mut r, "Slicer several");
    settle(&mut r);
    assert_eq!((page(&r).filters[0].multi, pick(&r, 0)), (false, Some(vec!["Sylhet".to_string()])));
    // the card gone, its slicer is gone, and every row is back; one Undo brings back both
    r.app.dashboard_ui.v6.menu = None;
    let at = rect(&r, &format!("Item {id}")).center();
    r.step(vec![egui::Event::PointerMoved(at)]);
    r.draw(2);
    assert!(!has(&r, &format!("Card immune {id}")), "nothing filters a slicer's card");
    click(&mut r, &format!("Card delete {id}"));
    settle(&mut r);
    assert_eq!((page(&r).items.len(), page(&r).filters.len(), total(&r)), (1, 0, sum(|_| true)));
    r.app.undo_across_panels();
    settle(&mut r);
    assert_eq!((page(&r).items.len(), page(&r).filters.len(), total(&r)), (2, 1, sum(|i| region(i) == "Sylhet")));
}

#[test]
fn slicer_a_long_list_is_searched() {
    let mut r = rig("slicer_search", false);
    let id = add_card(&mut r, "Branch", "List");
    click(&mut r, &format!("Slicer {id} search"));
    r.step(vec![egui::Event::Text("07".into())]);
    r.draw(2);
    assert!(has(&r, &format!("Slicer {id} = Branch 07")) && !has(&r, &format!("Slicer {id} = Branch 01")));
    click(&mut r, &format!("Slicer {id} = Branch 07"));
    settle(&mut r);
    assert_eq!(total(&r), sum(|i| i % 18 == 6));
}

#[test]
fn slicer_a_number_range_is_typed_and_dragged() {
    let mut r = rig("slicer_number", false);
    // a range of words is refused in the dialog
    click(&mut r, words::ADD);
    choose(&mut r, "Filter field", "Region");
    segment(&mut r, "Filter show as", "Range");
    click(&mut r, "Add slicer");
    assert!(page(&r).filters.is_empty(), "a text column has no range");
    r.app.dashboard_ui.v6.menu = None;
    r.draw(2);
    let id = add_card(&mut r, "Amount", "Range");
    assert_eq!((page(&r).filters[0].kind, page(&r).filters[0].multi), (SlicerKind::NumberRange, false));
    let (from, to) = (format!("Slicer {id} From"), format!("Slicer {id} To"));
    type_end(&mut r, &from, "100,000");
    assert_eq!((pick(&r, 0), total(&r)), (Some(vec!["100000".into(), String::new()]), sum(|i| balance(i) >= 100_000.0)));
    type_end(&mut r, &to, "200000");
    assert_eq!(total(&r), sum(|i| (100_000.0..=200_000.0).contains(&balance(i))));
    // the wrong way round, and words, change nothing and say why
    for bad in ["50000", "1 lakh"] {
        type_end(&mut r, &to, bad);
        assert_eq!(pick(&r, 0), Some(vec!["100000".into(), "200000".into()]), "{bad}");
        assert!(!r.app.dashboard_ui.notice.is_empty(), "{bad}: the page says why");
    }
    // the right handle dragged to the end of the data is an open end again
    let h = rect(&r, &format!("Slicer {id} handle 1")).center();
    drag(&mut r, h, h + egui::vec2(400.0, 0.0)); // pointer travel, not a size
    assert_eq!(pick(&r, 0), Some(vec!["100000".into(), String::new()]));
    // the left handle can't pass the right one
    let h = rect(&r, &format!("Slicer {id} handle 0")).center();
    drag(&mut r, h, h + egui::vec2(40.0, 0.0)); // pointer travel, not a size
    let lo: f64 = pick(&r, 0).expect("a pick")[0].parse().expect("a number");
    assert!(lo > 100_000.0 && lo < 360_000.0, "{lo}");
    assert_eq!(total(&r), sum(|i| balance(i) >= lo));
    click(&mut r, &format!("Slicer {id} All"));
    settle(&mut r);
    assert_eq!((pick(&r, 0), total(&r)), (None, sum(|_| true)));
}

#[test]
fn slicer_dates_viewer_mode_bookmarks_and_a_copied_page() {
    let mut r = rig("slicer_date", false);
    let id = add_card(&mut r, "Paid_On", "Range");
    assert_eq!(page(&r).filters[0].kind, SlicerKind::DateRange);
    let from = format!("Slicer {id} From");
    // a reader's copy: the slicer works, the page can't be changed
    r.app.shell6.mode = AppMode::Viewer;
    r.draw(3);
    type_end(&mut r, &from, "01/03/2026");
    let march = chrono::NaiveDate::from_ymd_opt(2026, 3, 1).expect("day");
    let since = sum(|i| day(i) >= march);
    assert_eq!((pick(&r, 0), total(&r)), (Some(vec!["2026-03-01".into(), String::new()]), since), "day first");
    // Present shows the same card, and it still works
    r.app.dashboard_ui.presentation_mode = true;
    r.draw(3);
    r.app.dashboard_ui.presentation_mode = false;
    r.app.shell6.mode = AppMode::Author;
    r.draw(3);
    // a bookmark keeps the range
    let mut d = r.app.project.dashboard.clone().expect("d");
    d.pages[0].save_view("Since March", false).expect("saved");
    d.pages[0].state.filter_picks[0] = None;
    r.app.project.dashboard = Some(d);
    settle(&mut r);
    assert_eq!(total(&r), sum(|_| true));
    click(&mut r, "Bookmarks");
    let name = r.app.dashboard_ui.rects.iter().find(|(n, _)| n.ends_with("Since March")).map(|(n, _)| n.clone()).expect("the bookmark");
    click(&mut r, &name);
    settle(&mut r);
    assert_eq!(total(&r), since);
    // a copy of the page has its own slicer: its card, its pick and its bookmarks follow the copy's filter
    let at = rect(&r, "Page 1").center();
    r.app.dashboard_ui.v6.anchor = egui::Rect::from_min_size(at, egui::Vec2::ZERO);
    r.app.dashboard_ui.v6.menu = Some(crate::ui::v6::dashboard_menus::Menu::Page(0));
    r.draw(2);
    click(&mut r, "Duplicate");
    settle(&mut r);
    let d = r.app.project.dashboard.clone().expect("d");
    assert_eq!((d.pages.len(), r.app.dashboard_ui.page), (2, 1));
    let (a, b) = (&d.pages[0], &d.pages[1]);
    assert_ne!(a.filters[0].id, b.filters[0].id);
    assert!(b.has_slicer_card(&b.filters[0].id));
    assert_eq!((b.views[0].picks[0].0.as_str(), total(&r)), (b.filters[0].id.as_str(), since));
}

#[test]
fn slicer_pills_that_do_not_fit_are_one_more_pill() {
    let mut r = rig("slicer_more", false);
    let key = page(&r).items.first().and_then(|_| r.app.project.keys.values().next().cloned()).expect("the table's key");
    let mut d = r.app.project.dashboard.clone().expect("d");
    for i in 0..MAX_PAGE_FILTERS {
        d.pages[0].add_filter(PageFilter { id: format!("f{i}"), label: format!("Region {i}"), tab: key.clone(), field: "Region".into(), ..Default::default() }).expect("room");
    }
    d.pages[0].state.filter_picks[7] = Some(vec!["Khulna".into()]);
    r.app.project.dashboard = Some(d);
    settle(&mut r);
    assert!(!has(&r, "Filter Region 7") && has(&r, "More filters"));
    click(&mut r, "More filters");
    click(&mut r, "Region 7: Khulna");
    click(&mut r, "Dhaka");
    settle(&mut r);
    assert_eq!((pick(&r, 7), total(&r)), (Some(vec!["Dhaka".to_string()]), sum(|i| region(i) == "Dhaka")));
}

#[test]
fn slicer_an_export_says_what_is_picked() {
    let mut r = rig("slicer_export", false);
    let list = add_card(&mut r, "Region", "List");
    let range = add_card(&mut r, "Amount", "Range");
    click(&mut r, &format!("Slicer {list} = Dhaka"));
    settle(&mut r);
    type_end(&mut r, &format!("Slicer {range} From"), "100000");
    let src = r.app.dash_export_src().expect("ready to export");
    let p = &src.pages[0];
    assert_eq!(p.filter_text, ["Region = Dhaka", "Amount: 100,000 or more"]);
    assert_eq!(p.fixed.len(), 1, "a web page keeps the range as it is set");
    let said: Vec<String> = p.items.iter().filter_map(|i| if let ItemSource::Slicer { words, .. } = &i.source { Some(words.text.clone()) } else { None }).collect();
    assert_eq!(said, ["Region\nDhaka", "Amount\n100,000 or more"]);
    let dir = r.app.paths.temp_dir.clone();
    let html = micro_parquet::dash_export::prepare_html(&src).expect("the web page");
    micro_parquet::dash_export::write_html(&dir.join("d.html"), &html).expect("written");
    if let Ok(keep) = std::env::var("SLICER_KEEP_HTML") {
        std::fs::copy(dir.join("d.html"), keep).expect("kept");
    }
    micro_parquet::dash_export::export_pdf(&src, &dir.join("d.pdf")).expect("a PDF");
    micro_parquet::dash_export::export_pptx(&src, false, &dir.join("d.pptx")).expect("slides");
    micro_parquet::dash_excel::export_excel(&src, &dir.join("d.xlsx")).expect("a workbook");
}

#[test]
fn slicer_write_the_pictures() {
    if std::env::var("SLICER_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("SLICER_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-slicer-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        let mut r = rig("slicer_shot", dark);
        let shoot = |r: &mut Rig, name: &str| {
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("slicer_{}_{name}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        };
        r.app.active_tab = 0;
        r.app.activate_panel6(Panel6::Data);
        r.app.set_side_tab_visible(crate::ui::steps::RightTab::Chart, true);
        r.draw(6);
        r.app.chart_open_as_chart_tab();
        crate::ui::tests::settle(&mut r.app);
        r.app.activate_panel6(Panel6::DashboardStudio);
        r.app.ws.view = micro_parquet::workspace::View::Dashboard;
        r.app.active_tab = 0;
        r.draw(3);
        let ids: Vec<String> = [("Region", "List"), ("Branch", "List"), ("Region", "Buttons"), ("Branch", "Dropdown"), ("Amount", "Range"), ("Paid_On", "Range")].iter().map(|(f, s)| add_card(&mut r, f, s)).collect();
        let chart = r.app.tabs.iter().find(|t| r.app.chart_tabs.contains_key(&t.id)).map(|t| t.id).expect("a chart tab");
        let key = r.app.model_ensure_key(chart);
        let mut d = r.app.project.dashboard.clone().expect("d");
        d.pages[0].items.push(DashItem { id: "c1".into(), kind: DashItemKind::Chart(key), span: Some(CardSpan { cols: 6, height: 250 }), ..Default::default() });
        r.app.project.dashboard = Some(d);
        settle(&mut r);
        click(&mut r, &format!("Slicer {} = Dhaka", ids[0]));
        click(&mut r, &format!("Slicer {} = Sylhet", ids[0]));
        type_end(&mut r, &format!("Slicer {} From", ids[4]), "50000");
        type_end(&mut r, &format!("Slicer {} To", ids[5]), "31/10/2026");
        click(&mut r, &format!("Title {}", ids[0]));
        r.step(vec![egui::Event::PointerMoved(egui::pos2(1.0, 1.0))]);
        settle(&mut r);
        shoot(&mut r, "slicers");
        click(&mut r, words::ADD);
        choose(&mut r, "Filter field", "Amount");
        shoot(&mut r, "add-slicer");
    }
}
