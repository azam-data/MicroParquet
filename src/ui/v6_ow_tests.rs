//! The old windows brought to the v6 look (docs/v6-old-windows-decisions.md): where a window opens, where its buttons stand, and
//! the rebuilt windows (Excel sheet, Import Warnings, Paste, Stack, Batch, Reconcile), read from what is drawn.

use super::v6_walk_tests::Walk;
use crate::ui::layout_tests::Painted;
use crate::ui::prelude::*;

/// Two tables open in a saved project, on the Data page.
fn two_tables(name: &str) -> Walk {
    let mut w = Walk::new(name, false, std::env::temp_dir());
    w.run("project $T/Book.mpproj\npick $D/branch_master.csv\ntap CSV / Parquet\ntap Lock schema & open\npage Home\npick $D/alco_deposits.csv\ntap CSV / Parquet\ntap Lock schema & open\n").expect("two tables open");
    w
}

fn text_rect(p: &Painted, text: &str, inside: egui::Rect) -> egui::Rect {
    let found = p.boxes.iter().rev().find(|(t, r)| t.contains(text) && inside.contains_rect(*r)).map(|(_, r)| *r);
    found.unwrap_or_else(|| panic!("'{text}' is not in the window {inside:?}: {:?}", p.boxes.iter().filter(|(_, r)| inside.intersects(*r)).collect::<Vec<_>>()))
}

/// The window stands in the middle, `main` is its last button, at the right end, and `other` is to the left of it.
fn check_frame(w: &mut Walk, title: &str, main: &str, other: Option<&str>) -> (theme::DialogReport, Painted) {
    let p = w.r.draw(8);
    let d = theme::dialog_report(&w.r.ctx, title).unwrap_or_else(|| panic!("the window '{title}' was not drawn"));
    assert!((d.window.center() - d.bounds.center()).length() < 3.0, "'{title}' opens in the centre: {:?} in {:?}", d.window, d.bounds);
    let foot = d.footer.expand(1.0);
    let m = text_rect(&p, main, foot);
    assert!(d.window.right() - m.right() < 2.0 * theme::SPACE_M + 1.0, "'{title}': {main} ends at the right: {m:?} in {:?}", d.window);
    if let Some(o) = other {
        assert!(text_rect(&p, o, foot).right() < m.left(), "'{title}': {o} is to the left of {main}");
    }
    (d, p)
}

#[test]
fn ow_the_windows_open_in_the_centre_with_the_main_button_last_at_the_right() {
    let mut w = two_tables("ow_frame");
    for (tool, title, main) in [
        (ActiveToolModal::SortRows, format!("{}  Sort rows", theme::ph::SORT_ASCENDING), "Apply sort"),
        (ActiveToolModal::StackFiles, "Stack / merge several files".to_string(), "Stack"),
    ] {
        w.r.app.active_tool = tool;
        check_frame(&mut w, &title, main, Some("Cancel"));
        w.r.app.active_tool = ActiveToolModal::None;
        w.r.draw(2);
    }
}

#[test]
fn ow_the_import_windows_share_the_small_frame_and_esc_closes_them() {
    let mut w = two_tables("ow_import");
    let small = |d: &theme::DialogReport| assert!((d.window.width() - theme::SMALL_DIALOG_W).abs() < 3.0, "{:?}", d.window);
    w.r.app.import_warnings_modal = Some(crate::app::ImportWarningsModal {
        source_label: "Deposits.xlsx".into(),
        warnings: vec![micro_parquet::connectors::ImportWarning::NumbersStoredAsText { column: "Balance".into(), count: 12 }],
    });
    let (d, p) = check_frame(&mut w, "Import Warnings", "OK", None);
    small(&d);
    text_rect(&p, "12 number(s) stored as text", d.window);
    w.act("key", "Escape").expect("Esc");
    assert!(w.r.app.import_warnings_modal.is_none(), "Esc closes the warnings");

    w.r.app.pending_xlsx_sheet_pick = Some(crate::app::PendingXlsxSheetPick {
        path: "Deposits.xlsx".into(),
        sheets: ["Deposits", "Notes"].map(|n| micro_parquet::connectors::XlsxSheetInfo { name: n.into(), target_xml: String::new() }).to_vec(),
    });
    let (d, p) = check_frame(&mut w, "Select Excel Worksheet", "Cancel", None);
    small(&d);
    text_rect(&p, "Notes", d.window);
    w.act("key", "Escape").expect("Esc");
    assert!(w.r.app.pending_xlsx_sheet_pick.is_none(), "Esc closes the sheet list");

    w.r.app.clipboard_paste_modal.open = true;
    let (d, _) = check_frame(&mut w, "Paste Table from Clipboard", "Import Table", Some("Cancel"));
    small(&d);
    w.act("key", "Escape").expect("Esc");
    assert!(!w.r.app.clipboard_paste_modal.open, "Esc closes the paste window");
}

#[test]
fn ow_stack_says_whether_the_files_have_the_same_columns_and_leaves_out_an_unticked_file() {
    let mut w = two_tables("ow_stack");
    let root = w.r.app.paths.root_dir.clone();
    for (name, text) in [("a.csv", "K,V\nx,1\n"), ("b.csv", "K,V\ny,2\n"), ("c.csv", "K,Other\nz,3\n")] {
        std::fs::write(root.join(name), text).expect("file");
        w.r.app.stack.files_list.push(root.join(name));
    }
    w.r.app.active_tool = ActiveToolModal::StackFiles;
    let (d, p) = check_frame(&mut w, "Stack / merge several files", "Stack", Some("Cancel"));
    assert!(p.boxes.iter().any(|(t, _)| t.contains("a.csv has no Other")), "the first file that lacks a column is named");
    // a click on its line leaves it out: the rest have the same columns
    let row = text_rect(&p, "c.csv", d.body);
    w.act("tap", &format!("@{},{}", row.center().x, row.center().y)).expect("untick");
    let p = w.r.draw(4);
    text_rect(&p, "Same 2 columns in all files", d.window.expand(40.0));
    let tabs = w.r.app.tabs.len();
    let main = text_rect(&p, "Stack", theme::dialog_report(&w.r.ctx, "Stack / merge several files").expect("open").footer.expand(1.0));
    w.act("tap", &format!("@{},{}", main.center().x, main.center().y)).expect("stack");
    crate::ui::tests::settle(&mut w.r.app);
    assert_eq!(w.r.app.tabs.len(), tabs + 1, "{}", w.r.app.status_message);
    assert_eq!(w.r.app.tabs.last().map(|t| t.total_rows), Some(2), "only the two ticked files are stacked");
}

#[cfg(feature = "banking")]
#[test]
fn ow_no_box_of_reconcile_runs_past_the_window() {
    let mut w = two_tables("ow_reconcile");
    w.r.app.active_tool = ActiveToolModal::ReconcilePeriods;
    let title = "\u{E750} Two-Period Variance & Loan CL Migration Reconciler";
    let (d, _) = check_frame(&mut w, title, "Reconcile Periods into New Tab", Some("Cancel"));
    let boxes = w.r.app.recon.boxes.clone();
    assert_eq!(boxes.len(), 6);
    for b in &boxes {
        assert!(d.body.expand(0.5).contains_rect(*b), "the box {b:?} is whole inside {:?}", d.body);
        assert!((b.width() - boxes[0].width()).abs() < 1.5, "the boxes are equally wide: {boxes:?}");
    }
}

#[test]
fn ow_the_pivot_table_starts_a_little_inside_its_card() {
    let mut w = Walk::new("ow_pivot", false, std::env::temp_dir());
    w.run("project $T/Book.mpproj\npick $D/alco_deposits.csv\ntap CSV / Parquet\ntap Lock schema & open\npage Pivots\ntap + New Pivot\ntap Search fields\u{2026}\ntype Segment\ndrag Segment => Drop field or click R\u{2026}\ntap @1768,118\nkey A+ctrl\ntype a\ndrag Balance => Drop field or click V\u{2026}\nwait 300\n").expect("a pivot");
    let p = w.r.draw(4);
    let canvas = egui::Rect::from_min_max(egui::pos2(48.0, 80.0), egui::pos2(700.0, 900.0));
    let name = text_rect(&p, "Pivot 1", canvas);
    let head = text_rect(&p, "Segment", canvas);
    // the table's edge is under the pivot's name; its first heading is inset from that edge by the cell's own padding
    assert!(head.left() - name.left() > theme::PIV_CARD_HEAD_PAD.x * 0.5, "the table is not against the card's edge: name {name:?}, first heading {head:?}");
}
