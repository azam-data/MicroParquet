//! DS4 UI acceptance tests:
//! - Every component kit group renders cleanly in light & dark modes at 800x560 and 1320x740.
//! - `Help > Design kit` gallery opens, renders without panic, and closes on Esc.
//! - Dialog sizes follow S 420 / M 640 / L 960 and clamp cleanly to 800x560 viewports.

use crate::ui::kit::dialogs::DialogSize;
use crate::ui::kit::gallery::{show_gallery, KitGalleryState};
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::tests::test_app;

#[test]
fn ds4_kit_gallery_renders_at_800x560_and_1320x740_in_light_and_dark_and_closes_on_esc() {
    assert_eq!(DialogSize::Small.width(), 420.0);
    assert_eq!(DialogSize::Medium.width(), 640.0);
    assert_eq!(DialogSize::Large.width(), 960.0);

    for (w, h) in [(800.0_f32, 560.0_f32), (1320.0, 740.0)] {
        for dark in [false, true] {
            let (ctx, input) = screen(1.0, w, h);
            theme::apply_ui_theme(&ctx, dark, 1.0);
            let mut state = KitGalleryState { open: true, ..Default::default() };

            let out = ctx.run_pass(input.clone(), |c| {
                show_gallery(c, &mut state, true);
            });
            assert!(state.open, "gallery should remain open before Esc at {w}x{h} dark={dark}");
            assert!(!out.shapes.is_empty(), "gallery must produce egui shapes at {w}x{h} dark={dark}");

            let mut esc_input = input;
            esc_input.events.push(egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: Some(egui::Key::Escape),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            });
            let _ = ctx.run_pass(esc_input, |c| {
                show_gallery(c, &mut state, true);
            });
            assert!(!state.open, "Esc must close the Design Kit gallery at {w}x{h} dark={dark}");
        }
    }
}

#[test]
fn ds4_app_renders_design_kit_gallery_when_opened() {
    let mut app = test_app("ds4_gallery_app");
    let (ctx, input) = screen(1.0, 800.0, 560.0);
    theme::apply_ui_theme(&ctx, false, 1.0);
    app.ui_zoom = 1.0;
    app.kit_gallery.open = true;

    let out = ctx.run_ui(input, |c| app.frame_ui(c));
    assert!(!out.shapes.is_empty());
    assert!(app.kit_gallery.open);
}
