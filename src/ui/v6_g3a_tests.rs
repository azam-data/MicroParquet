//! v6 G3a: the step log editor shows the Model and Measures pages as commands, and Apply changes makes them match the
//! lines (one undoable change per page, with its log line). The ribbon's Trim & Clean, UPPERCASE and Check total add their
//! steps. `G3A_WRITE_SHOTS=1` writes the picture to `target/v6-g3a-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::step_editor::Pane;
use crate::ui::v6::words::steplog as w;
use crate::ui::v6_e2_tests::{rect_of, rig};
use crate::ui::v6_e4_tests::{pane, press, set_text};
use micro_parquet::commands::CommandId;
use polars::prelude::{NamedFrom, Series};

pub(crate) fn pump(r: &mut Rig, what: &str, done: &dyn Fn(&Rig) -> bool) {
    for _ in 0..600 {
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
        r.draw(1);
        if done(r) && !r.app.jobs.any_busy() {
            r.draw(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("{}: '{what}' timed out (status: {})", r.what, r.app.status_message);
}

/// The step editor's rig (table "Loans") with a "Branch master" table open, no links, and the editor on `page`.
pub(crate) fn pages_rig(name: &str, dark: bool, page: &str) -> Rig {
    let mut r = rig(name, dark);
    r.app.shell6.step_editor = None;
    r.draw(2);
    let master = DataFrame::new(vec![Series::new("Branch".into(), &["Gulshan", "Motijheel", "Agrabad"]), Series::new("Region".into(), &["Dhaka", "Dhaka", "Chattogram"])]).expect("frame");
    let src = crate::ui::tests::parquet_source(&r.app.paths.root_dir.clone(), "master", master);
    r.app.create_tab_from_source("Branch master".into(), src, Vec::new(), std::collections::HashMap::new());
    pump(&mut r, "the master opens", &|r| r.app.tabs.len() == 2 && r.app.tabs[1].cached_slice.height() == 3);
    r.app.project.active = true;
    r.app.active_tab = 0;
    r.app.run_command(&r.ctx, CommandId::StepEditor);
    r.draw(4);
    let p = rect_of(&r, &format!("page:{page}")).center();
    r.click(p);
    r.draw(3);
    r
}

const LINK: &str = "Model.Link(\"Loans\", \"Branch master\", keys = [{data = \"Branch\", lookup = \"Branch\"}])\nModel.AsOf(\"31/12/2026\")\n";

#[test]
fn g3a_the_editor_writes_the_model_as_commands_and_apply_makes_the_model_match() {
    let mut r = pages_rig("g3a_model", false, "Model");
    let ed = r.app.shell6.step_editor.as_ref().expect("open");
    assert!(ed.text.starts_with("// The Model page as it is now. Apply changes makes the page match these lines.\nModel.AsOf(\"latest\")\n"), "{}", ed.text);
    set_text(&mut r, LINK);
    press(&mut r, w::CHECK);
    assert!(matches!(pane(&r), Pane::Message { ok: true, ref text } if text.contains("Model: 1 link(s), as-of 2026-12-31")), "{:?}", pane(&r));
    // a Measures command on the Model page is refused: a page is only changed from a view that shows it
    set_text(&mut r, &format!("{LINK}Measure.Delete(\"X\")\n"));
    press(&mut r, w::CHECK);
    assert!(matches!(pane(&r), Pane::Message { ok: false, ref text } if text.contains("Line 3: Measure.Delete is a command of the Measures page")), "{:?}", pane(&r));
    // a key column the lookup does not have is refused as the Edit Relationship dialog refuses it
    set_text(&mut r, &LINK.replace("lookup = \"Branch\"", "lookup = \"Nope\""));
    press(&mut r, w::CHECK);
    assert!(matches!(pane(&r), Pane::Message { ok: false, ref text } if text.starts_with("Link Loans to Branch master:")), "{:?}", pane(&r));
    set_text(&mut r, LINK);
    let n = r.app.project.step_log.len();
    press(&mut r, w::APPLY);
    let links = &r.app.project.model.links;
    assert_eq!(links.len(), 1);
    assert_eq!((r.app.model_tab_title(&links[0].data_tab), r.app.model_tab_title(&links[0].lookup_tab)), ("Loans".to_string(), "Branch master".to_string()));
    assert_eq!(r.app.project.model.as_of, micro_parquet::model::AsOf::Date("2026-12-31".into()));
    assert_eq!(r.app.project.step_log.len(), n + 1);
    assert_eq!(r.app.project.step_log[n].change, "Change the model in the step log editor");
    r.app.undo_across_panels();
    assert!(r.app.project.model.links.is_empty() && r.app.project.model.as_of == micro_parquet::model::AsOf::Latest, "one Undo takes the change back");
}

#[test]
fn g3a_apply_adds_edits_and_refuses_measures_as_the_measures_page_does() {
    let mut r = pages_rig("g3a_measures", false, "Measures");
    set_text(&mut r, "Measure.Add(\"Total\", \"SUM(Loans[Balance])\", kind = \"Stock\", format = \"Currency\")\nMeasure.Add(\"Twice\", \"[Total] * 2\")\n");
    press(&mut r, w::APPLY);
    let f = &r.app.project.model.formula_measures;
    assert_eq!(f.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Total", "Twice"], "{}", r.app.status_message);
    assert_eq!(f[0].meta.kind, micro_parquet::measures::MeasureKind::Stock);
    assert_eq!(r.app.project.step_log.last().map(|l| l.change.as_str()), Some("Change the measures in the step log editor"));
    // the editor writes them back as they are
    r.app.run_command(&r.ctx, CommandId::StepEditor);
    r.draw(3);
    let p = rect_of(&r, "page:Measures").center();
    r.click(p);
    r.draw(3);
    let text = r.app.shell6.step_editor.as_ref().expect("open").text.clone();
    assert!(text.contains("Measure.Add(\"Total\", \"SUM(Loans[Balance])\", kind = \"Stock\", format = \"Currency\")\nMeasure.Add(\"Twice\", \"[Total] * 2\")\n"), "{text}");
    // a formula that uses a measure that is not there is refused, and nothing changes
    set_text(&mut r, &text.replace("[Total] * 2", "[Nope] * 2"));
    press(&mut r, w::APPLY);
    assert!(matches!(pane(&r), Pane::Message { ok: false, ref text } if text.contains("[Twice] uses [Nope], and there is no measure by that name")), "{:?}", pane(&r));
    assert_eq!(r.app.project.model.formula_measures[1].formula, "[Total] * 2");
}

#[test]
fn g3a_trim_uppercase_and_check_total_add_their_steps_on_the_selected_column() {
    let mut r = pages_rig("g3a_ribbon", false, "All");
    r.app.shell6.step_editor = None;
    r.draw(2);
    let n = r.app.tabs[0].steps.len();
    r.app.selected_column = Some("Branch".into());
    r.app.run_command(&r.ctx, CommandId::TrimClean);
    r.app.run_command(&r.ctx, CommandId::Uppercase);
    assert!(matches!(&r.app.tabs[0].steps[n], TransformStep::TrimText { columns } if columns == &["Branch"]));
    assert!(matches!(&r.app.tabs[0].steps[n + 1], TransformStep::ChangeCase { columns, case: micro_parquet::text_steps::TextCase::Upper } if columns == &["Branch"]));
    pump(&mut r, "the table is made again", &|r| r.app.tabs[0].cached_slice.column("Branch").is_ok_and(|c| c.str().is_ok_and(|s| s.get(0) == Some("GULSHAN"))));
    r.app.selected_column = Some("Branch".into());
    r.app.run_command(&r.ctx, CommandId::CheckTotal);
    assert!(r.app.status_message.contains("not numbers"), "{}", r.app.status_message);
    // Check total takes the engine's total of every row after the steps (Round to 2 dp: .26 + .50 + .13)
    r.app.selected_column = Some("Balance".into());
    let steps = r.app.tabs[0].steps.len();
    for _ in 0..200 {
        r.app.run_command(&r.ctx, CommandId::CheckTotal);
        if r.app.tabs[0].steps.len() > steps {
            break;
        }
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
        r.draw(1);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    match r.app.tabs[0].steps.last() {
        Some(TransformStep::CheckTotal { column, expected, .. }) => assert_eq!((column.as_str(), (*expected * 100.0).round() / 100.0), ("Balance", 24_000_000.89)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn g3a_write_shots() {
    if std::env::var("G3A_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("G3A_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-g3a-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        let mut r = pages_rig("g3a_shot", dark, "Model");
        set_text(&mut r, LINK);
        press(&mut r, w::APPLY);
        r.app.run_command(&r.ctx, CommandId::StepEditor);
        r.draw(3);
        let p = rect_of(&r, "page:Model").center();
        r.click(p);
        for _ in 0..20 {
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.1);
            r.draw(1);
        }
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("g3a_{}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("StepLog-Model{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}
