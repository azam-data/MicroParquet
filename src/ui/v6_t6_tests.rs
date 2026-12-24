//! v6 T6: the Visuals page's "Next level" and "Expand all" buttons, and the column pickers of "More charts and maps". The model is the
//! prototype's (`v6_m1_tests::rig`). `V6T6_WRITE_SHOTS=1` writes pictures to `target/v6-t6-shots/<edition>/`.

use super::v6_t4_tests::{drawn, find, ins, new_visual, press, rig, shot, spec};
use super::v6_v1_tests::pump;
use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::visuals::words;
use crate::ui::v6::visuals_inspector::InsAct;
use crate::ui::charts_abc::ExtendedChartKind;
use micro_parquet::charts::extended::{drawing, Drawing};
use micro_parquet::charts::extended_data::NO_TARGET;
use micro_parquet::charts::wave_a::WaveAChart;
use micro_parquet::charts::visual::{AT_LOWEST, NO_CHILD};
use micro_parquet::shell6::Panel6;

const GROUP: &str = "product_master \u{b7} Product_Group";

/// Balance by Segment with the product group (a linked column) below it.
fn two_levels(name: &str, dark: bool) -> (Rig, u64) {
    let mut r = rig(name, Panel6::Visuals, dark);
    let id = new_visual(&mut r);
    ins(&mut r, id, InsAct::AddX("Segment".into()));
    ins(&mut r, id, InsAct::AddX(GROUP.into()));
    ins(&mut r, id, InsAct::SetY(0, "Balance".into()));
    drawn(&mut r, id);
    (r, id)
}

/// Waits for the chart of the spec as it is now.
fn settled(r: &mut Rig, id: u64) -> Vec<String> {
    pump(r, "the level", &|r| {
        let s = r.app.visual_spec(id);
        r.app.chart_tabs.get(&id).is_some_and(|i| i.next_spec.is_none() && i.pending_sig.is_none() && s.is_some_and(|s| s.drill_path == i.data.spec.drill_path && s.drill_expand == i.data.spec.drill_expand))
    });
    r.draw(2);
    r.app.chart_tabs[&id].data.categories.clone()
}

fn total(r: &Rig, id: u64) -> f64 {
    r.app.chart_tabs[&id].data.values.iter().flatten().flatten().sum()
}

#[test]
fn t6_the_next_level_and_expand_buttons_work_and_say_when_there_is_no_level_below() {
    let (mut r, id) = two_levels("t6_drill", false);
    let all = total(&r, id);
    // Expand all: both levels, one mark per pair; pressed again, back
    press(&mut r, words::EXPAND);
    let pairs = settled(&mut r, id);
    assert!(spec(&r, id).drill_expand && pairs.len() > 3 && pairs.iter().all(|c| c.contains(" \u{b7} ")), "{pairs:?}");
    assert!((total(&r, id) - all).abs() < 1e-6 * all);
    press(&mut r, words::EXPAND);
    assert!(settled(&mut r, id).iter().all(|c| !c.contains(" \u{b7} ")));
    // Next level: the product groups over every segment
    press(&mut r, words::NEXT_LEVEL);
    let mut groups = settled(&mut r, id);
    groups.sort();
    assert_eq!(groups, ["CASA", "Term"]);
    assert!((total(&r, id) - all).abs() < 1e-6 * all);
    // the last level: both say so, and nothing changes
    let at = spec(&r, id);
    press(&mut r, words::NEXT_LEVEL);
    assert_eq!(r.app.status_message, AT_LOWEST);
    press(&mut r, words::EXPAND);
    assert_eq!(r.app.status_message, NO_CHILD);
    assert_eq!(spec(&r, id), at);
    // Drill up goes back
    press(&mut r, words::DRILL_UP);
    settled(&mut r, id);
    assert_eq!(spec(&r, id).category, "Segment");
}

/// "More charts and maps" on a form, with the columns it picks itself.
fn studio(r: &mut Rig, kind: ExtendedChartKind) {
    r.app.activate_panel6(Panel6::Visuals);
    r.app.shell6.charts_abc.open = true;
    r.app.shell6.charts_abc.selected = kind;
    r.draw(2);
    pump(r, "the form", &|r| !r.app.shell6.charts_abc.loading && r.app.shell6.charts_abc.data.as_ref().is_some_and(|d| d.as_ref().map_or(true, |d| d.chart.kind == kind.label())));
    r.draw(2);
}

#[test]
fn t6_the_gauge_waits_for_a_target() {
    let mut r = rig("t6_more", Panel6::Visuals, false);
    studio(&mut r, ExtendedChartKind::Gauge);
    let data = |r: &Rig| r.app.shell6.charts_abc.data.clone().expect("worked out");
    assert_eq!(data(&r).expect_err("no target is made up"), NO_TARGET);
    r.app.shell6.charts_abc.picks.target = Some(250.0);
    r.draw(2);
    pump(&mut r, "the gauge", &|r| matches!(&r.app.shell6.charts_abc.data, Some(Ok(_))));
    match drawing(&data(&r).expect("a gauge"), "").expect("drawn") {
        Drawing::A(WaveAChart::Gauge { target, .. }) => assert_eq!(target, 250.0),
        other => panic!("{other:?}"),
    }
}

#[test]
fn t6_write_the_pictures() {
    if std::env::var("V6T6_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("V6T6_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-t6-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out).expect("dir");
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        let (mut r, id) = two_levels("t6_shot", dark);
        assert!(find(&r, words::EXPAND).is_some());
        press(&mut r, words::EXPAND);
        settled(&mut r, id);
        shot(&mut r, py, &out.join(format!("expand-{mode}.png")), dark);
        studio(&mut r, ExtendedChartKind::Combo);
        shot(&mut r, py, &out.join(format!("more-charts-{mode}.png")), dark);
    }
}
