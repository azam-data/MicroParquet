//! Table nicknames, pressed as a person does: given while a file is imported or from the table's menu, read by SQL, kept in the
//! project file.

use super::v6_walk_tests::Walk;
use crate::ui::prelude::*;
use crate::ui::v6::nicknames::words as w;
use crate::ui::v6::step_editor::Pane;
use crate::ui::v6::words::sqleditor as qw;
use crate::ui::v6_e2_tests::rect_of;
use crate::ui::v6_e4_tests::{pane, press, set_text};
use micro_parquet::commands::CommandId;

/// Two files opened in a saved project; the first is given the nickname `branches` in Columns and types.
fn walk(name: &str) -> Walk {
    let mut k = Walk::new(name, false, std::env::temp_dir());
    k.run("project $T/Book.mpproj\npick $D/branch_master.csv\ntap CSV / Parquet\ntap for example branch_master\ntype branches\ntap Lock schema & open\npage Home\npick $D/alco_deposits.csv\ntap CSV / Parquet\ntap Lock schema & open\n").expect("two tables open");
    k
}

fn settle(k: &mut Walk, what: &str, done: &dyn Fn(&MicroParquetApp) -> bool) {
    for _ in 0..600 {
        k.r.input.time = Some(k.r.input.time.unwrap_or(0.0) + 1.0);
        k.r.draw(1);
        if done(&k.r.app) && !k.r.app.jobs.any_busy() {
            k.r.draw(2);
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("'{what}' timed out: {}", k.r.app.status_message);
}

fn nicknames(k: &Walk) -> Vec<Option<String>> {
    k.r.app.tabs.iter().map(|t| k.r.app.project.nicknames.get(&t.id).cloned()).collect()
}

#[test]
fn nick_given_at_import_is_read_in_sql_and_comes_back_with_the_project() {
    let mut k = walk("nick_import");
    assert_eq!(nicknames(&k), [Some("branches".to_string()), None]);
    let rows = k.r.app.tabs[0].cached_slice.height();
    // the SQL editor on the other table lists it and reads it; no link in the Model is needed
    k.r.app.active_tab = 1;
    k.r.app.run_command(&k.r.ctx, CommandId::SqlEditor);
    settle(&mut k, "the editor", &|a| a.shell6.step_editor.is_some());
    assert!(k.r.app.linked_tables_for_editor().iter().any(|t| t.in_sql() == "branches"));
    set_text(&mut k.r, "SELECT COUNT(*) AS n FROM branches");
    press(&mut k.r, qw::RUN);
    let Pane::Sql(p) = pane(&k.r) else { panic!("{:?}", pane(&k.r)) };
    assert_eq!(p.rows, [[rows.to_string()]]);
    press(&mut k.r, qw::SAVE_STEP);
    settle(&mut k, "the step", &|a| a.tabs[1].steps.iter().any(|s| matches!(s, TransformStep::SqlQuery { .. })) && a.tabs[1].cached_slice.height() == 1);
    // Ctrl+S with the editor open and something new typed: both the nickname and the typed text are in the file
    set_text(&mut k.r, "SELECT * FROM branches");
    k.r.step(vec![egui::Event::Key { key: egui::Key::S, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }]);
    settle(&mut k, "saved", &|a| !a.project.saving && !a.project_unsaved());
    let file = k.r.app.project.path.clone().expect("the project's file");
    let text = std::fs::read_to_string(&file).expect("readable");
    assert!(text.contains("SELECT * FROM branches"), "what is typed is in the file");
    k.r.app.shell6.step_editor = None;
    k.r.app.project_open_path(file);
    let draft = k.r.app.project.sources.take().expect("the Sources dialog");
    k.r.app.project_start_opening(draft);
    k.r.app.active_tool = ActiveToolModal::None;
    settle(&mut k, "opened again", &|a| a.project.opening.is_none() && a.tabs.len() == 2 && a.tabs[1].cached_slice.height() == 1);
    assert_eq!(nicknames(&k), [Some("branches".to_string()), None]);
    assert!(!k.r.app.project_unsaved(), "nothing changed by opening");
}

#[test]
fn nick_is_given_changed_and_taken_away_from_the_tables_menu() {
    let mut k = walk("nick_menu");
    let id = k.r.app.tabs[1].id;
    // a name that is taken is refused in the window; nothing changes
    k.r.app.open_nickname(id);
    k.r.app.shell6.nickname.as_mut().expect("the window").draft.text = "Branches".into();
    k.run(&format!("tap {}\n", w::SAVE)).ok();
    assert_eq!(nicknames(&k)[1], None);
    assert!(k.r.app.shell6.nickname.as_ref().is_some_and(|n| n.draft.problem.as_ref().is_some_and(|p| p.contains("already a name"))));
    k.r.app.shell6.nickname.as_mut().expect("still open").draft.text = "deposits".into();
    k.run(&format!("tap {}\n", w::SAVE)).expect("saved");
    assert_eq!(nicknames(&k)[1].as_deref(), Some("deposits"));
    assert!(k.r.app.shell6.nickname.is_none());
    // the editor on a table without a nickname gives one from its list
    k.r.app.open_nickname(id);
    k.run(&format!("tap {}\n", w::REMOVE)).expect("removed");
    assert_eq!(nicknames(&k)[1], None);
    let title = k.r.app.tabs[1].title.clone();
    k.r.app.active_tab = 0;
    k.r.app.run_command(&k.r.ctx, CommandId::SqlEditor);
    k.r.draw(4);
    // the list is in the Helper, which starts closed
    let helper = rect_of(&k.r, "? Helper").center();
    k.r.click(helper);
    k.r.draw(4);
    let at = rect_of(&k.r, &format!("nickname:{title}")).center();
    k.r.click(at);
    k.r.draw(3);
    assert_eq!(k.r.app.shell6.nickname.as_ref().map(|n| n.tab), Some(id));
}
