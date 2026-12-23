//! v6 R2: Report studio Preflight Check and Burst PDF. The Preflight lines read the engine's results; Burst PDF refuses a report
//! with a pivot table or a chart (they are not split by the column), and on a data table makes one PDF per branch with that
//! branch's own numbers. `R2_WRITE_SHOTS=1` writes the dialogs (light and dark) to `target/v6-r2-shots/<edition>/`.

use crate::ui::r12_tests::{engine_ready, rig};

/// Ready: the measures are worked out and every data table block has its rows (a data table is not a dashboard item).
fn ready(r: &Rig) -> bool {
    !r.app.shell6.report_live_loading && r.app.shell6.report_live_values.contains_key("Total balance") && r.app.report_tables.values().all(|v| !v.pending && v.table.is_some()) && (r.app.shell6.report.blocks.iter().all(|b| !matches!(b.kind, DesignBlockKind::Table { .. })) || !r.app.report_tables.is_empty() || engine_ready(r))
}
use crate::ui::render_tests_p4::Rig;
use crate::ui::render_tests_p8::pump_until;
use crate::ui::v6::report_pdf::ReportDialog;
use micro_parquet::report_studio::{DesignBlockKind, ReportDesign};
use micro_parquet::shell6::Panel6;

fn open(name: &str, with_pivot: bool) -> (Rig, String) {
    let (mut rig, data, _chart, pivot) = rig(name);
    let mut d = ReportDesign { title: "Branch pack".into(), data_tab: data.clone(), ..Default::default() };
    d.add(DesignBlockKind::Heading { text: "Deposit position".into() }, None);
    d.add(DesignBlockKind::Text { template: "Deposits stand at **{{Total balance}}** over {{row_count}} accounts.".into() }, None);
    d.add(DesignBlockKind::Table { tab: if with_pivot { pivot } else { data.clone() } }, None);
    d.add(DesignBlockKind::SignOff { prepared_by: "Treasury".into(), approved_by: "Head of ALM".into(), date: "21 Dec 2026".into() }, None);
    rig.app.shell6.report = d;
    rig.app.activate_panel6(Panel6::ReportStudio);
    pump_until(&mut rig, "the report's numbers are worked out", &ready);
    rig.draw(2);
    (rig, data)
}

#[test]
fn r2_preflight_reads_the_report() {
    let (mut rig, _) = open("r2_pre", false);
    let lines = rig.app.preflight_lines();
    assert_eq!(lines.len(), 6);
    assert!(lines[1].pass, "measures: {:?}", lines[1]);
    assert!(lines[2].pass, "tokens: {:?}", lines[2]);
    assert_eq!(lines[4].result, "Present \u{2713}");
    assert_eq!(lines[5].result, "NONE");
    // no sign-off: the line says so
    rig.app.shell6.report.blocks.retain(|b| !matches!(b.kind, DesignBlockKind::SignOff { .. }));
    assert_eq!(rig.app.preflight_lines()[4].result, "Missing \u{26a0}");
    // a token nothing fills is named
    rig.app.shell6.report.add(DesignBlockKind::Text { template: "{{No such measure}}".into() }, None);
    let l = rig.app.preflight_lines();
    assert!(!l[2].pass && l[2].result.contains("No such measure"), "{:?}", l[2]);
}

#[test]
fn r2_burst_refuses_a_report_with_a_pivot_table() {
    let (mut rig, _) = open("r2_refuse", true);
    rig.app.open_burst_dialog();
    assert!(rig.app.shell6.report_dialog.is_none());
    let why = rig.app.shell6.report_status.clone().unwrap_or_default();
    assert!(why.contains("pivot table"), "{why}");
    // and a Frozen report
    let (mut rig, _) = open("r2_frozen", false);
    rig.app.shell6.report.frozen = Some(Default::default());
    rig.app.open_burst_dialog();
    assert!(rig.app.shell6.report_status.clone().unwrap_or_default().contains("Frozen"));
}

#[test]
fn r2_burst_makes_a_pdf_per_branch_with_its_own_total() {
    let (mut rig, _) = open("r2_burst", false);
    rig.app.open_burst_dialog();
    assert!(matches!(rig.app.shell6.report_dialog, Some(ReportDialog::Burst { .. })), "{:?}", rig.app.shell6.report_status);
    let folder = rig.app.paths.root_dir.join("burst_out");
    assert!(rig.app.start_burst("Branch".into(), folder.clone()).is_ok());
    assert!(rig.app.shell6.report_burst_busy);
    pump_until(&mut rig, "the PDFs are written", &|r: &Rig| !r.app.shell6.report_burst_busy);
    let files: Vec<_> = std::fs::read_dir(&folder).expect("folder").filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
    assert_eq!(files.len(), 4, "{files:?}");
    assert!(rig.app.status_message.starts_with("Burst PDF: 4 file(s) written"), "{}", rig.app.status_message);
    // a column the table lacks is refused before a job starts
    assert!(rig.app.start_burst("Nope".into(), rig.app.paths.root_dir.join("x")).unwrap_err().contains("no column 'Nope'"));
    assert!(!rig.app.shell6.report_burst_busy);
}

#[test]
fn r2_write_shots() {
    if std::env::var("R2_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("R2_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-r2-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        for (name, burst) in [("Preflight", false), ("Burst", true)] {
            let (mut rig, _) = open("r2_shot", false);
            let (ctx, input) = crate::ui::render_tests::screen(1.0, 1536.0, 864.0);
            rig.ctx = ctx;
            rig.input = input;
            rig.app.dark_mode = dark;
            rig.app.shell6.rail_collapsed = true;
            crate::ui::theme::apply_ui_theme(&rig.ctx, dark, 1.0);
            if burst {
                rig.app.open_burst_dialog();
            } else {
                rig.app.shell6.report_dialog = Some(ReportDialog::Preflight);
            }
            rig.draw(4);
            let out = rig.ctx.run_ui(rig.input.clone(), |c| rig.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("r2_{}_{dark}_{name}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&rig.ctx, out, &json, dark);
            let png = out_dir.join(format!("Report-{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        }
    }
}
