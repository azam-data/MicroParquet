//! The check before the third release (docs/v6-prerelease-check-decisions.md): a field takes its natural order on the pages of today, as it
//! did in the old builders.

use crate::ui::pivot_builder::Area;
use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, parquet_source, settle, test_app};
use crate::ui::v6::pivots_inspector::InspectorAct;
use micro_parquet::shell6::Panel6;
use micro_parquet::sort_lists::SortOrder;
use polars::prelude::df;

const MONTHS: [&str; 4] = ["Apr 2026", "Jan 2026", "Mar 2026", "Dec 2025"];

fn bins(edges: &[f64]) -> TransformStep {
    TransformStep::BinColumn { column: "Rate".into(), new_col: "Band".into(), edges: edges.to_vec() }
}

fn rig(name: &str, page: Panel6) -> Rig {
    let mut app = test_app(name);
    let (ctx, input) = screen(1.0, 1536.0, 864.0);
    theme::apply_ui_theme(&ctx, false, 1.0);
    let d = df!("Month" => MONTHS, "Rate" => [5.0, 8.5, 10.5, 12.0], "Balance" => [4.0e6, 3.0e6, 2.0e6, 9.0e6]).expect("a table");
    let src = parquet_source(&app.paths.root_dir.clone(), "rates", d);
    open_tab(&mut app, src, vec![bins(&[6.0, 9.0, 11.0])]);
    app.project.active = true;
    app.activate_panel6(page);
    let mut r = Rig { app, ctx, input, what: name.to_string() };
    r.input.time = Some(1.0);
    settle(&mut r.app);
    r.draw(4);
    r
}

fn first_column(r: &Rig) -> Vec<String> {
    let t = &r.app.tabs[r.app.active_tab].cached_slice;
    t.get_columns()[0].str().expect("text").into_iter().flatten().map(str::to_string).filter(|l| !l.to_lowercase().contains("total")).collect()
}

#[test]
fn pc_a_pivot_puts_months_in_time_and_bins_from_the_lowest_edge_also_after_the_edges_change() {
    let mut r = rig("pc_pivot", Panel6::Pivots);
    assert!(r.app.new_pivot(), "{}", r.app.status_message);
    settle(&mut r.app);
    r.app.apply_inspector_act(InspectorAct::Add(Area::Values, "Balance".into()));
    r.app.apply_inspector_act(InspectorAct::Add(Area::Rows, "Month".into()));
    settle(&mut r.app);
    settle(&mut r.app);
    assert_eq!(first_column(&r), ["Dec 2025", "Jan 2026", "Mar 2026", "Apr 2026"]);
    r.app.apply_inspector_act(InspectorAct::Remove(Area::Rows, 0));
    r.app.apply_inspector_act(InspectorAct::Add(Area::Rows, "Band".into()));
    settle(&mut r.app);
    assert_eq!(first_column(&r), ["< 6", "6 \u{2013} 9", "9 \u{2013} 11", "\u{2265} 11"]);
    // the step's edges change: the new names are in order too
    r.app.replace_step_in_active_tab(0, bins(&[7.0, 9.0, 11.0]), "");
    settle(&mut r.app);
    assert_eq!(first_column(&r), ["< 7", "7 \u{2013} 9", "9 \u{2013} 11", "\u{2265} 11"]);
}

#[test]
fn pc_a_visual_puts_bins_from_the_lowest_edge() {
    use crate::ui::v6::visuals_inspector::InsAct;
    let mut r = rig("pc_visual", Panel6::Visuals);
    r.app.new_visual();
    settle(&mut r.app);
    let id = r.app.visual_entries()[0].id;
    let ctx = r.ctx.clone();
    r.app.apply_visual_inspector_act(&ctx, id, InsAct::AddX("Band".into()));
    r.app.apply_visual_inspector_act(&ctx, id, InsAct::SetY(0, "Balance".into()));
    settle(&mut r.app);
    r.draw(4);
    let s = r.app.visual_spec(id).expect("the visual");
    assert!(!s.by_value && matches!(s.order, SortOrder::List { .. }), "{:?}", s.order);
    assert_eq!(r.app.chart_tabs[&id].data.categories, ["< 6", "6 \u{2013} 9", "9 \u{2013} 11", "\u{2265} 11"]);
}

/// A pivot made before its table had a project key names it by its tab ("plain:0"): the step log still writes the Pivots page.
#[test]
fn pc_the_step_log_writes_a_pivot_made_before_its_table_had_a_key() {
    let mut r = rig("pc_log", Panel6::Pivots);
    assert!(r.app.new_pivot(), "{}", r.app.status_message);
    settle(&mut r.app);
    let (at, mut spec) = r.app.active_pivot().expect("the pivot");
    spec.rows = vec!["Month".into()];
    spec.data_tab = format!("{}{}", crate::ui::visuals_shelf::PLAIN_KEY, r.app.tabs[0].id);
    r.app.replace_step_in_active_tab(at, TransformStep::from_pivot_spec(spec), "");
    let id = r.app.tabs[0].id;
    r.app.model_ensure_key(id);
    settle(&mut r.app);
    let text = r.app.page_state_text("Pivots").expect("the page is written");
    assert!(text.contains("Month"), "{text}");
}

/// A pivot's table has the same headings in a report and on a slide as on the dashboard: the Columns value, then the value's own name.
#[test]
fn pc_a_pivot_table_has_one_set_of_headings_everywhere() {
    use micro_parquet::dashboard::{CellKind, ItemUnit, TableData, TableShape};
    use polars::prelude::*;
    let df = df!("Branch" => ["DHK"], "CASA | Sum of Balance" => [10.0], "Total | Sum of Balance" => [30.0]).expect("df");
    let nested = micro_parquet::pivot_view::NestedView {
        label_header: "Branch".into(),
        heads: vec![("CASA".into(), "Balance (Sum)".into()), (String::new(), "Balance (Sum)".into())],
        values: df.select(["CASA | Sum of Balance", "Total | Sum of Balance"]).expect("values"),
        fields: vec!["Branch".into()],
        rows: vec![],
        col_keys: vec![],
        blank_line_after_group: false,
        layout: Default::default(),
        label_headers: vec!["Branch".into()],
        primary: vec![],
        bar_max: 0.0,
        spark_field: String::new(),
        sparks: vec![],
        note: None,
    };
    let t = TableData { df, label_columns: 1, nested: Some(nested), notes: vec![], kinds: vec![CellKind::Plain; 2], shape: TableShape::default() };
    let want = vec!["Branch".to_string(), "CASA \u{b7} Balance (Sum)".to_string(), "Balance (Sum)".to_string()];
    assert_eq!(micro_parquet::report_studio::pivot_table_text(&t, ItemUnit::Absolute).headers, want);
    assert_eq!(micro_parquet::slides::content::TableText::of_table(&t, Some(ItemUnit::Absolute)).expect("slide table").head, want);
}
