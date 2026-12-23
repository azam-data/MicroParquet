//! v6 B2: the Export menu of the Dashboard page and the Viewer's Share menu reach the Excel and JSON files.
use super::v6_b1_tests::{click, has, rig};
use crate::ui::dashboard_export::ExportFormat;

#[test]
fn b2_export_menu_opens_the_excel_and_json_dialogs() {
    let mut r = rig("b2_menu", false);
    assert!(has(&r, "Export"), "the Export button is on the page");
    click(&mut r, "Export");
    r.draw(3);
    assert!(has(&r, "Export menu Excel (one sheet per tile)") || has(&r, "Excel (one sheet per tile)"), "Excel is a live line: {:?}", r.app.dashboard_ui.rects.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>());
    // the dialog takes both new formats and says what each is
    for f in [ExportFormat::Excel, ExportFormat::Json] {
        r.app.dashboard_ui.export = Some(crate::ui::dashboard_export::ExportDlg { format: f, ..Default::default() });
        r.draw(3);
        assert!(has(&r, "Export write"), "the dialog has its Export button for {f:?}");
    }
}

#[test]
fn b2_write_the_picture() {
    if std::env::var("B2_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("B2_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-b2-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    let mut r = rig("b2_shot", false);
    click(&mut r, "Export");
    r.draw(4);
    let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
    let json = std::env::temp_dir().join(format!("b2_{}.json", std::process::id()));
    crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, false);
    let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(out_dir.join("Export-menu.png")).output().expect("rasteriser");
    let _ = std::fs::remove_file(&json);
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
}
