//! v6 P5: a project that holds Python scripts not allowed on this PC before is not opened until the person answers; nothing
//! of the current work is closed meanwhile. P6: the editor's Python help has the helpers, the snippets and the offline steps.

use crate::ui::prelude::*;
use crate::ui::tests::{open_tab, parquet_source, settle, test_app};
use crate::ui::v6::python_help::words as h;
use micro_parquet::python::gate;
use polars::prelude::{DataFrame, NamedFrom, Series};

#[test]
fn p5_a_project_with_unknown_python_waits_for_the_answer_and_an_allowed_one_opens() {
    let dir = std::env::temp_dir().join(format!("p5-ui-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    micro_parquet::paths::set_data_dir_override(Some(dir.clone()));
    let mut app = test_app("p5_ask");
    let df = DataFrame::new(vec![Series::new("Branch".into(), &["DHK", "CTG"]).into(), Series::new("Balance".into(), &[1.0f64, 2.0]).into()]).expect("frame");
    let src = parquet_source(&app.paths.root_dir.clone(), "loans", df);
    open_tab(&mut app, src, vec![]);
    let pfile = app.paths.root_dir.join("Py.mpproj");
    app.project.test_pick = Some(pfile.clone());
    app.project_save_as(None);
    let start = std::time::Instant::now();
    while app.project.saving && start.elapsed() < std::time::Duration::from_secs(60) {
        settle(&mut app);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let mut project = micro_parquet::project::load_project(&pfile).expect("the project reads");
    project.tabs[0].steps.push(TransformStep::PythonScript { script: "pivotry.output(df)".into(), tables: vec![] });
    let draft = |project: micro_parquet::project::Project| crate::ui::project::SourcesDraft { project, path: pfile.clone(), relinks: Default::default(), rows: vec![], note: String::new(), data: None };

    // unknown scripts: asked, and the open tab stays
    app.project_open_or_ask(draft(project.clone()));
    let (_, count, fp) = app.project.python_ask.take().expect("the question is waiting");
    assert_eq!(count, 1);
    assert_eq!(app.tabs.len(), 1, "nothing is closed before the answer");
    assert!(app.project.opening.is_none());

    // allowed before: it opens with no question, Python on
    gate::remember(&fp);
    app.project_open_or_ask(draft(project));
    assert!(app.project.python_ask.is_none());
    assert!(app.project.opening.is_some(), "the project is opening");
    assert!(!gate::is_off());
    micro_parquet::paths::set_data_dir_override(None);
}

#[test]
fn p6_the_help_names_every_helper_and_the_offline_steps() {
    let names: Vec<&str> = h::HELPERS.iter().map(|(n, _)| *n).collect();
    for want in ["pivotry.table()", "pivotry.output(df)", "pivotry.show(fig)"] {
        assert!(names.contains(&want), "{want} is in the help");
    }
    assert!(h::LIBS.iter().any(|l| l.contains("pip download")) && h::LIBS.iter().any(|l| l.contains("Add from folder")));
}

#[test]
fn p5_a_recipe_with_unknown_python_is_not_used_and_an_allowed_or_python_free_one_is() {
    let dir = std::env::temp_dir().join(format!("p5-rec-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    micro_parquet::paths::set_data_dir_override(Some(dir));
    let mut app = test_app("p5_recipe");
    let py = vec![TransformStep::PythonScript { script: "pivotry.output(df)".into(), tables: vec![] }];
    assert!(!app.recipe_python_allowed("Month end", &py), "unknown Python: not used");
    assert!(app.status_message.contains("Month end") && app.status_message.contains("not allowed"));
    let (_, fp) = gate::needs_asking_steps(&py).expect("asks");
    gate::remember(&fp);
    assert!(app.recipe_python_allowed("Month end", &py), "allowed before: used");
    assert!(app.recipe_python_allowed("Plain", &[]), "no Python: never asked");
    micro_parquet::paths::set_data_dir_override(None);
}
