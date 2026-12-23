//! v6 S2: the Home page against the prototype (Pivotry-v6.html, renderHomeWorkspace): the recent-project cards from the files'
//! own facts, the pills that open Stack, Batch and the direct convert, the What's new window, and the sizes the prototype gives.
//! `S2_WRITE_SHOTS=1` writes the pictures (light and dark) to `target/v6-s2-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::{click_text, Rig};
use crate::ui::tests::{settle, test_app};
use crate::ui::v6::home::{age_words, greeting, size_words, RecentBadge};
use micro_parquet::shell6::Panel6;

fn home_rig(name: &str, ppp: f32, w: f32, h: f32, dark: bool) -> Rig {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    let (ctx, input) = screen(ppp, w, h);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let mut rig = Rig { app, ctx, input, what: name.to_string() };
    rig.draw(2);
    rig.app.activate_panel6(Panel6::Home);
    rig
}

/// Four project files with different sizes, so the cards have something to say.
fn make_recent(rig: &mut Rig) {
    let dir = rig.app.paths.root_dir.join("Treasury");
    std::fs::create_dir_all(&dir).unwrap();
    let mut paths = Vec::new();
    for (name, bytes) in [("ALCO_Deposits_FY26_Q4", 2_400_000usize), ("Treasury_FX_Gap_Nov26", 148_000), ("Branch_CASA_Scorecard", 64_000), ("Board_Pack_Q3_Audit", 12_000)] {
        let p = dir.join(format!("{name}.mpproj"));
        std::fs::write(&p, vec![b'x'; bytes]).unwrap();
        paths.push(p.display().to_string());
    }
    rig.app.settings.recent_projects = paths;
}

fn rect_of(rig: &Rig, name: &str) -> egui::Rect {
    rig.app.shell6.home_rects.iter().find(|(n, _)| n == name).map(|(_, r)| *r).unwrap_or_else(|| panic!("{}: block '{name}' is drawn: {:?}", rig.what, rig.app.shell6.home_rects))
}

#[test]
fn s2_the_words_for_age_size_and_greeting() {
    assert_eq!(age_words(30), "Just now");
    assert_eq!(age_words(60), "1 minute ago");
    assert_eq!(age_words(2 * 3600), "2 hours ago");
    assert_eq!(age_words(2 * 86_400), "2 days ago");
    assert_eq!(age_words(7 * 86_400), "1 week ago");
    assert_eq!(age_words(70 * 86_400), "2 months ago");
    assert_eq!(size_words(12_000), "12 KB");
    assert_eq!(size_words(2_400_000), "2.4 MB");
    assert_eq!(size_words(10), "1 KB", "a tiny file is never 0 KB");
    assert_eq!((greeting(9), greeting(14), greeting(21)), ("Good morning", "Good afternoon", "Good evening"));
}

#[test]
fn s2_recent_cards_are_the_prototype_s_four_across_with_the_126_px_height() {
    let mut rig = home_rig("s2_recent", 1.25, 1536.0 / 1.25, 864.0 / 1.25, false);
    make_recent(&mut rig);
    rig.app.shell6.rail_collapsed = true;
    rig.draw(4);
    let cards: Vec<egui::Rect> = (0..4).map(|i| rect_of(&rig, &format!("Recent {i}"))).collect();
    for (i, r) in cards.iter().enumerate() {
        assert!((r.height() - 126.0).abs() < 0.5, "card {i} is min-h-[126px]: {r:?}");
        assert!((r.top() - cards[0].top()).abs() < 0.5, "four across, one row: {cards:?}");
        assert!((r.width() - cards[0].width()).abs() <= 1.0, "equal widths: {cards:?}");
    }
    for pair in cards.windows(2) {
        assert!((pair[1].left() - pair[0].right() - 10.9375).abs() < 1.0, "gap-3.5 is 10.9 px on the prototype's 12.5 px page: {pair:?}");
    }
    let head = rect_of(&rig, "Head");
    assert!(head.width() <= 1140.5, "max-w-[1140px]: {head:?}");
    // the page is centred between the rail (48 px folded) and the window's edge, never narrower than the room less 2 x 32 px
    let screen = rig.ctx.content_rect();
    assert!(((head.left() - 48.0) - (screen.right() - head.right())).abs() < 1.0, "centred: {head:?} in {screen:?}");
    assert!(head.left() - 48.0 >= 25.0 - 0.5, "at least px-8 = 25 px each side: {head:?}");
    // from the files: the open project's card is first when it is the open one; the others say how old they are
    let view = rig.app.home_view(1000.0);
    assert_eq!(view.recent.len(), 4);
    assert!(view.recent.iter().all(|c| c.badge == RecentBadge::Saved));
    assert_eq!(view.recent[0].name, "ALCO_Deposits_FY26_Q4");
    assert_eq!(view.recent[0].meta, "2.4 MB \u{b7} Treasury", "the size and the folder come from the file");
    assert_eq!(view.recent[0].updated, "Just now");
}

#[test]
fn s2_a_missing_project_file_says_so_and_does_not_open() {
    let mut rig = home_rig("s2_missing", 1.0, 1100.0, 700.0, false);
    rig.app.settings.recent_projects = vec![rig.app.paths.root_dir.join("Gone.mpproj").display().to_string()];
    rig.draw(3);
    let view = rig.app.home_view(1000.0);
    assert_eq!(view.recent[0].badge, RecentBadge::Missing);
    let r = rect_of(&rig, "Recent 0");
    let before = rig.app.project.active;
    rig.click(r.center());
    rig.draw(2);
    assert_eq!(rig.app.project.active, before, "a click on a missing file opens nothing");
}

#[test]
fn s2_the_pills_open_stack_batch_and_the_whats_new_window() {
    let mut rig = home_rig("s2_pills", 1.0, 1400.0, 800.0, false);
    let p = rig.draw(3);
    click_text(&mut rig, &p, "Stack / merge files", egui::Rect::EVERYTHING);
    rig.draw(2);
    assert!(matches!(rig.app.active_tool, ActiveToolModal::StackFiles), "Stack / merge files opens the stacker");
    rig.app.active_tool = ActiveToolModal::None;
    let p = rig.draw(2);
    click_text(&mut rig, &p, "Batch folder converter", egui::Rect::EVERYTHING);
    rig.draw(2);
    assert!(rig.app.batch_modal.open, "Batch folder converter opens the batch dialog");
    rig.app.batch_modal.open = false;
    let p = rig.draw(2);
    click_text(&mut rig, &p, "What's new in this version", egui::Rect::EVERYTHING);
    rig.draw(2);
    assert!(rig.app.shell6.whats_new_open);
    let p = rig.draw(2);
    assert!(p.boxes.iter().any(|(t, _)| t.contains("Changed: egui workarounds")), "the window lists what egui could not match");
}

#[test]
fn s2_auto_explore_needs_an_open_table_and_samples_open_with_the_toggle() {
    let mut rig = home_rig("s2_explore", 1.0, 1400.0, 800.0, false);
    assert!(rig.app.home_view(1.0).stats.is_none(), "no table: no totals");
    let p = rig.draw(3);
    click_text(&mut rig, &p, "Try sample projects", egui::Rect::EVERYTHING);
    rig.draw(3);
    assert!(rig.app.shell6.home_samples_open);
    let samples = rig.app.shell6.home_rects.iter().filter(|(n, _)| n.starts_with("Sample ")).count();
    assert_eq!(samples, micro_parquet::samples::SampleDataset::ALL.len());
    let first = rig.app.shell6.home_rects.iter().find(|(n, _)| n.starts_with("Sample ")).map(|(_, r)| *r).unwrap();
    rig.click(first.center());
    rig.draw(3);
    assert_eq!(rig.app.tabs.len(), 1, "a sample card loads the sample as a table");
    assert!(rig.app.home_view(2.0).stats.is_some_and(|s| s.rows > 0), "its rows are counted by the engine");
}

#[test]
fn s2_write_the_pictures() {
    if std::env::var("S2_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("S2_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-s2-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).unwrap();
    for (dark, with_table) in [(false, false), (true, false), (false, true)] {
        let mut rig = home_rig(&format!("s2_shot_{dark}_{with_table}"), 1.25, 1536.0 / 1.25, 820.0, dark);
        if with_table {
            let src = crate::ui::tests::parquet_source(&rig.app.paths.root_dir.clone(), if micro_parquet::edition::HAS_BANKING { "loans" } else { "sales" }, crate::ui::ds0_harness::canonical_frame());
            crate::ui::tests::open_tab(&mut rig.app, src, vec![]);
            rig.draw(2);
            rig.app.activate_panel6(Panel6::Home);
        }
        make_recent(&mut rig);
        rig.app.settings.recent_projects.truncate(4);
        rig.app.shell6.rail_collapsed = true;
        rig.app.shell6.home_samples_open = true;
        rig.draw(3);
        settle(&mut rig.app);
        let out = rig.ctx.run_ui(rig.input.clone(), |c| rig.app.frame_ui(c));
        let json = std::env::temp_dir().join(format!("s2_{}_{dark}.json", std::process::id()));
        crate::ui::render_tests_r::dump_output(&rig.ctx, out, &json, dark);
        let png = out_dir.join(format!("Home{}{}.png", if with_table { "-table" } else { "" }, if dark { "-dark" } else { "" }));
        let r = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }
}
