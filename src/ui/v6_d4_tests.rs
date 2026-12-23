//! v6 D4: the PDF import page (prototype `renderPdfImportModal`): the recipes beside the page, the four ways of marking,
//! the pop-out, the period read from the page. `D4_WRITE_SHOTS=1` writes pictures to `target/v6-d4-shots/<edition>/`.

use std::path::PathBuf;

use crate::ui::layout_tests::Painted;
use crate::ui::pdf_maker::MakerTool;
use crate::ui::pdf_maker::PdfMode;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::theme;
use crate::ui::v6::pdf_import::words;
use micro_parquet::pdf_table_maker::{MarkedArea, TableShape};

fn pack() -> Vec<PathBuf> {
    vec![PathBuf::from("assets/pdf_recipes/bangladesh_bank")]
}

fn rig(name: &str, dark: bool) -> Rig {
    let mut app = crate::ui::tests::test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    let (ctx, input) = screen(1.0, 1536.0, 864.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut r = Rig { app, ctx, input, what: name.into() };
    r.draw(2);
    r
}

fn text_on(p: &Painted, t: &str) -> bool {
    p.boxes.iter().any(|(s, _)| s.contains(t))
}

/// The November weekly with a box drawn round its first table (no saved recipe reads it).
fn marking(name: &str, dark: bool) -> Rig {
    let mut r = rig(name, dark);
    r.app.pdf_wizard.load_now(PathBuf::from("tests/fixtures/pdf/22 november 2026.pdf"), Vec::new());
    let scan = r.app.pdf_wizard.scan.clone().expect("read");
    let m = r.app.pdf_wizard.maker.as_mut().expect("a file no recipe reads opens in marking");
    let (pw, ph) = scan.page_size(1);
    m.set_area(&scan, MarkedArea { page: 1, x_min: pw * 0.06, x_max: pw * 0.94, y_top: ph * 0.80, y_bottom: ph * 0.45 });
    r
}

#[test]
fn d4_write_shots() {
    if std::env::var("D4_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("D4_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-d4-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        for name in ["PDF-import", "PDF-import-read", "PDF-import-empty", "PDF-import-picks"] {
            let mut r = match name {
                "PDF-import" => marking("d4_shot", dark),
                "PDF-import-picks" => {
                    let mut r = marking("d4_shot_picks", dark);
                    if let Some(m) = r.app.pdf_wizard.maker.as_mut() {
                        m.set_mode(PdfMode::PickedValues);
                    }
                    r
                }
                "PDF-import-read" => {
                    let mut r = rig("d4_shot_read", dark);
                    r.app.pdf_wizard.load_now(PathBuf::from("tests/fixtures/pdf/7.Jul26.pdf"), pack());
                    r
                }
                _ => {
                    let mut r = rig("d4_shot_empty", dark);
                    r.app.open_pdf_wizard();
                    r
                }
            };
            r.draw(6);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("d4_{}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        }
    }
}

fn rect_of(p: &Painted, t: &str) -> egui::Rect {
    p.boxes.iter().filter(|(s, _)| s == t).map(|(_, r)| *r).last().unwrap_or_else(|| panic!("'{t}' is on screen"))
}

/// The prototype's header (`renderPdfImportModal`): one 44 px row on a 96vw × 94vh page, the badge, the file and its
/// page count on the left, then the four modes; zoom, Auto-Detect, Pop out, Save and Load on the right.
#[test]
fn d4_the_header_is_the_prototypes_row() {
    let mut r = marking("d4_header", false);
    let p = r.draw(3);
    let top = (864.0 - 864.0 * theme::PDF_PAGE_VH) / 2.0;
    let mid = top + theme::PDF_HEAD_H / 2.0;
    for t in [words::BADGE, "22 november 2026.pdf", "Page 1 of 2", "100%", words::AUTO_DETECT, words::SAVE, words::LOAD] {
        let b = p.boxes.iter().filter(|(s, _)| s == t).map(|(_, r)| *r).min_by(|a, b| (a.center().y - mid).abs().total_cmp(&(b.center().y - mid).abs())).unwrap_or_else(|| panic!("'{t}' is on screen"));
        assert!((b.center().y - mid).abs() < 1.5, "'{t}' sits on the header's middle line: {} vs {mid}", b.center().y);
    }
    let xs: Vec<f32> = PdfMode::ALL.iter().map(|m| rect_of(&p, m.label()).left()).collect();
    assert!(xs.windows(2).all(|w| w[0] < w[1]), "the four modes in the prototype's order: {xs:?}");
    assert!(rect_of(&p, words::BADGE).right() < rect_of(&p, PdfMode::ColumnGuides.label()).left());
    let order = [words::AUTO_DETECT, words::SAVE, words::LOAD].map(|t| rect_of(&p, t).left());
    assert!(order.windows(2).all(|w| w[0] < w[1]), "Auto-Detect, Save recipe, Load in that order");
    // the sidebar heading and the table pane's title
    assert!(text_on(&p, "SAVED RECIPES") && text_on(&p, words::PREVIEW_TITLE) && text_on(&p, words::CHECKS_TITLE));
}

/// Each mode on the switch is a way of marking: guides move the column lines, lines & edges the rows and the box's
/// edges, picked values read single cells, sentences read values out of the text.
#[test]
fn d4_the_four_modes_change_how_the_page_is_marked() {
    let mut r = marking("d4_modes", false);
    let mut p = r.draw(3);
    for mode in [PdfMode::LinesEdges, PdfMode::PickedValues, PdfMode::Sentences, PdfMode::ColumnGuides] {
        let _ = crate::ui::render_tests_p4::click_text(&mut r, &p, mode.label(), egui::Rect::EVERYTHING);
        p = r.draw(2);
        let m = r.app.pdf_wizard.maker.as_ref().expect("marking");
        assert_eq!(m.mode, mode);
        match mode {
            PdfMode::LinesEdges => assert_eq!(m.tool, MakerTool::Rows),
            PdfMode::PickedValues => {
                assert_eq!(m.recipe.box_table.as_ref().map(|b| b.shape), Some(TableShape::Picks));
                assert!(text_on(&p, "Click a number to pick it"), "the table to pick from is shown");
            }
            PdfMode::Sentences => assert!(m.sentence_mode && m.recipe.box_table.is_none()),
            PdfMode::ColumnGuides => assert!(!m.sentence_mode),
        }
    }
    // sentences dropped the box: marking a table starts with drawing one again
    assert_eq!(r.app.pdf_wizard.maker.as_ref().unwrap().tool, MakerTool::DrawBox);
}

/// The table a saved recipe read is shown with the periods read from the page, never typed into the recipe.
#[test]
fn d4_a_read_table_says_which_periods_it_took_from_the_page() {
    let mut r = rig("d4_period", false);
    r.app.pdf_wizard.load_now(PathBuf::from("tests/fixtures/pdf/7.Jul26.pdf"), pack());
    let p = r.draw(3);
    assert!(r.app.pdf_wizard.maker.is_none(), "a file a recipe reads is shown as read");
    let checks = r.app.pdf_wizard.preview.checks();
    let period = checks.iter().map(|c| c.line()).find(|l| l.starts_with("Periods read from the page")).expect("the period check");
    assert!(period.contains("July'FY27") || period.contains("FY"), "{period}");
    assert!(text_on(&p, "Periods read from the page"));
    assert!(text_on(&p, "Table 1: Source-wise"), "the recipe that read it is listed beside the page");
    // zoom steps of the prototype: 70 to 150, 15 at a time
    let plus = p.boxes.iter().find(|(t, b)| t == words::ZOOM_IN && b.center().y < 80.0).map(|(_, b)| *b).expect("the header's +");
    r.step(vec![egui::Event::PointerMoved(plus.center())]);
    r.click(plus.center());
    assert_eq!(r.app.pdf_wizard.zoom, theme::PDF_ZOOM_DEFAULT + theme::PDF_ZOOM_STEP);
}
