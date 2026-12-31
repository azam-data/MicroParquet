//! A project saved with its data, on the screen: the save window, opening the file where the data isn't, working on, saving again.

use crate::ui::project::DataSave;
use crate::ui::render_tests::assert_dialog_fits;
use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::viewer_file_page::PasswordBox;
use crate::ui::v6::words::project_data as w;
use crate::ui::v6_viewer_tests::{assert_same, author, reader, shot, wait, SECRET};
use micro_parquet::commands::CommandId;
use micro_parquet::shell6::AppMode;
use std::path::{Path, PathBuf};

fn press(r: &mut Rig, name: &str) {
    let s = &r.app.shell6;
    let all: Vec<_> = s.data_save.iter().flat_map(|d| &d.rects).chain(s.viewer_ask.iter().flat_map(|d| &d.rects)).cloned().collect();
    let p = all.iter().find(|(n, _)| n == name).map(|(_, x)| x.center()).unwrap_or_else(|| panic!("no '{name}' in {all:?}"));
    r.step(vec![egui::Event::PointerMoved(p)]);
    r.click_later(p);
    r.draw(2);
}

/// Goes through the save window.
fn save_as(r: &mut Rig, path: &Path, password: &str) {
    r.app.run_command(&r.ctx.clone(), CommandId::ProjectSaveData);
    r.draw(3);
    let d = r.app.shell6.data_save.as_mut().expect("the window");
    (d.password, d.again, d.test_path) = (PasswordBox(password.into()), PasswordBox(password.into()), Some(path.to_path_buf()));
    r.draw(2);
    press(r, "Main");
    assert!(r.app.shell6.data_save.is_none(), "the window closes, the bar shows how far it is");
    wait(r);
    assert!(r.app.status_message.starts_with(w::SAVED) && path.is_file(), "{}", r.app.status_message);
}

fn unlock(r: &mut Rig, path: &Path, password: &str) {
    r.app.project_open_path(path.to_path_buf());
    r.draw(3);
    r.app.shell6.viewer_ask.as_mut().expect("the password window").password = PasswordBox(password.into());
    r.draw(2);
    press(r, "Open");
    wait(r);
}

fn data_file(r: &Rig, name: &str) -> PathBuf {
    r.app.paths.root_dir.join(format!("{name}.{}", micro_parquet::project_data::ending()))
}

fn unpacked(r: &Rig) -> PathBuf {
    r.app.project.data.as_ref().expect("its data is inside").folder.path().to_path_buf()
}

#[test]
fn data_a_colleague_opens_it_without_the_files_and_works_on() {
    let mut a = author("data_author", false);
    let path = data_file(&a, "month");
    a.app.run_command(&a.ctx.clone(), CommandId::ProjectSaveData);
    a.draw(3);
    assert_dialog_fits(&a.ctx, w::SAVE_WINDOW, "save window");
    assert_eq!(a.app.shell6.data_save.as_ref().map(|d| d.files.len()), Some(1), "the file both tables read is listed once");
    shot(&mut a, "data-save");
    // the explanations are behind the "?", and a click shows them
    let texts = |r: &mut Rig| {
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        crate::ui::layout_tests::collect_painted(&out.shapes).texts.into_iter().map(|t| t.0).collect::<Vec<_>>().join(" ").replace('\n', " ")
    };
    assert!(!texts(&mut a).contains("One locked file"));
    press(&mut a, "Help");
    a.draw(3);
    assert!(texts(&mut a).contains("One locked file"));
    shot(&mut a, "data-help");
    press(&mut a, "Help");
    press(&mut a, "Cancel");
    save_as(&mut a, &path, SECRET);
    assert!(a.app.project.path.is_none() && a.app.project.data.is_none(), "the author's own project stays what it was");

    // the data files are gone; the colleague opens the locked file
    let mut b = reader("data_colleague", false);
    for f in a.app.tabs.iter().flat_map(|t| t.source.files()) {
        let _ = std::fs::remove_file(f);
    }
    unlock(&mut b, &path, "not the password");
    assert!(b.app.shell6.viewer_ask.as_ref().is_some_and(|d| d.message.contains("password")) && b.app.tabs.is_empty());
    shot(&mut b, "data-password");
    b.app.shell6.viewer_ask = None;
    unlock(&mut b, &path, SECRET);
    assert!(b.app.project.sources.is_none() && b.app.shell6.mode == AppMode::Author, "no files to look for, and Author mode");
    assert!(b.app.tabs.len() == 2 && !b.app.project.dirty, "{}", b.app.status_message);
    b.app.activate_panel6(micro_parquet::shell6::Panel6::DashboardStudio);
    b.app.dashboard_ui.open = true;
    wait(&mut b);
    assert_same(&a, &b, "as opened");
    shot(&mut b, "data-open");

    // a change is saved into the same file, under the same password
    b.app.project.nicknames.insert(b.app.tabs[0].id, "loans".into());
    assert!(b.app.project_unsaved());
    b.app.run_command(&b.ctx.clone(), CommandId::ProjectSave);
    assert!(b.app.project_data_writing());
    b.app.project_request(crate::ui::project::AfterPrompt::CloseProject);
    assert!(b.app.project.active && b.app.status_message == w::BUSY, "it can't be closed under the save");
    wait(&mut b);
    assert!(b.app.status_message.starts_with(w::SAVED) && !b.app.project_unsaved(), "{}", b.app.status_message);
    // the page of next month reads the project that is open, and a viewer copy, which holds no data, is not offered
    b.app.open_next_month();
    assert!(b.app.shell6.next_month.take().is_some_and(|p| p.blocked.is_none() && p.rows.len() == 1));
    let folder = unpacked(&b);
    assert!(folder.is_dir());
    b.app.project_close();
    assert!(!folder.exists() && b.app.project.data.is_none(), "closing deletes the unpacked data");

    unlock(&mut b, &path, SECRET);
    assert!(b.app.project.nicknames.values().any(|n| n == "loans"), "the change is there");
    // saved under another name and password: that file is the open one now
    let other = data_file(&b, "april");
    b.app.run_command(&b.ctx.clone(), CommandId::ProjectSaveAs);
    b.app.shell6.data_save = None;
    save_as(&mut b, &other, "another long one");
    assert!(b.app.project.path.as_deref() == Some(other.as_path()) && b.app.project.name == "april");
    let first = unpacked(&b);
    unlock(&mut b, &other, "another long one");
    assert!(b.app.tabs.len() == 2 && !first.exists() && unpacked(&b).is_dir(), "{}", b.app.status_message);
    assert!(!format!("{:?} {:?}", b.app.project.data, b.app.project.data_save).contains("another long one"), "a password is never printed");
}

#[test]
fn data_closing_the_app_waits_for_the_file_and_viewer_mode_saves_none() {
    let mut a = author("data_quit", true);
    let path = data_file(&a, "quit");
    a.app.run_command(&a.ctx.clone(), CommandId::ProjectSaveData);
    a.draw(3);
    shot(&mut a, "data-save");
    a.app.shell6.data_save = None;
    a.app.project.saved_fp = a.app.project_fingerprint();
    a.app.project_write_with(path.clone(), None, Some(DataSave { password: PasswordBox(SECRET.into()), copy: true }));
    assert!(a.app.project_data_writing());
    assert_eq!(a.app.close_requested(), crate::ui::jobs::CloseDecision::Ask);
    wait(&mut a);
    assert!(path.is_file() && a.app.project.close_confirmed, "it closes once the file is written: {}", a.app.status_message);
    a.app.set_shell_mode(AppMode::Viewer);
    a.app.open_data_save();
    assert!(a.app.shell6.data_save.is_none() && a.app.status_message == w::AUTHOR_ONLY);
}
