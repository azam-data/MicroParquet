//! The colourful palette and the everyday variations in the app: picked in the Format tab, in the chart studio and in More charts, one
//! change each, with Undo; and the gallery's new cards. `EVERYDAY_WRITE_SHOTS=1` writes pictures to `target/everyday-shots/<edition>/`.

use super::v6_t4_tests::{find, press, shot};
use super::v6_v1_tests::{ins, pump, ready, rig};
use crate::ui::render_tests_p4::Rig;
use crate::ui::v6::visuals_inspector::{InsAct, InspectorTab};
use crate::ui::v6::visuals_looks::words;
use micro_parquet::charts::gallery::card_by_id;
use micro_parquet::charts::layout::{ChartLayout, Prim};
use micro_parquet::charts::looks::{ChartPalette, LineShape, RoundShape, COLOURFUL_LIGHT};
use micro_parquet::charts::spec::ChartSpec;
use micro_parquet::charts::visual::VisualType;

const SIZE: (f32, f32, f32) = (1.0, 1536.0, 864.0);

fn spec(r: &Rig, id: u64) -> ChartSpec {
    r.app.visual_spec(id).expect("the visual")
}

fn laid_out(r: &Rig, id: u64) -> std::sync::Arc<ChartLayout> {
    crate::ui::chart_render::last_shown(&r.ctx, egui::Id::unique(("visual", id))).expect("drawn").layout.clone()
}

fn uses(l: &ChartLayout, hex: u32) -> bool {
    let c = crate::ui::theme::hex(hex);
    l.prims.iter().any(|p| match p {
        Prim::Rect { fill, .. } | Prim::Tris { fill, .. } | Prim::Flat { fill, .. } | Prim::Circle { fill, .. } => *fill == c,
        Prim::Line { col, .. } | Prim::Outline { col, .. } => *col == c,
        Prim::Image { .. } => false,
    })
}

/// Opens the list under `label` and clicks `item` in it.
fn choose(r: &mut Rig, label: &str, item: &str) {
    let field = find(r, label).unwrap_or_else(|| panic!("no '{label}'"));
    r.click_later(field.center());
    let p = r.draw(2);
    let row = p.boxes.iter().filter(|(t, b)| t == item && b.top() > field.bottom() - 1.0 && b.left() < field.right() && b.right() > field.left()).map(|x| x.1).min_by(|a, b| a.top().total_cmp(&b.top())).unwrap_or_else(|| panic!("'{item}' is not in '{label}'"));
    r.click_later(row.center());
    pump(r, "the numbers", &ready);
    r.draw(3);
}

#[test]
fn the_palette_and_the_shapes_are_picked_in_the_format_tab_and_undone() {
    let (mut r, id) = rig("everyday_format", SIZE, false);
    ins(&mut r, id, InsAct::Tab(InspectorTab::Format));
    r.draw(2);
    assert!(spec(&r, id).palette.is_app(), "a new chart has the app's colours");
    assert!(!uses(&laid_out(&r, id), COLOURFUL_LIGHT[0]));
    choose(&mut r, words::PALETTE, "Colourful");
    assert_eq!(spec(&r, id).palette, ChartPalette::Colourful);
    let l = laid_out(&r, id);
    assert!(uses(&l, COLOURFUL_LIGHT[0]) && uses(&l, COLOURFUL_LIGHT[1]), "the chart on the page has them");
    assert!(r.app.project.step_log.iter().any(|l| l.change.contains("Colour Palette: Colourful")), "the step log says it");
    r.app.undo_or_redo(false);
    pump(&mut r, "the numbers", &ready);
    assert!(spec(&r, id).palette.is_app(), "Undo takes it back");
    // each form shows its own shapes, and no other's
    assert!(find(&r, words::ROUND_BARS).is_some() && find(&r, words::LINE).is_none() && find(&r, words::ROUND).is_none());
    press(&mut r, words::ROUND_BARS);
    assert!(spec(&r, id).marks.round_bars);
    ins(&mut r, id, InsAct::Type(VisualType::Line));
    pump(&mut r, "the numbers", &ready);
    r.draw(2);
    choose(&mut r, words::LINE, LineShape::Smooth.label());
    press(&mut r, words::DOTS);
    let s = spec(&r, id);
    assert!(s.line_shape() == LineShape::Smooth && s.marks.no_dots && !s.stepped);
    choose(&mut r, words::LINE, LineShape::Stepped.label());
    let s = spec(&r, id);
    assert!(s.stepped && !s.marks.smooth, "one shape at a time");
    ins(&mut r, id, InsAct::Type(VisualType::Donut));
    pump(&mut r, "the numbers", &ready);
    r.draw(2);
    choose(&mut r, words::ROUND, RoundShape::Pie.label());
    assert_eq!(spec(&r, id).marks.round, RoundShape::Pie);
    assert!(laid_out(&r, id).marks.iter().filter_map(|m| m.slice).all(|s| s.r_in == 0.0), "a pie has no hole");
}

#[test]
fn a_card_of_the_gallery_gives_the_visual_its_shape() {
    let (mut r, id) = rig("everyday_cards", SIZE, false);
    let use_card = |r: &mut Rig, name: &str| {
        r.app.shell6.visuals_page.gallery_for = Some(id);
        r.app.chart_use_card(card_by_id(name).expect("a card"));
        pump(r, "the numbers", &ready);
        r.draw(2);
        spec(r, id)
    };
    assert_eq!(use_card(&mut r, "smooth-line").line_shape(), LineShape::Smooth);
    assert_eq!(use_card(&mut r, "stepped-line").line_shape(), LineShape::Stepped);
    assert!(use_card(&mut r, "plain-line").marks.no_dots);
    assert_eq!(use_card(&mut r, "half-donut").marks.round, RoundShape::HalfDonut);
    let s = use_card(&mut r, "bar");
    assert!(s.marks.is_plain() && !s.stepped, "a plain card takes the shapes away again");
}

/// Every chart of the "All charts" tab has a picture of its own.
#[test]
fn every_card_has_a_picture() {
    use crate::ui::v6::chart_gallery::{Item, GROUPS};
    let icons = include_str!("../../assets/designs/chart_icons.js");
    for id in GROUPS.iter().flat_map(|(_, l)| l.iter()).filter_map(|i| if let Item::Chart(id) = i { Some(*id) } else { None }) {
        let name = crate::ui::v6::chart_gallery::icon_of(id);
        assert!(icons.contains(&format!("\n    {name}:")) || icons.contains(&format!("\n    '{name}':")), "{id}: no picture '{name}'");
    }
}

#[test]
fn more_charts_take_the_palette_too() {
    let mut r = super::v6_wave_d_tests::open("everyday_more", false);
    super::v6_wave_d_tests::show(&mut r, crate::ui::charts_abc::ExtendedChartKind::Lollipop).expect("a lollipop");
    let p = r.draw(2);
    let chip = p.boxes.iter().find(|(t, _)| t == ChartPalette::Colourful.label()).map(|x| x.1).expect("the chip");
    r.click_later(chip.center());
    pump(&mut r, "the chart", &|r| matches!(&r.app.shell6.charts_abc.data, Some(Ok(d)) if d.chart.palette == ChartPalette::Colourful));
    let c = &r.app.shell6.charts_abc;
    let (l, ..) = crate::ui::charts_abc::build_extended_chart(c, c.data.as_ref(), egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 400.0)), false).expect("drawn");
    assert!(uses(&l, COLOURFUL_LIGHT[0]));
}

#[test]
fn everyday_write_the_pictures() {
    if std::env::var("EVERYDAY_WRITE_SHOTS").is_err() {
        return;
    }
    let py = crate::ui::ds0_harness::python_bin().expect("EVERYDAY_WRITE_SHOTS=1 needs python3 with numpy and Pillow");
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/everyday-shots").join(micro_parquet::edition::EDITION_ID);
    std::fs::create_dir_all(&out).expect("dir");
    for dark in [false, true] {
        let (mut r, id) = rig("everyday_shots", SIZE, dark);
        let save = |r: &mut Rig, name: &str| shot(r, py, &out.join(format!("{name}{}.png", if dark { "-dark" } else { "" })), dark);
        ins(&mut r, id, InsAct::Tab(InspectorTab::Format));
        let change = |r: &mut Rig, name: &str, t: VisualType, f: &dyn Fn(&mut ChartSpec)| {
            ins(r, id, InsAct::Type(t));
            pump(r, "the numbers", &ready);
            let mut s = spec(r, id);
            f(&mut s);
            ins(r, id, InsAct::Set(name.to_string(), Box::new(s)));
            pump(r, "the numbers", &ready);
            r.draw(3);
            save(r, name);
        };
        change(&mut r, "columns", VisualType::Column, &|s| {
            s.palette = ChartPalette::Colourful;
            s.marks.round_bars = true;
        });
        change(&mut r, "smooth-line", VisualType::Line, &|s| s.set_line_shape(LineShape::Smooth));
        change(&mut r, "combo", VisualType::Combo, &|_| {});
        change(&mut r, "pie", VisualType::Donut, &|s| s.marks.round = RoundShape::Pie);
        change(&mut r, "half-donut", VisualType::Donut, &|s| s.marks.round = RoundShape::HalfDonut);
        change(&mut r, "treemap", VisualType::Treemap, &|_| {});
        r.app.open_chart_gallery();
        // until it has faded in
        for _ in 0..4 {
            r.draw(2);
            r.input.time = Some(r.input.time.unwrap_or(0.0) + 0.5);
        }
        save(&mut r, "gallery");
        let mut r = super::v6_wave_d_tests::open("everyday_more_shot", dark);
        r.app.shell6.charts_abc.picks.palette = ChartPalette::Colourful;
        super::v6_wave_d_tests::show(&mut r, crate::ui::charts_abc::ExtendedChartKind::Marimekko).expect("a marimekko");
        r.app.shell6.charts_abc.picks.palette = ChartPalette::Colourful;
        r.draw(2);
        pump(&mut r, "the chart", &|r| matches!(&r.app.shell6.charts_abc.data, Some(Ok(d)) if d.chart.palette == ChartPalette::Colourful));
        save(&mut r, "more-charts");
    }
}
