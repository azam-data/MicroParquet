//! Formatted text of the report (v6 U3): the bold, italic, underline, font, size, colour, highlight, alignment and lists of a text
//! block, and the one layout that both the page on screen and the PDF draw.
//!
//! The words stay plain text (with the `**bold**`, `_italic_` and `[words](address)` marks of `report_marks`, and `{{Measure}}`
//! tokens). Their formatting is kept beside them as spans of characters and one record per paragraph (`TextFormat`).
//! `Rich::shown` reads the marks, fills in the tokens and gives the words as the reader sees them; `Rich::typed` gives the words as
//! they are typed, with their marks. `layout` places either of them, in the page's pixels (96 to an inch).

use crate::report_marks;
use egui::text::{Galley, LayoutJob, TextFormat as Fmt};
use egui::{Color32, FontFamily, FontId, Stroke};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

/// The page's pixels in a millimetre and in a point (the prototype's page: 794 px for 210 mm).
pub const PX_PER_MM: f32 = 96.0 / 25.4;
pub const PX_PER_PT: f32 = 96.0 / 72.0;
/// How far a list's words stand in from the edge, and its bullet from there (in the size of its text).
const LIST_INDENT_EM: f32 = 1.7;
const LIST_MARK_EM: f32 = 0.45;
/// The thickness of an underline, in the size of its text.
const UNDERLINE_EM: f32 = 0.06;
/// The slant egui gives italic words (the fonts have no italic face); the PDF slants them as much.
pub const ITALIC_SLANT: f32 = 0.25;

// ------------------------------------------------------------------------------------------------ the fonts

/// The font files compiled into the program that the report can use (the app's own two families are drawn from these too).
pub mod font_files {
    pub static SANS: &[u8] = include_bytes!("../assets/fonts/SourceSans3-Regular.ttf");
    pub static SANS_BOLD: &[u8] = include_bytes!("../assets/fonts/SourceSans3-Bold.ttf");
    pub static MONO: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
    pub static MONO_BOLD: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Bold.ttf");
    pub static CARLITO: &[u8] = include_bytes!("../assets/fonts/Carlito-Regular.ttf");
    pub static CARLITO_BOLD: &[u8] = include_bytes!("../assets/fonts/Carlito-Bold.ttf");
    pub static CALADEA: &[u8] = include_bytes!("../assets/fonts/Caladea-Regular.ttf");
    pub static CALADEA_BOLD: &[u8] = include_bytes!("../assets/fonts/Caladea-Bold.ttf");
    pub static LIB_SANS: &[u8] = include_bytes!("../assets/fonts/LiberationSans-Regular.ttf");
    pub static LIB_SANS_BOLD: &[u8] = include_bytes!("../assets/fonts/LiberationSans-Bold.ttf");
    pub static LIB_SERIF: &[u8] = include_bytes!("../assets/fonts/LiberationSerif-Regular.ttf");
    pub static LIB_SERIF_BOLD: &[u8] = include_bytes!("../assets/fonts/LiberationSerif-Bold.ttf");
}

/// A font the report's text can be set in. All are compiled into the program and free to ship.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TextFont {
    SourceSans,
    Carlito,
    LiberationSans,
    LiberationSerif,
    Caladea,
    JetBrainsMono,
}

impl TextFont {
    pub const ALL: [TextFont; 6] = [TextFont::SourceSans, TextFont::Carlito, TextFont::LiberationSans, TextFont::LiberationSerif, TextFont::Caladea, TextFont::JetBrainsMono];

    /// The name in the font list; the free fonts name the Office font they are drawn to match (same letter widths).
    pub fn label(self) -> &'static str {
        match self {
            TextFont::SourceSans => "Source Sans 3",
            TextFont::Carlito => "Carlito (like Calibri)",
            TextFont::LiberationSans => "Liberation Sans (like Arial)",
            TextFont::LiberationSerif => "Liberation Serif (like Times)",
            TextFont::Caladea => "Caladea (like Cambria)",
            TextFont::JetBrainsMono => "JetBrains Mono",
        }
    }

    /// The font family the app's font set knows it by.
    pub fn family(self, bold: bool) -> FontFamily {
        let named = |n: &str| FontFamily::Name(n.into());
        match (self, bold) {
            (TextFont::SourceSans, false) => FontFamily::Proportional,
            (TextFont::SourceSans, true) => named("sans-bold"),
            (TextFont::JetBrainsMono, false) => FontFamily::Monospace,
            (TextFont::JetBrainsMono, true) => named("mono-bold"),
            (TextFont::Carlito, false) => named("report-carlito"),
            (TextFont::Carlito, true) => named("report-carlito-bold"),
            (TextFont::LiberationSans, false) => named("report-sans"),
            (TextFont::LiberationSans, true) => named("report-sans-bold"),
            (TextFont::LiberationSerif, false) => named("report-serif"),
            (TextFont::LiberationSerif, true) => named("report-serif-bold"),
            (TextFont::Caladea, false) => named("report-caladea"),
            (TextFont::Caladea, true) => named("report-caladea-bold"),
        }
    }

    /// The font file (for the PDF).
    pub fn bytes(self, bold: bool) -> &'static [u8] {
        use font_files as f;
        match (self, bold) {
            (TextFont::SourceSans, false) => f::SANS,
            (TextFont::SourceSans, true) => f::SANS_BOLD,
            (TextFont::JetBrainsMono, false) => f::MONO,
            (TextFont::JetBrainsMono, true) => f::MONO_BOLD,
            (TextFont::Carlito, false) => f::CARLITO,
            (TextFont::Carlito, true) => f::CARLITO_BOLD,
            (TextFont::LiberationSans, false) => f::LIB_SANS,
            (TextFont::LiberationSans, true) => f::LIB_SANS_BOLD,
            (TextFont::LiberationSerif, false) => f::LIB_SERIF,
            (TextFont::LiberationSerif, true) => f::LIB_SERIF_BOLD,
            (TextFont::Caladea, false) => f::CALADEA,
            (TextFont::Caladea, true) => f::CALADEA_BOLD,
        }
    }
}

/// Adds the report's own fonts (those the app does not draw with) to a font set, each before `fallback`.
pub fn add_report_fonts(fonts: &mut egui::FontDefinitions, fallback: &[String]) {
    for font in TextFont::ALL {
        for bold in [false, true] {
            let family = font.family(bold);
            let FontFamily::Name(name) = &family else { continue };
            if !name.starts_with("report-") {
                continue;
            }
            fonts.font_data.insert(name.to_string(), Arc::new(egui::FontData::from_static(font.bytes(bold))));
            let mut list = vec![name.to_string()];
            list.extend(fallback.iter().cloned());
            fonts.families.insert(family, list);
        }
    }
}

/// The PDF's layout: pixels per page pixel.
const PDF_PIXELS: f32 = 8.0;
/// How far (in page pixels) a letter of the PDF may stand from its place on the screen before the word is split there.
const PIECE_OFF: f32 = 0.2;

/// The report's fonts without a window, for the PDF: the same families the screen draws with.
pub struct TextFonts {
    ctx: egui::Context,
}

impl TextFonts {
    pub fn new() -> TextFonts {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        for (first, families) in [("sans", [FontFamily::Proportional, TextFont::SourceSans.family(true)]), ("mono", [FontFamily::Monospace, TextFont::JetBrainsMono.family(true)])] {
            let font = if first == "sans" { TextFont::SourceSans } else { TextFont::JetBrainsMono };
            let base = fonts.families.get(&families[0]).cloned().unwrap_or_default();
            for (bold, family) in [false, true].into_iter().zip(families) {
                let key = format!("{first}-{bold}");
                fonts.font_data.insert(key.clone(), Arc::new(egui::FontData::from_static(font.bytes(bold))));
                let mut list = vec![key];
                list.extend(base.iter().cloned());
                fonts.families.insert(family, list);
            }
        }
        let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        add_report_fonts(&mut fonts, &fallback);
        ctx.set_fonts(fonts);
        // letters are placed on whole pixels: small pixels place them finely enough for print
        ctx.set_pixels_per_point(PDF_PIXELS);
        // one empty frame makes the font set current
        let _ = ctx.run_ui(egui::RawInput::default(), |_| {});
        TextFonts { ctx }
    }

    /// `rich` placed `width` pixels wide, ready for the PDF.
    pub fn lay(&self, rich: &Rich, look: &TextLook, width: f32) -> TextLay {
        let ppp = self.ctx.pixels_per_point();
        let laid = self.ctx.fonts_mut(|f| layout(f, ppp, rich, look, width));
        self.ctx.fonts_mut(|f| TextLay::of(&laid, rich, look, &mut |id, c| f.glyph_width(id, c)))
    }
}

impl Default for TextFonts {
    fn default() -> Self {
        Self::new()
    }
}

// ------------------------------------------------------------------------------------------------ the format

/// A colour as the project saves it ("#0F766E").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Ink(pub [u8; 3]);

impl Ink {
    /// Reads "#RRGGBB" or "RRGGBB".
    pub fn parse(s: &str) -> Option<Ink> {
        let h = s.trim().trim_start_matches('#');
        if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let v = u32::from_str_radix(h, 16).ok()?;
        Some(Ink([(v >> 16) as u8, (v >> 8) as u8, v as u8]))
    }
    pub fn color32(self) -> Color32 {
        Color32::from_rgb(self.0[0], self.0[1], self.0[2])
    }
}

impl From<Ink> for String {
    fn from(i: Ink) -> String {
        format!("#{:02X}{:02X}{:02X}", i.0[0], i.0[1], i.0[2])
    }
}

impl TryFrom<String> for Ink {
    type Error = String;
    fn try_from(s: String) -> Result<Ink, String> {
        Ink::parse(&s).ok_or_else(|| format!("\"{s}\" is not a colour code. Write it as \"#0F766E\"."))
    }
}

/// How characters look where they differ from their block (`None`: as the block).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CharStyle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub underline: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<TextFont>,
    /// The size in points of the printed page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colour: Option<Ink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight: Option<Ink>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParaAlign {
    #[default]
    Left,
    Centre,
    Right,
    Justify,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ListKind {
    #[default]
    None,
    Bullets,
    Numbers,
}

/// How one paragraph (a line of the typed text) is set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParaStyle {
    pub align: ParaAlign,
    pub list: ListKind,
}

/// The characters `from..to` of the typed text (counted in characters) in one style.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextSpan {
    pub from: usize,
    pub to: usize,
    pub style: CharStyle,
}

/// The formatting of a block's text: the styled characters, and each paragraph's alignment and list (a paragraph past the end of
/// `paras` is plain).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextFormat {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spans: Vec<TextSpan>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paras: Vec<ParaStyle>,
}

/// One change the toolbar makes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FormatEdit {
    Bold,
    Italic,
    Underline,
    Font(Option<TextFont>),
    Size(Option<u8>),
    Colour(Option<Ink>),
    Highlight(Option<Ink>),
    Align(ParaAlign),
    List(ListKind),
    Clear,
}

impl FormatEdit {
    /// `style` with this change; `on`: what a toggle turns to.
    fn put(self, s: &mut CharStyle, on: bool, base_bold: bool) {
        match self {
            FormatEdit::Bold => s.bold = (on != base_bold).then_some(on),
            FormatEdit::Italic => s.italic = on,
            FormatEdit::Underline => s.underline = on,
            FormatEdit::Font(f) => s.font = f,
            FormatEdit::Size(z) => s.size = z,
            FormatEdit::Colour(c) => s.colour = c,
            FormatEdit::Highlight(c) => s.highlight = c,
            FormatEdit::Clear => *s = CharStyle::default(),
            FormatEdit::Align(_) | FormatEdit::List(_) => {}
        }
    }

    fn is_on(self, s: &CharStyle, base_bold: bool) -> bool {
        match self {
            FormatEdit::Bold => s.bold.unwrap_or(base_bold),
            FormatEdit::Italic => s.italic,
            FormatEdit::Underline => s.underline,
            _ => false,
        }
    }

    /// The style the next typed words take after this change (nothing is selected).
    pub fn for_typing(self, mut now: CharStyle, base_bold: bool) -> CharStyle {
        let on = !self.is_on(&now, base_bold);
        self.put(&mut now, on, base_bold);
        now
    }
}

/// The paragraph (line) character `at` of `text` is in.
pub fn para_at(text: &str, at: usize) -> usize {
    text.chars().take(at).filter(|&c| c == '\n').count()
}

impl TextFormat {
    pub fn is_plain(&self) -> bool {
        self.spans.is_empty() && self.paras.iter().all(|p| *p == ParaStyle::default())
    }

    /// The style of each of the `n` characters.
    fn styles(&self, n: usize) -> Vec<CharStyle> {
        let mut out = vec![CharStyle::default(); n];
        for s in &self.spans {
            if let Some(part) = out.get_mut(s.from.min(n)..s.to.clamp(s.from.min(n), n)) {
                part.fill(s.style);
            }
        }
        out
    }

    fn set_styles(&mut self, styles: &[CharStyle]) {
        self.spans.clear();
        for (i, s) in styles.iter().enumerate() {
            match self.spans.last_mut() {
                Some(l) if l.to == i && l.style == *s => l.to = i + 1,
                _ if *s != CharStyle::default() => self.spans.push(TextSpan { from: i, to: i + 1, style: *s }),
                _ => {}
            }
        }
    }

    pub fn para(&self, i: usize) -> ParaStyle {
        self.paras.get(i).copied().unwrap_or_default()
    }

    pub fn set_para(&mut self, i: usize, p: ParaStyle) {
        if self.paras.len() <= i {
            self.paras.resize(i + 1, ParaStyle::default());
        }
        if let Some(x) = self.paras.get_mut(i) {
            *x = p;
        }
        while self.paras.last().is_some_and(|p| *p == ParaStyle::default()) {
            self.paras.pop();
        }
    }

    /// The format after the text was typed in: `old` became `new`. The new characters take `typing`, else the style of the
    /// character before them (after them at the start of a line); new lines take the paragraph they were made in.
    pub fn typed(&self, old: &str, new: &str, typing: Option<CharStyle>) -> TextFormat {
        if old == new || (self.is_plain() && typing.is_none()) {
            return self.clone();
        }
        let (o, n): (Vec<char>, Vec<char>) = (old.chars().collect(), new.chars().collect());
        let head = o.iter().zip(&n).take_while(|(a, b)| a == b).count();
        let tail = o[head..].iter().rev().zip(n[head..].iter().rev()).take_while(|(a, b)| a == b).count();
        let (gone, came) = (&o[head..o.len() - tail], &n[head..n.len() - tail]);
        let mut st = self.styles(o.len());
        let line_start = head == 0 || o.get(head - 1) == Some(&'\n');
        let near = if line_start { st.get(head).filter(|_| o.get(head) != Some(&'\n')) } else { st.get(head - 1) };
        let style = typing.unwrap_or(near.copied().unwrap_or_default());
        st.splice(head..o.len() - tail, came.iter().map(|_| style));
        let mut out = TextFormat { spans: Vec::new(), paras: self.paras.clone() };
        out.set_styles(&st);
        let line = o[..head].iter().filter(|&&c| c == '\n').count();
        let lost = gone.iter().filter(|&&c| c == '\n').count();
        let made = came.iter().filter(|&&c| c == '\n').count();
        if lost + made > 0 && !out.paras.is_empty() {
            let mut paras: Vec<ParaStyle> = (0..=o.iter().filter(|&&c| c == '\n').count()).map(|i| self.para(i)).collect();
            let own = self.para(line);
            paras.splice(line + 1..(line + 1 + lost).min(paras.len()), (0..made).map(|_| own));
            out.paras = paras;
            let last = out.paras.len().saturating_sub(1);
            out.set_para(last, out.para(last));
        }
        out
    }

    /// The style of the character at the start of a selection, or before the cursor, marks included.
    pub fn style_at(&self, text: &str, sel: (usize, usize)) -> CharStyle {
        let n = text.chars().count();
        let i = if sel.0 < sel.1 || sel.0 == 0 { sel.0 } else { sel.0 - 1 };
        let mut s = self.styles(n).get(i).copied().unwrap_or_default();
        if let Some(m) = report_marks::read(text).0.get(i) {
            s.bold = if m.bold { Some(true) } else { s.bold };
            s.italic |= m.italic;
        }
        s
    }

    /// Makes `edit` on the selected characters of `text` (the whole text when nothing is selected; for alignment and lists, the
    /// paragraphs of the selection or of the cursor). Bold and italic marks typed as `**` and `_` become formatting first, so that
    /// the buttons can also turn them off; `sel` moves with the words.
    pub fn apply(&mut self, text: &mut String, sel: &mut (usize, usize), edit: FormatEdit, base_bold: bool) {
        match edit {
            FormatEdit::Align(align) => return self.each_para(text, *sel, |p| p.align = align),
            FormatEdit::List(kind) => {
                let on = self.para(para_at(text, sel.0)).list == kind;
                return self.each_para(text, *sel, |p| p.list = if on { ListKind::None } else { kind });
            }
            _ => {}
        }
        if matches!(edit, FormatEdit::Bold | FormatEdit::Italic | FormatEdit::Clear) {
            self.absorb_marks(text, sel);
        }
        let n = text.chars().count();
        let (a, b) = if sel.0 < sel.1 { (sel.0.min(n), sel.1.min(n)) } else { (0, n) };
        let mut st = self.styles(n);
        // a toggle turns off only when every selected character has it (spaces and line ends do not count)
        let on = !text.chars().zip(&st).skip(a).take(b - a).filter(|(c, _)| !c.is_whitespace()).all(|(_, s)| edit.is_on(s, base_bold));
        for s in st.iter_mut().skip(a).take(b - a) {
            edit.put(s, on, base_bold);
        }
        self.set_styles(&st);
        if edit == FormatEdit::Clear {
            self.each_para(text, if sel.0 < sel.1 { *sel } else { (0, n) }, |p| *p = ParaStyle::default());
        }
    }

    fn each_para(&mut self, text: &str, sel: (usize, usize), f: impl Fn(&mut ParaStyle)) {
        for i in para_at(text, sel.0)..=para_at(text, sel.1.max(sel.0)) {
            let mut p = self.para(i);
            f(&mut p);
            self.set_para(i, p);
        }
    }

    /// Turns the `**` and `_` marks of `text` into formatting and takes them out of the words.
    fn absorb_marks(&mut self, text: &mut String, sel: &mut (usize, usize)) {
        let (marks, _) = report_marks::read(text);
        if !marks.iter().any(|m| m.emphasis) {
            return;
        }
        let mut st = self.styles(marks.len());
        for (s, m) in st.iter_mut().zip(&marks) {
            s.bold = if m.bold { Some(true) } else { s.bold };
            s.italic |= m.italic;
        }
        let gone_before = |at: usize| marks.iter().take(at).filter(|m| m.emphasis).count();
        *sel = (sel.0 - gone_before(sel.0), sel.1 - gone_before(sel.1));
        let mut keep = marks.iter().map(|m| !m.emphasis);
        st.retain(|_| keep.next().unwrap_or(true));
        *text = text.chars().zip(&marks).filter(|(_, m)| !m.emphasis).map(|(c, _)| c).collect();
        self.set_styles(&st);
    }
}

// ------------------------------------------------------------------------------------------------ the words with their styles

/// The words of a block and how each character looks.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Rich {
    pub text: String,
    styles: Vec<CharStyle>,
    links: Vec<bool>,
    /// A mark or an address shown while typing: drawn faint.
    faint: Vec<bool>,
    paras: Vec<ParaStyle>,
    /// The live tokens with no value.
    pub missing: Vec<String>,
}

impl Rich {
    fn push(&mut self, c: char, s: CharStyle, link: bool, faint: bool) {
        self.text.push(c);
        self.styles.push(s);
        self.links.push(link);
        self.faint.push(faint);
    }

    fn build(text: &str, format: &TextFormat, live: Option<&HashMap<String, String>>) -> Rich {
        let ch: Vec<char> = text.chars().collect();
        let (marks, _) = report_marks::read(text);
        let mut out = Rich { paras: format.paras.clone(), ..Default::default() };
        let styles = format.styles(ch.len());
        let mut i = 0usize;
        while i < ch.len() {
            let (Some(m), Some(s)) = (marks.get(i), styles.get(i)) else { break };
            let mut s = *s;
            s.bold = if m.bold { Some(true) } else { s.bold };
            s.italic |= m.italic;
            if live.is_some() && ch[i] == '{' && ch.get(i + 1) == Some(&'{') {
                if let Some(e) = (i + 2..ch.len().saturating_sub(1)).find(|&k| ch[k] == '}' && ch[k + 1] == '}') {
                    let token: String = ch[i..e + 2].iter().collect();
                    let (value, mut miss) = crate::report_studio::resolve_live_text(&token, live.unwrap_or(&HashMap::new()));
                    out.missing.append(&mut miss);
                    value.chars().for_each(|c| out.push(c, s, m.link.is_some(), false));
                    i = e + 2;
                    continue;
                }
            }
            if m.shown || live.is_none() {
                out.push(ch[i], s, m.link.is_some() && m.shown, !m.shown);
            }
            i += 1;
        }
        out
    }

    /// The words as the reader sees them: marks read, tokens filled in from `live`.
    pub fn shown(text: &str, format: &TextFormat, live: &HashMap<String, String>) -> Rich {
        Rich::build(text, format, Some(live))
    }

    /// The words as typed, their marks faint.
    pub fn typed(text: &str, format: &TextFormat) -> Rich {
        Rich::build(text, format, None)
    }

    fn same(&self, i: usize, j: usize) -> bool {
        self.styles.get(i) == self.styles.get(j) && self.links.get(i) == self.links.get(j) && self.faint.get(i) == self.faint.get(j)
    }
}

/// How a block's text looks before any formatting: the sizes and colours of the prototype's page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextLook {
    /// In the page's pixels.
    pub size: f32,
    pub bold: bool,
    pub colour: Ink,
    /// The line height, in the size of the text.
    pub leading: f32,
    /// The letter spacing, in the size of the text.
    pub tracking: f32,
}

const SLATE_900: Ink = Ink([0x0F, 0x17, 0x2A]);
const SLATE_800: Ink = Ink([0x1E, 0x29, 0x3B]);
const SLATE_700: Ink = Ink([0x33, 0x41, 0x55]);
/// Marks and addresses while typing.
const SLATE_400: Ink = Ink([0x94, 0xA3, 0xB8]);

impl TextLook {
    /// Heading 1: `text-[22px] font-bold tracking-tight` (-0.025 em), slate-900.
    pub const HEADING: TextLook = TextLook { size: 22.0, bold: true, colour: SLATE_900, leading: 1.4, tracking: -0.025 };
    /// Paragraph: `text-[13px] leading-relaxed` (1.625), slate-700.
    pub const BODY: TextLook = TextLook { size: 13.0, bold: false, colour: SLATE_700, leading: 1.625, tracking: 0.0 };
    /// Callout: `text-[12.5px]`, slate-800.
    pub const CALLOUT: TextLook = TextLook { size: 12.5, bold: false, colour: SLATE_800, leading: 1.4, tracking: 0.0 };
    /// 2 Columns: `text-[12px] leading-relaxed`, slate-700.
    pub const COLUMN: TextLook = TextLook { size: 12.0, bold: false, colour: SLATE_700, leading: 1.625, tracking: 0.0 };

    /// The size in points, as the size list shows it ("9.8").
    pub fn points(&self) -> f32 {
        self.size / PX_PER_PT
    }

    fn size_of(&self, s: &CharStyle) -> f32 {
        s.size.map_or(self.size, |p| p as f32 * PX_PER_PT)
    }

    fn fmt(&self, s: &CharStyle, link: bool, faint: bool) -> Fmt {
        let size = self.size_of(s);
        let colour = if faint {
            SLATE_400.color32()
        } else if let Some(c) = s.colour {
            c.color32()
        } else if link {
            let b = crate::design::active_palette(false).brand.brand;
            Color32::from_rgb(b.r, b.g, b.b)
        } else {
            self.colour.color32()
        };
        let family = s.font.unwrap_or(TextFont::SourceSans).family(s.bold.unwrap_or(self.bold));
        Fmt {
            font_id: FontId::new(size, family),
            color: colour,
            line_height: Some(size * self.leading),
            extra_letter_spacing: size * self.tracking,
            italics: s.italic,
            underline: if s.underline || link { Stroke::new((size * UNDERLINE_EM).max(1.0), colour) } else { Stroke::NONE },
            background: s.highlight.map_or(Color32::TRANSPARENT, Ink::color32),
            ..Default::default()
        }
    }
}

// ------------------------------------------------------------------------------------------------ the layout

/// A list's bullet or number, beside the first line of its paragraph.
#[derive(Clone, Debug, PartialEq)]
pub struct ListMark {
    pub text: String,
    pub row: usize,
    /// Its left end and its baseline, from the text's top left.
    pub x: f32,
    pub baseline: f32,
    pub font: TextFont,
    pub bold: bool,
    pub size: f32,
    pub colour: Color32,
}

/// Placed text: the lines (with their alignment and list indents) and the list marks.
#[derive(Clone)]
pub struct Laid {
    pub galley: Arc<Galley>,
    pub marks: Vec<ListMark>,
}

/// Places `rich` in `width` pixels. Each line of the text is a paragraph with its own alignment and list.
pub fn layout(fonts: &mut egui::epaint::FontsView<'_>, ppp: f32, rich: &Rich, look: &TextLook, width: f32) -> Laid {
    let ch: Vec<char> = rich.text.chars().collect();
    let fmt_at = |i: usize| look.fmt(&rich.styles.get(i).copied().unwrap_or_default(), rich.links.get(i) == Some(&true), rich.faint.get(i) == Some(&true));
    let mut whole = LayoutJob::default();
    whole.wrap.max_width = width;
    let mut parts: Vec<Arc<Galley>> = Vec::new();
    let mut marks: Vec<ListMark> = Vec::new();
    let (mut start, mut rows, mut top, mut number) = (0usize, 0usize, 0.0_f32, 0usize);
    for (pi, line) in ch.split(|c| *c == '\n').enumerate() {
        let end = start + line.len();
        let para = rich.paras.get(pi).copied().unwrap_or_default();
        let mut job = LayoutJob::default();
        let mut i = start;
        while i < end {
            let mut j = i + 1;
            while j < end && rich.same(i, j) {
                j += 1;
            }
            let piece: String = ch[i..j].iter().collect();
            job.append(&piece, 0.0, fmt_at(i));
            whole.append(&piece, 0.0, fmt_at(i));
            i = j;
        }
        // an empty line is as tall as its line end (or the character before it)
        let near = if start < ch.len() { start } else { start.saturating_sub(1) };
        if line.is_empty() {
            job.append("", 0.0, fmt_at(near));
        }
        if end < ch.len() {
            whole.append("\n", 0.0, fmt_at(end));
        }
        let style = rich.styles.get(near).copied().unwrap_or_default();
        let size = look.size_of(&style);
        let indent = if para.list == ListKind::None { 0.0 } else { size * LIST_INDENT_EM };
        let room = (width - indent).max(1.0);
        job.wrap.max_width = room;
        job.justify = para.align == ParaAlign::Justify;
        let mut g = (*fonts.layout_job(job.clone())).clone();
        if let Some(sections) = one_baseline(&g, rich, start, &fmt_at) {
            job.sections.clear();
            job.text.clear();
            for (piece, f) in sections {
                job.append(&piece, 0.0, f);
            }
            g = (*fonts.layout_job(job)).clone();
        }
        for row in &mut g.rows {
            let used = row.glyphs.iter().rev().find(|g| !g.chr.is_whitespace()).map_or(0.0, |g| g.max_x());
            let slack = (room - used).max(0.0);
            row.pos.x += indent
                + match para.align {
                    ParaAlign::Left | ParaAlign::Justify => 0.0,
                    ParaAlign::Centre => slack * 0.5,
                    ParaAlign::Right => slack,
                };
        }
        number = if para.list == ListKind::Numbers { number + 1 } else { 0 };
        if let (true, Some(row)) = (para.list != ListKind::None, g.rows.first()) {
            let f = fmt_at(near);
            let text = if para.list == ListKind::Numbers { format!("{number}.") } else { "\u{2022}".to_string() };
            let baseline = top + row.pos.y + row.glyphs.first().map_or(row.size.y * 0.7, |g| g.pos.y);
            marks.push(ListMark { text, row: rows, x: row.pos.x - indent + if para.list == ListKind::Numbers { 0.0 } else { size * LIST_MARK_EM }, baseline, font: style.font.unwrap_or(TextFont::SourceSans), bold: style.bold.unwrap_or(look.bold), size, colour: f.color });
        }
        rows += g.rows.len();
        top += g.rect.height();
        parts.push(Arc::new(g));
        start = end + 1;
    }
    Laid { galley: Arc::new(Galley::concat(Arc::new(whole), &parts, ppp)), marks }
}

/// The pieces of a paragraph set again so that words of different sizes stand on one baseline in each line, as in a word processor
/// (egui centres each size in its own line height); `None`: every line has one already. The lines break where they did.
fn one_baseline(g: &Galley, rich: &Rich, start: usize, fmt_at: &dyn Fn(usize) -> Fmt) -> Option<Vec<(String, Fmt)>> {
    let mixed = |r: &egui::epaint::text::PlacedRow| r.glyphs.iter().any(|x| r.glyphs.first().is_some_and(|y| (x.pos.y - y.pos.y).abs() > 0.01));
    if !g.rows.iter().any(mixed) {
        return None;
    }
    let mut out: Vec<(String, Fmt)> = Vec::new();
    let mut i = start;
    for row in &g.rows {
        // the room the line needs under its baseline
        let under = row.glyphs.iter().map(|x| (x.line_height + x.font_height) * 0.5 - x.font_ascent).fold(0.0, f32::max);
        for (k, x) in row.glyphs.iter().enumerate() {
            match out.last_mut() {
                Some((piece, _)) if k > 0 && rich.same(i - 1, i) => piece.push(x.chr),
                _ => {
                    let mut f = fmt_at(i);
                    f.line_height = Some(2.0 * (x.font_ascent + under) - x.font_height);
                    out.push((x.chr.to_string(), f));
                }
            }
            i += 1;
        }
    }
    Some(out)
}

impl Laid {
    /// Draws the list marks for text drawn at `at` (the lines themselves are the galley's).
    pub fn paint_marks(&self, painter: &egui::Painter, at: egui::Pos2) {
        for m in &self.marks {
            let g = painter.layout_no_wrap(m.text.clone(), FontId::new(m.size, m.font.family(m.bold)), m.colour);
            let up = g.rows.first().and_then(|r| r.glyphs.first().map(|x| r.pos.y + x.pos.y)).unwrap_or(0.0);
            painter.galley(at + egui::vec2(m.x, m.baseline - up), g, m.colour);
        }
    }
}

/// One thing the PDF draws for a line of text, in pixels from the text's top left.
#[derive(Clone, Debug, PartialEq)]
pub enum TextItem {
    /// A highlight or an underline.
    Fill { x0: f32, x1: f32, y0: f32, y1: f32, colour: Color32 },
    Word { x: f32, baseline: f32, text: String, font: TextFont, bold: bool, italic: bool, size: f32, tracking: f32, colour: Color32 },
}

/// A line of placed text.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRow {
    pub top: f32,
    pub bottom: f32,
    pub words: String,
    pub items: Vec<TextItem>,
}

/// Placed text as plain data: its lines, each with what is drawn on it, word by word where the screen has it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TextLay {
    pub rows: Vec<TextRow>,
}

impl TextLay {
    pub fn height(&self) -> f32 {
        self.rows.last().map_or(0.0, |r| r.bottom)
    }

    /// `width` gives a letter's own width: where the screen moves letters closer together ("Te"), the PDF starts a new piece there.
    fn of(laid: &Laid, rich: &Rich, look: &TextLook, width: &mut dyn FnMut(&FontId, char) -> f32) -> TextLay {
        let mut out = TextLay::default();
        let mut i = 0usize;
        for (ri, row) in laid.galley.rows.iter().enumerate() {
            let (mut fills, mut lines, mut words): (Vec<TextItem>, Vec<TextItem>, Vec<TextItem>) = (Vec::new(), Vec::new(), Vec::new());
            for m in laid.marks.iter().filter(|m| m.row == ri) {
                words.push(TextItem::Word { x: m.x, baseline: m.baseline, text: m.text.clone(), font: m.font, bold: m.bold, italic: false, size: m.size, tracking: 0.0, colour: m.colour });
            }
            let mut open = false;
            // where the PDF would put the next letter of the word
            let mut pen = 0.0_f32;
            for (k, g) in row.glyphs.iter().enumerate() {
                let s = rich.styles.get(i).copied().unwrap_or_default();
                let f = look.fmt(&s, rich.links.get(i) == Some(&true), false);
                let r = g.font_rect().translate(row.pos.to_vec2());
                let same = k > 0 && rich.same(i - 1, i);
                let bar = |list: &mut Vec<TextItem>, y0: f32, y1: f32, colour: Color32| match list.last_mut() {
                    Some(TextItem::Fill { x1, .. }) if same => *x1 = r.right(),
                    _ => list.push(TextItem::Fill { x0: r.left(), x1: r.right(), y0, y1, colour }),
                };
                if f.background != Color32::TRANSPARENT {
                    bar(&mut fills, r.top() - f.expand_bg, r.bottom() + f.expand_bg, f.background);
                }
                if f.underline != Stroke::NONE {
                    bar(&mut lines, r.bottom() - f.underline.width * 0.5, r.bottom() + f.underline.width * 0.5, f.underline.color);
                }
                if g.chr.is_whitespace() {
                    open = false;
                } else {
                    let goes_on = open && same && (r.left() - pen).abs() < PIECE_OFF;
                    pen = if goes_on { pen } else { r.left() } + width(&f.font_id, g.chr) + f.extra_letter_spacing;
                    match words.last_mut() {
                        Some(TextItem::Word { text, .. }) if goes_on => text.push(g.chr),
                        _ => words.push(TextItem::Word { x: r.left(), baseline: row.pos.y + g.pos.y, text: g.chr.to_string(), font: s.font.unwrap_or(TextFont::SourceSans), bold: s.bold.unwrap_or(look.bold), italic: s.italic, size: f.font_id.size, tracking: f.extra_letter_spacing, colour: f.color }),
                    }
                    open = true;
                }
                i += 1;
            }
            if row.ends_with_newline {
                i += 1;
            }
            fills.append(&mut lines);
            fills.append(&mut words);
            out.rows.push(TextRow { top: row.pos.y, bottom: row.pos.y + row.size.y, words: row.glyphs.iter().map(|g| g.chr).collect(), items: fills });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: CharStyle = CharStyle { bold: Some(true), italic: false, underline: false, font: None, size: None, colour: None, highlight: None };

    fn edit(f: &mut TextFormat, text: &mut String, sel: (usize, usize), e: FormatEdit) -> (usize, usize) {
        let mut sel = sel;
        f.apply(text, &mut sel, e, false);
        sel
    }

    #[test]
    fn u3_a_button_changes_the_selected_words_or_the_whole_text_and_turns_off_again() {
        let mut t = "Deposits grew in May".to_string();
        let mut f = TextFormat::default();
        edit(&mut f, &mut t, (0, 8), FormatEdit::Bold);
        assert_eq!(f.spans, vec![TextSpan { from: 0, to: 8, style: B }]);
        // part bold, part not: the button makes all of it bold, and then none
        edit(&mut f, &mut t, (0, 13), FormatEdit::Bold);
        assert_eq!(f.spans, vec![TextSpan { from: 0, to: 13, style: B }]);
        edit(&mut f, &mut t, (0, 13), FormatEdit::Bold);
        assert!(f.is_plain());
        // nothing selected: the whole text; a heading's bold turns off, not on
        edit(&mut f, &mut t, (4, 4), FormatEdit::Size(Some(18)));
        assert_eq!((f.spans.len(), f.spans[0].from, f.spans[0].to, f.spans[0].style.size), (1, 0, 20, Some(18)));
        let mut h = TextFormat::default();
        h.apply(&mut t, &mut (0, 0), FormatEdit::Bold, true);
        assert_eq!(h.spans[0].style.bold, Some(false));
        edit(&mut f, &mut t, (0, 0), FormatEdit::Clear);
        assert!(f.is_plain());
    }

    #[test]
    fn u3_formatting_stays_on_its_words_while_typing() {
        let t = "One two three";
        let f = TextFormat { spans: vec![TextSpan { from: 4, to: 7, style: B }], paras: vec![] };
        // before, inside, after a line end, and over it
        assert_eq!(f.typed(t, "Now one two three", None).spans.len(), 1);
        assert_eq!(f.typed(t, ">> One two three", None).spans[0].from, 7);
        assert_eq!((f.typed(t, "One twoo three", None).spans[0].from, f.typed(t, "One twoo three", None).spans[0].to), (4, 8), "a letter typed at its end takes the style before it");
        assert_eq!(f.typed(t, "One  three", None).spans, vec![], "deleted words take their style along");
        assert_eq!(f.typed(t, "One two three\nfour", None).spans[0].to, 7);
        // Ctrl+B with only a cursor: the next words are bold
        let g = TextFormat::default().typed("Up ", "Up 9%", Some(B));
        assert_eq!((g.spans[0].from, g.spans[0].to), (3, 5));
        // letters with accents and Bangla letters count as characters, not bytes
        let k = f.typed(t, "\u{9ac}\u{9be} One two three", None);
        assert_eq!((k.spans[0].from, k.spans[0].to), (7, 10));
    }

    #[test]
    fn u3_lists_and_alignment_follow_their_lines() {
        let mut t = "Drivers\nTerm deposits\nSavings".to_string();
        let mut f = TextFormat::default();
        edit(&mut f, &mut t, (9, 25), FormatEdit::List(ListKind::Numbers));
        assert_eq!([0, 1, 2].map(|i| f.para(i).list), [ListKind::None, ListKind::Numbers, ListKind::Numbers]);
        // Enter in a list makes one more item; a line taken out takes its item along
        let more = f.typed(&t, "Drivers\nTerm deposits\n\nSavings", None);
        assert_eq!([0, 1, 2, 3, 4].map(|i| more.para(i).list), [ListKind::None, ListKind::Numbers, ListKind::Numbers, ListKind::Numbers, ListKind::None]);
        let less = f.typed(&t, "Drivers\nTerm deposits", None);
        assert_eq!(less.paras.len(), 2);
        // the numbers count, and the words stand to the right of them
        let lay = TextFonts::new().lay(&Rich::typed(&t, &f), &TextLook::BODY, 600.0);
        let first = |r: usize| match &lay.rows[r].items[0] {
            TextItem::Word { x, text, .. } => (text.clone(), *x),
            i => panic!("{i:?}"),
        };
        assert_eq!((first(0).0.as_str(), first(1).0.as_str(), first(2).0.as_str()), ("Drivers", "1.", "2."));
        assert!(lay.rows[1].items.iter().skip(1).all(|i| matches!(i, TextItem::Word { x, .. } if *x > first(1).1)));
        // pressing the same list again ends it
        edit(&mut f, &mut t, (9, 25), FormatEdit::List(ListKind::Numbers));
        assert!(f.is_plain());
        // right: the line ends at the right edge
        edit(&mut f, &mut t, (0, 0), FormatEdit::Align(ParaAlign::Right));
        let lay = TextFonts::new().lay(&Rich::typed(&t, &f), &TextLook::BODY, 600.0);
        assert!(matches!(&lay.rows[0].items[0], TextItem::Word { x, .. } if *x > 500.0));
        assert!(matches!(&lay.rows[2].items[0], TextItem::Word { x, .. } if *x < 1.0));
    }

    #[test]
    fn u3_typed_marks_still_work_and_a_button_can_turn_them_off() {
        let mut t = "Up **12%** on _May_".to_string();
        let rich = Rich::shown(&t, &TextFormat::default(), &HashMap::new());
        assert_eq!(rich.text, "Up 12% on May");
        assert_eq!((rich.styles[3].bold, rich.styles[10].italic, rich.styles[0].bold), (Some(true), true, None));
        // a selection over the words with their marks: Bold takes the marks out and the bold off
        let mut f = TextFormat::default();
        let sel = edit(&mut f, &mut t, (3, 10), FormatEdit::Bold);
        assert_eq!((t.as_str(), sel), ("Up 12% on May", (3, 6)));
        assert!(f.spans.iter().all(|s| s.style.bold.is_none()), "{f:?}");
        assert!(f.spans[0].style.italic, "the italic word keeps its look");
        // a live number takes the style of its token
        let t = "Total {{Total balance}} now";
        let f = TextFormat { spans: vec![TextSpan { from: 6, to: 23, style: B }], paras: vec![] };
        let live = HashMap::from([("Total balance".to_string(), "583.0".to_string())]);
        let r = Rich::shown(t, &f, &live);
        assert_eq!(r.text, "Total 583.0 now");
        assert!((6..11).all(|i| r.styles[i] == B) && r.styles[11] == CharStyle::default());
    }

    #[test]
    fn u3_the_format_saves_and_a_bad_colour_is_refused() {
        let f = TextFormat { spans: vec![TextSpan { from: 0, to: 4, style: CharStyle { font: Some(TextFont::Caladea), colour: Ink::parse("#0F766E"), underline: true, ..B } }], paras: vec![ParaStyle { align: ParaAlign::Justify, list: ListKind::Bullets }] };
        let s = serde_json::to_string(&f).expect("saved");
        assert_eq!(serde_json::from_str::<TextFormat>(&s).expect("read"), f);
        assert!(serde_json::from_str::<TextFormat>(&s.replace("#0F766E", "teal")).is_err());
        assert_eq!(Ink::parse("#12345"), None);
    }

    #[test]
    fn u3_words_of_two_sizes_stand_on_one_baseline() {
        let f = TextFormat { spans: vec![TextSpan { from: 4, to: 7, style: CharStyle { size: Some(20), ..Default::default() } }], paras: vec![] };
        let lay = TextFonts::new().lay(&Rich::typed("One two Three", &f), &TextLook::BODY, 600.0);
        let base: Vec<f32> = lay.rows[0].items.iter().filter_map(|i| if let TextItem::Word { baseline, .. } = i { Some(*baseline) } else { None }).collect();
        assert!(base.len() >= 3 && base.iter().all(|b| (b - base[0]).abs() < 0.3), "{base:?}");
        assert!(lay.rows[0].bottom > lay.rows[0].top + 20.0 * PX_PER_PT, "the line is as tall as its largest words");
    }
}
