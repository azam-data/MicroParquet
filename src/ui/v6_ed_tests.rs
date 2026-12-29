//! The room round the SQL, Python and step editors' text (29 Dec 2026): every panel can be shown and hidden and is remembered,
//! and the editor can stand in a window of its own while the app window is used. The window is drawn as eframe draws it: a second
//! viewport inside the app window's frame, with its own size, pointer and close button.
//! `ED_WRITE_SHOTS=1` writes the pictures to `target/v6-ed-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests_p4::Rig;
use crate::ui::theme_steplog as t;
use crate::ui::v6::step_editor::{Kind, Pane};
use crate::ui::v6::words::{pyeditor as pw, savedcode as cw, sqleditor as qw, steplog as sw};
use crate::ui::v6_e2_tests::{rect_of, rig};
use crate::ui::v6_e4_tests::{pane, set_text};
use micro_parquet::commands::CommandId;
use micro_parquet::settings::{EditorPanels, Settings};
use std::cell::RefCell;

#[derive(Default)]
struct Win {
    size: egui::Vec2,
    /// The events of the next frames, one frame each.
    events: std::collections::VecDeque<Vec<egui::Event>>,
    close: bool,
    time: f64,
    drawn: usize,
    title: String,
    out: Option<egui::FullOutput>,
}

thread_local! {
    static WIN: RefCell<Win> = RefCell::new(Win::default());
}

/// From now on `r`'s app can open a second window, `w` by `h`.
fn with_windows(r: &mut Rig, w: f32, h: f32) {
    WIN.with(|x| *x.borrow_mut() = Win { size: egui::vec2(w, h), ..Default::default() });
    r.ctx.set_embed_viewports(false);
    egui::Context::set_immediate_viewport_renderer(|ctx, mut vp| {
        let input = WIN.with(|x| {
            let x = &mut *x.borrow_mut();
            x.time += 0.3;
            x.drawn += 1;
            x.title = vp.builder.title.clone().unwrap_or_default();
            let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, x.size);
            let mut info = egui::ViewportInfo { parent: Some(vp.ids.parent), inner_rect: Some(rect.translate(egui::vec2(100.0, 80.0))), outer_rect: Some(rect.translate(egui::vec2(100.0, 50.0))), native_pixels_per_point: Some(1.0), ..Default::default() };
            if std::mem::take(&mut x.close) {
                info.events.push(egui::ViewportEvent::Close);
            }
            egui::RawInput { viewport_id: vp.ids.this, viewports: std::iter::once((vp.ids.this, info)).collect(), screen_rect: Some(rect), time: Some(1000.0 + x.time), events: x.events.pop_front().unwrap_or_default(), focused: true, ..Default::default() }
        });
        let out = ctx.run_ui(input, |ui| (vp.viewport_ui_cb)(ui));
        WIN.with(|x| x.borrow_mut().out = Some(out));
    });
}

/// How many times the window was drawn in `n` more frames of the app.
fn window_frames(r: &mut Rig, n: usize) -> usize {
    let before = WIN.with(|x| x.borrow().drawn);
    r.draw(n);
    WIN.with(|x| x.borrow().drawn) - before
}

/// A click in the editor's own window.
fn win_click(r: &mut Rig, name: &str) {
    let pos = rect_of(r, name).center();
    let b = |pressed| vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }];
    WIN.with(|x| x.borrow_mut().events.extend([vec![egui::Event::PointerMoved(pos)], b(true), b(false)]));
    r.draw(6);
}

fn win_press(r: &mut Rig, name: &str) {
    win_click(r, name);
    for _ in 0..100 {
        if !matches!(r.app.shell6.step_editor.as_ref().map(|e| &e.pane), Some(Pane::Busy(_))) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        r.draw(1);
    }
    panic!("{name} never finished");
}

fn command(kind: Kind) -> CommandId {
    match kind {
        Kind::Steps => CommandId::StepEditor,
        Kind::Sql => CommandId::SqlEditor,
        Kind::Python => CommandId::PythonEditor,
    }
}

fn close(r: &mut Rig) {
    r.app.editor_drop();
    r.draw(2);
}

fn open(r: &mut Rig, kind: Kind) {
    r.app.run_command(&r.ctx, command(kind));
    r.draw(3);
    assert_eq!(r.app.shell6.step_editor.as_ref().map(|e| e.kind), Some(kind));
}

/// The rig as a new user has it: every panel closed.
fn plain(name: &str) -> Rig {
    let mut r = rig(name, false);
    r.app.settings.editors = Default::default();
    r.app.shell6.notebook_style = false;
    close(&mut r);
    r
}

fn click(r: &mut Rig, name: &str) {
    let p = rect_of(r, name).center();
    r.click(p);
}

fn saved(r: &Rig) -> micro_parquet::settings::EditorSettings {
    Settings::load(&r.app.paths.root_dir).0.editors
}

#[test]
fn ed_the_text_has_all_the_room_and_each_panel_is_shown_hidden_and_remembered() {
    let _pack = crate::ui::v6_p2_tests::pack_lock();
    let mut r = plain("ed_panels");
    let dialog = 1536.0 * t::SLOG_W_FRAC;
    for (kind, names) in [(Kind::Sql, vec![cw::TITLE, sw::HELPER, sw::SHOW_RESULT]), (Kind::Steps, vec![sw::PAGES, sw::HELPER, sw::SHOW_RESULT]), (Kind::Python, vec![cw::TITLE, sw::HELPER, sw::SHOW_RESULT, pw::HELP])] {
        open(&mut r, kind);
        // (without Python its reason opens the result by itself)
        let hide_reason = |r: &mut Rig, name: &str| {
            if name != sw::SHOW_RESULT && r.app.shell6.step_editor.as_ref().is_some_and(|e| e.show.result) {
                click(r, sw::SHOW_RESULT);
            }
        };
        hide_reason(&mut r, "");
        let whole = rect_of(&r, "editor");
        assert!((whole.width() - dialog).abs() < 1.0, "{kind:?}: nothing beside the text: {whole:?}");
        for name in names {
            click(&mut r, name);
            let now = rect_of(&r, "editor");
            assert!(now.width() < whole.width() - 100.0 || now.height() < whole.height() - 80.0, "{kind:?}: {name} shows: {now:?}");
            // it is remembered, on the disk too
            close(&mut r);
            assert_eq!(saved(&r), r.app.settings.editors);
            open(&mut r, kind);
            hide_reason(&mut r, name);
            assert_eq!(rect_of(&r, "editor"), now, "{kind:?}: {name} is open again");
            click(&mut r, name);
            assert_eq!(rect_of(&r, "editor"), whole, "{kind:?}: {name} is hidden again");
        }
        assert_eq!(*r.app.editor_panels(kind), EditorPanels::default());
        close(&mut r);
    }
}

#[test]
fn ed_a_result_opens_its_panel_but_the_choice_to_hide_it_stays() {
    let mut r = plain("ed_auto");
    open(&mut r, Kind::Sql);
    let whole = rect_of(&r, "editor");
    set_text(&mut r, "SELECT Branch FROM self");
    crate::ui::v6_e4_tests::press(&mut r, qw::RUN);
    assert!(matches!(pane(&r), Pane::Sql(_)));
    assert!(rect_of(&r, "editor").width() < whole.width() - 200.0, "the result shows");
    close(&mut r);
    open(&mut r, Kind::Sql);
    assert_eq!(rect_of(&r, "editor"), whole, "it was opened by the run, not by the user");
}

#[test]
fn ed_every_button_has_its_place_in_the_smallest_window_and_in_the_app() {
    let _pack = crate::ui::v6_p2_tests::pack_lock();
    let mut r = plain("ed_bar");
    for size in [t::SLOG_POPOUT_MIN, [1280.0, 700.0], t::SLOG_POPOUT_SIZE] {
        with_windows(&mut r, size[0], size[1]);
        for (kind, notebook) in [(Kind::Steps, false), (Kind::Sql, false), (Kind::Python, false), (Kind::Python, true)] {
            r.app.shell6.notebook_style = notebook;
            open(&mut r, kind);
            r.app.shell6.editor_window.out = true;
            for all in [false, true] {
                r.app.shell6.step_editor.as_mut().expect("open").show = EditorPanels { list: all, helper: all, result: all, help: all };
                r.draw(3);
                let bar: Vec<(String, egui::Rect)> = r.app.shell6.step_editor_rects.iter().filter(|(_, b)| b.center().y < t::SLOG_BAR_H).cloned().collect();
                assert!(bar.len() > 9, "{bar:?}");
                for (i, (n, a)) in bar.iter().enumerate() {
                    assert!(a.left() >= t::SLOG_BAR_PAD_X && a.right() < size[0], "{kind:?} {size:?}: {n} is inside: {a:?}");
                    for (o, b) in &bar[i + 1..] {
                        assert!(!a.intersects(*b), "{kind:?} notebook {notebook} {size:?}: {n} and {o} overlap");
                    }
                }
                assert!(rect_of(&r, "editor").width() >= 160.0, "{kind:?} {size:?}: the text keeps room: {:?}", rect_of(&r, "editor"));
            }
            close(&mut r);
        }
    }
}

#[test]
fn ed_pop_out_and_dock_back_keep_the_text_and_the_app_stays_usable() {
    let mut r = plain("ed_pop");
    // without windows there is no button
    open(&mut r, Kind::Sql);
    assert!(!r.app.shell6.step_editor_rects.iter().any(|(n, _)| n == sw::POP_OUT));
    with_windows(&mut r, 1100.0, 700.0);
    r.draw(2);
    set_text(&mut r, "SELECT Branch FROM self");
    assert_eq!(window_frames(&mut r, 3), 0);
    click(&mut r, sw::POP_OUT);
    assert!(r.app.editor_popped());
    assert!(window_frames(&mut r, 3) >= 3);
    WIN.with(|x| assert!(x.borrow().title.ends_with("SQL IDE: Loans"), "{}", x.borrow().title));
    assert_eq!(rect_of(&r, "editor").width(), 1100.0, "the text fills the window");
    // Escape in the app window is not the editor's
    r.step(vec![egui::Event::Key { key: egui::Key::Escape, physical_key: Some(egui::Key::Escape), pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
    r.draw(2);
    assert!(r.app.editor_popped());
    // it runs in its window
    win_press(&mut r, qw::RUN);
    assert!(matches!(pane(&r), Pane::Sql(p) if p.total_rows == 3));
    win_press(&mut r, qw::SAVE_STEP);
    assert_eq!(r.app.tabs[0].steps.len(), 2);
    // the same editor asked for again comes to the front; another takes its place and its window, the query kept
    r.app.run_command(&r.ctx, CommandId::SqlEditor);
    r.draw(2);
    assert!(matches!(pane(&r), Pane::Message { ok: true, .. }), "it was not opened again");
    open(&mut r, Kind::Steps);
    assert!(r.app.editor_popped());
    assert_eq!(r.app.project.saved_code[0].cells[0].text, "SELECT Branch FROM self");
    open(&mut r, Kind::Sql);
    // Dock back, then the window's own close button
    win_click(&mut r, sw::DOCK);
    assert!(!r.app.editor_popped() && r.app.shell6.step_editor.is_some());
    assert_eq!(window_frames(&mut r, 2), 0);
    assert_eq!(saved(&r).window, Some([100.0, 50.0, 1100.0, 700.0]), "where it was is kept");
    click(&mut r, sw::POP_OUT);
    WIN.with(|x| x.borrow_mut().close = true);
    r.draw(3);
    assert!(!r.app.editor_popped() && r.app.shell6.step_editor.as_ref().is_some_and(|e| e.text == "SELECT Branch FROM self"));
    // closing the editor closes the window
    click(&mut r, sw::POP_OUT);
    win_click(&mut r, sw::CLOSE);
    assert!(r.app.shell6.step_editor.is_none());
    assert_eq!(window_frames(&mut r, 2), 0);
}

#[test]
fn ed_a_query_never_runs_on_another_table_when_its_own_is_closed() {
    let mut r = plain("ed_closed");
    with_windows(&mut r, 1100.0, 700.0);
    // a second table, in front once the first is closed
    let src = r.app.tabs[0].source.clone();
    crate::ui::tests::open_tab(&mut r.app, src, vec![]);
    r.app.tabs[1].title = "Other".into();
    r.app.active_tab = 0;
    open(&mut r, Kind::Sql);
    click(&mut r, sw::POP_OUT);
    r.app.close_tab(0);
    r.draw(2);
    assert_eq!(r.app.tabs[r.app.active_tab].title, "Other");
    for button in [qw::RUN, qw::SAVE_STEP, qw::OPEN_TAB] {
        win_press(&mut r, button);
        assert!(matches!(pane(&r), Pane::Message { ok: false, ref text } if *text == qw::table_closed("Loans")), "{button}: {:?}", pane(&r));
    }
    assert!(r.app.tabs.len() == 1 && r.app.tabs[0].steps.is_empty(), "nothing was put on the other table");
}

#[test]
fn ed_steps_text_follows_the_project_and_never_undoes_a_change_made_beside_it() {
    let mut r = plain("ed_steps");
    with_windows(&mut r, 1200.0, 700.0);
    open(&mut r, Kind::Steps);
    click(&mut r, sw::POP_OUT);
    let round = |column: &str, places| TransformStep::RoundColumn { column: column.into(), mode: micro_parquet::round::RoundMode::Nearest, places };
    // nobody typed: the text shows the step added in the app window
    r.app.active_tab = 0;
    r.app.push_step_to_active_tab(round("Rate_Pct", 1), false);
    r.draw(4);
    let text = |r: &Rig| r.app.shell6.step_editor.as_ref().expect("open").text.clone();
    assert!(text(&r).contains("\"Rate_Pct\", 1)"), "{}", text(&r));
    // typed text is left alone, and Apply refuses when a step was added meanwhile
    let typed = text(&r).replace("\"Balance\", 2)", "\"Balance\", 0)");
    r.app.shell6.step_editor.as_mut().expect("open").text = typed.clone();
    r.app.push_step_to_active_tab(round("Rate_Pct", 0), false);
    r.draw(4);
    assert_eq!(text(&r), typed);
    win_press(&mut r, sw::APPLY);
    assert!(matches!(pane(&r), Pane::Outdated), "{:?}", pane(&r));
    assert_eq!(r.app.tabs[0].steps.len(), 3, "nothing was applied");
    // the project can't be closed over it either
    r.app.project.active = true;
    r.app.run_command(&r.ctx, CommandId::ProjectClose);
    r.draw(2);
    assert!(!r.app.tabs.is_empty() && r.app.status_message == sw::UNAPPLIED, "{}", r.app.status_message);
    // the project as it is now, the change made again: it applies
    win_press(&mut r, sw::RELOAD);
    let now = text(&r);
    assert!(now.contains("\"Rate_Pct\", 0)") && now.contains("\"Balance\", 2)"), "{now}");
    r.app.shell6.step_editor.as_mut().expect("open").text = now.replace("\"Balance\", 2)", "\"Balance\", 0)");
    win_press(&mut r, sw::APPLY);
    assert!(matches!(&r.app.tabs[0].steps[0], TransformStep::RoundColumn { places: 0, .. }) && r.app.tabs[0].steps.len() == 3, "{:?}", r.app.tabs[0].steps);
    r.draw(2);
    assert!(r.app.shell6.step_editor.is_none() && !r.app.shell6.editor_window.out);
}

#[test]
fn ed_a_nickname_asked_for_in_the_window_is_given_there() {
    let mut r = plain("ed_nick");
    with_windows(&mut r, 1100.0, 700.0);
    let src = r.app.tabs[0].source.clone();
    crate::ui::tests::open_tab(&mut r.app, src, vec![]);
    r.app.tabs[1].title = "Branches".into();
    r.app.active_tab = 0;
    r.app.settings.editors.sql.helper = true;
    open(&mut r, Kind::Sql);
    click(&mut r, sw::POP_OUT);
    win_click(&mut r, "nickname:Branches");
    assert!(r.app.shell6.nickname.is_some() && r.app.shell6.editor_window.dialog_here);
    let texts = WIN.with(|x| crate::ui::layout_tests::collect_painted(&x.borrow().out.as_ref().expect("drawn").shapes));
    assert!(texts.texts.iter().any(|t| t.0.contains("Branches")), "the dialog is in the editor's window");
    r.app.shell6.nickname = None;
    r.draw(2);
    assert!(!r.app.shell6.editor_window.dialog_here);
}

#[test]
fn ed_write_shots() {
    if std::env::var("ED_WRITE_SHOTS").is_err() {
        return;
    }
    let _pack = crate::ui::v6_p2_tests::pack_lock();
    let py = crate::ui::ds0_harness::python_bin().expect("ED_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-ed-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&dir).expect("folder");
    for dark in [false, true] {
        let write = |ctx: &egui::Context, out: egui::FullOutput, name: &str| {
            let json = std::env::temp_dir().join(format!("ed_{}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(ctx, out, &json, dark);
            let png = dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
            let _ = std::fs::remove_file(&json);
        };
        let mut r = rig("ed_shot", dark);
        r.app.settings.editors = Default::default();
        close(&mut r);
        with_windows(&mut r, 1200.0, 760.0);
        r.app.shell6.notebook_style = false;
        let query = "-- Total by branch\nSELECT Branch, COUNT(*) AS Accounts, SUM(Balance) AS Total\nFROM self\nGROUP BY Branch\nHAVING SUM(Balance) > 1000000\nORDER BY SUM(Balance) DESC\nLIMIT 10\n";
        for (kind, name) in [(Kind::Sql, "Sql"), (Kind::Steps, "Steps"), (Kind::Python, "Python")] {
            open(&mut r, kind);
            if kind == Kind::Sql {
                set_text(&mut r, query);
            }
            for all in [false, true] {
                r.app.shell6.step_editor.as_mut().expect("open").show = EditorPanels { list: all, helper: all, result: all, help: all };
                r.draw(3);
                let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
                write(&r.ctx, out, &format!("{name}-{}", if all { "all-panels" } else { "text-only" }));
            }
            if kind == Kind::Sql {
                r.app.shell6.editor_window.out = true;
                r.draw(3);
                win_press(&mut r, qw::RUN);
                r.draw(2);
                let out = WIN.with(|x| x.borrow_mut().out.take()).expect("window");
                write(&r.ctx, out, "Sql-own-window");
            }
            close(&mut r);
        }
    }
}
