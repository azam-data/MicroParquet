//! v6 G3c: the step log editor shows the Dashboard and Report pages as commands, Check reads and checks them, and Apply makes the
//! pages match (one undoable change each). The commands themselves are tested in `tests/v6_g3c_page_steps.rs`.

use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::step_editor::Pane;
use crate::ui::v6::words::steplog as w;
use crate::ui::v6_e2_tests::rect_of;
use crate::ui::v6_e4_tests::{pane, press, set_text};
use crate::ui::v6_g3a_tests::pages_rig;
use micro_parquet::commands::CommandId;

fn reopen(r: &mut Rig, page: &str) -> String {
    r.app.run_command(&r.ctx, CommandId::StepEditor);
    r.draw(3);
    let p = rect_of(r, &format!("page:{page}")).center();
    r.click(p);
    r.draw(3);
    r.app.shell6.step_editor.as_ref().expect("open").text.clone()
}

fn refused(r: &Rig, needle: &str) {
    assert!(matches!(pane(r), Pane::Message { ok: false, ref text } if text.contains(needle)), "{:?}", pane(r));
}

const DASH: &str = "Dashboard.Settings(\"Board\")\nDashboard.AddPage(\"Overview\", layout = \"Columns\")\nDashboard.AddCard(\"Notes\", \"Overview\", kind = \"Text\", content = {text = \"Read me\", size = \"Medium\", bold = false, align = \"Left\"}, span = {cols = 6, height = 180})\nDashboard.AddCard(\"Loans chart\", \"Overview\", kind = \"TableChart\", content = {tab = \"Loans\", chart = {}})\n";

#[test]
fn g3c_the_dashboard_is_made_changed_and_taken_back_from_the_editor() {
    let mut r = pages_rig("g3c_dash", false, "Dashboard");
    let ed = r.app.shell6.step_editor.as_ref().expect("open");
    assert!(ed.text.starts_with("// The Dashboard page as it is now. Apply changes makes the page match these lines.\n"), "{}", ed.text);
    set_text(&mut r, &DASH.replace("\"Loans\"", "\"Nowhere\""));
    press(&mut r, w::CHECK);
    refused(&r, "no open table is named \"Nowhere\"");
    set_text(&mut r, &DASH.replace("cols = 6", "cols = 2"));
    press(&mut r, w::CHECK);
    refused(&r, "span needs cols from 3 to 12");
    set_text(&mut r, DASH);
    press(&mut r, w::CHECK);
    assert!(matches!(pane(&r), Pane::Message { ok: true, ref text } if text.contains("Dashboard: 1 page(s), 2 card(s)")), "{:?}", pane(&r));
    press(&mut r, w::APPLY);
    let d = r.app.project.dashboard.clone().expect("a dashboard");
    assert_eq!((d.title.as_str(), d.pages.len(), d.pages[0].items.len()), ("Board", 1, 2), "{}", r.app.status_message);
    assert_eq!(r.app.project.step_log.last().map(|l| l.page.as_str()), Some("Dashboard"));
    // the page writes itself back as it is, and an edit is one undoable change
    let text = reopen(&mut r, "Dashboard");
    assert!(text.contains("Dashboard.AddCard(\"Notes\", \"Overview\""), "{text}");
    set_text(&mut r, &text.replace("Dashboard.AddCard(\"Notes\", \"Overview\"", "Dashboard.AddCard(\"Notes\", \"Overview\", immune = true"));
    press(&mut r, w::APPLY);
    let immune = |r: &Rig| r.app.project.dashboard.as_ref().map(|d| d.pages[0].items[0].immune);
    assert_eq!(immune(&r), Some(true));
    r.app.undo_across_panels();
    assert_eq!(immune(&r), Some(false), "Undo takes the change back");
    // a card taken out of the text is taken off the dashboard
    let text = reopen(&mut r, "Dashboard");
    let kept: String = text.lines().filter(|l| !l.contains("Loans chart")).map(|l| format!("{l}\n")).collect();
    set_text(&mut r, &kept);
    press(&mut r, w::APPLY);
    assert_eq!(r.app.project.dashboard.as_ref().map(|d| d.pages[0].items.len()), Some(1));
}

#[test]
fn g3c_the_report_is_made_changed_and_taken_back_from_the_editor() {
    let mut r = pages_rig("g3c_report", false, "Report");
    set_text(&mut r, "Report.Settings(\"Pack\", watermark = \"Draft\")\nReport.AddBlock(\"Heading\", content = {text = \"Loans\"})\nReport.AddBlock(\"Table\", content = {tab = \"Loans\"})\n");
    press(&mut r, w::CHECK);
    refused(&r, "Block 2: its tab is not a pivot");
    set_text(&mut r, "Report.Settings(\"Pack\", watermark = \"Draft\")\nReport.AddBlock(\"Heading\", content = {text = \"Loans\"})\nReport.AddBlock(\"PageBreak\")\n");
    press(&mut r, w::CHECK);
    assert!(matches!(pane(&r), Pane::Message { ok: true, ref text } if text.contains("Report: 2 block(s)")), "{:?}", pane(&r));
    press(&mut r, w::APPLY);
    assert_eq!((r.app.shell6.report.title.as_str(), r.app.shell6.report.blocks.len()), ("Pack", 2), "{}", r.app.status_message);
    let id = r.app.shell6.report.blocks[0].id.clone();
    let text = reopen(&mut r, "Report");
    assert!(text.contains("Report.AddBlock(\"Heading\", content = {text = \"Loans\"})"), "{text}");
    set_text(&mut r, &text.replace("{text = \"Loans\"}", "{text = \"Loans by branch\"}"));
    press(&mut r, w::APPLY);
    assert_eq!(r.app.shell6.report.blocks[0].id, id, "a block that keeps its place keeps its id");
    assert!(matches!(&r.app.shell6.report.blocks[0].kind, micro_parquet::report_studio::DesignBlockKind::Heading { text } if text == "Loans by branch"));
    r.app.undo_across_panels();
    assert!(matches!(&r.app.shell6.report.blocks[0].kind, micro_parquet::report_studio::DesignBlockKind::Heading { text } if text == "Loans"), "Undo takes the change back");
}
