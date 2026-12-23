//! v6 R1: the marks a report's text blocks are typed with: `**bold**`, `_italic_` and `[words](address)`. The text is kept
//! as typed (plain text with its marks); `report_text` reads them through `read` for the page on screen and for the PDF. A `_` inside a word (`Total_Balance`) and anything inside `{{…}}` is never a mark.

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

/// What the marks say about one character of the text as typed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkedChar {
    /// The reader sees it (it is not part of a mark or of a link's address).
    pub shown: bool,
    /// It is a `*` or `_` of a bold or italic mark.
    pub emphasis: bool,
    pub bold: bool,
    pub italic: bool,
    /// The link whose words it is in, by its place in the list of addresses.
    pub link: Option<usize>,
}

/// Reads the marks of `text`: one record per character, and the addresses of its links. A mark with no partner is plain text.
pub fn read(text: &str) -> (Vec<MarkedChar>, Vec<String>) {
    let ch: Vec<char> = text.chars().collect();
    let mut out: Vec<MarkedChar> = Vec::with_capacity(ch.len());
    let mut links = Vec::new();
    let (mut bold, mut italic) = (false, false);
    let mark = MarkedChar { emphasis: true, ..Default::default() };
    let mut i = 0usize;
    while i < ch.len() {
        let c = ch[i];
        let plain = MarkedChar { shown: true, bold, italic, ..Default::default() };
        // a live token is copied as it is
        if c == '{' && ch.get(i + 1) == Some(&'{') {
            if let Some(e) = (i + 2..ch.len().saturating_sub(1)).find(|&k| ch[k] == '}' && ch[k + 1] == '}') {
                out.resize(e + 2, plain);
                i = e + 2;
                continue;
            }
        }
        if c == '*' && ch.get(i + 1) == Some(&'*') {
            let partner = bold || (i + 2..ch.len().saturating_sub(1)).any(|k| ch[k] == '*' && ch[k + 1] == '*');
            if partner {
                bold = !bold;
                i += 2;
                out.resize(i, mark);
                continue;
            }
        }
        if c == '_' {
            let prev = if i == 0 { None } else { Some(ch[i - 1]) };
            let closes = italic && closes_italic(&ch, i);
            let opens = !italic && !is_word(prev) && !is_space(ch.get(i + 1).copied()) && (i + 2..ch.len()).any(|k| closes_italic(&ch, k));
            if closes || opens {
                italic = opens;
                i += 1;
                out.resize(i, mark);
                continue;
            }
        }
        if let Some((words, addr, next)) = link_at(&ch, i) {
            let hidden = MarkedChar { bold, italic, ..Default::default() };
            out.push(hidden);
            out.resize(i + 1 + words.chars().count(), MarkedChar { link: Some(links.len()), ..plain });
            out.resize(next, hidden);
            links.push(addr);
            i = next;
            continue;
        }
        out.push(plain);
        i += 1;
    }
    (out, links)
}

/// The styled pieces of `text`, in order.
pub fn parse(text: &str) -> Vec<Run> {
    let (marks, links) = read(text);
    let mut out: Vec<Run> = Vec::new();
    for (c, m) in text.chars().zip(&marks).filter(|(_, m)| m.shown) {
        let run = Run { text: c.to_string(), bold: m.bold, italic: m.italic, link: m.link.and_then(|l| links.get(l).cloned()) };
        match out.last_mut() {
            Some(last) if last.same_style(&run) => last.text.push(c),
            _ => out.push(run),
        }
    }
    out
}

/// The words of `text` without their marks.
pub fn plain(text: &str) -> String {
    parse(text).into_iter().map(|r| r.text).collect()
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
        assert_eq!(plain("**a** _b_ [c](d)"), "a b c");
    }

    #[test]
    fn underscores_in_names_and_tokens_and_lone_marks_stay_plain() {
        assert_eq!(parse("Total_Balance is {{WAVG_Rate_Pct}}"), vec![r("Total_Balance is {{WAVG_Rate_Pct}}", false, false)]);
        assert_eq!(plain("a ** b and _c"), "a ** b and _c");
        assert_eq!(parse("**_both_**"), vec![r("both", true, true)]);
    }
}
