//! U3: the chart dialog. At the owner's laptop (1536 × 864 at 125%) and a small window (800 × 560), in both editions: the Chart
//! button, a gallery card and "Chart forms…" open the chart studio in a dialog of its own (controls beside the chart), the app
//! stays on the page it was on and the Data side panel stays folded; "Open as chart tab" makes the chart tab and closes it;
//! Esc closes it. `U3_WRITE_SHOTS=1` writes the pictures (light and dark) to `docs/design/shots/u3/<edition>/`.

use crate::ui::chart_builder::chart_builder_title;
use crate::ui::ds0_harness::{canonical_frame, category_col, python_bin, value_col};
use crate::ui::layout_tests::{collect_painted, Painted};
use crate::ui::prelude::*;
use crate::ui::render_tests::{assert_dialog_fits, inside, screen};
use crate::ui::render_tests_r::dump_output;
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
    /// The app as a user gets it: the new shell, the edition's units, the side panel folded, on the Visuals page.
    fn new(name: &str, size: (f32, f32, f32, &str), dark: bool) -> Shot {
        let (ppp, w, h, label) = size;
        let mut app = test_app(&format!("u3_{name}_{label}_{dark}"));
        app.num_format = micro_parquet::edition::default_number_format();
        app.plain_time_scope = !micro_parquet::edition::HAS_BANKING;
        app.dark_mode = dark;
        let src = parquet_source(&app.paths.root_dir.clone(), if micro_parquet::edition::HAS_BANKING { "loans" } else { "sales" }, canonical_frame());
        open_tab(&mut app, src, vec![]);
        app.show_steps_sidebar = false;
        let (ctx, input) = screen(ppp, w, h);
        theme::apply_ui_theme(&ctx, dark, 1.0);
        let mut s = Shot { app, ctx, input, what: format!("{name} at {label}{}", if dark { " dark" } else { "" }), dark };
        s.draw(2);
        s.app.activate_panel6(Panel6::Visuals);
        s.draw(2);
        s
    }

    fn frame_with(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
        let mut input = self.input.clone();
        input.events = events;
        settle(&mut self.app);
        let out = self.ctx.run_ui(input, |c| self.app.frame_ui(c));
        settle(&mut self.app);
        out
    }

    fn draw(&mut self, n: usize) -> Painted {
        let mut last = None;
        for _ in 0..n {
            last = Some(self.frame_with(Vec::new()));
        }
        collect_painted(&last.expect("a frame").shapes)
    }

    fn click(&mut self, pos: egui::Pos2) -> Painted {
        let _ = self.frame_with(vec![egui::Event::PointerMoved(pos)]);
        let _ = self.frame_with(vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE }]);
        let _ = self.frame_with(vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE }]);
        self.draw(3)
    }

    fn key(&mut self, key: egui::Key) -> Painted {
        let _ = self.frame_with(vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }]);
        self.draw(2)
    }

    /// Writes the picture of the next frame when `U3_WRITE_SHOTS` is set.
    fn picture(&mut self, file: &str) {
        let Ok(_) = std::env::var("U3_WRITE_SHOTS") else {
            return;
        };
        let py = python_bin().expect("U3_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/design/shots/u3").join(micro_parquet::edition::EDITION_ID);
        std::fs::create_dir_all(&dir).expect("shots dir");
        let out = self.frame_with(Vec::new());
        let json = std::env::temp_dir().join(format!("u3_{}_{file}_{}.json", std::process::id(), self.dark));
        dump_output(&self.ctx, out, &json, self.dark);
        let png = dir.join(format!("{file}{}.png", if self.dark { "-dark" } else { "" }));
        let r = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
        let _ = std::fs::remove_file(&json);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }

    /// Picks the canonical columns in the studio, so the chart has numbers to draw.
    fn pick_columns(&mut self) {
        let mut spec = self.app.chart.spec.clone();
        spec.category = category_col().to_string();
        spec.value = Some(value_col().to_string());
        self.app.chart_set_spec(spec);
    }
}

fn darks() -> Vec<bool> {
    if std::env::var("U3_WRITE_SHOTS").is_ok() {
        vec![false, true]
    } else {
        vec![false]
    }
}

#[test]
fn u3_the_chart_button_opens_a_dialog_of_its_own_and_never_the_data_side_panel() {
    for size in SIZES {
        for dark in darks() {
            let mut s = Shot::new("button", size, dark);
            let what = s.what.clone();
            s.app.run_command(&s.ctx.clone(), CommandId::ToggleChart);
            s.draw(2);
            s.pick_columns();
            let p = s.draw(6);
            assert_eq!(s.app.active_tool, ActiveToolModal::ChartBuilder, "{what}: the Chart button opens the chart dialog");
            assert_eq!(s.app.shell6.active_panel, Panel6::Visuals, "{what}: the app stays on the page it was on");
            assert!(!s.app.side_panel_shown(), "{what}: the Data side panel stays folded");
            let rep = assert_dialog_fits(&s.ctx, &chart_builder_title(), &what);
            let screen = s.ctx.content_rect();
            // the window guide's large window (docs/v6-old-builders-decisions.md)
            let large = theme::AC_MAX_W.min(rep.bounds.width());
            assert!((rep.window.width() - large).abs() < 4.0, "{what}: the dialog is the guide's large window ({large}): {:?} in {screen:?}", rep.window);
            // the controls and the chart are inside the dialog
            let cat = p.boxes.iter().find(|(t, _)| t == "Category (X)").map(|(_, r)| *r).unwrap_or_else(|| panic!("{what}: the studio's controls are drawn"));
            assert!(inside(cat, rep.window), "{what}: the controls are in the dialog: {cat:?} in {:?}", rep.window);
            let plot = s.app.chart.rects.plot.unwrap_or_else(|| panic!("{what}: the chart is drawn"));
            assert!(inside(plot, rep.window), "{what}: the chart is in the dialog: {plot:?} in {:?}", rep.window);
            assert!(plot.left() > cat.right(), "{what}: the chart sits beside the controls");
            let open = s.app.chart_builder_rects.create.unwrap_or_else(|| panic!("{what}: 'Open as chart tab' is drawn"));
            assert!(inside(open, rep.window), "{what}: 'Open as chart tab' is in the dialog");
            s.picture(&format!("{}_chart_dialog", size.3));
            // Bigger chart gives it the whole screen, and the same button gives the usual size back
            let big = s.app.chart_builder_rects.big.unwrap_or_else(|| panic!("{what}: 'Bigger chart' is drawn"));
            s.click(big.center());
            s.draw(4);
            let grown = assert_dialog_fits(&s.ctx, &chart_builder_title(), &what).window;
            let plot2 = s.app.chart.rects.plot.unwrap_or_else(|| panic!("{what}: the bigger chart is drawn"));
            assert!(grown.width() > 0.9 * screen.width() && plot2.area() >= plot.area(), "{what}: the chart grows: {plot:?} -> {plot2:?}");
            s.picture(&format!("{}_chart_dialog_big", size.3));
            let back = s.app.chart_builder_rects.big.unwrap_or_else(|| panic!("{what}: 'Smaller window' is drawn"));
            s.click(back.center());
            s.draw(4);
            assert!((assert_dialog_fits(&s.ctx, &chart_builder_title(), &what).window.width() - large).abs() < 4.0, "{what}: the usual size again");
            // the button again closes it
            s.app.run_command(&s.ctx.clone(), CommandId::ToggleChart);
            s.draw(2);
            assert_eq!(s.app.active_tool, ActiveToolModal::None, "{what}: the Chart button closes the dialog");
            assert!(!s.app.side_panel_shown(), "{what}: and leaves the side panel folded");
        }
    }
}

#[test]
fn u3_a_gallery_card_opens_the_chart_dialog_and_open_as_chart_tab_makes_the_tab() {
    for size in SIZES {
        let mut s = Shot::new("card", size, false);
        let what = s.what.clone();
        s.app.run_command(&s.ctx.clone(), CommandId::ChartNew);
        s.draw(2);
        assert_eq!(s.app.active_tool, ActiveToolModal::ChartGallery, "{what}");
        let card = micro_parquet::charts::gallery::CARDS.first().expect("a card");
        s.app.chart_use_card(card);
        // the gallery closes as it does when a card is clicked; the chart dialog takes its place
        s.app.active_tool = ActiveToolModal::None;
        s.pick_columns();
        s.draw(6);
        assert_eq!(s.app.active_tool, ActiveToolModal::ChartBuilder, "{what}: a card opens the chart dialog");
        assert!(!s.app.side_panel_shown(), "{what}: not the side panel");
        assert_eq!(s.app.shell6.active_panel, Panel6::Visuals, "{what}: the page stays");
        let tabs = s.app.tabs.len();
        let open = s.app.chart_builder_rects.create.unwrap_or_else(|| panic!("{what}: 'Open as chart tab'"));
        s.click(open.center());
        s.draw(4);
        assert_eq!(s.app.active_tool, ActiveToolModal::None, "{what}: 'Open as chart tab' closes the dialog");
        assert_eq!(s.app.tabs.len(), tabs + 1, "{what}: and makes the chart tab");
        assert!(s.app.chart_tabs.contains_key(&s.app.tabs[s.app.tabs.len() - 1].id), "{what}: the new tab is a chart tab");
    }
}

#[test]
fn u3_chart_forms_goes_to_the_gallery_and_back_and_esc_closes_the_dialog() {
    let mut s = Shot::new("forms", SIZES[0], false);
    let what = s.what.clone();
    s.app.run_command(&s.ctx.clone(), CommandId::ToggleChart);
    s.pick_columns();
    s.draw(6);
    let forms = s.app.chart_builder_rects.forms.unwrap_or_else(|| panic!("{what}: 'Chart forms…'"));
    s.click(forms.center());
    assert_eq!(s.app.active_tool, ActiveToolModal::ChartGallery, "{what}: 'Chart forms…' opens the gallery");
    let close = s.app.chart_gallery.rects.close.unwrap_or_else(|| panic!("{what}: the gallery's Close"));
    s.click(close.center());
    s.draw(2);
    assert_eq!(s.app.active_tool, ActiveToolModal::ChartBuilder, "{what}: Close on the gallery comes back to the chart dialog");
    s.key(egui::Key::Escape);
    assert_eq!(s.app.active_tool, ActiveToolModal::None, "{what}: Esc closes the chart dialog");
    assert!(!s.app.side_panel_shown(), "{what}: the side panel stays folded");
}
