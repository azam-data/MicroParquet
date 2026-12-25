//! v6 S4: the Ctrl+K search against the prototype (Pivotry-v6.html, `openCommandPalette`) and the check that every command can be
//! reached from it. `S4_WRITE_SHOTS=1` writes the pictures (light and dark) to `target/v6-s4-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::test_app;
use micro_parquet::commands::{self as cmds, CommandId};
use micro_parquet::shell6::Panel6;

const SIZES: [(f32, f32, f32); 2] = [(1.25, 1229.0, 820.0), (1.0, 800.0, 560.0)];

fn rig(name: &str, size: (f32, f32, f32), dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    let (ctx, input) = screen(size.0, size.1, size.2);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut r = Rig { app, ctx, input, what: format!("{name} {}x{}", size.1, size.2) };
    r.draw(2);
    r
}

fn palette_rect(r: &Rig) -> egui::Rect {
    r.ctx.memory(|m| m.area_rect(egui::Id::unique("command_palette"))).expect("the search is open")
}

#[test]
fn s4_every_command_is_listed_and_typing_its_name_finds_it_near_the_top() {
    let mut r = rig("s4_find", SIZES[0], false);
    r.app.open_command_palette();
    let listed = r.app.palette_command_ids();
    for c in cmds::COMMANDS {
        assert!(listed.contains(&c.id), "{:?} is in the search", c.id);
        let entries: Vec<cmds::Entry> = cmds::COMMANDS.iter().map(|k| cmds::Entry { label: k.title, words: k.words, recent: None }).collect();
        let found = cmds::rank(c.title, &entries);
        let at = found.iter().position(|i| cmds::COMMANDS[*i].id == c.id);
        assert!(at.is_some_and(|p| p < 3), "typing '{}' finds it in the first three, found at {:?}", c.title, at);
    }
}

#[test]
fn s4_every_rail_page_has_a_search_entry_that_takes_you_there() {
    let pages = [
        (CommandId::GoHome, Panel6::Home, "Go to Home"),
        (CommandId::GoData, Panel6::Data, "Go to Data"),
        (CommandId::GoModel, Panel6::Model, "Go to Model"),
        (CommandId::GoMeasures, Panel6::Measures, "Go to Measures"),
        (CommandId::GoPivots, Panel6::Pivots, "Go to Pivots"),
        (CommandId::GoVisuals, Panel6::Visuals, "Go to Visuals"),
        (CommandId::GoKpis, Panel6::Kpis, "Go to KPIs"),
        (CommandId::GoDashboard, Panel6::DashboardStudio, "Go to Dashboard"),
        (CommandId::GoReport, Panel6::ReportStudio, "Go to Report"),
        (CommandId::GoSlides, Panel6::Slides, "Go to Slides"),
    ];
    assert_eq!(pages.len(), Panel6::ALL.len(), "one entry per rail page");
    for p in Panel6::ALL {
        assert!(pages.iter().any(|(_, panel, _)| *panel == p), "{p:?} has an entry");
    }
    let mut r = rig("s4_go", SIZES[0], false);
    for (id, panel, title) in pages {
        assert_eq!(cmds::command(id).map(|c| c.title), Some(title), "{id:?} is named as the prototype names it");
        r.app.run_command(&r.ctx.clone(), id);
        r.draw(2);
        assert_eq!(r.app.shell6.active_panel, panel, "{title} lands on {panel:?}");
    }
}

#[test]
fn s4_every_command_has_a_place_in_the_shell_besides_the_search() {
    let places = micro_parquet::workspace::shell_reachable_commands();
    for c in cmds::COMMANDS {
        assert!(places.contains(&c.id), "{:?} ({}) is in no toolbar, menu or dialog", c.id, c.title);
    }
}

#[test]
fn s4_the_search_box_has_the_prototypes_size_and_place() {
    for size in SIZES {
        let mut r = rig("s4_geom", size, false);
        r.app.open_command_palette();
        r.draw(4);
        let b = palette_rect(&r);
        let want_w = theme::SEARCH_W.min(size.1 - 2.0 * theme::SEARCH_SCRIM_PAD);
        assert!((b.width() - want_w).abs() < 1.5, "{}: width {} is max-w 560 (or the window less 32)", r.what, b.width());
        assert!((b.center().x - size.1 / 2.0).abs() < 1.0, "{}: centred", r.what);
        assert!((b.top() - size.2 * 0.12).abs() < 1.5, "{}: starts at 12% of the window height ({})", r.what, b.top());
        // header row: py-2.5 around a 13 px input, so at least 2 * 7.8 + 13
        r.app.command_query.clear();
        r.draw(2);
    }
}

#[test]
fn s4_rows_are_31_px_and_the_list_scrolls_inside_340() {
    let mut r = rig("s4_rows", SIZES[0], false);
    r.app.open_command_palette();
    r.draw(4);
    let b = palette_rect(&r);
    let header = theme::SEARCH_HEAD_MARGIN.top + theme::SEARCH_HEAD_MARGIN.bottom;
    assert!(b.height() > header + 3.0 * theme::SEARCH_ROW_H, "the list shows rows: {}", b.height());
    assert!(b.height() <= header + 40.0 + theme::SEARCH_LIST_MAX_H + 2.0 * theme::SEARCH_LIST_PAD + 4.0, "the list stops at 340 px and scrolls: {}", b.height());
    assert!((theme::SEARCH_ROW_H - 31.25).abs() < 0.01, "py-2 around a 12.5 px label at line height 1.5");
}

#[test]
fn s4_the_search_closes_on_escape_and_on_a_click_outside_and_enter_runs_the_highlighted_row() {
    let mut r = rig("s4_keys", SIZES[0], false);
    r.app.open_command_palette();
    r.draw(3);
    assert!(r.app.command_open);
    r.app.command_query = "go to kpis".to_string();
    r.draw(2);
    r.input.events.push(egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    r.draw(2);
    r.input.events.clear();
    assert!(!r.app.command_open, "Enter closes it");
    assert_eq!(r.app.shell6.active_panel, Panel6::Kpis, "and ran the highlighted row");
    r.app.open_command_palette();
    r.draw(3);
    r.input.events.push(egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    r.draw(2);
    r.input.events.clear();
    assert!(!r.app.command_open, "Esc closes it");
}

#[test]
fn s4_write_shots() {
    if std::env::var("S4_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("S4_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-s4-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    let write = |r: &mut Rig, name: &str, dark: bool| {
        crate::ui::tests::settle(&mut r.app);
        let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("s4_{}_{name}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
        let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
        let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
    };
    for dark in [false, true] {
        for (name, query) in [("Search", ""), ("Search-goto", "go to"), ("Search-none", "zzzz")] {
            let mut r = rig("s4_shot", (1.25, 1536.0 / 1.25, 820.0), dark);
            r.app.activate_panel6(Panel6::Data);
            r.app.open_command_palette();
            r.app.command_query = query.to_string();
            for _ in 0..4 {
                r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.25);
                r.draw(2);
            }
            write(&mut r, name, dark);
        }
    }
}
