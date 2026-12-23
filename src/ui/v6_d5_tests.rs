//! v6 D5: the Data ribbon's Share tab against the prototype (Pivotry-v6.html, renderDataRibbonActions "Share tab",
//! popMenu, exportDataTable, copyDataTableClipboard): the order and wording of its buttons and menu lines, the menu
//! widths (230 and 270), and what the menu lines do. `D5_WRITE_SHOTS=1` writes the pictures (light and dark) to
//! `target/v6-d5-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use crate::ui::v6::ribbon::Popup;
use micro_parquet::commands::CommandId;
use micro_parquet::ribbon::{self as rb, Act, Item, Line, RibbonTab};
use micro_parquet::shell6::Panel6;
use polars::prelude::{NamedFrom, Series};

fn deposits() -> DataFrame {
    DataFrame::new(vec![
        Series::new("Branch".into(), &["Gulshan", "Motijheel", "Agrabad", "Sylhet"]).into(),
        Series::new("Balance".into(), &[12_500_000.25f64, 8_400_000.5, 3_100_000.125, 950_000.0]).into(),
        Series::new("Rate_Pct".into(), &[6.25f64, 9.5, 4.125, 2.5]).into(),
    ])
    .expect("frame")
}

fn rig(name: &str, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    let src = parquet_source(&app.paths.root_dir.clone(), "deposits", deposits());
    open_tab(&mut app, src, vec![]);
    app.activate_panel6(Panel6::Data);
    let (ctx, input) = screen(1.0, 1229.0, 820.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut r = Rig { app, ctx, input, what: name.to_string() };
    r.app.ws.ribbon.tab = RibbonTab::Share;
    r.draw(3);
    r
}

fn rect(r: &Rig, name: &str) -> egui::Rect {
    r.app.ws.ribbon.rects.iter().find(|(n, _)| n == name).map(|(_, r)| *r).unwrap_or_else(|| panic!("{}: '{name}' was drawn; drawn: {:?}", r.what, r.app.ws.ribbon.rects.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>()))
}

fn click(r: &mut Rig, name: &str) {
    let p = rect(r, name).center();
    r.click_later(p);
    r.draw(2);
}

fn near(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

fn line_labels(lines: &[Line]) -> Vec<&'static str> {
    lines.iter().filter_map(|l| if let Line::Item(t, _) = l { Some(*t) } else { None }).collect()
}

#[test]
fn d5_the_share_row_is_in_the_prototypes_order() {
    let labels: Vec<String> = rb::items(RibbonTab::Share)
        .iter()
        .map(|i| match i {
            Item::Button { label, .. } | Item::Menu { label, .. } => label.to_string(),
            Item::Sep => "|".to_string(),
            _ => "?".to_string(),
        })
        .collect();
    assert_eq!(labels, ["Export table \u{25be}", "Export tabs \u{25be}", "Copy table", "|", "Macros \u{25be}", "Python code"]);
}

#[test]
fn d5_export_table_menu_lists_the_prototypes_formats() {
    let items = rb::items(RibbonTab::Share);
    let Item::Menu { title, lines, .. } = &items[0] else { panic!("Export table is a menu") };
    assert_eq!(*title, "Export this table");
    let got = line_labels(lines);
    let want = ["Parquet: archive (Zstd)", "Parquet: Power BI (Snappy)", "CSV", "Excel (.xlsx)"];
    assert_eq!(&got[..4], &want);
    // MicroParquet adds its CL-1 workbook after the prototype's four; Pivotry has exactly the four
    assert_eq!(got.len(), if cfg!(feature = "banking") { 5 } else { 4 });
    // both Parquet lines choose the compression and then export, as the prototype's two lines both export
    assert!(matches!(lines[0], Line::Item(_, Act::Cmds(&[CommandId::ParquetArchive, CommandId::ExportParquet]))));
    assert!(matches!(lines[1], Line::Item(_, Act::Cmds(&[CommandId::ParquetSnappy, CommandId::ExportParquet]))));
}

#[test]
fn d5_export_tabs_menu_lists_the_prototypes_three_lines() {
    let items = rb::items(RibbonTab::Share);
    let Item::Menu { title, lines, .. } = &items[1] else { panic!("Export tabs is a menu") };
    assert_eq!(*title, "Export several tabs");
    assert_eq!(line_labels(lines), ["PDF report of the open tabs", "Excel workbook, a sheet per tab", "Split export: a file per value of a column\u{2026}"]);
}

#[test]
fn d5_menus_open_under_their_button_at_the_prototypes_widths_with_the_prototypes_headers() {
    let mut r = rig("d5_menus", false);
    for (btn, width, header, first) in [("Export table \u{25be}", 230.0, "Export this table", "Parquet: archive (Zstd)"), ("Export tabs \u{25be}", 270.0, "Export several tabs", "PDF report of the open tabs")] {
        click(&mut r, btn);
        assert!(matches!(r.app.ws.ribbon.open, Some(Popup::Menu(_))), "{btn} opens a menu");
        let b = rect(&r, btn);
        let pop = rect(&r, "Popup");
        assert!(near(pop.top(), b.bottom() + 4.0, 0.6), "{btn}: 4 px under the button");
        assert!(near(pop.left(), b.left(), 0.6), "{btn}: at its left");
        assert!(near(pop.width(), width, 1.0), "{btn}: w-[{width}] ({})", pop.width());
        let row = rect(&r, first);
        assert!(near(row.height(), 26.625, 0.1), "{btn}: rows are py-1.5 around 11.5 px text ({})", row.height());
        let p = r.draw(1);
        assert!(p.texts.iter().any(|(t, ..)| *t == header.to_uppercase()), "{btn}: header '{header}' is drawn in capitals");
        r.input.events.push(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
        r.draw(1);
        r.input.events.clear();
        r.draw(1);
        assert_eq!(r.app.ws.ribbon.open, None, "Esc closes {btn}");
    }
}

#[test]
fn d5_export_tabs_lines_open_the_picker_for_the_format_chosen() {
    let mut r = rig("d5_tabs", false);
    click(&mut r, "Export tabs \u{25be}");
    click(&mut r, "Excel workbook, a sheet per tab");
    assert_eq!(r.app.active_tool, ActiveToolModal::MultiTabExport);
    assert!(!r.app.export.multi_pdf, "Excel line: the picker exports a workbook");
    assert_eq!(r.app.export.multi_checks, vec![true; r.app.tabs.len()], "every open tab starts ticked");
    r.app.active_tool = ActiveToolModal::None;
    click(&mut r, "Export tabs \u{25be}");
    click(&mut r, "PDF report of the open tabs");
    assert_eq!(r.app.active_tool, ActiveToolModal::MultiTabExport);
    assert!(r.app.export.multi_pdf, "PDF line: the picker exports a PDF");
}

#[test]
fn d5_export_tabs_picker_says_which_export_it_is_and_has_one_export_button() {
    for pdf in [false, true] {
        let mut r = rig("d5_picker", false);
        r.app.export.multi_pdf = pdf;
        r.app.export.multi_checks = vec![true; r.app.tabs.len()];
        r.app.active_tool = ActiveToolModal::MultiTabExport;
        r.draw(3);
        let p = r.draw(2);
        let (this, other) = if pdf { ("Export tabs to a PDF report", "Export tabs to an Excel workbook") } else { ("Export tabs to an Excel workbook", "Export tabs to a PDF report") };
        assert!(p.texts.iter().any(|(t, ..)| t.contains(this)), "title says '{this}'");
        assert!(!p.texts.iter().any(|(t, ..)| t.contains(other)));
        let exports: Vec<&str> = p.texts.iter().map(|(t, ..)| t.as_str()).filter(|t| t.starts_with("Export PDF") || t.starts_with("Export Excel")).collect();
        assert_eq!(exports.len(), 1, "one Export button: {exports:?}");
        assert_eq!(p.texts.iter().any(|(t, ..)| t.contains("Totals row in PDF")), pdf);
        assert_eq!(p.texts.iter().any(|(t, ..)| t.contains("Totals row in Excel")), !pdf);
    }
}

#[test]
fn d5_copy_table_copies_the_rows_and_says_how_many() {
    let mut r = rig("d5_copy", false);
    click(&mut r, "Copy table");
    assert_eq!(r.app.status_message, "Copied 4 rows to the clipboard (plain numbers in the shown unit, the unit in the header).");
}

#[test]
fn d5_the_parquet_lines_set_the_compression() {
    let mut r = rig("d5_dialect", false);
    let ctx = r.ctx.clone();
    r.app.run_command(&ctx, CommandId::ParquetSnappy);
    assert_eq!(r.app.parquet_dialect, ParquetDialect::PowerBiSnappy);
    r.app.run_command(&ctx, CommandId::ParquetArchive);
    assert_eq!(r.app.parquet_dialect, ParquetDialect::ArchiveZstd);
}

#[test]
fn d5_write_shots() {
    if std::env::var("D5_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("D5_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-d5-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        for (name, open) in [("Share-export-table-menu", Some(0usize)), ("Share-export-tabs-menu", Some(1)), ("Share-export-tabs-picker", None)] {
            let mut app = test_app("d5_shot");
            app.use_shell6_rail = true;
            app.dark_mode = dark;
            let src = parquet_source(&app.paths.root_dir.clone(), "deposits", deposits());
            open_tab(&mut app, src, vec![]);
            app.activate_panel6(Panel6::Data);
            let (ctx, input) = screen(1.25, 1536.0 / 1.25, 820.0);
            theme::apply_ui_theme(&ctx, dark, 1.0);
            let mut r = Rig { app, ctx, input, what: "shot".into() };
            r.app.ws.ribbon.tab = RibbonTab::Share;
            match open {
                Some(i) => r.app.ws.ribbon.open = Some(Popup::Menu(i)),
                None => {
                    r.app.export.multi_pdf = true;
                    r.app.export.multi_checks = vec![true; r.app.tabs.len()];
                    r.app.active_tool = ActiveToolModal::MultiTabExport;
                }
            }
            r.draw(3);
            crate::ui::tests::settle(&mut r.app);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("d5_{}_{name}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        }
    }
}
