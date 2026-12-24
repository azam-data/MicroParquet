//! A pivot card's table on the dashboard, drawn as the prototype's: a shaded heading, a line under every row, numbers in mono. A
//! Compact pivot has one label column with indents; Outline and Tabular have one column for each Rows field, as on the Pivots page.

use crate::ui::prelude::*;
use micro_parquet::dashboard::{heading_with_unit, CellKind, ItemUnit, TableData};
use micro_parquet::pivot_table::GRAND_TOTAL_LABEL;

/// The most rows a card draws.
const MAX_ROWS: usize = 300;
/// The rows whose texts set the column widths.
const WIDTH_ROWS: usize = 60;

/// One label of a row: its text, its indent, and the Rows field it filters by when it is clicked.
struct Label {
    text: String,
    indent: f32,
    level: Option<usize>,
}

struct Line {
    labels: Vec<Label>,
    bold: bool,
    blank: bool,
    keys: Option<Vec<Option<String>>>,
}

/// What a double-click asks for: the row, the value column, and the line's Rows values when the pivot is grouped.
pub(crate) type CellHit = (usize, String, Option<Vec<Option<String>>>);

fn lines_of(t: &TableData) -> (Vec<String>, Vec<Line>) {
    if let Some(n) = &t.nested {
        let compact = n.layout.is_nested();
        let lines = n.rows.iter().take(MAX_ROWS).map(|r| {
            let bold = r.is_subtotal() || r.label == GRAND_TOTAL_LABEL;
            let own = if compact { 0 } else { r.level };
            let labels = r.labels.iter().enumerate().map(|(c, text)| Label {
                text: text.clone(),
                indent: if compact { r.level as f32 * theme::NESTED_INDENT_PX } else { 0.0 },
                level: (c == own && !bold && !text.is_empty()).then_some(r.level),
            });
            Line { labels: labels.collect(), bold, blank: r.is_blank(), keys: Some(r.keys.clone()) }
        });
        let heads = if compact { vec![n.fields.join(" / ")] } else { n.label_headers.clone() };
        return (heads, lines.collect());
    }
    let cols = t.df.get_columns();
    let word = |c: usize, i: usize| cols.get(c).map(|s| MicroParquetApp::dash_cell_text(t, s, i, None, ItemUnit::default())).unwrap_or_default();
    let lines = (0..t.df.height().min(MAX_ROWS)).map(|i| {
        let texts: Vec<String> = (0..t.label_columns).map(|c| word(c, i)).collect();
        let bold = texts.first().is_some_and(|s| s == GRAND_TOTAL_LABEL);
        let labels = texts.into_iter().enumerate().map(|(c, text)| Label { level: (text != GRAND_TOTAL_LABEL && !text.is_empty()).then_some(c), indent: 0.0, text });
        Line { labels: labels.collect(), bold, blank: false, keys: None }
    });
    (cols.iter().take(t.label_columns).map(|c| c.name().to_string()).collect(), lines.collect())
}

impl MicroParquetApp {
    /// Draws the table. A click on a row label comes back as (the Rows field it belongs to, its text), named "Row <item> <text>"
    /// in `rects`; a double-click on a value asks for the rows behind it.
    pub(crate) fn draw_dash_table(ui: &mut egui::Ui, id: &str, t: &TableData, unit: ItemUnit, rects: &mut Vec<(String, egui::Rect)>) -> (Option<(usize, String)>, Option<CellHit>) {
        let tk = *theme::tokens(ui.visuals().dark_mode);
        let (label_heads, lines) = lines_of(t);
        let flat = t.df.get_columns();
        let values: Vec<_> = match &t.nested {
            Some(n) => n.values.get_columns().iter().collect(),
            None => flat.iter().skip(t.label_columns).collect(),
        };
        // the Columns value, then the value's own name ("CASA \u{b7} Balance (Sum)"); a rate's percent sign is on its numbers
        let value_heads: Vec<String> = values.iter().enumerate().map(|(k, c)| {
            let name = match t.nested.as_ref().and_then(|n| n.heads.get(k)) {
                Some((over, chip)) if !over.is_empty() && !chip.is_empty() => format!("{over} \u{b7} {chip}"),
                Some((_, chip)) if !chip.is_empty() => chip.clone(),
                _ => c.name().to_string(),
            };
            if t.kind_of(k) == CellKind::Share { name } else { heading_with_unit(&name, t.kind_of(k), unit) }
        }).collect();
        let value_text = |k: usize, i: usize| -> String {
            let s = Self::dash_cell_text(t, values[k], i, Some(k), unit);
            if s.is_empty() || t.kind_of(k) != CellKind::Share { s } else { format!("{s}%") }
        };
        let head_font = egui::FontId::new(theme::DASH_TABLE_HEAD_TEXT, theme::family_semibold());
        let label_font = |bold: bool| egui::FontId::new(theme::DASH_TABLE_TEXT, if bold { theme::family_semibold() } else { egui::FontFamily::Proportional });
        let value_font = |bold: bool| egui::FontId::new(theme::DASH_TABLE_TEXT, if bold { theme::family_mono_semibold() } else { egui::FontFamily::Monospace });
        let width = |ui: &egui::Ui, text: &str, font: egui::FontId| ui.painter().layout_no_wrap(text.to_string(), font, tk.ink).size().x + 2.0 * theme::DASH_TABLE_PAD;
        let mut widths: Vec<f32> = Vec::new();
        for (c, head) in label_heads.iter().enumerate() {
            let texts = lines.iter().take(WIDTH_ROWS).filter_map(|l| l.labels.get(c).map(|b| width(ui, &b.text, label_font(l.bold)) + b.indent));
            widths.push(texts.fold(width(ui, head, head_font.clone()), f32::max));
        }
        for (k, head) in value_heads.iter().enumerate() {
            let texts = lines.iter().enumerate().take(WIDTH_ROWS).map(|(i, l)| width(ui, &value_text(k, i), value_font(l.bold)));
            widths.push(texts.fold(width(ui, head, head_font.clone()), f32::max));
        }
        // a table narrower than its card fills it, as the prototype's `w-full`
        let spare = (ui.available_width() - widths.iter().sum::<f32>()).max(0.0) / widths.len().max(1) as f32;
        widths.iter_mut().for_each(|w| *w += spare);
        let total: f32 = widths.iter().sum();

        let mut clicked: Option<(usize, String)> = None;
        let mut cell_hit: Option<CellHit> = None;
        let mut cell_rects: Vec<(String, egui::Rect)> = Vec::new();
        // a card cut off at its edge must show that it scrolls: thin bars that stay visible, not egui's hover-only ones
        let mut bars = egui::style::ScrollStyle { foreground_color: true, ..egui::style::ScrollStyle::thin() };
        bars.dormant_background_opacity = 0.0;
        bars.dormant_handle_opacity = theme::DASH_SCROLL_DORMANT;
        theme::no_scroll_effects(&mut bars);
        ui.spacing_mut().scroll = bars;
        let pad = egui::vec2(theme::DASH_TABLE_PAD, 0.0);
        egui::ScrollArea::both().id_salt(("dash_table", id.to_string())).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let (head, _) = ui.allocate_exact_size(egui::vec2(total, theme::DASH_TABLE_HEAD_H), egui::Sense::hover());
            ui.painter().rect_filled(head, 0.0, tk.header_bg);
            let rule = |ui: &egui::Ui, r: egui::Rect| ui.painter().hline(r.x_range(), r.bottom() - theme::HALF, theme::line(tk.border));
            rule(ui, head);
            let mut x = head.left();
            for (c, name) in label_heads.iter().chain(&value_heads).enumerate() {
                let cell = egui::Rect::from_min_size(egui::pos2(x, head.top()), egui::vec2(widths[c], head.height())).shrink2(pad);
                x += widths[c];
                let right = c >= label_heads.len();
                let (at, align) = if right { (cell.right_center(), egui::Align2::RIGHT_CENTER) } else { (cell.left_center(), egui::Align2::LEFT_CENTER) };
                ui.painter().text(at, align, name, head_font.clone(), tk.ink);
            }
            for (i, line) in lines.iter().enumerate() {
                let (row, _) = ui.allocate_exact_size(egui::vec2(total, theme::DASH_TABLE_ROW_H), egui::Sense::hover());
                rule(ui, row);
                if line.blank {
                    continue;
                }
                let mut x = row.left();
                let mut next = |c: usize| {
                    let cell = egui::Rect::from_min_size(egui::pos2(x, row.top()), egui::vec2(widths[c], row.height()));
                    x += widths[c];
                    cell.shrink2(pad)
                };
                for (c, l) in line.labels.iter().enumerate() {
                    let cell = next(c);
                    let at = cell.left_center() + egui::vec2(l.indent, 0.0);
                    let drawn = ui.painter().text(at, egui::Align2::LEFT_CENTER, &l.text, label_font(line.bold), tk.ink);
                    let Some(level) = l.level else { continue };
                    let r = ui.interact(drawn, ui.scope_id().with(("dash_row", id, i, c)), egui::Sense::click()).on_hover_text("Click to filter the page by this row");
                    rects.push((format!("Row {} {}", id, l.text), r.rect));
                    if r.clicked() {
                        clicked = Some((level, l.text.clone()));
                    }
                }
                for (k, col) in values.iter().enumerate() {
                    let cell = next(label_heads.len() + k);
                    ui.painter().text(cell.right_center(), egui::Align2::RIGHT_CENTER, value_text(k, i), value_font(line.bold), tk.ink);
                    let r = ui.interact(cell, ui.scope_id().with(("dash_cell", id, i, k)), egui::Sense::click()).on_hover_text("Double-click to see the rows behind this number");
                    cell_rects.push((format!("Cell {} {} {}", id, i, col.name()), r.rect));
                    if r.double_clicked() {
                        cell_hit = Some((i, col.name().to_string(), line.keys.clone()));
                    }
                }
            }
        });
        rects.extend(cell_rects);
        (clicked, cell_hit)
    }
}
