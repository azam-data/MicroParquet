//! Refresh and Refresh all on every page, and editing a Bin / Bucket step (the owner's ask, 2 Jan 2027): a pivot made on a binned
//! column, the bins changed or the column deleted and made again with the same name. `RF_WRITE_SHOTS=1` writes pictures to
//! `target/v6-refresh-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests_p4::Rig;
use crate::ui::render_tests_p8::pump_until;
use crate::ui::tests::{parquet_source, settle};
use crate::ui::v6::refresh::{words, PivotTable};
use micro_parquet::charts::spec::{ChartAgg, ChartSpec, MeasureSpec};
use micro_parquet::commands::CommandId;
use micro_parquet::dashboard::{DashItem, DashItemKind, ItemData};
use micro_parquet::shell6::Panel6;
use micro_parquet::table_steps::{KeepWhich, WindowFunc};
use polars::prelude::{df, AnyValue};

fn bins(edges: &[f64]) -> TransformStep {
    TransformStep::BinColumn { column: "Rate_Pct".into(), new_col: "Rate_Band".into(), edges: edges.to_vec() }
}

fn bar(r: &Rig, name: &str) -> Option<egui::Rect> {
    r.app.ws.bar_rects.iter().find(|(n, _)| n == name).map(|(_, x)| *x)
}

fn run(r: &mut Rig, id: CommandId) {
    let ctx = r.ctx.clone();
    r.app.run_command(&ctx, id);
}

fn idle(r: &mut Rig) {
    r.draw(2);
    pump_until(r, "the jobs", &|r| !r.app.jobs.any_busy());
}

fn click(r: &mut Rig, name: &str) {
    let at = bar(r, name).unwrap_or_else(|| panic!("no {name} in the top bar")).center();
    r.step(vec![egui::Event::PointerMoved(at)]);
    r.draw(1);
    r.click_later(at);
    r.draw(2);
}

/// The labels of a pivot's first column, without the totals.
fn labels(d: &DataFrame) -> Vec<String> {
    let s = &d.get_columns()[0];
    let mut v: Vec<String> = (0..s.len()).filter_map(|i| s.get(i).ok()).map(|v| match v { AnyValue::String(t) => t.to_string(), v => v.to_string() }).filter(|t| !t.to_lowercase().contains("total")).collect();
    v.sort();
    v
}

/// Deposits with a rate band, and on it a pivot, a visual, a card, and a dashboard, a report and slides that show them.
fn book(name: &str) -> (Rig, u64) {
    let mut r = crate::ui::v6_rs_tests::rig(name, false);
    r.app.project.active = true;
    r.app.project.name = "Rates".into();
    r.app.push_step_to_active_tab(bins(&[8.0, 9.0]), false);
    settle(&mut r.app);
    assert!(r.app.new_pivot(), "{}", r.app.status_message);
    settle(&mut r.app);
    r.draw(2);
    let i = r.app.active_tab;
    let mut step = r.app.tabs[i].steps.last().cloned().expect("the pivot");
    if let TransformStep::PivotTable { rows, values, .. } = &mut step {
        rows.push("Rate_Band".into());
        values.push(PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, ..Default::default() });
    }
    r.app.replace_step_in_active_tab(1, step, "");
    settle(&mut r.app);
    let pivot = r.app.tabs[i].id;
    let spec = ChartSpec { category: "Rate_Band".into(), measures: vec![MeasureSpec { column: Some("Balance".into()), agg: ChartAgg::Sum, ..Default::default() }], ..Default::default() };
    let chart = r.app.visual_create(0, "By band".into(), spec).expect("the visual");
    settle(&mut r.app);
    let keys: Vec<String> = [pivot, chart].map(|id| r.app.model_ensure_key(id)).into();
    r.app.active_tab = 0;
    r.app.open_quick_kpi();
    let mut d = r.app.shell6.kpis_page.quick.take().expect("the card's dialog");
    r.app.quick_pick_column(&mut d, Some("Balance".to_string()));
    r.app.quick_add(&d).expect("the card is added");
    let dash = r.app.project.dashboard.as_mut().expect("the card made a dashboard");
    dash.pages[0].items[0].id = "k".into();
    let page = &mut dash.pages[0];
    for (id, kind) in [("p", DashItemKind::Pivot(keys[0].clone())), ("c", DashItemKind::Chart(keys[1].clone()))] {
        page.items.push(DashItem { id: id.into(), kind, ..Default::default() });
    }
    (r, pivot)
}

fn shown(r: &Rig, id: &str) -> Vec<String> {
    match r.app.dashboard_ui.items.get(id).and_then(|v| v.data.as_ref()) {
        Some(ItemData::Table(t)) => labels(&t.df),
        Some(ItemData::Chart(c)) => { let mut v = c.categories.clone(); v.sort(); v }
        Some(ItemData::Kpi(k)) => vec![format!("{:.2}", k.current.unwrap_or(f64::NAN))],
        other => panic!("{id}: {other:?} {:?}", r.app.dashboard_ui.items.get(id).and_then(|v| v.error.clone())),
    }
}

const OLD: [&str; 3] = ["8 \u{2013} 9", "< 8", "\u{2265} 9"];
const NEW: [&str; 2] = ["< 9.25", "\u{2265} 9.25"];

#[test]
fn rf_every_step_of_the_add_column_and_row_windows_opens_filled_in_and_saves_back_the_same() {
    let mut r = crate::ui::v6_rs_tests::rig("rf_edit", false);
    let steps = vec![
        bins(&[6.5, 9.0]),
        TransformStep::IndexColumn { new_col: "N".into(), start: -3, step: 2 },
        TransformStep::DuplicateColumn { column: "Branch".into(), new_col: "Branch_Copy".into() },
        TransformStep::WindowColumn { func: WindowFunc::ALL[1], partition: "Branch".into(), order: "Balance".into(), new_col: "W".into() },
        TransformStep::FormulaColumn { new_col: "M".into(), formula: "Balance / 1000".into() },
        TransformStep::SplitColumn { column: "Account_ID".into(), delimiter: "-".into(), parts: 2 },
        TransformStep::KeepRows { keep: KeepWhich::Range, first: 2, count: 3 },
        TransformStep::KeepRows { keep: KeepWhich::Bottom, first: 0, count: 3 },
        TransformStep::Unpivot { columns: vec!["Balance".into(), "M".into()], others: false },
    ];
    r.app.tabs[0].steps = steps.clone();
    r.app.refresh_active_tab(true);
    settle(&mut r.app);
    assert!(r.app.tabs[0].issues.is_empty(), "{:?}", r.app.tabs[0].issues);
    for (i, step) in steps.iter().enumerate() {
        assert!(r.app.open_step_editor(i), "{step:?} has a window");
        assert_eq!(r.app.data_tool.build().map(|s| format!("{s:?}")), Ok(format!("{step:?}")), "the window of step {i} makes the step again");
        r.draw(3);
        r.app.active_tool = ActiveToolModal::None;
        r.app.editing = None;
    }
}

#[test]
fn rf_the_bins_of_a_column_a_pivot_uses_are_edited_and_refresh_brings_every_page_up_to_date() {
    let (mut r, pivot) = book("rf_bins");
    let at = r.app.tab_position(pivot).expect("pivot");
    r.app.activate_panel6(Panel6::DashboardStudio);
    idle(&mut r);
    assert_eq!((shown(&r, "p"), shown(&r, "c")), (OLD.map(String::from).to_vec(), OLD.map(String::from).to_vec()));
    assert!(r.app.refresh_tip().is_none(), "nothing is behind yet");

    // Edit… on the bin step: its window, filled in, and saved with other edges
    r.app.activate_panel6(Panel6::Data);
    r.app.active_tab = 0;
    r.app.edit_step_dialog(0);
    assert_eq!(r.app.data_tool.edges, "8, 9");
    r.app.data_tool.edges = "9.25".into();
    r.draw(3);
    let p = r.draw(1);
    crate::ui::render_tests_p4::click_text(&mut r, &p, "Save step", egui::Rect::EVERYTHING);
    idle(&mut r);
    assert_eq!(format!("{:?}", r.app.tabs[0].steps), format!("{:?}", vec![bins(&[9.25])]));

    // the pivot is behind: Refresh says so, on any page, and one press there brings the pivot and what shows it up to date
    r.app.activate_panel6(Panel6::DashboardStudio);
    idle(&mut r);
    assert!(r.app.refresh_tip().is_some_and(|t| t.contains("'Pivot 1'")), "{:?}", r.app.refresh_tip());
    assert_eq!(shown(&r, "p"), OLD.map(String::from));
    click(&mut r, words::REFRESH);
    idle(&mut r);
    assert_eq!((shown(&r, "p"), shown(&r, "c")), (NEW.map(String::from).to_vec(), NEW.map(String::from).to_vec()), "{}", r.app.status_message);
    assert_eq!(labels(&r.app.tabs[at].cached_slice), NEW.map(String::from), "the pivot's own page too");
    assert!(r.app.refresh_tip().is_none());
}

#[test]
fn rf_a_column_deleted_and_made_again_with_the_same_name_comes_back_into_the_pivot() {
    let (mut r, pivot) = book("rf_again");
    let at = r.app.tab_position(pivot).expect("pivot");
    idle(&mut r);
    r.app.active_tab = 0;
    r.app.edit_steps("Step deleted.", |s| micro_parquet::steps_edit::delete_step(s, 0).map(|_| None));
    idle(&mut r);
    r.app.activate_panel6(Panel6::Pivots);
    r.app.active_tab = at;
    r.draw(2);
    // without the column the pivot stays as it is, and the reason names the column and the table
    click(&mut r, words::REFRESH);
    idle(&mut r);
    assert!(r.app.status_message.contains("'Rate_Band'") && r.app.status_message.starts_with("Not refreshed"), "{}", r.app.status_message);
    assert_eq!(labels(&r.app.tabs[at].cached_slice), OLD.map(String::from));
    r.app.active_tab = 0;
    r.app.push_step_to_active_tab(bins(&[9.25]), false);
    idle(&mut r);
    r.app.active_tab = at;
    r.app.activate_panel6(Panel6::Pivots);
    r.draw(2);
    click(&mut r, words::REFRESH);
    idle(&mut r);
    assert!(r.app.status_message.starts_with("Refreshed 'Pivot 1' from"), "{}", r.app.status_message);
    assert_eq!(labels(&r.app.tabs[at].cached_slice), NEW.map(String::from));
}

#[test]
fn rf_refresh_all_reads_a_changed_file_into_the_table_the_pivot_the_chart_and_the_card() {
    let (mut r, pivot) = book("rf_all");
    for panel in [Panel6::DashboardStudio, Panel6::Kpis] {
        r.app.activate_panel6(panel);
        idle(&mut r);
    }
    assert_eq!(shown(&r, "k"), ["318220350.75"]);
    let root = r.app.paths.root_dir.clone();
    std::thread::sleep(std::time::Duration::from_millis(1100)); // the file's time is kept in whole seconds
    parquet_source(&root, "alco_deposits", df!("Account_ID" => ["A", "B"], "Branch" => ["X", "Y"], "Balance" => [10.0, 5.0], "Rate_Pct" => [7.0, 9.5], "Cost_Of_Funds" => [1.0, 1.0]).expect("frame"));
    click(&mut r, words::REFRESH_ALL);
    assert!(r.app.status_message.starts_with("Refreshed 1 table and 1 pivot"), "{}", r.app.status_message);
    idle(&mut r);
    assert_eq!(shown(&r, "k"), ["15.00"]);
    r.app.activate_panel6(Panel6::DashboardStudio);
    idle(&mut r);
    assert_eq!((shown(&r, "p"), shown(&r, "c")), (vec!["< 8".to_string(), "\u{2265} 9".to_string()], vec!["< 8".to_string(), "\u{2265} 9".to_string()]));
    let at = r.app.tab_position(pivot).expect("pivot");
    assert_eq!((r.app.tabs[0].total_rows, labels(&r.app.tabs[at].cached_slice).len()), (2, 2));
}

/// A page with cards only: nothing on it but the file tells that the numbers are old.
#[test]
fn rf_a_card_follows_a_refresh_of_the_open_table() {
    let (mut r, _) = book("rf_card");
    while r.app.tabs.len() > 1 {
        r.app.close_tab(1);
    }
    r.app.project.dashboard.as_mut().expect("dashboard").pages[0].items.retain(|i| i.id == "k");
    r.app.activate_panel6(Panel6::DashboardStudio);
    idle(&mut r);
    assert_eq!(shown(&r, "k"), ["318220350.75"]);
    let root = r.app.paths.root_dir.clone();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    parquet_source(&root, "alco_deposits", df!("Account_ID" => ["A"], "Branch" => ["X"], "Balance" => [10.0], "Rate_Pct" => [7.0], "Cost_Of_Funds" => [1.0]).expect("frame"));
    r.app.activate_panel6(Panel6::Data);
    click(&mut r, words::REFRESH);
    idle(&mut r);
    r.app.activate_panel6(Panel6::DashboardStudio);
    idle(&mut r);
    assert_eq!(shown(&r, "k"), ["10.00"]);
}

#[test]
fn rf_refresh_works_on_the_report_the_slides_the_measures_and_the_visuals() {
    let (mut r, pivot) = book("rf_pages");
    let key = r.app.model_ensure_key(pivot);
    r.app.activate_panel6(Panel6::Slides);
    r.app.send_to_slides(DashItemKind::Pivot(key.clone()), "Bands");
    r.app.shell6.report.blocks.push(micro_parquet::report_studio::DesignBlock { id: "b".into(), kind: micro_parquet::report_studio::DesignBlockKind::Table { tab: key }, ..Default::default() });
    idle(&mut r);
    let chart = *r.app.chart_tabs.keys().next().expect("visual");
    for (k, panel) in [Panel6::Slides, Panel6::ReportStudio, Panel6::Visuals, Panel6::Measures].into_iter().enumerate() {
        let (edge, want) = if k % 2 == 0 { (9.25, NEW.to_vec()) } else { (8.5, vec!["< 8.50", "\u{2265} 8.50"]) };
        r.app.replace_step_in_tab(0, 0, bins(&[edge]), "", Panel6::Data);
        r.app.activate_panel6(panel);
        idle(&mut r);
        run(&mut r, CommandId::RefreshData);
        idle(&mut r);
        let at = r.app.tab_position(pivot).expect("pivot");
        assert_eq!(labels(&r.app.tabs[at].cached_slice), want, "{panel:?}: {}", r.app.status_message);
        let mut cats = r.app.chart_tabs[&chart].data.categories.clone();
        cats.sort();
        assert_eq!(cats, want, "{panel:?}: the visual");
        let tables: Vec<Vec<String>> = match panel {
            Panel6::Slides => r.app.shell6.slides_page.work.view.numbers.values().filter_map(|d| match d { micro_parquet::slides::content::SlideData::Table(t) => { let mut v: Vec<String> = t.lines.iter().filter_map(|l| l.cells.first().cloned()).collect(); v.sort(); Some(v) }, _ => None }).collect(),
            Panel6::ReportStudio => vec![shown(&r, "report_b")],
            _ => continue,
        };
        assert!(!tables.is_empty() && tables.iter().all(|t| *t == want), "{panel:?}: {tables:?}");
    }
}

#[test]
fn rf_a_pivot_whose_table_is_not_known_asks_which_one() {
    let (mut r, pivot) = book("rf_ask");
    idle(&mut r);
    // as a project saved while the pivot was behind opens
    r.app.replace_step_in_tab(0, 0, bins(&[9.25]), "", Panel6::Data);
    r.app.shell6.refresh = Default::default();
    idle(&mut r);
    let table = r.app.tabs[0].id;
    assert_eq!(r.app.pivot_table_of(pivot), PivotTable::Ask(vec![table]));
    r.app.activate_panel6(Panel6::Pivots);
    r.draw(2);
    shots(&mut r, "pivots-behind");
    click(&mut r, words::REFRESH);
    assert_eq!(r.app.shell6.refresh.asking, [pivot]);
    shots(&mut r, "ask");
    r.app.pick_pivot_table(pivot, table);
    idle(&mut r);
    let at = r.app.tab_position(pivot).expect("pivot");
    assert_eq!(labels(&r.app.tabs[at].cached_slice), NEW.map(String::from));
    // the table closed: the pivot stays and says why
    r.app.close_tab(0);
    r.draw(2);
    run(&mut r, CommandId::RefreshData);
    assert!(r.app.status_message.contains("is not open"), "{}", r.app.status_message);
}

/// A table from the web: its page is read again, and a page that can't be read is named in a window.
#[test]
fn rf_refresh_all_fetches_the_tables_from_the_web_and_names_one_it_could_not_fetch() {
    use crate::ui::v6_web_import_tests::Page;
    use micro_parquet::web_import::{page, saved};
    let (mut r, _) = book("rf_web");
    idle(&mut r);
    let ctx = micro_parquet::jobs::JobCtx::inert();
    let found = page::look("https://www.example.com/rates", page::How::Plain, &Page("133.27"), &Page(""), &ctx).expect("the page");
    let g = &found.tables[1];
    let ready = page::ready(g, 1, false, None).expect("the table");
    let s = saved::Saved { format: 1, url: found.url.clone(), how: found.how, table: g.name.clone(), place: 1, heads: 1, groups: false, style: ready.style, columns: ready.columns.clone(), keep: saved::Keep::Newest, keys: Vec::new(), updated: chrono::Local::now().naive_local() };
    let file = r.app.paths.root_dir.join("Rates.parquet");
    saved::create(&file, &s, ready.frame, &ctx).expect("kept");
    r.app.open_data_file(file, false);
    idle(&mut r);
    let at = r.app.tabs.iter().position(|t| t.title.starts_with("Rates")).expect("the table is open");
    assert_eq!(r.app.tabs[at].total_rows, 2);

    r.app.shell6.web.made = Some(|| (Box::new(Page("126.5")), Box::new(Page(""))));
    r.app.activate_panel6(Panel6::DashboardStudio);
    click(&mut r, words::REFRESH_ALL);
    idle(&mut r);
    assert_eq!(r.app.tabs[at].total_rows, 3, "{}", r.app.status_message);
    assert!(r.app.shell6.refresh.not_done.is_empty(), "{:?}", r.app.shell6.refresh.not_done);

    r.app.shell6.web.made = Some(|| (Box::new(Page("")), Box::new(Page(""))));
    run(&mut r, CommandId::RefreshAll);
    idle(&mut r);
    assert_eq!(r.app.tabs[at].total_rows, 3);
    let not = r.app.shell6.refresh.not_done.clone();
    assert!(matches!(not.as_slice(), [one] if one.contains("'Rates'") && one.contains("could not be reached")), "{not:?}");
    crate::ui::render_tests::assert_dialog_fits(&r.ctx, words::NOT_TITLE, "one table");
    shots(&mut r, "not-updated");
}

/// The Bangladesh Bank tables come from the web too: each report whose table is open is fetched again.
#[cfg(feature = "banking")]
#[test]
fn rf_refresh_all_fetches_the_bangladesh_bank_tables() {
    use crate::ui::v6_bb_fetch_tests::Fake;
    use micro_parquet::bb_data::run::{asks_for, fetch, Ask, Report};
    let mut r = crate::ui::v6_rs_tests::rig("rf_bank", false);
    let folder = r.app.paths.root_dir.join("BB");
    let today = chrono::Local::now().date_naive();
    fetch(&Fake, &Ask { reports: vec![Report::Auctions], since: None, folder: folder.clone() }, today, &micro_parquet::jobs::JobCtx::inert()).expect("a fetch");
    let file = folder.join(Report::Auctions.file());
    let asks = asks_for(&[file.clone(), folder.join("other.parquet")]);
    assert_eq!(asks, [Ask { reports: vec![Report::Auctions], since: today.checked_sub_months(chrono::Months::new(2)), folder: folder.clone() }]);
    r.app.open_data_file(file, false);
    idle(&mut r);
    r.app.shell6.bb_fetch.site = Some(|| Box::new(Fake));
    run(&mut r, CommandId::RefreshAll);
    idle(&mut r);
    assert!(r.app.status_message.contains("1 table fetched from the web"), "{}", r.app.status_message);
    // a second report the website does not give is named
    std::fs::copy(folder.join(Report::Auctions.file()), folder.join(Report::Remittance.file())).expect("copied");
    r.app.open_data_file(folder.join(Report::Remittance.file()), false);
    idle(&mut r);
    run(&mut r, CommandId::RefreshAll);
    idle(&mut r);
    assert!(r.app.shell6.refresh.not_done.iter().any(|l| l.contains(Report::Remittance.name()) && l.contains("did not answer")), "{:?}", r.app.shell6.refresh.not_done);
}

fn shots(r: &mut Rig, name: &str) {
    if std::env::var("RF_WRITE_SHOTS").is_err() {
        return;
    }
    let dir = std::path::Path::new("target/v6-refresh-shots").join(micro_parquet::edition::APP_NAME);
    std::fs::create_dir_all(&dir).expect("folder");
    for _ in 0..10 {
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.1);
        r.draw(1);
    }
    let py = crate::ui::ds0_harness::python_bin().expect("python3 with numpy and Pillow");
    let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
    let (json, png) = (dir.join("shot.json"), dir.join(format!("{name}.png")));
    crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, false);
    let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
    let _ = std::fs::remove_file(&json);
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
}
