//! v6 V2: chart labels on the Visuals page against the prototype (Pivotry-v6.html, `renderChartSvg` and `placeChartLabels`):
//! every value says its unit ("583.0M"), the value axis too, no two labels touch, and the chart's text grows with the card as
//! the prototype's 780-wide drawing does. `V2_WRITE_SHOTS=1` writes the pictures to `target/v6-v2-shots/<edition>/`.

use super::v6_v1_tests::{ins, pump, ready, rig};
use crate::ui::prelude::*;
use crate::ui::render_tests_p4::Rig;
use crate::ui::tests::settle;
use crate::ui::v6::visuals_inspector::InsAct;
use micro_parquet::charts::layout::{ChartLayout, Role};
use micro_parquet::charts::visual::VisualType;

fn shown(r: &Rig, id: u64) -> ChartLayout {
    crate::ui::chart_render::last_shown(&r.ctx, egui::Id::unique(("visual", id))).expect("the visual's chart").layout.as_ref().clone()
}

fn texts(l: &ChartLayout, role: Role) -> Vec<String> {
    l.texts.iter().filter(|t| t.role == role).map(|t| t.text.clone()).collect()
}

#[test]
fn v2_the_visual_says_its_unit_on_every_value_and_tick_and_no_two_texts_touch() {
    let (mut r, id) = rig("v2_units", (1.0, 1536.0, 864.0), false);
    r.draw(3);
    let l = shown(&r, id);
    let w = r.what.clone();
    let labels = texts(&l, Role::Label);
    assert_eq!(labels.len(), 6, "{w}: a value on each of the six bars: {labels:?}");
    // the V1 gap: "6,891.00" with the unit in the description; now "6,891.0M" as the prototype's "583.0M"
    assert!(labels.iter().all(|t| t.ends_with('M') && t.split('.').nth(1).map(|d| d.len()) == Some(2)), "{w}: {labels:?}");
    assert!(labels.contains(&"6,891.0M".to_string()), "{w}: {labels:?}");
    let ticks = texts(&l, Role::Tick);
    assert!(ticks.iter().filter(|t| *t != "0").all(|t| t.ends_with('M')), "{w}: the axis follows the unit: {ticks:?}");
    for (i, a) in l.texts.iter().enumerate() {
        for b in l.texts.iter().skip(i + 1) {
            assert!(!a.rect.shrink(0.5).intersects(b.rect.shrink(0.5)), "{w}: '{}' overlaps '{}'", a.text, b.text);
        }
    }
    // the card is about 1,150 wide at 1536 x 864: the text is the prototype's 10 px scaled as its 780 x 380 view box is scaled to
    // the card (v6 Q3: the view box keeps 380 high and widens with the card, up to 1.45 x 780)
    use micro_parquet::charts::tokens::proto as pr;
    let tick_pt = l.texts.iter().find(|t| t.role == Role::Tick).map(|t| t.pt).expect("a tick");
    let vw = (pr::VIEW_H * l.rect.width() / l.rect.height()).clamp(pr::VIEW_W * 0.55, pr::VIEW_W * 1.45);
    let factor = (l.rect.width() / vw).min(l.rect.height() / pr::VIEW_H);
    assert!(factor > 1.2, "{w}: a wide card: {:?}", l.rect);
    assert!((tick_pt - pr::TICK_PT * factor).abs() < 0.05, "{w}: tick text {tick_pt} for a factor of {factor}");
    // a line keeps every value off its neighbours too
    ins(&mut r, id, InsAct::Type(VisualType::Line));
    pump(&mut r, "the line", &ready);
    r.draw(3);
    let l = shown(&r, id);
    for (i, a) in l.texts.iter().enumerate() {
        for b in l.texts.iter().skip(i + 1) {
            assert!(!a.rect.shrink(0.5).intersects(b.rect.shrink(0.5)), "{w} line: '{}' overlaps '{}'", a.text, b.text);
        }
    }
}

#[test]
fn v2_write_the_pictures() {
    if std::env::var("V2_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("V2_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/v6-v2-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out_dir).expect("dir");
    for dark in [false, true] {
        let (mut r, id) = rig("v2_shot", (1.0, 1536.0, 864.0), dark);
        for name in ["Visuals-labels", "Visuals-line-labels"] {
            if name == "Visuals-line-labels" {
                ins(&mut r, id, InsAct::Type(VisualType::Line));
                pump(&mut r, "the line", &ready);
            }
            r.draw(3);
            settle(&mut r.app);
            let out = r.ctx.run_ui(r.input.clone(), |c| r.app.frame_ui(c));
            let json = std::env::temp_dir().join(format!("v2_{}_{name}.json", std::process::id()));
            crate::ui::render_tests_r::dump_output(&r.ctx, out, &json, dark);
            let png = out_dir.join(format!("{name}{}.png", if dark { "-dark" } else { "" }));
            let res = std::process::Command::new(py).args(["-I", "tools/egui_mesh_png.py"]).arg(&json).arg(&png).output().expect("rasteriser");
            let _ = std::fs::remove_file(&json);
            assert!(res.status.success(), "{}", String::from_utf8_lossy(&res.stderr));
        }
    }
}
