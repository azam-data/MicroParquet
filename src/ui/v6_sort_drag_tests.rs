//! Dragging the values of a custom sort list (Settings ▸ Sort lists): any number of places, past the visible rows, Esc.
//! `SORT_DRAG_WRITE_SHOTS=1` writes pictures of a drag to `target/v6-sort-drag-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests_p4::Rig;
use crate::ui::render_tests_p6::settings_place;

/// 27 terms, as in the owner's Term Period column.
fn terms() -> Vec<String> {
    (1..=27).map(|i| format!("Term {i:02}")).collect()
}

/// The list open in Settings, its values scrolled into the window.
fn rig(name: &str, dark: bool) -> Rig {
    let mut r = crate::ui::v6_rs_tests::rig(name, dark);
    r.app.open_sort_lists();
    r.app.sort_lists.new_list();
    r.app.sort_lists.editor.name = "Terms".into();
    r.app.sort_lists.editor.values = terms();
    settings_place(&mut r, "the values", &|r| Some(r.app.sort_lists.rects.values_view).filter(|v| v.is_positive()));
    r.draw(3);
    r
}

fn values(r: &Rig) -> Vec<String> {
    r.app.sort_lists.editor.values.clone()
}

fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }
}

fn frame(r: &mut Rig, events: Vec<egui::Event>) {
    let now = r.input.time.unwrap_or(0.0).max(r.ctx.input(|i| i.time));
    r.input.time = Some(now + 0.05);
    r.step(events);
}

/// Presses the grip of value `i` and moves far enough for it to be a drag.
fn pick_up(r: &mut Rig, i: usize) -> egui::Pos2 {
    let at = r.app.sort_lists.rects.grips[i].center();
    frame(r, vec![egui::Event::PointerMoved(at)]);
    frame(r, vec![button(at, true)]);
    for d in [6.0, 12.0] {
        frame(r, vec![egui::Event::PointerMoved(at + egui::vec2(0.0, d))]);
    }
    at
}

fn hold(r: &mut Rig, at: egui::Pos2, frames: usize) {
    for _ in 0..frames {
        frame(r, vec![egui::Event::PointerMoved(at)]);
    }
}

fn moved(from: usize, to: usize) -> Vec<String> {
    let mut v = terms();
    let x = v.remove(from);
    v.insert(to, x);
    v
}

#[test]
fn sort_drag_moves_a_value_several_places_down_and_up_in_one_go() {
    let mut r = rig("sort_drag_near", false);
    pick_up(&mut r, 0);
    // the upper half of row 5: between rows 4 and 5
    let row = r.app.sort_lists.rects.value_rows[4];
    let at = egui::pos2(row.left() + 5.0, row.top() + 3.0);
    hold(&mut r, at, 2);
    assert_eq!(values(&r), terms(), "nothing moves before the button is let go");
    frame(&mut r, vec![button(at, false)]);
    assert_eq!(values(&r), moved(0, 3));
    // and back up to the top
    r.draw(2);
    pick_up(&mut r, 3);
    let row = r.app.sort_lists.rects.value_rows[0];
    let at = egui::pos2(row.left() + 5.0, row.top() + 3.0);
    hold(&mut r, at, 2);
    frame(&mut r, vec![button(at, false)]);
    assert_eq!(values(&r), terms());
}

#[test]
fn sort_drag_scrolls_at_the_edges_to_the_rows_out_of_sight() {
    let mut r = rig("sort_drag_far", false);
    let view = r.app.sort_lists.rects.values_view;
    let last = r.app.sort_lists.rects.value_rows[26];
    assert!(last.top() > view.bottom(), "the last term is out of sight: {last:?} in {view:?}");
    let at = pick_up(&mut r, 0);
    let low = egui::pos2(at.x, view.bottom() - 4.0);
    hold(&mut r, low, 80);
    let last = r.app.sort_lists.rects.value_rows[26];
    assert!(last.bottom() <= view.bottom() + 1.0, "scrolled to the end: {last:?} in {view:?}");
    // below the list still means its end
    let below = egui::pos2(at.x, view.bottom() + 30.0);
    hold(&mut r, below, 2);
    frame(&mut r, vec![button(below, false)]);
    assert_eq!(values(&r), moved(0, 26), "first to last");
    // and from the last place to the first
    r.draw(2);
    let at = pick_up(&mut r, 26);
    let high = egui::pos2(at.x, view.top() + 2.0);
    hold(&mut r, high, 80);
    frame(&mut r, vec![button(high, false)]);
    assert_eq!(values(&r), terms(), "last to first");
}

#[test]
fn sort_drag_esc_cancels_the_drag_and_keeps_settings_open() {
    let mut r = rig("sort_drag_esc", false);
    pick_up(&mut r, 0);
    let row = r.app.sort_lists.rects.value_rows[4];
    hold(&mut r, row.center(), 2);
    frame(&mut r, vec![egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    hold(&mut r, row.center() + egui::vec2(0.0, 3.0), 2);
    frame(&mut r, vec![button(row.center(), false)]);
    assert_eq!(values(&r), terms());
    assert!(r.app.ws.settings_open, "Esc ends the drag only");
}

#[test]
fn sort_drag_a_value_put_back_in_its_place_changes_nothing() {
    let mut s = crate::ui::sort_lists::SortListsState::default();
    s.editor.values = terms();
    for gap in [3, 4] {
        s.move_value(3, gap);
        assert_eq!(s.editor.values, terms());
    }
    // a place that is not there (the list became shorter) is left alone
    s.move_value(40, 0);
    s.move_value(0, 40);
    assert_eq!(s.editor.values, terms());
}

#[test]
fn sort_drag_write_shots() {
    if std::env::var("SORT_DRAG_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("SORT_DRAG_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-sort-drag-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("folder");
    for dark in [false, true] {
        let mut r = rig("sort_drag_shot", dark);
        pick_up(&mut r, 1);
        let row = r.app.sort_lists.rects.value_rows[5];
        let at = egui::pos2(r.app.sort_lists.rects.grips[1].center().x, row.top() + 3.0);
        hold(&mut r, at, 12);
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("sort_drag_{}_{dark}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(if dark { "drag-dark.png" } else { "drag.png" });
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}
