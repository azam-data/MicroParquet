//! v6 G5: the prototype's emojis as full-colour pictures. `G5_WRITE_SHOTS=1` writes the Home page to `target/v6-g5-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::test_app;
use micro_parquet::shell6::Panel6;

fn home(name: &str) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    let (ctx, input) = screen(1.0, 1229.0, 820.0);
    theme::apply_ui_theme(&ctx, false, 1.0);
    let mut rig = Rig { app, ctx, input, what: name.to_string() };
    rig.draw(2);
    rig.app.activate_panel6(Panel6::Home);
    rig.draw(3);
    rig
}

#[test]
fn g5_the_home_pills_draw_emoji_pictures_not_font_glyphs() {
    let mut r = home("g5_home");
    let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
    let prims = r.ctx.tessellate(out.shapes, out.pixels_per_point);
    let n = prims.iter().filter(|p| matches!(&p.primitive, egui::epaint::Primitive::Mesh(m) if m.texture_id != egui::TextureId::Managed(0))).count();
    assert!(n >= 6, "the page draws its emoji pictures (found {n} picture meshes)");
}

#[test]
fn g5_every_emoji_loads_as_a_texture() {
    let ctx = egui::Context::default();
    for (ch, _) in crate::ui::emoji::ALL {
        assert!(crate::ui::emoji::texture(&ctx, *ch).is_some(), "{ch:?}");
    }
}

#[test]
fn g5_write_shots() {
    if std::env::var("G5_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("G5_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-g5-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    let mut r = home("g5_shot");
    let json = std::env::temp_dir().join(format!("g5_{}.json", std::process::id()));
    crate::ui::render_tests_r::dump_frame(&mut r, &json, false);
    let png = out_dir.join("Home-emoji.png");
    let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
    let _ = std::fs::remove_file(&json);
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    // the Data grid with the type badges
    let mut r = crate::ui::v6_d3_tests::rig("g5_data", false);
    r.draw(6);
    crate::ui::render_tests_r::dump_frame(&mut r, &json, false);
    let png = out_dir.join("Data-badges.png");
    let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
    let _ = std::fs::remove_file(&json);
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
}

#[test]
fn g5_a_column_name_starts_with_its_type_badge() {
    use polars::prelude::DataType as D;
    let kinds = [(D::Float64, "1.2"), (D::Int64, "123"), (D::String, "ABC"), (D::Boolean, "T/F")];
    for (dt, want) in kinds {
        match crate::ui::table::type_badge_for_test(&dt) {
            Some(w) => assert_eq!(w, want, "{dt:?}"),
            None => panic!("{dt:?} has words"),
        }
    }
    assert_eq!(crate::ui::table::type_badge_for_test(&D::Date), None, "a date shows the calendar picture");
    assert_eq!(crate::ui::table::type_badge_for_test(&D::Time), None, "a time shows the clock picture");
}
