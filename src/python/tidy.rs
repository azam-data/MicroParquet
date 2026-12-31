//! The Python editor's Tidy / Format button: the same spacing everywhere, long lines broken inside their brackets, and
//! blocks indented by 4 spaces. Text only: Python is neither needed nor started.
//!
//! Python reads indentation as part of the code, so a line that fits no block is never moved by guessing: the script is
//! left as it was and the line is named. Otherwise only spaces and line breaks change (and brackets put round a long
//! method chain). Quoted text and notes are copied as they are. The result is read again and refused if the code or the
//! block of any line differs.

/// A line past this many characters is broken where a bracket allows it (the width Python's formatters use).
const WIDTH: usize = 88;
const INDENT: usize = 4;
/// Deeper brackets than this are refused (the layout walks one call per level).
const MAX_DEPTH: usize = 60;

const KEYWORDS: &[&str] = &[
    "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in",
    "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];

const OPERATORS: &[&str] = &[
    "**=", "//=", ">>=", "<<=", "!=", "==", "<=", ">=", "->", ":=", "**", "//", "<<", ">>", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "@=", "+", "-", "*", "/", "%", "@",
    "&", "|", "^", "~", "<", ">", "=", "(", ")", "[", "]", "{", "}", ",", ":", ";", ".",
];

/// Why the script was left as it was, and on which line.
#[derive(Debug, PartialEq, Eq)]
pub struct Refused {
    pub line: usize,
    pub why: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Name,
    Number,
    Text,
    Op,
    Comment,
}

#[derive(Clone, Debug)]
struct Tok {
    kind: Kind,
    text: String,
    line: usize,
    /// Space stood before it on its line.
    gap: bool,
    /// It was the first on its line.
    first: bool,
    /// The line above ended with a backslash.
    joined: bool,
    /// Brackets open around it (a bracket itself counts as outside).
    depth: usize,
}

impl Tok {
    fn is(&self, s: &str) -> bool {
        self.kind == Kind::Op && self.text == s
    }
    fn opens(&self) -> bool {
        self.is("(") || self.is("[") || self.is("{")
    }
    fn closes(&self) -> bool {
        self.is(")") || self.is("]") || self.is("}")
    }
    fn keyword(&self) -> bool {
        self.kind == Kind::Name && KEYWORDS.contains(&self.text.as_str())
    }
}

enum Item {
    Blank,
    /// A line that is only a note, with the column it stood at.
    Note { col: usize, text: String },
    /// A statement: its column with tabs to the next 8th, and with a tab as 1 (Python wants both to agree).
    Code { col: (usize, usize), toks: Vec<Tok> },
}

fn refused<T>(line: usize, why: impl Into<String>) -> Result<T, Refused> {
    Err(Refused { line, why: why.into() })
}

/// The bytes of the quoted text starting at `s` (which starts with its quote mark), or `None` when it is not closed.
/// In an f-string, a `{...}` part may hold quoted text of its own, also with the same quote mark.
fn quoted(s: &str, formatted: bool, level: usize) -> Option<usize> {
    let b = s.as_bytes();
    let q = *b.first()?;
    let triple = b.len() >= 3 && b[1] == q && b[2] == q;
    let mut i = if triple { 3 } else { 1 };
    let mut braces = 0usize;
    while i < b.len() {
        let c = b[i];
        if c == b'\\' {
            i += if b.get(i + 1) == Some(&b'\r') && b.get(i + 2) == Some(&b'\n') { 3 } else { 2 };
            continue;
        }
        if braces == 0 {
            if c == q && (!triple || (b.get(i + 1) == Some(&q) && b.get(i + 2) == Some(&q))) {
                return Some(i + if triple { 3 } else { 1 });
            }
            if c == b'\n' && !triple {
                return None;
            }
            if formatted && c == b'{' {
                if b.get(i + 1) == Some(&b'{') {
                    i += 1;
                } else {
                    braces = 1;
                }
            }
        } else {
            match c {
                b'{' | b'(' | b'[' => braces += 1,
                b'}' | b')' | b']' => braces -= 1,
                b'"' | b'\'' if level < MAX_DEPTH => {
                    let prefix = s.get(..i)?.bytes().rev().take_while(|p| p.is_ascii_alphabetic());
                    let inner = prefix.into_iter().any(|p| p.eq_ignore_ascii_case(&b'f'));
                    i += quoted(s.get(i..)?, inner, level + 1)?;
                    continue;
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}

fn number(s: &str) -> usize {
    let b = s.as_bytes();
    let hex = s.starts_with("0x") || s.starts_with("0X");
    let mut i = 1;
    while i < b.len() {
        let c = b[i];
        let sign = (c == b'+' || c == b'-') && !hex && matches!(b[i - 1], b'e' | b'E');
        if !(c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || sign) {
            break;
        }
        i += 1;
    }
    i
}

/// Cuts the script into its lines of code (brackets and backslashes join them), notes and empty lines.
fn cut(text: &str) -> Result<Vec<Item>, Refused> {
    let mut items: Vec<Item> = Vec::new();
    let mut toks: Vec<Tok> = Vec::new();
    let mut open: Vec<(u8, usize)> = Vec::new();
    let (mut col, mut col_alt) = (0usize, 0usize);
    let (mut start_col, mut first, mut gap, mut joined, mut line) = ((0, 0), true, false, false, 1usize);
    let mut i = 0;
    while let Some(c) = text.get(i..).and_then(|r| r.chars().next()) {
        let rest = &text[i..];
        if c == ' ' || c == '\t' || c == '\x0c' || c == '\r' || c == '\u{feff}' {
            if first {
                match c {
                    ' ' => (col, col_alt) = (col + 1, col_alt + 1),
                    '\t' => (col, col_alt) = ((col / 8 + 1) * 8, col_alt + 1),
                    _ => {}
                }
            }
            gap = true;
            i += c.len_utf8();
            continue;
        }
        if c == '\n' {
            if toks.is_empty() {
                if first {
                    items.push(Item::Blank);
                }
            } else if open.is_empty() && !joined {
                items.push(Item::Code { col: start_col, toks: std::mem::take(&mut toks) });
            }
            (col, col_alt, first, gap) = (0, 0, true, false);
            line += 1;
            i += 1;
            continue;
        }
        if c == '\\' {
            let after = rest[1..].trim_start_matches('\r');
            if !after.starts_with('\n') {
                return refused(line, "there is a \\ in the middle of the line");
            }
            if toks.is_empty() {
                return refused(line, "a line with nothing but \\ cannot be laid out");
            }
            joined = true;
            i = text.len() - after.len() + 1;
            (col, col_alt, first, gap) = (0, 0, true, false);
            line += 1;
            continue;
        }
        let word = |c: char| c.is_alphanumeric() || c == '_';
        let (kind, len) = if c == '#' {
            (Kind::Comment, rest.find('\n').unwrap_or(rest.len()))
        } else if c.is_ascii_digit() || (c == '.' && rest[1..].starts_with(|d: char| d.is_ascii_digit())) {
            (Kind::Number, number(rest))
        } else if word(c) || c == '"' || c == '\'' {
            let name = rest.find(|c: char| !word(c)).unwrap_or(rest.len());
            let prefix = rest[..name].to_ascii_lowercase();
            let quote = rest[name..].starts_with(['"', '\'']);
            if quote && matches!(prefix.as_str(), "" | "r" | "u" | "b" | "f" | "br" | "rb" | "fr" | "rf") {
                let Some(n) = quoted(&rest[name..], prefix.contains('f'), 0) else {
                    return refused(line, "a quote mark is not closed");
                };
                (Kind::Text, name + n)
            } else {
                (Kind::Name, name.max(c.len_utf8()))
            }
        } else if rest.starts_with("...") {
            (Kind::Name, 3)
        } else if let Some(op) = OPERATORS.iter().find(|op| rest.starts_with(**op)) {
            (Kind::Op, op.len())
        } else {
            return refused(line, format!("Tidy can't lay out the {c} there"));
        };
        let piece = if kind == Kind::Text { rest[..len].to_string() } else { rest[..len].trim_end().to_string() };
        if kind == Kind::Comment && toks.is_empty() {
            items.push(Item::Note { col, text: piece });
            first = false;
            i += len;
            continue;
        }
        if toks.is_empty() {
            start_col = (col, col_alt);
        }
        let mut t = Tok { kind, text: piece, line, gap, first: first && !toks.is_empty(), joined, depth: open.len() };
        if t.opens() {
            open.push((t.text.as_bytes()[0], line));
            if open.len() > MAX_DEPTH {
                return refused(line, format!("the brackets are more than {MAX_DEPTH} deep"));
            }
        } else if t.closes() {
            let want = match t.text.as_str() {
                ")" => b'(',
                "]" => b'[',
                _ => b'{',
            };
            if open.pop().map(|o| o.0) != Some(want) {
                return refused(line, format!("the {} has no opening bracket", t.text));
            }
            t.depth = open.len();
        }
        line += t.text.matches('\n').count();
        toks.push(t);
        (first, gap, joined) = (false, false, false);
        i += len;
    }
    if let Some((b, at)) = open.pop() {
        return refused(at, format!("the {} is not closed", b as char));
    }
    if !toks.is_empty() {
        items.push(Item::Code { col: start_col, toks });
    }
    Ok(items)
}

/// The block depth of every line of code and note (`None` for an empty line), from the columns as Python reads them.
fn depths(items: &[Item]) -> Result<Vec<Option<usize>>, Refused> {
    let mut out: Vec<Option<usize>> = vec![None; items.len()];
    let mut stack: Vec<(usize, usize)> = vec![(0, 0)];
    let mut opened: Option<usize> = None; // the line that ended with ':'
    let mut notes: Vec<usize> = Vec::new();
    for (i, item) in items.iter().enumerate() {
        match item {
            Item::Blank => {}
            Item::Note { .. } => notes.push(i),
            Item::Code { col, toks } => {
                let at = toks.first().map_or(0, |t| t.line);
                let before = stack.clone();
                let top = *before.last().unwrap_or(&(0, 0));
                let mixed = "the indentation mixes tabs and spaces";
                if let Some(head) = opened.take() {
                    if col.0 <= top.0 && col.1 <= top.1 {
                        return refused(at, format!("it should be indented, because line {head} ends with :"));
                    }
                    if col.0 <= top.0 || col.1 <= top.1 {
                        return refused(at, mixed);
                    }
                    stack.push(*col);
                } else if *col != top {
                    if col.0 > top.0 && col.1 > top.1 {
                        return refused(at, "it is indented more than the line above, which does not end with :");
                    }
                    while stack.last().is_some_and(|l| col.0 < l.0) {
                        stack.pop();
                    }
                    match stack.last() {
                        Some(l) if l == col => {}
                        Some(l) if l.0 == col.0 => return refused(at, mixed),
                        _ => return refused(at, "its indentation matches no line above"),
                    }
                }
                let depth = stack.len() - 1;
                out[i] = Some(depth);
                // a note goes with the block whose column it stands at, else with the code under it
                for n in notes.drain(..) {
                    let Some(Item::Note { col: c, .. }) = items.get(n) else { continue };
                    out[n] = Some(if *c == 0 {
                        0
                    } else if *c == col.0 {
                        depth
                    } else {
                        before.iter().position(|l| l.0 == *c).unwrap_or(depth)
                    });
                }
                let last = toks.iter().rev().find(|t| t.kind != Kind::Comment);
                if let Some(t) = last.filter(|t| t.is(":") && t.depth == 0) {
                    opened = Some(t.line);
                }
            }
        }
    }
    if let Some(head) = opened {
        return refused(head, "it ends with :, but nothing is indented under it");
    }
    for n in notes {
        let Some(Item::Note { col, .. }) = items.get(n) else { continue };
        out[n] = Some(stack.iter().rposition(|l| l.0 <= *col).unwrap_or(0));
    }
    Ok(out)
}

/// `*x`, `**kw`, `-1`: the sign belongs to what follows it.
fn unary(toks: &[Tok], i: usize) -> bool {
    let t = &toks[i];
    if !["+", "-", "~", "*", "**"].iter().any(|s| t.is(s)) {
        return false;
    }
    match i.checked_sub(1).and_then(|p| toks.get(p)) {
        None => true,
        Some(p) => (p.kind == Kind::Op && !p.closes()) || p.keyword(),
    }
}

/// An `=` that names an argument or gives a default (`f(a=1)`, `lambda x=0: x`), which takes no spaces. With a type before
/// it (`a: int = 1`) it does.
fn argument_equals(toks: &[Tok], i: usize) -> bool {
    let depth = toks[i].depth;
    let (mut colon, mut lambda) = (false, false);
    for t in toks[..i].iter().rev() {
        if t.depth < depth || (t.depth == depth && (t.is(",") || t.is(";"))) {
            break;
        }
        if t.depth == depth {
            colon |= t.is(":");
            lambda |= t.kind == Kind::Name && t.text == "lambda" && !colon;
        }
    }
    lambda || (depth > 0 && !colon)
}

/// Whether a space goes before `toks[i]`; `open` is the bracket it is directly inside.
fn space(toks: &[Tok], i: usize, open: Option<&str>) -> bool {
    let (a, b) = (&toks[i - 1], &toks[i]);
    if a.opens() || b.closes() || b.is(",") || b.is(";") {
        return false;
    }
    if a.is(",") || a.is(";") {
        return true;
    }
    if a.is(".") {
        return b.keyword();
    }
    if b.is(".") {
        return a.keyword() || (a.kind == Kind::Number && b.gap);
    }
    // in a slice the spaces round ':' stay as typed
    let slice = open == Some("[");
    if b.is(":") {
        return slice && b.gap;
    }
    if a.is(":") {
        return !slice || b.gap;
    }
    if b.is("=") {
        return !argument_equals(toks, i);
    }
    if a.is("=") {
        return !argument_equals(toks, i - 1);
    }
    if unary(toks, i - 1) || (a.is("@") && i == 1) {
        return false;
    }
    if (b.is("**") && !unary(toks, i)) || (a.is("**")) {
        return b.gap;
    }
    if (b.is("(") || b.is("[")) && (a.closes() || a.kind == Kind::Text || (a.kind == Kind::Name && !a.keyword())) {
        return false;
    }
    true
}

/// One line of code being laid out.
struct Layout<'a> {
    toks: &'a [Tok],
    spaced: Vec<bool>,
    out: Vec<String>,
}

impl Layout<'_> {
    fn text(&self, from: usize, to: usize) -> String {
        let mut s = String::new();
        for i in from..to {
            if i > from && self.spaced[i] {
                s.push(' ');
            }
            s.push_str(&self.toks[i].text);
        }
        s
    }

    fn line(&mut self, indent: usize, text: String) {
        self.out.push(format!("{}{text}", " ".repeat(indent)));
    }

    fn matching(&self, open: usize, to: usize) -> Option<usize> {
        let depth = self.toks[open].depth;
        (open + 1..to).find(|&j| self.toks[j].closes() && self.toks[j].depth == depth)
    }

    /// The places in `from..to`, at the depth of its first piece, where `at` says a new line may start.
    fn breaks(&self, from: usize, to: usize, at: impl Fn(&[Tok], usize) -> bool) -> Vec<usize> {
        let base = self.toks[from..to].iter().map(|t| t.depth).min().unwrap_or(0);
        if base == 0 {
            return Vec::new(); // outside brackets a new line would end the statement
        }
        (from + 1..to).filter(|&i| self.toks[i].depth == base && at(self.toks, i)).collect()
    }

    /// The `.name(` calls of `from..to` that are at its own depth.
    fn calls(&self, from: usize, to: usize, depth: usize) -> Vec<usize> {
        (from + 1..to)
            .filter(|&i| self.toks[i].depth == depth && self.toks[i].is(".") && self.toks.get(i + 1).is_some_and(|t| t.kind == Kind::Name) && self.toks.get(i + 2).is_some_and(|t| t.is("(")))
            .collect()
    }

    /// Writes `from..to` at `indent`, broken over several lines where it is too long and a bracket allows it.
    fn fit(&mut self, from: usize, to: usize, indent: usize) {
        let text = self.text(from, to);
        if indent + text.chars().count() <= WIDTH || text.contains('\n') {
            return self.line(indent, text);
        }
        // one item, call or condition per line
        let mut at = self.breaks(from, to, |t, i| t[i - 1].is(","));
        if at.is_empty() {
            let base = self.toks[from..to].iter().map(|t| t.depth).min().unwrap_or(0);
            let calls = self.calls(from, to, base);
            if base > 0 && calls.len() > 1 {
                at = calls[1..].to_vec();
            }
        }
        if at.is_empty() {
            at = self.breaks(from, to, |t, i| t[i].kind == Kind::Name && (t[i].text == "and" || t[i].text == "or"));
        }
        if !at.is_empty() {
            let mut start = from;
            for next in at.into_iter().chain([to]) {
                self.fit(start, next, indent);
                start = next;
            }
            return;
        }
        // inside one pair of brackets
        let mut best = None;
        let mut i = from;
        while i < to {
            if let Some(close) = self.toks[i].opens().then(|| self.matching(i, to)).flatten() {
                let (inner, head) = (close - i - 1, indent + self.text(from, i + 1).chars().count());
                let subscript = self.toks[i].is("[") && i > from && !self.spaced[i];
                if inner > 1 && !subscript && (head <= WIDTH || best.is_none()) {
                    best = Some((i, close));
                }
                i = close;
            }
            i += 1;
        }
        match best {
            Some((open, close)) => {
                self.line(indent, self.text(from, open + 1));
                self.fit(open + 1, close, indent + INDENT);
                self.fit(close, to, indent);
            }
            None => self.line(indent, text),
        }
    }

    /// A long `x = a.b().c()` or `return a.b().c()` is put in brackets, one call per line. True when it was.
    fn chain(&mut self, to: usize, indent: usize) -> Option<usize> {
        let toks = self.toks;
        let outer = |i: &usize| toks[*i].depth == 0;
        let start = match (0..to).filter(outer).filter(|&i| toks[i].is("=") || (toks[i].kind == Kind::Op && toks[i].text.ends_with('=') && !["==", "!=", "<=", ">=", ":="].contains(&toks[i].text.as_str()))).next_back() {
            Some(i) => i + 1,
            None if toks.first().is_some_and(|t| t.text == "return") => 1,
            None => return None,
        };
        let plain = (start..to).filter(outer).all(|i| !(toks[i].is(",") || toks[i].is(":") || toks[i].is(";") || ["lambda", "yield"].contains(&toks[i].text.as_str())));
        let calls = self.calls(start, to, 0);
        if !plain || calls.len() < 2 || indent + self.text(0, to).chars().count() <= WIDTH {
            return None;
        }
        self.line(indent, format!("{} (", self.text(0, start)));
        let mut from = start;
        for next in calls[1..].iter().copied().chain([to]) {
            // inside the added brackets every piece is one level deeper
            let mut inner: Vec<Tok> = toks[from..next].to_vec();
            inner.iter_mut().for_each(|t| t.depth += 1);
            let mut part = Layout { toks: &inner, spaced: self.spaced[from..next].to_vec(), out: Vec::new() };
            part.fit(0, inner.len(), indent + INDENT);
            self.out.append(&mut part.out);
            from = next;
        }
        self.line(indent, ")".to_string());
        Some(start)
    }
}

/// The lines of one statement at block `depth`, and where brackets were added (before the piece of that number).
fn lay(toks: &[Tok], depth: usize) -> (Vec<String>, Option<usize>) {
    let mut open: Vec<String> = Vec::new();
    let mut spaced = Vec::with_capacity(toks.len());
    for (i, t) in toks.iter().enumerate() {
        if t.closes() {
            open.pop();
        }
        // the piece after an opening bracket is inside it, so `open` is the bracket around the pair (a, b)
        let inside = if t.closes() { None } else { open.last().map(String::as_str) };
        spaced.push(i > 0 && t.kind != Kind::Comment && space(toks, i, inside));
        if t.opens() {
            open.push(t.text.clone());
        }
    }
    let base = depth * INDENT;
    let mut l = Layout { toks, spaced, out: Vec::new() };
    // the lines as the user broke them
    let mut starts: Vec<usize> = (0..toks.len()).filter(|&i| i == 0 || toks[i].first).collect();
    starts.push(toks.len());
    let single = starts.len() == 2;
    let mut brackets: Vec<usize> = Vec::new(); // for each open bracket, which line opened it
    let mut added = None;
    for (n, w) in starts.windows(2).enumerate() {
        let (from, to) = (w[0], w[1]);
        let leading = toks[from..to].iter().take_while(|t| t.closes()).count();
        let mut lines: Vec<usize> = brackets[..brackets.len().saturating_sub(leading)].to_vec();
        lines.dedup();
        let indent = base + INDENT * if n == 0 { 0 } else if toks[from].joined && brackets.is_empty() { 1 } else { lines.len() };
        if n > 0 && toks[from].joined {
            if let Some(last) = l.out.last_mut() {
                last.push_str(" \\");
            }
        }
        let note = (toks[to - 1].kind == Kind::Comment).then(|| toks[to - 1].text.clone());
        let end = to - usize::from(note.is_some());
        if end > from {
            added = if single { l.chain(end, indent) } else { None };
            if added.is_none() {
                l.fit(from, end, indent);
            }
        }
        match (note, l.out.last_mut()) {
            (Some(note), Some(last)) if end > from => {
                last.push_str("  ");
                last.push_str(&note);
            }
            (Some(note), _) => l.line(indent, note),
            _ => {}
        }
        for t in &toks[from..to] {
            if t.opens() {
                brackets.push(n);
            } else if t.closes() {
                brackets.pop();
            }
        }
    }
    (l.out, added)
}

/// What a script says, apart from its spaces: every line's block, and its pieces. `added[i]` puts the brackets of a
/// broken method chain into statement `i`.
fn meaning(items: &[Item], depths: &[Option<usize>], added: &[Option<usize>]) -> Vec<(Option<usize>, Vec<String>)> {
    items
        .iter()
        .enumerate()
        .filter_map(|(i, item)| match item {
            Item::Blank => None,
            Item::Note { text, .. } => Some((None, vec![text.clone()])),
            Item::Code { toks, .. } => {
                let mut words: Vec<String> = toks.iter().filter(|t| t.kind != Kind::Comment).map(|t| t.text.clone()).collect();
                if let Some(at) = added.get(i).copied().flatten() {
                    words.insert(at.min(words.len()), "(".to_string());
                    words.push(")".to_string());
                }
                words.extend(toks.iter().filter(|t| t.kind == Kind::Comment).map(|t| t.text.clone()));
                Some((depths.get(i).copied().flatten(), words))
            }
        })
        .collect()
}

/// The script tidied, or the line that stopped it.
pub fn tidy(text: &str) -> Result<String, Refused> {
    let mut out = pass(&text.replace("\r\n", "\n"))?;
    // a broken line can move where the lines under it line up, so lay it out until nothing moves: a second press does nothing
    for _ in 0..4 {
        match pass(&out) {
            Ok(again) if again != out => out = again,
            _ => break,
        }
    }
    Ok(out)
}

/// One layout of the script, checked against what it was given.
fn pass(text: &str) -> Result<String, Refused> {
    let items = cut(text)?;
    let depth = depths(&items)?;
    let mut out: Vec<String> = Vec::new();
    let mut added: Vec<Option<usize>> = vec![None; items.len()];
    for (i, item) in items.iter().enumerate() {
        match item {
            Item::Blank => {
                if out.last().is_some_and(|l| !l.is_empty()) {
                    out.push(String::new());
                }
            }
            Item::Note { text, .. } => out.push(format!("{}{text}", " ".repeat(INDENT * depth[i].unwrap_or(0)))),
            Item::Code { toks, .. } => {
                let (lines, brackets) = lay(toks, depth[i].unwrap_or(0));
                added[i] = brackets;
                out.extend(lines);
            }
        }
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    if out.is_empty() {
        return Ok(String::new());
    }
    let out = format!("{}\n", out.join("\n"));
    let unsafe_layout = || Refused { line: 1, why: "its layout could not be changed safely".to_string() };
    let again = cut(&out).map_err(|_| unsafe_layout())?;
    let again_depth = depths(&again).map_err(|_| unsafe_layout())?;
    if meaning(&again, &again_depth, &[]) != meaning(&items, &depth, &added) {
        return Err(unsafe_layout());
    }
    Ok(out)
}
