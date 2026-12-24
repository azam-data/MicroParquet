//! v6 V1: the Visuals page against the prototype (Pivotry-v6.html, `renderVisualsWorkspace`): a new visual, the toolbar, the chart
//! types (Combo = one chart on two value axes, v6 Q3), the X hierarchy, the rate rule, sort and top N, average line and trend, undo, the pop-out.
//! `V1_WRITE_SHOTS=1` writes the pictures to `target/v6-v1-shots/<edition>/`.

use crate::ui::prelude::*;
use crate::ui::render_tests::screen;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::{open_tab, settle, test_app};
use crate::ui::v6::visuals::VisAct;
use crate::ui::v6::visuals_inspector::InsAct;
use micro_parquet::charts::spec::ChartAgg;
use micro_parquet::charts::visual::{self as vis, VisualType};
use micro_parquet::shell6::Panel6;
use polars::prelude::{col, df, DataType, IntoLazy};

pub(super) fn deposits() -> DataFrame {
    let n = 36usize;
    let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).expect("epoch");
    let day = (chrono::NaiveDate::from_ymd_opt(2026, 12, 18).expect("day") - epoch).num_days() as i32;
    let d = df!(
        "Region" => (0..n).map(|i| ["Dhaka", "Chattogram", "Rajshahi", "Sylhet", "Khulna", "Barishal"][i % 6]).collect::<Vec<_>>(),
        "Segment" => (0..n).map(|i| ["Retail", "Corporate"][i % 2]).collect::<Vec<_>>(),
        "As_Of_Date" => vec![day; n],
        "Balance" => (0..n).map(|i| 1_000_000.0 + i as f64 * 57_375_000.0).collect::<Vec<f64>>(),
        "Rate_Pct" => (0..n).map(|i| 6.5 + (i % 7) as f64 * 0.25).collect::<Vec<f64>>()
    )
    .expect("deposits");
    d.lazy().with_column(col("As_Of_Date").cast(DataType::Date)).collect().expect("date")
}

pub(super) fn pump(r: &mut Rig, what: &str, done: &dyn Fn(&Rig) -> bool) {
    for _ in 0..800 {
        if done(r) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        // the chart tabs look for a changed chart on a timer
        r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.5);
        r.draw(1);
    }
    panic!("{}: timed out waiting for {what}", r.what);
}

/// The visual's numbers are worked out for the chart it shows now.
pub(super) fn ready(r: &Rig) -> bool {
    r.app.visual_entries().first().and_then(|e| r.app.chart_tabs.get(&e.id)).is_some_and(|i| i.next_spec.is_none() && i.pending_sig.is_none() && !i.data.categories.is_empty())
}

/// The deposits table and a new visual of it, the Visuals page open.
pub(super) fn rig(name: &str, size: (f32, f32, f32), dark: bool) -> (Rig, u64) {
    let mut app = test_app(name);
    app.use_shell6_rail = true;
    app.dark_mode = dark;
    app.shell6.rail_collapsed = true;
    app.num_format = NumberDisplayFormat::BdtMillion;
    let (ctx, input) = screen(size.0, size.1, size.2);
    theme::apply_ui_theme(&ctx, dark, 1.0);
    let src = crate::ui::tests::parquet_source(&app.paths.root_dir.clone(), "alco_deposits", deposits());
    open_tab(&mut app, src, vec![]);
    app.project.active = true;
    app.activate_panel6(Panel6::Visuals);
    let mut r = Rig { app, ctx, input, what: format!("{name} {}x{}", size.1, size.2) };
    r.input.time = Some(r.input.time.unwrap_or(0.0) + 1.0);
    r.draw(2);
    pump(&mut r, "the field list", &|r| r.app.shell6.visuals_page.fields.is_some() || r.app.visual_entries().is_empty());
    r.app.new_visual();
    pump(&mut r, "the visual's tab", &|r| !r.app.visual_entries().is_empty());
    let id = r.app.visual_entries().first().map(|e| e.id).unwrap_or_else(|| panic!("a visual: {}", r.app.status_message));
    // a new visual is blank (U2): these tests look at Balance by Region
    super::v6_u2_tests::fill_visual(&mut r.app, id, "Region", "Balance");
    pump(&mut r, "the visual's numbers", &ready);
    r.draw(3);
    (r, id)
}

fn rect(r: &Rig, name: &str) -> egui::Rect {
    let rs = &r.app.ws.hint_rects;
    rs.iter().find(|(n, _)| n == name).map(|(_, x)| *x).unwrap_or_else(|| panic!("{}: no '{name}' in {:?}", r.what, rs.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>()))
}

fn spec(r: &Rig, id: u64) -> micro_parquet::charts::spec::ChartSpec {
    r.app.visual_spec(id).expect("the visual")
}

pub(super) fn act(r: &mut Rig, id: u64, a: VisAct) {
    let ctx = r.ctx.clone();
    r.app.apply_visual_act(&ctx, Some(id), a);
}

pub(super) fn ins(r: &mut Rig, id: u64, a: InsAct) {
    act(r, id, VisAct::Inspector(a));
}

#[test]
fn v1_a_new_visual_is_a_column_chart_of_text_by_balance_on_the_prototypes_layout() {
    let (mut r, id) = rig("v1_layout", (1.0, 1536.0, 864.0), false);
    let s = spec(&r, id);
    assert_eq!(vis::type_of(&s), Some(VisualType::Column));
    assert_eq!(vis::level_text(&s), "Region");
    let m = vis::value_of(&s, 0).expect("Left Y");
    assert_eq!((m.column.as_deref(), m.agg), (Some("Balance"), ChartAgg::Sum), "the first number that is not a rate");
    // the totals are the engine's: Dhaka is the Polars sum of its rows
    let data = r.app.chart_tabs.get(&id).expect("chart").data.clone();
    let df = deposits();
    let dhaka: f64 = df.column("Region").expect("r").str().expect("s").into_iter().zip(df.column("Balance").expect("b").f64().expect("f").into_iter()).filter(|(a, _)| *a == Some("Dhaka")).map(|(_, v)| v.unwrap_or(0.0)).sum();
    let at = data.categories.iter().position(|c| c == "Dhaka").expect("Dhaka");
    assert!((data.values[0][at].expect("a value") - dhaka).abs() < 1e-6, "Dhaka {:?} vs {dhaka}", data.values[0][at]);
    // the prototype at 1536 x 864: toolbar 40 high, inspector 308 wide, the card under the toolbar, the tab bar under the card
    r.draw(2);
    let w = r.what.clone();
    let sort = rect(&r, "Sort");
    assert!(sort.bottom() <= theme::SHELL_TOP_BAR_H + theme::VIS_TOOLBAR_H + 1.0, "{w}: the toolbar is 40 high: {sort:?}");
    let card = rect(&r, "Visual card");
    let tabs = rect(&r, words_new());
    assert!(card.top() > sort.bottom() && card.bottom() < tabs.top(), "{w}: card {card:?} between toolbar and tabs {tabs:?}");
    let tabsr = rect(&r, "Inspector tabs");
    assert!((1536.0 - tabsr.left() - theme::VIS_INSPECTOR_W).abs() < theme::VIS_SEG_PAD * 3.0, "{w}: the inspector is 308 wide: {tabsr:?}");
    for t in VisualType::ALL {
        let _ = rect(&r, &format!("Type {}", t.label()));
    }
    // the chart is drawn, with no message
    let shown = crate::ui::chart_render::last_shown(&r.ctx, egui::Id::unique(("visual", id))).expect("the chart is drawn");
    assert!(shown.layout.message.is_none(), "{w}: {:?}", shown.layout.message);
}

fn words_new() -> &'static str {
    crate::ui::v6::visuals::words::NEW_VISUAL
}

#[test]
fn v1_combo_is_one_chart_with_the_rate_balance_weighted_and_undo_takes_it_back() {
    let (mut r, id) = rig("v1_combo", (1.0, 1536.0, 864.0), false);
    ins(&mut r, id, InsAct::Type(VisualType::Combo));
    let s = spec(&r, id);
    assert!(vis::is_combo(&s), "{}", r.app.status_message);
    let right = vis::value_of(&s, 1).expect("Right Y");
    assert_eq!(right.column.as_deref(), Some("Rate_Pct"), "the rate goes on the right");
    assert_eq!((right.agg, right.weight.as_deref()), (ChartAgg::WeightedAvg, Some("Balance")), "owner rule: a rate is balance-weighted");
    pump(&mut r, "the combo's numbers", &ready);
    // the right panel's Dhaka rate is the balance-weighted average of its rows
    let data = r.app.chart_tabs.get(&id).expect("chart").data.clone();
    let df = deposits();
    let (mut num, mut den) = (0.0, 0.0);
    for i in 0..df.height() {
        if df.column("Region").expect("r").str().expect("s").get(i) == Some("Dhaka") {
            let (b, rate) = (df.column("Balance").expect("b").f64().expect("f").get(i).expect("b"), df.column("Rate_Pct").expect("r").f64().expect("f").get(i).expect("r"));
            num += b * rate;
            den += b;
        }
    }
    let at = data.categories.iter().position(|c| c == "Dhaka").expect("Dhaka");
    let got = data.extra.first().and_then(|m| m.values.first()).and_then(|v| v[at]).unwrap_or_else(|| panic!("the rate measure: {:?}", data.extra));
    assert!((got - num / den).abs() < 1e-9, "weighted {got} vs {}", num / den);
    // undo on the Visuals page takes the type back
    r.app.undo_across_panels();
    assert_eq!(vis::type_of(&spec(&r, id)), Some(VisualType::Column), "{}", r.app.status_message);
    r.app.redo_across_panels();
    assert!(vis::is_combo(&spec(&r, id)));
    // v6 Q3: the combo is one chart, bars on the left axis and the line on the right
    r.draw(2);
    let shown = crate::ui::chart_render::last_shown(&r.ctx, egui::Id::unique(("visual", id))).expect("drawn");
    assert_eq!(shown.layout.panels.len(), 2, "two value axes");
    assert_eq!(shown.layout.panels[0].plot, shown.layout.panels[1].plot, "one plot");
    // Treemap and Bullet are drawn now
    ins(&mut r, id, InsAct::Type(VisualType::Treemap));
    assert_eq!(vis::type_of(&spec(&r, id)), Some(VisualType::Treemap));
    ins(&mut r, id, InsAct::Type(VisualType::Bullet));
    assert_eq!(vis::type_of(&spec(&r, id)), Some(VisualType::Bullet));
}

#[test]
fn v1_x_levels_sort_and_top_n() {
    let (mut r, id) = rig("v1_x", (1.0, 1536.0, 864.0), false);
    ins(&mut r, id, InsAct::AddX("Segment".into()));
    assert_eq!(vis::x_levels(&spec(&r, id)).len(), 2);
    ins(&mut r, id, InsAct::RemoveX(1));
    assert_eq!(vis::x_levels(&spec(&r, id)).len(), 1);
    act(&mut r, id, VisAct::Sort);
    assert!(vis::sorted_ascending(&spec(&r, id)));
    act(&mut r, id, VisAct::Top(3));
    assert_eq!(vis::top_choice(&spec(&r, id)), 3);
    pump(&mut r, "the top 3", &ready);
    let data = r.app.chart_tabs.get(&id).expect("chart").data.clone();
    assert_eq!(data.categories.len(), 4, "three regions and Other: {:?}", data.categories);
    assert_eq!(data.categories.last().map(String::as_str), Some("Other"));
    let vals: Vec<f64> = data.values[0][..3].iter().map(|v| v.expect("v")).collect();
    assert!(vals.windows(2).all(|w| w[0] <= w[1]), "ascending: {vals:?}");
}

#[test]
fn v1_average_line_and_trend_are_drawn_and_kept() {
    let (mut r, id) = rig("v1_analytics", (1.0, 1536.0, 864.0), false);
    ins(&mut r, id, InsAct::RefLine(true));
    ins(&mut r, id, InsAct::Trend(true));
    let s = spec(&r, id);
    assert!(s.average_line && s.trend);
    pump(&mut r, "the numbers", &ready);
    r.draw(2);
    let shown = crate::ui::chart_render::last_shown(&r.ctx, egui::Id::unique(("visual", id))).expect("drawn");
    let texts: Vec<String> = shown.layout.texts.iter().map(|t| t.text.clone()).collect();
    assert!(texts.iter().any(|t| t.starts_with("Average")), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Trend"), "{texts:?}");
    // the trend runs through the bars in the axis's units (a money axis in Millions): it ends near the last bar's top
    let plot = shown.layout.panels.first().expect("a panel").plot;
    let trend = shown.layout.texts.iter().find(|t| t.text == "Trend").expect("trend");
    let last = shown.layout.marks.iter().filter(|mk| mk.panel == 0 && mk.series == 0).max_by(|a, b| a.rect.center().x.total_cmp(&b.rect.center().x)).expect("a bar");
    assert!(trend.rect.top() > plot.top() + 10.0 && (trend.rect.bottom() - last.rect.top()).abs() < plot.height() * 0.2, "trend {:?} last bar {:?} plot {plot:?}", trend.rect, last.rect);
    // the average is the plain mean of the bars
    let data = r.app.chart_tabs.get(&id).expect("chart").data.clone();
    let vals: Vec<f64> = data.values[0].iter().flatten().copied().collect();
    let mean = vals.iter().sum::<f64>() / vals.len() as f64;
    assert!((vis::average_of(&data).expect("avg") - mean).abs() < 1e-6);
    // a project keeps them
    let json = serde_json::to_string(&s).expect("json");
    let back: micro_parquet::charts::spec::ChartSpec = serde_json::from_str(&json).expect("back");
    assert!(back.average_line && back.trend);
}

#[test]
fn v1_viewer_mode_changes_nothing_and_the_pop_out_opens() {
    let (mut r, id) = rig("v1_viewer", (1.0, 1536.0, 864.0), false);
    act(&mut r, id, VisAct::PopOut);
    assert_eq!(r.app.shell6.visuals_page.popped, vec![id]);
    r.draw(2);
    r.app.shell6.mode = micro_parquet::shell6::AppMode::Viewer;
    let before = spec(&r, id);
    ins(&mut r, id, InsAct::Type(VisualType::Line));
    act(&mut r, id, VisAct::Sort);
    assert_eq!(spec(&r, id), before);
    assert!(r.app.status_message.contains("Viewer mode"), "{}", r.app.status_message);
    r.draw(2);
}

#[test]
fn v1_write_the_pictures() {
    if std::env::var("V1_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("V1_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-v1-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        let (mut r, id) = rig("v1_shot", (1.0, 1536.0, 864.0), dark);
        for name in ["Visuals", "Visuals-format", "Visuals-analytics"] {
            match name {
                "Visuals-format" => ins(&mut r, id, InsAct::Tab(crate::ui::v6::visuals_inspector::InspectorTab::Format)),
                "Visuals-analytics" => {
                    ins(&mut r, id, InsAct::Tab(crate::ui::v6::visuals_inspector::InspectorTab::Analytics));
                    ins(&mut r, id, InsAct::RefLine(true));
                    ins(&mut r, id, InsAct::Trend(true));
                    pump(&mut r, "the numbers", &ready);
                }
                _ => {}
            }
            r.draw(3);
            settle(&mut r.app);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("v1_{}_{name}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        }
    }
}
