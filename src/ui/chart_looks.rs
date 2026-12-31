//! The chart studio's cells for the look of the marks: the palette, and the shape of lines, bars and slices (`charts::looks`).

use crate::ui::kit::controls::{checkbox, combo};
use crate::ui::window_kit::Flow;
use crate::ui::v6::visuals_looks::words;
use micro_parquet::charts::looks::{ChartPalette, LineShape, RoundShape};
use micro_parquet::charts::spec::{ChartKind, ChartSpec};

type Fields = Vec<(String, egui::Rect)>;

pub(crate) fn palette_cell(ui: &mut egui::Ui, flow: &mut Flow, spec: &mut ChartSpec, fields: &mut Fields) {
    flow.cell(ui, words::PALETTE, |ui| {
        let r = combo::from_id_salt("chart_palette").width(ui.available_width()).selected_text(spec.palette.label()).show_ui(ui, |ui| {
            for p in ChartPalette::ALL {
                ui.selectable_value(&mut spec.palette, p, p.label());
            }
        });
        fields.push((words::PALETTE.to_string(), r.response.rect));
    });
}

pub(crate) fn shape_cells(ui: &mut egui::Ui, flow: &mut Flow, spec: &mut ChartSpec, fields: &mut Fields) {
    if matches!(spec.kind, ChartKind::Line | ChartKind::Area) {
        flow.cell(ui, words::LINE, |ui| {
            let mut shape = spec.line_shape();
            let r = combo::from_id_salt("chart_line_shape").width(ui.available_width()).selected_text(shape.label()).show_ui(ui, |ui| {
                for s in LineShape::ALL {
                    ui.selectable_value(&mut shape, s, s.label());
                }
            });
            fields.push((words::LINE.to_string(), r.response.rect));
            if shape != spec.line_shape() {
                spec.set_line_shape(shape);
            }
        });
    }
    if spec.kind == ChartKind::Line {
        flow.cell(ui, "Markers", |ui| {
            let mut on = !spec.marks.no_dots;
            let r = checkbox(ui, &mut on, words::DOTS);
            fields.push((words::DOTS.to_string(), r.rect));
            spec.marks.no_dots = !on;
        });
    }
    if spec.kind == ChartKind::Bar && !spec.bullet {
        flow.cell(ui, "Ends", |ui| {
            let r = checkbox(ui, &mut spec.marks.round_bars, words::ROUND_BARS);
            fields.push((words::ROUND_BARS.to_string(), r.rect));
        });
    }
    if spec.kind == ChartKind::Donut {
        flow.cell(ui, words::ROUND, |ui| {
            let r = combo::from_id_salt("chart_round_shape").width(ui.available_width()).selected_text(spec.marks.round.label()).show_ui(ui, |ui| {
                for s in RoundShape::ALL {
                    ui.selectable_value(&mut spec.marks.round, s, s.label());
                }
            });
            fields.push((words::ROUND.to_string(), r.response.rect));
        });
    }
}
