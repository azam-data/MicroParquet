//! v6 E3/E5: what the step editor offers while you type, and the guide's pages.

use micro_parquet::steps_lang::complete::{complete, page_commands, snippets, title, word_at, MAX_SUGGESTIONS};
use micro_parquet::steps_lang::{command, commands, read_step};

fn cols() -> Vec<String> {
    ["Branch", "Balance", "Int Rate"].iter().map(|s| s.to_string()).collect()
}

#[test]
fn e3_a_typed_word_is_offered_commands_and_columns() {
    let text = "Data.Table(\"Loans\")\nTable.Ro";
    let c = complete(text, text.chars().count(), &cols()).expect("offers");
    assert_eq!(c.start, text.chars().count() - "Table.Ro".len());
    assert!(c.items.contains(&"Table.Round".to_string()) && c.items.contains(&"Table.RoundUp".to_string()), "{:?}", c.items);
    // the part after the dot is matched too, and a column comes with its quotes
    let t = "Table.Round(Prev, Ba";
    let c = complete(t, t.chars().count(), &cols()).expect("offers");
    assert_eq!(c.items[0], "\"Balance\"", "after an argument a column comes first: {:?}", c.items);
    let t = "round";
    let c = complete(t, 5, &cols()).expect("offers");
    assert!(c.items.contains(&"Table.Round".to_string()), "{:?}", c.items);
}

#[test]
fn e3_nothing_for_one_letter_exact_words_notes_and_quoted_names_only_in_strings() {
    assert!(complete("T", 1, &cols()).is_none(), "one letter is not offered");
    assert!(complete("Prev", 4, &cols()).is_none(), "the word itself is not offered back");
    let note = "// Table.Ro";
    assert!(complete(note, note.chars().count(), &cols()).is_none(), "a note has no suggestions");
    let q = "Table.Round(Prev, \"Ba";
    let c = complete(q, q.chars().count(), &cols()).expect("columns in a text");
    assert_eq!(c.items, vec!["Balance".to_string()], "no quotes, no commands inside a text");
    assert_eq!(c.start, q.chars().count() - 2);
    let after = "Table.Round(Prev, \"Balance\", Pr";
    assert!(complete(after, after.chars().count(), &cols()).expect("after the closed text").items.contains(&"Prev".to_string()));
}

#[test]
fn e3_at_most_six_and_every_one_is_a_real_command_or_name() {
    let c = complete("Ta", 2, &cols()).expect("offers");
    assert!(c.items.len() <= MAX_SUGGESTIONS);
    for i in &c.items {
        assert!(command(i).is_some() || i == "Data.Table" || i == "Prev" || i.starts_with('"'), "{i}");
    }
}

#[test]
fn e3_the_word_under_the_pointer_names_a_command() {
    let t = "Table.Round(Prev, \"Balance\", 2)";
    assert_eq!(word_at(t, 3).as_deref(), Some("Table.Round"));
    assert_eq!(word_at(t, 14).as_deref(), Some("Prev"));
    assert_eq!(word_at("  ", 1), None);
}

#[test]
fn e5_each_data_command_is_a_snippet_that_reads_back_and_other_pages_have_none() {
    // v6 G3a, G3b: All lists the Data steps and the commands of the Model, Measures, Pivots, Visuals and KPIs pages; those pages list their own
    let pages = micro_parquet::steps_lang::guide_pages::all_commands();
    let all = snippets("All");
    assert_eq!(all.len(), commands().count() + pages.len());
    let data = snippets("Data");
    assert_eq!(data.len(), commands().count());
    for (title, code) in &data {
        assert!(!title.is_empty());
        read_step(code).unwrap_or_else(|e| panic!("{title}: {code}: {e:#}"));
    }
    for page in ["Model", "Measures", "Pivots", "Visuals", "KPIs"] {
        assert_eq!(page_commands(page).len(), pages.iter().filter(|c| c.kind == page).count(), "{page}");
    }
    for page in ["Dashboard", "Report"] {
        assert!(page_commands(page).is_empty(), "{page} saves notes, not commands");
    }
    let r = command("Table.RoundUp").expect("command");
    assert_eq!(title(r), "Round up");
}
