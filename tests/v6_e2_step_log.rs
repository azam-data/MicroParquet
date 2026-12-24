//! v6 E2: recipe files (the step language replaces the JSON macros), the step log as text, the audit CSV, Check and
//! Replay that stop at the first step that cannot run, and the batch converter running a recipe on every file.

use micro_parquet::change::LogLine;
use micro_parquet::models::*;
use micro_parquet::steps_lang::log::*;
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mp_e2_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn csv(d: &std::path::Path, name: &str) -> PathBuf {
    let p = d.join(name);
    std::fs::write(&p, "Branch,Balance\nDHK,100.5\nSYL,200.25\nCTG,300\n").unwrap();
    p
}

fn recipe() -> MacroRecipe {
    let mut cfg = IngestionConfig::default();
    cfg.columns.push(ColumnSchemaConfig { name: "Balance".into(), dtype: ColDataType::Float64, ..Default::default() });
    let mut summary = std::collections::HashMap::new();
    summary.insert("Balance".to_string(), SummarySpec { agg: SummaryAgg::Sum, weight_col: None });
    MacroRecipe {
        name: "Monthly \"clean\"".into(),
        description: "two\nlines".into(),
        created_at: "2026-12-21 10:00".into(),
        enforce_balance_control: true,
        control_column: Some("Balance".into()),
        optional_ingestion_schema: Some(cfg),
        steps: vec![
            TransformStep::FilterRows { column: "Branch".into(), operator: FilterOp::NotEq, value: "SYL".into(), keep_matching: true },
            TransformStep::RenameColumn { old_name: "Branch".into(), new_name: "Brancd".into() },
        ],
        summary,
    }
}

fn line(page: &str, change: &str) -> LogLine {
    LogLine { page: page.into(), at: "2026-12-21 10:00:00".into(), who: "azam".into(), change: change.into() }
}

#[test]
fn e2_a_recipe_file_reads_back_exactly_and_old_or_other_formats_are_refused() {
    let r = recipe();
    let text = write_recipe(&r);
    assert!(text.contains(&format!("Data.Table(\"Monthly \\\"clean\\\"\", format = {}", micro_parquet::project::PROJECT_VERSION)), "{text}");
    let back = read_recipe(&text).expect("reads");
    assert_eq!(serde_json::to_value(&back).unwrap(), serde_json::to_value(&r).unwrap());
    assert_eq!(write_recipe(&back), text, "written twice the same");
    // a bare table keeps only its name
    assert_eq!(write_header(&bare_recipe("T", vec![]), false), "Data.Table(\"T\")");
    // no format, an older one, a newer one
    let f = format!("format = {}", micro_parquet::project::PROJECT_VERSION);
    let older = read_recipe(&text.replace(&format!("{f}, "), "")).unwrap_err();
    assert!(format!("{older:#}").contains(&micro_parquet::project::older_format_message()), "{older:#}");
    let newer = read_recipe(&text.replace(&f, "format = 999")).unwrap_err();
    assert!(format!("{newer:#}").contains("newer"), "{newer:#}");
    // two tables are not one recipe; no table is no recipe
    let two = format!("{text}{}", write_section(&bare_recipe("B", vec![]), true));
    assert!(format!("{:#}", read_recipe(&two).unwrap_err()).contains("2 tables"));
    assert!(format!("{:#}", read_recipe("// only a note\n").unwrap_err()).contains("no Data.Table"));
    // a JSON macro file is refused in plain words
    let d = dir("json");
    let p = d.join("old.pivlog");
    std::fs::write(&p, serde_json::to_string(&r).unwrap()).unwrap();
    assert!(format!("{:#}", load_recipe_file(&p).unwrap_err()).contains("older version (JSON)"));
    save_recipe_file(&r, &p).unwrap();
    assert_eq!(serde_json::to_value(load_recipe_file(&p).unwrap()).unwrap(), serde_json::to_value(&r).unwrap());
}

#[test]
fn e2_sections_name_their_table_and_mistakes_name_their_line() {
    let s = read_sections("// note\nData.Table(\"A\")\nTable.RenameColumn(Prev, \"x\", \"y\")\n\nData.Table(\"B\")\n", false).unwrap();
    assert_eq!(s.len(), 2);
    assert_eq!((s[0].recipe.name.as_str(), s[0].line, s[0].step_lines.clone(), s[0].has_recipe_fields), ("A", 2, vec![3], false));
    assert!(s[1].recipe.steps.is_empty());
    let e = read_sections("Table.RenameColumn(Prev, \"x\", \"y\")", false).unwrap_err();
    assert!(format!("{e:#}").starts_with("Line 1: a step must come after a Data.Table"), "{e:#}");
    let e = read_sections("Data.Table(\"A\", colour = \"red\")", false).unwrap_err();
    assert!(format!("{e:#}").contains("Line 1: Data.Table has no argument colour"), "{e:#}");
    let e = read_sections("\n\nData.Table(Balance)", false).unwrap_err();
    assert!(format!("{e:#}").contains("Line 3"), "{e:#}");
    assert!(read_sections("Data.Table(\"A\", control_column = \"Balance\")", false).unwrap()[0].has_recipe_fields);
}

#[test]
fn e2_the_log_text_pages_and_audit_csv() {
    let lines = vec![line("Data", "Add step: Filter (table 'A')"), line("Model", "Add link, \"A\" to \"B\""), line("Home", "Set units to Crore")];
    let tables = vec![bare_recipe("A", vec![TransformStep::RenameColumn { old_name: "x".into(), new_name: "y".into() }])];
    let all = write_log(&tables, &[], &lines, None, false);
    assert!(all.contains("Data.Table(\"A\")\nTable.RenameColumn(Prev, \"x\", \"y\")\n"), "{all}");
    assert!(all.contains("// #2 · Model · 2026-12-21 10:00:00 · azam\n// Add link"), "{all}");
    // the notes are never run: the text reads back to the tables
    let back = read_sections(&all, false).unwrap();
    assert_eq!(back.len(), 1);
    assert_eq!(serde_json::to_value(&back[0].recipe.steps).unwrap(), serde_json::to_value(&tables[0].steps).unwrap());
    let model = write_log(&tables, &[], &lines, Some("Model"), false);
    assert!(!model.contains("Data.Table") && model.contains("// #2 · Model") && !model.contains("#1"), "{model}");
    assert!(write_log(&tables, &[], &lines, None, true).contains("Data.Table(\"A\", format = "));
    let counts = page_counts(&lines);
    assert_eq!(counts[0], ("All".to_string(), 3));
    assert_eq!(counts.iter().find(|(p, _)| p == "Model").map(|c| c.1), Some(1));
    assert_eq!(counts.iter().find(|(p, _)| p == "Report").map(|c| c.1), Some(0), "every prototype page is listed");
    assert_eq!(counts.last(), Some(&("Home".to_string(), 1)), "another page with changes comes last");
    let csv = audit_csv(&lines);
    assert_eq!(csv.lines().next(), Some("No,Page,When,Who,Step"));
    assert_eq!(csv.lines().nth(2), Some("2,Model,2026-12-21 10:00:00,azam,\"Add link, \"\"A\"\" to \"\"B\"\"\""));
}

#[test]
fn e2_replay_stops_at_the_first_step_that_cannot_run_and_names_it() {
    let d = dir("replay");
    let file = csv(&d, "next.csv");
    let r = recipe();
    let ok = micro_parquet::step_replay::check_replay(&file, None, &r.steps, &[2, 3], &d).unwrap();
    assert!(ok.is_ok(), "{ok:?}");
    let mut bad = r.steps.clone();
    bad.insert(1, TransformStep::RenameColumn { old_name: "Missing".into(), new_name: "X".into() });
    let stop = micro_parquet::step_replay::check_replay(&file, None, &bad, &[2, 3, 4], &d).unwrap().unwrap_err();
    assert_eq!((stop.step, stop.line, stop.command.as_str()), (2, 3, "Table.RenameColumn"));
    assert!(stop.text().starts_with("Stopped at step 2 (line 3, Table.RenameColumn): ") && stop.text().contains("Missing"), "{}", stop.text());
    assert!(micro_parquet::step_replay::replay_source(&d.join("x.xlsx"), None).is_err(), "CSV or Parquet only");
}

#[test]
fn e2_the_batch_converter_runs_a_recipe_on_every_file() {
    let d = dir("batch");
    let (input, output) = (d.join("in"), d.join("out"));
    std::fs::create_dir_all(&input).unwrap();
    csv(&input, "a.csv");
    let run = |r: &MacroRecipe, out: &std::path::Path| {
        micro_parquet::batch::run_folder_mirror_batch_ctx(&input, out, BatchDirection::CsvToParquet, BatchSchemaStrategy::SmartSafeAutoDetect, None, ParquetDialect::ArchiveZstd, false, &d, true, Some(r), &micro_parquet::jobs::JobCtx::inert()).unwrap()
    };
    let rep = run(&recipe(), &output);
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    let row = rep.log.iter().find(|l| l.file.ends_with("a.csv")).expect("logged");
    assert_eq!(row.rows, Some(2), "the filter ran: SYL is gone");
    assert_eq!(row.status, "OK", "the file's lines are compared with the rows read, before the steps: {row:?}");
    // a step that cannot run stops that file, names the step, and writes nothing for it
    let mut bad = recipe();
    bad.steps.insert(0, TransformStep::RenameColumn { old_name: "Missing".into(), new_name: "X".into() });
    let out2 = d.join("out2");
    let rep = run(&bad, &out2);
    assert_eq!(rep.errors.len(), 1, "{:?}", rep.errors);
    assert!(rep.errors[0].contains("Stopped at step 1 (Table.RenameColumn)"), "{}", rep.errors[0]);
    assert!(!out2.join("a.parquet").exists());
}
