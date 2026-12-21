//! v6 G2: SQL and Python steps read every table linked in the project's Model by its tab name; the step saves the names
//! and columns it read; a table that is gone, doubled, changed or read in a loop stops the step with a plain message.

use micro_parquet::linked_tables::{names_in_python, names_in_sql, resolve, StepTable};
use micro_parquet::model::{with_scope, ModelContext, ModelTab};
use micro_parquet::models::*;
use polars::prelude::*;
use std::path::PathBuf;
use std::sync::Arc;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_g2_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn parquet(dir: &PathBuf, name: &str, mut df: DataFrame) -> TabSource {
    let path = dir.join(format!("{name}.parquet"));
    ParquetWriter::new(std::fs::File::create(&path).unwrap()).finish(&mut df).unwrap();
    TabSource::SingleFile { path, is_parquet: true, config: IngestionConfig::default() }
}

fn accounts() -> DataFrame {
    df!("Brcode" => ["01", "02", "01", "03"], "Balance" => [100.0, 250.0, 50.0, 10.0]).unwrap()
}

fn branches() -> DataFrame {
    df!("Brcode" => ["01", "02", "03"], "Branch Name" => ["Motijheel", "Gulshan", "Sylhet"]).unwrap()
}

fn tab(key: &str, title: &str, source: TabSource, steps: Vec<TransformStep>) -> ModelTab {
    ModelTab { key: key.into(), title: title.into(), source, steps }
}

fn ctx(dir: &PathBuf, tables: Vec<ModelTab>) -> Option<Arc<ModelContext>> {
    Some(Arc::new(ModelContext { temp_dir: dir.clone(), tables, ..Default::default() }))
}

fn sql(query: &str, tables: Vec<StepTable>) -> TransformStep {
    TransformStep::SqlQuery { query: query.into(), tables }
}

fn run(steps: &[TransformStep]) -> anyhow::Result<DataFrame> {
    Ok(micro_parquet::engine::apply_steps_to(accounts().lazy(), steps)?.collect()?)
}

#[test]
fn g2_sql_joins_the_open_table_to_a_model_table_by_its_name_and_saves_the_names() {
    let d = tmp("join");
    let model = ctx(&d, vec![tab("t1", "Accounts", parquet(&d, "a", accounts()), vec![]), tab("t2", "Branch master", parquet(&d, "b", branches()), vec![])]);
    let q = "SELECT b.\"Branch Name\", SUM(s.Balance) AS Total FROM self s JOIN \"Branch master\" b ON s.Brcode = b.Brcode GROUP BY b.\"Branch Name\" ORDER BY Total DESC";
    let step = with_scope(model.clone(), || micro_parquet::sql_run::step_for(q)).unwrap();
    // the step keeps the name and the columns, never a file path
    let TransformStep::SqlQuery { tables, .. } = &step else { panic!() };
    assert_eq!(tables, &vec![StepTable { name: "Branch master".into(), columns: vec!["Brcode".into(), "Branch Name".into()] }]);
    let out = with_scope(model.clone(), || run(std::slice::from_ref(&step))).unwrap();
    assert_eq!(out.height(), 3);
    assert_eq!(out.column("Branch Name").unwrap().str().unwrap().get(0), Some("Gulshan"));
    assert_eq!(out.column("Total").unwrap().f64().unwrap().get(1), Some(150.0));
    // the written form keeps the tables and reads back the same step
    let text = micro_parquet::steps_lang::write_steps(std::slice::from_ref(&step));
    assert!(text.contains("tables = [") && text.contains("\"Branch master\""), "{text}");
    let back = micro_parquet::steps_lang::read_steps(&text).unwrap();
    assert!(matches!(back.as_slice(), [TransformStep::SqlQuery { query, tables: t }] if query == q && t == tables), "{text}");
    // a query on the open table alone saves no tables and still reads without a project
    let alone = with_scope(model, || micro_parquet::sql_run::step_for("SELECT * FROM self")).unwrap();
    assert!(matches!(&alone, TransformStep::SqlQuery { tables, .. } if tables.is_empty()));
    assert_eq!(run(&[sql("SELECT * FROM self", vec![])]).unwrap().height(), 4);
}

#[test]
fn g2_a_missing_changed_doubled_or_looping_table_stops_the_step_in_words() {
    let d = tmp("refuse");
    let saved = vec![StepTable { name: "Branch master".into(), columns: vec!["Brcode".into(), "Branch Name".into()] }];
    let step = sql("SELECT * FROM self JOIN \"Branch master\" USING (Brcode)", saved.clone());
    let err = |model: Option<Arc<ModelContext>>| format!("{:#}", with_scope(model, || run(std::slice::from_ref(&step))).err().expect("refused"));
    // outside a project
    assert!(err(None).contains("Open the project to run it"), "{}", err(None));
    // renamed or unlinked: never another table
    let e = err(ctx(&d, vec![tab("t2", "Branches", parquet(&d, "b", branches()), vec![])]));
    assert!(e.contains("there is no table called 'Branch master'") && e.contains("'Branches'"), "{e}");
    // next month's file lost a column the step saved
    let e = err(ctx(&d, vec![tab("t2", "Branch master", parquet(&d, "b2", branches().drop("Branch Name").unwrap()), vec![])]));
    assert!(e.contains("has changed since this step was saved") && e.contains("'Branch Name'"), "{e}");
    // two tabs with the name
    let b = parquet(&d, "b3", branches());
    let e = err(ctx(&d, vec![tab("t2", "Branch master", b.clone(), vec![]), tab("t3", "Branch master", b, vec![])]));
    assert!(e.contains("two tables of the model are called 'Branch master'"), "{e}");
    // a table that reads itself through its own SQL step
    let looped = vec![StepTable { name: "Loop".into(), columns: vec![] }];
    let me = tab("t9", "Loop", parquet(&d, "l", accounts()), vec![sql("SELECT * FROM \"Loop\"", looped.clone())]);
    let model = ctx(&d, vec![me]);
    let e = format!("{:#}", with_scope(model, || resolve(&looped, "SQL").map(|_| ())).err().expect("loop refused"));
    assert!(e.contains("reads itself"), "{e}");
    // a query naming a table the step did not save says how to read one
    let e = format!("{:#}", run(&[sql("SELECT * FROM \"Rates\"", vec![])]).err().expect("unknown"));
    assert!(e.contains("double quotes"), "{e}");
}

#[test]
fn g2_names_are_found_in_queries_and_scripts() {
    let d = tmp("names");
    let src = parquet(&d, "x", branches());
    let tables = vec![tab("a", "Branch master", src.clone(), vec![]), tab("b", "Rates", src.clone(), vec![]), tab("c", "Unused", src, vec![])];
    let q = "SELECT * FROM self JOIN \"Branch master\" USING (Brcode) JOIN Rates r ON 1=1 -- Unused\nWHERE x = 'Unused'";
    assert_eq!(names_in_sql(q, &tables), vec!["Branch master".to_string(), "Rates".to_string()]);
    let s = "b = pivotry.table(\"Branch master\")\nr = table( 'Rates' )\nme = pivotry.table()\nx = my_table('No')\nself_ = table('self')";
    assert_eq!(names_in_python(s), vec!["Branch master".to_string(), "Rates".to_string()]);
}

#[test]
fn g2_a_python_step_reads_a_model_table_by_name() {
    let ok = std::process::Command::new("python3").args(["-c", "import polars"]).output().map(|o| o.status.success()).unwrap_or(false);
    if !ok {
        eprintln!("no Python with Polars here: the real-Python part of this test is skipped");
        return;
    }
    let root = tmp("py");
    let script = "b = pivotry.table(\"Branch master\")\ndf = df.join(b, on='Brcode').group_by('Branch Name').agg(pl.col('Balance').sum()).sort('Branch Name')\n";
    let r = micro_parquet::python::runner::run_with(std::path::Path::new("python3"), &root, script, &accounts(), &[("Branch master".into(), branches())], micro_parquet::python::TIME_LIMIT, &|| false).unwrap();
    assert_eq!(r.table.height(), 3);
    assert_eq!(r.table.column("Branch Name").unwrap().str().unwrap().get(0), Some("Gulshan"));
    let e = micro_parquet::python::runner::run_with(std::path::Path::new("python3"), &root, "t = pivotry.table('Rates')", &accounts(), &[("Branch master".into(), branches())], micro_parquet::python::TIME_LIMIT, &|| false).unwrap_err();
    assert!(e.message.contains("There is no table called \"Rates\" here") && e.message.contains("\"Branch master\""), "{}", e.message);
}
