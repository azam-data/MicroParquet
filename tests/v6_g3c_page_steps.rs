//! v6 G3c: the Dashboard and Report pages as written commands. Same rules as G3a and G3b: a state written and read back is the
//! same state; the commands of a change, run on the state before, give exactly the state after; every example reads; every
//! default is the saved default; `build` makes the saved dashboard or report match a state, and writing that gives the state back.

use micro_parquet::dashboard::{DashItem, DashItemKind, DashPage, Dashboard, ItemUnit, PageLayout, PageFilter, TableChartSpec, TemplateRef, TextSpec};
use micro_parquet::dash_columns::CardSpan;
use micro_parquet::kpi::KpiSpec;
use micro_parquet::report_studio::{DesignBlock, DesignBlockKind, ReportDesign, Watermark};
use micro_parquet::steps_lang::dashboard_cmds::{self as dc, DashboardState};
use micro_parquet::steps_lang::guide_pages::{self as gp, all_commands};
use micro_parquet::steps_lang::pages::Names;
use micro_parquet::steps_lang::report_cmds::{self as rc, ReportState};
use micro_parquet::steps_lang::{record_page as rp, syntax};

fn names() -> Names {
    Names::new(vec![("Deposits".into(), Some("t1".into()), 1), ("Branches".into(), Some("t2".into()), 2), ("By branch".into(), Some("t3".into()), 3), ("Balance chart".into(), Some("t4".into()), 4), ("Balance by branch".into(), Some("t5".into()), 5)])
}

fn item(id: &str, kind: DashItemKind) -> DashItem {
    DashItem { id: id.into(), kind, ..Default::default() }
}

fn dash() -> Dashboard {
    let mut chart = item("i1", DashItemKind::Chart("t4".into()));
    chart.span = Some(CardSpan { cols: 6, height: 250 });
    chart.immune = true;
    let mut pivot = item("i2", DashItemKind::Pivot("t3".into()));
    pivot.unit = Some(ItemUnit::Lakh);
    let mut text = item("i3", DashItemKind::Text(TextSpec { text: "Notes".into(), ..Default::default() }));
    text.title_override = Some("Heading".into());
    let kpi = item("i4", DashItemKind::Kpi(KpiSpec { title: "Total".into(), ..Default::default() }));
    let tchart = item("i5", DashItemKind::TableChart(Box::new(TableChartSpec { tab: "t1".into(), ..Default::default() })));
    Dashboard {
        id: "d1".into(),
        title: "Board".into(),
        pages: vec![
            DashPage { id: "p1".into(), title: "Overview".into(), layout: PageLayout::Columns, items: vec![chart, kpi, pivot, text], filters: vec![PageFilter { id: "f1".into(), label: "Branch".into(), tab: "t1".into(), field: "Branch".into(), model: None, multi: false, ..Default::default() }], ..Default::default() },
            DashPage { id: "p2".into(), title: "Detail".into(), layout: PageLayout::Grid { per_row: 3 }, items: vec![tchart], ..Default::default() },
        ],
        template_library: vec![TemplateRef { name: "Board pack".into(), blake3: "ab12".into() }],
        ..Default::default()
    }
}

fn state(d: &Dashboard) -> DashboardState {
    dc::state_of(Some(d), &names()).expect("state")
}

fn run(before: &DashboardState, lines: &[String]) -> DashboardState {
    let mut s = before.clone();
    for c in syntax::read_calls(&lines.join("\n")).expect("reads") {
        dc::apply(&mut s, &c, &names()).unwrap_or_else(|e| panic!("{e:#}\n{lines:?}"));
    }
    s
}

fn exact(before: &DashboardState, after: &DashboardState) -> Vec<String> {
    let lines = dc::diff(before, after, &names()).expect("written");
    assert_eq!(&run(before, &lines), after, "the commands {lines:?} do not give the state after");
    let text = dc::write_state(after, &names()).expect("written");
    let again = dc::read_state(&syntax::read_calls(&text).expect("reads"), &names()).expect("reads");
    assert_eq!(&again, after, "{text}");
    lines
}

fn build(old: Option<&Dashboard>, s: &DashboardState) -> Dashboard {
    let mut n = 100;
    dc::build(old, s, &names(), &mut |k| k.to_string(), &mut |p, _| {
        n += 1;
        format!("{p}{n}")
    })
    .expect("built")
}

#[test]
fn g3c_the_dashboard_is_written_and_read_back_exactly() {
    let d = dash();
    let s = state(&d);
    assert_eq!(s.pages.items.len(), 2);
    // the KPI card is the KPIs page's: three cards (chart, pivot, text) and the table chart are the Dashboard's
    assert_eq!(s.cards.items.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Balance chart", "By branch", "Heading", "Chart 1"]);
    let text = dc::write_state(&s, &names()).expect("written");
    assert!(text.starts_with("Dashboard.Settings(\"Board\")\n"), "{text}");
    assert!(text.contains(r#"Dashboard.AddCard("Balance chart", "Overview", content = "Balance chart", span = {cols = 6, height = 250}, immune = true)"#), "{text}");
    let again = dc::read_state(&syntax::read_calls(&text).expect("reads"), &names()).expect("reads");
    assert_eq!(again, s);
    // and the saved dashboard built from it is the one we started with
    let built = build(Some(&d), &again);
    assert_eq!(built, d);
}

#[test]
fn g3c_dashboard_changes_give_exactly_the_change() {
    let d = dash();
    let a = state(&d);
    // a span, a unit, immune, a new page, a moved card, a deleted card, a template
    let mut b = a.clone();
    b.cards.items[0].rec.insert("span".into(), serde_json::json!({"cols": 12, "height": 300}));
    b.cards.items[1].rec.insert("unit".into(), serde_json::json!("Crore"));
    b.cards.items[2].group = "Detail".into();
    b.cards.items.remove(3);
    let mut page = a.pages.items[1].clone();
    page.name = "Third".into();
    page.rec.insert("layout".into(), serde_json::json!("Free"));
    b.pages.items.push(page);
    b.templates.items.push(rp::Entry { name: "Other".into(), group: String::new(), rec: (dc::TEMPLATE_KIND.defaults)() });
    b.settings.as_mut().expect("settings").insert("title".into(), "Board 2".into());
    exact(&a, &b);
    // one setting: one line
    let mut c = a.clone();
    c.cards.items[0].rec.insert("immune".into(), serde_json::json!(false));
    let lines = exact(&a, &c);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(lines[0].starts_with("Dashboard.EditCard(\"Balance chart\", \"Overview\""), "{lines:?}");
    // built: the moved card is on its new page, keeps its id; a new page has a new id
    let built = build(Some(&d), &b);
    assert!(built.pages[1].items.iter().any(|i| i.id == "i3"), "{built:?}");
    assert_eq!(built.pages[2].title, "Third");
    assert!(!built.pages[2].id.is_empty() && built.pages[2].id != "p1" && built.pages[2].id != "p2");
    assert_eq!(built.pages[0].items[0].span, Some(CardSpan { cols: 12, height: 300 }));
    assert_eq!(built.default_kpi_unit, d.default_kpi_unit);
    assert_eq!(built.title, "Board 2");
    // the KPI card stays in its place among the cards
    assert!(matches!(built.pages[0].items[1].kind, DashItemKind::Kpi(_)));
    // writing what was built gives the state back
    assert_eq!(state(&built), b);
}

#[test]
fn g3c_a_page_with_kpi_cards_or_a_picture_cannot_be_deleted_and_a_card_needs_its_page() {
    let d = dash();
    let mut s = state(&d);
    s.pages.items.remove(0);
    s.cards.items.retain(|c| c.group != "Overview");
    let mut n = 0;
    let err = dc::build(Some(&d), &s, &names(), &mut |k| k.to_string(), &mut |p, _| {
        n += 1;
        format!("{p}{n}")
    })
    .expect_err("refused");
    assert!(format!("{err:#}").contains("KPI cards"), "{err:#}");
    let mut s = state(&d);
    s.cards.items[0].group = "Nowhere".into();
    let err = dc::build(Some(&d), &s, &names(), &mut |k| k.to_string(), &mut |p, _| format!("{p}1")).expect_err("refused");
    assert!(format!("{err:#}").contains("no page called \"Nowhere\""), "{err:#}");
    // a mistake in a line is refused with its line
    let calls = syntax::read_calls("Dashboard.AddCard(\"x\", \"Overview\", kind = \"Chart\", content = \"Nope\")").expect("reads");
    let err = dc::apply(&mut DashboardState::default(), &calls[0], &names()).expect_err("refused");
    assert!(format!("{err:#}").contains("Line 1") && format!("{err:#}").contains("no open table is named \"Nope\""), "{err:#}");
    let calls = syntax::read_calls("Dashboard.AddCard(\"x\", \"Overview\", kind = \"Chart\", colour = 1)").expect("reads");
    assert!(dc::apply(&mut DashboardState::default(), &calls[0], &names()).is_err());
}

fn report() -> ReportDesign {
    let mut r = ReportDesign { title: "Pack".into(), data_tab: "t1".into(), watermark: Watermark::Draft, footer: "Confidential".into(), next_id: 5, ..Default::default() };
    r.blocks = vec![
        DesignBlock { id: "b1".into(), kind: DesignBlockKind::Heading { text: "Deposits".into() }, ..Default::default() },
        DesignBlock { id: "b2".into(), kind: DesignBlockKind::Table { tab: "t3".into() }, width: 50, unit: Some(ItemUnit::Crore), ..Default::default() },
        DesignBlock { id: "b3".into(), kind: DesignBlockKind::Chart { tab: "t4".into() }, width: 50, beside: true, height_mm: 60, same_height: true, ..Default::default() },
        DesignBlock { id: "b4".into(), kind: DesignBlockKind::PageBreak, ..Default::default() },
    ];
    r
}

fn rrun(before: &ReportState, lines: &[String]) -> ReportState {
    let mut s = before.clone();
    for c in syntax::read_calls(&lines.join("\n")).expect("reads") {
        rc::apply(&mut s, &c, &names()).unwrap_or_else(|e| panic!("{e:#}\n{lines:?}"));
    }
    s
}

fn rexact(before: &ReportState, after: &ReportState) -> Vec<String> {
    let lines = rc::diff(before, after, &names()).expect("written");
    assert_eq!(&rrun(before, &lines), after, "the commands {lines:?} do not give the state after");
    let text = rc::write_state(after, &names()).expect("written");
    assert_eq!(&rc::read_state(&syntax::read_calls(&text).expect("reads"), &names()).expect("reads"), after, "{text}");
    lines
}

#[test]
fn g3c_the_report_is_written_and_read_back_exactly() {
    let r = report();
    let s = rc::state_of(Some(&r)).expect("state");
    let text = rc::write_state(&s, &names()).expect("written");
    assert!(text.starts_with(r#"Report.Settings("Pack", data_tab = "Deposits", footer = "Confidential", watermark = "Draft")"#), "{text}");
    assert!(text.contains(r#"Report.AddBlock("Table", content = {tab = "By branch"}, width = 50, unit = "Crore")"#), "{text}");
    let again = rc::read_state(&syntax::read_calls(&text).expect("reads"), &names()).expect("reads");
    assert_eq!(again, s);
    let mut k = |x: &str| x.to_string();
    let built = rc::build(Some(&r), &again, &mut k).expect("built");
    assert_eq!(built, r);
    // a blank report writes nothing
    assert_eq!(rc::write_state(&rc::state_of(Some(&ReportDesign::default())).expect("state"), &names()).expect("written"), "");
}

#[test]
fn g3c_report_changes_give_exactly_the_change() {
    let r = report();
    let a = rc::state_of(Some(&r)).expect("state");
    let mut b = a.clone();
    b.blocks[0].insert("content".into(), serde_json::json!({"text": "Deposits by branch"}));
    let lines = rexact(&a, &b);
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with(r#"Report.EditBlock(1, "Heading""#), "{lines:?}");
    // delete from the middle, insert at the start, a longer and a shorter report
    let mut c = a.clone();
    c.blocks.remove(1);
    rexact(&a, &c);
    let mut d = a.clone();
    d.blocks.insert(0, a.blocks[3].clone());
    rexact(&a, &d);
    let mut e = a.clone();
    e.blocks.truncate(1);
    let lines = rexact(&a, &e);
    assert_eq!(lines, ["Report.DeleteBlock(4)", "Report.DeleteBlock(3)", "Report.DeleteBlock(2)"]);
    rexact(&e, &a);
    // settings
    let mut f = a.clone();
    f.settings.as_mut().expect("settings").insert("orientation".into(), "Landscape".into());
    f.settings.as_mut().expect("settings").insert("frozen".into(), serde_json::json!({"at": "21 Dec 2026", "values": {"Total": "12"}}));
    assert_eq!(rexact(&a, &f).len(), 1);
    // build: a block that keeps its place and kind keeps its id; a new one gets the next id; the logo (v6 G3f: named by its file)
    // is kept while the line names the same file
    let mut keep = r.clone();
    keep.logo = Some(micro_parquet::dashboard::ImageSpec { name: "logo".into(), file: "logo.png".into(), ..Default::default() });
    let mut d = d;
    d.settings.as_mut().expect("settings").insert("logo".into(), "logo.png".into());
    let built = rc::build(Some(&keep), &d, &mut |k| k.to_string()).expect("built");
    assert_eq!(built.blocks[0].kind, DesignBlockKind::PageBreak);
    assert_eq!(built.blocks[0].id, "b5");
    assert_ne!(built.blocks[1].id, "b2");
    assert!(built.logo.is_some());
    assert_eq!(rc::state_of(Some(&built)).expect("state"), d);
    // refusals
    for line in [r#"Report.AddBlock("Heading", content = {size = 3})"#, r#"Report.AddBlock("Table", content = {tab = "Nope"})"#, r#"Report.AddBlock("Banner")"#, "Report.DeleteBlock(9)"] {
        let calls = syntax::read_calls(line).expect("reads");
        let mut s = ReportState::default();
        let err = rc::apply(&mut s, &calls[0], &names()).expect_err(line);
        assert!(format!("{err:#}").starts_with("Line 1"), "{err:#}");
    }
}

#[test]
fn g3c_every_example_reads_and_every_default_is_the_saved_default() {
    for k in [&dc::TEMPLATE_KIND, &dc::PAGE_KIND, &dc::CARD_KIND] {
        let seed = rp::ListState { items: vec![rp::Entry { name: k.example_delete.split('"').nth(1).unwrap_or("").to_string(), group: if k.group_arg.is_empty() { String::new() } else { "Page 1".into() }, rec: (k.defaults)() }] };
        for (cmd, example) in [(k.add, k.example_add), (k.edit, k.example_edit), (k.delete, k.example_delete)] {
            let calls = syntax::read_calls(example).expect(example);
            assert_eq!((calls.len(), calls[0].command.as_str()), (1, cmd), "{example}");
            let mut s = if cmd == k.add { rp::ListState::default() } else { seed.clone() };
            rp::apply(k, &mut s, &calls[0], &names()).unwrap_or_else(|e| panic!("{example}: {e:#}"));
        }
        let g = gp::page_command(k.add).expect("guide");
        for (field, value) in &(k.defaults)() {
            if k.skip.contains(&field.as_str()) {
                continue;
            }
            let a = g.args.iter().find(|a| a.name == field).unwrap_or_else(|| panic!("{} lacks {field}", k.add));
            assert_eq!(&syntax::read_value(a.default.expect("a default")).expect("reads"), value, "{}: {field}", k.add);
        }
    }
    for name in [dc::SETTINGS, rc::SETTINGS, rc::ADD, rc::EDIT, rc::DELETE] {
        let c = gp::page_command(name).expect(name);
        let calls = syntax::read_calls(c.example).expect(c.example);
        assert_eq!(calls[0].command, name);
        if name.starts_with("Dashboard") {
            dc::apply(&mut DashboardState::default(), &calls[0], &names()).unwrap_or_else(|e| panic!("{}: {e:#}", c.example));
        } else {
            let mut s = ReportState { settings: None, blocks: vec![rc::state_of(Some(&report())).expect("state").blocks[0].clone()] };
            rc::apply(&mut s, &calls[0], &names()).unwrap_or_else(|e| panic!("{}: {e:#}", c.example));
        }
    }
    for (cmd, page) in [("Dashboard.AddCard", "Dashboard"), ("Dashboard.Settings", "Dashboard"), ("Report.EditBlock", "Report"), ("Report.Settings", "Report")] {
        assert_eq!(gp::page_of(cmd), Some(page), "{cmd}");
        assert!(all_commands().iter().any(|c| c.name == cmd), "{cmd}");
    }
}
