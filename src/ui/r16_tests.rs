//! R16: the PDF import wizard, clicked through on the real Bangladesh Bank files: pick, matched recipe with the page
//! picture, preview, import. The imported tab's numbers are read back through Polars from the tab's own file.

use std::path::PathBuf;

use crate::ui::pdf_wizard::WizardStep;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::{click_text, Rig};
use micro_parquet::models::TabSource;
use polars::prelude::*;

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

/// The imported tab's whole table, read from its own Parquet file.
fn tab_frame(rig: &Rig) -> DataFrame {
    let tab = rig.app.tabs.last().expect("a tab was opened");
    let TabSource::SingleFile { path, .. } = &tab.source else { panic!("the import is a single-file tab") };
    LazyFrame::scan_parquet(path, Default::default()).expect("scan").collect().expect("collect")
}

#[test]
fn r16_the_borrowing_report_goes_through_the_four_steps_and_imports_the_numbers_of_the_pdf() {
    let mut rig = rig("r16_borrowing");
    let tabs_before = rig.app.tabs.len();
    rig.app.pdf_wizard.load_now(PathBuf::from("tests/fixtures/pdf/7.Jul26.pdf"), pack());
    assert_eq!(rig.app.pdf_wizard.step, WizardStep::Recipe);
    assert_eq!(rig.app.pdf_wizard.ticked, vec!["bb_govt_domestic_borrowing_sources".to_string()]);
    assert_eq!(rig.app.pdf_wizard.page, 4, "the preview opens on the table's page");

    // step 2: the matched table is listed and the page picture shows the page's own text
    rig.draw(2);
    crate::ui::theme::clear_dialog_log(&rig.ctx);
    let p = rig.draw(1);
    let rep = crate::ui::render_tests::assert_dialog_fits(&rig.ctx, "Import a PDF publication", "the wizard at step 2");
    let _ = rep;
    for text in ["Matched recipe", "Table 1: Source-wise", "18 rows", "Inspect layout (advanced)", "695597.6"] {
        assert!(p.texts.iter().any(|(t, _, _)| t.contains(text)), "'{text}' is on screen");
    }
    click_text(&mut rig, &p, "Next", egui::Rect::EVERYTHING);
    let p = rig.draw(2);
    assert_eq!(rig.app.pdf_wizard.step, WizardStep::Preview);
    // step 3: the rows as they will be imported, with the PDF's own headings as periods
    for text in ["July'FY27", "FY27 Outstanding at the end of July 2026", "1,175,582.6", "Non-banking sources"] {
        assert!(p.texts.iter().any(|(t, _, _)| t.contains(text)), "'{text}' is in the preview");
    }
    click_text(&mut rig, &p, "Next", egui::Rect::EVERYTHING);
    let p = rig.draw(2);
    assert_eq!(rig.app.pdf_wizard.step, WizardStep::Import);
    let import = p.boxes.iter().find(|(t, _)| t == "Import").map(|(_, b)| *b).expect("the Import button");
    rig.click(import.center());
    rig.draw(2);

    assert!(!rig.app.pdf_wizard.open, "the wizard closes after the import");
    assert_eq!(rig.app.tabs.len(), tabs_before + 1);
    let df = tab_frame(&rig);
    assert_eq!(df.height(), 18);
    // the components add up to the Total row, worked out by Polars on the imported tab
    let sums = df
        .lazy()
        .filter(col("period").eq(lit("July'FY27")))
        .with_column(col("breakdown").eq(lit("Total")).alias("is_total"))
        .group_by([col("is_total")])
        .agg([col("value").sum()])
        .sort(["is_total"], Default::default())
        .collect()
        .expect("sums");
    let v = sums.column("value").expect("value").f64().expect("f64").clone();
    let (parts, total) = (v.get(0).expect("parts"), v.get(1).expect("total"));
    assert!((parts - 19_667.3).abs() < 1e-6 && (total - 19_667.3).abs() < 1e-6, "Banks 15,574.9 + non-banks 4,092.4 = Total 19,667.3 (got {parts} and {total})");
}

#[test]
fn r16_a_file_no_recipe_reads_is_refused_with_every_recipe_named_and_inspect_layout_is_offered() {
    let mut rig = rig("r16_refused");
    let tabs_before = rig.app.tabs.len();
    rig.app.pdf_wizard.load_now(PathBuf::from("tests/fixtures/pdf/08.wair_Aug2026.pdf"), pack());
    assert_eq!(rig.app.pdf_wizard.step, WizardStep::Recipe);
    assert!(rig.app.pdf_wizard.ticked.is_empty());
    assert!(!rig.app.pdf_wizard.can_next(), "nothing to go on with");
    let p = rig.draw(2);
    assert!(p.texts.iter().any(|(t, _, _)| t.contains("No recipe matched 08.wair_Aug2026.pdf. Nothing was imported.")));
    let n_recipes = rig.app.pdf_wizard.scan.as_ref().map_or(0, |s| s.trials.len());
    assert!(n_recipes >= 5);
    assert!(p.texts.iter().any(|(t, _, _)| t.contains(&format!("{n_recipes} recipe(s) were tried"))));
    for id in ["bb_mei_money_credit", "bb_provisional_remittances_banks", "bb_govt_domestic_borrowing_sources", "bb_weekly_inflation"] {
        assert!(p.texts.iter().any(|(t, _, _)| t.contains(id) && t.contains("not this publication")), "{id} is named with its reason");
    }
    // the advanced option opens the positioned text as a table; nothing is imported
    click_text(&mut rig, &p, "Inspect layout (advanced)", egui::Rect::EVERYTHING);
    rig.draw(2);
    assert_eq!(rig.app.tabs.len(), tabs_before + 1);
    let df = tab_frame(&rig);
    assert_eq!(df.get_column_names().iter().map(|c| c.as_str()).collect::<Vec<_>>(), ["page", "x", "y", "text"]);
    assert!(df.height() > 1000, "every text box of the 14 pages");
}

#[test]
fn r16_a_dropped_pdf_opens_the_wizard_and_home_no_longer_has_inspect_layout() {
    let mut rig = rig("r16_drop");
    rig.app.open_data_file(PathBuf::from("tests/fixtures/pdf/22 november 2026.pdf"), false);
    assert!(rig.app.pdf_wizard.open && rig.app.pdf_wizard.busy(), "the file is read in the background");
    for _ in 0..200 {
        rig.draw(1);
        if !rig.app.pdf_wizard.busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(rig.app.pdf_wizard.step, WizardStep::Recipe);
    assert_eq!(rig.app.pdf_wizard.ticked, vec!["bb_weekly_inflation".to_string(), "bb_weekly_inflation_year_ago".to_string()]);
    // untick one: only the other is imported
    rig.app.pdf_wizard.ticked.retain(|id| id == "bb_weekly_inflation");
    let df = rig.app.pdf_wizard.tidy().expect("tidy");
    assert_eq!(df.height(), 20);

    let src = std::fs::read_to_string("src/ui/shell6.rs").expect("shell6");
    assert!(!src.contains("\"Inspect PDF layout\""), "Inspect layout is an advanced option of the wizard, not a Home button");
}

/// `R16_WRITE_SHOTS=1`: the wizard's step 2 (matched recipe and page picture) and the refusal screen, light and dark, at
/// 1536 × 864 at 125 %, to `target/r16-shots/<edition>/`.
#[test]
fn r16_write_shots() {
    if std::env::var("R16_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("R16_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/r16-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("shots dir");
    for dark in [false, true] {
        for (name, file, step) in [("recipe", "7.Jul26.pdf", WizardStep::Recipe), ("preview", "7.Jul26.pdf", WizardStep::Preview), ("refused", "08.wair_Aug2026.pdf", WizardStep::Recipe)] {
            let mut rig = rig(&format!("r16_shot_{name}_{dark}"));
            rig.app.dark_mode = dark;
            crate::ui::theme::apply_ui_theme(&rig.ctx, dark, 1.0);
            rig.app.pdf_wizard.load_now(PathBuf::from("tests/fixtures/pdf").join(file), pack());
            rig.app.pdf_wizard.step = step;
            rig.draw(3);
            let out = rig.ctx.run(rig.input.clone(), |c| rig.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("r16_{}_{name}_{dark}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&rig.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let r = std::process::Command::new(&py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        }
    }
}
