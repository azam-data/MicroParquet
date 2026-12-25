//! The yield-curve manager (Phase 4 V4): lists the curves of `portable_data/curves`, edits the
//! points of one, imports a two-column CSV and saves, duplicates to a new date or deletes a curve.

use crate::ui::prelude::*;
use crate::ui::window_kit as kit;
use chrono::NaiveDate;
use micro_parquet::curves::{
    curves_dir, delete_curve, parse_curve_csv, save_curve, validate_points, CurveStore, YieldCurve,
};

/// What the dialog drew, for the render tests.
#[derive(Clone, Debug)]
pub struct CurveRects {
    pub list: egui::Rect,
    pub list_rows: Vec<(String, egui::Rect)>,
    pub editor: egui::Rect,
    pub point_rows: Vec<egui::Rect>,
    pub fields: Vec<(String, egui::Rect)>,
    pub buttons: Vec<(String, egui::Rect)>,
    pub message: egui::Rect,
    /// The warning above the fields of a stored curve.
    pub warning: egui::Rect,
}

impl Default for CurveRects {
    fn default() -> Self {
        let n = egui::Rect::NOTHING;
        Self { list: n, list_rows: Vec::new(), editor: n, point_rows: Vec::new(), fields: Vec::new(), buttons: Vec::new(), message: n, warning: n }
    }
}

/// The curve being edited, as typed.
#[derive(Clone, Debug, Default)]
pub struct CurveEditor {
    pub date: String,
    pub currency: String,
    pub source: String,
    pub points: Vec<FtpPoint>,
    /// The date of the file this was opened from (`None` for a new curve).
    pub opened_from: Option<NaiveDate>,
}

#[derive(Default)]
pub struct CurvesState {
    pub store: CurveStore,
    pub editor: CurveEditor,
    /// A line under the editor: (is it an error?, text).
    pub message: Option<(bool, String)>,
    pub confirm_delete: bool,
    /// "Save curve" would change a curve that is already stored: asks first.
    pub confirm_overwrite: bool,
    pub rects: CurveRects,
}

impl CurvesState {
    /// Reads the folder again.
    pub fn reload(&mut self) {
        self.store = CurveStore::load(&curves_dir());
    }

    /// The curve as typed, or what is wrong with it.
    pub fn typed_curve(&self) -> Result<YieldCurve, String> {
        let e = &self.editor;
        let date = NaiveDate::parse_from_str(e.date.trim(), "%Y-%m-%d").map_err(|_| "Type the curve's date as YYYY-MM-DD (for example 2026-01-01).".to_string())?;
        if e.currency.trim().is_empty() {
            return Err("Type the curve's currency (for example BDT). Every curve needs one.".to_string());
        }
        validate_points(&e.points).map_err(|err| format!("{:#}", err))?;
        Ok(YieldCurve { date, currency: e.currency.trim().to_string(), source: e.source.trim().to_string(), points: e.points.clone() })
    }

    /// Opens a curve of the store in the editor.
    pub fn open(&mut self, date: NaiveDate) {
        if let Some(c) = self.store.curves.iter().find(|c| c.date == date) {
            self.editor = CurveEditor { date: c.date.format("%Y-%m-%d").to_string(), currency: c.currency.clone(), source: c.source.clone(), points: c.points.clone(), opened_from: Some(c.date) };
            self.message = None;
            self.confirm_delete = false;
            self.confirm_overwrite = false;
        }
    }

    /// A new curve: today's currency, no date, two sample rows to overwrite.
    pub fn new_curve(&mut self) {
        self.editor = CurveEditor { currency: "BDT".to_string(), points: vec![FtpPoint { tenor_days: 30, ftp_rate: 0.0 }, FtpPoint { tenor_days: 365, ftp_rate: 0.0 }], ..Default::default() };
        self.message = None;
        self.confirm_delete = false;
        self.confirm_overwrite = false;
    }

    /// Replaces the points with those of a CSV; the reason when the text is not a curve.
    pub fn import_csv_text(&mut self, text: &str) -> Result<usize, String> {
        match parse_curve_csv(text) {
            Ok(points) => {
                let n = points.len();
                self.editor.points = points;
                self.message = Some((false, format!("Imported {} points. Check them, set the date and save.", n)));
                Ok(n)
            }
            Err(e) => {
                let msg = format!("{:#}", e);
                self.message = Some((true, format!("The CSV was not used: {}", msg)));
                Err(msg)
            }
        }
    }

    /// Saves the curve in the editor as `<date>.json`. A curve of that date that is not the one
    /// being edited is not overwritten.
    pub fn save(&mut self) -> Result<std::path::PathBuf, String> {
        let curve = self.typed_curve()?;
        if self.editor.opened_from != Some(curve.date) && self.store.curves.iter().any(|c| c.date == curve.date) {
            return Err(format!("A curve dated {} already exists. Select it in the list to change it, or choose another date.", curve.date));
        }
        let path = save_curve(&curves_dir(), &curve).map_err(|e| format!("{:#}", e))?;
        self.reload();
        self.editor.opened_from = Some(curve.date);
        self.message = Some((false, format!("Saved {}.", path.display())));
        Ok(path)
    }

    /// The stored curve the editor was opened from.
    pub fn opened_curve(&self) -> Option<&YieldCurve> {
        let d = self.editor.opened_from?;
        self.store.curves.iter().find(|c| c.date == d)
    }


    /// "Save curve" in the dialog: a new date is saved at once; a change to a stored curve first
    /// asks (`confirm_overwrite`), and no change writes nothing.
    pub fn save_asking(&mut self) -> Result<(), String> {
        let typed = self.typed_curve()?;
        if let Some(old) = self.opened_curve() {
            if old.date == typed.date {
                if *old == typed {
                    self.message = Some((false, "Nothing changed, so nothing was saved.".to_string()));
                    return Ok(());
                }
                self.message = None;
                self.confirm_overwrite = true;
                return Ok(());
            }
        }
        self.save().map(|_| ())
    }

    /// Writes the editor's curve under the date typed, leaving the curve it was opened from as it was.
    /// The date must be a new one.
    pub fn save_as_new_date(&mut self) -> Result<std::path::PathBuf, String> {
        let typed = self.typed_curve()?;
        if self.editor.opened_from == Some(typed.date) {
            return Err(format!("The date is still {}. Type the new curve's date first (for example the day the rates changed), then click Save as new date.", typed.date));
        }
        self.save()
    }

    /// Deletes the curve that was opened.
    pub fn delete_opened(&mut self) -> Result<(), String> {
        let Some(date) = self.editor.opened_from else {
            return Err("Select a saved curve to delete.".to_string());
        };
        delete_curve(&curves_dir(), date).map_err(|e| format!("{:#}", e))?;
        self.reload();
        self.new_curve();
        self.message = Some((false, format!("Deleted the curve of {}.", date)));
        Ok(())
    }
}

impl MicroParquetApp {
    pub(crate) fn open_yield_curves(&mut self) {
        self.curves.reload();
        match self.curves.store.curves.last().map(|c| c.date) {
            Some(d) => self.curves.open(d),
            None => self.curves.new_curve(),
        }
        self.active_tool = ActiveToolModal::YieldCurves;
    }

    /// The saved curves at the left, the newest first, and the files that cannot be used.
    fn curve_list(&mut self, ui: &mut egui::Ui, rects: &mut CurveRects) -> Option<&'static str> {
        let mut action = None;
        ui.horizontal(|ui| {
            for (name, id) in [("New curve", "new"), ("Import CSV\u{2026}", "import")] {
                let r = theme::xs_button(ui, name);
                rects.buttons.push((name.to_string(), r.rect));
                if r.clicked() {
                    action = Some(id);
                }
            }
        });
        kit::gap(ui);
        let selected = self.curves.editor.opened_from;
        if self.curves.store.curves.is_empty() {
            kit::empty(ui, "No curve yet. Make one, or import a CSV.");
        }
        let mut opened = None;
        for c in self.curves.store.curves.iter().rev() {
            let day = c.date.format("%Y-%m-%d").to_string();
            let r = kit::nav_item(ui, &day, &format!("{}, {} points", c.currency, c.points.len()), None, selected == Some(c.date));
            rects.list_rows.push((day, r.rect));
            if r.clicked() {
                opened = Some(c.date);
            }
        }
        for (file, reason) in &self.curves.store.problems {
            kit::gap(ui);
            // the reason starts with "Curve file X.json: ": the file is named once, in front
            let reason = reason.strip_prefix(&format!("Curve file {file}: ")).unwrap_or(reason);
            kit::said(ui, Some(kit::Tone::Stopped), &format!("{file}: {reason}"));
        }
        if let Some(date) = opened {
            self.curves.open(date);
        }
        action
    }

    /// The boxes of the open curve.
    fn curve_editor(&mut self, ui: &mut egui::Ui, check: &Result<YieldCurve, String>, rects: &mut CurveRects) {
        let e = &mut self.curves.editor;
        kit::side_by_side(ui, 2, |c| {
            rects.fields.push(("Date".to_string(), kit::mono_box(&mut c[0], "Date (YYYY-MM-DD)", &mut e.date).rect));
            rects.fields.push(("Currency".to_string(), kit::mono_box(&mut c[1], "Currency", &mut e.currency).rect));
        });
        kit::gap(ui);
        rects.fields.push(("Source".to_string(), kit::text_box(ui, "Source", &mut e.source).rect));
        kit::gap(ui);
        kit::side_by_side(ui, 2, |c| {
            kit::label(&mut c[0], "Tenor (days)");
            kit::label(&mut c[1], "Rate (%)");
        });
        let mut remove: Option<usize> = None;
        for (i, p) in e.points.iter_mut().enumerate() {
            let row = ui.scope(|ui| {
                kit::side_by_side(ui, 2, |c| {
                    let w = c[0].available_width();
                    c[0].add_sized(egui::vec2(w, theme::CONTROL_H), egui::DragValue::new(&mut p.tenor_days));
                    kit::from_right(&mut c[1], theme::CONTROL_H, |ui| {
                        if theme::xs_button(ui, "Remove").clicked() {
                            remove = Some(i);
                        }
                        let w = ui.available_width();
                        ui.add_sized(egui::vec2(w, theme::CONTROL_H), egui::DragValue::new(&mut p.ftp_rate).speed(0.05).max_decimals(4)); // not a size: drag speed and decimals
                    });
                });
            });
            rects.point_rows.push(row.response.rect);
        }
        if let Some(i) = remove {
            e.points.remove(i);
        }
        if ui.horizontal(|ui| theme::xs_button(ui, "+ Add point")).inner.clicked() {
            let next = e.points.last().map(|p| p.tenor_days + 1).unwrap_or(1);
            e.points.push(FtpPoint { tenor_days: next, ftp_rate: 0.0 });
        }
        kit::gap(ui);
        let (tone, text) = match (check, &self.curves.message) {
            (Err(e), _) => (kit::Tone::Look, e.clone()),
            (Ok(_), Some((bad, m))) => (if *bad { kit::Tone::Stopped } else { kit::Tone::Good }, m.clone()),
            (Ok(c), _) if self.curves.confirm_overwrite => (kit::Tone::Look, format!("Replace the stored curve of {} with these points? Its FTP_Curve_Id changes, and so does the FTP of deals priced on it.", c.date)),
            (Ok(c), None) => (kit::Tone::Good, format!("Ready to save as {}.", micro_parquet::curves::curve_file_name(c.date))),
        };
        rects.message = ui.scope(|ui| kit::strip(ui, tone, &text)).response.rect;
    }

    pub(crate) fn render_curves_modal(&mut self, ctx: &egui::Context, _cols: Vec<String>) -> ModalOutcome {
        let mut open = true;
        let mut close = false;
        let mut rects = CurveRects::default();
        let check = self.curves.typed_curve();
        let mut action: Option<&'static str> = None;
        let title = format!("{}  Yield curves", theme::ph::CHART_LINE);
        theme::modal(&title).large().open(&mut open).show(ctx, |d| {
            // both sides change the same curve, one after the other
            let this = std::cell::RefCell::new((&mut *self, &mut rects, &mut action));
            d.split(
                Some(theme::CURVES_LIST_W),
                false,
                |ui| {
                    let (app, rects, action) = &mut *this.borrow_mut();
                    let list = ui.scope(|ui| app.curve_list(ui, rects));
                    rects.list = list.response.rect;
                    if list.inner.is_some() {
                        **action = list.inner;
                    }
                },
                |ui| {
                    let (app, rects, _) = &mut *this.borrow_mut();
                    let editor = ui.scope(|ui| {
                        kit::side_by_side(ui, 2, |c| {
                            app.curve_editor(&mut c[0], &check, rects);
                            curve_picture(&mut c[1], &app.curves.editor.points);
                            if let Some(old) = app.curves.opened_curve() {
                                kit::gap(&mut c[1]);
                                rects.warning = c[1].scope(|ui| {
                                    kit::strip(ui, kit::Tone::Look, &format!("You are editing the curve dated {} (FTP_Curve_Id {}). Saving over it changes the FTP of every deal priced on it. To keep it, type a new date and press \"Save as new date\".", old.date.format("%Y-%m-%d"), micro_parquet::curves::curve_id(old)));
                                }).response.rect;
                            }
                        });
                    });
                    rects.editor = editor.response.rect;
                },
            );
            let (overwrite, delete, opened) = (self.curves.confirm_overwrite, self.curves.confirm_delete, self.curves.editor.opened_from.is_some());
            let mut pressed_left = None;
            let mut at_left = Vec::new();
            d.footer_left(
                |ui| {
                    if overwrite || !opened {
                        return;
                    }
                    let (text, id) = if delete { ("Yes, delete it", "delete_yes") } else { ("Delete curve", "delete") };
                    let r = theme::danger_button(ui, text);
                    at_left.push((text.to_string(), r.rect));
                    pressed_left = r.clicked().then_some(id);
                },
                |ui| {
                    let mut add = |ui: &mut egui::Ui, name: &str, problem: Option<&str>, primary: bool, id: &'static str| {
                        let r = ui.add_enabled_ui(problem.is_none(), |ui| if primary { theme::primary_button(ui, name) } else { ui.button(name) }).inner;
                        rects.buttons.push((name.to_string(), r.rect));
                        let r = match problem {
                            Some(p) => r.on_disabled_hover_text(p),
                            None => r,
                        };
                        if r.clicked() {
                            action = Some(id);
                        }
                    };
                    let problem = check.as_ref().err().map(|e| e.as_str());
                    if overwrite {
                        add(ui, "Yes, replace it", None, true, "overwrite_yes");
                        add(ui, "Go back", None, false, "overwrite_no");
                    } else if delete {
                        add(ui, "Go back", None, true, "delete_no");
                    } else {
                        add(ui, "Save curve", problem, true, "save");
                        if opened {
                            add(ui, "Save as new date", problem, false, "save_new");
                        }
                        add(ui, "Close", None, false, "close");
                    }
                },
            );
            rects.buttons.extend(at_left);
            action = action.or(pressed_left);
        });
        close |= !open;
        self.curves.rects = rects;
        match action {
            Some("save") => {
                if let Err(e) = self.curves.save_asking() {
                    self.curves.message = Some((true, e));
                }
            }
            Some("save_new") => {
                if let Err(e) = self.curves.save_as_new_date() {
                    self.curves.message = Some((true, e));
                }
            }
            Some("overwrite_yes") => {
                self.curves.confirm_overwrite = false;
                if let Err(e) = self.curves.save() {
                    self.curves.message = Some((true, e));
                }
            }
            Some("overwrite_no") => self.curves.confirm_overwrite = false,
            Some("new") => self.curves.new_curve(),
            Some("import") => {
                if let Some(p) = rfd::FileDialog::new().add_filter("CSV", &["csv", "txt"]).set_title("Import a curve: two columns, tenor_days and rate_pct").pick_file() {
                    match std::fs::read_to_string(&p) {
                        Ok(t) => {
                            let _ = self.curves.import_csv_text(&t);
                        }
                        Err(e) => self.curves.message = Some((true, format!("Could not read {}: {}", p.display(), e))),
                    }
                }
            }
            Some("delete") => self.curves.confirm_delete = true,
            Some("delete_no") => self.curves.confirm_delete = false,
            Some("delete_yes") => {
                self.curves.confirm_delete = false;
                if let Err(e) = self.curves.delete_opened() {
                    self.curves.message = Some((true, e));
                }
            }
            Some("close") => close = true,
            _ => {}
        }
        ModalOutcome { close, step: None }
    }
}

/// The curve as a line, its rates at the left and its tenors below.
fn curve_picture(ui: &mut egui::Ui, points: &[FtpPoint]) {
    let tk = *theme::tokens(ui.visuals().dark_mode);
    kit::label(ui, kit::words::PREVIEW);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), theme::CURVE_PICTURE_H), egui::Sense::hover());
    ui.painter().rect(rect, theme::AC_CARD_RADIUS, tk.surface, theme::line(tk.border), egui::StrokeKind::Inside);
    let mut points: Vec<(f64, f64)> = points.iter().map(|p| (p.tenor_days as f64, p.ftp_rate)).filter(|(x, y)| x.is_finite() && y.is_finite()).collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (Some(first), Some(last)) = (points.first().copied(), points.last().copied()) else { return };
    let low = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let high = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let font = egui::FontId::monospace(theme::AC_SMALL);
    let words = |v: f64| format!("{}%", micro_parquet::models::fmt_pct(v));
    let left = ui.painter().layout_no_wrap(words(high), font.clone(), tk.muted).size().x.max(ui.painter().layout_no_wrap(words(low), font.clone(), tk.muted).size().x);
    let pad = theme::AC_CARD_PAD;
    let plot = egui::Rect::from_min_max(egui::pos2(rect.left() + left + 2.0 * pad, rect.top() + 2.0 * pad), egui::pos2(rect.right() - 2.0 * pad, rect.bottom() - 2.0 * pad - theme::AC_SMALL));
    let part = |v: f64, from: f64, to: f64| if to > from { ((v - from) / (to - from)) as f32 } else { theme::HALF };
    let place = |p: &(f64, f64)| egui::pos2(egui::lerp(plot.x_range(), part(p.0, first.0, last.0)), egui::lerp(plot.bottom()..=plot.top(), part(p.1, low, high)));
    let mut rates = vec![high];
    if low < high {
        rates.push(low);
    }
    for v in rates {
        let y = place(&(first.0, v)).y;
        ui.painter().hline(plot.x_range(), y, theme::line(tk.border));
        ui.painter().text(egui::pos2(plot.left() - pad, y), egui::Align2::RIGHT_CENTER, words(v), font.clone(), tk.muted);
    }
    let line: Vec<egui::Pos2> = points.iter().map(place).collect();
    for p in &line {
        ui.painter().circle_filled(*p, theme::CURVE_DOT_R, tk.accent);
    }
    ui.painter().add(egui::Shape::line(line, egui::Stroke::new(theme::CURVE_LINE_W, tk.accent)));
    let days = |d: f64| format!("{} days", kit::number(d.max(0.0) as usize));
    let base = rect.bottom() - pad;
    ui.painter().text(egui::pos2(plot.left(), base), egui::Align2::LEFT_BOTTOM, days(first.0), font.clone(), tk.muted);
    ui.painter().text(egui::pos2(plot.right(), base), egui::Align2::RIGHT_BOTTOM, days(last.0), font, tk.muted);
}
