//! v6 M1: the Model page against the prototype (Pivotry-v6.html, `renderModelWorkspace`, `drawModelConnectors`,
//! `openRelationshipDialog`). `M1_WRITE_SHOTS=1` writes the pictures (light and dark) to `target/v6-m1-shots/<edition>/`.

use crate::ui::prelude::*;
use polars::prelude::{col, df, DataType, IntoLazy};
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{settle, test_app};
use crate::ui::v6::model::{card_height, connector_points, curve_points, distance_to, star_layout, CardKind, ModelAct};
use micro_parquet::model::{AsOf, KeyCheck, KeyPair, Link, UnmatchedKey};
use micro_parquet::shell6::Panel6;

const SIZES: [(f32, f32, f32); 2] = [(1.25, 1229.0, 820.0), (1.0, 800.0, 560.0)];

fn parquet(app: &MicroParquetApp, name: &str, mut df: DataFrame) -> TabSource {
    let path = app.paths.temp_dir.join(format!("{name}.parquet"));
    std::fs::create_dir_all(&app.paths.temp_dir).expect("temp");
    polars::prelude::ParquetWriter::new(std::fs::File::create(&path).expect("file")).finish(&mut df).expect("parquet");
    TabSource::SingleFile { path, is_parquet: true, config: IngestionConfig::default() }
}

/// The prototype's three tables: 36 deposits (one on branch B99, which the branch master lacks), 8 branches, 5 products.
fn tables() -> (DataFrame, DataFrame, DataFrame) {
    let n = 36usize;
    let branches = ["B01", "B02", "B03", "B04", "B05", "B06", "B07", "B08"];
    let products = ["SB", "CD", "FDR", "SND", "DPS"];
    let d0 = chrono::NaiveDate::from_ymd_opt(2026, 12, 18).expect("date");
    let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).expect("epoch");
    let days = (d0 - epoch).num_days() as i32;
    let branch: Vec<String> = (0..n).map(|i| if i == 7 { "B99".to_string() } else { branches[i % 8].to_string() }).collect();
    let deposits = df!(
        "Account_ID" => (0..n).map(|i| format!("AC{:05}", i + 1)).collect::<Vec<_>>(),
        "As_Of_Date" => vec![days; n],
        "Branch_Code" => branch,
        "Product_Code" => (0..n).map(|i| products[i % 5].to_string()).collect::<Vec<_>>(),
        "Counterparty" => (0..n).map(|i| format!("Client {}", i % 9)).collect::<Vec<_>>(),
        "Segment" => (0..n).map(|i| if i % 3 == 0 { "Corporate" } else { "Retail" }.to_string()).collect::<Vec<_>>(),
        "Currency" => vec!["BDT"; n],
        "Maturity_Bucket" => (0..n).map(|i| ["0-1M", "1-3M", "3-12M"][i % 3].to_string()).collect::<Vec<_>>(),
        "Balance" => (0..n).map(|i| 1_000_000i64 + i as i64 * 125_000).collect::<Vec<_>>(),
        "Rate_Pct" => (0..n).map(|i| 6.5 + (i % 7) as f64 * 0.25).collect::<Vec<_>>(),
        "Cost_Of_Funds" => (0..n).map(|i| 6.0 + (i % 5) as f64 * 0.2).collect::<Vec<_>>(),
        "Status" => vec!["Active"; n]
    )
    .expect("deposits");
    let deposits = deposits.lazy().with_column(col("As_Of_Date").cast(DataType::Date)).collect().expect("date column");
    let branch_master = df!(
        "Branch_Code" => branches.to_vec(),
        "Branch_Name" => branches.iter().map(|b| format!("Branch {b}")).collect::<Vec<_>>(),
        "Region" => ["Dhaka", "Dhaka", "Ctg", "Ctg", "Sylhet", "Khulna", "Rajshahi", "Dhaka"].to_vec(),
        "Division" => ["North", "South", "East", "East", "North", "West", "West", "South"].to_vec(),
        "RM_Head" => ["A", "B", "C", "D", "E", "F", "G", "H"].to_vec()
    )
    .expect("branches");
    let product_master = df!(
        "Product_Code" => products.to_vec(),
        "Product_Name" => ["Savings", "Current", "Fixed deposit", "Short notice", "Scheme"].to_vec(),
        "Product_Group" => ["CASA", "CASA", "Term", "CASA", "Term"].to_vec(),
        "ALCO_Class" => ["Core", "Core", "Volatile", "Core", "Volatile"].to_vec(),
        "Target_Rate_Pct" => [6i64, 2, 9, 5, 9].to_vec()
    )
    .expect("products");
    (deposits, branch_master, product_master)
}

fn pump(r: &mut Rig, what: &str, done: &dyn Fn(&Rig) -> bool) {
    for _ in 0..400 {
        if done(r) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        r.draw(1);
    }
    panic!("{}: timed out waiting for {what}", r.what);
}

/// The prototype's model: deposits linked to the branch and product masters, the calendar on As_Of_Date, the Model page open.
pub(super) fn rig(name: &str, size: (f32, f32, f32), dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    app.shell6.rail_collapsed = true;
    let (ctx, input) = screen(size.0, size.1, size.2);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let (dep, br, pr) = tables();
    for (title, df) in [("alco_deposits", dep), ("branch_master", br), ("product_master", pr)] {
        let src = parquet(&app, title, df);
        app.create_tab_from_source(title.into(), src, Vec::new(), std::collections::HashMap::new());
    }
    let mut r = Rig { app, ctx, input, what: format!("{name} {}x{}", size.1, size.2) };
    pump(&mut r, "the tables", &|r| r.app.tabs.len() == 3 && r.app.tabs.iter().all(|t| t.cached_slice.height() > 0));
    r.app.project.active = true;
    let ids: Vec<u64> = r.app.tabs.iter().map(|t| t.id).collect();
    let keys: Vec<String> = ids.iter().map(|id| r.app.model_ensure_key(*id)).collect();
    let link = |lookup: &str, col: &str| Link { data_tab: keys[0].clone(), lookup_tab: lookup.to_string(), keys: vec![KeyPair { data: col.into(), lookup: col.into() }], unmatched_value: Some("Balance".into()) };
    r.app.project.model.links = vec![link(&keys[1], "Branch_Code"), link(&keys[2], "Product_Code")];
    r.app.model_calendar_on();
    r.app.model_set_date_link(ids[0], Some("As_Of_Date".into())).expect("date link");
    r.app.activate_panel6(Panel6::Model);
    pump(&mut r, "the key checks", &|r| r.app.project.model.all_links().iter().all(|l| r.app.project.model_ui.runtime.get(&(l.data_tab.clone(), l.lookup_tab.clone())).is_some_and(|rt| rt.check.is_some())));
    r.draw(3);
    r
}

fn rect(r: &Rig, name: &str) -> egui::Rect {
    r.app.ws.model_rects.iter().find(|(n, _)| n == name).map(|(_, x)| *x).unwrap_or_else(|| panic!("{}: no '{name}' in {:?}", r.what, r.app.ws.model_rects.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()))
}

fn has(r: &Rig, name: &str) -> bool {
    r.app.ws.model_rects.iter().any(|(n, _)| n == name)
}

// ------------------------------------------------------------------------------------------------ geometry against the prototype

#[test]
fn m1_cards_and_auto_layout_have_the_prototypes_sizes_and_places() {
    // measured in the prototype: the 12-column fact card is 244.9 px (its columns scroll past 210), a 5-column lookup 151.8
    assert!((card_height(12) - 244.9).abs() < 0.1, "{}", card_height(12));
    assert!((card_height(5) - 151.8).abs() < 0.1, "{}", card_height(5));
    let cards = vec![("dep".to_string(), CardKind::Fact, card_height(12)), ("br".to_string(), CardKind::Lookup, card_height(5)), ("pr".to_string(), CardKind::Lookup, card_height(5)), ("cal".to_string(), CardKind::Date, card_height(5)), ("x".to_string(), CardKind::Table, card_height(2))];
    let at = star_layout(&cards);
    assert_eq!(at["dep"], egui::pos2(350.0, 185.0));
    assert_eq!(at["br"], egui::pos2(52.0, 65.0));
    assert_eq!(at["pr"], egui::pos2(675.0, 65.0));
    assert_eq!(at["cal"], egui::pos2(350.0, 18.0));
    assert!(at["x"].x > 675.0 + theme::MODEL_CARD_W, "a table with no link is right of the lookups");
}

#[test]
fn m1_a_connector_is_the_prototypes_curve_and_a_click_near_it_finds_it() {
    // branch_master (52, 65) to alco_deposits (350, 185): the prototype's path is "M 276 141 C 324 141, 302 307.5, 350 307.5"
    let a = egui::Rect::from_min_size(egui::pos2(52.0, 65.0), egui::vec2(224.0, 151.8));
    let b = egui::Rect::from_min_size(egui::pos2(350.0, 185.0), egui::vec2(224.0, 244.9));
    let p = connector_points(a, b);
    let near = |q: egui::Pos2, x: f32, y: f32| (q.x - x).abs() < 0.2 && (q.y - y).abs() < 0.2;
    assert!(near(p[0], 276.0, 140.9) && near(p[1], 324.0, 140.9) && near(p[2], 302.0, 307.45) && near(p[3], 350.0, 307.45), "{p:?}");
    // the calendar straight above: a vertical curve from its bottom edge to the fact table's top
    let cal = egui::Rect::from_min_size(egui::pos2(350.0, 18.0), egui::vec2(224.0, 151.8));
    let v = connector_points(cal, b);
    assert!(near(v[0], 462.0, 169.8) && near(v[3], 462.0, 185.0) && near(v[1], 462.0, 209.8), "{v:?}");
    let line = curve_points(p);
    assert!(distance_to(&line, egui::pos2(313.0, 224.0)) < theme::MODEL_LINK_HIT, "the middle of the curve");
    assert!(distance_to(&line, egui::pos2(200.0, 400.0)) > theme::MODEL_LINK_HIT, "far from the curve");
}

#[test]
fn m1_the_unmatched_total_is_the_engines_sum_and_never_made_up() {
    let none = KeyCheck { lookup_rows: 8, ..Default::default() };
    assert_eq!(none.unmatched_text(), "0 (sum 0.00)", "no unmatched key carries nothing, whatever the column");
    let two = KeyCheck { unmatched: vec![UnmatchedKey { key: vec!["B99".into()], rows: 2, sum: Some(1_000.5) }, UnmatchedKey { key: vec!["B98".into()], rows: 1, sum: Some(250.25) }], value_column: Some("Balance".into()), ..Default::default() };
    assert_eq!(two.unmatched_text(), "2 (sum 1,250.75)");
    let no_col = KeyCheck { value_column: None, ..two.clone() };
    assert_eq!(no_col.unmatched_total(), None, "no value column picked: no sum is shown");
    assert_eq!(no_col.unmatched_text(), "2");
    let dup = KeyCheck { lookup_rows: 10, duplicate_keys: 1, duplicate_rows: 3, ..Default::default() };
    assert!(!dup.lookup_unique());
    assert_eq!(dup.lookup_distinct(), 8, "10 rows, one key on 3 of them: 8 different keys");
}

// ------------------------------------------------------------------------------------------------ the page in the app

#[test]
fn m1_the_page_has_the_prototypes_header_canvas_and_inspector_at_two_sizes() {
    for size in SIZES {
        let r = rig("m1_layout", size, false);
        let what = r.what.clone();
        let screen = r.ctx.content_rect();
        let (new, auto) = (rect(&r, "New Connection"), rect(&r, "Auto-Layout"));
        assert!((auto.right() - (screen.right() - theme::MODEL_HEAD_PAD_X)).abs() < 1.0, "{what}: Auto-Layout ends 12.5 px from the edge: {auto:?}");
        assert!((auto.left() - new.right() - theme::MODEL_BTN_GAP).abs() < 1.0, "{what}: the two buttons are 6.25 px apart");
        assert!((new.height() - 22.5).abs() < 0.6, "{what}: pv-btn-xs is 22.5 px high: {new:?}");
        let side = rect(&r, "Key check box");
        assert!((side.width() - (theme::MODEL_SIDE_W - 2.0 * theme::MODEL_SIDE_PAD - 1.0)).abs() < 1.5, "{what}: the inspector is 295 px with 10.9 px padding: {side:?}");
        for name in ["Card alco_deposits", "Card branch_master", "Card product_master", "Card Calendar", "Connector 0", "Connector 1", "Steps box", "Fiscal year start", "As-of date"] {
            assert!(has(&r, name), "{what}: '{name}' is drawn");
        }
        let fact = rect(&r, "Card alco_deposits");
        assert!((fact.width() - 224.0).abs() < 0.1 && (fact.height() - 244.9).abs() < 0.2, "{what}: {fact:?}");
        let (br, pr) = (rect(&r, "Card branch_master"), rect(&r, "Card product_master"));
        assert!(br.right() < fact.left() && pr.left() > fact.right(), "{what}: the star: lookups either side of the fact table");
        assert!(rect(&r, "Card Calendar").bottom() < fact.top(), "{what}: the calendar above it");
    }
}

#[test]
fn m1_the_key_check_shows_the_unmatched_keys_with_their_sum_and_each_lookup_unique() {
    let r = rig("m1_keys", SIZES[0], false);
    let l = r.app.project.model.links[0].clone();
    let check = r.app.project.model_ui.runtime[&(l.data_tab.clone(), l.lookup_tab.clone())].check.clone().expect("checked");
    assert_eq!(check.unmatched.len(), 1, "B99 has no branch");
    // account 8 (index 7) carries 1,000,000 + 7 × 125,000
    assert_eq!(check.unmatched_text(), "1 (sum 1,875,000.00)");
    assert!(has(&r, "Unmatched 0") && has(&r, "Unmatched 1"), "one line per link");
    assert!(has(&r, "Unique branch_master.Branch_Code") && has(&r, "Unique product_master.Product_Code") && has(&r, "Unique Calendar.Date"));
    let mut r = r;
    let b = rect(&r, "Open key check");
    r.click_later(b.center());
    assert_eq!(r.app.active_tool, ActiveToolModal::ModelKeyCheck, "Open key check… opens the key check");
}

#[test]
fn m1_a_click_on_a_connector_edits_its_link_and_saving_is_one_undoable_step() {
    let mut r = rig("m1_edit", SIZES[0], false);
    let pill = rect(&r, "Connector 1");
    r.click_later(pill.center());
    let d = r.app.project.model_ui.page.dialog.clone().expect("the dialog is open");
    assert_eq!(d.editing, Some(1));
    assert_eq!((d.from_col.as_str(), d.to_col.as_str()), ("Product_Code", "Product_Code"));
    assert!(has(&r, "Delete Connection") && has(&r, "Save Connection") && has(&r, "Key validation"));
    let dlg = rect(&r, "Dialog");
    assert!((dlg.width() - theme::LINK_DLG_W).abs() < 1.5, "{}: 540 px wide: {dlg:?}", r.what);
    // the link was checked, so the strip says how many different keys the lookup has
    // change the data column to Segment: the link is refused (no product has a Segment code) only by the key check; validate_link allows it
    let before = r.app.project.model.links.clone();
    let log = r.app.project.step_log.len();
    if let Some(d) = r.app.project.model_ui.page.dialog.as_mut() {
        d.to_col = "Currency".into();
    }
    r.draw(2);
    let save = rect(&r, "Save Connection");
    r.click_later(save.center());
    assert!(r.app.project.model_ui.page.dialog.is_none(), "saved: {:?}", r.app.project.model_ui.page.dialog);
    assert_eq!(r.app.project.model.links[1].keys[0].data, "Currency");
    assert_eq!(r.app.project.step_log.len(), log + 1);
    assert!(r.app.project.step_log.last().is_some_and(|l| l.change.starts_with("Edit link")), "{:?}", r.app.project.step_log.last());
    r.app.undo_across_panels();
    assert_eq!(r.app.project.model.links, before, "Undo puts the link back");
    r.app.redo_across_panels();
    assert_eq!(r.app.project.model.links[1].keys[0].data, "Currency", "Redo makes it again");
}

#[test]
fn m1_new_connection_refuses_one_table_twice_and_delete_removes_a_link() {
    let mut r = rig("m1_new", SIZES[0], false);
    let b = rect(&r, "New Connection");
    r.click_later(b.center());
    let d = r.app.project.model_ui.page.dialog.clone().expect("open");
    assert_eq!(d.editing, None);
    assert!(d.from.is_some() && d.to.is_some() && d.from != d.to, "{d:?}");
    if let Some(d) = r.app.project.model_ui.page.dialog.as_mut() {
        d.from = d.to;
    }
    r.draw(2);
    let save = rect(&r, "Save Connection");
    r.click_later(save.center());
    assert_eq!(r.app.project.model_ui.page.dialog.as_ref().map(|d| d.error.as_str()), Some(crate::ui::v6::words::model::SAME_TABLE));
    // Esc closes it
    r.step(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    r.draw(2);
    assert!(r.app.project.model_ui.page.dialog.is_none(), "Esc closes the dialog");
    // delete the product link from its card in the list
    let card = rect(&r, "Link card 1");
    r.click_later(card.center());
    let del = rect(&r, "Delete Connection");
    r.click_later(del.center());
    assert_eq!(r.app.project.model.links.len(), 1);
    assert!(r.app.project.step_log.last().is_some_and(|l| l.change.starts_with("Remove link")));
    r.app.undo_across_panels();
    assert_eq!(r.app.project.model.links.len(), 2, "Undo brings it back");
}

#[test]
fn m1_the_as_of_date_is_typed_day_month_year_and_the_fiscal_year_start_is_undoable() {
    let mut r = rig("m1_asof", SIZES[0], false);
    assert_eq!(r.app.project.model.as_of, AsOf::Latest);
    let f = rect(&r, "As-of date");
    r.click_later(f.center());
    r.step(vec![egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }]);
    r.step(vec![egui::Event::Text("31/12/2026".into())]);
    r.step(vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    r.draw(3);
    assert_eq!(r.app.project.model.as_of, AsOf::Date("2026-12-31".into()), "D/M/Y is read as day/month/year");
    assert!(r.app.project.step_log.last().is_some_and(|l| l.change == "Set the as-of date to 31/12/2026"), "{:?}", r.app.project.step_log.last());
    // a date that is not one is refused in words, and nothing changes
    r.click_later(f.center());
    r.step(vec![egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }]);
    r.step(vec![egui::Event::Text("31/13/2026".into())]);
    r.step(vec![egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    r.draw(3);
    assert_eq!(r.app.project.model.as_of, AsOf::Date("2026-12-31".into()));
    assert!(r.app.project.model_ui.page.as_of_error.contains("day/month/year"), "{}", r.app.project.model_ui.page.as_of_error);
    assert!(has(&r, "As-of error"));
    r.app.undo_across_panels();
    assert_eq!(r.app.project.model.as_of, AsOf::Latest, "Undo goes back to the latest data");
    // the fiscal year start
    let start = r.app.project.model.calendar.as_ref().map(|c| c.settings.fy_start_month);
    r.app.model_page_act(ModelAct::SetFiscalStart(7));
    assert_eq!(r.app.project.model.calendar.as_ref().map(|c| c.settings.fy_start_month), Some(7));
    assert!(r.app.project.step_log.last().is_some_and(|l| l.change == "Set the fiscal year start to July"));
    r.app.undo_across_panels();
    assert_eq!(r.app.project.model.calendar.as_ref().map(|c| c.settings.fy_start_month), start);
}

#[test]
fn m1_a_card_moves_by_its_head_and_auto_layout_puts_it_back() {
    let mut r = rig("m1_drag", SIZES[0], false);
    let card = rect(&r, "Card branch_master");
    let head = egui::pos2(card.left() + 40.0, card.top() + 12.0);
    let to = head + egui::vec2(60.0, 40.0);
    r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
    r.step(vec![egui::Event::PointerMoved(head), egui::Event::PointerButton { pos: head, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }]);
    for i in 1..=6 {
        r.step(vec![egui::Event::PointerMoved(head + (to - head) * (i as f32 / 6.0))]);
    }
    r.step(vec![egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
    r.draw(2);
    let moved = rect(&r, "Card branch_master");
    assert!((moved.left() - card.left() - 60.0).abs() < 12.0 && (moved.top() - card.top() - 40.0).abs() < 12.0, "{card:?} -> {moved:?}");
    let b = rect(&r, "Auto-Layout");
    r.click_later(b.center());
    let back = rect(&r, "Card branch_master");
    assert!((back.min - card.min).length() < 0.5, "{card:?} -> {back:?}");
}

#[test]
fn m1_a_set_up_step_opens_its_step_of_the_set_up() {
    // the steps box is below the fold of the small window: use the prototype's 1536 × 864
    let mut r = rig("m1_steps", (1.0, 1536.0, 864.0), false);
    let s = rect(&r, "Step Calendar");
    r.click_later(s.center());
    assert_eq!(r.app.active_tool, ActiveToolModal::ModelCalendar);
    let mut r = rig("m1_steps2", (1.0, 1536.0, 864.0), false);
    let b = rect(&r, "Calendar set-up");
    r.click_later(b.center());
    assert_eq!(r.app.active_tool, ActiveToolModal::ModelCalendar);
}

// ------------------------------------------------------------------------------------------------ pictures

#[test]
fn m1_write_the_pictures() {
    if std::env::var("M1_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("M1_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-m1-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    let write = |r: &mut Rig, name: &str, dark: bool| {
        settle(&mut r.app);
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("m1_{}_{name}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    };
    for dark in [false, true] {
        // the prototype's window: 1536 × 864 at 100%
        let mut r = rig("m1_shot", (1.0, 1536.0, 864.0), dark);
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
        r.draw(3);
        write(&mut r, "Model", dark);
        let pill = rect(&r, "Connector 0");
        r.click_later(pill.center());
        for _ in 0..4 {
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.25);
            r.draw(2);
        }
        write(&mut r, "Model-Edit-Relationship", dark);
    }
}
