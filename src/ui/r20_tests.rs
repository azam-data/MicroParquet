//! R20: fixes from the owner's app check (10 Dec 2026), at the office laptop's size (1366 × 768 at 125%): column lists have a
//! search box, a pivot built from the shelves stays in Visuals unless it is made a data source, "+" gives a new shelf view,
//! the saved visuals start folded and the tab's chart keeps its room, and the PDF table editor shows and changes the rows.

use crate::ui::ds0_harness::{add_chart_tab, canonical_frame, category_col, value_col};
use crate::ui::layout_tests::{collect_painted, Painted};
use crate::ui::pdf_maker::{MakerTool, RowHit, TableMaker};
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::tests::{open_tab, parquet_source, settle, test_app};
use micro_parquet::pdf_publications::{PdfScan, PdfTextBox};
use micro_parquet::pdf_table_maker::MarkedArea;
use micro_parquet::shell6::Panel6;
use micro_parquet::workspace::View;
use polars::prelude::{DataFrame, NamedFrom, Series};

/// The office laptop: 1366 × 768 pixels at 125%.
const LAPTOP: (f32, f32, f32) = (1.25, 1366.0 / 1.25, 768.0 / 1.25);

struct Rig {
    app: MicroParquetApp,
    ctx: egui::Context,
    input: egui::RawInput,
}

impl Rig {
    fn new(name: &str) -> Rig {
        let (ppp, w, h) = LAPTOP;
        let mut app = test_app(&format!("r20_{name}"));
        app.use_shell6_rail = true;
        app.num_format = micro_parquet::edition::default_number_format();
        app.show_steps_sidebar = false;
        let src = parquet_source(&app.paths.root_dir.clone(), "sales", canonical_frame());
        open_tab(&mut app, src, vec![]);
        app.show_steps_sidebar = false;
        let (ctx, input) = screen(ppp, w, h);
        theme::apply_ui_theme(&ctx, false, 1.0);
        let mut r = Rig { app, ctx, input };
        r.draw(2);
        r
    }

    fn run(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        let mut input = self.input.clone();
        input.events = events;
        settle(&mut self.app);
        let out = self.ctx.run(input, |c| self.app.frame_ui(c));
        settle(&mut self.app);
        out
    }

    fn draw(&mut self, n: usize) -> Painted {
        let mut last = None;
        for _ in 0..n {
            last = Some(self.run(Vec::new()));
        }
        collect_painted(&last.expect("a frame").shapes)
    }

    fn click(&mut self, pos: egui::Pos2) {
        self.run(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }]);
        self.run(vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
    }

    fn shelves(&mut self) {
        self.app.activate_panel6(Panel6::Visuals);
        self.app.shell6.shelf_rows = vec![category_col().to_string()];
        self.app.shell6.shelf_vals = vec![value_col().to_string()];
        self.app.shell6.sync_shelves_to_chart_studio();
        self.draw(4);
    }

    /// "Build Pivot from Shelves", then the builder's Create, with "Also add to Data" ticked or not. Returns the new tab's id.
    fn build_pivot(&mut self, add_to_data: bool) -> u64 {
        let before: Vec<u64> = self.app.tabs.iter().map(|t| t.id).collect();
        self.app.shelf_apply_to_pivot();
        self.draw(6);
        assert!(self.app.pivot_builder.from_shelves, "the builder knows it came from the shelves");
        let ask = self.app.pivot_builder.rects.buttons.iter().find(|(n, _)| n == "Add to Data").map(|(_, r)| *r);
        assert!(ask.is_some_and(|r| r.width() > 10.0), "the footer asks whether the pivot is a data source too");
        if add_to_data {
            self.click(ask.expect("checkbox").center());
            self.draw(2);
            assert!(self.app.pivot_builder.add_to_data, "the tick is taken");
        }
        let create = self.app.pivot_builder.rects.buttons.iter().find(|(n, _)| n == "Create pivot tab").map(|(_, r)| *r).expect("Create pivot tab");
        self.click(create.center());
        self.draw(6);
        self.app.tabs.iter().map(|t| t.id).find(|id| !before.contains(id)).expect("a pivot tab was made")
    }
}

fn texts(p: &Painted, text: &str) -> usize {
    p.boxes.iter().filter(|(t, _)| t == text).count()
}

#[test]
fn r20_the_shelves_add_menu_has_a_search_box_that_narrows_the_columns() {
    let mut r = Rig::new("search");
    // a table wide enough for the search box (both editions)
    let wide = DataFrame::new(
        ["Branch", "Zone", "Product Name", "Balance", "Rate", "Process Date", "Segment"]
            .iter()
            .map(|c| Series::new((*c).into(), &["a", "b"]).into())
            .collect(),
    )
    .expect("wide frame");
    let src = parquet_source(&r.app.paths.root_dir.clone(), "wide", wide);
    open_tab(&mut r.app, src, vec![]);
    r.draw(2);
    r.app.activate_panel6(Panel6::Visuals);
    let p = r.draw(3);
    let add = p.boxes.iter().filter(|(t, _)| t == "+ Add").map(|(_, rc)| *rc).min_by(|a, b| a.left().total_cmp(&b.left())).expect("+ Add on Rows");
    r.click(add.center());
    let p = r.draw(2);
    let zone_before = texts(&p, "Zone");
    assert!(zone_before >= 1 && texts(&p, "Process Date") >= 1, "the menu lists the columns");
    // the box has the focus when the menu opens: typing narrows the list at once
    r.run(vec![egui::Event::Text("proc".into())]);
    let p = r.draw(2);
    assert!(texts(&p, "Process Date") >= 1, "'proc' keeps Process Date");
    assert_eq!(texts(&p, "Zone"), zone_before - 1, "'proc' hides Zone in the menu");
    // a choice adds the column and closes the menu
    let at = p.boxes.iter().filter(|(t, _)| t == "Process Date").map(|(_, rc)| *rc).max_by(|a, b| a.top().total_cmp(&b.top())).expect("the match");
    r.click(at.center());
    r.draw(2);
    assert_eq!(r.app.shell6.shelf_rows, vec!["Process Date".to_string()], "the column found is added to Rows");
}

#[test]
fn r20_the_search_combo_stays_open_while_typing_and_filters() {
    let ctx = egui::Context::default();
    let cols: Vec<String> = ["Branch", "Zone", "Product Name", "Balance", "Rate", "Process Date", "Segment"].iter().map(|s| s.to_string()).collect();
    let mut value = String::new();
    let mut shown: Vec<String> = Vec::new();
    let frame = |events: Vec<egui::Event>, value: &mut String, shown: &mut Vec<String>| {
        let mut input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };
        input.events = events;
        let _ = ctx.run(input, |c| {
            egui::CentralPanel::default().show(c, |ui| {
                shown.clear();
                crate::ui::colpick::SearchCombo::from_id_salt("r20_combo").width(theme::CF_COMBO_W).selected_text(value.clone()).show_ui(ui, cols.len(), |ui, q| {
                    for c in cols.iter().filter(|c| crate::ui::colpick::hit(q, c)) {
                        shown.push(c.clone());
                        ui.selectable_value(value, c.clone(), c.as_str());
                    }
                });
            });
        });
    };
    frame(Vec::new(), &mut value, &mut shown);
    let button = egui::pos2(theme::CF_COMBO_W / 2.0 + 8.0, 18.0);
    let press = |pos| vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }];
    let release = |pos| vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }];
    frame(press(button), &mut value, &mut shown);
    frame(release(button), &mut value, &mut shown);
    frame(Vec::new(), &mut value, &mut shown);
    assert_eq!(shown.len(), cols.len(), "open, every column is listed");
    frame(vec![egui::Event::Text("da".into())], &mut value, &mut shown);
    frame(Vec::new(), &mut value, &mut shown);
    assert_eq!(shown, vec!["Process Date".to_string()], "typing filters the list (case does not matter)");
    assert!(value.is_empty(), "nothing is chosen by typing");
}

#[test]
fn r20_a_pivot_built_from_the_shelves_stays_in_visuals_unless_it_is_made_a_data_source() {
    let mut r = Rig::new("pivot");
    r.shelves();
    let kept = r.build_pivot(false);
    let idx = r.app.tabs.iter().position(|t| t.id == kept).expect("pivot tab");
    assert!(r.app.project.visual_only_ids.contains(&kept), "kept in Visuals by default");
    assert!(!r.app.tab_visible_in(View::Data, idx), "Data does not list it");
    assert!(r.app.tab_visible_in(View::Report, idx), "Visuals lists it");
    assert_eq!(r.app.shell6.active_panel, Panel6::Visuals, "the window stays in Visuals");
    // the library opens it in Visuals, and Send to ▸ Data makes it a data source after all
    let v = r.app.library_items(micro_parquet::shell6::VisualFilter::Pivots).into_iter().find(|v| r.app.visual_only(v)).expect("in the library");
    r.app.open_visual(&v);
    assert_eq!(r.app.shell6.active_panel, Panel6::Visuals);
    // the ticked choice: listed in Data too
    r.app.activate_panel6(Panel6::Visuals);
    r.app.active_tab = 0;
    r.app.ws.last_active = r.app.tabs.first().map(|t| t.id);
    r.shelves();
    let shared = r.build_pivot(true);
    let idx2 = r.app.tabs.iter().position(|t| t.id == shared).expect("second pivot");
    assert!(!r.app.project.visual_only_ids.contains(&shared));
    assert!(r.app.tab_visible_in(View::Data, idx2), "ticked: Data lists it as a data source");
}

#[test]
fn r20_plus_gives_a_new_view_from_the_shelves_after_a_pivot_took_its_place() {
    let mut r = Rig::new("fresh");
    r.shelves();
    let data_id = r.app.tabs[0].id;
    let pivot = r.build_pivot(false);
    assert_eq!(r.app.tabs.get(r.app.active_tab).map(|t| t.id), Some(pivot), "the new pivot is shown");
    r.app.fresh_shelf_view();
    r.draw(4);
    assert_eq!(r.app.tabs.get(r.app.active_tab).map(|t| t.id), Some(data_id), "back on the data tab");
    assert_eq!(r.app.shell6.active_panel, Panel6::Visuals, "still in Visuals");
    assert!(r.app.shell6.shelf_rows.is_empty() && r.app.shell6.shelf_vals.is_empty(), "with empty shelves");
    let p = r.draw(2);
    assert!(texts(&p, "Add a field to Rows or Columns and one to Values to see the chart.") == 1, "the shelf view says what to do");
}

#[test]
fn r20_saved_visuals_start_folded_and_a_chart_tab_keeps_its_room_on_the_laptop() {
    let mut r = Rig::new("room");
    let src = r.app.tabs[0].source.clone();
    let base = r.app.tabs[0].id;
    let chart = add_chart_tab(&mut r.app, &src, base);
    r.app.activate_panel6(Panel6::Visuals);
    r.app.active_tab = r.app.tabs.iter().position(|t| t.id == chart).expect("chart tab");
    let p = r.draw(6);
    assert!(p.boxes.iter().any(|(t, _)| t.starts_with("Saved visuals (")), "the list's heading is drawn");
    assert_eq!(texts(&p, "Open"), 0, "the list starts folded");
    let shown = crate::ui::chart_render::last_shown(&r.ctx, egui::Id::new(("chart_tab", chart))).expect("the tab's chart is drawn");
    assert!(shown.layout.message.is_none(), "the chart draws: {:?}", shown.layout.message);
    assert!(shown.rect.height() >= theme::VISUALS_MIN_CONTENT_H * 0.7, "the chart has room: {:?}", shown.rect);
}

fn tb(x: f64, y: f64, text: &str) -> PdfTextBox {
    PdfTextBox { page: 1, x, y, text: text.to_string(), w: text.len() as f64 * 4.0, size: 7.0 }
}

fn scan() -> PdfScan {
    let boxes = vec![
        tb(40.0, 700.0, "Bank"),
        tb(200.0, 700.0, "Deposit"),
        tb(40.0, 680.0, "Sonali Bank"),
        tb(200.0, 680.0, "1,234.50"),
        tb(40.0, 668.0, "Bangladesh Development"),
        tb(40.0, 658.0, "Bank Limited"),
        tb(200.0, 658.0, "300.00"),
        tb(40.0, 640.0, "Note: provisional"),
    ];
    PdfScan {
        path: std::path::PathBuf::from("r20.pdf"),
        issue: "r20".into(),
        pages: 1,
        page_sizes: [(1, (612.0, 792.0))].into_iter().collect(),
        boxes,
        rules: Vec::new(),
        trials: Vec::new(),
        recipe_dirs: Vec::new(),
    }
}

#[test]
fn r20_the_pdf_table_editor_shows_the_rows_and_joins_splits_and_leaves_them_out() {
    let s = scan();
    let mut m = TableMaker::new(&s, 1);
    m.set_area(&s, MarkedArea::from_corners(1, (30.0, 710.0), (300.0, 635.0)));
    m.refresh(&s);
    assert_eq!(m.row_bands().len(), 4, "Sonali, the two lines of one name, the note: {:?}", m.row_bands());
    m.tool = MakerTool::Rows;
    // a click on the line between "Bangladesh Development" and "Bank Limited" joins them
    let between = (668.0 - theme::PDF_ROW_BELOW_PT + 658.0 + theme::PDF_ROW_ABOVE_PT) / 2.0;
    let hit = m.row_hit(&s, between, 2.0, false).expect("a hit");
    assert_eq!(hit, RowHit::Between(658.0));
    m.row_click(&s, hit, false);
    m.refresh(&s);
    let g = m.preview.clone().expect("read").expect("a table");
    assert_eq!(g.rows.len(), 3, "{:?}", g.rows);
    assert!(g.rows.iter().any(|r| r[0] == "Bangladesh Development Bank Limited" && r[1] == "300.00"), "{:?}", g.rows);
    // a click between the two lines of the joined row splits it again (the join is taken back)
    let hit = m.row_hit(&s, 663.0, 2.0, false).expect("inside");
    assert_eq!(hit, RowHit::Inside(658.0));
    m.row_click(&s, hit, false);
    assert!(m.recipe.box_table.as_ref().expect("box").row_edits.is_empty(), "the join is taken back, not split on top");
    // a right-click leaves the note out, and again puts it back
    let note = m.row_hit(&s, 641.0, 2.0, true).expect("the note");
    m.row_click(&s, note, true);
    m.refresh(&s);
    let g = m.preview.clone().expect("read").expect("a table");
    assert!(!g.rows.iter().any(|r| r[0].starts_with("Note")), "left out: {:?}", g.rows);
    assert_eq!(m.row_bands().iter().filter(|b| b.left_out).count(), 1, "the page picture shows it left out");
    let back = m.row_hit(&s, 641.0, 2.0, true).expect("the note again");
    m.row_click(&s, back, true);
    m.refresh(&s);
    assert!(m.preview.clone().expect("read").expect("a table").rows.iter().any(|r| r[0].starts_with("Note")), "put back");
}
