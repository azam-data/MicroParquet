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
fn s3_the_list_is_the_prototypes_sections_in_its_order_with_tools_and_help_before_about() {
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
            "Tools & help",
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
                10,
                "{}: {:?}: the ten entries are drawn",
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
        "Zoom in",
        "Zoom out",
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
        format!("ALCO Pack (viewer copy).{}", micro_parquet::edition::PROJECT_EXT)
    );
    std::fs::write(&c1, b"older copy").unwrap();
    let c2 = viewer_copy_path(&p).unwrap();
    assert_eq!(
        c2.file_name().unwrap().to_string_lossy(),
        format!("ALCO Pack (viewer copy) 2.{}", micro_parquet::edition::PROJECT_EXT),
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
        .join(format!("Book (viewer copy).{}", micro_parquet::edition::PROJECT_EXT))
        .exists());
    app.project.dirty = false;
    app.save_viewer_copy();
    let copy = app.paths.root_dir.join(format!("Book (viewer copy).{}", micro_parquet::edition::PROJECT_EXT));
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

/// The owner's asks of 27 Dec: the gear opens Settings itself, with the old menu's entries inside.
#[test]
fn s3_the_gear_opens_settings_with_the_old_menus_entries_inside() {
    let mut r = rig("s3_gear", SIZES[0], false);
    let gear = bar(&r, "Settings").unwrap().center();
    r.step(vec![egui::Event::PointerMoved(gear)]);
    r.click(gear);
    assert!(r.app.ws.settings_open && r.app.ws.settings_section == SettingsSection::Display, "one click on the gear opens the window at Display");
    let set = |r: &Rig, n: &str| r.app.ws.settings_rects.iter().find(|(m, _)| m == n).map(|(_, b)| b.center());
    r.app.open_settings(Some(SettingsSection::Display));
    r.draw(3);
    let z = r.app.ui_zoom;
    let c = set(&r, "Zoom in").expect("Zoom now");
    r.step(vec![egui::Event::PointerMoved(c)]);
    r.click(c);
    assert!(r.app.ui_zoom > z, "+ zooms the app in: {z} -> {}", r.app.ui_zoom);
    r.draw(3);
    let c = set(&r, "Make default").expect("another zoom can be made the default");
    r.step(vec![egui::Event::PointerMoved(c)]);
    r.click(c);
    assert!((r.app.default_zoom() - r.app.ui_zoom).abs() < 0.001);
    for (n, opened) in [
        ("Open Assistant (F1)", (|a| a.assistant.open) as fn(&MicroParquetApp) -> bool),
        ("Open Python packages", |a| a.shell6.python_packages.is_some()),
        ("Open Design kit", |a| a.kit_gallery.open),
    ] {
        let mut r = rig("s3_gear_tools", SIZES[0], false);
        r.app.open_settings(Some(SettingsSection::Tools));
        r.draw(4);
        let c = set(&r, n).unwrap_or_else(|| panic!("Tools & help has {n}"));
        r.step(vec![egui::Event::PointerMoved(c)]);
        r.click(c);
        assert!(opened(&r.app) && !r.app.ws.settings_open, "{n} opens its own window");
    }
}

/// One button each: it shows the one in use, a click changes it, and the bar stays where it was.
#[test]
fn s3_the_mode_and_theme_buttons_show_the_one_in_use_and_a_click_changes_it() {
    let mut r = rig("s3_one_button", SIZES[0], false);
    let texts = |r: &mut Rig, at: egui::Rect| {
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        crate::ui::layout_tests::collect_painted(&out.shapes).texts.into_iter().filter(|(_, b, _)| at.contains(*b)).map(|(t, _, _)| t).collect::<Vec<_>>()
    };
    let (mode, look) = (bar(&r, "Mode").unwrap(), bar(&r, "Theme").unwrap());
    assert_eq!((texts(&mut r, mode), texts(&mut r, look)), (vec!["Author".to_string()], vec![theme::ph::SUN.to_string()]));
    r.step(vec![egui::Event::PointerMoved(look.center())]);
    r.click(look.center());
    r.step(vec![egui::Event::PointerMoved(mode.center())]);
    r.click(mode.center());
    r.draw(3);
    assert!(r.app.dark_mode && r.app.shell6.mode == AppMode::Viewer);
    assert_eq!((bar(&r, "Mode").unwrap(), bar(&r, "Theme").unwrap()), (mode, look), "the buttons stay in place");
    assert_eq!((texts(&mut r, mode), texts(&mut r, look)), (vec!["Viewer".to_string()], vec![theme::ph::MOON.to_string()]));
    r.click(mode.center());
    assert!(r.app.shell6.mode == AppMode::Author, "and back");
}

/// The viewer copy is in the Projects menu; unsaved work is saved first, then the copy is made beside it.
#[test]
fn s3_projects_save_a_viewer_copy_saves_the_project_first_and_says_it_holds_no_data() {
    use micro_parquet::commands::CommandId;
    let menu: Vec<CommandId> = micro_parquet::workspace::PROJECT_MENU.concat();
    let at = |id| menu.iter().position(|c| *c == id).unwrap();
    assert_eq!(at(CommandId::ProjectViewerCopy), at(CommandId::ProjectSaveAs) + 1, "right under Save project as");
    let mut r = rig("s3_copy_author", SIZES[0], false);
    let p = r.app.paths.root_dir.join(format!("Pack.{}", micro_parquet::project::PROJECT_EXT));
    let copy = viewer_copy_path(&p).unwrap();
    r.app.project.test_pick = Some(p.clone());
    r.app.run_command(&r.ctx.clone(), CommandId::ProjectViewerCopy);
    r.draw(3);
    assert!(r.app.shell6.viewer_copy_open && !p.exists() && !copy.exists(), "the window comes first");
    crate::ui::render_tests::assert_dialog_fits(&r.ctx, crate::ui::v6::words::viewer::WINDOW, "viewer copy");
    let cancel = r.app.shell6.viewer_copy_rects[0].1.center();
    r.step(vec![egui::Event::PointerMoved(cancel)]);
    r.click(cancel);
    assert!(!r.app.shell6.viewer_copy_open && !p.exists() && !copy.exists(), "Cancel writes nothing");
    r.app.viewer_copy_confirmed();
    r.draw(3);
    assert!(!micro_parquet::project::load_project(&p).unwrap().viewer_only, "the project is saved as an ordinary one");
    assert!(micro_parquet::project::load_project(&copy).unwrap().viewer_only, "the copy opens in Viewer mode");
    assert!(r.app.status_message.contains("no data"), "{}", r.app.status_message);
    assert_eq!(r.app.project.path.as_ref(), Some(&p), "the project stays the one that is open");
    assert!(r.app.shell6.mode == AppMode::Author);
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
        .contains("Billion"));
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
            SettingsSection::Tools,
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
        r.draw(4);
        write(&mut r, "Author", dark);
        let p = bar(&r, "Projects").unwrap().center();
        r.step(vec![egui::Event::PointerMoved(p)]);
        r.click(p);
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
        for _ in 0..4 {
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.25);
            r.draw(2);
        }
        write(&mut r, "Projects-menu", dark);
        let mut r = rig("s3_shot_copy", (1.25, 1536.0 / 1.25, 820.0), dark);
        r.app.project.active = true;
        r.app.project.path = Some(r.app.paths.root_dir.join("ALCO Pack.mpproj"));
        r.app.open_viewer_copy();
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
        for _ in 0..4 {
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.25);
            r.draw(2);
        }
        write(&mut r, "Viewer-copy", dark);
        r.app.shell6.viewer_copy_open = false;
        r.app.set_shell_mode(AppMode::Viewer);
        r.draw(4);
        write(&mut r, "Viewer", dark);
        write(&mut r, "Viewer", dark);
    }
}
