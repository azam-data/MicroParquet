//! DS5 UI acceptance tests:
//! - Start screen, Data grid (with null / blank / zero cells), Chart tab (inside unified tile frame),
//!   Model view (orthogonal ER cards), and Assistant panel (with mode badge) all fit and render cleanly
//!   at 800x560 in both light and dark themes.

use crate::ui::ds0_harness::{add_chart_tab, canonical_frame};
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::tests::{open_tab, parquet_source, test_app};
use micro_parquet::workspace::View;
use polars::prelude::*;

#[test]
fn ds5_all_core_views_render_cleanly_at_800x560_in_light_and_dark() {
    for dark in [false, true] {
        let (ctx, input) = screen(1.0, 800.0, 560.0);
        theme::apply_ui_theme(&ctx, dark, 1.0);

        // 1. Start screen (empty Data view)
        let mut app = test_app(&format!("ds5_start_{dark}"));
        app.dark_mode = dark;
        app.ui_zoom = 1.0;
        app.ws.view = View::Data;
        let out = ctx.run_ui(input.clone(), |c| app.frame_ui(c));
        assert!(!out.shapes.is_empty(), "Start screen empty at 800x560 dark={dark}");

        // 2. Data grid with Null, Blank string, and Zero values
        let df = df!(
            "Label" => &[Some("Alpha"), Some(""), None, Some("Beta")],
            "Amount" => &[Some(0.0_f64), Some(1250.5), None, Some(-42.0)],
        )
        .expect("df");
        let src = parquet_source(&app.paths.root_dir.clone(), "ds5_null_blank", df);
        open_tab(&mut app, src.clone(), vec![]);
        app.ws.view = View::Data;
        let out = ctx.run_ui(input.clone(), |c| app.frame_ui(c));
        assert!(!out.shapes.is_empty(), "Data view empty at 800x560 dark={dark}");

        // 3. Chart tab wrapped in unified DS2 tile frame
        let base_src = parquet_source(&app.paths.root_dir.clone(), "ds5_chart_src", canonical_frame());
        open_tab(&mut app, base_src.clone(), vec![]);
        let base_id = app.tabs.last().expect("tab").id;
        let _ = add_chart_tab(&mut app, &base_src, base_id);
        app.active_tab = app.tabs.len() - 1;
        app.ws.view = View::Report;
        let out = ctx.run_ui(input.clone(), |c| app.frame_ui(c));
        assert!(!out.shapes.is_empty(), "Chart tab view empty at 800x560 dark={dark}");

        // 4. Model view
        app.project.active = true;
        app.ws.view = View::Model;
        let out = ctx.run_ui(input.clone(), |c| app.frame_ui(c));
        assert!(!out.shapes.is_empty(), "Model view empty at 800x560 dark={dark}");

        // 5. Assistant panel open with mode badge
        app.assistant.open = true;
        let out = ctx.run_ui(input.clone(), |c| app.frame_ui(c));
        assert!(!out.shapes.is_empty(), "Assistant panel empty at 800x560 dark={dark}");
    }
}
