//! v6 T2: the Data page's View tools on the screen. `T2_WRITE_SHOTS=1` writes their pictures to `target/v6-t2-shots/`.

use crate::ui::prelude::*;
use crate::ui::tests::{open_tab, parquet_source, settle, test_app};
use polars::prelude::df;
use crate::ui::v6_rs_tests::rig;
use micro_parquet::commands::CommandId;
use micro_parquet::model::AsOf;

#[test]
fn t2_refresh_reads_the_file_again_and_takes_the_control_total_again() {
    let mut app = test_app("t2_refresh");
    app.use_shell6_rail = true;
    let dir = app.paths.root_dir.clone();
    let frame = |v: &[f64]| df!("Balance" => v.to_vec()).expect("frame");
    let src = parquet_source(&dir, "loans", frame(&[100.0, 200.0]));
    let path = src.files().first().cloned().expect("file");
    open_tab(&mut app, src, vec![]);
    assert_eq!((app.tabs[0].total_rows, app.tabs[0].control_sum), (2, Some(300.0)));
    parquet_source(&dir, "loans", frame(&[100.0, 200.0, 700.0]));
    app.run_command(&egui::Context::default(), CommandId::RefreshData);
    settle(&mut app);
    assert_eq!((app.tabs[0].total_rows, app.tabs[0].control_sum, app.tabs[0].baseline_control_sum), (3, Some(1000.0), Some(1000.0)));
    assert!(app.status_message.starts_with("Refreshed"), "{}", app.status_message);
    std::fs::remove_file(&path).expect("remove");
    app.run_command(&egui::Context::default(), CommandId::RefreshData);
    assert!(app.status_message.contains("is not there"), "{}", app.status_message);
}

#[test]
fn t2_quality_counts_the_whole_table_and_the_view_boxes_switch() {
    let mut r = rig("t2_quality", false);
    assert!(r.app.shell6.data.view.quality, "on as the prototype opens");
    settle(&mut r.app);
    r.draw(2);
    let id = r.app.tabs[r.app.active_tab].id;
    let rows = r.app.tabs[r.app.active_tab].total_rows as u64;
    let first = |r: &crate::ui::render_tests_p4::Rig| r.app.shell6.data.view.profiles.get(&id).and_then(|p| p.columns.clone()).expect("counted").expect("counts");
    assert!(first(&r).iter().all(|c| c.rows == rows && c.distinct.is_none()));
    r.app.run_command(&r.ctx.clone(), CommandId::ToggleDistribution);
    r.draw(2);
    settle(&mut r.app);
    assert!(first(&r).iter().all(|c| c.distinct.is_some()));
    r.app.run_command(&r.ctx.clone(), CommandId::ToggleFormulaBar);
    r.app.shell6.data.view.set_zoom(400);
    assert_eq!(r.app.shell6.data.view.zoom, 150);
    r.draw(3);
}

#[test]
fn t2_parameters_sets_the_as_of_date_and_undo_takes_it_back() {
    let mut r = rig("t2_params", false);
    r.app.run_command(&r.ctx.clone(), CommandId::Parameters);
    assert_eq!(r.app.active_tool, ActiveToolModal::Parameters);
    r.draw(3);
    // the window itself only offers a date with a model calendar; the change goes through the model's one change path
    let before = r.app.model_undo_state();
    r.app.project.model.as_of = AsOf::Date("2026-11-30".into());
    r.app.apply_model_change("Set the as-of date", before);
    r.app.active_tool = ActiveToolModal::None;
    // undone on the Model page, as other as-of date changes are
    r.app.undo_across_panels();
    assert_eq!(r.app.project.model.as_of, AsOf::Latest);
}

#[test]
fn t2_write_shots() {
    let Ok(_) = std::env::var("T2_WRITE_SHOTS") else {
        return;
    };
    let py = crate::ui::ds0_harness::python_bin().expect("python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-t2-shots");
    std::fs::create_dir_all(&out_dir).expect("folder");
    for name in ["view", "view-zoom150", "bin", "window", "index", "parameters"] {
        for dark in [false, true] {
            let mut r = rig("t2_shots", dark);
            r.app.ws.ribbon.tab = micro_parquet::ribbon::RibbonTab::View;
            r.app.select_column("Balance");
            match name {
                "view" | "view-zoom150" => {
                    r.app.run_command(&r.ctx.clone(), CommandId::ToggleDistribution);
                    r.app.run_command(&r.ctx.clone(), CommandId::ToggleFormulaBar);
                    if name == "view-zoom150" {
                        r.app.shell6.data.view.set_zoom(150);
                    }
                }
                "bin" => r.app.run_command(&r.ctx.clone(), CommandId::BinColumn),
                "window" => r.app.run_command(&r.ctx.clone(), CommandId::WindowColumn),
                "index" => r.app.run_command(&r.ctx.clone(), CommandId::IndexColumn),
                _ => r.app.run_command(&r.ctx.clone(), CommandId::Parameters),
            }
            r.draw(5);
            settle(&mut r.app);
            r.draw(30);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("t2_{name}.json"));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(&py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        }
    }
}
