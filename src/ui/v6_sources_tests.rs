//! The Sources and next month page: it lists the saved project's data files and the report logo, "Change in every path"
//! moves them to next month's files, "Update all" opens the project on them (every table worked out again) and the
//! confirmation shows rows and totals before and now. A file that lacks a column the project uses stops the update.
//! `SRC_WRITE_SHOTS=1` writes the pictures to `target/v6-sources-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, test_app};
use crate::ui::v6::sources::words as w;
use micro_parquet::commands::CommandId;
use micro_parquet::next_month::Check;
use polars::prelude::{NamedFrom, ParquetWriter, Series};

fn write_loans(path: &std::path::Path, balances: &[f64], with_balance: bool) {
    let branches: Vec<String> = (0..balances.len()).map(|i| format!("B{i}")).collect();
    let mut cols = vec![Series::new("Branch".into(), branches).into()];
    if with_balance {
        cols.push(Series::new("Balance".into(), balances).into());
    }
    let mut df = DataFrame::new(cols).expect("frame");
    ParquetWriter::new(std::fs::File::create(path).expect("file")).finish(&mut df).expect("parquet");
}

fn write_png(path: &std::path::Path, side: u32) {
    image::RgbImage::from_pixel(side, side, image::Rgb([30, 60, 200])).save(path).expect("png");
}

fn pump(r: &mut Rig, what: &str, done: &dyn Fn(&Rig) -> bool) {
    for _ in 0..800 {
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.5);
        r.draw(1);
        if done(r) && !r.app.jobs.any_busy() {
            r.draw(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("{}: '{what}' timed out (status: {})", r.what, r.app.status_message);
}

fn press(r: &mut Rig, label: &str) {
    let p = r.app.shell6.next_month_rects.iter().find(|(n, _)| n == label).map(|(_, x)| x.center()).unwrap_or_else(|| panic!("{label} is drawn: {:?}", r.app.shell6.next_month_rects.iter().map(|(n, _)| n).collect::<Vec<_>>()));
    r.click(p);
    r.draw(2);
}

/// A saved project on November's loans file (3 rows, Balance as the control column) with a logo read from a file, and
/// December's files next to it.
fn month_end_rig(name: &str, dark: bool) -> (Rig, std::path::PathBuf) {
    let mut app = test_app(name);
    app.dark_mode = dark;
    let root = app.paths.root_dir.clone();
    let data = root.join("ALCO").join("Nov-2026");
    let next = root.join("ALCO").join("Dec-2026");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::create_dir_all(&next).unwrap();
    write_loans(&data.join("loans_Nov-2026.parquet"), &[10.0, 20.0, 30.0], true);
    write_loans(&next.join("loans_Dec-2026.parquet"), &[10.0, 20.0, 30.0, 40.0], true);
    write_png(&data.join("logo_Nov-2026.png"), 4);
    write_png(&next.join("logo_Dec-2026.png"), 8);
    let src = TabSource::SingleFile { path: data.join("loans_Nov-2026.parquet"), is_parquet: true, config: IngestionConfig::default() };
    open_tab(&mut app, src, vec![]);
    app.tabs[0].title = "Loans".into();
    app.tabs[0].control_col = Some("Balance".into());
    let mut logo = micro_parquet::dashboard::ImageSpec::from_file(&data.join("logo_Nov-2026.png")).expect("logo");
    logo.file = data.join("logo_Nov-2026.png").display().to_string();
    app.shell6.report.logo = Some(logo);
    let (ctx, input) = screen(1.0, 1536.0, 864.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut r = Rig { app, ctx, input, what: name.into() };
    r.draw(2);
    r.app.refresh_tab_at(0, true, None);
    pump(&mut r, "the totals", &|r| r.app.tabs[0].totals.rows == Some(3));
    let pfile = root.join("ALCO").join("Month end.mpproj");
    r.app.project.test_pick = Some(pfile.clone());
    r.app.project_save_as(None);
    pump(&mut r, "the project is saved", &|r| !r.app.project.saving && pfile.exists());
    (r, pfile)
}

#[test]
fn sources_update_all_moves_to_next_months_files_works_everything_out_again_and_confirms() {
    let (mut r, pfile) = month_end_rig("src_update", false);
    let saved_text = std::fs::read_to_string(&pfile).expect("text");
    r.app.run_command(&r.ctx, CommandId::ProjectNextMonth);
    r.draw(3);
    let page = r.app.shell6.next_month.as_ref().expect("the page is open");
    assert!(page.blocked.is_none(), "{:?}", page.blocked);
    assert_eq!(page.rows.iter().map(|x| (x.name.as_str(), x.kind)).collect::<Vec<_>>(), vec![("loans_Nov-2026.parquet", micro_parquet::next_month::Kind::Data), ("logo_Nov-2026.png", micro_parquet::next_month::Kind::Picture)]);
    assert_eq!(page.rows[0].used_by, vec!["Loans".to_string()]);

    // a file without a column the project uses stops the update, with the column named
    let bad = r.app.paths.root_dir.join("ALCO").join("loans_bad.parquet");
    write_loans(&bad, &[1.0], false);
    r.app.shell6.next_month.as_mut().unwrap().rows[0].next = bad.display().to_string();
    press(&mut r, w::UPDATE);
    let page = r.app.shell6.next_month.as_ref().expect("still open");
    assert!(matches!(&page.checks[0], Some(Check::Problem(p)) if p.contains("'Balance'")), "{:?}", page.checks);
    assert!(r.app.project.opening.is_none() && r.app.shell6.next_month_done.is_none(), "nothing ran");

    // Change in every path: Nov-2026 -> Dec-2026 moves both files, and both check
    {
        let p = r.app.shell6.next_month.as_mut().unwrap();
        p.rows[0].next = p.rows[0].now.display().to_string();
        p.find = "Nov-2026".into();
        p.with = "Dec-2026".into();
    }
    r.draw(1);
    press(&mut r, w::CHANGE);
    let page = r.app.shell6.next_month.as_ref().expect("open");
    assert!(page.rows.iter().all(|x| x.next.contains("Dec-2026") && !x.next.contains("Nov-2026")), "{:?}", page.rows.iter().map(|x| &x.next).collect::<Vec<_>>());
    assert!(page.checks.iter().all(|c| matches!(c, Some(Check::Ready(_)))), "{:?}", page.checks);
    assert!(page.note.as_ref().is_some_and(|(bad, t)| !bad && t.starts_with("Changed 2 paths")), "{:?}", page.note);

    press(&mut r, w::UPDATE);
    assert!(r.app.shell6.next_month.is_none(), "the page closes");
    pump(&mut r, "next month opens", &|r| r.app.project.opening.is_none() && r.app.shell6.next_month_done.as_ref().is_some_and(|d| !d.opening) && r.app.tabs.first().is_some_and(|t| t.totals.rows == Some(4)));
    // every table reads next month's file; the logo is next month's picture
    match &r.app.tabs[0].source {
        TabSource::SingleFile { path, .. } => assert!(path.ends_with("Dec-2026/loans_Dec-2026.parquet"), "{}", path.display()),
        other => panic!("{other:?}"),
    }
    let logo = r.app.shell6.report.logo.as_ref().expect("logo");
    assert!(logo.file.ends_with("logo_Dec-2026.png") && logo.w == 8, "{} {}", logo.file, logo.w);
    assert_eq!(r.app.tabs[0].totals.sum, Some(100.0), "the total is worked out by the engine from December's rows");
    // the confirmation: both files, rows and totals before and now
    let done = r.app.shell6.next_month_done.as_ref().expect("confirmation");
    assert_eq!(done.changes.len(), 2);
    assert!(done.failures.is_empty(), "{:?}", done.failures);
    let names: Vec<&String> = r.app.shell6.next_month_rects.iter().map(|(n, _)| n).collect();
    for want in ["Loans rows before: 3", "Loans rows now: 4", "Loans total before: 60.00", "Loans total now: 100.00", w::SAVE_AS] {
        assert!(names.iter().any(|n| n.as_str() == want), "{want}: {names:?}");
    }
    // an as-of date typed for last month is said; one that follows the data is not
    assert!(!names.iter().any(|n| *n == "As-of date is fixed"));
    r.app.project.model.as_of = micro_parquet::model::AsOf::Date("2026-11-30".into());
    r.draw(2);
    assert!(r.app.shell6.next_month_rects.iter().any(|(n, _)| n == "As-of date is fixed"));
    r.app.project.model.as_of = Default::default();
    r.draw(2);
    // not saved: last month's project file is as it was, and the app says the project has changes
    assert!(r.app.project_unsaved(), "marked unsaved");
    assert_eq!(std::fs::read_to_string(&pfile).expect("text"), saved_text, "last month's project file is untouched");
    // Save as… writes a new project on next month's files
    let dec_file = pfile.with_file_name("Month end Dec.mpproj");
    r.app.project.test_pick = Some(dec_file.clone());
    press(&mut r, w::SAVE_AS);
    pump(&mut r, "saved", &|r| !r.app.project.saving && dec_file.exists());
    let dec = micro_parquet::project::load_project(&dec_file).expect("reads");
    let rows = micro_parquet::next_month::rows(&dec, dec_file.parent().unwrap());
    assert!(rows.iter().all(|x| x.now.display().to_string().contains("Dec-2026")), "{:?}", rows.iter().map(|x| &x.now).collect::<Vec<_>>());
}

#[test]
fn sources_asks_for_a_saved_project_first() {
    let mut app = test_app("src_blocked");
    assert!(app.command_unavailable(CommandId::ProjectNextMonth).is_some(), "no project: greyed");
    app.project.active = true; // a new project that has no file yet
    app.run_command(&egui::Context::default(), CommandId::ProjectNextMonth);
    let page = app.shell6.next_month.as_ref().expect("open");
    assert_eq!(page.blocked.as_deref(), Some(w::NEED_FILE));
}

#[test]
fn src_write_shots() {
    if std::env::var("SRC_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("SRC_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-sources-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        let (mut r, _) = month_end_rig(if dark { "src_shot_d" } else { "src_shot" }, dark);
        r.app.run_command(&r.ctx, CommandId::ProjectNextMonth);
        {
            let p = r.app.shell6.next_month.as_mut().unwrap();
            p.find = "Nov-2026".into();
            p.with = "Dec-2026".into();
        }
        r.draw(2);
        press(&mut r, w::CHANGE);
        let mut shots = vec![("Sources", 0)];
        if !dark {
            shots.push(("Sources-updated", 1));
        }
        for (name, step) in shots {
            if step == 1 {
                press(&mut r, w::UPDATE);
                pump(&mut r, "next month opens", &|r| r.app.shell6.next_month_done.as_ref().is_some_and(|d| !d.opening) && r.app.tabs.first().is_some_and(|t| t.totals.rows == Some(4)));
            }
            for _ in 0..20 {
                r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.1);
                r.draw(1);
            }
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("src_{}_{}.json", name, std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{}{}.png", name, if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        }
    }
}
