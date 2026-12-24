//! v6 V3: what the KPIs page's inspector changes on a card, as plain rules (no screen code), and the inspector itself
//! (`renderKpiStudio`'s `aside`: Title, Measure, Compare with, Red / amber / green, Sparkline, Number format and the note).
//!
//! A card is a `KpiSpec` on the project's dashboard, so an edit here is the dashboard's own edit: it goes through
//! `settle_dashboard_edit` (undo, the step log, Viewer mode refusing it). A change that can't be made is refused with a plain message,
//! never defaulted.

use super::kpis::{lh, KpiAct, KpiCard};
use super::measures::{input_h, select, text_box, ticked};
use super::model::{caps, galley, Mc};
use crate::ui::prelude::*;
use micro_parquet::kpi::*;
use micro_parquet::measures::RagBand;
use micro_parquet::target::{self, Bands, Direction};

/// The words of the inspector (the prototype's).
pub mod words {
    pub const HEAD: &str = "Card";
    pub const TITLE: &str = "Title";
    pub const MEASURE: &str = "Measure";
    pub const PICK: &str = "Pick a measure\u{2026}";
    pub const COMPARE: &str = "Compare with";
    pub const RAG: &str = "Red / amber / green";
    pub const SPARKLINE: &str = "Sparkline (last 12 months)";
    pub const FORMAT: &str = "Number format";
    pub const NOTE: &str = "Cards made here can be placed on any dashboard page or report. Editing a card here updates it everywhere it is used.";
    pub const COMPARE_ITEMS: [&str; 4] = ["Last month (same measure)", "Same period last year", "Target", "Nothing"];
    pub const RAG_ITEMS: [&str; 3] = ["From the measure's targets", "Custom for this card", "None"];
    pub const FORMAT_ITEMS: [&str; 5] = ["Follow the units setting", "Plain", "Lakh", "Crore", "Millions"];
    pub const NO_TARGET: &str = "No target";
    pub const TYPE_TARGET: &str = "Type the target number below.";
    pub const MADE_FROM_COLUMN: &str = "Made from a column. Pick a measure to replace it.";
    pub const DIRECTION: &str = "Good direction";
    pub const DIRECTION_ITEMS: [&str; 2] = ["Higher is better", "Lower is better"];
    pub const TARGET_NUMBER: &str = "Target (in the card's unit)";
    pub const GREEN_WITHIN: &str = "Green within (% of target)";
    pub const AMBER_WITHIN: &str = "Amber within (% of target)";
    pub const READ_ONLY: &str = "Viewer mode is read-only. Switch to Author mode to change a card.";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareChoice {
    Last,
    SamePeriodLastYear,
    Target,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RagMode {
    FromMeasure,
    Custom,
    Off,
}

/// The five number formats of the prototype's select.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormatChoice {
    Follow,
    Plain,
    Lakh,
    Crore,
    Millions,
}

impl FormatChoice {
    pub const ALL: [FormatChoice; 5] = [FormatChoice::Follow, FormatChoice::Plain, FormatChoice::Lakh, FormatChoice::Crore, FormatChoice::Millions];
    pub fn unit(self) -> KpiUnit {
        match self {
            FormatChoice::Follow => KpiUnit::Auto,
            FormatChoice::Plain => KpiUnit::Absolute,
            FormatChoice::Lakh => KpiUnit::Lakh,
            FormatChoice::Crore => KpiUnit::Crore,
            FormatChoice::Millions => KpiUnit::Million,
        }
    }
    pub fn label(self) -> &'static str {
        words::FORMAT_ITEMS[Self::ALL.iter().position(|f| *f == self).unwrap_or(0)]
    }
    /// The select shows a unit the prototype has no word for (Percent, As is, Thousand ...) as its own name.
    pub fn of(unit: KpiUnit) -> Option<FormatChoice> {
        Self::ALL.into_iter().find(|f| f.unit() == unit)
    }
}

/// What a card is compared with: the prior period, the same period last year, its target (no comparison, but a target), or nothing.
pub fn compare_choice(s: &KpiSpec) -> CompareChoice {
    match (s.compare, &s.target) {
        (KpiCompare::PriorPeriod, _) => CompareChoice::Last,
        (KpiCompare::Sply, _) => CompareChoice::SamePeriodLastYear,
        (KpiCompare::None, Some(_)) => CompareChoice::Target,
        (KpiCompare::None, None) => CompareChoice::Nothing,
    }
}

/// Where the card's bands come from: the measure's own target (put on the card as a stored number), a target typed on the card, or none.
pub fn rag_mode(s: &KpiSpec) -> RagMode {
    match &s.target {
        None => RagMode::Off,
        Some(KpiTarget { source: TargetSource::Stored(_), .. }) => RagMode::FromMeasure,
        Some(_) => RagMode::Custom,
    }
}

/// What the rules need to know besides the card.
#[derive(Clone, Copy, Debug)]
pub struct EditCtx {
    /// The red / amber / green band of the card's measure, when it has one.
    pub measure_band: Option<RagBand>,
    /// The number is a ratio (its automatic unit is percent).
    pub is_ratio: bool,
    /// The dashboard's money unit.
    pub default_unit: KpiUnit,
}

/// One change of the inspector.
#[derive(Clone, Debug, PartialEq)]
pub enum KpiEdit {
    Title(String),
    /// The card shows this source from now on (a model measure, a formula measure, or a quick measure over a column).
    Source(KpiSource, Option<TableStat>, Option<String>, Option<KpiUnit>),
    Compare(CompareChoice),
    Rag(RagMode),
    Sparkline(bool),
    Format(FormatChoice),
    Direction(GoodDirection),
    TargetNumber(f64),
    Green(f64),
    Amber(f64),
}

/// Makes the change on `spec`, or says in plain words why it can't be made (the card is left as it was).
pub fn apply_edit(spec: &mut KpiSpec, edit: &KpiEdit, ctx: &EditCtx) -> Result<(), String> {
    let mut s = spec.clone();
    match edit {
        KpiEdit::Title(t) => s.title = t.clone(),
        KpiEdit::Source(src, stat, closing, unit) => {
            s.source = src.clone();
            s.table_stat = stat.clone();
            s.closing_on = closing.clone();
            if let Some(u) = unit {
                s.unit = *u;
            }
        }
        KpiEdit::Compare(c) => match c {
            CompareChoice::Last => s.compare = KpiCompare::PriorPeriod,
            CompareChoice::SamePeriodLastYear => s.compare = KpiCompare::Sply,
            CompareChoice::Target => {
                if s.target.is_none() {
                    return Err("The card has no target yet. Choose 'From the measure's targets' or 'Custom for this card' under Red / amber / green first.".to_string());
                }
                s.compare = KpiCompare::None;
            }
            CompareChoice::Nothing => {
                if s.target.is_some() {
                    return Err("The card has a target, so it is compared with it. Set Red / amber / green to None first.".to_string());
                }
                s.compare = KpiCompare::None;
            }
        },
        KpiEdit::Rag(mode) => match mode {
            RagMode::Off => {
                s.target = None;
                s.thresholds.clear();
                s.visual = KpiVisual::Number;
            }
            RagMode::FromMeasure => {
                let Some(band) = ctx.measure_band else {
                    return Err("This measure has no red / amber / green targets. Set them on the Measures page, or choose 'Custom for this card'.".to_string());
                };
                let (target, dir) = micro_parquet::formula_measures::band_as_kpi_target(band).map_err(|e| format!("{e:#}"))?;
                s.target = Some(target);
                s.good_direction = dir;
                s.thresholds.clear();
            }
            RagMode::Custom => {
                // a target that came from the measure is kept, in the card's own unit; a card with none starts at 0 to be typed
                let div = resolved_unit(&s, ctx.is_ratio, ctx.default_unit).divisor();
                s.target = Some(match s.target.take() {
                    Some(KpiTarget { source: TargetSource::Stored(x), bands }) => KpiTarget { source: TargetSource::Fixed(x / div), bands },
                    Some(t) => t,
                    None => KpiTarget::default(),
                });
                s.thresholds.clear();
                if s.good_direction == GoodDirection::Neutral {
                    s.good_direction = GoodDirection::Up;
                }
            }
        },
        KpiEdit::Sparkline(on) => s.sparkline = *on,
        KpiEdit::Format(f) => {
            let (old, new) = (resolved_unit(&s, ctx.is_ratio, ctx.default_unit), resolved_unit(&KpiSpec { unit: f.unit(), ..s.clone() }, ctx.is_ratio, ctx.default_unit));
            // a typed target is in the card's unit: 5,000 Crore stays 5,000 Crore of money, so its number follows the unit
            if let Some(KpiTarget { source: TargetSource::Fixed(x), .. }) = s.target.as_mut() {
                let moved = *x * old.divisor() / new.divisor();
                if !moved.is_finite() {
                    return Err("That unit can't hold the target number.".to_string());
                }
                *x = moved;
            }
            s.unit = f.unit();
        }
        KpiEdit::Direction(d) => s.good_direction = *d,
        KpiEdit::TargetNumber(x) => {
            if !x.is_finite() {
                return Err("The target must be a number.".to_string());
            }
            let t = s.target.get_or_insert_with(KpiTarget::default);
            t.source = TargetSource::Fixed(*x);
        }
        KpiEdit::Green(p) | KpiEdit::Amber(p) => {
            let t = s.target.get_or_insert_with(KpiTarget::default);
            let mut b = t.bands;
            if matches!(edit, KpiEdit::Green(_)) {
                b.green_within_pct = *p;
            } else {
                b.amber_within_pct = *p;
            }
            b.check()?;
            t.bands = b;
        }
    }
    *spec = s;
    Ok(())
}

/// "Green ≥ 2,000 M · Amber ≥ 1,750 M": the two edges of the bands in the card's unit, or why there are none.
pub fn band_text(spec: &KpiSpec, v: &KpiValue, default_unit: KpiUnit) -> String {
    let Some(t) = &spec.target else {
        return match spec.thresholds.first() {
            Some(_) => "Limits set on the Dashboard page colour this card.".to_string(),
            None => words::NO_TARGET.to_string(),
        };
    };
    let unit = resolved_unit(spec, v.is_ratio, default_unit);
    let div = unit.divisor();
    let stored = match &t.source {
        TargetSource::Fixed(x) => Some(*x * div),
        TargetSource::Stored(x) => Some(*x),
        TargetSource::Measure(_) => v.target,
    };
    let (dir, sign) = match spec.good_direction {
        GoodDirection::Up => (Direction::Up, "\u{2265}"),
        GoodDirection::Down => (Direction::Down, "\u{2264}"),
        GoodDirection::Neutral => return "Target bands need a good direction: Higher is better or Lower is better.".to_string(),
    };
    if let Err(why) = t.bands.check() {
        return why;
    }
    match stored {
        None => v.target_reason.clone().map(|r| format!("No target: {r}")).unwrap_or_else(|| words::NO_TARGET.to_string()),
        Some(x) if x == 0.0 && matches!(t.source, TargetSource::Fixed(_)) => words::TYPE_TARGET.to_string(),
        Some(tg) => {
            let (g, a) = target::edges(tg, dir, &t.bands);
            let suffix = match unit {
                KpiUnit::Crore => " Cr",
                KpiUnit::Lakh => " Lakh",
                KpiUnit::Million => " M",
                KpiUnit::Thousand => " K",
                KpiUnit::Billion => " B",
                KpiUnit::Percent => "%",
                KpiUnit::Pp => " pp",
                _ => "",
            };
            let show = |x: f64| format!("{}{}", micro_parquet::models::format_with_commas(x / div, spec.decimals), suffix);
            format!("Green {sign} {} \u{b7} Amber {sign} {}", show(g), show(a))
        }
    }
}

/// What the page keeps for the inspector between frames: the number being typed, and why the last change was refused.
#[derive(Debug, Default)]
pub struct KpisInspectorUi {
    /// (the card, the field, the text) of the number box being typed in.
    pub typing: Option<(String, &'static str, String)>,
    pub notice: String,
}

impl MicroParquetApp {
    /// Draws the inspector of `card` in `side` and returns what to change.
    pub(crate) fn kpi_inspector(&mut self, ui: &mut egui::Ui, side: egui::Rect, m: &Mc, card: &KpiCard, measures: &[String], acts: &mut Vec<KpiAct>) {
        let c = &m.c;
        ui.painter().rect_filled(side, 0.0, c.surface);
        ui.painter().vline(side.left() + 0.5, side.y_range(), egui::Stroke::new(1.0_f32, c.border));
        self.shell6.kpis_page.rects.push(("Inspector".into(), side));
        let x = side.left() + 1.0 + theme::KPIS_INSP_PAD;
        let w = side.width() - 1.0 - 2.0 * theme::KPIS_INSP_PAD;
        let mut y = side.top() + theme::KPIS_INSP_PAD;
        let gap = theme::KPIS_INSP_GAP;
        let text_h = lh(theme::KPIS_INSP_TEXT);
        // a text box is 16.8 + 2 × 3.125 + 2 = 25.05 high in the prototype, a select 26.25 (the select's own line is taller)
        let field_h = input_h(theme::MODEL_FIELD_TEXT, theme::MODEL_FIELD_PAD);
        let box_h = text_h + 2.0 * theme::MODEL_FIELD_PAD.y + 2.0;
        let id_of = |name: &str| egui::Id::unique(("kpis_inspector", card.id.as_str(), name.to_string()));
        let read_only = self.shell6.mode.is_read_only();
        let g = caps(ui, words::HEAD, theme::KPIS_INSP_HEAD, c.muted);
        ui.painter().galley(egui::pos2(x, y - 0.05 * theme::KPIS_INSP_HEAD), g, c.muted);
        y += lh(theme::KPIS_INSP_HEAD) + gap;
        let label = |ui: &egui::Ui, y: f32, s: &str| -> f32 {
            let g = galley(ui, s, theme::KPIS_INSP_TEXT, egui::FontFamily::Proportional, c.text, None);
            ui.painter().galley(egui::pos2(x, y), g, c.text);
            y + text_h
        };
        let mut edits: Vec<KpiEdit> = Vec::new();

        // Title
        y = label(ui, y, words::TITLE);
        let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, box_h));
        let mut title = card.title.clone();
        let resp = text_box(ui, r, id_of("title"), &mut title, theme::MODEL_FIELD_TEXT, theme::MODEL_FIELD_PAD, egui::FontFamily::Proportional, "", !read_only, m);
        self.shell6.kpis_page.rects.push((words::TITLE.into(), r));
        if resp.changed() {
            edits.push(KpiEdit::Title(title));
        }
        y += box_h + gap;

        // Measure
        y = label(ui, y, words::MEASURE);
        let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, field_h));
        let from_column = !matches!(&card.measure_name, Some(n) if measures.contains(n));
        let mut items: Vec<(String, String)> = Vec::new();
        let current = match (&card.measure_name, from_column) {
            (Some(n), false) => n.clone(),
            _ => {
                let key = "\u{1}column".to_string();
                items.push((key.clone(), if card.source_text.trim().is_empty() { words::PICK.to_string() } else { card.source_text.clone() }));
                key
            }
        };
        items.extend(measures.iter().map(|n| (n.clone(), n.clone())));
        let off_tip = read_only.then_some(words::READ_ONLY);
        if let Some(pick) = select(ui, r, id_of("measure"), &items, &current, !read_only, off_tip, m) {
            if pick != current && !pick.starts_with('\u{1}') {
                acts.push(KpiAct::PickMeasure(card.id.clone(), pick));
            }
        }
        if from_column {
            ui.interact(r, id_of("measure_tip"), egui::Sense::hover()).on_hover_text(words::MADE_FROM_COLUMN);
        }
        self.shell6.kpis_page.rects.push((words::MEASURE.into(), r));
        y += field_h + gap;

        // Compare with
        y = label(ui, y, words::COMPARE);
        let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, field_h));
        let compare_items: Vec<(usize, String)> = words::COMPARE_ITEMS.iter().enumerate().map(|(i, s)| (i, s.to_string())).collect();
        let cur = [CompareChoice::Last, CompareChoice::SamePeriodLastYear, CompareChoice::Target, CompareChoice::Nothing].iter().position(|k| *k == compare_choice(&card.spec)).unwrap_or(3);
        if let Some(i) = select(ui, r, id_of("compare"), &compare_items, &cur, !read_only, off_tip, m) {
            if i != cur {
                edits.push(KpiEdit::Compare([CompareChoice::Last, CompareChoice::SamePeriodLastYear, CompareChoice::Target, CompareChoice::Nothing][i]));
            }
        }
        self.shell6.kpis_page.rects.push((words::COMPARE.into(), r));
        y += field_h + gap;

        // Red / amber / green
        y = label(ui, y, words::RAG);
        let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, field_h));
        let rag_items: Vec<(usize, String)> = words::RAG_ITEMS.iter().enumerate().map(|(i, s)| (i, s.to_string())).collect();
        let modes = [RagMode::FromMeasure, RagMode::Custom, RagMode::Off];
        let cur = modes.iter().position(|k| *k == rag_mode(&card.spec)).unwrap_or(2);
        if let Some(i) = select(ui, r, id_of("rag"), &rag_items, &cur, !read_only, off_tip, m) {
            if i != cur {
                edits.push(KpiEdit::Rag(modes[i]));
            }
        }
        self.shell6.kpis_page.rects.push((words::RAG.into(), r));
        y += field_h + gap;

        // the bands in words (`text-[11px] pv-text-m`)
        let g = galley_wrapped(ui, &card.band_text, theme::KPIS_INSP_SMALL, c.muted, w);
        let gh = g.size().y;
        ui.painter().galley(egui::pos2(x, y), g, c.muted);
        self.shell6.kpis_page.rects.push(("Bands".into(), egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, gh))));
        y += gh + gap;

        // a card with its own target: which way is good, the number and the two margins
        if rag_mode(&card.spec) == RagMode::Custom {
            y = label(ui, y, words::DIRECTION);
            let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, field_h));
            let dir_items: Vec<(GoodDirection, String)> = [GoodDirection::Up, GoodDirection::Down].iter().zip(words::DIRECTION_ITEMS).map(|(d, s)| (*d, s.to_string())).collect();
            let cur = if card.spec.good_direction == GoodDirection::Down { GoodDirection::Down } else { GoodDirection::Up };
            if let Some(d) = select(ui, r, id_of("direction"), &dir_items, &cur, !read_only, off_tip, m) {
                if d != cur {
                    edits.push(KpiEdit::Direction(d));
                }
            }
            self.shell6.kpis_page.rects.push((words::DIRECTION.into(), r));
            y += field_h + gap;
            let (target, bands) = match &card.spec.target {
                Some(KpiTarget { source: TargetSource::Fixed(x), bands }) => (Some(*x), *bands),
                Some(t) => (None, t.bands),
                None => (None, Bands::default()),
            };
            for (name, caption, value) in [("target", words::TARGET_NUMBER, target), ("green", words::GREEN_WITHIN, Some(bands.green_within_pct)), ("amber", words::AMBER_WITHIN, Some(bands.amber_within_pct))] {
                y = label(ui, y, caption);
                let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, box_h));
                let slot = self.shell6.kpis_page.inspector.typing.take().filter(|(cid, f, _)| *cid == card.id && *f == name);
                let mut text = slot.map(|(_, _, t)| t).unwrap_or_else(|| value.map(trim_number).unwrap_or_default());
                let before = text.clone();
                let resp = text_box(ui, r, id_of(name), &mut text, theme::MODEL_FIELD_TEXT, theme::MODEL_FIELD_PAD, egui::FontFamily::Proportional, "", !read_only, m);
                self.shell6.kpis_page.rects.push((caption.into(), r));
                if resp.has_focus() || text != before {
                    self.shell6.kpis_page.inspector.typing = Some((card.id.clone(), name, text.clone()));
                }
                if text != before {
                    match text.trim().replace(',', "").parse::<f64>() {
                        Ok(n) => edits.push(match name {
                            "target" => KpiEdit::TargetNumber(n),
                            "green" => KpiEdit::Green(n),
                            _ => KpiEdit::Amber(n),
                        }),
                        Err(_) => self.shell6.kpis_page.inspector.notice = format!("'{}' is not a number.", text.trim()),
                    }
                }
                y += box_h + gap;
            }
        }

        // Sparkline
        let (rect, click) = ticked(ui, x, y + text_h / 2.0, words::SPARKLINE, theme::KPIS_INSP_TEXT, egui::FontFamily::Proportional, card.spec.sparkline, false, !read_only, id_of("spark"), m);
        self.shell6.kpis_page.rects.push((words::SPARKLINE.into(), rect));
        if click {
            edits.push(KpiEdit::Sparkline(!card.spec.sparkline));
        }
        y += text_h + gap;

        // Number format
        y = label(ui, y, words::FORMAT);
        let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, field_h));
        let mut fmt_items: Vec<(KpiUnit, String)> = FormatChoice::ALL.iter().map(|f| (f.unit(), f.label().to_string())).collect();
        if FormatChoice::of(card.spec.unit).is_none() {
            fmt_items.push((card.spec.unit, card.spec.unit.label().to_string()));
        }
        if let Some(u) = select(ui, r, id_of("format"), &fmt_items, &card.spec.unit, !read_only, off_tip, m) {
            if u != card.spec.unit {
                if let Some(f) = FormatChoice::of(u) {
                    edits.push(KpiEdit::Format(f));
                }
            }
        }
        self.shell6.kpis_page.rects.push((words::FORMAT.into(), r));
        y += field_h + gap;

        // the note (`p-2.5 rounded-lg pv-elevated border text-[11px] pv-text-2`)
        let pad = theme::KPIS_INSP_NOTE_PAD;
        let g = galley_wrapped(ui, words::NOTE, theme::KPIS_INSP_SMALL, c.text2, w - 2.0 - 2.0 * pad);
        let nr = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, g.size().y + 2.0 * pad + 2.0));
        ui.painter().rect(nr, egui::epaint::CornerRadiusF32::same(theme::MEAS_RADIUS_LG), c.elevated, egui::Stroke::new(1.0_f32, c.border), egui::StrokeKind::Middle);
        ui.painter().galley(nr.min + egui::vec2(1.0 + pad, 1.0 + pad), g, c.text2);
        y = nr.bottom() + gap;

        // why the last change was refused (red, as the page's other messages)
        let notice = self.shell6.kpis_page.inspector.notice.clone();
        if !notice.is_empty() {
            let g = galley_wrapped(ui, &notice, theme::KPIS_INSP_SMALL, m.bad, w);
            ui.painter().galley(egui::pos2(x, y), g, m.bad);
        }
        if !edits.is_empty() {
            self.shell6.kpis_page.inspector.notice.clear();
        }
        for e in edits {
            acts.push(KpiAct::Edit(card.id.clone(), e));
        }
    }
}

/// A galley wrapped at `width` (any number of lines), in the page's font.
pub(crate) fn galley_wrapped(ui: &egui::Ui, s: &str, size: f32, colour: egui::Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(s.to_string(), egui::FontId::proportional(size), colour, width.max(1.0));
    for sec in &mut job.sections {
        sec.format.line_height = Some(lh(size));
    }
    ui.fonts_mut(|f| f.layout_job(job))
}

/// 2000 as "2000", 2.5 as "2.5": a number as it is typed.
pub fn trim_number(v: f64) -> String {
    format!("{v}")
}
