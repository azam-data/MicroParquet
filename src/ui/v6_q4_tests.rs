//! v6 Q4, the owner's first test findings on New Project and "Columns and types": the name box's text sits mid-height, New
//! Project names and saves the new project in the file window (Cancel changes nothing), and the schema dialog's second row,
//! custom separator, "Keep all" and centred preview.

use crate::ui::layout_tests::{schema_modal, Painted};
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::schema::schema_problem;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use micro_parquet::commands::CommandId;
use polars::prelude::{NamedFrom, Series};

fn rig(name: &str, w: f32) -> Rig {
    let mut app = test_app(name);
    let df = DataFrame::new(vec![Series::new("Branch".into(), &["Gulshan", "Agrabad"]).into()]).expect("frame");
    let src = parquet_source(&app.paths.root_dir.clone(), "deposits", df);
    open_tab(&mut app, src, vec![]);
    let (ctx, input) = screen(1.0, w, 900.0);
    theme::apply_ui_theme(&ctx, false, 1.0);
    let mut r = Rig { app, ctx, input, what: name.into() };
    r.draw(3);
    r
}

fn text_box(p: &Painted, text: &str) -> egui::Rect {
    p.glyphs.iter().find(|(t, _)| t == text).map(|(_, b)| *b).unwrap_or_else(|| panic!("'{text}' not drawn"))
}

#[test]
fn q4_the_project_name_being_typed_sits_in_the_middle_of_its_box() {
    let mut r = rig("q4_name", 1600.0);
    r.app.project.active = true;
    r.app.project.name = "NewProject".into();
    r.draw(2);
    let at = r.app.ws.bar_rects.iter().find(|(n, _)| n == "Project").map(|(_, b)| *b).expect("the name box");
    r.click_later(at.center());
    let p = r.draw(2);
    assert!(r.ctx.egui_wants_keyboard_input(), "the box is being edited");
    let t = text_box(&p, "NewProject");
    assert!((t.center().y - at.center().y).abs() <= 1.0, "text {t:?} in box {at:?}");
    assert!(t.left() - at.left() >= theme::SHELL_NAME_PAD.x - 1.0, "text {t:?} in box {at:?}");
}

#[test]
fn q4_new_project_names_a_file_and_cancel_changes_nothing() {
    let mut r = rig("q4_new", 1400.0);
    let dir = r.app.paths.root_dir.clone();
    // tabs that are in no project: asked first; "Don't save" then the file window, which is cancelled
    r.app.run_project_command(CommandId::ProjectNew);
    assert!(r.app.project.prompt.is_some(), "asked about the open tabs first");
    assert_eq!(r.app.project.dialog_requests, 0);
    r.app.project.prompt = None;
    r.app.active_tool = ActiveToolModal::None;
    // a saved project (nothing to ask): the file window comes, and Cancel leaves it as it was
    r.app.project.active = true;
    r.app.project.name = "Old".into();
    r.app.project.path = Some(dir.join("Old.mpproj"));
    r.app.project.saved_fp = r.app.project_fingerprint();
    r.app.run_project_command(CommandId::ProjectNew);
    assert!(r.app.project.prompt.is_none());
    assert_eq!(r.app.project.dialog_requests, 1);
    assert_eq!((r.app.project.name.as_str(), r.app.tabs.len()), ("Old", 1));
    // the same with the open project's own file: refused
    r.app.project.test_pick = Some(dir.join("Old.mpproj"));
    r.app.run_project_command(CommandId::ProjectNew);
    assert_eq!(r.app.tabs.len(), 1, "{}", r.app.status_message);
    // a new name: the file is written at once and the new, empty project is open
    r.app.project.test_pick = Some(dir.join("January"));
    r.app.run_project_command(CommandId::ProjectNew);
    let file = dir.join(format!("January.{}", micro_parquet::project::PROJECT_EXT));
    assert!(file.is_file(), "{}", r.app.status_message);
    assert_eq!((r.app.project.name.as_str(), r.app.project.path.clone(), r.app.tabs.len()), ("January", Some(file.clone()), 0));
    assert!(!r.app.project_unsaved());
    assert!(micro_parquet::project::load_project(&file).is_ok());
}

#[test]
fn ext_new_files_get_the_short_ending_and_older_ones_keep_opening_and_saving() {
    use micro_parquet::edition::{HAS_BANKING, PROJECT_EXT};
    use micro_parquet::project::load_project;
    assert_eq!(PROJECT_EXT, if HAS_BANKING { "mpbi" } else { "pvbi" });
    let mut r = rig("ext_short", 1600.0);
    let dir = r.app.paths.root_dir.clone();
    let wait = |r: &mut Rig| {
        for _ in 0..200 {
            r.draw(1);
            if !r.app.project.saving {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("still saving: {}", r.app.status_message);
    };
    r.app.close_tab(0);
    r.app.project.active = true;
    // a dot in the name is part of the name, not an ending
    r.app.project.test_pick = Some(dir.join("ALCO 31.12"));
    r.app.project_save_as(None);
    wait(&mut r);
    let new = dir.join(format!("ALCO 31.12.{PROJECT_EXT}"));
    assert!(new.is_file(), "{}", r.app.status_message);
    assert_eq!((r.app.project.name.as_str(), r.app.project.path.as_ref()), ("ALCO 31.12", Some(&new)));
    // the same file under every ending the apps have used (one renamed by hand too) opens the same
    let text = std::fs::read_to_string(&new).expect("reads");
    for ext in ["mpbi", "pvbi", "mpproj", "pvproj"] {
        let p = dir.join(format!("By hand.{ext}"));
        std::fs::write(&p, &text).expect("written");
        assert_eq!(load_project(&p).and_then(|x| x.to_json()).expect("opens"), text, "{ext}");
        std::fs::remove_file(&p).expect("removed");
    }
    // Save on a project with an older ending writes that same file: no second file appears
    let old = dir.join("Loans.mpproj");
    std::fs::write(&old, "{}").expect("written");
    r.app.project.path = Some(old.clone());
    r.app.project.name = "Loans".into();
    r.app.project_save(None);
    wait(&mut r);
    assert!(load_project(&old).is_ok(), "{}", r.app.status_message);
    assert!(!dir.join(format!("Loans.{PROJECT_EXT}")).exists());
    // renaming changes only the name, and a project of that name with another ending is in the way
    assert!(r.app.rename_project("ALCO 31.12").is_err());
    r.app.rename_project("Deposits").expect("renamed");
    assert!(dir.join("Deposits.mpproj").is_file() && !old.exists());
}

fn open_schema(r: &mut Rig) -> Painted {
    r.app.pending_csv_modal = Some(schema_modal(5, 6, false));
    r.draw(6)
}

#[test]
fn q4_separator_title_lines_and_encoding_are_on_a_second_row_inside_their_card() {
    for w in [1600.0, 1000.0] {
        let mut r = rig("q4_rows", w);
        let p = open_schema(&mut r);
        let y = |t: &str| text_box(&p, t).center().y;
        assert!(y("Separator") > y("Clean line breaks") + 8.0, "second row");
        let template_left = text_box(&p, "TEMPLATE & PRIVACY").left();
        for t in ["Separator", "Title lines", "Encoding", "UTF-8"] {
            let b = text_box(&p, t);
            assert!(b.right() < template_left, "{w}: '{t}' {b:?} runs under Template & privacy ({template_left})");
        }
    }
}

#[test]
fn q4_the_preview_is_centred_and_all_one_size() {
    let mut r = rig("q4_preview", 1600.0);
    let p = open_schema(&mut r);
    let head = text_box(&p, "Col0");
    let value = p.glyphs.iter().filter(|(t, _)| t == "v0").map(|(_, b)| *b).next().expect("a preview value");
    assert!((head.height() - value.height()).abs() < 1.5, "{head:?} {value:?}");
    // the heading is a badge and the name, centred together: the value's middle is left of the name's by half the badge
    assert!(value.center().x < head.center().x && head.center().x - value.center().x < 25.0, "{head:?} {value:?}");
}

#[test]
fn q4_keep_all_ticks_and_unticks_every_column() {
    let mut r = rig("q4_keep", 1600.0);
    let p = open_schema(&mut r);
    let words = text_box(&p, "KEEP ALL");
    // the box is just left of its words
    let tick = egui::pos2(words.left() - 12.0, words.center().y);
    let dropped = |r: &Rig| r.app.pending_csv_modal.as_ref().map(|m| m.config.columns.iter().filter(|c| c.drop).count()).unwrap_or(99);
    r.click_later(tick);
    assert_eq!(dropped(&r), 6);
    assert!(schema_problem(r.app.pending_csv_modal.as_ref().expect("open")).is_some_and(|w| w.contains("left out")));
    // the "every column is left out" line pushes the list down
    let p = r.draw(3);
    let words = text_box(&p, "KEEP ALL");
    r.click_later(egui::pos2(words.left() - 12.0, words.center().y));
    assert_eq!(dropped(&r), 0);
}

#[test]
fn q4_a_typed_separator_reads_the_file_and_an_unusable_one_stops_it() {
    let dir = std::env::temp_dir().join(format!("q4_sep_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let file = dir.join("caret.txt");
    std::fs::write(&file, "Branch^Balance\nGulshan^100\nAgrabad^250\n").expect("file");
    let config = IngestionConfig { separator: '^', ..Default::default() };
    let preview = micro_parquet::engine::preview_csv_with(&file, 5, &config).expect("read");
    assert_eq!(preview.get_column_names_str(), ["Branch", "Balance"]);
    let mut modal = schema_modal(1, 4, false);
    for (bad, words) in [('\0', "Type the separator"), ('"', "double quote"), ('\u{a6}', "not supported")] {
        modal.config.separator = bad;
        assert!(schema_problem(&modal).is_some_and(|w| w.contains(words)), "{bad:?}");
    }
    modal.config.separator = '~';
    assert_eq!(schema_problem(&modal), None);
}

#[test]
fn q4_the_custom_box_shows_only_for_a_typed_separator() {
    let mut r = rig("q4_box", 1600.0);
    open_schema(&mut r);
    if let Some(m) = r.app.pending_csv_modal.as_mut() {
        m.config.separator = '\0';
    }
    let p = r.draw(3);
    assert!(p.texts.iter().any(|(t, _, _)| t == "Other (type it)"), "{:?}", p.texts.iter().map(|t| t.0.clone()).collect::<Vec<_>>());
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("Type the separator character")));
}

#[test]
fn q4_home_keeps_the_bring_in_buttons_on_one_row_and_the_block_mid_screen() {
    let mut r = rig("q4_home", 1920.0);
    r.input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1040.0)));
    r.app.activate_panel6(micro_parquet::shell6::Panel6::Home);
    let p = r.draw(5);
    let first = text_box(&p, "CSV / Parquet");
    let last = p.glyphs.iter().find(|(t, _)| t.starts_with("CSV") && t.contains("direct")).map(|(_, b)| *b).expect("the last button");
    assert!((first.center().y - last.center().y).abs() < 2.0, "{first:?} {last:?}");
    let head = r.app.shell6.home_rects.iter().find(|(n, _)| n == "Head").map(|(_, x)| *x).expect("head");
    assert!(head.top() > 150.0, "the block is pushed down to the middle: {head:?}");
}

/// `Q4_WRITE_SHOTS=1` writes the Home page and the schema dialog to `target/v6-q4-shots/`.
#[test]
fn q4_write_shots() {
    if std::env::var("Q4_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-q4-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("folder");
    for (name, dark) in [("home", false), ("home", true), ("schema", false), ("schema", true)] {
        let mut r = rig("q4_shot", 1920.0);
        r.app.dark_mode = dark;
        r.input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1920.0, 1040.0)));
        theme::apply_ui_theme(&r.ctx, dark, 1.0);
        if name == "home" {
            r.app.activate_panel6(micro_parquet::shell6::Panel6::Home);
        } else {
            r.app.pending_csv_modal = Some(schema_modal(5, 8, false));
            if let Some(m) = r.app.pending_csv_modal.as_mut() {
                m.config.separator = '^';
            }
        }
        for _ in 0..14 {
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.1);
            r.draw(1);
        }
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("q4_{}_{name}_{dark}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}
