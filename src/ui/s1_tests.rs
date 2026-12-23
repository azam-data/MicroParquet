//! S1: "Mark a table" shows a page that fills the free room of the dialog, and the page can be opened in its own
//! window, where marking works too.

use std::path::PathBuf;

use crate::ui::pdf_maker::PdfMode;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::{click_text, Rig};
use crate::ui::theme;
use micro_parquet::pdf_table_maker::MarkedArea;

const WEEKLY: &str = "tests/fixtures/pdf/22 november 2026.pdf";

fn to_mark(name: &str, w: f32, h: f32) -> Rig {
    let mut app = crate::ui::tests::test_app(name);
    app.use_shell6_rail = true;
    let (ctx, input) = screen(1.25, w, h);
    let mut rig = Rig { app, ctx, input, what: name.to_string() };
    rig.draw(2);
    rig.app.pdf_wizard.load_now(PathBuf::from(WEEKLY), vec![PathBuf::from("assets/pdf_recipes/bangladesh_bank")]);
    let p = rig.draw(2);
    click_text(&mut rig, &p, PdfMode::ColumnGuides.label(), egui::Rect::EVERYTHING);
    assert!(rig.app.pdf_wizard.maker.is_some());
    rig.draw(3);
    rig
}

#[test]
fn s1_the_page_fills_the_free_room_of_the_dialog_and_grows_with_the_window() {
    // v6 D4: the page pane is the page's height (94 % of the window) under the 44 px header
    let small = to_mark("s1_fill_small", 1536.0, 864.0);
    let screen_h = small.ctx.content_rect().height();
    let h_small = small.app.pdf_wizard.maker.as_ref().unwrap().view_h;
    let want = screen_h * theme::PDF_PAGE_VH - theme::PDF_HEAD_H - 2.0;
    assert!((h_small - want).abs() < 1.5, "the page pane fills the page under its header at 1536 x 864 @125%: {h_small} vs {want}");
    assert!(h_small >= theme::PDF_MARK_VIEW_H, "the page is not smaller than the old fixed {} px at 1536 x 864: {h_small}", theme::PDF_MARK_VIEW_H);
    let big = to_mark("s1_fill_big", 2200.0, 1300.0);
    let h_big = big.app.pdf_wizard.maker.as_ref().unwrap().view_h;
    assert!(h_big > h_small + 300.0, "a bigger window gives a taller page: {h_big} vs {h_small}");
}

#[test]
fn s1_the_page_opens_in_its_own_window_and_marking_works_there() {
    let mut rig = to_mark("s1_popout", 1536.0, 864.0);
    rig.app.pdf_wizard.maker.as_mut().unwrap().page = 1;
    let p = rig.draw(2);
    // Pop out is offered; the click sets it (a backend without windows docks it back at once)
    click_text(&mut rig, &p, "Pop out", egui::Rect::EVERYTHING);
    // the window's content, drawn in a window of its own size
    rig.app.pdf_wizard.maker.as_mut().unwrap().popped = true;
    let size = theme::PDF_POPOUT_SIZE;
    let (ctx2, input2) = screen(1.25, size[0], size[1]);
    let scan = rig.app.pdf_wizard.scan.clone().unwrap();
    let tk = *theme::tokens(false);
    let mut last = None;
    for _ in 0..4 {
        let out = ctx2.run_ui(input2.clone(), |c| rig.app.pdf_wizard.maker.as_mut().unwrap().popout_ui(c, &scan, &tk));
        last = Some(crate::ui::layout_tests::collect_painted(&out.shapes));
    }
    let q = last.unwrap();
    let win = ctx2.content_rect();
    assert!(q.boxes.iter().any(|(t, _)| t == "26.42 (BPM6)"), "the page is drawn in its window");
    assert!(q.boxes.iter().all(|(_, b)| b.left() >= -1.0 && b.right() <= win.right() + 1.0), "nothing runs outside the window");
    let page_bottom = q.boxes.iter().filter(|(t, _)| t == "26.42 (BPM6)").map(|(_, b)| b.bottom()).fold(0.0, f32::max);
    assert!(page_bottom > 0.0);
    // marking from the window: the box gives the table, which shows under the page
    rig.app.pdf_wizard.maker.as_mut().unwrap().set_area(&scan, MarkedArea::from_corners(1, (30.0, 506.0), (685.0, 473.0)));
    let mut last = None;
    for _ in 0..4 {
        let out = ctx2.run_ui(input2.clone(), |c| rig.app.pdf_wizard.maker.as_mut().unwrap().popout_ui(c, &scan, &tk));
        last = Some(crate::ui::layout_tests::collect_painted(&out.shapes));
    }
    assert!(rig.app.pdf_wizard.maker.as_ref().unwrap().preview.as_ref().is_some_and(|p| p.is_ok()), "the marked table is read");
    assert!(last.unwrap().boxes.iter().any(|(t, _)| t.contains("Share Price") || t.contains("Index")), "the table shows under the page");
    // closing the window (or no window at all) docks the page back into the dialog
    rig.draw(3);
    assert!(!rig.app.pdf_wizard.maker.as_ref().unwrap().popped, "docked back");
}
