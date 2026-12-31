//! The protected viewer file on the screen: its save window, its password window, and the page that shows one (drill, filter, what is
//! not there). `VIEWER_WRITE_SHOTS=1` writes pictures to `target/v6-viewer-shots/<edition>/`.

use crate::ui::prelude::*;
use polars::df;
use polars::prelude::DataFrame;
use crate::ui::render_tests::{assert_dialog_fits, screen};
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use crate::ui::v6::viewer_file_page::PasswordBox;
use crate::ui::v6::words::viewer_file as w;
use crate::ui::v6_b1_tests::{click, has};
use micro_parquet::charts::spec::{ChartAgg, ChartKind, ChartSpec, DrillLevel};
use micro_parquet::commands::CommandId;
use micro_parquet::dashboard::*;
use micro_parquet::kpi::{KpiSource, KpiSpec, TableStat};
use micro_parquet::models::{PivotAgg, PivotSpec, PivotValue, TransformStep};
use micro_parquet::shell6::{AppMode, Panel6};

pub(super) const SECRET: &str = "long enough 1";

fn made_up() -> DataFrame {
    let (mut div, mut br, mut pr, mut cu, mut bal) = (vec![], vec![], vec![], vec![], vec![]);
    for i in 0..240usize {
        let b = i % 6;
        div.push(["Dhaka", "Khulna"][b % 2]);
        br.push(["Motijheel", "Jessore", "Gulshan", "Bagerhat", "Uttara", "Kushtia"][b]);
        pr.push(["Savings", "Term deposit", "Current"][(i / 6) % 3]);
        cu.push(format!("Customer Rahman {:03}", i % 80));
        bal.push(1_000_000.0 * (1 + i) as f64);
    }
    df!("Division" => div, "Branch" => br, "Product" => pr, "Customer Name" => cu, "Balance" => bal).expect("rows")
}

fn item(id: &str, kind: DashItemKind, title: &str) -> DashItem {
    DashItem { id: id.into(), kind, title_override: Some(title.into()), ..Default::default() }
}

/// An author's dashboard: balances by Division, Branch and Product, a pivot, a card, and two filters.
pub(super) fn author(name: &str, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.dark_mode = dark;
    app.shell6.rail_collapsed = true;
    let (ctx, input) = screen(1.0, 1366.0, 768.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let src = parquet_source(&app.paths.root_dir.clone(), "viewer_rows", made_up());
    open_tab(&mut app, src.clone(), vec![]);
    let key = app.model_ensure_key(app.tabs[0].id);
    let total = PivotValue { field: "Balance".into(), agg: PivotAgg::Sum, ..Default::default() };
    let spec = PivotSpec { rows: vec!["Division".into(), "Branch".into()], values: vec![total.clone()], ..Default::default() };
    open_tab(&mut app, src, vec![TransformStep::from_pivot_spec(spec)]);
    let pivot = app.model_ensure_key(app.tabs[1].id);
    let chart = ChartSpec { kind: ChartKind::Bar, category: "Division".into(), value: Some("Balance".into()), agg: ChartAgg::Sum, drill: ["Division", "Branch", "Product"].map(DrillLevel::column).to_vec(), ..Default::default() };
    let filter = |id: &str, field: &str| PageFilter { id: id.into(), label: field.into(), tab: key.clone(), field: field.into(), model: None, multi: false, ..Default::default() };
    let page = DashPage {
        id: "p1".into(),
        title: "Deposits".into(),
        layout: PageLayout::Columns,
        items: vec![
            item("a", DashItemKind::Kpi(KpiSpec { source: KpiSource::Value { tab: key.clone(), value: total }, table_stat: Some(TableStat::Value), ..Default::default() }), "Total balance"),
            item("b", DashItemKind::TableChart(Box::new(TableChartSpec { tab: key.clone(), chart })), "Balance by division"),
            item("c", DashItemKind::Pivot(pivot), "Balance by branch"),
            item("s", DashItemKind::Slicer(micro_parquet::slicers::SlicerSpec { filter: "f1".into(), look: Default::default() }), "Product"),
        ],
        filters: vec![filter("f1", "Product"), filter("f2", "Division"), PageFilter { kind: micro_parquet::slicers::SlicerKind::NumberRange, ..filter("f3", "Balance") }],
        ..Default::default()
    };
    app.project.active = true;
    app.project.name = "Month end".into();
    app.project.dashboard = Some(Dashboard { title: "Month end".into(), pages: vec![page], ..Default::default() });
    app.activate_panel6(Panel6::DashboardStudio);
    app.dashboard_ui.open = true;
    let mut r = Rig { app, ctx, input, what: name.to_string() };
    r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
    wait(&mut r);
    r
}

/// Draws until every job has ended.
pub(super) fn wait(r: &mut Rig) {
    for _ in 0..600 {
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.05);
        r.draw(1);
        if !r.app.jobs.any_busy() {
            r.draw(3);
            if !r.app.jobs.any_busy() {
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("{}: a job did not end: {}", r.what, r.app.status_message);
}

fn at(r: &Rig, name: &str) -> egui::Pos2 {
    let s = &r.app.shell6;
    let all = s.viewer_save.iter().flat_map(|d| &d.rects).chain(s.viewer_ask.iter().flat_map(|d| &d.rects)).chain(s.viewer_file.iter().flat_map(|d| &d.rects));
    let list: Vec<_> = all.collect();
    list.iter().find(|(n, _)| n == name).map(|(_, x)| x.center()).unwrap_or_else(|| panic!("no '{name}' in {list:?}"))
}

fn press(r: &mut Rig, name: &str) {
    let p = at(r, name);
    r.step(vec![egui::Event::PointerMoved(p)]);
    r.click_later(p);
    r.draw(2);
}

/// What the cards show, to compare the author's page with the reader's.
fn shown(r: &Rig) -> Vec<(String, ItemData)> {
    ["a", "b", "c"].iter().map(|id| (id.to_string(), r.app.dashboard_ui.items.get(*id).and_then(|v| v.data.clone()).unwrap_or_else(|| panic!("{id} has numbers: {:?}", r.app.dashboard_ui.items.get(*id).and_then(|v| v.error.clone()))))).collect()
}

fn state(r: &mut Rig, change: impl FnOnce(&mut PageState)) {
    change(&mut r.app.project.dashboard.as_mut().expect("a dashboard").pages[0].state);
    wait(r);
}

pub(super) fn assert_same(a: &Rig, b: &Rig, what: &str) {
    for ((id, x), (_, y)) in shown(a).iter().zip(&shown(b)) {
        micro_parquet::viewer_file::compare::same(x, y).unwrap_or_else(|e| panic!("{what}: card {id}: {e}"));
    }
}

/// Goes through the save window and returns the file.
fn saved(r: &mut Rig, exports: bool) -> std::path::PathBuf {
    r.app.run_command(&r.ctx.clone(), CommandId::ProjectViewerFile);
    r.draw(3);
    if exports {
        press(r, "Exports");
    }
    press(r, "Main");
    wait(r);
    let path = r.app.paths.root_dir.join(format!("month.{}", micro_parquet::viewer_file::file::ending()));
    let d = r.app.shell6.viewer_save.as_mut().expect("the window stays");
    assert!(d.built.is_some(), "{}", d.message);
    d.password = PasswordBox(SECRET.into());
    d.again = PasswordBox(SECRET.into());
    d.test_path = Some(path.clone());
    r.draw(2);
    press(r, "Main");
    wait(r);
    assert!(r.app.shell6.viewer_save.is_none() && path.exists(), "{:?}", r.app.shell6.viewer_save.as_ref().map(|d| d.message.clone()));
    assert!(r.app.status_message.starts_with(w::SAVED), "{}", r.app.status_message);
    path
}

/// Another app opens the file with `password`.
fn unlock(r: &mut Rig, path: &std::path::Path, password: &str) {
    r.app.project_open_path(path.to_path_buf());
    r.draw(3);
    r.app.shell6.viewer_ask.as_mut().expect("the password window").password = PasswordBox(password.into());
    r.draw(2);
    press(r, "Open");
    wait(r);
}

pub(super) fn reader(name: &str, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.dark_mode = dark;
    let (ctx, input) = screen(1.0, 1366.0, 768.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut r = Rig { app, ctx, input, what: name.to_string() };
    r.draw(2);
    r
}

pub(super) fn shot(r: &mut Rig, name: &str) {
    if std::env::var_os("VIEWER_WRITE_SHOTS").is_none() {
        return;
    }
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-viewer-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&dir).expect("folder");
    for _ in 0..10 {
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.1);
        r.draw(1);
    }
    let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
    let json = std::env::temp_dir().join(format!("viewer_{}_{name}.json", std::process::id()));
    crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, r.app.dark_mode);
    let png = dir.join(format!("{name}-{}.png", if r.app.dark_mode { "dark" } else { "light" }));
    let py = crate::ui::ds0_harness::python_bin().expect("python3 with numpy and Pillow");
    let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
    let _ = std::fs::remove_file(&json);
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
}

#[test]
fn viewer_the_reader_sees_the_authors_numbers_at_every_level_and_filter_without_the_data() {
    for dark in [false, true] {
        let mut a = author(&format!("viewer_author_{dark}"), dark);
        let path = saved(&mut a, false);
        let mut b = reader(&format!("viewer_reader_{dark}"), dark);
        unlock(&mut b, &path, SECRET);
        assert!(b.app.shell6.viewer_file.is_some() && b.app.tabs.is_empty(), "{}", b.app.status_message);
        assert_same(&a, &b, "as opened");
        shot(&mut b, "open");
        if dark {
            continue;
        }
        type Change = Box<dyn Fn(&mut PageState)>;
        let steps: Vec<(&str, Change)> = vec![
            ("down to the branches of Dhaka", Box::new(|s| s.drill_down("b", "Dhaka"))),
            ("down to the products of Gulshan", Box::new(|s| s.drill_down("b", "Gulshan"))),
            ("with a product picked", Box::new(|s| s.filter_picks[0] = Some(vec!["Savings".into()]))),
            ("back up to the branches", Box::new(|s| s.drill_back_to("b", 1))),
            ("back at the top, another product", Box::new(|s| { s.drill_back_to("b", 0); s.filter_picks[0] = Some(vec!["Current".into()]); })),
        ];
        for (what, f) in &steps {
            state(&mut a, f);
            state(&mut b, f);
            assert_same(&a, &b, what);
        }
        shot(&mut b, "filtered");
    }
}

#[test]
fn viewer_nothing_in_the_window_leads_to_author_mode_data_or_a_project() {
    let mut a = author("viewer_closed_author", false);
    let path = saved(&mut a, false);
    let mut b = reader("viewer_closed", false);
    unlock(&mut b, &path, SECRET);
    // the slicer card works, and the range of amounts, which the file can't carry, is gone
    assert_eq!(b.app.project.dashboard.as_ref().map(|d| d.pages[0].filters.len()), Some(2));
    let slicer = b.app.dashboard_ui.rects.iter().find(|(n, _)| n.starts_with("Slicer") && n.contains("Savings")).map(|(_, x)| x.center()).unwrap_or_else(|| panic!("the slicer's values: {:?}", b.app.dashboard_ui.rects.iter().map(|x| &x.0).collect::<Vec<_>>()));
    b.step(vec![egui::Event::PointerMoved(slicer)]);
    b.click_later(slicer);
    wait(&mut b);
    assert_eq!(b.app.project.dashboard.as_ref().and_then(|d| d.pages[0].state.filter_picks[0].clone()), Some(vec!["Savings".to_string()]));
    assert!(b.app.dashboard_ui.notice.is_empty(), "{}", b.app.dashboard_ui.notice);
    // the bar: the name, the theme and the way out; no menu, search, mode button or rail
    let names: Vec<String> = b.app.shell6.viewer_file.as_ref().expect("open").rects.iter().map(|(n, _)| n.clone()).collect();
    for n in &names {
        assert!(["Minimise", "Maximise", "Close", "Theme", "Close file", "Name", "Badge"].contains(&n.as_str()), "{n}");
    }
    assert!(!has(&b, "Export") && !b.app.exports_allowed(), "no exports");
    assert!(!has(&b, "Add page"), "no new page");
    b.app.dashboard_ui.export = Some(Default::default());
    b.draw(2);
    assert!(b.app.dashboard_ui.export.is_none(), "not by another way in either");
    // the keys that open the search, save or switch the mode do nothing
    for key in [egui::Key::K, egui::Key::S, egui::Key::O, egui::Key::N, egui::Key::Z] {
        b.step(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }]);
        b.draw(2);
    }
    assert!(!b.app.command_open && b.app.shell6.mode == AppMode::Viewer && !b.app.project.active && b.app.project.path.is_none());
    // a right click on a card opens no menu, and an edit is thrown away
    b.app.dashboard_ui.ctx_menu = Some(("a".into(), egui::pos2(400.0, 300.0)));
    b.draw(2);
    assert!(b.app.dashboard_ui.ctx_menu.is_none());
    let before = b.app.project.dashboard.clone().expect("d");
    let mut after = before.clone();
    after.pages[0].items.clear();
    assert!(!b.app.settle_dashboard_edit(before.clone(), after, false));
    assert_eq!(b.app.project.dashboard.as_ref(), Some(&before));
    assert!(b.app.dashboard_ui.notice == w::NO_EDIT);
    // Close file: an empty app in the mode it was in
    press(&mut b, "Close file");
    assert!(b.app.shell6.viewer_file.is_none() && b.app.project.dashboard.is_none() && b.app.shell6.mode == AppMode::Author);
}

#[test]
fn viewer_a_wrong_password_asks_again_and_closes_nothing() {
    let mut a = author("viewer_wrong", false);
    let path = saved(&mut a, true);
    let tabs = a.app.tabs.len();
    unlock(&mut a, &path, "not the password");
    let ask = a.app.shell6.viewer_ask.as_ref().expect("it asks again");
    assert!(ask.message.to_lowercase().contains("password") && ask.password.0.is_empty(), "{}", ask.message);
    assert_dialog_fits(&a.ctx, w::OPEN_WINDOW, "password window");
    shot(&mut a, "password");
    press(&mut a, "Cancel");
    assert!(a.app.shell6.viewer_ask.is_none() && a.app.shell6.viewer_file.is_none());
    assert!(a.app.tabs.len() == tabs && a.app.project.active && a.app.project.name == "Month end" && a.app.shell6.mode == AppMode::Author, "all as it was");
    // with the right one the project gives way; exports were allowed, without the kinds that hold more than the screen
    let currency = micro_parquet::numfmt::currency();
    unlock(&mut a, &path, SECRET);
    assert!(a.app.shell6.viewer_file.is_some() && a.app.tabs.is_empty() && !a.app.project.active);
    assert!(a.app.exports_allowed() && has(&a, "Export"));
    click(&mut a, "Export");
    shot(&mut a, "export");
    let lines: Vec<String> = a.app.dashboard_ui.rects.iter().map(|(n, _)| n.clone()).filter(|n| n.contains("HTML") || n.contains("JSON") || n.contains("PDF")).collect();
    assert!(lines.iter().any(|n| n.contains("PDF")) && !lines.iter().any(|n| n.contains("HTML") || n.contains("JSON")), "{lines:?}");
    a.app.close_viewer_file();
    assert_eq!(micro_parquet::numfmt::currency(), currency);
}

#[test]
fn viewer_the_save_window_checks_first_and_a_changed_choice_checks_again() {
    let mut r = author("viewer_save", false);
    r.app.run_command(&r.ctx.clone(), CommandId::ProjectViewerFile);
    r.draw(3);
    let d = |r: &Rig| r.app.shell6.viewer_save.as_ref().map(|d| (d.built.is_some(), d.exports, d.pages.len(), d.filters.len())).expect("open");
    assert_eq!(d(&r), (false, false, 1, 2), "every page and filter, no exports, nothing made yet");
    press(&mut r, "Main");
    wait(&mut r);
    assert!(d(&r).0);
    assert_dialog_fits(&r.ctx, w::SAVE_WINDOW, "save window");
    shot(&mut r, "save");
    press(&mut r, "Filter Division");
    assert_eq!(d(&r), (false, false, 1, 1), "a changed choice throws the contents away");
    press(&mut r, "Main");
    wait(&mut r);
    // no password, a short one, two that differ: the button stays off and nothing is written
    let path = r.app.paths.root_dir.join("never.mpview");
    for (p, q) in [("", ""), ("short", "short"), (SECRET, "long enough 2")] {
        let s = r.app.shell6.viewer_save.as_mut().expect("open");
        (s.password, s.again, s.test_path) = (PasswordBox(p.into()), PasswordBox(q.into()), Some(path.clone()));
        r.draw(2);
        press(&mut r, "Main");
        wait(&mut r);
        assert!(!path.exists() && r.app.shell6.viewer_save.is_some());
    }
    assert!(!format!("{:?}", r.app.shell6.viewer_save).contains(SECRET), "a password is never printed");
    press(&mut r, "Cancel");
    assert!(r.app.shell6.viewer_save.is_none());
    // Viewer mode saves none
    r.app.set_shell_mode(AppMode::Viewer);
    r.app.open_viewer_save();
    assert!(r.app.shell6.viewer_save.is_none() && r.app.status_message == w::AUTHOR_ONLY);
}
