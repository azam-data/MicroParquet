//! v6 S1, the owner's 19 Dec rule: the shell matches the v6 prototype (Pivotry-v6.html). These tests pin the prototype's colours,
//! the top bar's sizes, the name box and the rail's geometry.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::tests::{open_tab, parquet_source, settle, test_app};
use micro_parquet::design::{derive_palette, Rgb, ThemeSpec};

fn rig(name: &str, folded: bool) -> (MicroParquetApp, egui::Context, egui::RawInput) {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.shell6.rail_collapsed = folded;
    let src = parquet_source(&app.paths.root_dir.clone(), "loans", crate::ui::ds0_harness::canonical_frame());
    open_tab(&mut app, src, vec![]);
    let (ctx, input) = screen(1.25, 1536.0 / 1.25, 864.0 / 1.25);
    theme::apply_ui_theme(&ctx, false, 1.0);
    for _ in 0..3 {
        settle(&mut app);
        let _ = ctx.run_ui(input.clone(), |c| app.frame_ui(c));
    }
    (app, ctx, input)
}

#[test]
fn s1_the_palette_is_the_prototype_s_in_light_and_dark() {
    let hex = |s: &str| Rgb::from_hex(s).expect("hex");
    let spec = ThemeSpec::default();
    let (l, _) = derive_palette(&spec, false);
    assert_eq!((l.surfaces.canvas, l.surfaces.surface, l.surfaces.surface_sunken), (hex("#F8FAFC"), hex("#FFFFFF"), hex("#F1F5F9")));
    assert_eq!((l.lines.border_subtle, l.lines.border_strong), (hex("#E2E8F0"), hex("#CBD5E1")));
    assert_eq!((l.text.primary, l.text.secondary, l.text.tertiary), (hex("#0F172A"), hex("#475569"), hex("#64748B")));
    let (d, _) = derive_palette(&spec, true);
    assert_eq!((d.surfaces.canvas, d.surfaces.surface, d.surfaces.surface_sunken, d.surfaces.surface_raised), (hex("#0B1117"), hex("#111923"), hex("#172230"), hex("#1C2938")));
    assert_eq!((d.lines.border_subtle, d.lines.border_strong), (hex("#243040"), hex("#334357")));
    assert_eq!((d.text.primary, d.text.secondary), (hex("#F1F5F9"), hex("#94A3B8")));
    // the edition's accent: Pivotry teal 0F766E / 2DD4BF, MicroParquet royal blue 1F5FAD / amber E8A33D
    let (light, dark) = if micro_parquet::edition::HAS_BANKING { ("#1F5FAD", "#E8A33D") } else { ("#0F766E", "#2DD4BF") };
    assert_eq!((l.brand.brand, d.brand.brand), (hex(light), hex(dark)));
}

#[test]
fn s1_the_top_bar_items_have_the_prototype_s_sizes() {
    let (app, _, _) = rig("s1_sizes", true);
    let bar = |n: &str| app.ws.bar_rects.iter().find(|(m, _)| m == n).map(|(_, r)| *r).unwrap_or_else(|| panic!("the bar has {n}"));
    let near = |a: f32, b: f32| (a - b).abs() < 0.6;
    let search = bar("Search");
    assert!(near(search.width(), 210.0) && near(search.height(), 25.0), "search 210 x 25: {search:?}");
    assert!(near(bar("Mark").width(), 20.0), "logo 20 px: {:?}", bar("Mark"));
    assert!(near(bar("Project").width(), 185.0), "name box 185 px: {:?}", bar("Project"));
    let undo = bar("Undo");
    assert!(near(undo.width(), 28.0) && near(undo.height(), 24.0), "undo 28 x 24: {undo:?}");
    // the switches: 11 px text * 1.5 + 2 x 2 px padding + 2 x 2 px track padding + 2 x 1 px border
    for n in ["Mode", "Theme"] {
        assert!(near(bar(n).height(), 26.5), "{n} switch height: {:?}", bar(n));
    }
    assert!(bar("Mark").right() < bar("Name").left() && bar("Name").right() < bar("Project").left(), "Pivotry / name, left to right");
}

#[test]
fn s1_the_name_box_renames_the_project_and_its_file() {
    use crate::ui::v6::project_name::check_project_name;
    assert!(check_project_name("  ").is_err());
    assert!(check_project_name("a/b").is_err());
    assert_eq!(check_project_name("  ALCO Q4 ").as_deref(), Ok("ALCO Q4"));
    let mut app = test_app("s1_rename_project");
    let dir = app.paths.root_dir.join("projects_s1");
    std::fs::create_dir_all(&dir).expect("dir");
    let old = dir.join(format!("Old.{}", micro_parquet::project::PROJECT_EXT));
    std::fs::write(&old, "{}").expect("file");
    std::fs::write(dir.join(format!("Taken.{}", micro_parquet::project::PROJECT_EXT)), "{}").expect("file");
    app.project.active = true;
    app.project.path = Some(old.clone());
    app.project.name = "Old".into();
    assert!(app.rename_project("Taken").is_err(), "a name already in the folder is refused");
    assert!(old.exists());
    app.rename_project("ALCO Q4").expect("renamed");
    let new = dir.join(format!("ALCO Q4.{}", micro_parquet::project::PROJECT_EXT));
    assert!(new.exists() && !old.exists(), "the file is renamed in its folder");
    assert_eq!((app.project.name.as_str(), app.project.path.as_deref()), ("ALCO Q4", Some(new.as_path())));
    assert_eq!(app.project.step_log.last().map(|l| l.change.as_str()), Some("Rename the project from 'Old' to 'ALCO Q4'"));
    // a project with no file yet keeps the name for its first save
    let mut app = test_app("s1_rename_unsaved");
    app.project.active = true;
    app.project.name = "Untitled".into();
    app.rename_project("Deposits").expect("renamed");
    assert!(app.project.name == "Deposits" && app.project.dirty);
}

#[test]
fn s1_the_rail_items_have_the_prototype_s_geometry() {
    for folded in [false, true] {
        let (app, _, _) = rig(&format!("s1_rail_{folded}"), folded);
        let w = if folded { 48.0 } else { 172.0 };
        assert!(!app.ws.rail_rects.is_empty());
        for (v, r) in &app.ws.rail_rects {
            // 6 px in from each side (and 1 px of border on the right), 32 px high
            assert!((r.left() - 6.0).abs() < 0.6 && (r.width() - (w - 1.0 - 12.0)).abs() < 0.6 && (r.height() - 32.0).abs() < 0.6, "folded={folded}: {v:?} {r:?}");
        }
        let ask = app.assistant.rail_rect.expect("Ask AI is on the rail");
        assert!(ask.top() > app.ws.rail_rects.iter().map(|(_, r)| r.bottom()).fold(0.0, f32::max), "folded={folded}: Ask AI is at the bottom: {ask:?}");
    }
}
