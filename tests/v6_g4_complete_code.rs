//! v6 G4: suggestions in the SQL and Python editors, and table names in the step editor.

use micro_parquet::steps_lang::complete::complete_with_tables;
use micro_parquet::steps_lang::complete_code::{complete_code, Lang};

fn tables(python: bool) -> Vec<(String, Vec<String>)> {
    let linked = if python { "pivotry.table(\"Branch List\")" } else { "\"Branch List\"" };
    vec![
        (if python { "df" } else { "self" }.to_string(), vec!["Balance".to_string(), "Int Rate".to_string()]),
        (linked.to_string(), vec!["Region".to_string()]),
    ]
}

fn at_end(lang: Lang, text: &str) -> Option<Vec<String>> {
    complete_code(lang, text, text.chars().count(), &tables(lang == Lang::Python)).map(|c| c.items)
}

#[test]
fn g4_sql_offers_columns_keywords_and_tables_after_from() {
    let c = at_end(Lang::Sql, "SELECT Bal").expect("offers");
    assert_eq!(c[0], "Balance");
    assert!(at_end(Lang::Sql, "SELECT SUM(Balance) FROM se").expect("tables").contains(&"self".to_string()));
    assert_eq!(at_end(Lang::Sql, "SELECT * FROM Br").expect("linked")[0], "\"Branch List\"", "a linked table after FROM");
    let k = at_end(Lang::Sql, "SELECT * FROM self WH").expect("keyword");
    assert_eq!(k[0], "WHERE");
    // a column with a space is written with quotes, and inside quotes without
    assert_eq!(at_end(Lang::Sql, "SELECT Int").expect("quoted")[0], "\"Int Rate\"");
    assert_eq!(at_end(Lang::Sql, "SELECT \"Int").expect("inside quotes")[0], "Int Rate");
    // after a table's name and a dot: that table's columns
    assert_eq!(at_end(Lang::Sql, "SELECT self.B").expect("dot"), vec!["Balance".to_string()]);
}

#[test]
fn g4_sql_and_python_notes_and_text_get_nothing() {
    assert!(at_end(Lang::Sql, "-- Bal").is_none());
    assert!(at_end(Lang::Sql, "SELECT 'Bal").is_none());
    assert!(at_end(Lang::Python, "# Bal").is_none());
    assert!(at_end(Lang::Sql, "S").is_none(), "one letter is not offered");
}

#[test]
fn g4_python_offers_words_columns_and_table_names() {
    assert!(at_end(Lang::Python, "impo").expect("keyword").contains(&"import".to_string()));
    assert!(at_end(Lang::Python, "df.group_b").expect("method").contains(&"group_by".to_string()));
    assert_eq!(at_end(Lang::Python, "pl.col(\"Int").expect("column in quotes")[0], "Int Rate");
    assert_eq!(at_end(Lang::Python, "x = pivotry.table(\"Br").expect("table"), vec!["Branch List".to_string()]);
    assert!(at_end(Lang::Python, "x = Bal").expect("bare column").contains(&"\"Balance\"".to_string()));
}

#[test]
fn g4_step_editor_offers_table_names_in_quotes() {
    let open = vec!["Loans".to_string(), "Deposits".to_string()];
    let t = "Data.Table(\"Lo";
    let c = complete_with_tables(t, t.chars().count(), &[], &open).expect("table");
    assert_eq!(c.items, vec!["Loans".to_string()]);
}
