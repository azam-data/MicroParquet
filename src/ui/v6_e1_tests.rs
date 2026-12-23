//! v6 E1: the Steps list shows each step's written form under its name (prototype `renderDataRightInspector`:
//! `.mono text-[10px] pv-text-m` with `st.code`). `E1_WRITE_SHOTS=1` writes the pictures to `target/v6-e1-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::{click_text, Rig};
use crate::ui::tests::{open_tab, parquet_source, test_app};
use micro_parquet::round::RoundMode;
use polars::prelude::{NamedFrom, Series};

fn steps() -> Vec<TransformStep> {
    vec![
        TransformStep::RoundColumn { column: "Balance".into(), mode: RoundMode::Nearest, places: 2 },
        TransformStep::RenameColumn { old_name: "Rate_Pct".into(), new_name: "Rate".into() },
        TransformStep::Skipped { step: Box::new(TransformStep::RoundColumn { column: "Rate".into(), mode: RoundMode::Up, places: 1 }) },
    ]
}

fn rig(name: &str, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    let df = DataFrame::new(vec![
        Series::new("Branch".into(), &["Gulshan", "Motijheel", "Agrabad"]).into(),
        Series::new("Balance".into(), &[12_500_000.255f64, 8_400_000.5, 3_100_000.125]).into(),
        Series::new("Rate_Pct".into(), &[6.255f64, 9.5, 4.125]).into(),
    ])
    .expect("frame");
    let src = parquet_source(&app.paths.root_dir.clone(), "deposits", df);
    open_tab(&mut app, src, steps());
    app.activate_panel6(micro_parquet::shell6::Panel6::Data);
    let (ctx, input) = screen(1.0, 1536.0, 864.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut r = Rig { app, ctx, input, what: name.into() };
    let p = r.draw(6);
    click_text(&mut r, &p, "Steps (", egui::Rect::ZERO);
    r.draw(6);
    r
}

#[test]
fn e1_each_step_shows_its_written_form() {
    let mut r = rig("e1_steps", false);
    let p = r.draw(4);
    for line in [r#"Table.Round(Prev, "Balance", 2)"#, r#"Table.RenameColumn(Prev, "Rate_Pct", "Rate")"#, r#"Table.RoundUp(Prev, "Rate", 1, off = true)"#] {
        assert!(p.boxes.iter().any(|(t, _)| t == line), "'{line}' is under its step: {:?}", p.boxes.iter().map(|(t, _)| t).filter(|t| t.contains("Prev")).collect::<Vec<_>>());
    }
    assert_eq!(theme::STEP_CODE_SIZE, 10.0, "text-[10px]");
}

#[test]
fn e1_write_shots() {
    if std::env::var("E1_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("E1_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-e1-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        let mut r = rig("e1_shot", dark);
        r.draw(4);
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("e1_{}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("Steps{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}
