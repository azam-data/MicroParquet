//! The SQL editor's Tidy / Format button: each main part of a query (SELECT, FROM, WHERE ...) on its own line, long lists
//! and conditions split and indented, keywords and function names in capitals.
//!
//! Only spaces, line breaks and the case of keywords and function names change. Quoted text, quoted names and notes are copied as they are, a
//! note's line always ends before the code that follows it, and a word that may be a name (after AS, beside a dot) keeps its
//! case, because names are case-sensitive in the data engine. The result is read again at the end and refused if anything
//! else differs.
//!
//! `cut` makes the pieces (as the engine's own SQL reader does), `mark` finds the keywords and the main parts, `build` nests
//! brackets and CASE ... END, and `Writer` lays it all out.

use anyhow::{bail, Result};

/// A part that would go past this many characters is split over several lines.
const WIDTH: usize = 80;
const INDENT: usize = 4;
/// Deeper brackets than this are refused (a layout that deep is of no use, and the walk is one call per level).
const MAX_DEPTH: usize = 60;

pub fn tidy(text: &str) -> Result<String> {
    if text.trim().is_empty() {
        return Ok(text.to_string());
    }
    let mut toks = cut(text)?;
    mark(&mut toks)?;
    let end = toks.len() - 1;
    let mut at = 0;
    let nodes = build(&toks, &mut at, end);
    let mut w = Writer { toks: &toks, out: String::new(), at_start: true, indent: 0, must_break: false, last: None };
    w.query(&nodes, 0);
    if !toks[end].before.is_empty() {
        w.fresh_before(end, 0);
        w.put(end, 0);
    }
    let out = format!("{}\n", w.out.trim());
    if !same_query(&toks, &out) {
        bail!("Tidy left the query as it was, because its layout could not be changed safely.");
    }
    Ok(out)
}

// ------------------------------------------------------------------------------------------------ pieces

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Word,
    Quoted,
    Number,
    Symbol,
    End,
}

/// What a keyword does for the layout. `None` on a piece means "not a keyword": it is copied as typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    /// Written in capitals, no line of its own.
    Keyword,
    /// The first word of a main part.
    Clause(Clause),
    /// The first word of LEFT JOIN, INNER JOIN, JOIN ...
    Join,
    On,
    AndOr,
    /// PARTITION BY or ORDER BY inside a function's brackets.
    Split,
    Case,
    When,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clause {
    With,
    /// SELECT, GROUP BY, ORDER BY: a list.
    List,
    From,
    /// WHERE, HAVING.
    Condition,
    /// LIMIT, UNION ALL ...
    Other,
}

#[derive(Clone, Debug, PartialEq)]
struct Note {
    text: String,
    /// A `--` note, which runs to the end of its line.
    line: bool,
}

#[derive(Clone, Debug)]
struct Piece {
    text: String,
    kind: Kind,
    /// Space (or a note) stood before it.
    gap: bool,
    /// An empty line stood before it.
    blank: bool,
    /// Notes on lines of their own above it, and notes after it on its line.
    before: Vec<Note>,
    after: Vec<Note>,
    role: Option<Role>,
}

impl Piece {
    fn is(&self, symbol: &str) -> bool {
        self.kind == Kind::Symbol && self.text == symbol
    }
    fn word(&self) -> String {
        if self.kind == Kind::Word { self.text.to_ascii_uppercase() } else { String::new() }
    }
    fn opens(&self) -> bool {
        self.is("(") || self.is("[")
    }
    fn closes(&self) -> bool {
        self.is(")") || self.is("]")
    }
    fn compares(&self) -> bool {
        self.kind == Kind::Symbol && matches!(self.text.as_str(), "=" | "==" | "<" | ">" | "<=" | ">=" | "<>" | "!=")
    }
}

const OPERATORS: &[&str] = &["<=>", "->>", "#>>", "||/", "!~~*", "!~~", "!~*", "~~*", "::", ":=", "<=", ">=", "<>", "!=", "==", "=>", "||", "|/", "->", "#>", "#-", "&&", "<<", ">>", "<@", "@>", "@?", "//", "!!", "!~", "~~", "~*", "^@"];

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '@' || c == '#' || (!c.is_ascii() && !c.is_whitespace())
}

/// Cuts the query into pieces and hangs every note on the piece it belongs to. The last piece is always `Kind::End`.
fn cut(text: &str) -> Result<Vec<Piece>> {
    let line_of = |at: usize| text[..at].matches('\n').count() + 1;
    let mut out: Vec<Piece> = Vec::new();
    let (mut i, mut gap, mut breaks, mut blank) = (0, false, 0, false);
    let mut before: Vec<Note> = Vec::new();
    while let Some(c) = text[i..].chars().next() {
        let rest = &text[i..];
        if c.is_whitespace() {
            breaks += usize::from(c == '\n');
            blank |= breaks > 1 && before.is_empty();
            gap = true;
            i += c.len_utf8();
            continue;
        }
        if rest.starts_with("--") || rest.starts_with("/*") {
            let line = rest.starts_with("--");
            let end = if line { rest.find('\n').unwrap_or(rest.len()) } else { block_note(rest).ok_or_else(|| anyhow::anyhow!("Tidy left the query as it was: the /* note on line {} is not closed with */.", line_of(i)))? };
            let raw = &rest[..end];
            let note = Note { text: if line { raw.trim_end() } else { raw }.to_string(), line };
            match out.last_mut() {
                Some(p) if breaks == 0 && before.is_empty() => p.after.push(note),
                _ => before.push(note),
            }
            if !before.is_empty() {
                breaks = 0;
            }
            gap = true;
            i += end;
            continue;
        }
        let (len, kind) = match c {
            '\'' | '"' | '`' => {
                // E'...' knows the backslash; R'''...''' has rules of its own.
                let prefix = if gap { String::new() } else { out.last().map(Piece::word).unwrap_or_default() };
                if prefix == "R" && (rest.starts_with("'''") || rest.starts_with("\"\"\"")) {
                    bail!("Tidy left the query as it was: it can't lay out the r{} text on line {}.", &rest[..3], line_of(i));
                }
                let n = quoted(rest, c, prefix == "E").ok_or_else(|| anyhow::anyhow!("Tidy left the query as it was: the quote mark {c} on line {} is not closed.", line_of(i)))?;
                (n, Kind::Quoted)
            }
            '$' => bail!("Tidy left the query as it was: it can't lay out the $ on line {}.", line_of(i)),
            _ if c.is_ascii_digit() || (c == '.' && rest[1..].starts_with(|d: char| d.is_ascii_digit())) => (number(rest), Kind::Number),
            _ if word_char(c) && !rest.starts_with("#>") && !rest.starts_with("#-") && !rest.starts_with("@>") && !rest.starts_with("@?") => (rest.find(|d| !word_char(d)).unwrap_or(rest.len()), Kind::Word),
            _ => (OPERATORS.iter().find(|o| rest.starts_with(**o)).map_or(c.len_utf8(), |o| o.len()), Kind::Symbol),
        };
        out.push(Piece { text: rest[..len].to_string(), kind, gap, blank, before: std::mem::take(&mut before), after: Vec::new(), role: None });
        (gap, breaks, blank) = (false, 0, false);
        i += len;
    }
    out.push(Piece { text: String::new(), kind: Kind::End, gap: true, blank, before, after: Vec::new(), role: None });
    Ok(out)
}

/// The length of a `/* */` note; one inside another is counted, as the engine does.
fn block_note(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let (mut depth, mut i) = (0, 0);
    while i + 1 < b.len() {
        match &b[i..i + 2] {
            b"/*" => (depth, i) = (depth + 1, i + 2),
            b"*/" => {
                (depth, i) = (depth - 1, i + 2);
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => i += 1,
        }
    }
    None
}

/// The length of a quoted piece; the quote mark doubled inside is part of it.
fn quoted(s: &str, q: char, backslash: bool) -> Option<usize> {
    let mut it = s.char_indices().skip(1).peekable();
    while let Some((i, c)) = it.next() {
        if backslash && c == '\\' {
            it.next();
        } else if c == q {
            match it.peek() {
                Some((_, d)) if *d == q => {
                    it.next();
                }
                _ => return Some(i + c.len_utf8()),
            }
        }
    }
    None
}

/// The length of a number: digits, one dot, digits, and an exponent when digits follow it.
fn number(s: &str) -> usize {
    let digits = |from: usize| from + s[from..].bytes().take_while(u8::is_ascii_digit).count();
    let mut end = digits(0);
    if s[end..].starts_with('.') {
        end = digits(end + 1);
    }
    if s[end..].starts_with(['e', 'E']) {
        let sign = end + 1 + usize::from(s[end + 1..].starts_with(['+', '-']));
        if digits(sign) > sign {
            end = digits(sign);
        }
    }
    end
}

/// Whether `out` holds the same pieces and notes, in the same order, as the marked query.
fn same_query(toks: &[Piece], out: &str) -> bool {
    let notes = |ps: &[Piece]| ps.iter().flat_map(|p| p.before.iter().chain(&p.after).cloned().collect::<Vec<_>>()).collect::<Vec<_>>();
    match cut(out) {
        Ok(now) => now.len() == toks.len() && now.iter().zip(toks).all(|(a, b)| a.kind == b.kind && a.text == b.text) && notes(&now) == notes(toks),
        Err(_) => false,
    }
}

// ------------------------------------------------------------------------------------------------ keywords

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Start,
    With,
    Select,
    From,
    Order,
    Other,
}

/// One open bracket or CASE (or the query itself).
struct Frame {
    case: bool,
    query: bool,
    section: Section,
    /// BETWEENs still waiting for their AND.
    between: usize,
}

impl Frame {
    fn new(case: bool, query: bool) -> Self {
        Frame { case, query, section: Section::Start, between: 0 }
    }
}

/// True when the pieces up to `i` end a value, so that the next word can be a keyword that needs one before it.
fn ends_value(t: &[Piece], i: Option<usize>) -> bool {
    let Some(i) = i else { return false };
    let p = &t[i];
    match p.kind {
        Kind::Quoted | Kind::Number => true,
        Kind::Word => p.role.is_none() || matches!(p.word().as_str(), "END" | "NULL" | "ASC" | "DESC"),
        // SELECT * and a.* are values, a * b goes on.
        Kind::Symbol if p.text == "*" => i == 0 || t[i - 1].is(".") || !ends_value(t, Some(i - 1)),
        Kind::Symbol => p.closes() || p.text.starts_with('?'),
        Kind::End => false,
    }
}

/// Finds the keywords, writes them in capitals and says what each does for the layout.
fn mark(t: &mut [Piece]) -> Result<()> {
    let not_closed = |what: &str| anyhow::anyhow!("Tidy left the query as it was: {what}.");
    let mut frames = vec![Frame::new(false, true)];
    for i in 0..t.len() {
        let depth = frames.len();
        let Some(f) = frames.last_mut() else { break };
        if t[i].opens() {
            if depth > MAX_DEPTH {
                bail!("Tidy left the query as it was: its brackets are more than {MAX_DEPTH} deep.");
            }
            frames.push(Frame::new(false, starts_query(t, i + 1)));
            continue;
        }
        if t[i].closes() || t[i].is(";") || t[i].kind == Kind::End {
            if f.case {
                return Err(not_closed("a CASE has no END"));
            }
            if t[i].closes() {
                if depth == 1 {
                    return Err(not_closed("a closing bracket has no opening bracket"));
                }
                let open = t[..i].iter().enumerate().rev().scan(0i32, |d, (j, p)| {
                    *d += i32::from(p.closes()) - i32::from(p.opens());
                    Some((*d, j))
                }).find(|(d, _)| *d < 0).map(|(_, j)| j);
                if open.map_or(true, |j| t[j].is("(") != t[i].is(")")) {
                    return Err(not_closed("a bracket is closed with the wrong kind of bracket"));
                }
                frames.pop();
            } else if depth > 1 {
                return Err(not_closed("a bracket is not closed"));
            } else {
                *f = Frame::new(false, true);
            }
            continue;
        }
        if t[i].kind != Kind::Word || t[i].role.is_some() {
            continue;
        }
        let word = t[i].word();
        let next = |n: usize| t.get(i + n).map(Piece::word).unwrap_or_default();
        let next_is = |s: &str| t.get(i + 1).is_some_and(|p| p.is(s));
        // A word beside a dot is part of a name.
        if next_is(".") || (i > 0 && t[i - 1].is(".")) {
            continue;
        }
        let start = f.query && matches!(f.section, Section::Start | Section::With);
        if i > 0 && t[i - 1].role.is_some() && t[i - 1].word() == "AS" && !(start && word == "SELECT") {
            continue;
        }
        let value = ends_value(t, i.checked_sub(1));
        let part = f.query && value && !matches!(f.section, Section::With);
        // How many pieces, this one included, are keywords, and what the first is.
        let found: Option<(usize, Role)> = match word.as_str() {
            "SELECT" if start && (f.section == Section::Start || t[i - 1].closes()) => {
                f.section = Section::Select;
                Some((1 + usize::from(next(1) == "DISTINCT" && !t.get(i + 2).map_or(true, |p| p.is(",") || p.is("."))), Role::Clause(Clause::List)))
            }
            "WITH" if start && f.section == Section::Start && !value => {
                f.section = Section::With;
                Some((1 + usize::from(next(1) == "RECURSIVE" && t.get(i + 2).is_some_and(|p| p.kind == Kind::Word && p.word() != "AS")), Role::Clause(Clause::With)))
            }
            "FROM" if part && f.section == Section::Select && !(i > 1 && t[i - 1].word() == "DISTINCT" && t[i - 1].role.is_some()) => {
                f.section = Section::From;
                Some((1, Role::Clause(Clause::From)))
            }
            "WHERE" if part && matches!(f.section, Section::Select | Section::From) => {
                f.section = Section::Other;
                Some((1, Role::Clause(Clause::Condition)))
            }
            "HAVING" if part && f.section != Section::Start => {
                f.section = Section::Other;
                Some((1, Role::Clause(Clause::Condition)))
            }
            "GROUP" if part && next(1) == "BY" => {
                f.section = Section::Other;
                Some((2, Role::Clause(Clause::List)))
            }
            "ORDER" if part && next(1) == "BY" => {
                f.section = Section::Order;
                Some((2, Role::Clause(Clause::List)))
            }
            "ORDER" | "PARTITION" if depth > 1 && !f.query && !f.case && next(1) == "BY" && (value || t[i - 1].opens()) => {
                f.section = if word == "ORDER" { Section::Order } else { Section::Other };
                Some((2, Role::Split))
            }
            "LIMIT" if part && t.get(i + 1).is_some_and(|p| p.kind == Kind::Number || p.is("?") || p.word() == "ALL") => {
                f.section = Section::Other;
                Some((1, Role::Clause(Clause::Other)))
            }
            "OFFSET" if part && t.get(i + 1).is_some_and(|p| p.kind == Kind::Number || p.is("?")) => {
                let with_limit = i > 1 && t[i - 2].word() == "LIMIT" && t[i - 2].role.is_some();
                f.section = Section::Other;
                Some((1, if with_limit { Role::Keyword } else { Role::Clause(Clause::Other) }))
            }
            "UNION" | "INTERSECT" | "EXCEPT" if part => {
                let mut n = 1;
                while matches!(next(n).as_str(), "ALL" | "DISTINCT" | "BY" | "NAME") {
                    n += 1;
                }
                let query = matches!(next(n).as_str(), "SELECT" | "WITH" | "VALUES") || (t.get(i + n).is_some_and(|p| p.is("(")) && starts_query(t, i + n + 1));
                if query {
                    f.section = Section::Start;
                }
                query.then_some((n, Role::Clause(Clause::Other)))
            }
            "LEFT" | "RIGHT" | "FULL" | "INNER" | "CROSS" | "NATURAL" | "JOIN" if f.section == Section::From && value => {
                let mut n = 0;
                while matches!(next(n).as_str(), "LEFT" | "RIGHT" | "FULL" | "INNER" | "CROSS" | "NATURAL" | "OUTER" | "SEMI" | "ANTI") {
                    n += 1;
                }
                (next(n) == "JOIN").then_some((n + 1, Role::Join))
            }
            "ON" if value && f.section == Section::From => Some((1, Role::On)),
            "USING" if value && f.section == Section::From && next_is("(") => Some((1, Role::Keyword)),
            "BETWEEN" if value => {
                f.between += 1;
                Some((1, Role::Keyword))
            }
            "AND" if value && f.between > 0 => {
                f.between -= 1;
                Some((1, Role::Keyword))
            }
            "AND" | "OR" if value => Some((1, Role::AndOr)),
            "AS" | "IS" | "LIKE" | "ILIKE" if value => Some((1, Role::Keyword)),
            "IN" if value && next_is("(") => Some((1, Role::Keyword)),
            "NOT" if t.get(i + 1).is_some_and(|p| matches!(p.kind, Kind::Word | Kind::Quoted | Kind::Number) || p.opens()) => Some((1, Role::Keyword)),
            "NULL" if !value => Some((1, Role::Keyword)),
            "DISTINCT" if i > 0 && t[i - 1].is("(") && t.get(i + 1).is_some_and(|p| matches!(p.kind, Kind::Word | Kind::Quoted)) => Some((1, Role::Keyword)),
            "ASC" | "DESC" if value && f.section == Section::Order => Some((1, Role::Keyword)),
            "OVER" if next_is("(") && i > 0 && t[i - 1].is(")") => Some((1, Role::Keyword)),
            "CASE" if !value && t.get(i + 1).is_some_and(|p| matches!(p.kind, Kind::Word | Kind::Quoted | Kind::Number) || p.opens() || p.is("-")) => Some((1, Role::Case)),
            "WHEN" if f.case && (value || t[i - 1].word() == "CASE") => Some((1, Role::When)),
            "THEN" if f.case && value => Some((1, Role::Keyword)),
            "ELSE" if f.case && value => Some((1, Role::When)),
            "END" if f.case && value => Some((1, Role::Keyword)),
            _ => None,
        };
        let Some((n, role)) = found else {
            // The word before a bracket is a function (the engine reads those in any case). Not one: a table's new name with
            // its columns, and a file reader (read_csv ...), whose name the engine takes in small letters only.
            let named = f.query && matches!(f.section, Section::Start | Section::With);
            if next_is("(") && !value && !named && !word.starts_with("READ_") && !(i > 0 && t[i - 1].is("::")) {
                t[i].text.make_ascii_uppercase();
            }
            continue;
        };
        for (k, p) in t[i..].iter_mut().take(n).enumerate() {
            p.role = Some(if k == 0 { role } else { Role::Keyword });
            p.text.make_ascii_uppercase();
        }
        if role == Role::Case {
            if depth > MAX_DEPTH {
                bail!("Tidy left the query as it was: its CASEs are more than {MAX_DEPTH} deep.");
            }
            frames.push(Frame::new(true, false));
        } else if word == "END" {
            frames.pop();
        }
    }
    Ok(())
}

/// Whether the pieces from `i` begin a query inside brackets.
fn starts_query(t: &[Piece], i: usize) -> bool {
    let next = t.get(i + 1);
    match t.get(i).map(Piece::word).as_deref() {
        Some("SELECT") => next.is_some_and(|n| !n.closes() && !n.is(",") && !n.is(".")),
        Some("WITH") => next.is_some_and(|n| matches!(n.kind, Kind::Word | Kind::Quoted)),
        _ => false,
    }
}

// ------------------------------------------------------------------------------------------------ nesting

enum Node {
    One(usize),
    Group { open: usize, body: Vec<Node>, close: usize },
}

impl Node {
    fn first(&self) -> usize {
        match self {
            Node::One(i) | Node::Group { open: i, .. } => *i,
        }
    }
}

/// The pieces from `at` up to `end`, or up to the bracket or END that closes the group. `mark` has checked that they pair.
fn build(t: &[Piece], at: &mut usize, end: usize) -> Vec<Node> {
    let mut out = Vec::new();
    while *at < end {
        let i = *at;
        if t[i].closes() || (t[i].role.is_some() && t[i].word() == "END") {
            break;
        }
        *at += 1;
        if t[i].opens() || t[i].role == Some(Role::Case) {
            let body = build(t, at, end);
            out.push(Node::Group { open: i, body, close: *at });
            *at += 1;
        } else {
            out.push(Node::One(i));
        }
    }
    out
}

// ------------------------------------------------------------------------------------------------ layout

struct Writer<'a> {
    toks: &'a [Piece],
    out: String,
    /// Nothing but the indent is on the line yet.
    at_start: bool,
    /// The indent of the line being written.
    indent: usize,
    /// The line ends in a `--` note, so nothing may follow on it.
    must_break: bool,
    last: Option<usize>,
}

impl Writer<'_> {
    fn role(&self, n: &Node) -> Option<Role> {
        self.toks[n.first()].role
    }

    fn is(&self, n: &Node, symbol: &str) -> bool {
        matches!(n, Node::One(i) if self.toks[*i].is(symbol))
    }

    /// Whether a space goes between two pieces on one line. A space is only ever added where it can't join or part
    /// pieces, and taken out only beside a bracket or comma.
    fn space(&self, a: usize, b: usize) -> bool {
        let (p, n) = (&self.toks[a], &self.toks[b]);
        if !p.after.is_empty() {
            return true;
        }
        if p.opens() || n.closes() || n.is(",") || n.is(";") {
            return false;
        }
        let sign = |q: &Piece| q.is("+") || q.is("-");
        let value = |q: &Piece| q.kind != Kind::Symbol || q.opens() || q.closes();
        p.is(",") || p.role.is_some() || (n.role.is_some() && value(p)) || (p.is(")") && n.kind == Kind::Word) || (p.compares() && (value(n) || sign(n))) || (n.compares() && value(p)) || n.gap
    }

    /// Starts a new line (or sets the indent of one that has nothing on it yet).
    fn fresh(&mut self, indent: usize) {
        if self.at_start {
            self.out.truncate(self.out.len() - self.indent);
        } else {
            self.out.push('\n');
        }
        self.out.push_str(&" ".repeat(indent));
        (self.at_start, self.indent, self.must_break) = (true, indent, false);
    }

    /// A new line for piece `i`, with the empty line that stood before it.
    fn fresh_before(&mut self, i: usize, indent: usize) {
        self.fresh(indent);
        if self.toks[i].blank && self.last.is_some() {
            self.out.truncate(self.out.len() - indent);
            self.out.push('\n');
            self.out.push_str(&" ".repeat(indent));
        }
    }

    /// Writes one piece with its notes. `indent` is for a line that a note forces.
    fn put(&mut self, i: usize, indent: usize) {
        let toks = self.toks;
        let p = &toks[i];
        let indent = if self.at_start { self.indent } else { indent };
        for note in &p.before {
            self.fresh(indent);
            self.out.push_str(&note.text);
            (self.at_start, self.must_break) = (false, true);
        }
        if self.must_break {
            self.fresh(indent);
        } else if !self.at_start && self.last.is_some_and(|l| self.space(l, i)) {
            self.out.push(' ');
        }
        self.out.push_str(&p.text);
        (self.at_start, self.last) = (false, Some(i));
        for note in &p.after {
            self.out.push(' ');
            self.out.push_str(&note.text);
            self.must_break = note.line;
        }
    }

    /// The width of the nodes on one line; `None` when they can't be on one (a note inside, or a whole query).
    fn width(&self, nodes: &[Node]) -> Option<usize> {
        let mut ids = Vec::new();
        if !self.gather(nodes, &mut ids) {
            return None;
        }
        let t = self.toks;
        let note_inside = ids.windows(2).any(|w| !t[w[0]].after.is_empty() || !t[w[1]].before.is_empty());
        let text: usize = ids.iter().map(|i| t[*i].text.chars().count()).sum();
        let spaces = ids.windows(2).filter(|w| self.space(w[0], w[1])).count();
        (!note_inside).then_some(text + spaces)
    }

    /// The pieces of the nodes in order; false when a whole query is among them.
    fn gather(&self, nodes: &[Node], ids: &mut Vec<usize>) -> bool {
        nodes.iter().all(|n| match n {
            Node::One(i) => {
                ids.push(*i);
                true
            }
            Node::Group { open, body, close } => {
                ids.push(*open);
                let plain = !body.first().is_some_and(|b| self.is_query(b)) && self.gather(body, ids);
                ids.push(*close);
                plain
            }
        })
    }

    fn is_query(&self, first: &Node) -> bool {
        matches!(self.role(first), Some(Role::Clause(Clause::List | Clause::With)))
    }

    /// How many characters are on the line being written.
    fn used(&self) -> usize {
        self.out.chars().rev().take_while(|c| *c != '\n').count()
    }

    /// Whether the nodes fit on what is left of the line.
    fn fits(&self, nodes: &[Node]) -> bool {
        !self.must_break && self.width(nodes).is_some_and(|w| self.used() + usize::from(!self.at_start) + w <= WIDTH)
    }

    /// Cuts the nodes in front of each one that `at` picks.
    fn cut_before<'n>(&self, nodes: &'n [Node], at: impl Fn(&Self, &Node) -> bool) -> Vec<&'n [Node]> {
        let mut out = Vec::new();
        let mut from = 0;
        for k in 1..nodes.len() {
            if at(self, &nodes[k]) {
                out.push(&nodes[from..k]);
                from = k;
            }
        }
        if from < nodes.len() {
            out.push(&nodes[from..]);
        }
        out
    }

    /// The items of a list, each with the comma after it. A comma that a note keeps off its item's line goes in front of
    /// the next item.
    fn items<'n>(&self, nodes: &'n [Node]) -> Vec<&'n [Node]> {
        let leads = |k: usize| {
            let i = nodes[k].first();
            self.is(&nodes[k], ",") && (!self.toks[i].before.is_empty() || (i > 0 && self.toks[i - 1].after.last().is_some_and(|n| n.line)))
        };
        let mut out = Vec::new();
        let mut from = 0;
        for k in 1..nodes.len() {
            if leads(k) || (self.is(&nodes[k - 1], ",") && !leads(k - 1)) {
                out.push(&nodes[from..k]);
                from = k;
            }
        }
        if from < nodes.len() {
            out.push(&nodes[from..]);
        }
        out
    }

    /// Main parts, each on a line of its own.
    fn query(&mut self, nodes: &[Node], indent: usize) {
        let after_end = |w: &Self, n: &Node| w.toks[..n.first()].last().is_some_and(|p| p.is(";"));
        let parts = self.cut_before(nodes, |w, n| matches!(w.role(n), Some(Role::Clause(_))) || after_end(w, n));
        for (k, part) in parts.iter().enumerate() {
            let Some(first) = part.first() else { continue };
            if k > 0 {
                self.fresh_before(first.first(), indent);
            }
            // The first word and the keywords that go with it.
            let head = 1 + part.iter().skip(1).take_while(|n| matches!(n, Node::One(_)) && self.role(n) == Some(Role::Keyword) && !matches!(self.toks[n.first()].word().as_str(), "NOT" | "NULL")).count();
            let (head, body) = part.split_at(head);
            match self.role(first) {
                Some(Role::Clause(Clause::List)) => self.list(head, body, indent),
                Some(Role::Clause(Clause::Condition)) => self.condition(head, body, indent),
                Some(Role::Clause(Clause::From)) => {
                    let joins = self.cut_before(body, |w, n| w.role(n) == Some(Role::Join));
                    let Some((tables, joins)) = joins.split_first() else {
                        self.flow(head, indent);
                        continue;
                    };
                    self.list(head, tables, indent);
                    for j in joins {
                        self.fresh_before(j[0].first(), indent);
                        self.join(j, indent);
                    }
                }
                Some(Role::Clause(Clause::With)) => {
                    self.flow(head, indent);
                    for (k, item) in self.items(body).into_iter().enumerate() {
                        if k > 0 {
                            self.fresh_before(item[0].first(), indent);
                        }
                        self.flow(item, indent);
                    }
                }
                _ => self.flow(part, indent),
            }
        }
    }

    /// SELECT, GROUP BY, ORDER BY or FROM: on one line when it fits, else one item per line.
    fn list(&mut self, head: &[Node], body: &[Node], indent: usize) {
        self.flow(head, indent);
        let items = self.items(body);
        if items.len() < 2 || self.fits(body) {
            return self.flow(body, indent);
        }
        for item in items {
            self.fresh_before(item[0].first(), indent + INDENT);
            self.flow(item, indent + INDENT);
        }
    }

    /// WHERE, HAVING or ON: on one line when it fits, else a line for each AND and OR.
    fn condition(&mut self, head: &[Node], body: &[Node], indent: usize) {
        self.flow(head, indent);
        if self.fits(body) {
            return self.flow(body, indent);
        }
        for (k, part) in self.cut_before(body, |w, n| w.role(n) == Some(Role::AndOr)).into_iter().enumerate() {
            if k > 0 {
                self.fresh_before(part[0].first(), indent + INDENT);
            }
            self.flow(part, indent + if k > 0 { INDENT } else { 0 });
        }
    }

    fn join(&mut self, nodes: &[Node], indent: usize) {
        if self.fits(nodes) {
            return self.flow(nodes, indent);
        }
        let on = nodes.iter().position(|n| self.role(n) == Some(Role::On)).unwrap_or(nodes.len());
        let (table, on) = nodes.split_at(on);
        self.flow(table, indent);
        if on.is_empty() {
            return;
        }
        let after_query = table.iter().any(|n| matches!(n, Node::Group { body, .. } if body.first().is_some_and(|b| self.is_query(b))));
        if after_query && self.fits(on) {
            return self.flow(on, indent);
        }
        self.fresh_before(on[0].first(), indent + INDENT);
        self.condition(&on[..1], &on[1..], indent + INDENT);
    }

    /// Nodes one after the other; brackets that don't fit are opened up.
    fn flow(&mut self, nodes: &[Node], indent: usize) {
        for n in nodes {
            match n {
                Node::One(i) => self.put(*i, indent + INDENT),
                Node::Group { open, body, close } => self.group(n, *open, body, *close, indent),
            }
        }
    }

    fn group(&mut self, whole: &Node, open: usize, body: &[Node], close: usize, indent: usize) {
        self.put(open, indent + INDENT);
        let inner = indent + INDENT;
        let query = body.first().is_some_and(|b| self.is_query(b));
        let case = self.toks[open].role == Some(Role::Case);
        let one_line = !query && {
            // The opening bracket is on the line already.
            !self.must_break && self.width(std::slice::from_ref(whole)).is_some_and(|w| self.used() + w <= WIDTH + self.toks[open].text.len())
        };
        if one_line {
            self.flow(body, indent);
            return self.put(close, inner);
        }
        if query {
            self.fresh(inner);
            self.query(body, inner);
            self.fresh(indent);
            return self.put(close, indent);
        }
        let parts = if case {
            self.cut_before(body, |w, n| w.role(n) == Some(Role::When))
        } else if body.iter().any(|n| self.role(n) == Some(Role::Split)) {
            self.cut_before(body, |w, n| w.role(n) == Some(Role::Split))
        } else if body.iter().any(|n| self.is(n, ",")) {
            self.items(body)
        } else {
            self.cut_before(body, |w, n| w.role(n) == Some(Role::AndOr))
        };
        if parts.len() < 2 && !case {
            self.flow(body, indent);
            return self.put(close, inner);
        }
        // A list of plain values (IN (1, 2, 3 ...)) fills its lines instead of taking one line for each.
        let fill = !case && parts.iter().all(|p| p.len() <= 2 && p.iter().all(|n| matches!(n, Node::One(_))));
        for (k, part) in parts.iter().enumerate() {
            // The value in CASE value WHEN stays beside CASE.
            let beside = case && k == 0 && part.first().is_some_and(|n| self.role(n) != Some(Role::When));
            if !beside && (k == 0 || !fill || !self.fits(part)) {
                self.fresh(inner);
            }
            self.flow(part, inner);
        }
        self.fresh(indent);
        self.put(close, indent);
    }
}
