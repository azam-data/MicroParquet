//! S3: "Values from sentences" in "Mark a table", on the Major Economic Indicators: Monthly Update (October 2026):
//! the reserves "for 4.8 months" (period in the sentence, name typed) and headline inflation 8.27 percent (name in the
//! sentence, period from the page heading), saved and imported, and read again when the file is opened next time.

use std::path::PathBuf;

use crate::ui::layout_tests::Painted;
use crate::ui::pdf_wizard::WizardStep;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::{click_text, Rig};
use micro_parquet::models::TabSource;
use polars::prelude::*;

const MEI: &str = "tests/fixtures/pdf/10.Oct2026.pdf";

fn pack() -> Vec<PathBuf> {
    vec![PathBuf::from("assets/pdf_recipes/bangladesh_bank")]
}

fn rig(name: &str) -> Rig {
    let mut app = crate::ui::tests::test_app(name);
    app.use_shell6_rail = true;
    let (ctx, input) = screen(1.25, 1536.0, 864.0);
    let mut rig = Rig { app, ctx, input, what: name.to_string() };
    rig.draw(2);
    rig
}

/// Clicks the piece of text that reads exactly `text`, then draws two frames.
fn click_word(rig: &mut Rig, p: &Painted, text: &str) -> Painted {
    let b = p.boxes.iter().filter(|(t, _)| t == text).map(|(_, b)| *b).last().unwrap_or_else(|| panic!("{}: the word '{text}' is on screen", rig.what));
    let _ = rig.click(b.center());
    rig.draw(2)
}

/// Clicks the first piece of text (top to bottom, left to right) that reads exactly `text`.
fn click_first(rig: &mut Rig, p: &Painted, text: &str) -> Painted {
    let b = p
        .boxes
        .iter()
        .filter(|(t, _)| t == text)
        .map(|(_, b)| *b)
        .min_by(|a, b| (a.top(), a.left()).partial_cmp(&(b.top(), b.left())).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or_else(|| panic!("{}: the word '{text}' is on screen", rig.what));
    let _ = rig.click(b.center());
    rig.draw(2)
}

fn click(rig: &mut Rig, p: &Painted, text: &str) -> Painted {
    let _ = click_text(rig, p, text, egui::Rect::EVERYTHING);
    rig.draw(2)
}

fn to_page(rig: &mut Rig, page: usize) -> Painted {
    rig.app.pdf_wizard.maker.as_mut().unwrap().page = page;
    rig.draw(2)
}

#[test]
fn s3_values_are_read_from_sentences_saved_and_read_again_next_time() {
    let mut rig = rig("s3_sentences");
    rig.app.pdf_wizard.load_now(PathBuf::from(MEI), pack());
    let p = rig.draw(2);
    let p = click(&mut rig, &p, "Mark a table");
    assert_eq!(rig.app.pdf_wizard.step, WizardStep::Mark);
    let p = click(&mut rig, &p, "Values from sentences");
    assert!(rig.app.pdf_wizard.maker.as_ref().unwrap().sentence_mode);

    // The reserves: the sentence, its number, and its period; the name is typed.
    let p = to_page(&mut rig, 33);
    let _ = p;
    let p = rig.draw(2);
    let p = click(&mut rig, &p, "were sufficient to pay the import cost");
    let p = click_word(&mut rig, &p, "4.8");
    let p = click_word(&mut rig, &p, "The period");
    let p = click_first(&mut rig, &p, "September");
    let _ = click_word(&mut rig, &p, "2026");
    rig.app.pdf_wizard.maker.as_mut().unwrap().sentence.name = "Reserves, months of import".into();
    let p = rig.draw(2);
    let _ = click(&mut rig, &p, "Add this value");
    {
        let m = rig.app.pdf_wizard.maker.as_ref().unwrap();
        assert_eq!(m.recipe.sentences.len(), 1, "{:?}", m.message);
    }

    // Headline inflation: the name in the sentence, the verb may change, the period from the page heading.
    let _ = to_page(&mut rig, 4);
    let p = rig.draw(2);
    let p = click(&mut rig, &p, "headline inflation eased slightly");
    let p = click_word(&mut rig, &p, "8.27");
    let p = click_word(&mut rig, &p, "The name");
    let p = click_word(&mut rig, &p, "headline");
    let p = click_first(&mut rig, &p, "inflation");
    let p = click_word(&mut rig, &p, "A word that changes");
    let p = click_word(&mut rig, &p, "eased");
    let p = click_word(&mut rig, &p, "slightly");
    let p = click(&mut rig, &p, "Monthly Update (October 2026) \u{2192} October 2026");
    let _ = click(&mut rig, &p, "Add this value");
    {
        let m = rig.app.pdf_wizard.maker.as_mut().unwrap();
        assert_eq!(m.recipe.sentences.len(), 2, "{:?}", m.message);
        m.recipe.table_name = "Headline values".into();
        m.recipe.publication = "Major Economic Indicators".into();
    }
    let p = rig.draw(2);
    assert!(p.texts.iter().any(|(t, _, _)| t == "Values from sentences (2)"));

    let _ = click(&mut rig, &p, "Save recipe and import");
    rig.draw(3);
    assert!(!rig.app.pdf_wizard.open, "{:?} {:?}", rig.app.pdf_wizard.error, rig.app.pdf_wizard.maker.as_ref().map(|m| m.message.clone()));
    let tab = rig.app.tabs.iter().find(|t| t.title.contains("Headline values")).expect("a tab for the values");
    let TabSource::SingleFile { path, .. } = &tab.source else { panic!("a single-file tab") };
    let df = LazyFrame::scan_parquet(path, Default::default()).unwrap().collect().unwrap();
    let s = |c: &str, i: usize| df.column(c).unwrap().get(i).unwrap().to_string().trim_matches('"').to_string();
    assert_eq!(df.height(), 2);
    assert_eq!((s("indicator", 0), s("period", 0), s("period_date", 0)), ("Reserves, months of import".into(), "September 2026".into(), "2026-09-30".into()));
    assert_eq!((s("indicator", 1), s("period", 1), s("period_date", 1)), ("headline inflation".into(), "October 2026".into(), "2026-10-31".into()));
    assert_eq!(df.column("value").unwrap().f64().unwrap().into_iter().collect::<Vec<_>>(), vec![Some(4.8), Some(8.27)]);

    // Next time the file is opened, the saved recipe reads it and is ticked.
    let mut dirs = micro_parquet::pdf_publications::default_recipe_dirs(Some(&rig.app.paths.root_dir));
    dirs.retain(|d| d.starts_with(&rig.app.paths.root_dir));
    dirs.extend(pack());
    rig.app.pdf_wizard.load_now(PathBuf::from(MEI), dirs);
    let w = &rig.app.pdf_wizard;
    let id = "user_major_economic_indicators_headline_values";
    let res = w.scan.as_ref().unwrap().matched().into_iter().find(|(r, _)| r.id == id).map(|(_, res)| res.clone()).unwrap_or_else(|| panic!("the saved recipe reads the file: {:?}", w.scan.as_ref().unwrap().refusal_lines()));
    assert!(w.ticked.iter().any(|t| t == id));
    assert_eq!(res.observations.iter().map(|o| o.value).collect::<Vec<_>>(), vec![Some(4.8), Some(8.27)]);
}

/// `S3_WRITE_SHOTS=1`: marking a value in a sentence, light and dark, at 1536 × 864 at 125 %, to `target/s3-shots/<edition>/`.
#[test]
fn s3_write_shots() {
    if std::env::var("S3_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("S3_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/s3-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("shots dir");
    for dark in [false, true] {
        let mut rig = rig(&format!("s3_shot_{dark}"));
        rig.app.pdf_wizard.load_now(PathBuf::from(MEI), pack());
        let p = rig.draw(2);
        let p = click(&mut rig, &p, "Mark a table");
        let _ = click(&mut rig, &p, "Values from sentences");
        let _ = to_page(&mut rig, 4);
        let p = rig.draw(2);
        let p = click(&mut rig, &p, "headline inflation eased slightly");
        let p = click_word(&mut rig, &p, "8.27");
        let p = click_word(&mut rig, &p, "The name");
        let p = click_word(&mut rig, &p, "headline");
        let _ = click_first(&mut rig, &p, "inflation");
        rig.app.dark_mode = dark;
        crate::ui::theme::apply_ui_theme(&rig.ctx, dark, 1.0);
        rig.draw(3);
        let out = rig.ctx.run(rig.input.clone(), |c| rig.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("s3_{}_{dark}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&rig.ctx, out, &json, dark);
        let png = out_dir.join(format!("sentences{}.png", if dark { "-dark" } else { "" }));
        let r = std::process::Command::new(&py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }
}
