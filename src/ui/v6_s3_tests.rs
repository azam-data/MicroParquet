//! v6 S3: the Settings dialog against the prototype (Pivotry-v6.html, `openSettingsModal`) and Viewer mode's Share menu
//! (`openViewerShare`). `S3_WRITE_SHOTS=1` writes the pictures (light and dark) to `target/v6-s3-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{settle, test_app};
use crate::ui::v6::viewer_share::viewer_copy_path;
use micro_parquet::shell6::{AppMode, Panel6};
use micro_parquet::workspace::SettingsSection;

const SIZES: [(f32, f32, f32); 2] = [(1.25, 1229.0, 820.0), (1.0, 800.0, 560.0)];

fn rig(name: &str, size: (f32, f32, f32), dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    let (ctx, input) = screen(size.0, size.1, size.2);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut r = Rig {
        app,
        ctx,
        input,
        what: format!("{name} {}x{}", size.1, size.2),
    };
    r.draw(2);
    r
}

fn bar(r: &Rig, name: &str) -> Option<egui::Rect> {
    r.app
        .ws
        .bar_rects
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, b)| *b)
}

#[test]
fn s3_the_list_is_the_prototypes_nine_sections_in_its_order() {
    let labels: Vec<&str> = SettingsSection::ALL.iter().map(|s| s.label()).collect();
    assert_eq!(
        labels,
        [
            "Display",
            "Units",
            "Calendar",
            "As-of date",
            "House colours",
            "Sort lists",
            "Toolbar & panels",
            "Edition",
            "About"
        ]
    );
}

#[test]
fn s3_every_section_draws_inside_the_window_and_the_list_keeps_its_190_px() {
    for size in SIZES {
        let mut r = rig("s3_sections", size, false);
        for s in SettingsSection::ALL {
            r.app.open_settings(Some(s));
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
            r.draw(4);
            let report = crate::ui::render_tests::assert_dialog_fits(
                &r.ctx,
                crate::ui::v6::settings::SETTINGS_TITLE,
                &format!("{} {:?}", r.what, s),
            );
            assert!(
                report.window.width() <= size.1,
                "{}: {:?} fits the window",
                r.what,
                s
            );
            let list = r.app.ws.settings_rects.clone();
            let nav: Vec<&(String, egui::Rect)> = list
                .iter()
                .filter(|(n, _)| SettingsSection::ALL.iter().any(|s| s.label() == n))
                .collect();
            assert_eq!(
                nav.len(),
                9,
                "{}: {:?}: the nine entries are drawn",
                r.what,
                s
            );
            for (n, b) in &nav {
                assert!(
                    (b.width() - (theme::SET_NAV_W - 2.0 * theme::SET_NAV_OUTER)).abs() < 0.6,
                    "{}: '{n}' is as wide as the prototype's list button",
                    r.what
                );
            }
        }
    }
}

#[test]
fn s3_display_holds_the_prototypes_rows() {
    let mut r = rig("s3_display", SIZES[0], false);
    r.app.open_settings(Some(SettingsSection::Display));
    r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
    r.draw(4);
    let names: Vec<String> = r
        .app
        .ws
        .settings_rects
        .iter()
        .map(|(n, _)| n.clone())
        .collect();
    for want in [
        "Theme Light",
        "Theme Dark",
        "Default app zoom",
        "Rail starts folded",
        "Open the window maximised",
    ] {
        assert!(
            names.iter().any(|n| n == want),
            "Display has '{want}': {names:?}"
        );
    }
}

#[test]
fn s3_rail_and_window_choices_are_saved_and_read_back() {
    let mut app = test_app("s3_rail");
    assert!(
        app.shell6.rail_collapsed,
        "the rail starts folded unless the owner said otherwise"
    );
    assert!(!app.settings.rail_starts_open);
    app.settings.rail_starts_open = true;
    app.settings.open_maximised = Some(false);
    app.settings.window_maximized = Some(true);
    app.settings.save(&app.paths.root_dir).unwrap();
    let (back, note) = micro_parquet::settings::Settings::load(&app.paths.root_dir);
    assert!(note.is_none());
    assert!(back.rail_starts_open);
    assert_eq!(
        back.open_maximised,
        Some(false),
        "'never maximised' wins over the last window state"
    );
    let mut s = micro_parquet::settings::Settings::default();
    assert_eq!(
        s.open_maximised, None,
        "no choice made: the window opens as it was left"
    );
    s.open_maximised = Some(true);
    assert!(s.start_maximised());
}

#[test]
fn s3_edition_section_shows_this_program_and_cannot_switch_it() {
    let mut r = rig("s3_edition", SIZES[0], false);
    r.app.open_settings(Some(SettingsSection::Edition));
    r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
    r.draw(4);
    let names: Vec<String> = r
        .app
        .ws
        .settings_rects
        .iter()
        .map(|(n, _)| n.clone())
        .collect();
    assert!(
        names.iter().any(|n| n == "Edition Pivotry (teal)")
            && names
                .iter()
                .any(|n| n == "Edition MicroParquet (royal blue)"),
        "{names:?}"
    );
    let before = micro_parquet::edition::EDITION_ID;
    let list = r.app.ws.settings_rects.clone();
    let other = if micro_parquet::edition::HAS_BANKING {
        "Edition Pivotry (teal)"
    } else {
        "Edition MicroParquet (royal blue)"
    };
    let c = list
        .iter()
        .find(|(n, _)| n == other)
        .map(|(_, b)| b.center())
        .unwrap();
    r.step(vec![egui::Event::PointerMoved(c)]);
    r.click(c);
    assert_eq!(
        micro_parquet::edition::EDITION_ID,
        before,
        "the edition is chosen when the program is built"
    );
}

#[test]
fn s3_viewer_mode_has_share_instead_of_the_author_buttons() {
    for size in SIZES {
        let mut r = rig("s3_viewer_bar", size, false);
        r.draw(2);
        assert!(
            bar(&r, "Viewer share").is_none(),
            "{}: Author mode has no Share button",
            r.what
        );
        assert!(bar(&r, "Projects").is_some() && bar(&r, "Save").is_some());
        r.app.set_shell_mode(AppMode::Viewer);
        r.draw(3);
        let share =
            bar(&r, "Viewer share").unwrap_or_else(|| panic!("{}: Viewer mode has Share", r.what));
        for gone in ["Projects", "Save", "Undo", "Redo"] {
            assert!(
                bar(&r, gone).is_none(),
                "{}: Viewer mode hides {gone}",
                r.what
            );
        }
        let search = bar(&r, "Search").unwrap();
        assert!(
            share.right() <= search.left() + 0.5,
            "{}: Share does not run into the search box",
            r.what
        );
        assert!(
            share.left() >= bar(&r, "Mark").unwrap().right(),
            "{}: Share is to the right of the logo",
            r.what
        );
        assert_eq!(
            r.app.shell6.active_panel.visible_in(AppMode::Viewer),
            true,
            "Viewer shows the page it is on"
        );
        assert!(matches!(
            r.app.shell6.active_panel,
            Panel6::Kpis | Panel6::DashboardStudio | Panel6::ReportStudio
        ));
    }
}

#[test]
fn s3_the_viewer_copy_is_named_beside_the_project_and_never_overwrites() {
    let dir = std::env::temp_dir().join(format!("s3_copy_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("ALCO Pack.mpproj");
    std::fs::write(&p, b"project").unwrap();
    let c1 = viewer_copy_path(&p).unwrap();
    assert_eq!(
        c1.file_name().unwrap().to_string_lossy(),
        "ALCO Pack (viewer copy).mpproj"
    );
    std::fs::write(&c1, b"older copy").unwrap();
    let c2 = viewer_copy_path(&p).unwrap();
    assert_eq!(
        c2.file_name().unwrap().to_string_lossy(),
        "ALCO Pack (viewer copy) 2.mpproj",
        "an older copy is kept"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn s3_save_a_viewer_copy_copies_the_saved_file_and_refuses_unsaved_work() {
    let mut app = test_app("s3_copy_app");
    app.save_viewer_copy();
    assert!(
        app.status_message.contains("no saved project"),
        "no project: {}",
        app.status_message
    );
    let p = app.paths.root_dir.join("Book.mpproj");
    let original = micro_parquet::project::Project::default()
        .to_json()
        .unwrap();
    std::fs::write(&p, &original).unwrap();
    app.project.active = true;
    app.project.path = Some(p.clone());
    app.project.dirty = true;
    app.save_viewer_copy();
    assert!(
        app.status_message.contains("not saved"),
        "unsaved changes: {}",
        app.status_message
    );
    assert!(!app
        .paths
        .root_dir
        .join("Book (viewer copy).mpproj")
        .exists());
    app.project.dirty = false;
    app.save_viewer_copy();
    let copy = app.paths.root_dir.join("Book (viewer copy).mpproj");
    let made = micro_parquet::project::load_project(&copy)
        .unwrap_or_else(|e| panic!("{e:#}: {}", app.status_message));
    assert!(made.viewer_only, "the copy opens in Viewer mode");
    assert_eq!(
        std::fs::read_to_string(&p).unwrap(),
        original,
        "the project itself is untouched"
    );
    assert!(
        !micro_parquet::project::load_project(&p)
            .unwrap()
            .viewer_only
    );
}

#[test]
fn s3_opening_a_viewer_copy_starts_viewer_mode_and_switching_to_author_clears_the_flag() {
    let mut app = test_app("s3_open_viewer");
    app.project.viewer_only = true;
    app.set_shell_mode(AppMode::Viewer);
    assert!(app.project.viewer_only, "Viewer keeps the flag");
    app.set_shell_mode(AppMode::Author);
    assert!(
        !app.project.viewer_only,
        "an author has an editable project again"
    );
    let mut p = micro_parquet::project::Project::default();
    p.viewer_only = true;
    let back =
        micro_parquet::project::Project::from_json(&p.to_json().unwrap(), "x.mpproj").unwrap();
    assert!(back.viewer_only && back.project_version == micro_parquet::project::PROJECT_VERSION);
}

#[test]
fn s3_changing_units_still_goes_through_the_change_path() {
    let mut app = test_app("s3_units_log");
    let n = app.project.step_log.len();
    app.set_units(micro_parquet::models::NumberDisplayFormat::BdtBillion);
    assert_eq!(app.project.step_log.len(), n + 1);
    assert!(app
        .project
        .step_log
        .last()
        .unwrap()
        .change
        .contains("Billions"));
}

#[test]
fn s3_write_the_pictures() {
    if std::env::var("S3_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin()
        .expect("S3_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/v6-s3-shots")
        .join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    let write = |r: &mut Rig, name: &str, dark: bool| {
        settle(&mut r.app);
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("s3_{}_{name}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py)
            .args(["-I", "tools/egui_mesh_png.py"])
            .arg(&json)
            .arg(&png)
            .output()
            .expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(
            res.status.success(),
            "{}",
            String::from_utf8_lossy(&res.stderr)
        );
    };
    for dark in [false, true] {
        for s in [
            SettingsSection::Display,
            SettingsSection::Units,
            SettingsSection::Calendar,
            SettingsSection::Colours,
            SettingsSection::Toolbar,
            SettingsSection::Edition,
            SettingsSection::About,
        ] {
            let mut r = rig("s3_shot", (1.25, 1536.0 / 1.25, 820.0), dark);
            r.app.shell6.rail_collapsed = true;
            r.app.open_settings(Some(s));
            for _ in 0..6 {
                r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.25);
                r.draw(2);
            }
            write(
                &mut r,
                &format!(
                    "Settings-{}",
                    s.label().replace(' ', "").replace('&', "And")
                ),
                dark,
            );
        }
        let mut r = rig("s3_shot_viewer", (1.25, 1536.0 / 1.25, 820.0), dark);
        r.app.activate_panel6(Panel6::Home);
        r.app.set_shell_mode(AppMode::Viewer);
        r.draw(4);
        write(&mut r, "Viewer", dark);
    }
}
