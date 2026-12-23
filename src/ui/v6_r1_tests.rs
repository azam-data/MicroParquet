//! v6 R1: the Report studio. Notes with bold and italic marks, the callout, 2-column and sign-off blocks, the Draft and
//! Confidential watermark, frozen values, the table unit (the same on the page and in the PDF), insert / duplicate / delete
//! as one undo step each, and Viewer mode refusing every edit. `R1_WRITE_SHOTS=1` writes the pictures (light and dark) to
//! `target/v6-r1-shots/<edition>/`.

use crate::ui::r12_tests::{engine_ready, rig};
use crate::ui::render_tests_p4::Rig;
use crate::ui::render_tests_p8::pump_until;
use crate::ui::v6::report::RepAct;
use micro_parquet::dashboard::ItemUnit;
use micro_parquet::report_marks;
use micro_parquet::report_studio::{paginate_report, DesignBlockKind, PlacedElement, ReportBlock, ReportDesign, Watermark};
use micro_parquet::shell6::{AppMode, Panel6};

/// The prototype's report: a heading, a note with marks, a callout, the KPI strip, two columns, the pivot table and a sign-off.
fn pack(data: &str, pivot: &str) -> ReportDesign {
    let mut d = ReportDesign { title: "Monthly Executive Pack".into(), data_tab: data.into(), ..Default::default() };
    d.add(DesignBlockKind::Heading { text: "Deposit position".into() }, None);
    d.add(DesignBlockKind::Text { template: "Deposits stand at **{{Total balance}}** at a weighted rate of _{{Avg rate}}%_ over {{row_count}} accounts.".into() }, None);
    d.add(DesignBlockKind::Callout { text: "**Key point:** the weighted rate is worked out over every row, not the rows on screen.".into() }, None);
    d.add(DesignBlockKind::KpiStrip { measures: vec!["Total balance".into(), "Avg rate".into()] }, None);
    d.add(DesignBlockKind::Columns { left: "**Drivers**\nTerm deposits grew.".into(), right: "**Risks**\nRates may rise.".into() }, None);
    d.add(DesignBlockKind::Table { tab: pivot.into() }, None);
    d.add(DesignBlockKind::SignOff { prepared_by: "Treasury desk".into(), approved_by: "Head of ALM".into(), date: "21 Dec 2026".into() }, None);
    d
}

fn open(name: &str) -> (Rig, String, String) {
    let (mut rig, data, _chart, pivot) = rig(name);
    rig.app.shell6.report = pack(&data, &pivot);
    rig.app.activate_panel6(Panel6::ReportStudio);
    pump_until(&mut rig, "the report's numbers are worked out", &engine_ready);
    rig.draw(2);
    (rig, data, pivot)
}

#[test]
fn r1_marks_read_bold_italic_and_links_and_leave_tokens_and_lone_marks_alone() {
    let runs = report_marks::parse("Up **12%** on _last month_, see [the note](notes.pdf) for {{snake_case}} and 2*3.");
    let bold: Vec<&str> = runs.iter().filter(|r| r.bold).map(|r| r.text.as_str()).collect();
    let italic: Vec<&str> = runs.iter().filter(|r| r.italic).map(|r| r.text.as_str()).collect();
    assert_eq!(bold, vec!["12%"]);
    assert_eq!(italic, vec!["last month"]);
    assert!(runs.iter().any(|r| r.text == "the note" && r.link.as_deref() == Some("notes.pdf")));
    assert_eq!(runs.iter().map(|r| r.text.as_str()).collect::<String>(), "Up 12% on last month, see the note for {{snake_case}} and 2*3.");
}

#[test]
fn r1_callout_columns_sign_off_and_watermark_print_from_the_engine() {
    let (mut rig, _data, _pivot) = open("r1_print");
    rig.app.report_act_for_test(RepAct::Watermark(Watermark::Draft));
    let (doc, live, _) = rig.app.report_document().expect("the report's document");
    assert_eq!(doc.watermark.as_deref(), Some("DRAFT"));
    assert!(doc.blocks.iter().any(|b| matches!(b, ReportBlock::Callout { accent: true, .. })));
    assert!(doc.blocks.iter().any(|b| matches!(b, ReportBlock::Row { cells } if cells.len() == 2 && cells.iter().all(|c| c.width_pct == 50))));
    assert!(doc.blocks.iter().any(|b| matches!(b, ReportBlock::SignOff { approved_by, .. } if approved_by == "Head of ALM")));
    let p = paginate_report(&doc, &live).expect("paginated");
    let all: Vec<&PlacedElement> = p.pages.iter().flat_map(|pg| pg.elements.iter()).collect();
    // the marks are kept for the drawing; the numbers are the engine's, with no token left over
    let para = all.iter().find_map(|e| match e {
        PlacedElement::Paragraph { text } if text.contains("Deposits stand") => Some(text.clone()),
        _ => None,
    });
    let para = para.expect("the note is placed");
    assert!(para.contains("**") && !para.contains("{{") && !para.contains("[missing"), "{para}");
    let total = live.get("Total balance").expect("the engine's total");
    assert!(para.contains(total.as_str()), "{para} has {total}");
    assert!(all.iter().any(|e| matches!(e, PlacedElement::Callout { accent: true, .. })));
    assert!(all.iter().any(|e| matches!(e, PlacedElement::SignOff { .. })));
    let out = std::env::temp_dir().join(format!("r1_pack_{}.pdf", std::process::id()));
    let stats = micro_parquet::report_studio::export_report_pdf(&doc, &live, &out).expect("exported");
    assert!(stats.page_count >= 1);
    let bytes = std::fs::read(&out).expect("the pdf");
    let _ = std::fs::remove_file(&out);
    assert!(bytes.starts_with(b"%PDF"));
}

#[test]
fn r1_frozen_values_stay_after_the_data_changes_and_save_with_the_project() {
    let (mut rig, _data, _pivot) = open("r1_freeze");
    rig.app.report_act_for_test(RepAct::Freeze(true));
    let frozen = rig.app.shell6.report.frozen.clone().expect("values frozen");
    let total = frozen.values.get("Total balance").cloned().expect("the total is frozen");
    assert!(rig.app.shell6.report.header_right(None).contains("Frozen"), "the header says so");
    // a live value that moves does not move the report
    let mut live = std::collections::HashMap::new();
    live.insert("Total balance".to_string(), "1".to_string());
    assert_eq!(rig.app.shell6.report.token_values(live).get("Total balance"), Some(&total));
    // saved and loaded with the project
    let saved = serde_json::to_string(&rig.app.shell6.report).expect("saved");
    let back: ReportDesign = serde_json::from_str(&saved).expect("loaded");
    assert_eq!(back.frozen, Some(frozen));
    // undo brings the live values back; going live again is a change of its own
    rig.app.undo_across_panels();
    assert!(rig.app.shell6.report.frozen.is_none());
}

#[test]
fn r1_a_table_shows_the_chosen_unit_on_the_page_and_in_the_pdf() {
    let (mut rig, _data, _pivot) = open("r1_unit");
    let table_id = rig.app.shell6.report.blocks.iter().find(|b| matches!(b.kind, DesignBlockKind::Table { .. })).map(|b| b.id.clone()).expect("a table");
    let cells = |rig: &mut Rig| -> (Vec<String>, Vec<Vec<String>>) {
        let (doc, _, _) = rig.app.report_document().expect("document");
        doc.blocks
            .iter()
            .find_map(|b| match b {
                ReportBlock::FlowTable { headers, rows, .. } => Some((headers.clone(), rows.clone())),
                _ => None,
            })
            .expect("the table prints")
    };
    for unit in [ItemUnit::Absolute, ItemUnit::Million] {
        let i = rig.app.shell6.report.index_of(&table_id).expect("index");
        rig.app.shell6.report.blocks[i].unit = Some(unit);
        rig.draw(2);
        let (h, rows) = cells(&mut rig);
        let data = match rig.app.dashboard_ui.items.get(&crate::app::report_item_id(&table_id)).and_then(|v| v.data.as_ref()) {
            Some(micro_parquet::dashboard::ItemData::Table(t)) => t.clone(),
            _ => panic!("the pivot's rows are worked out"),
        };
        let screen = micro_parquet::report_studio::pivot_table_text(&data, unit);
        assert_eq!((h.clone(), rows.clone()), (screen.headers, screen.rows), "the page and the PDF show the same cells");
        if unit == ItemUnit::Million {
            assert!(h.iter().any(|x| x.contains('M') || x.to_lowercase().contains("million")), "the heading names the unit: {h:?}");
        }
    }
}

#[test]
fn r1_insert_duplicate_and_delete_are_one_undo_step_each() {
    let (mut rig, _data, _pivot) = open("r1_undo");
    let start = rig.app.shell6.report.clone();
    let n = start.blocks.len();
    rig.app.report_act_for_test(RepAct::Insert { kind: DesignBlockKind::Callout { text: String::new() }, after: Some("b1".into()) });
    assert_eq!(rig.app.shell6.report.blocks.len(), n + 1);
    assert!(matches!(rig.app.shell6.report.blocks[1].kind, DesignBlockKind::Callout { .. }), "inserted below the heading");
    let inserted = rig.app.shell6.report.clone();
    rig.app.report_act_for_test(RepAct::Duplicate("b3".into()));
    assert_eq!(rig.app.shell6.report.blocks.len(), n + 2);
    let dup = rig.app.shell6.report.clone();
    rig.app.report_act_for_test(RepAct::Delete("b2".into()));
    assert_eq!(rig.app.shell6.report.blocks.len(), n + 1);
    rig.app.undo_across_panels();
    assert_eq!(rig.app.shell6.report, dup);
    rig.app.undo_across_panels();
    assert_eq!(rig.app.shell6.report, inserted);
    rig.app.undo_across_panels();
    assert_eq!(rig.app.shell6.report, start);
    // the last block on the page stays
    let mut one = ReportDesign::default();
    one.add(DesignBlockKind::Heading { text: "Only".into() }, None);
    rig.app.shell6.report = one.clone();
    rig.app.report_act_for_test(RepAct::Delete("b1".into()));
    assert_eq!(rig.app.shell6.report, one);
    assert!(rig.app.status_message.contains("at least one block"), "{}", rig.app.status_message);
}

#[test]
fn r1_viewer_mode_refuses_every_edit() {
    let (mut rig, _data, _pivot) = open("r1_viewer");
    rig.app.set_shell_mode(AppMode::Viewer);
    rig.draw(2);
    let before = rig.app.shell6.report.clone();
    for a in [
        RepAct::Watermark(Watermark::Confidential),
        RepAct::Freeze(true),
        RepAct::Insert { kind: DesignBlockKind::SignOff { prepared_by: String::new(), approved_by: String::new(), date: String::new() }, after: None },
        RepAct::Duplicate("b1".into()),
        RepAct::Delete("b1".into()),
    ] {
        rig.app.report_act_for_test(a);
        assert_eq!(rig.app.shell6.report, before);
    }
    assert!(rig.app.status_message.contains("read-only"), "{}", rig.app.status_message);
}

#[test]
fn r1_write_shots() {
    if std::env::var("R1_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("R1_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-r1-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        let (mut rig, _data, _pivot) = open("r1_shot");
        let (ctx, input) = crate::ui::render_tests::screen(1.0, 1536.0, 864.0);
        rig.ctx = ctx;
        rig.input = input;
        rig.app.dark_mode = dark;
        rig.app.shell6.rail_collapsed = true;
        crate::ui::theme::apply_ui_theme(&rig.ctx, dark, 1.0);
        rig.app.report_act_for_test(RepAct::Watermark(Watermark::Draft));
        rig.app.shell6.report_selected = Some("b3".into());
        rig.draw(4);
        let out = rig.ctx.run_ui(rig.input.clone(), |c| rig.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("r1_{}_{dark}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&rig.ctx, out, &json, dark);
        let png = out_dir.join(format!("Report{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}
