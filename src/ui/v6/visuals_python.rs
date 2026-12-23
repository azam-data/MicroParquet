//! v6 P3: a Python chart on the Visuals page. The prototype has no Python chart, so the page keeps its own look: the chart in its
//! card (the script's picture, `charts::picture`), and an inspector that shows the script and opens it in the Python editor.
//! "+ Python Chart" beside "+ New Visual" starts one. The script is changed only in the editor, and kept with Save Chart, which
//! goes through the Visuals page's one change path (`visual_edit`), so Undo and the step log see it.

use super::model::{button, button_size, caps, galley, line_h, mono, Look, Mc};
use super::visuals::VisAct;
use crate::ui::prelude::*;
use micro_parquet::charts::spec::ChartSpec;

/// The words of the Python chart pieces (not in the prototype).
pub mod words {
    pub const NEW_PYTHON: &str = "+ Python Chart";
    pub const NEW_PYTHON_TIP: &str = "A chart drawn by a Python script (matplotlib or seaborn) from the first data table";
    pub const HEAD: &str = "Python chart";
    pub const ABOUT: &str = "Drawn by its Python script, which ends with pivotry.show(fig). It runs again when its table or a dashboard filter changes. Where Python can't run, the last picture is shown.";
    pub const SCRIPT: &str = "Script";
    pub const EDIT: &str = "Edit Python Script";
    pub const TABLE: &str = "Table";
    pub const SUBTITLE: &str = "Python chart \u{b7} drawn by its script";
    pub const NOT_HERE: &str = "A Python chart is drawn by its script: change it in the Python editor.";
}

impl MicroParquetApp {
    /// The inspector of a Python chart: what it is, its table, its script, and the button that opens it in the editor.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn visual_python_inspector(&mut self, ui: &mut egui::Ui, side: egui::Rect, m: &Mc, id: u64, spec: &ChartSpec, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        ui.painter().rect_filled(side, 0.0, c.surface);
        ui.painter().vline(side.left() + 0.5, side.y_range(), theme::line(c.border));
        let inner = side.shrink(theme::VIS_BUILD_PAD);
        let mut y = inner.top();
        let head = caps(ui, words::HEAD, theme::VIS_LABEL, c.muted);
        ui.painter().galley(egui::pos2(inner.left(), y), head.clone(), c.muted);
        y += head.size().y + theme::VIS_PY_GAP;
        let about = ui.painter().layout(words::ABOUT.to_string(), egui::FontId::new(theme::VIS_PY_TEXT, egui::FontFamily::Proportional), c.text2, inner.width());
        ui.painter().galley(egui::pos2(inner.left(), y), about.clone(), c.text2);
        y += about.size().y + theme::VIS_PY_GAP * 2.0;
        let table = self.chart_tabs.get(&id).and_then(|i| i.source_tab).and_then(|s| self.tabs.iter().find(|t| t.id == s)).map(|t| t.title.clone()).unwrap_or_default();
        let l = caps(ui, words::TABLE, theme::VIS_LABEL, c.muted);
        ui.painter().galley(egui::pos2(inner.left(), y), l.clone(), c.muted);
        y += l.size().y + theme::VIS_PY_GAP * 0.5;
        let v = galley(ui, &table, theme::VIS_PY_TEXT, theme::family_semibold(), c.text, Some(inner.width()));
        ui.painter().galley(egui::pos2(inner.left(), y), v.clone(), c.text);
        y += v.size().y + theme::VIS_PY_GAP * 2.0;
        let size = button_size(ui, words::EDIT, true);
        let br = egui::Rect::from_min_size(egui::pos2(inner.left(), y), egui::vec2(inner.width(), size.y));
        if button(ui, br, words::EDIT, Look::Primary, true, None, m).clicked() {
            acts.push(VisAct::EditPython);
        }
        rects.push((words::EDIT.to_string(), br));
        y = br.bottom() + theme::VIS_PY_GAP * 2.0;
        let l = caps(ui, words::SCRIPT, theme::VIS_LABEL, c.muted);
        ui.painter().galley(egui::pos2(inner.left(), y), l.clone(), c.muted);
        y += l.size().y + theme::VIS_PY_GAP * 0.5;
        let code = egui::Rect::from_min_max(egui::pos2(inner.left(), y), inner.max);
        if code.height() <= line_h(theme::VIS_PY_CODE) {
            return;
        }
        ui.painter().rect(code, egui::epaint::CornerRadiusF32::same(theme::VIS_PY_RADIUS), m.canvas, theme::line(c.border), egui::StrokeKind::Middle);
        let script = spec.python.as_ref().map(|p| p.script.as_str()).unwrap_or("");
        let job = super::python_editor::highlight(script, self.dark_mode, c.text);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(code.shrink(theme::VIS_PY_PAD)));
        child.set_clip_rect(code.shrink(theme::VIS_PY_PAD).intersect(ui.clip_rect()));
        egui::ScrollArea::both().id_salt("vis_py_script").auto_shrink([false, false]).show(&mut child, |ui| {
            let mut job = job;
            for s in job.sections.iter_mut() {
                s.format.font_id = egui::FontId::new(theme::VIS_PY_CODE, mono());
            }
            ui.label(job);
        });
        rects.push((words::SCRIPT.to_string(), code));
    }

    /// Export ▸ "PNG picture" on a Python chart: its last picture, as the script drew it, to a file the owner picks. A drawn
    /// chart has no PNG yet (the line is greyed), so this is never reached for one.
    pub(crate) fn visual_export_png(&mut self, id: u64) {
        use super::visuals::words as vw;
        let Some(spec) = self.visual_spec(id) else { return };
        let Some(py) = spec.python else {
            self.status_message = vw::PNG_LATER.to_string();
            return;
        };
        let Some(pic) = py.last.filter(|p| !p.png_b64.is_empty()) else {
            self.status_message = vw::PY_NO_PICTURE.to_string();
            return;
        };
        let bytes = match pic.png() {
            Ok(b) => b,
            Err(e) => {
                self.status_message = format!("{e:#}");
                return;
            }
        };
        let title = self.tabs.iter().find(|t| t.id == id).map(|t| t.title.clone()).unwrap_or_default();
        let name = format!("{}.png", micro_parquet::charts::echarts::file_stem(&title));
        let picked = match self.chart.export_path_override.clone() {
            Some(p) => Some(p),
            None => rfd::FileDialog::new().add_filter("PNG picture", &["png"]).set_file_name(&name).set_title("Save the chart as a picture").save_file(),
        };
        let Some(path) = picked else { return };
        self.status_message = match std::fs::write(&path, bytes) {
            Ok(()) => format!("Saved the chart picture to {}.", path.display()),
            Err(e) => format!("The picture could not be saved to {}: {e}. Pick another folder and try again.", path.display()),
        };
    }

    /// "+ Python Chart" in the tab bar, at `x`; gives the next free x.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn visual_python_link(&self, ui: &mut egui::Ui, x: f32, cy: f32, off: Option<&str>, m: &Mc, acts: &mut Vec<VisAct>, rects: &mut Vec<(String, egui::Rect)>) -> f32 {
        let c = &m.c;
        let size = button_size(ui, words::NEW_PYTHON, true);
        let nr = egui::Rect::from_min_size(egui::pos2(x, cy - size.y * 0.5), size);
        let resp = ui.interact(nr, ui.scope_id().with("vis_new_python"), if off.is_none() { egui::Sense::click() } else { egui::Sense::hover() });
        if off.is_none() && resp.hovered() {
            ui.painter().rect_filled(nr, egui::epaint::CornerRadiusF32::same(theme::XS_BTN_RADIUS), c.hover);
        }
        let ink = if off.is_none() { c.accent } else { c.muted };
        let g = galley(ui, words::NEW_PYTHON, theme::XS_BTN_TEXT, theme::family_semibold(), ink, None);
        ui.painter().galley(nr.center() - g.size() * 0.5, g, ink);
        rects.push((words::NEW_PYTHON.to_string(), nr));
        let resp = match off {
            Some(why) => resp.on_hover_text(why),
            None => resp.on_hover_text(words::NEW_PYTHON_TIP),
        };
        if resp.clicked() && off.is_none() {
            acts.push(VisAct::NewPythonChart);
        }
        nr.right()
    }
}
