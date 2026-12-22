//! v6 G4b: SQL aliases (`FROM x AS b` then `b.`) and the real Polars methods after `df.`, `pl.` and an expression.

use micro_parquet::steps_lang::complete_code::{complete_code, Lang};
use micro_parquet::steps_lang::polars_names::{DATAFRAME_NAMES, EXPR_NAMES, PL_NAMES, POLARS_VERSION};

fn tables(python: bool) -> Vec<(String, Vec<String>)> {
    let linked = if python { "pivotry.table(\"Branch List\")" } else { "\"Branch List\"" };
    vec![
        (if python { "df" } else { "self" }.to_string(), vec!["Balance".to_string(), "Int Rate".to_string()]),
        (linked.to_string(), vec!["Region".to_string(), "Rank".to_string()]),
    ]
}

fn at_end(lang: Lang, text: &str) -> Option<Vec<String>> {
    complete_code(lang, text, text.chars().count(), &tables(lang == Lang::Python)).map(|c| c.items)
}

/// The cursor sits where `|` is (the text may go on after it).
fn at_bar(lang: Lang, text: &str) -> Option<Vec<String>> {
    let cur = text.find('|').expect("bar");
    let clean = text.replace('|', "");
    complete_code(lang, &clean, clean[..cur].chars().count(), &tables(lang == Lang::Python)).map(|c| c.items)
}

#[test]
fn g4b_sql_alias_gives_that_tables_columns() {
    assert_eq!(at_bar(Lang::Sql, "SELECT b.Ba| FROM self AS b").expect("as"), vec!["Balance".to_string()]);
    assert_eq!(at_end(Lang::Sql, "SELECT * FROM self b WHERE b.In").expect("no as"), vec!["\"Int Rate\"".to_string()]);
    let join = "SELECT a.Ba, c.Re| FROM self AS a JOIN \"Branch List\" AS c ON a.x = c.x";
    assert_eq!(at_bar(Lang::Sql, join).expect("later alias"), vec!["Region".to_string()]);
    // alias typed in lower case, written in capitals
    assert_eq!(at_bar(Lang::Sql, "SELECT B.Ba| FROM self AS b").expect("case"), vec!["Balance".to_string()]);
}

#[test]
fn g4b_sql_alias_unclear_offers_nothing() {
    // one alias for two tables
    assert!(at_bar(Lang::Sql, "SELECT b.Ba| FROM self AS b JOIN \"Branch List\" AS b ON 1=1").is_none());
    // a keyword after the table is not an alias, so `where.` means no table
    assert!(at_bar(Lang::Sql, "SELECT z.Ba| FROM self WHERE 1=1").is_none());
    // an alias of a table that is not open
    assert!(at_bar(Lang::Sql, "SELECT q.Ba| FROM missing AS q").is_none());
    // an alias in a note does not count
    assert!(at_end(Lang::Sql, "-- FROM self AS b\nSELECT b.Ba").is_none());
}

#[test]
fn g4b_python_offers_the_real_methods() {
    assert!(at_end(Lang::Python, "df.group_b").expect("df").contains(&"group_by".to_string()));
    assert_eq!(at_end(Lang::Python, "pl.col(\"Balance\").su").expect("expr")[0], "sub");
    assert!(at_end(Lang::Python, "pl.col(\"Balance\").sum().ove").expect("chain").contains(&"over".to_string()));
    assert!(at_end(Lang::Python, "pl.col(\"a (b\").str.to_uppercase().ali").expect("after a namespace call").contains(&"alias".to_string()));
    assert!(at_end(Lang::Python, "pl.col(\"a\").str.to_up").is_none(), "namespace methods are not in the list: nothing");
    assert!(at_end(Lang::Python, "df.filter(pl.col(\"x\") > 1).so").expect("frame chain").contains(&"sort".to_string()));
    assert!(at_end(Lang::Python, "pivotry.table(\"Branch List\").wit").expect("table").contains(&"with_columns".to_string()));
    assert!(at_end(Lang::Python, "pl.read_p").expect("module").contains(&"read_parquet".to_string()));
    // not a real method of a DataFrame: never offered after `df.`
    assert!(at_end(Lang::Python, "df.alia").is_none());
    assert!(at_end(Lang::Python, "pl.col(\"x\").selec").is_none());
}

#[test]
fn g4b_python_unknown_receiver_offers_nothing() {
    assert!(at_end(Lang::Python, "x.hea").is_none());
    assert!(at_end(Lang::Python, "df.group_by(\"a\").ag").is_none(), "a group-by is not a DataFrame");
    assert!(at_end(Lang::Python, "pl.col(\"x\").meta.roo").is_none());
}

#[test]
fn g4b_name_lists_match_the_pack() {
    for (list, name) in [(PL_NAMES, "col"), (DATAFRAME_NAMES, "group_by"), (EXPR_NAMES, "over")] {
        assert!(list.contains(&name), "{name} missing");
    }
    // the pack carries exactly the Polars the lists were made from
    let req = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tools/python_pack/requirements.txt")).expect("requirements");
    assert!(req.lines().any(|l| l.trim() == format!("polars=={POLARS_VERSION}")), "requirements.txt must pin polars=={POLARS_VERSION}; regenerate src/steps_lang/polars_names.rs");
    // where this machine's python has that Polars, the lists must equal what it reports
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tools/python_pack/gen_polars_names.py");
    let Ok(out) = std::process::Command::new("python3").args(["-I", script]).output() else { return };
    if !out.status.success() {
        return;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    if !text.contains(&format!("POLARS_VERSION: &str = \"{POLARS_VERSION}\"")) {
        return;
    }
    let file = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/steps_lang/polars_names.rs")).expect("names file");
    assert_eq!(text.replace("\r\n", "\n"), file.replace("\r\n", "\n"), "polars_names.rs is out of date: run tools/python_pack/gen_polars_names.py");
}
