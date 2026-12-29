//! Settings ▸ House colours ▸ Colour profile: hot pink, and a profile of the user's own, by real clicks and typing.
//! `PROFILE_WRITE_SHOTS=1` writes pictures (light and dark) to `target/v6-profile-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests_p4::Rig;
use crate::ui::render_tests_p6::settings_place;
use crate::ui::v6::words::settings as w;
use micro_parquet::design::{active_palette, active_theme_spec, profiles, themes_dir, with_theme_override, Rgb, ThemePreset, ThemeSpec};
use micro_parquet::workspace::SettingsSection;

fn rig(name: &str, dark: bool) -> Rig {
    let mut r = crate::ui::v6_rs_tests::rig(name, dark);
    r.app.open_settings(Some(SettingsSection::Colours));
    r.draw(3);
    r
}

fn click(r: &mut Rig, name: &str) {
    let at = settings_place(r, name, &|r| r.app.ws.settings_rects.iter().find(|(n, _)| n == name).map(|(_, b)| *b));
    r.click(at.center());
    r.draw(2);
}

/// Replaces the text of a box.
fn type_in(r: &mut Rig, name: &str, text: &str) {
    click(r, name);
    let all = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
    r.step(vec![egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: all }]);
    r.step(vec![egui::Event::Text(text.to_string())]);
    r.draw(2);
}

fn has(r: &Rig, name: &str) -> bool {
    r.app.ws.settings_rects.iter().any(|(n, _)| n == name)
}

/// The app as it starts again on the same data folder.
fn restarted(r: &Rig) -> MicroParquetApp {
    let _ = micro_parquet::design::set_active_theme(ThemeSpec::default());
    MicroParquetApp::new(r.app.paths.clone(), egui::Context::default())
}

#[test]
fn profile_hot_pink_is_one_click_and_is_still_there_after_a_restart() {
    with_theme_override(ThemeSpec::default(), || {
        let mut r = rig("profile_pink", false);
        click(&mut r, "Preset Hot pink");
        assert_eq!(active_theme_spec(), ThemePreset::HotPink.to_spec());
        assert!(!has(&r, w::PROFILE_EDIT) && !has(&r, w::PROFILE_DELETE), "a ready-made profile can't be changed or deleted");
        restarted(&r);
        assert_eq!(active_theme_spec().name, "Hot pink", "the choice is kept");
        assert_eq!(active_palette(true).brand.brand, Rgb::new(0xFF, 0x69, 0xB4));
    });
}

#[test]
fn profile_of_my_own_is_made_changed_and_deleted_by_clicks() {
    with_theme_override(ThemeSpec::default(), || {
        let mut r = rig("profile_own", false);
        let dir = themes_dir(&r.app.paths.root_dir);
        click(&mut r, "Preset Hot pink");
        click(&mut r, w::PROFILE_NEW);
        assert_eq!(r.app.profile_editor.name, "Hot pink copy");
        for i in 1..=5 {
            assert!(has(&r, &format!("Colour {i}")) && has(&r, &format!("Code {i}")), "colour {i} has a square and a code");
        }
        type_in(&mut r, w::PROFILE_NAME, "ALCO pink");
        type_in(&mut r, "Code 1", "#FF69B4");
        type_in(&mut r, "Code 3", "00bcd");
        assert_eq!(active_theme_spec().name, "Hot pink", "the app keeps its colours until the profile is saved");
        // a code that is not a colour is refused, and says which one
        click(&mut r, w::PROFILE_SAVE);
        let e = r.app.profile_editor.error.clone().expect("refused");
        assert!(e.contains("Colour 3") && e.contains("00bcd"), "{e}");
        assert!(profiles::list(&dir).0.is_empty());
        type_in(&mut r, "Code 3", "00bcd4");
        click(&mut r, w::PROFILE_SAVE);
        assert!(!r.app.profile_editor.open);
        let mine = profiles::find(&dir, "ALCO pink").expect("saved");
        assert_eq!((profiles::five(&mine)[0], profiles::five(&mine)[2]), (Rgb::new(0xFF, 0x69, 0xB4), Rgb::new(0, 0xBC, 0xD4)));
        assert_eq!(active_theme_spec(), mine);
        // the charts draw the colours that were chosen
        assert_eq!((micro_parquet::charts::tokens::series_colour(0, false), micro_parquet::charts::tokens::series_colour(2, true)), (Some(0xFF69B4), Some(0x00BCD4)));
        restarted(&r);
        assert_eq!(active_theme_spec(), mine, "kept for the next start");
        // changed under another name: one profile, not two
        click(&mut r, w::PROFILE_EDIT);
        type_in(&mut r, w::PROFILE_NAME, "Board");
        click(&mut r, w::PROFILE_SAVE);
        assert_eq!(profiles::list(&dir).0.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), ["Board"]);
        // delete asks once more
        click(&mut r, w::PROFILE_DELETE);
        assert_eq!(profiles::list(&dir).0.len(), 1);
        click(&mut r, w::PROFILE_DELETE_YES);
        assert!(profiles::list(&dir).0.is_empty());
        assert_eq!(active_theme_spec(), ThemeSpec::default());
    });
}

#[test]
fn profile_the_colour_square_opens_a_picker_of_any_colour() {
    with_theme_override(ThemeSpec::default(), || {
        let mut r = rig("profile_square", false);
        click(&mut r, w::PROFILE_NEW);
        let before = r.app.profile_editor.colours[1];
        let square = settings_place(&mut r, "Colour 2", &|r| r.app.ws.settings_rects.iter().find(|(n, _)| n == "Colour 2").map(|(_, b)| *b));
        r.click(square.center());
        r.draw(3);
        // egui's picker opens under the square: a click in it changes the colour, and the code follows
        r.click(square.left_bottom() + egui::vec2(60.0, 120.0));
        r.draw(2);
        let now = r.app.profile_editor.colours[1];
        assert_ne!(now, before);
        assert_eq!(r.app.profile_editor.codes[1], now.hex());
    });
}

#[test]
fn profile_imported_from_power_bi_is_kept_and_a_missing_one_is_said() {
    with_theme_override(ThemeSpec::default(), || {
        let mut r = rig("profile_pbi", false);
        let ctx = r.ctx.clone();
        let spec = ThemeSpec { name: "Teal".into(), brand: "#4338CA".into(), series: vec!["#4338CA".into(), "#0E7C66".into()], good: None, warn: None, bad: None, info: None };
        let name = r.app.keep_imported_profile(&ctx, spec).expect("kept");
        assert_eq!(name, "Teal copy", "a ready-made profile is not replaced");
        restarted(&r);
        assert_eq!(active_theme_spec().name, name);
        profiles::delete(&themes_dir(&r.app.paths.root_dir), &name).expect("deleted");
        let app = restarted(&r);
        assert_eq!(active_theme_spec(), ThemeSpec::default());
        assert!(app.status_message.contains("'Teal copy' was not found"), "{}", app.status_message);
    });
}

#[test]
fn profile_editor_fits_a_small_window() {
    with_theme_override(ThemeSpec::default(), || {
        let mut r = rig("profile_small", false);
        let (ctx, input) = crate::ui::render_tests::screen(1.0, 800.0, 560.0);
        theme::apply_ui_theme(&ctx, false, 1.0);
        (r.ctx, r.input) = (ctx, input);
        r.draw(3);
        click(&mut r, w::PROFILE_NEW);
        crate::ui::render_tests::assert_dialog_fits(&r.ctx, crate::ui::v6::settings::SETTINGS_TITLE, "the editor at 800x560");
        let window = theme::dialog_report(&r.ctx, crate::ui::v6::settings::SETTINGS_TITLE).expect("open").window;
        for (n, b) in r.app.ws.settings_rects.iter().filter(|(n, _)| n.starts_with("Co") || n.starts_with("Sample") || n.starts_with("Preset")) {
            assert!(b.right() <= window.right() + 0.5, "'{n}' ends inside the window: {b:?} in {window:?}");
        }
    });
}

#[test]
fn profile_write_shots() {
    if std::env::var("PROFILE_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("PROFILE_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-profile-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("folder");
    let shot = |r: &mut Rig, name: &str, dark: bool| {
        r.draw(4);
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("profile_{}_{name}_{dark}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    };
    for dark in [false, true] {
        with_theme_override(ThemeSpec::default(), || {
            let mut r = rig("profile_shot", dark);
            click(&mut r, "Preset Hot pink");
            shot(&mut r, "hot-pink", dark);
            click(&mut r, w::PROFILE_NEW);
            type_in(&mut r, w::PROFILE_NAME, "My pink");
            type_in(&mut r, "Code 1", "#FF69B4");
            shot(&mut r, "new-profile", dark);
            click(&mut r, "Colour 2");
            shot(&mut r, "picker", dark);
            r.app.profile_editor = Default::default();
            r.app.ws.settings_open = false;
            r.app.activate_panel6(micro_parquet::shell6::Panel6::Home);
            shot(&mut r, "home", dark);
        });
    }
}
