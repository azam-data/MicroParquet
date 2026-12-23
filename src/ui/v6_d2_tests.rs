//! v6 D2: "Treat as" and the Manage columns dialog (prototype `renderColumnsDialog`, `openSchemaDialog`).
//! `D2_WRITE_SHOTS=1` writes the pictures to `target/v6-d2-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::{click_text, Rig};
use crate::ui::tests::{open_tab, parquet_source, test_app};
use crate::ui::v6::manage_columns::{rename_problem, typed_renames, words};
use micro_parquet::commands::CommandId;
use micro_parquet::treat_as::TreatAs;
use polars::prelude::{NamedFrom, Series};

fn deposits() -> DataFrame {
    DataFrame::new(vec![
        Series::new("Branch".into(), &["Gulshan", "Motijheel"]).into(),
        Series::new("Balance".into(), &[12_500_000.25f64, 8_400_000.5]).into(),
        Series::new("Rate_Pct".into(), &[6.25f64, 9.5]).into(),
        Series::new("Account_ID".into(), &["A1", "A2"]).into(),
    ])
    .expect("frame")
}

fn rig(name: &str, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    let src = parquet_source(&app.paths.root_dir.clone(), "deposits", deposits());
    open_tab(&mut app, src, vec![]);
    app.activate_panel6(micro_parquet::shell6::Panel6::Data);
    let (ctx, input) = screen(1.0, 1229.0, 820.0);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut r = Rig { app, ctx, input, what: name.into() };
    r.draw(3);
    r
}

#[test]
fn d2_the_guess_follows_the_name_and_only_a_different_pick_is_stored() {
    assert_eq!(TreatAs::guess("Rate_Pct"), TreatAs::Rate);
    assert_eq!(TreatAs::guess("Account_ID"), TreatAs::Id);
    assert_eq!(TreatAs::guess("Balance"), TreatAs::Balance);
    assert_eq!(TreatAs::guess("Remarks"), TreatAs::Plain);
    assert_eq!(TreatAs::to_store(TreatAs::Rate, "Rate_Pct"), None, "the guess is not stored");
    assert_eq!(TreatAs::to_store(TreatAs::Plain, "Rate_Pct"), Some(TreatAs::Plain));
    assert_eq!(TreatAs::shown(Some(TreatAs::Id), "Balance"), TreatAs::Id);
    assert_eq!(TreatAs::shown(None, "Balance"), TreatAs::Balance);
}

#[test]
fn d2_each_reading_gives_the_summary_a_banker_expects() {
    use micro_parquet::models::SummaryAgg::{self, Count, Sum, WeightedAvg};
    assert_eq!(TreatAs::Balance.summary(None, "B").agg, Sum);
    assert_eq!(TreatAs::Plain.summary(None, "B").agg, Sum);
    assert_eq!(TreatAs::Id.summary(None, "A").agg, Count);
    // a rate is never added: weighted by the control column, or no summary without one (and never weighted by itself)
    let w = TreatAs::Rate.summary(Some("Balance"), "Rate");
    assert_eq!((w.agg, w.weight_col.as_deref()), (WeightedAvg, Some("Balance")));
    assert_eq!(TreatAs::Rate.summary(None, "Rate").agg, SummaryAgg::None);
    assert_eq!(TreatAs::Rate.summary(Some("Rate"), "Rate").agg, SummaryAgg::None);
}

#[test]
fn d2_treat_as_is_saved_with_the_schema_only_when_chosen() {
    let mut c = micro_parquet::models::ColumnSchemaConfig { name: "Rate".into(), ..Default::default() };
    assert!(!serde_json::to_string(&c).unwrap().contains("treat_as"), "no choice, nothing written");
    c.treat_as = Some(TreatAs::Id);
    let back: micro_parquet::models::ColumnSchemaConfig = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(back.treat_as, Some(TreatAs::Id));
}

#[test]
fn d2_renames_are_read_in_column_order_and_a_clash_is_refused_with_a_plain_message() {
    let spec = ColumnFormatSpec::default();
    let list = vec![("A".to_string(), true, spec), ("B".to_string(), true, spec), ("C".to_string(), false, spec)];
    let mut ren = HashMap::new();
    ren.insert("B".to_string(), " Bal ".to_string());
    ren.insert("C".to_string(), "Gone".to_string());
    ren.insert("A".to_string(), "  ".to_string());
    assert_eq!(typed_renames(&list, &ren), vec![("B".to_string(), "Bal".to_string())], "blank and dropped columns are left out");
    assert!(rename_problem(&list, &ren).is_none());
    ren.insert("A".to_string(), "Bal".to_string());
    assert!(rename_problem(&list, &ren).is_some_and(|m| m.contains("Bal")));
    // a dropped column does not clash
    ren.insert("A".to_string(), "Gone".to_string());
    assert!(rename_problem(&list, &ren).is_none());
}

#[test]
fn d2_manage_columns_shows_the_prototype_wording_and_apply_adds_the_selection_then_the_rename() {
    let mut r = rig("d2_apply", false);
    r.app.run_command(&r.ctx, CommandId::Columns);
    let p = r.draw(4);
    for t in [words::TITLE, words::KEEP_ALL, words::DROP_ALL, words::SORT, words::NOTE, "Rate_Pct", "ORDER", "DISPLAY FORMAT", "DECIMALS"] {
        assert!(p.boxes.iter().any(|(s, _)| s.contains(t)), "'{t}' is in the dialog");
    }
    assert!(p.boxes.iter().any(|(s, _)| s.contains("4 of 4 kept")), "the subtitle counts the kept columns");
    // drop Branch, rename Balance, then Apply
    r.app.columns.list.iter_mut().find(|x| x.0 == "Branch").unwrap().1 = false;
    r.app.columns.renames.insert("Balance".into(), "Closing balance".into());
    let p = r.draw(2);
    let steps_before = r.app.tabs[r.app.active_tab].steps.len();
    click_text(&mut r, &p, words::APPLY, egui::Rect::ZERO);
    r.draw(4);
    let steps = &r.app.tabs[r.app.active_tab].steps;
    assert_eq!(steps.len(), steps_before + 2, "the selection and one rename");
    assert!(matches!(&steps[steps_before], TransformStep::SelectAndReorderColumns { cols } if !cols.contains(&"Branch".to_string()) && cols.len() == 3));
    assert!(matches!(&steps[steps_before + 1], TransformStep::RenameColumn { old_name, new_name } if old_name == "Balance" && new_name == "Closing balance"));
    assert_eq!(r.app.active_tool, ActiveToolModal::None, "the dialog closes");
}

#[test]
fn d2_two_columns_with_one_name_cannot_be_applied() {
    let mut r = rig("d2_clash", false);
    r.app.run_command(&r.ctx, CommandId::Columns);
    r.draw(3);
    r.app.columns.renames.insert("Balance".into(), "Branch".into());
    let p = r.draw(2);
    let n = r.app.tabs[r.app.active_tab].steps.len();
    click_text(&mut r, &p, words::APPLY, egui::Rect::ZERO);
    r.draw(3);
    assert_eq!(r.app.tabs[r.app.active_tab].steps.len(), n, "nothing was added");
    assert_eq!(r.app.active_tool, ActiveToolModal::ManageColumns, "the dialog stays open");
}

#[test]
fn d2_write_shots() {
    if std::env::var("D2_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("D2_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-d2-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        for (name, schema) in [("Columns-manage", false), ("Columns-types", true)] {
            let mut r = rig("d2_shot", dark);
            if schema {
                r.app.open_schema_modal_for_active_tab();
            } else {
                r.app.run_command(&r.ctx, CommandId::Columns);
            }
            r.draw(4);
            crate::ui::tests::settle(&mut r.app);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("d2_{}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        }
    }
}
