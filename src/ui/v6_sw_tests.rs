//! The draggable side panel of the Pivots and Visuals pages (docs/v6-side-width-decisions.md): its edge is pressed, dragged and
//! double-clicked as a person does. `SW_WRITE_SHOTS=1` writes pictures to `target/v6-sw-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::visuals_inspector::{InsAct, InspectorTab};
use micro_parquet::settings::Settings;
use micro_parquet::shell6::Panel6;

use super::v6_u2_tests::fill_pivot;
use super::v6_v1_tests::{ins, rig};

/// 125% scaling on a full HD screen.
const LAPTOP: (f32, f32, f32) = (1.25, 1536.0, 816.0);

fn edge(r: &Rig) -> egui::Rect {
    r.app.ws.hint_rects.iter().find(|(n, _)| n == "Panel edge").map(|(_, x)| *x).unwrap_or_else(|| panic!("{}: no edge", r.what))
}

/// The panel's width on screen: from its edge to the window's.
fn width(r: &Rig) -> f32 {
    r.ctx.content_rect().right() - edge(r).left()
}

fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }
}

/// Takes the edge and moves it `by` points (to the left is wider), then lets go.
fn drag(r: &mut Rig, by: f32) {
    r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
    let from = edge(r).center();
    r.step(vec![egui::Event::PointerMoved(from)]);
    r.step(vec![button(from, true)]);
    for i in 1..=4 {
        r.step(vec![egui::Event::PointerMoved(from + egui::vec2(by * i as f32 / 4.0, 0.0))]);
    }
    let to = from + egui::vec2(by, 0.0);
    r.step(vec![button(to, false)]);
    r.draw(3);
}

fn double_click(r: &mut Rig) {
    r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
    let at = edge(r).center();
    r.step(vec![egui::Event::PointerMoved(at)]);
    for _ in 0..2 {
        r.step(vec![button(at, true)]);
        r.step(vec![button(at, false)]);
    }
    r.draw(3);
}

fn saved(r: &Rig) -> (Option<f32>, Option<f32>) {
    let s = Settings::load(&r.app.paths.root_dir).0;
    (s.pivots_panel_width, s.visuals_panel_width)
}

fn pivots(r: &mut Rig) {
    r.app.activate_panel6(Panel6::Pivots);
    r.app.new_pivot();
    crate::ui::tests::settle(&mut r.app);
    r.draw(4);
    fill_pivot(&mut r.app, "Region", "Balance");
    r.draw(4);
}

/// Within a pixel of the screen.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1.0
}

#[test]
fn sw_the_edge_is_dragged_kept_on_this_computer_and_put_back_by_a_double_click() {
    for page in [Panel6::Visuals, Panel6::Pivots] {
        let (mut r, _) = rig("sw_drag", LAPTOP, false);
        let normal = if page == Panel6::Pivots {
            pivots(&mut r);
            theme::PIV_INSPECTOR_W
        } else {
            theme::VIS_INSPECTOR_W
        };
        let kept = |r: &Rig| if page == Panel6::Pivots { saved(r).0 } else { saved(r).1 };
        assert!(near(width(&r), normal), "{page:?}: {}", width(&r));
        // a plain click on the edge changes nothing
        let at = edge(&r).center();
        r.click_later(at);
        assert!(near(width(&r), normal) && kept(&r).is_none());
        drag(&mut r, 60.0);
        assert!(near(width(&r), normal - 60.0), "{page:?}: narrower: {}", width(&r));
        assert!(kept(&r).is_some_and(|w| near(w, normal - 60.0)), "{page:?}: {:?}", saved(&r));
        drag(&mut r, -200.0);
        assert!(near(width(&r), normal + 140.0), "{page:?}: wider: {}", width(&r));
        // the ends: the smallest width, and half the page
        drag(&mut r, 700.0);
        assert!(near(width(&r), theme::SIDE_MIN_W), "{page:?}: {}", width(&r));
        drag(&mut r, -1300.0);
        let w = width(&r);
        assert!(w > 600.0 && w <= r.ctx.content_rect().width() * 0.5 + 1.0, "{page:?}: {w}");
        double_click(&mut r);
        assert!(near(width(&r), normal) && saved(&r) == (None, None), "{page:?}: {} {:?}", width(&r), saved(&r));
    }
}

#[test]
fn sw_each_page_has_its_own_width_and_a_design_has_the_visuals_one() {
    let (mut r, _) = rig("sw_pages", LAPTOP, false);
    drag(&mut r, 50.0);
    let visuals = width(&r);
    pivots(&mut r);
    assert!(near(width(&r), theme::PIV_INSPECTOR_W), "the Pivots panel is as it was");
    r.app.activate_panel6(Panel6::Visuals);
    r.draw(4);
    assert!(near(width(&r), visuals));
    // a viewer has no panel, so nothing to drag
    r.app.shell6.mode = micro_parquet::shell6::AppMode::Viewer;
    r.draw(3);
    assert!(!r.app.ws.hint_rects.iter().any(|(n, _)| n == "Panel edge"));
}

#[test]
fn sw_pictures() {
    if std::env::var("SW_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("SW_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-sw-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        let shot = |r: &mut Rig, name: &str| {
            r.draw(3);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("sw_{}_{name}_{dark}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        };
        let (mut r, id) = rig("sw_shots", LAPTOP, dark);
        shot(&mut r, "visuals-normal");
        drag(&mut r, 700.0);
        shot(&mut r, "visuals-build-narrow");
        for (tab, name) in [(InspectorTab::Format, "visuals-format-narrow"), (InspectorTab::Analytics, "visuals-analytics-narrow")] {
            ins(&mut r, id, InsAct::Tab(tab));
            shot(&mut r, name);
        }
        pivots(&mut r);
        shot(&mut r, "pivots-normal");
        drag(&mut r, 700.0);
        shot(&mut r, "pivots-narrow");
        drag(&mut r, -300.0);
        shot(&mut r, "pivots-wide");
    }
}
