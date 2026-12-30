//! The Format tab's look of the marks: the chart's colour palette, and the shape of its lines, bars and slices. Each is one change of the
//! chart through `visual_edit`; the wording of the choices is the engine's (`charts::looks`).

use super::model::Mc;
use super::visuals::VisAct;
use super::visuals_format::row_select;
use super::visuals_inspector::{proto_choice, InsAct};
use crate::ui::prelude::*;
use micro_parquet::charts::looks::{ChartPalette, LineShape, RoundShape};
use micro_parquet::charts::spec::{ChartKind, ChartSpec};
use micro_parquet::charts::visual as vis;

pub mod words {
    pub const PALETTE: &str = "Colour Palette";
    pub const LINE: &str = "Line Shape";
    pub const ROUND: &str = "Shape";
    pub const DOTS: &str = "Dots on the line";
    pub const ROUND_BARS: &str = "Rounded bar ends";
}

fn set(spec: &ChartSpec, acts: &mut Vec<VisAct>, label: String, f: impl FnOnce(&mut ChartSpec)) {
    let mut s = spec.clone();
    f(&mut s);
    acts.push(VisAct::Inspector(InsAct::Set(label, Box::new(s))));
}

/// The palette of every chart, then what the chart's own form has: the line, the bar ends, or donut, pie and half donut.
pub(super) fn rows(ui: &mut egui::Ui, m: &Mc, spec: &ChartSpec, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
    let list: Vec<(ChartPalette, String)> = ChartPalette::ALL.iter().map(|p| (*p, p.label().to_string())).collect();
    if let Some(p) = row_select(ui, m, words::PALETTE, "vis_palette", spec.palette.label(), &list, &spec.palette, None, rects) {
        set(spec, acts, format!("{}: {}", words::PALETTE, p.label()), |s| s.palette = p);
    }
    let combo = vis::is_combo(spec);
    if matches!(spec.kind, ChartKind::Line | ChartKind::Area) || combo {
        let cur = spec.line_shape();
        let list: Vec<(LineShape, String)> = LineShape::ALL.iter().map(|p| (*p, p.label().to_string())).collect();
        if let Some(l) = row_select(ui, m, words::LINE, "vis_line_shape", cur.label(), &list, &cur, None, rects) {
            set(spec, acts, format!("{}: {}", words::LINE, l.label()), |s| s.set_line_shape(l));
        }
    }
    if spec.kind == ChartKind::Donut {
        let list: Vec<(RoundShape, String)> = RoundShape::ALL.iter().map(|p| (*p, p.label().to_string())).collect();
        if let Some(r) = row_select(ui, m, words::ROUND, "vis_round_shape", spec.marks.round.label(), &list, &spec.marks.round, None, rects) {
            set(spec, acts, format!("{}: {}", words::ROUND, r.label()), |s| s.marks.round = r);
        }
    }
    let mut tick = |ui: &mut egui::Ui, on: bool, label: &str, f: &dyn Fn(&mut ChartSpec, bool)| {
        let mut on = on;
        let r = proto_choice(ui, m, &mut on, label, true, egui::FontId::proportional(theme::VIS_FORM_TEXT), None);
        rects.push((label.to_string(), r.rect));
        if r.changed() {
            set(spec, acts, format!("{label}: {}", if on { "on" } else { "off" }), |s| f(s, on));
        }
        ui.add_space(theme::VIS_CARD_IN_GAP);
    };
    if spec.kind == ChartKind::Line || combo {
        tick(ui, !spec.marks.no_dots, words::DOTS, &|s, on| s.marks.no_dots = !on);
    }
    if spec.kind == ChartKind::Bar && !spec.bullet {
        tick(ui, spec.marks.round_bars, words::ROUND_BARS, &|s, on| s.marks.round_bars = on);
    }
}
