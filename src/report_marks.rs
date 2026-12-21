//! v6 R1: the marks a report's text blocks are typed with: `**bold**`, `_italic_` and `[words](address)`. The text is kept
//! as typed (plain text with its marks); the page on screen and the PDF both read it through `parse`, so they style it the
//! same way. A `_` inside a word (`Total_Balance`) and anything inside `{{…}}` is never a mark.

use crate::pdf_layout::{text_width_mm, FontKind};

/// A piece of text in one style.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    /// The address of a `[words](address)` link.
    pub link: Option<String>,
}

impl Run {
    fn same_style(&self, o: &Run) -> bool {
        self.bold == o.bold && self.italic == o.italic && self.link == o.link
    }
}

fn is_word(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric())
}

fn is_space(c: Option<char>) -> bool {
    c.map_or(true, char::is_whitespace)
}

/// Whether a `_` at `i` closes italic: after a non-space and before a non-word character.
fn closes_italic(ch: &[char], i: usize) -> bool {
    ch.get(i) == Some(&'_') && i > 0 && !is_space(ch.get(i - 1).copied()) && !is_word(ch.get(i + 1).copied())
}

/// `[words](address)` starting at `i`: the words, the address and where it ends.
fn link_at(ch: &[char], i: usize) -> Option<(String, String, usize)> {
    if ch.get(i) != Some(&'[') {
        return None;
    }
    let close = (i + 1..ch.len()).find(|&k| ch[k] == ']' || ch[k] == '\n').filter(|&k| ch[k] == ']')?;
    if ch.get(close + 1) != Some(&'(') {
        return None;
    }
    let end = (close + 2..ch.len()).find(|&k| ch[k] == ')' || ch[k].is_whitespace()).filter(|&k| ch[k] == ')')?;
    let words: String = ch[i + 1..close].iter().collect();
    let addr: String = ch[close + 2..end].iter().collect();
    (!words.trim().is_empty() && !addr.is_empty()).then_some((words, addr, end + 1))
}

/// The styled pieces of `text`, in order. A mark with no partner is plain text.
pub fn parse(text: &str) -> Vec<Run> {
    let ch: Vec<char> = text.chars().collect();
    let mut out: Vec<Run> = Vec::new();
    let (mut bold, mut italic) = (false, false);
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<Run>, bold: bool, italic: bool, link: Option<String>| {
        if cur.is_empty() {
            return;
        }
        let run = Run { text: std::mem::take(cur), bold, italic, link };
        match out.last_mut() {
            Some(last) if last.same_style(&run) => last.text.push_str(&run.text),
            _ => out.push(run),
        }
    };
    let mut i = 0usize;
    while i < ch.len() {
        let c = ch[i];
        // a live token is copied as it is
        if c == '{' && ch.get(i + 1) == Some(&'{') {
            if let Some(e) = (i + 2..ch.len().saturating_sub(1)).find(|&k| ch[k] == '}' && ch[k + 1] == '}') {
                cur.extend(&ch[i..e + 2]);
                i = e + 2;
                continue;
            }
        }
        if c == '*' && ch.get(i + 1) == Some(&'*') {
            let partner = bold || (i + 2..ch.len().saturating_sub(1)).any(|k| ch[k] == '*' && ch[k + 1] == '*');
            if partner {
                flush(&mut cur, &mut out, bold, italic, None);
                bold = !bold;
                i += 2;
                continue;
            }
        }
        if c == '_' {
            let prev = if i == 0 { None } else { Some(ch[i - 1]) };
            if italic && closes_italic(&ch, i) {
                flush(&mut cur, &mut out, bold, italic, None);
                italic = false;
                i += 1;
                continue;
            }
            if !italic && !is_word(prev) && !is_space(ch.get(i + 1).copied()) && (i + 2..ch.len()).any(|k| closes_italic(&ch, k)) {
                flush(&mut cur, &mut out, bold, italic, None);
                italic = true;
                i += 1;
                continue;
            }
        }
        if let Some((words, addr, next)) = link_at(&ch, i) {
            flush(&mut cur, &mut out, bold, italic, None);
            let mut w = words;
            flush(&mut w, &mut out, bold, italic, Some(addr));
            i = next;
            continue;
        }
        cur.push(c);
        i += 1;
    }
    flush(&mut cur, &mut out, bold, italic, None);
    out
}

/// The words of `text` without their marks.
pub fn plain(text: &str) -> String {
    parse(text).into_iter().map(|r| r.text).collect()
}

/// The runs written back with their marks (`parse(&to_marked(&runs))` gives the runs again). Spaces at either end of a
/// styled run go outside its marks.
pub fn to_marked(runs: &[Run]) -> String {
    let mut out = String::new();
    for r in runs {
        if !(r.bold || r.italic || r.link.is_some()) {
            out.push_str(&r.text);
            continue;
        }
        let body = r.text.trim();
        let lead = &r.text[..r.text.len() - r.text.trim_start().len()];
        let tail = &r.text[r.text.trim_end().len()..];
        out.push_str(lead);
        let mut s = match &r.link {
            Some(a) => format!("[{body}]({a})"),
            None => body.to_string(),
        };
        if r.italic {
            s = format!("_{s}_");
        }
        if r.bold {
            s = format!("**{s}**");
        }
        out.push_str(&s);
        out.push_str(tail);
    }
    out
}

fn font_of(r: &Run) -> FontKind {
    if r.bold {
        FontKind::Bold
    } else {
        FontKind::Regular
    }
}

/// The lines of `text` (with its marks) wrapped to `max_mm` at `pt`, each line its styled runs. A line breaks only at a
/// space (a word whose letters change style, as in `**4%**.`, stays whole); each piece keeps its style; a line break in the
/// text starts a new line; blank lines are dropped (as `wrap_text_mm` does).
pub fn wrap(text: &str, max_mm: f32, pt: f32) -> Vec<Vec<Run>> {
    // the words: pieces with no space between, whether a space comes before, and whether a line break does
    struct Word {
        pieces: Vec<Run>,
        space: bool,
        newline: bool,
    }
    let mut words: Vec<Word> = Vec::new();
    let (mut space, mut newline, mut open) = (false, false, false);
    for run in parse(text) {
        let mut piece = String::new();
        let end_piece = |piece: &mut String, words: &mut Vec<Word>, open: &mut bool, space: &mut bool, newline: &mut bool| {
            if piece.is_empty() {
                return;
            }
            let p = Run { text: std::mem::take(piece), ..run.clone() };
            match words.last_mut() {
                Some(w) if *open => w.pieces.push(p),
                _ => words.push(Word { pieces: vec![p], space: *space, newline: *newline }),
            }
            *open = true;
            *space = false;
            *newline = false;
        };
        for c in run.text.chars() {
            if c.is_whitespace() {
                end_piece(&mut piece, &mut words, &mut open, &mut space, &mut newline);
                open = false;
                space = true;
                if c == '\n' || c == '\r' {
                    newline = true;
                }
            } else {
                piece.push(c);
            }
        }
        end_piece(&mut piece, &mut words, &mut open, &mut space, &mut newline);
    }
    let mut lines: Vec<Vec<Run>> = Vec::new();
    let mut cur: Vec<Run> = Vec::new();
    let mut cur_w = 0.0_f32;
    let add = |cur: &mut Vec<Run>, p: Run| match cur.last_mut() {
        Some(last) if last.same_style(&p) => last.text.push_str(&p.text),
        _ => cur.push(p),
    };
    for w in words {
        if w.newline && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
            cur_w = 0.0;
        }
        let ww: f32 = w.pieces.iter().map(|p| text_width_mm(&p.text, pt, font_of(p))).sum();
        let gap = if cur.is_empty() || !w.space { 0.0 } else { text_width_mm(" ", pt, font_of(&w.pieces[0])) };
        if !cur.is_empty() && cur_w + gap + ww > max_mm {
            lines.push(std::mem::take(&mut cur));
            cur_w = 0.0;
        }
        let lead = !cur.is_empty() && w.space;
        cur_w += if lead { gap } else { 0.0 } + ww;
        for (k, mut p) in w.pieces.into_iter().enumerate() {
            if k == 0 && lead {
                p.text.insert(0, ' ');
            }
            add(&mut cur, p);
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// The width of one wrapped line, in mm.
pub fn line_width_mm(line: &[Run], pt: f32) -> f32 {
    line.iter().map(|r| text_width_mm(&r.text, pt, font_of(r))).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(text: &str, bold: bool, italic: bool) -> Run {
        Run { text: text.into(), bold, italic, link: None }
    }

    #[test]
    fn bold_italic_and_links_are_read_and_written_back() {
        let runs = parse("Deposits are **up 4%** and _steady_; see [the note](https://x.y/z).");
        assert_eq!(
            runs,
            vec![
                r("Deposits are ", false, false),
                r("up 4%", true, false),
                r(" and ", false, false),
                r("steady", false, true),
                r("; see ", false, false),
                Run { text: "the note".into(), link: Some("https://x.y/z".into()), ..Default::default() },
                r(".", false, false)
            ]
        );
        assert_eq!(to_marked(&runs), "Deposits are **up 4%** and _steady_; see [the note](https://x.y/z).");
        assert_eq!(plain("**a** _b_ [c](d)"), "a b c");
    }

    #[test]
    fn underscores_in_names_and_tokens_and_lone_marks_stay_plain() {
        assert_eq!(parse("Total_Balance is {{WAVG_Rate_Pct}}"), vec![r("Total_Balance is {{WAVG_Rate_Pct}}", false, false)]);
        assert_eq!(plain("a ** b and _c"), "a ** b and _c");
        assert_eq!(parse("**_both_**"), vec![r("both", true, true)]);
    }

    #[test]
    fn wrapping_keeps_each_words_style_and_splits_write_back() {
        let text = "One **two three four** five _six seven_ eight nine ten eleven **twelve**.";
        let lines = wrap(text, 25.0, 9.5);
        assert!(lines.len() >= 2, "{lines:?}");
        assert!(lines.iter().all(|l| line_width_mm(l, 9.5) <= 25.0 + 0.01 || l.len() == 1));
        let words: Vec<String> = lines.iter().map(|l| plain(&to_marked(l))).collect();
        assert_eq!(words.join(" ").split_whitespace().collect::<Vec<_>>(), plain(text).split_whitespace().collect::<Vec<_>>());
        let bold: String = lines.iter().flatten().filter(|r| r.bold).map(|r| r.text.trim().to_string()).collect::<Vec<_>>().join(" ");
        assert_eq!(bold.split_whitespace().collect::<Vec<_>>(), vec!["two", "three", "four", "twelve"]);
        assert!(lines.iter().any(|l| to_marked(l).ends_with("**twelve**.")), "no space before the full stop: {lines:?}");
        // a split line written back reads the same styles
        for l in &lines {
            assert_eq!(parse(&to_marked(l)).iter().map(|r| (r.bold, r.italic)).collect::<Vec<_>>(), l.iter().map(|r| (r.bold, r.italic)).collect::<Vec<_>>());
        }
    }
}
