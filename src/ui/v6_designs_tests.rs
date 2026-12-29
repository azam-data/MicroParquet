//! The design gallery on the screen: its four tabs, a design from the gallery to the Visuals page and the dashboard and back, a whole
//! page, "Save as my design", and Undo. `DESIGNS_WRITE_SHOTS=1` writes pictures to `target/designs-shots/<edition>/`.

use super::v6_t4_tests::{rig, shot};
use super::v6_v1_tests::pump;
use crate::app::ActiveToolModal;
use crate::ui::render_tests_p4::Rig;
use crate::ui::theme;
use crate::ui::v6::design_view::words as view;
use crate::ui::v6::gallery::{words, GalleryTab};
use crate::ui::v6::gallery_parts::words as parts;
use micro_parquet::charts::extended::is_design;
use micro_parquet::dashboard::{DashItemKind, ItemData};
use micro_parquet::designs::{self, samples, LookKind};
use micro_parquet::shell6::Panel6;

/// The app with the tables of the samples open, on the Visuals page.
fn open(name: &str, tables: &[&str], dark: bool) -> Rig {
    let mut r = rig(name, Panel6::Visuals, dark);
    for t in tables {
        let df = samples::table(t).expect("a sample");
        let n = df.height();
        r.app.open_in_memory_df(&title(t), df).expect("open");
        pump(&mut r, "the table", &|r| r.app.status_message == format!("Opened {} rows.", micro_parquet::models::format_with_commas(n as f64, 0)));
    }
    r.app.activate_panel6(Panel6::Visuals);
    let dir = std::env::temp_dir().join(format!("pivotry-ui-designs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    r.app.shell6.gallery.folder = Some(dir);
    r.draw(2);
    r
}

fn title(t: &str) -> String {
    let mut c = t.replace('_', " ");
    c.replace_range(..1, &t[..1].to_uppercase());
    c
}

fn at(r: &Rig, name: &str) -> Option<egui::Rect> {
    r.app.shell6.gallery.rects.iter().find(|(n, _)| n == name).map(|x| x.1)
}

fn press(r: &mut Rig, name: &str) {
    let p = at(r, name).unwrap_or_else(|| panic!("no '{name}' in the gallery: {:?}", r.app.shell6.gallery.rects.iter().map(|x| &x.0).collect::<Vec<_>>()));
    r.click(p.center());
    r.draw(2);
}

fn esc(r: &mut Rig) {
    let ev = |pressed| egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
    r.step(vec![ev(true), ev(false)]);
    r.draw(2);
}

/// Until nothing is being worked out or drawn.
fn settle(r: &mut Rig) {
    let before = std::time::Instant::now();
    let mut quiet = 0;
    while quiet < 3 {
        assert!(before.elapsed().as_secs() < 60, "{}: the drawings never came", r.what);
        let p = r.draw(1);
        let waits = r.app.shell6.gallery.work.busy() || p.boxes.iter().any(|(t, _)| t.starts_with("Drawing the") || t.starts_with("Reading") || t.starts_with("Calculating"));
        quiet = if waits { 0 } else { quiet + 1 };
        std::thread::sleep(std::time::Duration::from_millis(if waits { 20 } else { 5 }));
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.5);
    }
}

fn gallery(r: &mut Rig, tab: GalleryTab) {
    r.app.open_gallery(tab);
    r.draw(3);
    settle(r);
}

fn named(id: &str) -> &'static str {
    designs::find(id).expect("a design").name()
}

/// Clicks a design's card, found by its name.
fn pick(r: &mut Rig, id: &str) {
    r.app.shell6.gallery.search = named(id).to_string();
    r.draw(2);
    press(r, named(id));
}

fn page_rect(r: &Rig, name: &str) -> egui::Rect {
    r.app.ws.hint_rects.iter().find(|(n, _)| n == name).map(|x| x.1).unwrap_or_else(|| panic!("no '{name}' on the page: {:?}", r.app.ws.hint_rects.iter().map(|x| &x.0).collect::<Vec<_>>()))
}

fn texts(r: &mut Rig) -> Vec<String> {
    r.draw(1).boxes.into_iter().map(|b| b.0).collect()
}

#[test]
fn a_design_goes_to_the_visuals_page_changes_and_comes_back_with_undo() {
    let mut r = open("designs_visuals", &["accounts"], false);
    gallery(&mut r, GalleryTab::Designs);
    pick(&mut r, "wall");
    settle(&mut r);
    press(&mut r, words::TO_VISUALS);
    assert_eq!(r.app.active_tool, ActiveToolModal::None);
    settle(&mut r);
    let made = r.app.design_shown().expect("the design is on show").clone();
    assert!(is_design(&made.kind) && made.title == named("wall"));
    assert!(!made.tab.is_empty(), "it keeps its table");
    // its side panel has the width the Visuals panel was dragged to
    r.app.settings.visuals_panel_width = Some(400.0);
    r.draw(2);
    assert!((r.ctx.content_rect().right() - page_rect(&r, "Panel edge").left() - 400.0).abs() <= 1.0);
    r.app.settings.visuals_panel_width = None;
    r.draw(2);
    page_rect(&r, view::CHANGE);
    page_rect(&r, "Design paper");
    // another design in its place, from "Change design"
    let at = page_rect(&r, view::CHANGE).center();
    r.click(at);
    settle(&mut r);
    assert_eq!(r.app.shell6.gallery.base.id, "wall");
    pick(&mut r, "hundred");
    settle(&mut r);
    press(&mut r, words::CHANGE);
    settle(&mut r);
    assert_eq!(r.app.project.extended_charts.iter().filter(|c| is_design(&c.kind)).count(), 1, "in its place");
    assert_eq!(r.app.design_shown().and_then(|d| d.design.as_ref()).map(|u| u.id.as_str()), Some("hundred"));
    // Undo, twice: the first design again, then none
    r.app.undo_across_panels();
    r.draw(2);
    assert_eq!(r.app.design_shown().and_then(|d| d.design.as_ref()).map(|u| u.id.as_str()), Some("wall"));
    r.app.undo_across_panels();
    r.draw(2);
    assert!(r.app.design_shown().is_none());
    r.app.redo_across_panels();
    r.draw(2);
    assert!(r.app.design_shown().is_some());
}

#[test]
fn a_design_on_the_dashboard_is_titled_by_its_numbers() {
    let mut r = open("designs_dash", &["accounts"], false);
    gallery(&mut r, GalleryTab::Designs);
    pick(&mut r, "wall");
    settle(&mut r);
    press(&mut r, words::TO_DASHBOARD);
    settle(&mut r);
    pump(&mut r, "the card", &|r| r.app.dashboard_ui.items.values().any(|v| matches!(v.data, Some(ItemData::Extended(_)))));
    settle(&mut r);
    let item = r.app.project.dashboard.as_ref().expect("a dashboard").pages[r.app.dashboard_ui.page].items.last().expect("a card").clone();
    assert!(item.title_override.is_none());
    let Some(ItemData::Extended(e)) = r.app.dashboard_ui.items.get(&item.id).and_then(|v| v.data.clone()) else { panic!("no numbers") };
    let Some(micro_parquet::charts::extended::Drawing::G(d)) = e.own else { panic!("no design") };
    let shown = texts(&mut r);
    let start: String = d.say.chars().take(12).collect();
    assert!(shown.iter().any(|t| t.starts_with(&start)), "{start}: {shown:?}");
    assert_eq!(shown.iter().filter(|t| t.starts_with(&start)).count(), 2, "on the card and in the title box beside it; the drawing does not say it again");
}

#[test]
fn a_whole_page_takes_the_open_tables_and_says_what_is_missing() {
    let mut r = open("designs_page", &["accounts", "limits", "yield_curves"], false);
    gallery(&mut r, GalleryTab::Pages);
    let page = designs::pages().first().expect("a page");
    press(&mut r, page.name());
    settle(&mut r);
    let before = r.app.project.dashboard.as_ref().map_or(0, |d| d.pages.len());
    press(&mut r, words::ADD_PAGE);
    settle(&mut r);
    let dash = r.app.project.dashboard.clone().expect("a dashboard");
    assert!(dash.pages.len() >= before.max(1));
    let made = dash.pages.iter().find(|p| p.title == page.name()).expect("the page");
    assert_eq!(made.items.len(), page.figures.len() + page.tiles.len());
    let tab_of = |i: &micro_parquet::dashboard::DashItem| if let DashItemKind::Extended(c) = &i.kind { c.tab.clone() } else { panic!("not a design") };
    assert!(made.items.iter().any(|i| !tab_of(i).is_empty()), "the open tables are used");
    // the page as files
    use crate::ui::dashboard_export::ExportFormat;
    let dir = std::env::temp_dir().join(format!("pivotry-designs-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let mut whole = made.clone();
    whole.items.retain(|i| !tab_of(i).is_empty());
    for (f, end) in [(ExportFormat::Html, "html"), (ExportFormat::Pptx, "pptx"), (ExportFormat::Pdf, "pdf"), (ExportFormat::Excel, "xlsx")] {
        let path = dir.join(format!("page.{end}"));
        r.app.dashboard_ui.export_tab_path = Some(path.clone());
        r.app.export_one_page(whole.clone(), f).expect("starts");
        for _ in 0..400 {
            if path.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
            r.draw(1);
        }
        assert!(path.exists(), "{end}: {}", r.app.status_message);
        r.draw(2);
    }
    let page_html = std::fs::read_to_string(dir.join("page.html")).expect("the page");
    assert!(page_html.contains("Liquidity coverage (LCR)"), "a figure is named by its numbers");
    if let Ok(keep) = std::env::var("DESIGNS_KEEP_FILES") {
        std::fs::create_dir_all(&keep).expect("dir");
        for e in std::fs::read_dir(&dir).expect("files").flatten() {
            std::fs::copy(e.path(), std::path::Path::new(&keep).join(e.file_name())).expect("copy");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    // undone in one step
    r.app.undo_across_panels();
    r.draw(2);
    assert!(!r.app.project.dashboard.as_ref().is_some_and(|d| d.pages.iter().any(|p| p.title == page.name())));
}

#[test]
fn my_design_is_kept_and_deleted() {
    let mut r = open("designs_mine", &["accounts"], false);
    let dir = r.app.shell6.gallery.dir();
    gallery(&mut r, GalleryTab::Designs);
    pick(&mut r, "wall");
    settle(&mut r);
    press(&mut r, words::TO_VISUALS);
    settle(&mut r);
    let at = page_rect(&r, view::SAVE_MINE).center();
    r.click(at);
    r.draw(2);
    assert_eq!(designs::gallery::mine(&dir).len(), 1, "{}", r.app.status_message);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_tab_opens_and_the_full_size_picture_closes_first() {
    let mut r = open("designs_tabs", &["accounts"], false);
    for tab in [GalleryTab::Designs, GalleryTab::Pages, GalleryTab::Charts, GalleryTab::Recipes] {
        gallery(&mut r, tab);
        assert_eq!(r.app.active_tool, ActiveToolModal::ChartGallery);
    }
    gallery(&mut r, GalleryTab::Designs);
    press(&mut r, parts::FULL);
    assert!(r.app.shell6.gallery.full.is_some());
    esc(&mut r);
    r.draw(1);
    assert!(r.app.shell6.gallery.full.is_none() && r.app.active_tool == ActiveToolModal::ChartGallery, "Esc closes the picture, not the gallery");
    esc(&mut r);
    r.draw(1);
    assert_eq!(r.app.active_tool, ActiveToolModal::None);
}

/// The owner's finds of 27 Dec 2026. "+ New Visual" makes a plain chart; the gallery opens from its "More charts…", and a design taken
/// from there does not leave the empty chart behind.
#[test]
fn new_visual_is_a_plain_chart_and_more_charts_opens_the_gallery() {
    use crate::ui::v6::visuals::VisAct;
    use crate::ui::v6::visuals_inspector::InsAct;
    let mut r = open("designs_more", &["accounts"], false);
    let ctx = r.ctx.clone();
    r.app.apply_visual_act(&ctx, None, VisAct::NewVisual);
    r.draw(3);
    assert_eq!(r.app.active_tool, ActiveToolModal::None, "no window");
    let made = r.app.visual_entries().last().expect("a new visual").id;
    let more = |r: &mut Rig, id: u64| {
        r.app.apply_visual_act(&ctx, Some(id), VisAct::Inspector(InsAct::MoreCharts));
        r.draw(3);
        settle(r);
    };
    more(&mut r, made);
    assert_eq!((r.app.active_tool, r.app.shell6.gallery.tab), (ActiveToolModal::ChartGallery, GalleryTab::Designs));
    pick(&mut r, "wall");
    settle(&mut r);
    press(&mut r, words::TO_VISUALS);
    settle(&mut r);
    assert!(r.app.design_shown().is_some_and(|d| d.title == named("wall")), "{}", r.app.status_message);
    assert!(!r.app.visual_entries().iter().any(|e| e.id == made), "the design took its place");
    // a visual with fields on it stays
    let kept = super::v6_t4_tests::new_visual(&mut r);
    super::v6_u2_tests::fill_visual(&mut r.app, kept, "Branch", "Balance");
    r.draw(2);
    more(&mut r, kept);
    pick(&mut r, "hundred");
    settle(&mut r);
    press(&mut r, words::TO_VISUALS);
    settle(&mut r);
    assert!(r.app.visual_entries().iter().any(|e| e.id == kept));
}

/// The owner's screen (1920 pixels at 150%): the bar and the cards of every tab keep inside the list on the left.
#[test]
fn nothing_on_the_left_is_cut_at_its_right_edge() {
    let mut r = open("designs_left", &["accounts"], false);
    for (w, h) in [(1280.0, 672.0), (1100.0, 700.0), (1536.0, 864.0), (1920.0, 1008.0)] {
        r.input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h)));
        r.draw(3);
        for tab in [GalleryTab::Designs, GalleryTab::Pages, GalleryTab::Charts, GalleryTab::Recipes] {
            gallery(&mut r, tab);
            let win = r.app.chart_gallery.rects.window.expect("the window");
            let left = (win.width() * theme::DG_LEFT).max(theme::DG_LEFT_MIN).min(win.width() * 0.6);
            let edge = win.left() + left - theme::DG_SIDE;
            let on_left: Vec<_> = r.app.shell6.gallery.rects.iter().filter(|(_, x)| x.left() < edge && x.top() > win.top() + theme::DG_HEAD_H && x.bottom() < win.bottom() - 50.0).collect();
            assert!(on_left.len() > 2, "{tab:?} at {w}: {on_left:?}");
            for (name, x) in on_left {
                assert!(x.right() <= edge + 1.5, "{tab:?} at {w}: '{name}' ends at {} and the list at {edge}", x.right());
            }
        }
    }
}

/// Pictures of every new screen.
#[test]
fn designs_write_the_pictures() {
    if std::env::var("DESIGNS_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("DESIGNS_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/designs-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out).expect("dir");
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        let mut r = open(&format!("designs_shots_{mode}"), &["accounts", "limits", "yield_curves"], dark);
        let save = |r: &mut Rig, name: &str| {
            settle(r);
            shot(r, py, &out.join(format!("{name}-{mode}.png")), dark);
        };
        // the owner's screen: 1920 pixels at 150%
        let whole = r.input.screen_rect;
        r.input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 672.0)));
        gallery(&mut r, GalleryTab::Designs);
        save(&mut r, "owner-gallery");
        esc(&mut r);
        super::v6_t4_tests::new_visual(&mut r);
        save(&mut r, "owner-new-visual");
        r.input.screen_rect = whole;
        r.draw(2);
        for (tab, name) in [(GalleryTab::Pages, "pages"), (GalleryTab::Charts, "charts"), (GalleryTab::Recipes, "recipes"), (GalleryTab::Designs, "designs")] {
            gallery(&mut r, tab);
            save(&mut r, name);
        }
        press(&mut r, parts::FULL);
        save(&mut r, "full");
        esc(&mut r);
        press(&mut r, words::TO_VISUALS);
        save(&mut r, "visuals");
        let made = r.app.design_shown().cloned().expect("a design");
        r.app.design_to_dashboard(made).expect("a card");
        save(&mut r, "dashboard");
        gallery(&mut r, GalleryTab::Pages);
        r.app.shell6.gallery.base.look = LookKind::Blue;
        press(&mut r, words::ADD_PAGE);
        save(&mut r, "page-blue");
        r.app.dashboard_ui.v6.menu = Some(crate::ui::v6::dashboard_menus::Menu::Templates);
        save(&mut r, "templates");
    }
}
