//! v6 B1: the Dashboard studio against the prototype (Pivotry-v6.html, `renderDashboardStudio`): the 12-column grid and its corner
//! drag, the Card Inspector's sliders and Immune box, Focus, the page shapes, bookmarks, a new page, Viewer mode, the change path.
//! `B1_WRITE_SHOTS=1` writes the pictures to `target/v6-b1-shots/<edition>/`.

use crate::ui::render_tests_p4::Rig;
use crate::ui::v6_v3_tests::rig as kpi_rig;
use micro_parquet::dash_columns::{self as cols, CardSpan};
use micro_parquet::dashboard::*;
use micro_parquet::shell6::{AppMode, Panel6};

/// The V3 rig (a deposits table and three KPI cards made from its columns) with the Dashboard studio open on its 12-column page.
pub(super) fn rig(name: &str, dark: bool) -> Rig {
    let mut r = kpi_rig(name, (1.0, 1536.0, 864.0), dark);
    r.app.activate_panel6(Panel6::DashboardStudio);
    r.app.ws.view = micro_parquet::workspace::View::Dashboard;
    r.app.dashboard_ui.open = true;
    assert_eq!(page(&r).layout, PageLayout::Columns, "a new dashboard page is a 12-column page");
    r.draw(4);
    r
}

fn page(r: &Rig) -> DashPage {
    r.app.project.dashboard.as_ref().expect("a dashboard").pages[r.app.dashboard_ui.page].clone()
}

pub(super) fn rect(r: &Rig, name: &str) -> egui::Rect {
    let rs = &r.app.dashboard_ui.rects;
    rs.iter().find(|(n, _)| n == name).map(|(_, x)| *x).unwrap_or_else(|| panic!("{}: no '{name}' in {:?}", r.what, rs.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()))
}

pub(super) fn has(r: &Rig, name: &str) -> bool {
    r.app.dashboard_ui.rects.iter().any(|(n, _)| n == name)
}

pub(super) fn click(r: &mut Rig, name: &str) {
    let at = rect(r, name).center();
    click_at(r, at);
}

fn click_at(r: &mut Rig, at: egui::Pos2) {
    r.step(vec![egui::Event::PointerMoved(at)]);
    r.draw(1);
    r.click_later(at);
    r.draw(2);
}

fn hover(r: &mut Rig, name: &str) {
    let at = rect(r, name).center();
    r.step(vec![egui::Event::PointerMoved(at)]);
    r.draw(2);
}

fn drag(r: &mut Rig, from: egui::Pos2, to: egui::Pos2) {
    let b = |pressed, pos| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    r.step(vec![egui::Event::PointerMoved(from)]);
    r.step(vec![b(true, from)]);
    for k in 1..=6 {
        r.step(vec![egui::Event::PointerMoved(from + (to - from) * (k as f32 / 6.0))]); // pointer travel, not a size
    }
    r.step(vec![b(false, to)]);
    r.draw(3);
}

#[test]
fn b1_the_corner_drag_and_the_inspector_sliders_size_a_card_in_columns_and_pixels() {
    let mut r = rig("b1_size", false);
    let id = page(&r).items[0].id.clone();
    click(&mut r, &format!("Title {id}"));
    assert_eq!(r.app.dashboard_ui.selected.as_deref(), Some(id.as_str()));
    let start = cols::span_of(&page(&r).items[0]);
    assert_eq!(start, CardSpan { cols: 3, height: 108 }, "a KPI card takes 3 columns, 108 px (the prototype's addDashCard)");
    // the corner: two columns wider, 40 px taller (snapped to 8)
    let card_w = rect(&r, &format!("Item {id}")).width();
    let col_w = (card_w - 2.0 * crate::ui::theme::DASH_GRID_GAP) / 3.0 + crate::ui::theme::DASH_GRID_GAP;
    let h = rect(&r, &format!("Resize {id}")).center();
    drag(&mut r, h, h + egui::vec2(2.0 * col_w, 40.0)); // pointer travel, not a size
    let s = cols::span_of(&page(&r).items[0]);
    assert_eq!(s, CardSpan { cols: 5, height: 152 }, "the corner drag: whole columns, 8 px steps");
    assert!(r.app.dashboard_ui.rects.iter().any(|(n, _)| n == "Card inspector"));
    // the width slider at its right end: 12 columns; the height slider at its left end: 96 px
    let w = rect(&r, "Width (Grid Columns)");
    click_at(&mut r, egui::pos2(w.right() - 1.0, w.center().y));
    assert_eq!(cols::span_of(&page(&r).items[0]).cols, 12);
    let hs = rect(&r, "Height (Pixels)");
    click_at(&mut r, egui::pos2(hs.left() + 1.0, hs.center().y));
    assert_eq!(cols::span_of(&page(&r).items[0]).height, cols::MIN_HEIGHT);
    // one undo per gesture, through the one change path
    r.app.undo_across_panels();
    assert_eq!(cols::span_of(&page(&r).items[0]).height, 152, "undo takes the slider's height back");
}

#[test]
fn b1_immune_focus_and_a_new_page_work_by_clicks() {
    let mut r = rig("b1_cards", false);
    let id = page(&r).items[1].id.clone();
    click(&mut r, &format!("Title {id}"));
    click(&mut r, "Immune");
    assert!(page(&r).items[1].immune, "the inspector's box marks the card immune");
    hover(&mut r, &format!("Item {id}"));
    assert!(has(&r, &format!("Card immune {id}")), "the card's own button shows on hover");
    click(&mut r, &format!("Card immune {id}"));
    assert!(!page(&r).items[1].immune, "and its button takes it off again");
    // Focus: the card alone, large; Back returns
    hover(&mut r, &format!("Item {id}"));
    click(&mut r, &format!("Card focus {id}"));
    assert_eq!(r.app.dashboard_ui.v6.focus.as_deref(), Some(id.as_str()));
    r.step(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    r.draw(3);
    assert!(r.app.dashboard_ui.v6.focus.is_none(), "Esc leaves Focus");
    // + Page: a blank 12-column page, shown
    click(&mut r, "Add page");
    let d = r.app.project.dashboard.clone().expect("d");
    assert_eq!(d.pages.len(), 2);
    assert_eq!((d.pages[1].layout, d.pages[1].items.len(), r.app.dashboard_ui.page), (PageLayout::Columns, 0, 1));
}

#[test]
fn b1_the_page_shape_switch_and_a_bookmark() {
    let mut r = rig("b1_shape", false);
    assert_eq!(cols::Aspect::of(&page(&r)), Some(cols::Aspect::Standard), "a new page is 16:10");
    let a = rect(&r, "Aspect");
    click_at(&mut r, egui::pos2(a.right() - a.width() / 6.0, a.center().y));
    assert_eq!(cols::Aspect::of(&page(&r)), Some(cols::Aspect::Classic), "4:3");
    click_at(&mut r, egui::pos2(a.left() + a.width() / 6.0, a.center().y));
    assert_eq!(cols::Aspect::of(&page(&r)), Some(cols::Aspect::Wide), "16:9");
    // + Bookmark: a name, Save; the Bookmarks select lists it
    click(&mut r, "Bookmark");
    click(&mut r, "Bookmark name");
    assert_eq!(r.app.dashboard_ui.v6.bookmark.as_ref().map(|b| b.0.clone()).as_deref(), Some(super::v6::dashboard::words::new_bookmark(1).as_str()), "the prototype's default name");
    r.step(vec![egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }]);
    r.step(vec![egui::Event::Text("Month end".into())]);
    r.draw(2);
    click(&mut r, "Save");
    assert_eq!(page(&r).views.iter().map(|v| v.name.clone()).collect::<Vec<_>>(), vec!["Month end".to_string()]);
    click(&mut r, "Bookmarks");
    assert!(r.app.dashboard_ui.rects.iter().any(|(n, _)| n.ends_with("Month end")), "the select lists the bookmark");
}

#[test]
fn b1_viewer_mode_shows_the_page_and_changes_nothing() {
    let mut r = rig("b1_viewer", false);
    r.app.shell6.mode = AppMode::Viewer;
    r.draw(3);
    let id = page(&r).items[0].id.clone();
    assert!(!has(&r, "Card inspector") && !has(&r, "Layout") && !has(&r, "Templates") && !has(&r, &format!("Resize {id}")), "no editing controls");
    assert!(has(&r, "Present") && has(&r, "Export") && has(&r, "Bookmarks"), "viewing controls stay");
    let before = r.app.project.dashboard.clone();
    let h = rect(&r, &format!("Item {id}")).center();
    drag(&mut r, h, h + egui::vec2(300.0, 0.0)); // pointer travel, not a size
    assert_eq!(r.app.project.dashboard, before, "a drag changes nothing");
}

#[test]
fn b1_write_the_pictures() {
    if std::env::var("B1_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("B1_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-b1-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        let mut r = rig("b1_shot", dark);
        // the prototype's page: four KPI cards, a bar chart, a narrative card
        r.app.active_tab = 0;
        r.app.activate_panel6(Panel6::Data);
        r.app.set_side_tab_visible(crate::ui::steps::RightTab::Chart, true);
        r.draw(6);
        r.app.chart_open_as_chart_tab();
        crate::ui::tests::settle(&mut r.app);
        r.app.activate_panel6(Panel6::DashboardStudio);
        r.app.ws.view = micro_parquet::workspace::View::Dashboard;
        r.draw(3);
        let chart = r.app.tabs.iter().find(|t| r.app.chart_tabs.contains_key(&t.id)).map(|t| t.id).expect("a chart tab");
        let key = r.app.model_ensure_key(chart);
        let mut d = r.app.project.dashboard.clone().expect("d");
        let n = d.pages[0].items.len();
        if let Some(DashItemKind::Kpi(k)) = d.pages[0].items.first().map(|i| i.kind.clone()) {
            d.pages[0].items.push(DashItem { id: "k4".into(), kind: DashItemKind::Kpi(k), title_override: Some("Deposits (closing)".into()), ..Default::default() });
        }
        d.pages[0].items.push(DashItem { id: "c1".into(), kind: DashItemKind::Chart(key), span: Some(CardSpan { cols: 7, height: 250 }), ..Default::default() });
        d.pages[0].items.push(DashItem { id: "t1".into(), kind: DashItemKind::Text(TextSpec { text: "Deposits grew this month; the weighted rate held steady. Every number on this page is worked out over all rows of the table.".into(), size: TextSize::Small, ..Default::default() }), title_override: Some("Commentary".into()), span: Some(CardSpan { cols: 5, height: 250 }), ..Default::default() });
        assert_eq!(d.pages[0].items.len(), n + 3);
        r.app.project.dashboard = Some(d);
        r.app.dashboard_ui.selected = Some("c1".into());
        r.app.dashboard_ui.last_tick_fp = None;
        for _ in 0..200 {
            r.draw(1);
            std::thread::sleep(std::time::Duration::from_millis(10));
            if r.app.dashboard_ui.items.values().all(|v| v.pending.is_none()) && r.app.dashboard_ui.items.get("c1").is_some_and(|v| v.data.is_some()) {
                break;
            }
        }
        r.draw(4);
        let shoot = |r: &mut Rig, name: &str| {
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("b1_{}_{name}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        };
        shoot(&mut r, "Dashboard");
        // Auto-Explore's preview over the page
        r.app.explore_tab(0);
        for _ in 0..600 {
            // chart tabs recompute on a timer: move the clock on
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.5);
            r.draw(1);
            std::thread::sleep(std::time::Duration::from_millis(10));
            let ready = r.app.dashboard_ui.v6.explore.as_ref().is_some_and(|pv| pv.pages.iter().flat_map(|p| p.items.iter()).filter(|i| !matches!(i.kind, DashItemKind::Text(_))).all(|i| r.app.dashboard_ui.items.get(&i.id).is_some_and(|v| v.data.is_some() || v.error.is_some())));
            if ready {
                break;
            }
        }
        r.draw(4);
        shoot(&mut r, "Auto-Explore");
    }
}
