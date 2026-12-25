//! The Slides page against its design sample (docs/v6-slides-decisions.md): built, changed, frozen, presented and saved by clicks, one
//! undo step each, with numbers that are the engine's own. `SLIDES_WRITE_SHOTS=1` writes the pictures to
//! `target/v6-slides-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests_p4::Rig;
use crate::ui::render_tests_p8::pump_until;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use crate::ui::render_tests::screen;
use crate::ui::theme;
use crate::ui::v6::slides::{words, Act};
use crate::ui::v6::{slides_panel::words as side, slides_windows::words as win};
use micro_parquet::charts::spec::{ChartAgg, ChartSpec, MeasureSpec, StylePreset};
use micro_parquet::charts::visual::{set_type, VisualType};
use micro_parquet::dash_columns::CardSpan;
use micro_parquet::dashboard::{DashItem, DashItemKind, TextSize, TextSpec};
use micro_parquet::shell6::{AppMode, Panel6};
use micro_parquet::slides::content::SlideData;
use micro_parquet::slides::{Cover, LayoutKind, LongTable, TitleFrom, What};
use polars::prelude::{col, df, DataType, IntoLazy};

const PRODUCTS: [&str; 5] = ["Fixed deposit", "Savings", "Current", "Short notice", "Deposit scheme"];

fn balance(i: usize) -> f64 {
    ((i * 7_919) % 9_000 + 100) as f64 * 100_000.0
}

fn deposits() -> DataFrame {
    let n = 400usize;
    let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).expect("epoch");
    let day = (chrono::NaiveDate::from_ymd_opt(2026, 12, 18).expect("day") - epoch).num_days() as i32;
    let d = df!(
        "Account_ID" => (0..n).map(|i| format!("AC{:05}", i + 1)).collect::<Vec<_>>(),
        "As_Of_Date" => vec![day; n],
        "Depositor" => (0..n).map(|i| format!("Depositor {:02}", i % 32)).collect::<Vec<_>>(),
        "Product" => (0..n).map(|i| PRODUCTS[(i / 2) % 5]).collect::<Vec<_>>(),
        "Segment" => (0..n).map(|i| ["Corporate", "Retail", "SME"][i % 3]).collect::<Vec<_>>(),
        "Balance" => (0..n).map(balance).collect::<Vec<f64>>(),
        "Rate_Pct" => (0..n).map(|i| 3.0 + ((i * 37) % 700) as f64 / 100.0).collect::<Vec<f64>>()
    )
    .expect("deposits");
    d.lazy().with_column(col("As_Of_Date").cast(DataType::Date)).collect().expect("date")
}

fn chart_tab(app: &mut MicroParquetApp, src: &TabSource, name: &str, category: &str, t: VisualType) -> String {
    let m = |c: &str, agg, weight: Option<&str>| MeasureSpec { column: Some(c.into()), agg, weight: weight.map(|w| w.into()), ..Default::default() };
    let mut spec = ChartSpec { category: category.into(), by_value: true, top_n: 100, style: Some(StylePreset::default()), measures: vec![m("Balance", ChartAgg::Sum, None)], ..Default::default() };
    set_type(&mut spec, t, (t == VisualType::Combo).then(|| m("Rate_Pct", ChartAgg::WeightedAvg, Some("Balance")))).expect("chart form");
    let base = app.tabs[0].id;
    let lf = micro_parquet::engine::compile_tab_lazy(src, &[], &app.paths.temp_dir).expect("base");
    let data = micro_parquet::charts::calc::compute(lf, &spec).expect("chart");
    let (_, chart_src) = micro_parquet::project::chart_tab_source(src, &[], &spec, &app.paths.temp_dir).expect("source");
    crate::ui::ds0_harness::open_named(app, name, chart_src, vec![]);
    let id = app.tabs.last().expect("tab").id;
    app.chart_tabs.insert(id, crate::ui::chart::ChartTabInfo::linked(data, 1.0, 2, String::new(), Some(base), String::new()));
    app.model_ensure_key(id)
}

fn pivot_tab(app: &mut MicroParquetApp, src: &TabSource, name: &str, row: &str) -> String {
    let v = |f: &str, agg, w: Option<&str>| PivotValue { field: f.into(), agg, weight_col: w.map(|w| w.into()), ..Default::default() };
    let step = TransformStep::from_pivot_spec(PivotSpec {
        rows: vec![row.into()],
        values: vec![v("Balance", PivotAgg::Sum, None), v("Rate_Pct", PivotAgg::WeightedAvg, Some("Balance"))],
        row_totals: true,
        column_totals: true,
        ..Default::default()
    });
    crate::ui::ds0_harness::open_named(app, name, src.clone(), vec![step]);
    let id = app.tabs.last().expect("tab").id;
    app.model_ensure_key(id)
}

struct Keys {
    combo: String,
    segments: String,
    depositors: String,
}

/// A deposits table with three KPI cards, two charts, a table of 32 depositors and a dashboard page with all of them; the Slides
/// page is open with no deck.
fn rig(name: &str, dark: bool) -> (Rig, Keys) {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    app.shell6.rail_collapsed = true;
    let (ctx, input) = screen(1.0, 1536.0, 864.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let src = parquet_source(&app.paths.root_dir.clone(), "deposits", deposits());
    open_tab(&mut app, src.clone(), vec![]);
    app.project.active = true;
    app.project.name = "ALCO_December".into();
    for column in ["Balance", "Rate_Pct", "Account_ID"] {
        app.open_quick_kpi();
        let mut d = app.shell6.kpis_page.quick.take().expect("the dialog opens on an open table");
        app.quick_pick_column(&mut d, Some(column.to_string()));
        app.quick_add(&d).expect("the card is added");
    }
    let k = Keys {
        combo: chart_tab(&mut app, &src, "Balance and rate by product", "Product", VisualType::Combo),
        segments: chart_tab(&mut app, &src, "Balance by segment", "Segment", VisualType::Bar),
        depositors: pivot_tab(&mut app, &src, "Depositors", "Depositor"),
    };
    app.active_tab = 0;
    let d = app.project.dashboard.as_mut().expect("the cards made a dashboard");
    d.pages[0].title = "Overview".into();
    let mut add = |id: &str, kind, title: Option<&str>| d.pages[0].items.push(DashItem { id: id.into(), kind, title_override: title.map(|t| t.into()), span: Some(CardSpan { cols: 6, height: 250 }), ..Default::default() });
    add("c1", DashItemKind::Chart(k.combo.clone()), None);
    add("c2", DashItemKind::Chart(k.segments.clone()), None);
    add("p1", DashItemKind::Pivot(k.depositors.clone()), None);
    add("t1", DashItemKind::Text(TextSpec { text: "- Fixed deposits lead the book\n- The **weighted rate** held steady".into(), size: TextSize::Medium, ..Default::default() }), Some("Comments"));
    app.activate_panel6(Panel6::Slides);
    let mut r = Rig { app, ctx, input, what: name.to_string() };
    r.draw(3);
    (r, k)
}

fn find(r: &Rig, name: &str) -> Option<egui::Rect> {
    r.app.shell6.slides_page.rects.iter().rev().find(|(n, _)| n == name).map(|(_, x)| *x)
}

fn rect(r: &Rig, name: &str) -> egui::Rect {
    find(r, name).unwrap_or_else(|| panic!("{}: no '{name}' in {:?}", r.what, r.app.shell6.slides_page.rects.iter().map(|(n, _)| n).collect::<Vec<_>>()))
}

fn click_at(r: &mut Rig, at: egui::Pos2) {
    r.step(vec![egui::Event::PointerMoved(at)]);
    r.draw(1);
    r.click_later(at);
    r.draw(3);
}

fn click(r: &mut Rig, name: &str) {
    let at = rect(r, name).center();
    click_at(r, at);
}

fn drag(r: &mut Rig, from: egui::Pos2, to: egui::Pos2) {
    let b = |pressed, pos| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    r.step(vec![egui::Event::PointerMoved(from)]);
    r.step(vec![b(true, from)]);
    for k in 1..=6 {
        r.step(vec![egui::Event::PointerMoved(from + (to - from) * (k as f32 / 6.0))]);
    }
    r.step(vec![b(false, to)]);
    r.draw(3);
}

fn key(r: &mut Rig, key: egui::Key) {
    r.step(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    r.draw(2);
}

/// A press on a button at the foot of an open window, found by its words.
fn press_text(r: &mut Rig, text: &str) {
    let p = r.draw(1);
    crate::ui::render_tests_p4::click_text(r, &p, text, egui::Rect::EVERYTHING);
    r.draw(3);
}

fn deck(r: &Rig) -> &micro_parquet::slides::Deck {
    r.app.shell6.slides.deck().expect("a deck")
}

fn ready(r: &mut Rig) {
    pump_until(r, "the deck's numbers", &|r| {
        let v = &r.app.shell6.slides_page.work.view;
        let Some(d) = r.app.shell6.slides.deck() else { return false };
        d.slides.iter().flat_map(|s| s.items()).filter(|(_, i)| !i.is_words()).all(|(_, i)| v.numbers.contains_key(&i.id))
            && !v.as_of.is_empty()
            && v.long.iter().all(|(id, why)| why.is_some() || v.numbers.contains_key(&format!("{id}.rest")) || d.slides.iter().any(|s| s.items().any(|(_, i)| i.id == *id && i.long == LongTable::Next)))
    });
}

/// The finished draft from the dashboard, made with the Build window.
fn built(name: &str, dark: bool) -> (Rig, Keys) {
    let (mut r, k) = rig(name, dark);
    click(&mut r, words::START_BUILD);
    press_text(&mut r, &win::add(3));
    ready(&mut r);
    (r, k)
}

fn shoot(r: &mut Rig, name: &str, dark: bool) {
    let py = crate::ui::ds0_harness::python_bin().expect("SLIDES_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-slides-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    r.draw(3);
    let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
    let json = std::env::temp_dir().join(format!("sl_{}_{name}_{dark}.json", std::process::id()));
    crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
    let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
    let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
    let _ = std::fs::remove_file(&json);
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
}

fn type_text(r: &mut Rig, s: &str) {
    r.step(vec![egui::Event::Text(s.into())]);
    r.draw(1);
}

fn undos(r: &Rig) -> usize {
    r.app.project.step_log.len()
}

fn act(r: &mut Rig, a: Act) {
    r.app.apply_slides_act(a);
    r.draw(2);
}

fn total(filter: impl Fn(usize) -> bool) -> f64 {
    (0..400).filter(|i| filter(*i)).map(balance).sum()
}

fn table_of(r: &Rig, i: usize, space: usize) -> micro_parquet::slides::content::TableText {
    let id = &deck(r).slides[i].item(space).expect("an item").id;
    match r.app.shell6.slides_page.work.view.numbers.get(id) {
        Some(SlideData::Table(t)) => (**t).clone(),
        other => panic!("no table: {other:?}"),
    }
}

#[test]
fn slides_a_new_deck_starts_empty_and_a_typed_title_is_one_undo_step() {
    let (mut r, _) = rig("slides_type", false);
    click(&mut r, words::START_NEW);
    assert_eq!(deck(&r).slides.len(), 1);
    assert_eq!(deck(&r).slides[0].layout, LayoutKind::Title);
    let steps = undos(&r);
    click(&mut r, "Slide title");
    type_text(&mut r, "ALCO ");
    type_text(&mut r, "December");
    assert_eq!(deck(&r).slides[0].title, "", "it goes in when the box is left");
    key(&mut r, egui::Key::Enter);
    r.draw(2);
    assert_eq!(deck(&r).slides[0].title, "ALCO December");
    assert_eq!(undos(&r), steps + 1, "typing is one step");
    r.app.undo_across_panels();
    assert_eq!(deck(&r).slides[0].title, "");
    r.app.redo_across_panels();
    assert_eq!(deck(&r).slides[0].title, "ALCO December");
    // speaker notes, left by a click on another control
    click(&mut r, "Speaker notes");
    type_text(&mut r, "Say hello");
    click(&mut r, "Tab Deck");
    assert_eq!(deck(&r).slides[0].notes, "Say hello");
}

#[test]
fn slides_items_go_on_by_click_and_by_drag_and_a_full_slide_makes_a_new_one() {
    let (mut r, k) = rig("slides_items", false);
    act(&mut r, Act::AddSlide(LayoutKind::Cards1));
    click(&mut r, "Add Balance by segment");
    let on = |r: &Rig, s: usize, i: usize| deck(r).slides[s].item(i).map(|x| x.what.clone());
    assert_eq!(on(&r, 0, 4), Some(What::Item(DashItemKind::Chart(k.segments.clone()))), "a chart goes past the card spaces");
    click(&mut r, "Add Total Balance");
    assert!(deck(&r).slides[0].item(0).is_some_and(|i| i.is_kpi()));
    // a chart can't go in a card's space
    click(&mut r, "Tab Content");
    let (from, to) = (rect(&r, "Add Balance and rate by product").center(), rect(&r, "Space 2").center());
    drag(&mut r, from, to);
    assert!(on(&r, 0, 1).is_none());
    assert_eq!(r.app.status_message, micro_parquet::slides::words::KPI_SPACE);
    // the card moves to the next space
    let (from, to) = (rect(&r, "Space 1").center(), rect(&r, "Space 2").center());
    drag(&mut r, from, to);
    assert!(on(&r, 0, 0).is_none() && deck(&r).slides[0].item(1).is_some_and(|i| i.is_kpi()));
    // no space left for a table: a new slide after this one
    click(&mut r, "Tab Content");
    click(&mut r, "Add Depositors");
    assert_eq!(deck(&r).slides.len(), 2);
    assert_eq!(r.app.status_message, micro_parquet::slides::words::FULL);
    assert_eq!((r.app.shell6.slides_page.cur, deck(&r).slides[1].title.as_str()), (1, "Depositors"));
    // the item goes off with Delete, and Ctrl+Z brings it back
    click(&mut r, "Space 1");
    key(&mut r, egui::Key::Delete);
    assert!(on(&r, 1, 0).is_none());
    r.app.undo_across_panels();
    r.draw(2);
    assert_eq!(on(&r, 1, 0), Some(What::Item(DashItemKind::Pivot(k.depositors))));
}

#[test]
fn slides_a_long_table_adds_up_the_rest_and_show_only_filters_every_item() {
    let (mut r, _) = built("slides_numbers", false);
    click(&mut r, "Slide row 3");
    let t = table_of(&r, 2, 0);
    assert_eq!(t.lines.len(), 32);
    let all = t.total.as_ref().and_then(|l| l.nums[0]).expect("a total");
    assert!((all - total(|_| true)).abs() < 0.01, "{all}");
    let view = r.app.shell6.slides_page.work.view.clone();
    let it = deck(&r).slides[2].item(0).expect("the table").clone();
    let SlideData::Table(rest) = &view.numbers[&it.rest_key()] else { panic!("no rest") };
    let kept: f64 = t.lines.iter().filter(|l| !rest.of.contains(&l.cells[0])).filter_map(|l| l.nums[0]).sum();
    let other = rest.total.as_ref().and_then(|l| l.nums[0]).expect("Other");
    assert!((kept + other - all).abs() < 0.01, "the rows and Other make the total");
    // over the next slides instead
    click(&mut r, "Space 1");
    click(&mut r, side::LONG_NEXT);
    let v = &r.app.shell6.slides_page.work.view;
    assert!(v.parts[2] > 1 && v.out.len() == 2 + v.parts[2], "{:?}", v.parts);
    // Corporate only: the total is the engine's over those rows, and the footer says so
    let field = {
        let s = deck(&r).slides[2].clone();
        r.app.slide_filter_fields(&s).into_iter().find(|f| f.field == "Segment").expect("Segment")
    };
    act(&mut r, Act::Only(Some(micro_parquet::slides::ShowOnly { field, values: vec!["Corporate".into()] })));
    ready(&mut r);
    let some = table_of(&r, 2, 0).total.and_then(|l| l.nums[0]).expect("a total");
    assert!((some - total(|i| i % 3 == 0)).abs() < 0.01, "{some}");
    let v = r.app.shell6.slides_page.work.view.clone();
    let name = |i: &micro_parquet::slides::SlideItem| v.name(i);
    let d = deck(&r).clone();
    assert!(v.ctx(&d, &name).footer(&d.slides[2]).contains("Only Corporate"));
}

#[test]
fn slides_a_title_from_the_numbers_follows_and_my_own_keeps_what_was_shown() {
    let (mut r, _) = built("slides_titles", false);
    click(&mut r, "Slide row 3");
    click(&mut r, "Tab Slide");
    let idea = r.app.shell6.slides_page.work.view.ideas[2][0].clone().expect("a title");
    click(&mut r, &idea);
    assert_eq!(deck(&r).slides[2].title_from, TitleFrom::Idea(0));
    assert_eq!(r.app.shell6.slides_page.work.view.titles[2], idea);
    click(&mut r, side::OWN);
    assert_eq!((deck(&r).slides[2].title_from, deck(&r).slides[2].title.clone()), (TitleFrom::Own, idea));
}

#[test]
fn slides_a_frozen_deck_keeps_its_numbers_when_the_data_changes() {
    let (mut r, _) = built("slides_frozen", false);
    act(&mut r, Act::Freeze(true));
    assert!(deck(&r).frozen.is_some(), "{}", r.app.status_message);
    let before = table_of(&r, 2, 0);
    // the table behind it goes
    r.app.tabs.retain(|t| t.title != "Depositors");
    r.app.active_tab = 0;
    // worked out afresh, as after the project is opened again
    r.app.shell6.slides_page.work = Default::default();
    r.draw(5);
    assert_eq!(table_of(&r, 2, 0), before);
    act(&mut r, Act::Freeze(false));
    r.draw(5);
    let id = deck(&r).slides[2].item(0).expect("item").id.clone();
    assert!(matches!(r.app.shell6.slides_page.work.view.numbers.get(&id), Some(SlideData::Problem(_))), "live again: it says that the table is gone");
}

#[test]
fn slides_the_strip_reorders_leaves_out_and_deletes() {
    let (mut r, _) = built("slides_strip", false);
    let ids = |r: &Rig| deck(r).slides.iter().map(|s| s.id.clone()).collect::<Vec<_>>();
    let was = ids(&r);
    let to = rect(&r, "Slide row 1");
    let from = rect(&r, "Slide row 3").center();
    drag(&mut r, from, egui::pos2(to.center().x, to.top() + 4.0));
    assert_eq!(ids(&r), [was[2].clone(), was[0].clone(), was[1].clone()]);
    act(&mut r, Act::LeaveOut(0));
    let v = r.app.shell6.slides_page.work.view.clone();
    assert_eq!((v.out.clone(), v.first[1]), (vec![(1, 0), (2, 0)], 1), "the numbers of the others move up");
    // the ✕ on the row
    let at = rect(&r, "Slide row 2").center();
    r.step(vec![egui::Event::PointerMoved(at)]);
    r.draw(2);
    click(&mut r, "Delete slide 2");
    assert_eq!(ids(&r), [was[2].clone(), was[1].clone()]);
    r.app.undo_across_panels();
    assert_eq!(ids(&r).len(), 3);
    // the arrow keys
    r.draw(2);
    act(&mut r, Act::Go(0));
    key(&mut r, egui::Key::ArrowDown);
    assert_eq!(r.app.shell6.slides_page.cur, 1);
}

#[test]
fn slides_check_save_and_present_work_from_the_buttons() {
    let (mut r, _) = built("slides_save", false);
    let dir = std::env::temp_dir().join(format!("mp_slides_ui_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    for (kind, button, head) in [("pptx", win::SAVE_PPTX, b"PK".as_slice()), ("pdf", win::SAVE_PDF, b"%PDF".as_slice())] {
        let path = dir.join(format!("deck.{kind}"));
        click(&mut r, words::SAVE);
        if kind == "pdf" {
            click(&mut r, win::TYPES[1]);
        }
        r.app.shell6.slides_page.file = Some(path.clone());
        press_text(&mut r, button);
        pump_until(&mut r, "the file", &|r| path.exists() && r.app.status_message.contains("Saved 3 slides"));
        assert!(std::fs::read(&path).expect("the file").starts_with(head));
        assert!(r.app.shell6.slides_page.window.is_none());
    }
    let _ = std::fs::remove_dir_all(&dir);
    // the check: one card space is empty; Show goes there
    click(&mut r, words::CHECK);
    click(&mut r, "Show slide 2");
    assert_eq!((r.app.shell6.slides_page.cur, r.app.shell6.slides_page.window.is_none()), (1, true));
    // Present starts there, goes on and back, stops at the ends, and Esc leaves
    click(&mut r, words::PRESENT);
    let at = |r: &Rig| r.app.shell6.slides_page.show.map(|s| s.at);
    assert_eq!(at(&r), Some(1));
    key(&mut r, egui::Key::ArrowRight);
    key(&mut r, egui::Key::Space);
    assert_eq!(at(&r), Some(2));
    key(&mut r, egui::Key::PageUp);
    assert_eq!(at(&r), Some(1));
    key(&mut r, egui::Key::Escape);
    assert_eq!(at(&r), None);
    assert_eq!(r.app.shell6.slides_page.cur, 1, "the page did not move");
}

#[test]
fn slides_viewer_mode_shows_presents_and_saves_but_changes_nothing() {
    let (mut r, _) = built("slides_viewer", false);
    r.app.shell6.mode = AppMode::Viewer;
    r.draw(3);
    for gone in ["New slide", "Logo", "Speaker notes", "Tab Deck", words::CHECK] {
        assert!(find(&r, gone).is_none(), "{gone}");
    }
    let before = r.app.shell6.slides.clone();
    act(&mut r, Act::DeleteSlide(0));
    act(&mut r, Act::Cover(Cover::White));
    assert_eq!(r.app.shell6.slides, before);
    assert_eq!(r.app.status_message, words::READ_ONLY);
    click(&mut r, words::PRESENT);
    assert!(r.app.shell6.slides_page.show.is_some());
    key(&mut r, egui::Key::Escape);
    click(&mut r, words::SAVE);
    assert!(r.app.shell6.slides_page.window.is_some());
}

#[test]
fn slides_send_to_slides_and_the_dashboards_export_open_the_page() {
    let (mut r, k) = rig("slides_send", false);
    r.app.activate_panel6(Panel6::Visuals);
    let id = r.app.tabs.iter().find(|t| t.title == "Balance by segment").expect("the chart").id;
    r.app.send_tab_to_slides(id);
    r.draw(3);
    assert_eq!(r.app.shell6.active_panel, Panel6::Slides);
    let s = &deck(&r).slides[0];
    assert_eq!((s.title.as_str(), s.layout), ("Balance by segment", LayoutKind::One));
    assert_eq!(s.item(0).map(|i| i.what.clone()), Some(What::Item(DashItemKind::Chart(k.segments))));
    r.app.undo_across_panels();
    assert!(r.app.shell6.slides.decks.is_empty(), "one undo takes the slide and the deck back");
    r.app.shell6.mode = AppMode::Viewer;
    r.app.activate_panel6(Panel6::Visuals);
    r.app.send_tab_to_slides(id);
    assert_eq!(r.app.shell6.active_panel, Panel6::Visuals);
}

#[test]
fn slides_every_deck_menu_line_and_a_copy_of_another_decks_slides() {
    let (mut r, _) = built("slides_decks", false);
    act(&mut r, Act::CopyDeck);
    assert_eq!(r.app.shell6.slides.decks.len(), 2);
    assert_ne!(deck(&r).slides[0].id, r.app.shell6.slides.decks[0].slides[0].id, "a copy has its own ids");
    act(&mut r, Act::NewDeck);
    assert_eq!(deck(&r).name, "New deck 3");
    act(&mut r, Act::CopyFrom(0));
    assert_eq!(deck(&r).slides.len(), 3);
    act(&mut r, Act::RenameDeck);
    r.draw(2);
    type_text(&mut r, "January pack");
    click(&mut r, "Tab Content");
    assert_eq!(deck(&r).name, "January pack");
    act(&mut r, Act::DeleteDeck);
    assert_eq!(r.app.shell6.slides.decks.len(), 2);
    assert_eq!(r.app.status_message, micro_parquet::slides::words::DECK_GONE);
}

#[test]
fn slides_write_the_pictures() {
    if std::env::var("SLIDES_WRITE_SHOTS").is_err() {
        return;
    }
    for dark in [false, true] {
        let (mut r, _) = rig("slides_shots", dark);
        shoot(&mut r, "start", dark);
        click(&mut r, words::START_BUILD);
        for _ in 0..200 {
            r.draw(1);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        shoot(&mut r, "build", dark);
        press_text(&mut r, &win::add(3));
        ready(&mut r);
        shoot(&mut r, "cover", dark);
        click(&mut r, "Slide row 2");
        shoot(&mut r, "overview", dark);
        click(&mut r, "Slide row 3");
        click(&mut r, "Space 1");
        shoot(&mut r, "table-item", dark);
        click(&mut r, "Tab Slide");
        shoot(&mut r, "slide-tab", dark);
        click(&mut r, "Tab Deck");
        shoot(&mut r, "deck-tab", dark);
        click(&mut r, "New slide");
        shoot(&mut r, "new-menu", dark);
        key(&mut r, egui::Key::Escape);
        click(&mut r, words::CHECK);
        shoot(&mut r, "check", dark);
        press_text(&mut r, win::CLOSE);
        click(&mut r, words::SAVE);
        shoot(&mut r, "save", dark);
        press_text(&mut r, win::CANCEL);
        click(&mut r, words::PRESENT);
        shoot(&mut r, "present", dark);
        key(&mut r, egui::Key::Escape);
        r.app.activate_panel6(Panel6::DashboardStudio);
        r.draw(10);
        shoot(&mut r, "dashboard-to-compare", dark);
    }
}
