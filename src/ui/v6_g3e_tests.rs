//! v6 G3e: a pivot or visual renamed in the step text keeps its tab (and its undo history), and the order of the lines is the
//! order of their tabs. The rename rules themselves are tested in `tests/v6_g3e_renames.rs`.

use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::words::steplog as w;
use crate::ui::v6_e2_tests::rect_of;
use crate::ui::v6_e4_tests::{press, set_text};
use crate::ui::v6_g3a_tests::{pages_rig, pump};
use micro_parquet::commands::CommandId;

fn reopen(r: &mut Rig, page: &str) -> String {
    r.app.run_command(&r.ctx, CommandId::StepEditor);
    r.draw(3);
    let p = rect_of(r, &format!("page:{page}")).center();
    r.click(p);
    r.draw(3);
    r.app.shell6.step_editor.as_ref().expect("open").text.clone()
}

const SUM: &str = "Pivot.Add(\"Balance by branch\", \"Loans\", rows = [\"Branch\"], values = [{agg = \"Sum\", field = \"Balance\", weight_col = none}])\n";
const COUNT: &str = "Pivot.Add(\"Loans per branch\", \"Loans\", rows = [\"Branch\"], values = [{agg = \"Count\", field = \"Balance\", weight_col = none}])\n";

fn titles(r: &Rig) -> Vec<String> {
    r.app.tabs.iter().map(|t| t.title.clone()).collect()
}

fn pivot_names(r: &Rig) -> Vec<String> {
    r.app.pivots_page_state().expect("state").items.into_iter().map(|e| e.name).collect()
}

#[test]
fn g3e_a_renamed_pivot_keeps_its_tab_and_undo_and_the_lines_set_the_order() {
    let mut r = pages_rig("g3e_pivots", false, "Pivots");
    set_text(&mut r, SUM);
    press(&mut r, w::APPLY);
    pump(&mut r, "the pivot opens", &|r| r.app.tabs.len() == 3 && r.app.tab_is_pivot(2));
    let id = r.app.tabs[2].id;
    // a change of a setting is undo history of the tab
    let text = reopen(&mut r, "Pivots");
    set_text(&mut r, &text.replace("rows = [\"Branch\"]", "rows = [\"Branch\"], column_totals = false"));
    press(&mut r, w::APPLY);
    // the name edited in its Add line: same tab, renamed in place, and both changes undo on that tab
    let text = reopen(&mut r, "Pivots");
    set_text(&mut r, &text.replace("\"Balance by branch\"", "\"Balance per branch\""));
    press(&mut r, w::APPLY);
    assert_eq!(titles(&r)[2], "Balance per branch", "{}", r.app.status_message);
    assert_eq!(r.app.tabs[2].id, id, "the tab is renamed, not made again");
    assert!(r.app.project.step_log.iter().any(|l| l.change.contains("Rename tab from 'Balance by branch'")));
    assert!(!r.app.project.step_log.iter().any(|l| l.change.starts_with("Delete pivot")));
    r.app.active_tab = 2;
    r.app.undo_steps();
    assert_eq!(r.app.tabs[2].title, "Balance by branch", "Undo takes the name back");
    r.app.undo_steps();
    assert!(r.app.tabs[2].steps.last().and_then(|s| s.as_pivot_spec()).is_some_and(|p| p.column_totals), "the earlier change is still undone on the same tab");
    // an Edit line with new_name renames and changes at once
    let text = reopen(&mut r, "Pivots");
    let edit = SUM.replace("Pivot.Add(", "Pivot.Edit(").replace("rows = [\"Branch\"]", "rows = [\"Branch\"], row_totals = false").replace("weight_col = none}]", "weight_col = none}], new_name = \"Balance (no totals)\"");
    set_text(&mut r, &format!("{text}{edit}"));
    press(&mut r, w::APPLY);
    assert_eq!((r.app.tabs[2].id, r.app.tabs[2].title.as_str()), (id, "Balance (no totals)"), "{}", r.app.status_message);
    assert!(r.app.tabs[2].steps.last().and_then(|s| s.as_pivot_spec()).is_some_and(|p| !p.row_totals));
    // a new pivot written first opens, then goes before the old one; swapping the lines swaps the tabs
    let text = reopen(&mut r, "Pivots");
    set_text(&mut r, &format!("{COUNT}{text}"));
    press(&mut r, w::APPLY);
    pump(&mut r, "the new pivot opens and is put first", &|r| r.app.tabs.len() == 4 && r.app.late_pages.is_none() && r.app.tabs[2].title == "Loans per branch");
    assert_eq!(pivot_names(&r), ["Loans per branch", "Balance (no totals)"]);
    assert_eq!(&titles(&r)[..2], ["Loans", "Branch master"], "the tables keep their places");
    assert_eq!(r.app.tabs[3].id, id);
    let text = reopen(&mut r, "Pivots");
    let lines: Vec<&str> = text.lines().filter(|l| l.starts_with("Pivot.")).collect();
    set_text(&mut r, &format!("{}\n{}\n", lines[1], lines[0]));
    r.app.active_tab = 3;
    press(&mut r, w::APPLY);
    assert_eq!(pivot_names(&r), ["Balance (no totals)", "Loans per branch"], "{}", r.app.status_message);
    assert_eq!(r.app.tabs[r.app.active_tab].id, id, "the open tab stays open after the move");
    assert!(r.app.project.step_log.last().is_some_and(|l| l.page == "Pivots" && l.change == "Order the pivots: 'Balance (no totals)', 'Loans per branch'"));
}

const VISUAL: &str = "Visual.Add(\"Loans by branch\", \"Loans\", category = \"Branch\", value = \"Balance\", agg = \"Sum\")\n";

#[test]
fn g3e_a_renamed_visual_keeps_its_tab_and_the_lines_set_the_order() {
    let mut r = pages_rig("g3e_visuals", false, "Visuals");
    let second = VISUAL.replace("Loans by branch", "Balance by branch");
    set_text(&mut r, &format!("{VISUAL}{second}"));
    press(&mut r, w::APPLY);
    pump(&mut r, "the visuals open", &|r| r.app.chart_tabs.len() == 2 && r.app.tabs.len() == 4 && r.app.late_pages.is_none());
    assert_eq!(&titles(&r)[2..], ["Loans by branch", "Balance by branch"]);
    let id = r.app.tabs[2].id;
    // renamed in its Add line and moved after the other one, in one Apply
    let text = reopen(&mut r, "Visuals");
    let lines: Vec<String> = text.lines().filter(|l| l.starts_with("Visual.")).map(|l| l.replace("\"Loans by branch\"", "\"Loans per branch\"")).collect();
    set_text(&mut r, &format!("{}\n{}\n", lines[1], lines[0]));
    press(&mut r, w::APPLY);
    assert_eq!(&titles(&r)[2..], ["Balance by branch", "Loans per branch"], "{}", r.app.status_message);
    assert_eq!(r.app.tabs[3].id, id, "the visual is renamed, not made again");
    assert!(r.app.chart_tabs.contains_key(&id));
}
