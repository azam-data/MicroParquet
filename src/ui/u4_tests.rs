//! U4: a freeform Report studio. A block is dragged by its grip onto another block's left or right edge to sit beside it
//! (or its top or bottom half for a line of its own), and made wider or narrower by dragging its right edge; the line keeps
//! its width (the divider between two blocks moves). Each change is one undo step, the PDF prints the blocks side by side,
//! and a report saved before loads with every block full width. `U4_WRITE_SHOTS=1` writes the pictures (light and dark) to
//! `docs/design/shots/u4/<edition>/`.

use crate::ui::r12_tests::{engine_ready, rig};
use crate::ui::render_tests_p4::Rig;
use crate::ui::render_tests_p8::pump_until;
use micro_parquet::report_studio::{paginate_report, DesignBlockKind, PlacedElement, ReportBlock, ReportDesign};
use micro_parquet::shell6::{AppMode, Panel6};

/// A heading, a chart and a text, each on a line of its own.
fn stacked(data: &str, chart: &str) -> ReportDesign {
    let mut d = ReportDesign { title: "Monthly deposit brief".into(), data_tab: data.into(), ..Default::default() };
    d.add(DesignBlockKind::Heading { text: "Summary".into() }, None);
    d.add(DesignBlockKind::Chart { tab: chart.into() }, None);
    d.add(DesignBlockKind::Text { template: "Deposits stand at {{Total balance}} at a weighted rate of {{Avg rate}}% over {{row_count}} accounts.".into() }, None);
    d
}

fn drag(rig: &mut Rig, from: egui::Pos2, to: egui::Pos2) {
    rig.step(vec![egui::Event::PointerMoved(from)]);
    rig.step(vec![egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }]);
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        rig.step(vec![egui::Event::PointerMoved(from + (to - from) * t)]);
    }
    rig.step(vec![egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
    rig.draw(2);
}

fn rect_of(rig: &Rig, id: &str) -> egui::Rect {
    rig.app.shell6.report_block_rects.iter().find(|(b, _)| b == id).map(|(_, r)| *r).unwrap_or_else(|| panic!("block {id} is drawn"))
}

/// Where a block's grip is: the first thing on its toolbar.
fn grip(r: egui::Rect) -> egui::Pos2 {
    use crate::ui::theme;
    r.left_top() + egui::vec2(theme::REP_GRIP_X + theme::REP_GRIP_W * 0.5, theme::REP_GRIP_Y + theme::REP_GRIP_TEXT * 0.5)
}

fn lines(d: &ReportDesign) -> Vec<Vec<String>> {
    d.rows().iter().map(|r| r.iter().map(|&i| d.blocks[i].id.clone()).collect()).collect()
}

#[test]
fn u4_dragging_a_block_beside_another_and_its_edge_lays_them_side_by_side_one_undo_step_each() {
    let (mut rig, data, chart, _pivot) = rig("u4_drag");
    rig.app.shell6.report = stacked(&data, &chart);
    rig.app.activate_panel6(Panel6::ReportStudio);
    pump_until(&mut rig, "the report's numbers are worked out", &engine_ready);
    rig.draw(2);
    let stacked_design = rig.app.shell6.report.clone();
    assert_eq!(lines(&stacked_design), vec![vec!["b1"], vec!["b2"], vec!["b3"]]);

    // the text's grip dropped on the chart's right edge: they share the line, half and half
    let (c, t) = (rect_of(&rig, "b2"), rect_of(&rig, "b3"));
    drag(&mut rig, grip(t), egui::pos2(c.right() - c.width() * 0.1, c.center().y));
    let d = rig.app.shell6.report.clone();
    assert_eq!(lines(&d), vec![vec!["b1"], vec!["b2", "b3"]], "dropped beside the chart");
    assert_eq!(d.blocks.iter().map(|b| b.width_pct()).collect::<Vec<_>>(), vec![100, 50, 50]);
    let (c, t) = (rect_of(&rig, "b2"), rect_of(&rig, "b3"));
    assert!(t.left() > c.right() && (t.top() - c.top()).abs() < 1.0, "drawn side by side: chart {c:?}, text {t:?}");
    let beside = d.clone();

    // the chart's right edge dragged to two thirds of the line: the chart wider, the text narrower, the line still full
    let line_left = c.left();
    let line_w = t.right() - c.left();
    drag(&mut rig, egui::pos2(c.right(), c.center().y), egui::pos2(line_left + line_w * 0.65, c.center().y));
    let d = rig.app.shell6.report.clone();
    let (cw, tw) = (d.blocks[1].width_pct(), d.blocks[2].width_pct());
    assert!((60..=70).contains(&cw), "the chart is about two thirds wide: {cw}%");
    assert_eq!(cw + tw, 100, "the divider moved; the line keeps its width");
    let (c2, t2) = (rect_of(&rig, "b2"), rect_of(&rig, "b3"));
    assert!(c2.width() > c.width() && t2.width() < t.width() && t2.left() > c2.right());
    assert!((t2.right() - t.right()).abs() < 1.0, "the line ends where it did");

    // one undo step each: the resize, then the move
    rig.app.undo_across_panels();
    assert_eq!(rig.app.shell6.report, beside, "the resize is undone");
    rig.app.undo_across_panels();
    assert_eq!(rig.app.shell6.report, stacked_design, "the move is undone");
    rig.app.redo_across_panels();
    rig.app.redo_across_panels();
    assert_eq!(rig.app.shell6.report, d);
    rig.draw(2);

    // the PDF prints them side by side, from the engine's numbers, on one page
    let (doc, live, _) = rig.app.report_document().expect("the report's document");
    assert!(matches!(&doc.blocks[1], ReportBlock::Row { cells } if cells.len() == 2 && cells[0].width_pct == cw && matches!(cells[0].block, ReportBlock::Chart { .. })));
    let p = paginate_report(&doc, &live).expect("paginated");
    assert_eq!(p.pages.len(), 1);
    let row = p.pages[0].elements.iter().find_map(|e| match e {
        PlacedElement::Row { cells, .. } => Some(cells.clone()),
        _ => None,
    });
    let cells = row.expect("a row on the page");
    assert!(matches!(cells[0].elements[0], PlacedElement::Chart { .. }) && matches!(&cells[1].elements[0], PlacedElement::Paragraph { text, .. } if !text.contains("[missing")));
    assert!(cells[1].left_mm > cells[0].width_mm);
    let out = std::env::temp_dir().join(format!("u4_side_by_side_{}.pdf", std::process::id()));
    let stats = micro_parquet::report_studio::export_report_pdf(&doc, &live, &out).expect("exported");
    assert_eq!((stats.page_count, stats.charts), (1, 1));
    let _ = std::fs::remove_file(&out);

    // the project saves the layout and it comes back the same
    let saved = serde_json::to_string(&rig.app.shell6.report).expect("saved");
    assert_eq!(serde_json::from_str::<ReportDesign>(&saved).expect("loaded"), d);

    // dropped on the top half of the heading: a line of its own above it
    let (h, t) = (rect_of(&rig, "b1"), rect_of(&rig, "b3"));
    drag(&mut rig, grip(t), egui::pos2(h.center().x, h.top() + 3.0));
    assert_eq!(lines(&rig.app.shell6.report), vec![vec!["b3"], vec!["b1"], vec!["b2"]]);
    assert_eq!(rig.app.shell6.report.blocks[0].width_pct(), tw, "it keeps its width");
}

#[test]
fn u4_viewer_mode_draws_the_lines_but_refuses_a_drag() {
    let (mut rig, data, chart, _pivot) = rig("u4_viewer");
    let mut d = stacked(&data, &chart);
    assert!(d.set_beside("b3", true));
    rig.app.shell6.report = d.clone();
    rig.app.activate_panel6(Panel6::ReportStudio);
    pump_until(&mut rig, "the report's numbers are worked out", &engine_ready);
    rig.app.set_shell_mode(AppMode::Viewer);
    rig.draw(2);
    let (c, t) = (rect_of(&rig, "b2"), rect_of(&rig, "b3"));
    assert!(t.left() > c.right(), "side by side in Viewer mode too");
    drag(&mut rig, egui::pos2(t.left() + 6.0, t.top() + 6.0), egui::pos2(c.left() + 4.0, c.center().y));
    drag(&mut rig, egui::pos2(c.right(), c.center().y), egui::pos2(c.left() + c.width() * 0.5, c.center().y));
    assert_eq!(rig.app.shell6.report, d, "nothing moved");
}

#[test]
fn u4_write_shots() {
    if std::env::var("U4_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("U4_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/design/shots/u4").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("shots dir");
    for dark in [false, true] {
        let (mut rig, data, chart, pivot) = rig(&format!("u4_shot_{dark}"));
        rig.app.dark_mode = dark;
        crate::ui::theme::apply_ui_theme(&rig.ctx, dark, 1.0);
        let mut d = stacked(&data, &chart);
        assert!(d.set_beside("b3", true));
        d.set_width("b2", 60.0);
        let k = d.add(DesignBlockKind::KpiStrip { measures: vec!["Total balance".into(), "Avg rate".into()] }, None);
        let tb = d.add(DesignBlockKind::Table { tab: pivot.clone() }, None);
        assert!(d.place(&k, &tb, micro_parquet::report_studio::DropSide::Left));
        d.set_width(&k, 40.0);
        rig.app.shell6.report = d;
        rig.app.shell6.report_selected = Some("b2".into());
        rig.app.activate_panel6(Panel6::ReportStudio);
        pump_until(&mut rig, "the report's numbers are worked out", &engine_ready);
        rig.draw(3);
        let out = rig.ctx.run_ui(rig.input.clone(), |c| rig.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("u4_{}_{dark}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&rig.ctx, out, &json, dark);
        let png = out_dir.join(format!("report-freeform{}.png", if dark { "-dark" } else { "" }));
        let r = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }
}

#[test]
fn u5_dragging_a_blocks_bottom_edge_sets_its_height_one_undo_step_and_the_pdf_prints_it() {
    let (mut rig, data, chart, _pivot) = rig("u5_height");
    rig.app.shell6.report = stacked(&data, &chart);
    rig.app.activate_panel6(Panel6::ReportStudio);
    pump_until(&mut rig, "the report's numbers are worked out", &engine_ready);
    rig.draw(2);
    let before = rig.app.shell6.report.clone();
    assert_eq!(before.blocks[1].height_mm, 0, "Auto to begin with");

    // dragged up to nothing: no shorter than 20 mm, and shorter on the page
    let c = rect_of(&rig, "b2");
    drag(&mut rig, egui::pos2(c.center().x, c.bottom()), egui::pos2(c.center().x, c.top() - 40.0));
    let short = rig.app.shell6.report.clone();
    assert_eq!(short.blocks[1].height_mm, micro_parquet::report_studio::MIN_BLOCK_MM);
    let c_short = rect_of(&rig, "b2");
    assert!(c_short.height() < c.height() - 40.0, "shorter on the page: {} then {}", c.height(), c_short.height());
    assert_eq!(short.blocks[2].height_mm, 0, "the other blocks keep Auto");

    // the bottom edge dragged down: taller on the page, a height in mm in steps of 5
    drag(&mut rig, egui::pos2(c_short.center().x, c_short.bottom()), egui::pos2(c_short.center().x, c_short.bottom() + 80.0));
    let d = rig.app.shell6.report.clone();
    let h = d.blocks[1].height_mm;
    assert!(h > 20 && h % 5 == 0, "a height in steps of 5 mm: {h}");
    let c2 = rect_of(&rig, "b2");
    assert!(c2.height() > c_short.height() + 40.0, "taller on the page: {} then {}", c_short.height(), c2.height());

    // one undo step each
    rig.app.undo_across_panels();
    assert_eq!(rig.app.shell6.report, short, "the second drag is undone");
    rig.app.undo_across_panels();
    assert_eq!(rig.app.shell6.report, before, "the first drag is undone");
    rig.app.redo_across_panels();
    rig.app.redo_across_panels();
    assert_eq!(rig.app.shell6.report, d);
    rig.draw(2);

    // the PDF gives the chart that room: its height less the 4 mm under it, on its own line
    let (doc, live, _) = rig.app.report_document().expect("the report's document");
    assert!(matches!(&doc.blocks[1], ReportBlock::Row { cells } if cells.len() == 1 && cells[0].height_mm == h as f32));
    let p = paginate_report(&doc, &live).expect("paginated");
    let drawn = p.pages.iter().flat_map(|pg| &pg.elements).find_map(|e| match e {
        PlacedElement::Row { cells, height_mm } => cells.iter().flat_map(|c| &c.elements).find_map(|e| if let PlacedElement::Chart { height_mm: ch, .. } = e { Some((*ch, *height_mm)) } else { None }),
        _ => None,
    });
    let (ch, row) = drawn.expect("the chart is placed in a row");
    assert!((ch + 4.0 - h as f32).abs() < 0.01 && (row - h as f32).abs() < 0.01, "chart {ch} mm, line {row} mm for {h} mm");
    let out = std::env::temp_dir().join(format!("u5_height_{}.pdf", std::process::id()));
    micro_parquet::report_studio::export_report_pdf(&doc, &live, &out).expect("exported");
    let _ = std::fs::remove_file(&out);

    // saved and loaded: the same
    let saved = serde_json::to_string(&rig.app.shell6.report).expect("saved");
    assert_eq!(serde_json::from_str::<ReportDesign>(&saved).expect("loaded"), d);

    // Viewer mode refuses the drag
    rig.app.set_shell_mode(AppMode::Viewer);
    rig.draw(2);
    let c4 = rect_of(&rig, "b2");
    drag(&mut rig, egui::pos2(c4.center().x, c4.bottom()), egui::pos2(c4.center().x, c4.bottom() + 60.0));
    assert_eq!(rig.app.shell6.report, d, "nothing changed in Viewer mode");
}

#[test]
fn u5_same_height_pads_the_shorter_block_of_a_line_to_the_taller_one() {
    let (mut rig, data, chart, _pivot) = rig("u5_same");
    let mut d = stacked(&data, &chart);
    assert!(d.set_beside("b3", true));
    rig.app.shell6.report = d.clone();
    rig.app.activate_panel6(Panel6::ReportStudio);
    pump_until(&mut rig, "the report's numbers are worked out", &engine_ready);
    rig.draw(3);
    let (c, t) = (rect_of(&rig, "b2"), rect_of(&rig, "b3"));
    assert!(c.height() > t.height() + 20.0, "the text is shorter than the chart: {} and {}", t.height(), c.height());
    assert!(d.set_same_height("b3", true));
    rig.app.shell6.report = d;
    rig.draw(4);
    let (c, t) = (rect_of(&rig, "b2"), rect_of(&rig, "b3"));
    assert!((c.height() - t.height()).abs() < 2.0, "the text block is as tall as the chart: {} and {}", t.height(), c.height());
}

#[test]
fn u5_write_shots() {
    if std::env::var("U5_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("U5_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/design/shots/u5").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("shots dir");
    for dark in [false, true] {
        let (mut rig, data, chart, _pivot) = rig(&format!("u5_shot_{dark}"));
        rig.app.dark_mode = dark;
        crate::ui::theme::apply_ui_theme(&rig.ctx, dark, 1.0);
        let mut d = stacked(&data, &chart);
        assert!(d.set_beside("b3", true));
        d.set_height("b2", Some(100.0));
        d.set_same_height("b3", true);
        rig.app.shell6.report = d;
        rig.app.shell6.report_selected = Some("b3".into());
        rig.app.activate_panel6(Panel6::ReportStudio);
        pump_until(&mut rig, "the report's numbers are worked out", &engine_ready);
        rig.draw(4);
        let out = rig.ctx.run_ui(rig.input.clone(), |c| rig.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("u5_{}_{dark}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&rig.ctx, out, &json, dark);
        let png = out_dir.join(format!("report-height{}.png", if dark { "-dark" } else { "" }));
        let r = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }
}
