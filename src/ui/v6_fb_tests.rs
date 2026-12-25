//! The owner's test feedback of 25 Dec 2026 (docs/v6-feedback-decisions.md), checked on what is drawn: the preview's headings
//! stand over their values, a Data heading's type icon changes the type, and steps carry one number everywhere.

use super::v6_walk_tests::Walk;
use micro_parquet::change_type::NewType;
use micro_parquet::models::TransformStep;

fn deposits(name: &str) -> Walk {
    let mut w = Walk::new(name, false, std::env::temp_dir());
    w.run("project $T/Book.mpproj\npick $D/alco_deposits.csv\ntap CSV / Parquet\n").expect("the schema window opens");
    w
}

#[test]
fn fb_the_preview_heading_stands_over_the_middle_of_its_values() {
    let mut w = deposits("fb_preview");
    let p = w.r.draw(4);
    // the preview is the last thing drawn in the window, so its texts are the last ones with these words
    let last = |t: &str| p.boxes.iter().rev().find(|(x, _)| x == t).map(|(_, r)| *r).unwrap_or_else(|| panic!("'{t}' is not drawn"));
    for (head, value) in [("Account_ID", "DEP-1001"), ("Branch_Code", "BR-01"), ("Counterparty", "Apex Sovereign Fund")] {
        let (h, v) = (last(head), last(value));
        assert!((h.center().x - v.center().x).abs() < 1.5, "{head} {h:?} over {value} {v:?}");
        // its type badge is at the left of the name, clear of it
        let badge = p.boxes.iter().rev().find(|(x, r)| x == "ABC" && (r.center().y - h.center().y).abs() < 4.0 && r.right() < h.left() && h.left() - r.right() < v.width() + 200.0);
        assert!(badge.is_some(), "{head} has its badge at the left");
    }
}

#[test]
fn fb_the_type_icon_changes_the_type_as_one_step_with_one_number_everywhere() {
    let mut w = deposits("fb_type");
    w.run("tap Lock schema & open\n").expect("opens");
    let head = w.r.draw(4).boxes.iter().find(|(t, _)| t == "Rate_Pct").map(|(_, r)| *r).expect("the heading");
    let badge = w.r.draw(2).boxes.iter().filter(|(t, r)| t == "1.2" && (r.center().y - head.center().y).abs() < 6.0 && r.right() < head.left()).map(|(_, r)| *r).max_by(|a, b| a.right().total_cmp(&b.right())).expect("the type icon");
    w.click(badge.center());
    w.run("see Whole number\nsee Date (day/month/year)\nnosee Filter Column\ntap Text\n").expect("only the list of types, then Text");
    let tab = &w.r.app.tabs[0];
    assert!(matches!(tab.steps.last(), Some(TransformStep::ChangeType { columns, to: NewType::Text }) if columns == &["Rate_Pct"]), "{:?}", tab.steps);
    let rate = tab.cached_slice.column("Rate_Pct").expect("the column").clone();
    assert_eq!(rate.str().expect("text now").get(0), Some("9.45"));
    // a step has one number: on its card, in the step editor and in the messages (the source is not a step)
    let n = tab.steps.len();
    let shown = |w: &mut Walk, t: String| w.r.draw(4).boxes.iter().find(|(x, _)| *x == t).map(|(_, r)| *r);
    assert!(shown(&mut w, format!("{n}.")).is_some() && shown(&mut w, format!("{}.", n + 1)).is_none(), "the card says {n}");
    w.run("cmd StepEditor\n").expect("the step editor");
    assert!(shown(&mut w, format!("Step {}", n + 1)).is_none());
    let at = shown(&mut w, format!("Step {n}")).expect("the step editor says the same number");
    // level with its line
    let line = w.r.draw(2).boxes.iter().filter(|(t, _)| t.contains("Table.ChangeType(Prev")).map(|(_, r)| *r).max_by(|a, b| a.height().total_cmp(&b.height())).expect("the text");
    let line_h = crate::ui::theme_steplog::SLOG_CODE_TEXT * crate::ui::theme_steplog::SLOG_CODE_LINE;
    assert!(((at.center().y - line.top()) / line_h - 0.5 - (n + 1) as f32).abs() < 0.2, "{at:?} in {line:?}");
}
