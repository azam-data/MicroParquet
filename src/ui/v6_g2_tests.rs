//! v6 G2: the SQL editor reads a table linked in the Model by its tab name, lists it under Tables and columns, offers a
//! snippet for it, and Save as Step keeps the table's name and columns. `G2_WRITE_SHOTS=1` writes the picture to
//! `target/v6-g2-shots/<edition>/`.

use crate::ui::prelude::*;
use polars::prelude::{NamedFrom, Series};
use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::step_editor::Pane;
use crate::ui::v6::words::sqleditor as w;
use crate::ui::v6_e2_tests::rig;
use crate::ui::v6_e4_tests::{pane, press, set_text};
use micro_parquet::commands::CommandId;
use micro_parquet::model::{KeyPair, Link};

fn pump(r: &mut Rig, what: &str, done: &dyn Fn(&Rig) -> bool) {
    for _ in 0..600 {
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
        r.draw(1);
        if done(r) && !r.app.jobs.any_busy() {
            r.draw(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("{}: '{what}' timed out (status: {}; issues {:?})", r.what, r.app.status_message, r.app.tabs[0].issues);
}

/// The step editor's rig (table "Loans" with Branch and Balance) with a "Branch master" table linked in the Model and
/// the SQL editor open on Loans.
fn linked_sql_rig(name: &str, dark: bool) -> Rig {
    let mut r = rig(name, dark);
    r.app.shell6.step_editor = None;
    r.draw(2);
    let master = DataFrame::new(vec![Series::new("Branch".into(), &["Gulshan", "Motijheel", "Agrabad"]).into(), Series::new("Region".into(), &["Dhaka", "Dhaka", "Chattogram"]).into()]).expect("frame");
    let src = crate::ui::tests::parquet_source(&r.app.paths.root_dir.clone(), "master", master);
    r.app.create_tab_from_source("Branch master".into(), src, Vec::new(), std::collections::HashMap::new());
    pump(&mut r, "the master opens", &|r| r.app.tabs.len() == 2 && r.app.tabs[1].cached_slice.height() == 3);
    r.app.project.active = true;
    let keys: Vec<String> = r.app.tabs.iter().map(|t| t.id).collect::<Vec<_>>().into_iter().map(|id| r.app.model_ensure_key(id)).collect();
    r.app.project.model.links = vec![Link { data_tab: keys[0].clone(), lookup_tab: keys[1].clone(), keys: vec![KeyPair { data: "Branch".into(), lookup: "Branch".into() }], unmatched_value: None }];
    pump(&mut r, "the key check", &|r| r.app.project.model_ui.scope.as_ref().is_some_and(|s| s.tables.len() == 2));
    r.app.active_tab = 0;
    r.draw(2);
    r.app.run_command(&r.ctx, CommandId::SqlEditor);
    r.draw(4);
    r
}

const JOIN: &str = "SELECT m.Region, ROUND(SUM(s.Balance), 2) AS Total\nFROM self s\nJOIN \"Branch master\" m ON s.Branch = m.Branch\nGROUP BY m.Region\nORDER BY Total DESC;";

#[test]
fn g2_the_sql_editor_reads_a_linked_table_by_name_and_the_step_keeps_its_name() {
    let mut r = linked_sql_rig("g2_sql", false);
    let others = r.app.linked_tables_for_editor();
    assert_eq!(others.iter().map(|t| (t.title.as_str(), t.columns.join(","))).collect::<Vec<_>>(), vec![("Branch master", "Branch,Region".to_string())]);
    let ed = r.app.shell6.step_editor.as_ref().expect("open");
    assert!(ed.snippets.iter().any(|s| s.0 == w::read_linked("Branch master") && s.1 == "SELECT * FROM \"Branch master\" LIMIT 100;"), "{:?}", ed.snippets);
    assert!(matches!(&ed.pane, Pane::Ready(s) if s.contains("by its tab name when it is linked")), "{:?}", ed.pane);
    set_text(&mut r, JOIN);
    press(&mut r, w::RUN);
    match pane(&r) {
        Pane::Sql(p) => {
            assert_eq!(p.columns, ["Region", "Total"]);
            assert_eq!((p.rows[0][0].as_str(), p.rows[1][0].as_str()), ("Dhaka", "Chattogram"));
            assert!(p.rows[0][1].starts_with("20,900,000.7"), "{}", p.rows[0][1]);
        }
        other => panic!("{other:?}"),
    }
    let steps = r.app.tabs[0].steps.len();
    press(&mut r, w::SAVE_STEP);
    pump(&mut r, "the step is added", &|r| r.app.tabs[0].steps.len() == steps + 1);
    match r.app.tabs[0].steps.last() {
        Some(TransformStep::SqlQuery { tables, .. }) => {
            assert_eq!(tables.len(), 1);
            assert_eq!((tables[0].name.as_str(), tables[0].columns.clone()), ("Branch master", vec!["Branch".to_string(), "Region".to_string()]));
        }
        other => panic!("{other:?}"),
    }
    pump(&mut r, "the table is made again", &|r| r.app.tabs[0].cached_slice.height() == 2);
    // renaming the linked tab stops the step in words; it never reads another table
    r.app.tabs[1].title = "Branches".into();
    pump(&mut r, "the step stops", &|r| r.app.tabs[0].issues.iter().any(|i| i.reason.contains("no table called 'Branch master'")));
}

#[test]
fn g2_write_shots() {
    if std::env::var("G2_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("G2_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-g2-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for dark in [false, true] {
        let mut r = linked_sql_rig("g2_shot", dark);
        set_text(&mut r, JOIN);
        press(&mut r, w::RUN);
        for _ in 0..20 {
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.1);
            r.draw(1);
        }
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("g2_{}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("SqlEditor-linked{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    }
}
