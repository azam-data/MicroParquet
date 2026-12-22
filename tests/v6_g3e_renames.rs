//! v6 G3e: which pivots and visuals the step text renames (kept as the same tab) rather than deletes and makes again.

use micro_parquet::steps_lang::pivot_cmds;
use micro_parquet::steps_lang::record_page::{self as rp, Entry, ListState};
use micro_parquet::steps_lang::syntax;
use serde_json::{Map, Value};

fn item(name: &str, table: &str, totals: bool) -> Entry {
    let mut rec = Map::new();
    rec.insert("row_totals".into(), Value::Bool(totals));
    Entry { name: name.into(), group: table.into(), rec }
}

fn list(items: Vec<Entry>) -> ListState {
    ListState { items }
}

fn pairs(p: &[(&str, &str)]) -> Vec<(String, String)> {
    p.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

#[test]
fn g3e_an_item_gone_with_one_new_twin_is_a_rename() {
    let now = list(vec![item("A", "k1", true), item("B", "k1", false)]);
    // A renamed to C, settings the same: a rename; B kept
    assert_eq!(rp::pair_renames(&now, &list(vec![item("C", "k1", true), item("B", "k1", false)]), &[]), pairs(&[("A", "C")]));
    // a different setting or table is not a twin: delete and new
    assert!(rp::pair_renames(&now, &list(vec![item("C", "k1", false), item("B", "k1", false)]), &[]).is_empty());
    assert!(rp::pair_renames(&now, &list(vec![item("C", "k2", true), item("B", "k1", false)]), &[]).is_empty());
    // two new twins: which one is A cannot be told, so neither is
    assert!(rp::pair_renames(&now, &list(vec![item("C", "k1", true), item("D", "k1", true)]), &[]).is_empty());
    // a rename an Edit line says wins, even with changed settings; one to a name that is still there is not taken (B's twin C is)
    assert_eq!(rp::pair_renames(&now, &list(vec![item("C", "k2", false), item("B", "k1", false)]), &pairs(&[("A", "C")])), pairs(&[("A", "C")]));
    assert_eq!(rp::pair_renames(&now, &list(vec![item("A", "k1", true), item("C", "k1", false)]), &pairs(&[("B", "A")])), pairs(&[("B", "C")]));
}

#[test]
fn g3e_edit_lines_with_new_name_give_the_renames() {
    let text = "Pivot.Add(\"A\", \"Loans\")\nPivot.Edit(\"A\", \"Loans\", new_name = \"B\")\nPivot.Edit(\"B\", \"Loans\", new_name = \"C\")\n\
                Pivot.Add(\"X\", \"Loans\")\nPivot.Edit(\"X\", \"Loans\", new_name = \"Y\")\nPivot.Delete(\"Y\")\n\
                Pivot.Add(\"P\", \"Loans\")\nPivot.Edit(\"P\", \"Loans\", new_name = \"Q\")\nPivot.Edit(\"Q\", \"Loans\", new_name = \"P\")\n";
    let calls = syntax::read_calls(text).expect("reads");
    assert_eq!(rp::renames(&pivot_cmds::KIND, &calls), pairs(&[("A", "C")]), "a chain is one rename; deleted or renamed back is none");
}
