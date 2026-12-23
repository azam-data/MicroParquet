//! v6 U3: the Report page's text formatting (the owner's request; the prototype has plain text blocks only): the format bar (font,
//! size, bold, italic, underline, colour, highlight, alignment, lists, clear) and the box a block's words are typed in. The
//! formatting itself and its layout are `micro_parquet::report_text`, which the PDF draws from too. A button changes the selected
//! words, or the whole block when nothing is selected.

use super::model::{galley, line_h, Mc};
use super::report::RepAct;
use crate::ui::prelude::*;
use micro_parquet::report_studio::{DesignBlock, DesignBlockKind};
use micro_parquet::report_text::{layout, para_at, CharStyle, FormatEdit, Ink, Laid, ListKind, ParaAlign, Rich, TextFont, TextFormat, TextLook};

/// The wording of the format bar, in one place.
pub mod words {
    pub const PICK_BLOCK: &str = "Click a heading, text, callout or 2-column block first";
    pub const FONT: &str = "Font";
    pub const SIZE: &str = "Text size in points";
    pub const BOLD: &str = "Bold (Ctrl+B)";
    pub const ITALIC: &str = "Italic (Ctrl+I)";
    pub const UNDERLINE: &str = "Underline (Ctrl+U)";
    pub const COLOUR: &str = "Text colour";
    pub const HIGHLIGHT: &str = "Highlight";
    pub const LEFT: &str = "Align left";
    pub const CENTRE: &str = "Centre";
    pub const RIGHT: &str = "Align right";
    pub const JUSTIFY: &str = "Justify";
    pub const BULLETS: &str = "Bulleted list";
    pub const NUMBERS: &str = "Numbered list";
    pub const CLEAR: &str = "Clear formatting";
    /// What a character button changes, after its name.
    pub const SCOPE: &str = "Changes the selected words, or the whole block when nothing is selected";
    pub const AUTOMATIC: &str = "Automatic";
    pub const NO_HIGHLIGHT: &str = "No highlight";
    pub const CODE_HINT: &str = "#0F766E";
    pub const CODE_BAD: &str = "Write the colour as #RRGGBB, for example #0F766E.";
}

/// The sizes the size list offers, in points.
const SIZES: [u8; 14] = [7, 8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48];

/// What the format bar works on: the box last typed in, the selection in it, and the style the next typed words take.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReportTextState {
    /// The block, and its box (1: the right box of 2 Columns).
    pub block: String,
    pub part: u8,
    /// The selected characters (equal: only a cursor).
    pub sel: (usize, usize),
    pub typing: Option<CharStyle>,
    /// Give the box the keyboard and its selection back (a button of the bar took them).
    pub refocus: bool,
}

/// The words, formatting and look of box `part` of a block; `None`: the block has no text to format.
fn text_of(b: &mut DesignBlock, part: u8) -> Option<(&mut String, &mut TextFormat, TextLook)> {
    match (&mut b.kind, part) {
        (DesignBlockKind::Heading { text }, _) => Some((text, &mut b.format, TextLook::HEADING)),
        (DesignBlockKind::Text { template }, _) => Some((template, &mut b.format, TextLook::BODY)),
        (DesignBlockKind::Callout { text }, _) => Some((text, &mut b.format, TextLook::CALLOUT)),
        (DesignBlockKind::Columns { right, .. }, 1) => Some((right, &mut b.format_right, TextLook::COLUMN)),
        (DesignBlockKind::Columns { left, .. }, _) => Some((left, &mut b.format, TextLook::COLUMN)),
        _ => None,
    }
}

/// The bar's width with every control on it.
pub(crate) fn bar_width() -> f32 {
    theme::REP_FMT_FONT_W + theme::REP_FMT_SIZE_W + 12.0 * theme::REP_FMT_BTN + 11.0 * theme::REP_FMT_GAP + 4.0 * theme::REP_FMT_GROUP
}

impl MicroParquetApp {
    /// The box the bar works on: the selected block's, when it has text.
    fn report_text_now(&mut self) -> Option<(CharStyle, micro_parquet::report_text::ParaStyle, TextLook)> {
        let id = self.shell6.report_selected.clone()?;
        let i = self.shell6.report.index_of(&id)?;
        if self.shell6.report_text.block != id {
            self.shell6.report_text = ReportTextState { block: id, ..Default::default() };
        }
        let st = self.shell6.report_text.clone();
        let (text, format, look) = text_of(self.shell6.report.blocks.get_mut(i)?, st.part)?;
        let style = st.typing.unwrap_or_else(|| format.style_at(text, st.sel));
        Some((style, format.para(para_at(text, st.sel.0)), look))
    }

    /// The format bar, its left end at `at` (the middle of its height).
    pub(crate) fn report_format_bar(&mut self, ui: &mut egui::Ui, at: egui::Pos2, m: &Mc, read_only: bool, acts: &mut Vec<RepAct>, rects: &mut Vec<(String, egui::Rect)>) {
        let c = &m.c;
        let now = if read_only { None } else { self.report_text_now() };
        let off = if read_only { Some(super::report::words::READ_ONLY) } else if now.is_none() { Some(words::PICK_BLOCK) } else { None };
        let (style, para, look) = now.unwrap_or((CharStyle::default(), Default::default(), TextLook::BODY));
        let mut x = at.x;
        let sel_h = line_h(theme::REP_SELECT_TEXT) + 2.0 * theme::REP_SELECT_PAD.y + 2.0;
        let mut place = |w: f32, h: f32, after: f32| {
            let r = egui::Rect::from_min_size(egui::pos2(x, at.y - h * 0.5), egui::vec2(w, h));
            x = r.right() + after;
            r
        };
        let mut push = |e: FormatEdit| acts.push(RepAct::Format(e));

        // the font and the size
        let r = place(theme::REP_FMT_FONT_W, sel_h, theme::REP_FMT_GAP);
        let font = style.font.unwrap_or(TextFont::SourceSans);
        let fonts: Vec<(TextFont, String)> = TextFont::ALL.iter().map(|f| (*f, f.label().to_string())).collect();
        if let Some(f) = super::visuals::select(ui, "rep_font", r, font.label(), &fonts, &font, theme::REP_SELECT_TEXT, theme::REP_SELECT_PAD, off, m) {
            push(FormatEdit::Font((f != TextFont::SourceSans).then_some(f)));
        }
        rects.push((words::FONT.into(), r));
        let r = place(theme::REP_FMT_SIZE_W, sel_h, theme::REP_FMT_GROUP);
        let own = format!("{}", (look.points() * 10.0).round() / 10.0);
        let mut sizes: Vec<(Option<u8>, String)> = vec![(None, format!("{} ({own})", words::AUTOMATIC))];
        sizes.extend(SIZES.iter().map(|s| (Some(*s), s.to_string())));
        let shown = style.size.map_or(own, |s| s.to_string());
        if let Some(s) = super::visuals::select(ui, "rep_size", r, &shown, &sizes, &style.size, theme::REP_SELECT_TEXT, theme::REP_SELECT_PAD, off, m) {
            push(FormatEdit::Size(s));
        }
        rects.push((words::SIZE.into(), r));

        // the buttons
        let mut button = |ui: &mut egui::Ui, icon: &str, tip: &str, scope: bool, on: bool, after: f32| -> egui::Response {
            let r = place(theme::REP_FMT_BTN, theme::REP_FMT_BTN, after);
            let resp = ui.interact(r, egui::Id::unique(("rep_fmt", tip)), if off.is_none() { egui::Sense::click() } else { egui::Sense::hover() });
            let on = on && off.is_none();
            if on || (off.is_none() && resp.hovered()) {
                ui.painter().rect_filled(r, theme::REP_FMT_RADIUS, if on { c.accent_soft } else { c.hover });
            }
            let ink = if off.is_some() { c.muted.gamma_multiply(theme::REP_FMT_OFF) } else if on { c.accent } else { c.text };
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, icon, egui::FontId::proportional(theme::REP_FMT_ICON), ink);
            rects.push((tip.to_string(), r));
            resp.on_hover_text(match off {
                Some(why) => format!("{tip}\n{why}"),
                None if scope => format!("{tip}\n{}", words::SCOPE),
                None => tip.to_string(),
            })
        };
        let (gap, group) = (theme::REP_FMT_GAP, theme::REP_FMT_GROUP);
        use theme::ph;
        for (icon, tip, on, edit, after) in [
            (ph::TEXT_B, words::BOLD, style.bold.unwrap_or(look.bold), FormatEdit::Bold, gap),
            (ph::TEXT_ITALIC, words::ITALIC, style.italic, FormatEdit::Italic, gap),
            (ph::TEXT_UNDERLINE, words::UNDERLINE, style.underline, FormatEdit::Underline, group),
        ] {
            if button(ui, icon, tip, true, on, after).clicked() {
                push(edit);
            }
        }
        for (icon, tip, now, after, inks, none) in [
            (ph::TEXT_A_UNDERLINE, words::COLOUR, style.colour, gap, &theme::REP_FMT_INKS[..], words::AUTOMATIC),
            (ph::HIGHLIGHTER, words::HIGHLIGHT, style.highlight, group, &theme::REP_FMT_MARKERS[..], words::NO_HIGHLIGHT),
        ] {
            let resp = button(ui, icon, tip, true, now.is_some(), after);
            // the colour in use, under the icon
            if let (Some(col), None) = (now, off) {
                let b = resp.rect.shrink(theme::REP_FMT_BAR_INSET);
                ui.painter().rect_filled(egui::Rect::from_min_max(egui::pos2(b.left(), b.bottom() - 1.0), egui::pos2(b.right(), b.bottom() + 1.0)), 0.0, col.color32());
            }
            if let Some(pick) = colour_popup(ui, tip, &resp, now, inks, none, m) {
                push(if tip == words::COLOUR { FormatEdit::Colour(pick) } else { FormatEdit::Highlight(pick) });
            }
        }
        for (icon, tip, on, edit, after) in [
            (ph::TEXT_ALIGN_LEFT, words::LEFT, para.align == ParaAlign::Left, FormatEdit::Align(ParaAlign::Left), gap),
            (ph::TEXT_ALIGN_CENTER, words::CENTRE, para.align == ParaAlign::Centre, FormatEdit::Align(ParaAlign::Centre), gap),
            (ph::TEXT_ALIGN_RIGHT, words::RIGHT, para.align == ParaAlign::Right, FormatEdit::Align(ParaAlign::Right), gap),
            (ph::TEXT_ALIGN_JUSTIFY, words::JUSTIFY, para.align == ParaAlign::Justify, FormatEdit::Align(ParaAlign::Justify), group),
            (ph::LIST_BULLETS, words::BULLETS, para.list == ListKind::Bullets, FormatEdit::List(ListKind::Bullets), gap),
            (ph::LIST_NUMBERS, words::NUMBERS, para.list == ListKind::Numbers, FormatEdit::List(ListKind::Numbers), gap),
            (ph::ERASER, words::CLEAR, false, FormatEdit::Clear, 0.0),
        ] {
            if button(ui, icon, tip, edit == FormatEdit::Clear, on, after).clicked() {
                push(edit);
            }
        }
    }

    /// One change of the bar, on the box it works on.
    pub(crate) fn apply_report_format(&mut self, edit: FormatEdit) {
        if self.report_text_now().is_none() {
            self.shell6.report_status = Some(words::PICK_BLOCK.to_string());
            return;
        }
        let s = &mut self.shell6;
        // a change of its own, not a part of the typing before it
        s.report_edit_open = false;
        let st = &mut s.report_text;
        let Some(i) = s.report.index_of(&st.block) else { return };
        let Some((text, format, look)) = s.report.blocks.get_mut(i).and_then(|b| text_of(b, st.part)) else { return };
        if text.is_empty() && !matches!(edit, FormatEdit::Align(_) | FormatEdit::List(_)) {
            st.typing = Some(edit.for_typing(st.typing.unwrap_or_default(), look.bold));
        } else {
            st.typing = None;
            format.apply(text, &mut st.sel, edit, look.bold);
        }
        st.refocus = true;
    }
}

/// The colour list under a button: the swatches, "Automatic" (or "No highlight") and a colour code. Returns what was picked.
fn colour_popup(ui: &mut egui::Ui, tip: &str, resp: &egui::Response, now: Option<Ink>, inks: &[Ink], none: &str, m: &Mc) -> Option<Option<Ink>> {
    let id = egui::Id::unique(("rep_fmt_colours", tip));
    if resp.clicked() {
        egui::Popup::toggle_id(ui, id);
    }
    let mut picked = None;
    crate::ui::kit::overlays::popup_beside(id, resp, false, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
        let (sw, gap) = (theme::REP_FMT_SWATCH, theme::REP_FMT_SWATCH_GAP);
        let cols = theme::REP_FMT_SWATCH_COLS;
        ui.set_width(cols as f32 * (sw + gap) - gap);
        ui.spacing_mut().item_spacing = egui::Vec2::splat(gap);
        if ui.add(egui::Button::selectable(now.is_none(), egui::RichText::new(none).size(theme::REP_SELECT_TEXT))).clicked() {
            picked = Some(None);
        }
        for line in inks.chunks(cols) {
            ui.horizontal(|ui| {
                for ink in line {
                    let (r, resp) = ui.allocate_exact_size(egui::Vec2::splat(sw), egui::Sense::click());
                    let ring = if now == Some(*ink) || resp.hovered() { m.c.accent } else { m.c.border };
                    ui.painter().rect(r, theme::REP_FMT_RADIUS, ink.color32(), theme::line(ring), egui::StrokeKind::Inside);
                    if resp.on_hover_text(String::from(*ink)).clicked() {
                        picked = Some(Some(*ink));
                    }
                }
            });
        }
        // a colour of one's own, by its code
        let code_id = id.with("code");
        let mut code = ui.data(|d| d.get_temp::<String>(code_id)).unwrap_or_else(|| now.map(String::from).unwrap_or_default());
        let r = ui.add(egui::TextEdit::singleline(&mut code).hint_text(words::CODE_HINT).font(egui::FontId::proportional(theme::REP_SELECT_TEXT)).desired_width(f32::INFINITY));
        let typed = Ink::parse(&code);
        if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && typed.is_some() {
            picked = Some(typed);
        }
        if !code.trim().is_empty() && typed.is_none() && !r.has_focus() {
            ui.add(egui::Label::new(egui::RichText::new(words::CODE_BAD).size(theme::REP_HEAD_TEXT).color(m.bad)).wrap());
        }
        ui.data_mut(|d| d.insert_temp(code_id, code));
    });
    if picked.is_some() {
        egui::Popup::close_id(ui.ctx(), id);
        ui.data_mut(|d| d.remove::<String>(id.with("code")));
    }
    picked
}

/// Formatted text as the reader sees it, placed `w` wide at the cursor.
pub(crate) fn show_text(ui: &mut egui::Ui, rich: &Rich, look: &TextLook, w: f32) {
    let ppp = ui.ctx().pixels_per_point();
    let laid = ui.fonts_mut(|f| layout(f, ppp, rich, look, w));
    let (r, _) = ui.allocate_exact_size(egui::vec2(w, laid.galley.size().y), egui::Sense::hover());
    laid.paint_marks(ui.painter(), r.min);
    ui.painter().galley(r.min, laid.galley, look.colour.color32());
}

/// The box a block's words are typed in, in the block's own type and formatting: no frame, the page's ink. Ctrl+B, I and U format
/// the selection, or the words typed next. Returns whether a lone "/" was typed (the insert menu opens, as in the prototype).
#[allow(clippy::too_many_arguments)]
pub(crate) fn edit_text(ui: &mut egui::Ui, st: &mut ReportTextState, block: &str, part: u8, text: &mut String, format: &mut TextFormat, look: &TextLook, w: f32, hint: &str, focus: bool, multiline: bool) -> bool {
    let id = egui::Id::unique(("rep_edit", block, part));
    let mine = |st: &ReportTextState| st.block == block && st.part == part;
    let has_focus = ui.memory(|m| m.has_focus(id));
    if has_focus && !mine(st) {
        *st = ReportTextState { block: block.to_string(), part, ..Default::default() };
    }
    if has_focus {
        keys(ui, st, text, format, look, multiline);
    }
    let restore = st.refocus && mine(st);
    if restore {
        st.refocus = false;
        // the keyboard first: a box without it drops its selection
        ui.memory_mut(|m| m.request_focus(id));
        select_chars(ui, id, st.sel);
    }
    let ppp = ui.ctx().pixels_per_point();
    let before = (text.clone(), format.clone(), if mine(st) { st.typing } else { None });
    let placed: std::cell::RefCell<Option<Laid>> = std::cell::RefCell::new(None);
    let mut layouter = |ui: &egui::Ui, s: &dyn egui::TextBuffer, wrap: f32| {
        let f = before.1.typed(&before.0, s.as_str(), before.2);
        let laid = ui.fonts_mut(|x| layout(x, ppp, &Rich::typed(s.as_str(), &f), look, wrap));
        let g = laid.galley.clone();
        *placed.borrow_mut() = Some(laid);
        g
    };
    let marks_at = ui.painter().add(egui::Shape::Noop);
    let edit = if multiline { egui::TextEdit::multiline(text).desired_rows(1) } else { egui::TextEdit::singleline(text) };
    let out = edit
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::epaint::MarginF32::ZERO)
        .desired_width(w)
        .hint_text(egui::RichText::new(hint).size(look.size).color(theme::REP_SLATE_400))
        .layouter(&mut layouter)
        .show(ui);
    if let Some(l) = placed.into_inner() {
        let mut shapes = Vec::new();
        for k in &l.marks {
            let g = ui.fonts_mut(|f| f.layout_no_wrap(k.text.clone(), egui::FontId::new(k.size, k.font.family(k.bold)), k.colour));
            let up = g.rows.first().and_then(|r| r.glyphs.first().map(|x| r.pos.y + x.pos.y)).unwrap_or(0.0);
            shapes.push(egui::Shape::galley(out.galley_pos + egui::vec2(k.x, k.baseline - up), g, k.colour));
        }
        ui.painter().set(marks_at, egui::Shape::Vec(shapes));
    }
    if focus {
        out.response.request_focus();
    }
    let changed = *text != before.0;
    if changed {
        *format = before.1.typed(&before.0, text, before.2);
    }
    if let Some(range) = out.cursor_range.filter(|_| has_focus && !restore) {
        let [a, b] = range.sorted_cursors();
        let sel = (a.index.0, b.index.0);
        if !mine(st) {
            *st = ReportTextState { block: block.to_string(), part, ..Default::default() };
        }
        // a click or an arrow key elsewhere ends the style picked for the next words; typing takes it with the words
        if changed || sel != st.sel {
            st.typing = None;
        }
        st.sel = sel;
    }
    if changed && text.trim() == "/" {
        text.clear();
        *format = TextFormat::default();
        return true;
    }
    false
}

/// Sets the selection of the box `id`.
fn select_chars(ui: &egui::Ui, id: egui::Id, sel: (usize, usize)) {
    let mut s = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
    let at = |i: usize| egui::text::CCursor::new(egui::text::CharIndex(i));
    s.cursor.set_char_range(Some(egui::text::CCursorRange::two(at(sel.0), at(sel.1))));
    s.store(ui.ctx(), id);
}

/// The keys the box reads before the text does: Ctrl+B, Ctrl+I, Ctrl+U; Enter on an empty list line and Backspace at the start of
/// one end the list there.
fn keys(ui: &mut egui::Ui, st: &mut ReportTextState, text: &mut String, format: &mut TextFormat, look: &TextLook, multiline: bool) {
    let cmd = egui::Modifiers::COMMAND;
    for (key, edit) in [(egui::Key::B, FormatEdit::Bold), (egui::Key::I, FormatEdit::Italic), (egui::Key::U, FormatEdit::Underline)] {
        if ui.input_mut(|i| i.consume_key(cmd, key)) {
            if st.sel.0 < st.sel.1 {
                format.apply(text, &mut st.sel, edit, look.bold);
                st.refocus = true;
            } else {
                st.typing = Some(edit.for_typing(st.typing.unwrap_or_else(|| format.style_at(text, st.sel)), look.bold));
            }
        }
    }
    if !multiline || st.sel.0 != st.sel.1 {
        return;
    }
    let line = para_at(text, st.sel.0);
    let para = format.para(line);
    if para.list == ListKind::None {
        return;
    }
    let ch: Vec<char> = text.chars().collect();
    let starts = st.sel.0 == 0 || ch.get(st.sel.0 - 1) == Some(&'\n');
    let ends = ch.get(st.sel.0).is_none_or(|c| *c == '\n');
    let none = egui::Modifiers::NONE;
    let leave = (starts && ends && ui.input_mut(|i| i.consume_key(none, egui::Key::Enter))) || (starts && ui.input_mut(|i| i.consume_key(none, egui::Key::Backspace)));
    if leave {
        format.set_para(line, micro_parquet::report_text::ParaStyle { list: ListKind::None, ..para });
    }
}

/// A folding heading of the inspector: a caret and its words. Returns whether its part is open.
pub(crate) fn fold_head(ui: &mut egui::Ui, key: &str, title: &str, size: f32, m: &Mc, rects: &mut Vec<(String, egui::Rect)>) -> bool {
    let id = egui::Id::unique(("rep_fold", key));
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), line_h(size)), egui::Sense::click());
    let ink = if resp.hovered() { m.c.accent } else { m.c.muted };
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(id, open));
    }
    let g = galley(ui, if open { "\u{25be}" } else { "\u{25b8}" }, size, theme::family_semibold(), ink, None);
    let x = r.left() + g.size().x + theme::REP_CHIP_GAP;
    ui.painter().galley(r.min, g, ink);
    let g = super::model::caps(ui, title, size, ink);
    ui.painter().galley(egui::pos2(x, r.top()), g, ink);
    rects.push((title.to_string(), r));
    open
}
