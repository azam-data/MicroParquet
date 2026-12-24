//! v6 T4: fields of linked tables in pivots and visuals (a linked rate weighted by the balance), a Bullet with a real target, the
//! Treemap's drill, several pop-outs, and the Analytics tab. The model is the prototype's (`v6_m1_tests::rig`): 36 deposits linked to
//! a branch and a product master. `V6T4_WRITE_SHOTS=1` writes pictures to `target/v6-t4-shots/<edition>/`.

use crate::ui::pivot_builder::Area;
use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::pivots_inspector::InspectorAct;
use crate::ui::v6::visuals::VisAct;
use crate::ui::v6::visuals_inspector::{words as iw, InsAct, InspectorTab};
use micro_parquet::charts::spec::{ChartAgg, ChartSpec, DrillLevel};
use micro_parquet::charts::visual::{self as vis, VisualType};
use micro_parquet::dates::{DateFieldRef, DatePart};
use micro_parquet::forecast_chart::ForecastBands;
use micro_parquet::models::PivotAgg;
use micro_parquet::shell6::Panel6;
use polars::prelude::{df, AnyValue, DataFrame, Series, DataType};
use std::collections::HashMap;

use super::v6_v1_tests::pump;

const GROUP: &str = "product_master \u{b7} Product_Group";
const TARGET: &str = "product_master \u{b7} Target_Rate_Pct";

/// The model's deposits on `page`.
pub(super) fn rig(name: &str, page: Panel6, dark: bool) -> Rig {
    let mut r = super::v6_m1_tests::rig(name, (1.0, 1536.0, 864.0), dark);
    r.input.time = Some(1.0);
    r.app.active_tab = 0;
    r.app.activate_panel6(page);
    r.draw(4);
    r
}

pub(super) fn new_visual(r: &mut Rig) -> u64 {
    let n = r.app.visual_entries().len();
    r.app.new_visual();
    pump(r, "the visual", &|r| r.app.visual_entries().len() == n + 1);
    r.draw(3);
    r.app.visual_entries().last().expect("a visual").id
}

pub(super) fn ins(r: &mut Rig, id: u64, a: InsAct) {
    let ctx = r.ctx.clone();
    r.app.apply_visual_act(&ctx, Some(id), VisAct::Inspector(a));
    r.draw(2);
}

pub(super) fn spec(r: &Rig, id: u64) -> ChartSpec {
    r.app.visual_spec(id).expect("the visual")
}

/// Waits until the chart on screen is the one its settings ask for.
pub(super) fn drawn(r: &mut Rig, id: u64) -> std::sync::Arc<micro_parquet::charts::data::ChartData> {
    pump(r, "the chart", &|r| {
        r.app.chart_tabs.get(&id).is_some_and(|i| i.next_spec.is_none() && i.pending_sig.is_none() && i.error.is_none() && !i.data.categories.is_empty() && Some(&i.data.spec.value_models) == r.app.visual_spec(id).map(|s| s.value_models).as_ref() && Some(i.data.spec.category.clone()) == r.app.visual_spec(id).map(|s| s.category) && i.data.extra.len() == r.app.visual_spec(id).map(|s| s.measures.len().saturating_sub(1)).unwrap_or(0))
    });
    r.draw(2);
    std::sync::Arc::new(r.app.chart_tabs[&id].data.clone())
}

/// The chart as the Visuals card drew it.
fn laid_out(r: &Rig, id: u64) -> std::sync::Arc<micro_parquet::charts::layout::ChartLayout> {
    crate::ui::chart_render::last_shown(&r.ctx, egui::Id::unique(("visual", id))).expect("drawn").layout.clone()
}

pub(super) fn find(r: &Rig, name: &str) -> Option<egui::Rect> {
    r.app.ws.hint_rects.iter().find(|(n, _)| n == name).map(|(_, x)| *x)
}

fn rect(r: &Rig, name: &str) -> egui::Rect {
    find(r, name).unwrap_or_else(|| panic!("{}: no '{name}' in {:?}", r.what, r.app.ws.hint_rects.iter().map(|(n, _)| n).collect::<Vec<_>>()))
}

pub(super) fn press(r: &mut Rig, name: &str) {
    let at = rect(r, name).center();
    r.click_later(at);
    r.draw(3);
}

/// Points at a field's line, then presses its X, Y1 or Y2 button.
fn pill(r: &mut Rig, letter: &str, field: &str) {
    let at = rect(r, &format!("Field {field}")).center();
    r.step(vec![egui::Event::PointerMoved(at)]);
    r.draw(2);
    press(r, &format!("{letter} {field}"));
}

/// What the join gives, worked out by hand from the 36 deposits: per product group, (balance, balance × target rate).
fn by_group() -> HashMap<&'static str, (f64, f64)> {
    let mut m: HashMap<&'static str, (f64, f64)> = HashMap::new();
    for i in 0..36usize {
        let bal = 1_000_000.0 + i as f64 * 125_000.0;
        let (g, rate) = [("CASA", 6.0), ("CASA", 2.0), ("Term", 9.0), ("CASA", 5.0), ("Term", 9.0)][i % 5];
        let e = m.entry(g).or_default();
        e.0 += bal;
        e.1 += bal * rate;
    }
    m
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6 * b.abs().max(1.0)
}

#[test]
fn t4_a_linked_field_goes_on_the_axes_and_a_linked_rate_is_weighted_by_the_balance() {
    let mut r = rig("t4_linked", Panel6::Visuals, false);
    let id = new_visual(&mut r);
    // the list shows the linked tables, their columns without the table's name in front
    assert!(find(&r, "Table product_master").is_some() && find(&r, "Table branch_master").is_some());
    r.app.shell6.visuals_page.search = "product_".into();
    r.draw(3);
    pill(&mut r, "X", GROUP);
    r.app.shell6.visuals_page.search = "Balance".into();
    r.draw(3);
    pill(&mut r, "Y1", "Balance");
    r.app.shell6.visuals_page.search = "Target".into();
    r.draw(3);
    ins(&mut r, id, InsAct::Type(VisualType::Combo));
    pill(&mut r, "Y2", TARGET);
    let s = spec(&r, id);
    assert_eq!(s.category_model.as_ref().map(|f| f.column.as_str()), Some("Product_Group"), "{}", r.app.status_message);
    let right = vis::value_of(&s, 1).expect("the right value");
    assert_eq!((right.agg, right.weight.as_deref()), (ChartAgg::WeightedAvg, Some("Balance")), "a rate is never added up");
    assert_eq!(s.value_models.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), [TARGET]);
    let d = drawn(&mut r, id);
    let want = by_group();
    assert_eq!(d.categories.len(), want.len());
    for (c, name) in d.categories.iter().enumerate() {
        let (bal, rb) = want[name.as_str()];
        assert!(close(d.values[0][c].expect("bar"), bal), "{name}");
        assert!(close(d.extra[0].values[0][c].expect("line"), rb / bal), "{name}: {:?} not {}", d.extra[0].values[0][c], rb / bal);
    }
    // taking the value out takes its join out, and Undo brings both back
    ins(&mut r, id, InsAct::ClearRight);
    assert!(spec(&r, id).value_models.is_empty());
    r.app.undo_across_panels();
    r.draw(2);
    assert_eq!(spec(&r, id).value_models.len(), 1);
    // a text column of a linked table is no value
    ins(&mut r, id, InsAct::SetY(0, GROUP.into()));
    assert!(r.app.status_message.contains("is not a number"), "{}", r.app.status_message);
}

#[test]
fn t4_a_pivot_weights_a_linked_rate_by_the_balance() {
    let mut r = rig("t4_pivot", Panel6::Pivots, false);
    press(&mut r, crate::ui::v6::pivots::words::NEW_PIVOT);
    pump(&mut r, "the pivot", &|r| r.app.pivot_entries().len() == 1 && r.app.active_pivot().is_some());
    r.draw(3);
    assert!(find(&r, &format!("Field {TARGET}")).is_some());
    for (area, f) in [(Area::Rows, GROUP), (Area::Values, TARGET)] {
        r.app.apply_inspector_act(InspectorAct::Add(area, f.into()));
        crate::ui::tests::settle(&mut r.app);
        r.draw(2);
    }
    let s = r.app.active_pivot().expect("pivot").1;
    assert_eq!((s.values[0].agg, s.values[0].weight_col.as_deref()), (PivotAgg::WeightedAvg, Some("Balance")));
    pump(&mut r, "the numbers", &|r| r.app.tabs[r.app.active_tab].cached_slice.height() >= 2);
    let t = r.app.tabs[r.app.active_tab].cached_slice.clone();
    let cols = t.get_columns();
    let num = |c: &Series, i: usize| c.get(i).ok().and_then(|v: AnyValue| v.try_extract::<f64>().ok());
    let value = cols.iter().find(|c| c.dtype().is_float()).expect("the value column");
    for (g, (bal, rb)) in by_group() {
        let row = (0..t.height()).find(|i| cols[0].get(*i).is_ok_and(|v| v.to_string().contains(g))).unwrap_or_else(|| panic!("no {g}"));
        assert!(close(num(value, row).expect("rate"), rb / bal), "{g}");
    }
}

#[test]
fn t4_a_bullet_shows_each_bars_own_target() {
    let mut r = rig("t4_bullet", Panel6::Visuals, false);
    let id = new_visual(&mut r);
    ins(&mut r, id, InsAct::Type(VisualType::Bullet));
    ins(&mut r, id, InsAct::AddX("Segment".into()));
    ins(&mut r, id, InsAct::SetY(0, "Rate_Pct".into()));
    drawn(&mut r, id);
    ins(&mut r, id, InsAct::SetY(1, "Cost_Of_Funds".into()));
    let s = spec(&r, id);
    assert!(vis::is_bullet(&s), "a target keeps the chart a bullet");
    drawn(&mut r, id);
    // a column that is not a rate has another unit than the bars: no tick is drawn in the wrong place, and the chart says why
    let texts = laid_out(&r, id).texts.iter().map(|t| t.text.clone()).collect::<Vec<_>>().join("|");
    assert!(texts.contains("not in the unit of the bars"), "{texts}");
    ins(&mut r, id, InsAct::SetY(1, TARGET.into()));
    drawn(&mut r, id);
    let tips = laid_out(&r, id).marks.iter().map(|m| m.tip.clone()).collect::<Vec<_>>();
    assert!(tips.len() == 2 && tips.iter().all(|t| t.contains("Target_Rate_Pct") && t.contains("% of target")), "{tips:?}");
    // the files carry both numbers, the bar's and its target
    let d = r.app.chart_tabs[&id].data.clone();
    let opts = micro_parquet::charts::layout::LayoutOpts { dark: false, divisor: 1.0, decimals: 2, unit: String::new(), bare: false, colours: None };
    let html = micro_parquet::charts::echarts::chart_html(&d, &opts).expect("HTML");
    let code = micro_parquet::charts::python::chart_to_python(&d, &opts).expect("Python");
    assert!(html.contains("Target_Rate_Pct") && code.contains("Target_Rate_Pct"));
    let x = r.app.paths.temp_dir.join("t4_bullet.xlsx");
    micro_parquet::charts::xlsx::write_chart_xlsx(&x, &d, &opts).expect("Excel");
    assert!(find(&r, "Right Y-Axis (Combo Line)").is_none(), "the well is named for the target");
    // leaving the bullet for columns drops the target, it is not a second bar
    ins(&mut r, id, InsAct::Type(VisualType::Column));
    assert!(vis::value_of(&spec(&r, id), 1).is_none());
}

#[test]
fn t4_a_treemap_drills_into_a_linked_level() {
    let mut r = rig("t4_treemap", Panel6::Visuals, false);
    let id = new_visual(&mut r);
    ins(&mut r, id, InsAct::Type(VisualType::Treemap));
    ins(&mut r, id, InsAct::AddX("Segment".into()));
    ins(&mut r, id, InsAct::AddX(GROUP.into()));
    ins(&mut r, id, InsAct::SetY(0, "Balance".into()));
    let s = spec(&r, id);
    assert!(s.kind.drill_reason().is_none());
    assert_eq!(vis::x_levels(&s).iter().map(|l| l.short().to_string()).collect::<Vec<_>>(), ["Segment", "Product_Group"]);
    let d = drawn(&mut r, id);
    let total: f64 = d.values[0].iter().flatten().sum();
    assert!(close(total, by_group().values().map(|v| v.0).sum()));
}

/// 24 months of balances, to forecast.
fn months() -> DataFrame {
    let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).expect("epoch");
    let days: Vec<i32> = (0..24).map(|i| (chrono::NaiveDate::from_ymd_opt(2025 + i / 12, (i % 12) as u32 + 1, 28).expect("day") - epoch).num_days() as i32).collect();
    let d = df!("Day" => days, "Balance" => (0..24).map(|i| 1000.0 + 20.0 * i as f64 + ((i * 7) % 5) as f64).collect::<Vec<f64>>()).expect("months");
    let day = d.column("Day").expect("day").cast(&DataType::Date).expect("date");
    d.clone().with_column(day).expect("frame").clone()
}

fn monthly(name: &str, dark: bool) -> (Rig, u64) {
    let mut r = rig(name, Panel6::Visuals, dark);
    let src = crate::ui::tests::parquet_source(&r.app.paths.root_dir.clone(), "months", months());
    let t = crate::ui::tests::open_tab(&mut r.app, src, vec![]);
    r.app.active_tab = t;
    r.app.activate_panel6(Panel6::Visuals);
    r.draw(3);
    r.app.active_tab = t;
    let id = r.app.visual_create(t, "Forecast".into(), ChartSpec::default()).expect("a visual");
    pump(&mut r, "the visual", &|r| r.app.chart_tabs.contains_key(&id) && r.app.tabs.get(r.app.active_tab).is_some_and(|t| t.id == id));
    r.draw(3);
    ins(&mut r, id, InsAct::Type(VisualType::Line));
    let part = DateFieldRef::new("Day", DatePart::MonthYear, r.app.calendar());
    ins(&mut r, id, InsAct::AddXDate(part));
    ins(&mut r, id, InsAct::SetY(0, "Balance".into()));
    (r, id)
}

#[test]
fn t4_a_forecast_reads_every_month_its_bands_change_and_its_notes_are_under_the_chart() {
    let (mut r, id) = monthly("t4_forecast", false);
    drawn(&mut r, id);
    ins(&mut r, id, InsAct::Tab(InspectorTab::Analytics));
    ins(&mut r, id, InsAct::Forecast(true));
    let history = |d: &micro_parquet::charts::data::ChartData| d.categories.len();
    pump(&mut r, "the forecast", &|r| r.app.chart_tabs[&id].data.spec.forecast.is_some());
    r.draw(3);
    let d = r.app.chart_tabs[&id].data.clone();
    let horizon = spec(&r, id).forecast.expect("forecast").horizon;
    assert_eq!(history(&d), 24 + horizon, "no month is folded into Other: {:?} {:?}", d.categories, d.notes);
    let has80 = |d: &micro_parquet::charts::data::ChartData| d.series.iter().any(|s| s.contains("80%"));
    assert!(has80(&d), "{:?}", d.series);
    assert!(!r.app.shell6.visuals_page.notes.is_empty(), "the forecast's notes are under the chart");
    assert!(find(&r, iw::BANDS).is_some());
    ins(&mut r, id, InsAct::Bands(ForecastBands::Only95));
    pump(&mut r, "the 95% band", &|r| !has80(&r.app.chart_tabs[&id].data));
    assert!(r.app.chart_tabs[&id].data.series.iter().any(|s| s.contains("95%")));
    // a bar chart has no forecast, and says so
    ins(&mut r, id, InsAct::Type(VisualType::Column));
    ins(&mut r, id, InsAct::Forecast(true));
    assert!(spec(&r, id).forecast.is_none() && !r.app.status_message.is_empty());
}

#[test]
fn t4_a_target_line_is_drawn_on_bars_and_a_callout_leaves_the_other_notes() {
    let mut r = rig("t4_lines", Panel6::Visuals, false);
    let id = new_visual(&mut r);
    ins(&mut r, id, InsAct::Type(VisualType::Bar));
    ins(&mut r, id, InsAct::AddX("Segment".into()));
    ins(&mut r, id, InsAct::SetY(0, "Balance".into()));
    ins(&mut r, id, InsAct::RefLine(true));
    drawn(&mut r, id);
    pump(&mut r, "the line", &|r| r.app.chart_tabs[&id].data.spec.average_line);
    r.draw(2);
    let shown = laid_out(&r, id);
    assert!(shown.texts.iter().any(|t| t.text.starts_with("Average")), "{:?}", shown.texts.iter().map(|t| &t.text).collect::<Vec<_>>());
    // two notes: switching the callout off takes the first only
    let note = |t: &str| micro_parquet::charts::spec::ChartNote { category: "Retail".into(), text: t.into() };
    let mut s = spec(&r, id);
    s.annotations = vec![note("callout"), note("kept")];
    r.app.visual_put_spec(id, s);
    r.draw(2);
    ins(&mut r, id, InsAct::Callout(false));
    assert_eq!(spec(&r, id).annotations.iter().map(|n| n.text.as_str()).collect::<Vec<_>>(), ["kept"]);
}

#[test]
fn t4_two_visuals_can_be_popped_out_at_once() {
    let mut r = rig("t4_popout", Panel6::Visuals, false);
    let mut ids = Vec::new();
    for x in ["Segment", GROUP] {
        r.app.active_tab = 0;
        let id = new_visual(&mut r);
        ins(&mut r, id, InsAct::AddX(x.into()));
        ins(&mut r, id, InsAct::SetY(0, "Balance".into()));
        drawn(&mut r, id);
        ids.push(id);
    }
    let ctx = r.ctx.clone();
    for id in &ids {
        r.app.apply_visual_act(&ctx, Some(*id), VisAct::PopOut);
        r.app.apply_visual_act(&ctx, Some(*id), VisAct::PopOut);
    }
    assert_eq!(r.app.shell6.visuals_page.popped, ids, "one window each, never two of one visual");
    // a deleted visual takes its window along
    r.app.chart_tabs.remove(&ids[0]);
    r.app.visual_popout_ids();
    assert_eq!(r.app.shell6.visuals_page.popped, ids[1..]);
}

#[test]
fn t4_a_date_part_goes_on_x_only() {
    let (mut r, id) = monthly("t4_parts", false);
    let s = spec(&r, id);
    let part = DateFieldRef::new("Day", DatePart::MonthYear, r.app.calendar());
    assert_eq!(vis::x_levels(&s), vec![DrillLevel::of_part(&part)]);
    assert!(!s.by_value, "months go in time");
    let d = drawn(&mut r, id);
    assert_eq!(d.categories.len(), 24, "every month is on the axis: {:?}", d.categories);
    assert!(d.categories.first().is_some_and(|c| c.contains("2025")), "{:?}", d.categories);
}

pub(super) fn shot(r: &mut Rig, py: &str, png: &std::path::Path, dark: bool) {
    let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
    let json = std::env::temp_dir().join(format!("t4_{}.json", std::process::id()));
    crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
    let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(png).output().expect("rasteriser");
    let _ = std::fs::remove_file(&json);
    assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
}

#[test]
fn t4_write_the_pictures() {
    if std::env::var("V6T4_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("V6T4_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-t4-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out).expect("dir");
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        let mut r = rig("t4_shot", Panel6::Visuals, dark);
        let id = new_visual(&mut r);
        ins(&mut r, id, InsAct::Type(VisualType::Bullet));
        for a in [InsAct::AddX("branch_master \u{b7} Region".into()), InsAct::SetY(0, "Rate_Pct".into()), InsAct::SetY(1, TARGET.into())] {
            ins(&mut r, id, a);
        }
        r.app.shell6.visuals_page.search = "product".into();
        drawn(&mut r, id);
        r.draw(3);
        shot(&mut r, py, &out.join(format!("bullet-{mode}.png")), dark);
        let (mut r, id) = monthly("t4_shot_f", dark);
        ins(&mut r, id, InsAct::Tab(InspectorTab::Analytics));
        ins(&mut r, id, InsAct::Forecast(true));
        pump(&mut r, "the forecast", &|r| r.app.chart_tabs[&id].data.spec.forecast.is_some());
        r.draw(3);
        shot(&mut r, py, &out.join(format!("forecast-{mode}.png")), dark);
    }
}
