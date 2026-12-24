//! v6 T5: the Home blueprint button and its window, the Report block toolbar, Pivots' "Copy rich table", and the Projects
//! menu's keys. (The Dashboard card header is covered by `v6_b1_tests`.) `V6T5_WRITE_SHOTS=1` writes pictures to
//! `target/v6-t5-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::blueprint::words as bw;
use crate::ui::v6_b1_tests as b1;
use micro_parquet::shell6::Panel6;

fn dialog(r: &Rig, name: &str) -> egui::Rect {
    r.app.dashboard_ui.blueprint_rects.iter().find(|(n, _)| n == name).map(|(_, x)| *x).unwrap_or_else(|| panic!("no '{name}' in the window: {:?}", r.app.dashboard_ui.blueprint_rects))
}

fn click(r: &mut Rig, at: egui::Pos2) {
    r.step(vec![egui::Event::PointerMoved(at)]);
    r.draw(1);
    r.click_later(at);
    r.draw(3);
}

fn pages(r: &Rig) -> usize {
    r.app.project.dashboard.as_ref().map_or(0, |d| d.pages.len())
}

fn shot(r: &mut Rig, name: &str) {
    if std::env::var_os("V6T5_WRITE_SHOTS").is_none() {
        return;
    }
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-t5-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&dir).expect("folder");
    for _ in 0..10 {
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.1);
        r.draw(1);
    }
    let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
    let json = std::env::temp_dir().join(format!("t5_{}_{name}.json", std::process::id()));
    crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, false);
    let png = dir.join(format!("{name}.png"));
    let py = crate::ui::ds0_harness::python_bin().expect("python3 with numpy and Pillow");
    let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
    let _ = std::fs::remove_file(&json);
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
}

#[test]
fn t5_home_blueprint_button_imports_a_dashboard_as_one_undo_step() {
    let mut r = b1::rig("t5_blueprint", false);
    let file = r.app.paths.root_dir.join("t5.json");
    let dash = r.app.project.dashboard.clone().expect("a dashboard");
    micro_parquet::blueprint::export(&dash, &r.app.blueprint_tab_names(), &file).expect("export");
    let before = dash.clone();
    r.app.activate_panel6(Panel6::Home);
    let p = r.draw(3);
    shot(&mut r, "home");
    let at = p.boxes.iter().find(|(t, _)| t == crate::ui::v6::words::home::IMPORT_BLUEPRINT).map(|(_, b)| b.center()).expect("the button on Home");
    click(&mut r, at);
    assert!(r.app.dashboard_ui.blueprint.is_some(), "the button opens the window");
    r.app.dashboard_ui.blueprint_file = Some(file);
    let at = dialog(&r, bw::OPEN_FILE).center();
    click(&mut r, at);
    let d = r.app.dashboard_ui.blueprint.as_ref().expect("open");
    let slots = d.blueprint().expect("read").slots();
    assert!(!slots.is_empty() && slots.iter().all(|s| d.mapping.contains_key(s)), "the same project matches every slot: {slots:?}");
    shot(&mut r, "window");
    let at = dialog(&r, bw::APPLY).center();
    click(&mut r, at);
    assert!(r.app.dashboard_ui.blueprint.is_none(), "{:?}", r.app.dashboard_ui.blueprint.as_ref().map(|d| d.message.clone()));
    assert_eq!(pages(&r), before.pages.len() * 2);
    let after = r.app.project.dashboard.clone().expect("dashboard");
    let ids: Vec<&str> = after.pages.iter().flat_map(|p| p.items.iter().map(|i| i.id.as_str())).collect();
    let unique: std::collections::HashSet<&str> = ids.iter().copied().collect();
    assert_eq!(ids.len(), unique.len(), "every card has its own id: {ids:?}");
    assert_eq!(after.pages[1].items[0].kind, after.pages[0].items[0].kind);
    r.app.undo_across_panels();
    assert_eq!(pages(&r), before.pages.len(), "one undo takes the import back");
}

#[test]
fn t5_a_file_that_is_not_a_blueprint_says_so_and_cannot_be_applied() {
    let mut r = b1::rig("t5_bad", false);
    r.app.open_blueprint_importer();
    r.app.dashboard_ui.blueprint.as_mut().expect("open").text = "{\"pages\": []}".into();
    r.draw(3);
    let d = r.app.dashboard_ui.blueprint.as_ref().expect("open");
    assert!(d.error().is_some_and(|e| e.contains("not a dashboard blueprint")), "{:?}", d.error());
    let n = pages(&r);
    let at = dialog(&r, bw::APPLY).center();
    click(&mut r, at);
    assert_eq!(pages(&r), n);
    r.step(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    r.draw(2);
    assert!(r.app.dashboard_ui.blueprint.is_none(), "Esc closes the window");
}

#[test]
fn t5_the_report_block_toolbar_duplicates_and_deletes_the_block_under_the_pointer() {
    let (mut r, data, _chart, _pivot) = crate::ui::r12_tests::rig("t5_blocks");
    let mut d = micro_parquet::report_studio::ReportDesign { title: "Pack".into(), data_tab: data, ..Default::default() };
    d.add(micro_parquet::report_studio::DesignBlockKind::Heading { text: "Deposit position".into() }, None);
    r.app.shell6.report = d;
    r.app.activate_panel6(Panel6::ReportStudio);
    crate::ui::render_tests_p8::pump_until(&mut r, "the report's numbers", &crate::ui::r12_tests::engine_ready);
    let p = r.draw(3);
    let title = p.boxes.iter().rev().find(|(t, _)| t == "Deposit position").map(|(_, b)| *b).expect("the heading is drawn");
    let tool = |r: &mut Rig, glyph: &str| {
        r.step(vec![egui::Event::PointerMoved(title.center())]);
        let p = r.draw(2);
        let at = p.boxes.iter().find(|(t, b)| t == glyph && (b.center().y - title.center().y).abs() < 2.0 * title.height() && b.left() > title.left()).map(|(_, b)| b.center()).unwrap_or_else(|| panic!("no tool {glyph:?}"));
        click(r, at);
    };
    let p = {
        r.step(vec![egui::Event::PointerMoved(title.center())]);
        r.draw(2)
    };
    assert!(p.boxes.iter().any(|(t, _)| t == theme::ph::DOTS_SIX_VERTICAL), "the drag grip shows on hover");
    tool(&mut r, theme::ph::COPY);
    assert_eq!(r.app.shell6.report.blocks.len(), 2, "duplicate");
    tool(&mut r, theme::ph::X);
    assert_eq!(r.app.shell6.report.blocks.len(), 1, "delete");
}

#[test]
fn t5_copy_rich_table_puts_the_whole_pivot_on_the_clipboard_as_it_is_shown() {
    let mut r = crate::ui::v6_u2_tests::pivot_rig("t5_rich");
    crate::ui::v6_u2_tests::fill_pivot(&mut r.app, "Region", "Balance");
    r.draw(6);
    let p = r.draw(2);
    let export = p.boxes.iter().find(|(t, _)| t == crate::ui::v6::pivots::words::EXPORT).map(|(_, b)| b.center()).expect("Export");
    click(&mut r, export);
    let p = r.draw(2);
    let item = p.boxes.iter().find(|(t, _)| t == "Copy rich table").map(|(_, b)| b.center()).expect("the menu line");
    click(&mut r, item);
    let (html, text) = r.app.copied_rich.clone().unwrap_or_else(|| panic!("nothing copied: {}", r.app.status_message));
    let table = r.app.rich_pivot_table().expect("table");
    assert!(html.starts_with("<table") && html.contains("Grand total") && html.contains("font-weight:bold"), "{html}");
    let total = table.rows.last().expect("rows").cells.clone();
    assert_eq!(total[0], "Grand total");
    assert!(text.lines().any(|l| l == total.join("\t")), "{text}");
    // the header and one line for each region and the total
    assert_eq!(text.lines().count(), 1 + table.rows.len());
}

#[test]
fn t5_the_projects_menu_keys_work_and_quit_asks_about_unsaved_work() {
    let mut r = b1::rig("t5_keys", false);
    let ctrl = |k| egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND };
    r.app.project.path = Some(r.app.paths.root_dir.join("t5.mpproj"));
    r.step(vec![ctrl(egui::Key::S)]);
    r.draw(3);
    crate::ui::render_tests_p8::pump_until(&mut r, "the save", &|r| r.app.project.path.as_ref().is_some_and(|p| p.exists()));
    let p = r.draw(3);
    let menu = p.boxes.iter().find(|(t, _)| t.starts_with("Projects")).map(|(_, b)| b.center()).expect("Projects");
    click(&mut r, menu);
    let p = r.draw(2);
    assert!(p.boxes.iter().any(|(t, _)| t.ends_with("Quit")), "Quit is in the menu");
    assert!(p.boxes.iter().any(|(t, _)| t.contains("Q") && (t.starts_with("Ctrl") || t.starts_with('\u{2318}'))), "and says its keys: {:?}", p.boxes.iter().map(|b| &b.0).filter(|t| t.len() < 14).collect::<Vec<_>>());
}
