//! v6 T1: the Data page's tool dialogs on the screen. `T1_WRITE_SHOTS=1` writes their pictures to `target/v6-t1-shots/`.

use crate::ui::prelude::*;
use crate::ui::v6_rs_tests::rig;
use micro_parquet::commands::CommandId;

#[test]
fn t1_dialog_opens_on_the_selected_column_and_the_heading_tools_add_steps() {
    let mut r = rig("t1_tools", false);
    r.app.select_column("Balance");
    r.app.run_command(&r.ctx, CommandId::BinColumn);
    assert_eq!(r.app.active_tool, ActiveToolModal::DataTool);
    r.draw(3);
    r.app.active_tool = ActiveToolModal::None;
    r.app.run_command(&r.ctx, CommandId::FillDown);
    r.app.run_command(&r.ctx, CommandId::RemoveDuplicates);
    r.draw(3);
    let steps = &r.app.tabs[r.app.active_tab].steps;
    assert!(matches!(steps.as_slice(), [TransformStep::FillDown { column }, TransformStep::RemoveDuplicateRows { .. }] if column == "Balance"), "{steps:?}");
}

#[test]
fn t1_append_makes_a_tab_with_both_tables_rows() {
    let mut r = rig("t1_append", false);
    let rows = r.app.tabs[0].total_rows;
    let source = r.app.tabs[0].source.clone();
    crate::ui::tests::open_tab(&mut r.app, source, vec![]);
    r.app.run_command(&r.ctx, CommandId::AppendTabs);
    r.draw(2);
    let lf = micro_parquet::engine::compile_tab_lazy(
        &TabSource::JoinedTabs {
            left_source: Box::new(r.app.tabs[0].source.clone()),
            left_steps: Vec::new(),
            right_source: Box::new(r.app.tabs[1].source.clone()),
            right_steps: Vec::new(),
            join_kind: micro_parquet::models::SqlJoinKind::Append,
            join_keys: Vec::new(),
            right_cols_to_keep: Vec::new(),
            keep_first_duplicate_right: false,
        },
        &[],
        &r.app.paths.temp_dir,
    )
    .expect("append");
    assert_eq!(lf.collect().expect("rows").height(), rows * 2);
}

#[test]
fn t1_write_shots() {
    let Ok(_) = std::env::var("T1_WRITE_SHOTS") else {
        return;
    };
    let py = crate::ui::ds0_harness::python_bin().expect("python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-t1-shots");
    std::fs::create_dir_all(&out_dir).expect("folder");
    for (name, id) in [("bin", CommandId::BinColumn), ("window", CommandId::WindowColumn), ("unpivot", CommandId::Unpivot)] {
        for dark in [false, true] {
            let mut r = rig("t1_shots", dark);
            r.app.select_column("Balance");
            r.app.run_command(&r.ctx, id);
            r.draw(30);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("t1_{name}.json"));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(&py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        }
    }
}
