//! v6 D1: the Data ribbon against the prototype (Pivotry-v6.html, renderDataStudio, renderDataRibbonActions, popMenu,
//! openRoundMenu; sizes measured in Chromium at 1229 × 820) and the Round step. `D1_WRITE_SHOTS=1` writes the pictures
//! (light and dark) to `target/v6-d1-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use crate::ui::v6::ribbon::Popup;
use micro_parquet::commands::CommandId;
use micro_parquet::ribbon::{self as rb, RibbonTab};
use micro_parquet::round::RoundMode;
use micro_parquet::shell6::Panel6;
use polars::prelude::{DataType, IntoLazy, NamedFrom, Series};

fn deposits() -> DataFrame {
    DataFrame::new(vec![
        Series::new("Branch".into(), &["Gulshan", "Motijheel", "Agrabad", "Sylhet"]).into(),
        Series::new("Product".into(), &["SND", "FDR", "Savings", "FDR"]).into(),
        Series::new("Balance".into(), &[12_500_000.255f64, 8_400_000.5, 3_100_000.125, 950_000.0]).into(),
        Series::new("Rate_Pct".into(), &[6.255f64, 9.5, 4.125, -2.345]).into(),
        Series::new("Accounts".into(), &[120i64, 48, 300, 12]).into(),
        Series::new("Amount_Text".into(), &["1,200", "300", "45.5", "10"]).into(),
    ])
    .expect("frame")
}

fn rig(name: &str, w: f32, h: f32, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    let src = parquet_source(&app.paths.root_dir.clone(), "deposits", deposits());
    open_tab(&mut app, src, vec![]);
    app.activate_panel6(Panel6::Data);
    let (ctx, input) = screen(1.0, w, h);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut r = Rig { app, ctx, input, what: format!("{name} {w}x{h}") };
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

#[test]
fn d1_rows_have_the_prototypes_heights_and_padding() {
    let r = rig("d1_geom", 1229.0, 820.0, false);
    let home = rect(&r, "Tab Home");
    let tabs_top = theme::SHELL_TOP_BAR_H;
    // the tab row starts under the top bar; its tabs are 29 high and end on the row's border line
    assert!(near(home.top(), tabs_top, 0.5), "{}: tabs start under the top bar ({})", r.what, home.top());
    assert!(near(home.height(), 29.0, 0.01), "h-[29px]");
    let rail = if r.app.shell6.rail_collapsed || r.app.shell6.rail_narrow { micro_parquet::shell6::RAIL_COLLAPSED_W } else { micro_parquet::shell6::RAIL_EXPANDED_W };
    assert!(near(home.left(), rail + 9.375, 0.6), "{}: px-3 from the rail ({})", r.what, home.left());
    // tabs: Home 45.1, Rows & Columns 96.6 in Chromium; a gap of 3.125 (gap-1)
    let rc = rect(&r, "Tab Rows & Columns");
    assert!(near(home.width(), 45.09, 2.0), "Home (semibold, active) {}", home.width());
    assert!(near(rc.width(), 96.61, 3.0), "Rows & Columns {}", rc.width());
    assert!(near(rc.left() - home.right(), 3.125, 0.01), "gap-1");
    // the action row: 38 high under the 30 high tab row; buttons 22.5 high, centred, 4.6875 apart
    let open = rect(&r, "Open\u{2026}");
    assert!(near(open.height(), 22.5, 0.01), "pv-btn-xs height {}", open.height());
    assert!(near(open.center().y, tabs_top + 30.0 + 37.0 / 2.0, 0.6), "{}: centred in the 38 px row ({})", r.what, open.center().y);
    assert!(near(open.left(), home.left(), 0.6), "px-3 like the tab row");
    assert!(near(open.width(), 51.63, 2.5), "Open… {}", open.width());
    let refresh = rect(&r, "\u{21bb} Refresh");
    assert!(near(refresh.left() - open.right(), 4.6875, 0.6), "gap-1.5: {}", refresh.left() - open.right());
    // the Steps & Column button ends px-3 from the right edge, 22.5 high, centred in the 29 px content
    let steps = rect(&r, "Steps & Column");
    assert!(near(steps.right(), 1229.0 - 9.375, 0.6), "{}", steps.right());
    assert!(near(steps.center().y, tabs_top + 14.5, 0.6), "{}", steps.center().y);
    let sources = rect(&r, "Sources");
    assert!(near(steps.left() - sources.right(), 6.25, 0.6), "gap-2");
}

#[test]
fn d1_every_tab_lays_out_without_overlap_and_holds_the_prototypes_items() {
    for (w, h) in [(1229.0, 820.0), (800.0, 560.0)] {
        let mut r = rig("d1_tabs", w, h, false);
        for tab in RibbonTab::all() {
            r.app.ws.ribbon.tab = tab;
            r.draw(2);
            let items = rb::items(tab);
            let labels: Vec<String> = items
                .iter()
                .filter_map(|i| match i {
                    rb::Item::Button { label, .. } | rb::Item::Menu { label, .. } | rb::Item::Check { label, .. } => Some(label.to_string()),
                    rb::Item::Round => Some(rb::ROUND_LABEL.to_string()),
                    rb::Item::Badge(t) => Some(t.to_string()),
                    rb::Item::GridZoom => Some(rb::GRID_ZOOM.to_string()),
                    rb::Item::Sep => None,
                })
                .collect();
            let drawn: Vec<(String, egui::Rect)> = r.app.ws.ribbon.rects.iter().filter(|(n, _)| labels.contains(n)).cloned().collect();
            assert_eq!(drawn.len(), labels.len(), "{} {}: every item is drawn", r.what, tab.label());
            for (i, (a, ra)) in drawn.iter().enumerate() {
                for (b, rb_) in drawn.iter().skip(i + 1) {
                    assert!(ra.right() <= rb_.left() + 0.01, "{} {}: '{a}' ends before '{b}' starts", r.what, tab.label());
                }
            }
        }
    }
}

#[test]
fn d1_analyse_is_there_in_microparquet_only() {
    let names: Vec<&str> = RibbonTab::all().iter().map(|t| t.label()).collect();
    assert_eq!(names.contains(&"Analyse"), cfg!(feature = "banking"));
    let r = rig("d1_analyse", 1229.0, 820.0, false);
    let found = r.app.ws.ribbon.rects.iter().any(|(n, _)| n == "Tab Analyse");
    assert_eq!(found, cfg!(feature = "banking"), "the Analyse tab is drawn in MicroParquet only");
}

#[test]
fn d1_clicking_a_tab_switches_and_a_menu_opens_under_its_button_then_closes_on_a_click_outside_or_esc() {
    let mut r = rig("d1_menu", 1229.0, 820.0, false);
    click(&mut r, "Tab Share");
    assert_eq!(r.app.ws.ribbon.tab, RibbonTab::Share);
    click(&mut r, "Macros \u{25be}");
    assert!(matches!(r.app.ws.ribbon.open, Some(Popup::Menu(_))), "the menu is open");
    let btn = rect(&r, "Macros \u{25be}");
    let pop = rect(&r, "Popup");
    assert!(near(pop.top(), btn.bottom() + 4.0, 0.6), "4 px under its button");
    assert!(near(pop.left(), btn.left(), 0.6), "at its button's left");
    assert!(near(pop.width(), 250.0, 1.0), "Macros is 250 wide: {}", pop.width());
    let row = rect(&r, "Save steps as a macro\u{2026}");
    assert!(near(row.height(), 26.625, 0.1), "menu rows are py-1.5 around 11.5 px text: {}", row.height());
    r.click_later(egui::pos2(600.0, 600.0));
    r.draw(2);
    assert_eq!(r.app.ws.ribbon.open, None, "a click outside closes it");
    click(&mut r, "Export tabs \u{25be}");
    assert!(r.app.ws.ribbon.open.is_some());
    r.input.events.push(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    r.draw(1);
    r.input.events.clear();
    r.draw(1);
    assert_eq!(r.app.ws.ribbon.open, None, "Esc closes it");
}

#[test]
fn d1_an_item_not_built_yet_does_nothing() {
    let mut r = rig("d1_later", 1229.0, 820.0, false);
    r.app.ws.ribbon.tab = RibbonTab::Transform;
    r.draw(2);
    let before = r.app.tabs[r.app.active_tab].steps.len();
    click(&mut r, "Unpivot");
    click(&mut r, "Fill Down");
    assert_eq!(r.app.tabs[r.app.active_tab].steps.len(), before, "no step was added");
    assert!(rb::later_labels().contains(&"Unpivot"));
}

#[test]
fn d1_round_menu_rounds_the_selected_column_with_one_undoable_step() {
    let mut r = rig("d1_round", 1229.0, 820.0, false);
    r.app.ws.ribbon.tab = RibbonTab::Transform;
    r.app.selected_column = Some("Rate_Pct".to_string());
    r.draw(2);
    click(&mut r, rb::ROUND_LABEL);
    assert_eq!(r.app.ws.ribbon.open, Some(Popup::Round));
    let btn = rect(&r, rb::ROUND_LABEL);
    let pop = rect(&r, "Popup");
    assert!(near(pop.width(), 260.0, 1.0) && near(pop.top(), btn.bottom() + 4.0, 0.6), "w-[260px], 4 px under the button: {pop:?}");
    // the mode rows are 40.75 high (Chromium)
    let up = rect(&r, "Round up");
    assert!(near(up.height(), 40.75, 0.6), "mode row {}", up.height());
    click(&mut r, "Round up");
    assert_eq!(r.app.ws.ribbon.round_mode, RoundMode::Up);
    r.app.ws.ribbon.round_places = 1;
    r.draw(1);
    click(&mut r, rb::ROUND_APPLY);
    assert_eq!(r.app.ws.ribbon.open, None, "Apply closes the menu");
    let tab = &r.app.tabs[r.app.active_tab];
    assert!(matches!(tab.steps.last(), Some(TransformStep::RoundColumn { column, mode: RoundMode::Up, places: 1 }) if column == "Rate_Pct"), "{:?}", tab.steps);
    let col = tab.cached_slice.column("Rate_Pct").expect("column").f64().expect("f64").into_no_null_iter().collect::<Vec<_>>();
    assert_eq!(col, vec![6.3, 9.5, 4.2, -2.4], "rounded up, away from zero, to 1 place");
    assert_eq!(tab.steps.last().map(|s| s.short_label()), Some("Round up Rate_Pct to 1 dp".to_string()));
    // one Undo takes it back
    r.app.run_command(&r.ctx.clone(), CommandId::Undo);
    r.draw(2);
    assert!(r.app.tabs[r.app.active_tab].steps.is_empty(), "undone");
}

#[test]
fn d1_round_and_text_to_number_say_plainly_when_the_column_does_not_fit() {
    let mut r = rig("d1_block", 1229.0, 820.0, false);
    r.app.selected_column = None;
    assert_eq!(r.app.column_step_block(CommandId::Round).as_deref(), Some(rb::ROUND_NO_COLUMN));
    r.app.selected_column = Some("Branch".to_string());
    assert!(r.app.column_step_block(CommandId::Round).is_some_and(|m| m.contains("not numbers")));
    r.app.selected_column = Some("Accounts".to_string());
    assert!(r.app.column_step_block(CommandId::Round).is_some_and(|m| m.contains("whole numbers")));
    r.app.selected_column = Some("Balance".to_string());
    assert!(r.app.column_step_block(CommandId::TextToNumber).is_some_and(|m| m.contains("not text")));
    // Text → number on a text column adds one Set to Number step
    r.app.selected_column = Some("Amount_Text".to_string());
    assert!(r.app.command_unavailable(CommandId::TextToNumber).is_none());
    r.app.ws.ribbon.tab = RibbonTab::Transform;
    r.draw(2);
    click(&mut r, "Text \u{2192} number");
    let tab = &r.app.tabs[r.app.active_tab];
    assert!(matches!(tab.steps.last(), Some(TransformStep::ConvertToNumber { columns }) if columns == &vec!["Amount_Text".to_string()]), "{:?}", tab.steps);
    // Round from Ctrl+K opens the Transform tab with the menu under its button
    r.app.ws.ribbon.tab = RibbonTab::Home;
    r.app.run_command(&r.ctx.clone(), CommandId::Round);
    r.draw(2);
    assert_eq!(r.app.ws.ribbon.tab, RibbonTab::Transform);
    assert_eq!(r.app.ws.ribbon.open, Some(Popup::Round));
    assert!(r.app.ws.ribbon.rects.iter().any(|(n, _)| n == "Popup"), "drawn under the button");
}

#[test]
fn d1_round_step_runs_in_the_engine_and_in_the_python_export() {
    let lf = deposits().lazy();
    let out = micro_parquet::round::apply_round(lf.clone(), "Balance", RoundMode::Nearest, 0).and_then(|l| Ok(l.collect()?)).expect("round");
    let v: Vec<f64> = out.column("Balance").expect("col").f64().expect("f64").into_no_null_iter().collect();
    assert_eq!(v, vec![12_500_000.0, 8_400_001.0, 3_100_000.0, 950_000.0], "half away from zero");
    // a whole-number column is left as it is; text is refused with a plain message
    let ints = micro_parquet::round::apply_round(lf.clone(), "Accounts", RoundMode::Up, 2).and_then(|l| Ok(l.collect()?)).expect("ints");
    assert_eq!(ints.column("Accounts").expect("col").dtype(), &DataType::Int64);
    let err = micro_parquet::round::apply_round(lf.clone(), "Branch", RoundMode::Up, 2).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(err.contains("not numbers"), "{err}");
    let err = micro_parquet::round::apply_round(lf, "Nope", RoundMode::Up, 2).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(err.contains("does not exist"), "{err}");
    let step = TransformStep::RoundColumn { column: "Balance".into(), mode: RoundMode::Down, places: 2 };
    let py = micro_parquet::macros::generate_python_polars_code(std::path::Path::new("x.parquet"), true, &IngestionConfig::default(), &[step.clone()], None).expect("python");
    assert!(py.contains("def _mp_round") && py.contains("_mp_round(v, \"down\", 2)"), "{py}");
    assert!(micro_parquet::macros::python_untranslated_steps(&[step.clone()]).is_empty(), "the Python export knows the step");
    // the step is saved and read back as itself
    let json = serde_json::to_string(&step).expect("json");
    let back: TransformStep = serde_json::from_str(&json).expect("read");
    assert!(matches!(back, TransformStep::RoundColumn { mode: RoundMode::Down, places: 2, .. }), "{json}");
}

#[test]
fn d1_the_data_page_has_no_old_toolbar_row() {
    let r = rig("d1_old", 1229.0, 820.0, false);
    assert!(r.app.panel_toolbar_items().is_none(), "the ribbon replaces the Data toolbar row");
    assert!(micro_parquet::workspace::shell_panel_bar(Panel6::Data).is_none());
}

#[test]
fn d1_write_shots() {
    if std::env::var("D1_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("D1_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-d1-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    let write = |r: &mut Rig, name: &str, dark: bool| {
        crate::ui::tests::settle(&mut r.app);
        let out = r.ctx.run(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("d1_{}_{name}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    };
    for dark in [false, true] {
        for tab in RibbonTab::all() {
            let mut app = test_app("d1_shot");
            app.use_shell6_rail = true;
            app.dark_mode = dark;
            let src = parquet_source(&app.paths.root_dir.clone(), "deposits", deposits());
            open_tab(&mut app, src, vec![]);
            app.activate_panel6(Panel6::Data);
            let (ctx, input) = screen(1.25, 1536.0 / 1.25, 820.0);
            theme::apply_ui_theme(&ctx, dark, 1.0);
            let mut r = Rig { app, ctx, input, what: "shot".into() };
            r.app.ws.ribbon.tab = tab;
            r.app.selected_column = Some("Rate_Pct".into());
            r.draw(3);
            let name = format!("Ribbon-{}", tab.label().replace(" & ", "-").replace(' ', "-"));
            write(&mut r, &name, dark);
            if tab == RibbonTab::Transform {
                r.app.ws.ribbon.open = Some(Popup::Round);
                r.draw(3);
                write(&mut r, "Ribbon-Round", dark);
            }
            if tab == RibbonTab::RowsColumns {
                r.app.ws.ribbon.open = Some(Popup::Menu(4));
                r.draw(3);
                write(&mut r, "Ribbon-Keep-remove-menu", dark);
            }
        }
    }
}
