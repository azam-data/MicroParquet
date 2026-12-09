//! U2: more room for charts and the pivot preview. At the owner's laptop (1536 × 864 at 125%) and a small window (800 × 560):
//! the four Visuals shelves sit in one row, the Data side panel starts folded and opens when a step is added or a column
//! clicked, and the pivot builder's preview takes the dialog's width (areas in one row; "Bigger preview" gives it the whole
//! dialog). `U2_WRITE_SHOTS=1` writes the pictures (light and dark) to `docs/design/shots/u2/<edition>/`.

use crate::ui::ds0_harness::{canonical_frame, category_col, python_bin, value_col};
use crate::ui::layout_tests::{collect_painted, Painted};
use crate::ui::pivot_builder::Area;
use crate::ui::prelude::*;
use crate::ui::render_tests::{inside, screen};
use crate::ui::render_tests_r::dump_output;
use crate::ui::steps::RightTab;
use crate::ui::tests::{open_tab, parquet_source, settle, test_app};
use micro_parquet::commands::CommandId;
use micro_parquet::shell6::Panel6;
use std::path::PathBuf;

/// (pixels per point, logical width, logical height, name)
const SIZES: [(f32, f32, f32, &str); 2] = [(1.25, 1536.0 / 1.25, 864.0 / 1.25, "1536x864-125"), (1.0, 800.0, 560.0, "800x560")];

struct Shot {
    app: MicroParquetApp,
    ctx: egui::Context,
    input: egui::RawInput,
    what: String,
    dark: bool,
}

impl Shot {
    /// The app as a user gets it: the new shell, the edition's units, the side panel as a new app has it (folded).
    fn new(name: &str, size: (f32, f32, f32, &str), dark: bool) -> Shot {
        let (ppp, w, h, label) = size;
        let mut app = test_app(&format!("u2_{name}_{label}_{dark}"));
        app.use_shell6_rail = true;
        app.num_format = micro_parquet::edition::default_number_format();
        app.plain_time_scope = !micro_parquet::edition::HAS_BANKING;
        app.show_steps_sidebar = false;
        app.dark_mode = dark;
        let src = parquet_source(&app.paths.root_dir.clone(), if micro_parquet::edition::HAS_BANKING { "loans" } else { "sales" }, canonical_frame());
        open_tab(&mut app, src, vec![]);
        // open_tab may show the panel as the old screens had it: a new app has it folded
        app.show_steps_sidebar = false;
        let (ctx, input) = screen(ppp, w, h);
        theme::apply_ui_theme(&ctx, dark, 1.0);
        let mut s = Shot { app, ctx, input, what: format!("{name} at {label}{}", if dark { " dark" } else { "" }), dark };
        s.draw(2);
        s.app.activate_panel6(Panel6::Data);
        s
    }

    fn frame(&mut self, n: usize) -> egui::FullOutput {
        let mut last = None;
        for _ in 0..n {
            settle(&mut self.app);
            last = Some(self.ctx.run(self.input.clone(), |c| self.app.frame_ui(c)));
        }
        settle(&mut self.app);
        last.expect("a frame")
    }

    fn draw(&mut self, n: usize) -> Painted {
        let out = self.frame(n);
        collect_painted(&out.shapes)
    }

    fn click(&mut self, pos: egui::Pos2) -> Painted {
        let press = vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }];
        let release = vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }];
        for events in [press, release] {
            let mut input = self.input.clone();
            input.events = events;
            settle(&mut self.app);
            let _ = self.ctx.run(input, |c| self.app.frame_ui(c));
        }
        self.draw(3)
    }

    /// Writes the picture of the next frame when `U2_WRITE_SHOTS` is set.
    fn picture(&mut self, file: &str) {
        let Ok(_) = std::env::var("U2_WRITE_SHOTS") else {
            return;
        };
        let py = python_bin().expect("U2_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/design/shots/u2").join(micro_parquet::edition::EDITION_ID);
        std::fs::create_dir_all(&dir).expect("shots dir");
        let out = self.frame(1);
        let json = std::env::temp_dir().join(format!("u2_{}_{file}_{}.json", std::process::id(), self.dark));
        dump_output(&self.ctx, out, &json, self.dark);
        let png = dir.join(format!("{file}{}.png", if self.dark { "-dark" } else { "" }));
        let r = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }
}

fn darks() -> Vec<bool> {
    if std::env::var("U2_WRITE_SHOTS").is_ok() {
        vec![false, true]
    } else {
        vec![false]
    }
}

/// The highest box with this text under the top bar (the status bar may repeat a word lower down).
fn first_box(p: &Painted, text: &str) -> Option<egui::Rect> {
    p.boxes.iter().filter(|(t, r)| t == text && r.top() >= theme::SHELL_TOP_BAR_H).map(|(_, r)| *r).min_by(|a, b| a.top().total_cmp(&b.top()))
}

#[test]
fn u2_the_four_visuals_shelves_sit_in_one_row_and_leave_the_room_to_the_chart() {
    for size in SIZES {
        for dark in darks() {
            let mut s = Shot::new("visuals", size, dark);
            s.app.activate_panel6(Panel6::Visuals);
            s.app.shell6.shelf_rows = vec![category_col().to_string()];
            s.app.shell6.shelf_vals = vec![value_col().to_string()];
            s.app.shell6.sync_shelves_to_chart_studio();
            let p = s.draw(6);
            let what = s.what.clone();
            let titles: Vec<egui::Rect> = ["Rows", "Columns", "Values", "Filters"].iter().map(|t| first_box(&p, t).unwrap_or_else(|| panic!("{what}: the shelf '{t}' is drawn"))).collect();
            for pair in titles.windows(2) {
                assert!((pair[0].top() - pair[1].top()).abs() < 1.0, "{what}: the shelves share one row: {titles:?}");
                assert!(pair[0].right() < pair[1].left(), "{what}: the shelves run left to right without overlap: {titles:?}");
            }
            // the shelves' card: from the titles to the "No fields" lines under them (Columns and Filters are empty here)
            let empty = p.boxes.iter().filter(|(t, _)| t == "No fields").map(|(_, r)| r.bottom()).fold(0.0_f32, f32::max);
            let card_h = empty - titles[0].top();
            assert!(empty > titles[0].top() && card_h < theme::SHELF_ROW_MAX_H, "{what}: the shelves take one short row ({card_h} pt)");
            let screen = s.ctx.screen_rect();
            for (t, r) in &p.boxes {
                if r.top() < empty && r.bottom() > titles[0].top() && r.left() > theme::RAIL_W {
                    assert!(r.right() <= screen.right() + 0.5, "{what}: '{t}' {r:?} is inside the window");
                }
            }
            s.picture(&format!("{}_visuals", size.3));
        }
    }
}

#[test]
fn u2_the_data_side_panel_starts_folded_and_opens_on_a_step_or_a_column() {
    for size in SIZES {
        for dark in darks() {
            let mut s = Shot::new("data", size, dark);
            let what = s.what.clone();
            // a new app: the default is folded, with the arrow that shows it
            let fresh = MicroParquetApp::new(s.app.paths.clone(), egui::Context::default());
            assert!(!fresh.show_steps_sidebar, "{what}: a new app starts with the side panel folded");
            s.draw(4);
            assert!(!s.app.side_panel_shown(), "{what}: folded in Data");
            assert!(s.app.ws.panel_toggle_rect.is_some(), "{what}: the arrow that shows the panel is drawn");
            s.picture(&format!("{}_data_folded", size.3));
            // a click on a column opens it on Column
            s.app.select_column(value_col());
            s.draw(3);
            assert!(s.app.side_panel_shown() && s.app.right_tab == RightTab::Column, "{what}: a column click opens the panel on Column");
            s.picture(&format!("{}_data_column", size.3));
            // folded again, a new step opens it on Steps
            s.app.show_steps_sidebar = false;
            let step = TransformStep::FilterGroup { conditions: vec![], join: micro_parquet::models::GroupJoin::And, keep_matching: true };
            s.app.push_step_to_active_tab(step.clone(), false);
            s.draw(3);
            assert!(s.app.side_panel_shown() && s.app.right_tab == RightTab::Steps, "{what}: a new step opens the panel on Steps");
            // an open panel keeps its tab (the SQL tab stays on SQL when its query adds a step)
            s.app.right_tab = RightTab::Sql;
            s.app.push_step_to_active_tab(step, false);
            s.draw(2);
            assert_eq!(s.app.right_tab, RightTab::Sql, "{what}: an open panel keeps its tab");
        }
    }
}

#[test]
fn u2_the_pivot_builder_gives_the_preview_the_dialogs_width_and_bigger_preview_gives_it_all() {
    for size in SIZES {
        for dark in darks() {
            let mut s = Shot::new("pivot", size, dark);
            let what = s.what.clone();
            s.app.run_command(&s.ctx, CommandId::Pivot);
            s.draw(4);
            s.app.add_pivot_field(category_col(), Area::Rows);
            s.app.add_pivot_field(value_col(), Area::Values);
            s.draw(8);
            let r = s.app.pivot_builder.rects.clone();
            let screen = s.ctx.screen_rect();
            let laptop = size.3 == "1536x864-125";
            // the dialog is as wide as the window allows: the preview is most of it
            assert!(r.preview.width() > screen.width() * theme::PIVOT_PREVIEW_MIN_SHARE, "{what}: the preview {:?} is most of the window {screen:?}", r.preview);
            if laptop {
                let tops: Vec<f32> = r.areas.iter().map(|a| a.top()).collect();
                assert!(tops.iter().all(|t| (t - tops[0]).abs() < 1.0), "{what}: the four areas share one row: {:?}", r.areas);
                assert!(r.areas[Area::Values.index()].width() > r.areas[Area::Rows.index()].width(), "{what}: Values is the widest area");
            }
            let before = r.preview;
            s.picture(&format!("{}_pivot", size.3));
            // Bigger preview: the fields and areas fold away and the preview takes the dialog's middle
            assert!(r.fold.is_positive(), "{what}: the Bigger preview button is drawn");
            s.click(r.fold.center());
            assert!(s.app.pivot_builder.settings_folded, "{what}: Bigger preview folds the settings");
            let r2 = s.app.pivot_builder.rects.clone();
            assert!(!r2.fields.is_positive() && !r2.areas[0].is_positive(), "{what}: the field list and the areas are folded");
            assert!(r2.preview.height() > before.height() + theme::PIVOT_AREA_MIN_H && r2.preview.width() >= before.width(), "{what}: the preview grows: {before:?} -> {:?}", r2.preview);
            assert!(inside(r2.preview, r2.right.expand(0.5)), "{what}: the preview is inside the middle");
            s.picture(&format!("{}_pivot_bigger", size.3));
            // Show fields brings them back
            s.click(r2.fold.center());
            assert!(!s.app.pivot_builder.settings_folded && s.app.pivot_builder.rects.fields.is_positive(), "{what}: Show fields brings the settings back");
        }
    }
}
