//! Finds the tables of a web page: `<table>` and the tables made of other elements that say so (`role="table"`, `role="grid"`).
//! Nothing of the page is run. Hidden words in a cell and footnote marks such as [1] are left out.

use std::collections::HashMap;

/// A table as the page has it: its cells in place, before it is decided which rows are headings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    /// The caption, a title row over the whole width, or the heading above the table.
    pub name: String,
    pub rows: Vec<Vec<Cell>>,
    /// How many rows at the top are headings.
    pub heads: usize,
    /// Lines over the whole width among the rows ("Conventional banks"), with the row each stands before.
    pub across: Vec<(usize, String)>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cell {
    pub text: String,
    /// The place belongs to a cell above it that is several rows high and was not repeated here.
    pub covered: bool,
}

/// More cells than this is no table a person reads.
const MOST_CELLS: usize = 5_000_000;
const MOST_COLUMNS: usize = 2_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Other,
    Table,
    Head,
    Row,
    Cell,
    Caption,
    Heading,
    /// Words in it are not shown.
    Hidden,
    Sup,
}

#[derive(Debug)]
struct Element {
    name: String,
    kind: Kind,
    /// Where its words start in the text being collected (`Sup`).
    from: usize,
}

#[derive(Debug, Default)]
struct RawCell {
    text: String,
    header: bool,
    wide: usize,
    /// 0: down to the last row.
    high: usize,
}

#[derive(Debug, Default)]
struct RawRow {
    head: bool,
    part: usize,
    cells: Vec<RawCell>,
}

#[derive(Debug, Default)]
struct Open {
    label: String,
    caption: String,
    above: String,
    rows: Vec<RawRow>,
    row: Option<RawRow>,
    cell: Option<RawCell>,
    /// Counts the parts of the table (thead, tbody, tfoot): a cell several rows high ends with its part.
    part: usize,
    /// Rows the page does not show.
    unseen: usize,
    /// Another table stands inside one of its cells.
    layout: bool,
    /// `aria-rowcount`: how many rows the full table has.
    says_rows: Option<usize>,
}

impl Open {
    fn end_cell(&mut self) {
        if let (Some(c), Some(row)) = (self.cell.take(), self.row.as_mut()) {
            row.cells.push(c);
        }
    }
    fn end_row(&mut self) {
        self.end_cell();
        // (a row without cells counts too: a cell above it may be that many rows high)
        self.rows.extend(self.row.take());
    }
}

struct Tag<'a> {
    name: String,
    attrs: &'a str,
    close: bool,
}

/// All tables of a page, in the page's order.
pub fn tables(html: &str) -> Vec<Grid> {
    let mut r = Reader::default();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        r.words(&rest[..at]);
        rest = &rest[at..];
        if let Some(c) = rest.strip_prefix("<!--") {
            rest = c.find("-->").map_or("", |e| &c[e + 3..]);
            continue;
        }
        let Some((tag, after)) = tag_at(rest) else {
            // a "<" that starts no tag is a word of the page
            r.words("<");
            rest = &rest[1..];
            continue;
        };
        rest = after;
        // what stands in these is never shown as words
        if !tag.close && matches!(tag.name.as_str(), "script" | "style" | "template" | "noscript" | "svg" | "textarea" | "select" | "title") {
            rest = after_end(rest, &tag.name);
            continue;
        }
        r.tag(&tag);
    }
    r.words(rest);
    while !r.open.is_empty() {
        r.end_table();
    }
    r.done.sort_by_key(|(at, _)| *at);
    r.done.into_iter().filter_map(|(_, t)| laid_out(t)).collect()
}

/// The page's own title.
pub fn title(html: &str) -> Option<String> {
    let start = find_ci(html, "<title")?;
    let rest = &html[start..];
    let inner = &rest[rest.find('>')? + 1..];
    let t = tidy(&unescape(&inner[..find_ci(inner, "</title")?]));
    Some(t).filter(|t| !t.is_empty())
}

/// Whether the page has scripts that could build more of it.
pub fn has_scripts(html: &str) -> bool {
    find_ci(html, "<script").is_some()
}

fn find_ci(text: &str, what: &str) -> Option<usize> {
    let (t, w) = (text.as_bytes(), what.as_bytes());
    let first = *w.first()?;
    let mut at = 0;
    while let Some(p) = t.get(at..)?.iter().position(|b| *b == first) {
        at += p;
        if t.get(at..at + w.len())?.eq_ignore_ascii_case(w) {
            return Some(at);
        }
        at += 1;
    }
    None
}

fn after_end<'a>(rest: &'a str, name: &str) -> &'a str {
    let Some(at) = find_ci(rest, &format!("</{name}")) else { return "" };
    rest[at..].find('>').map_or("", |e| &rest[at + e + 1..])
}

/// The tag at the start of `rest` and what follows it. A ">" inside quotes does not end a tag.
fn tag_at(rest: &str) -> Option<(Tag<'_>, &str)> {
    let b = rest.as_bytes();
    let close = b.get(1) == Some(&b'/');
    let from = if close { 2 } else { 1 };
    match b.get(from) {
        Some(c) if c.is_ascii_alphabetic() => {}
        // <!DOCTYPE …>, <?xml …?>
        Some(b'!' | b'?') => {
            let end = rest.find('>')?;
            return Some((Tag { name: String::new(), attrs: "", close: false }, &rest[end + 1..]));
        }
        _ => return None,
    }
    let name_end = b.get(from..)?.iter().position(|c| c.is_ascii_whitespace() || matches!(c, b'>' | b'/')).map_or(b.len(), |p| from + p);
    let mut quote: Option<u8> = None;
    let mut value = false;
    let mut end = b.len();
    for (i, c) in b.iter().enumerate().skip(name_end) {
        match quote {
            Some(q) if *c == q => quote = None,
            Some(_) => {}
            None if *c == b'>' => {
                end = i;
                break;
            }
            // a quote opens a value only after "="
            None if value && matches!(c, b'"' | b'\'') => quote = Some(*c),
            None => {}
        }
        if quote.is_none() && !c.is_ascii_whitespace() {
            value = *c == b'=';
        }
    }
    let after = rest.get(end + 1..).unwrap_or("");
    Some((Tag { name: rest[from..name_end].to_ascii_lowercase(), attrs: rest.get(name_end..end).unwrap_or(""), close }, after))
}

/// The value of an attribute, its quotes and entities taken off.
fn attr(attrs: &str, key: &str) -> Option<String> {
    let mut rest = attrs;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(|c: char| c.is_ascii_whitespace() || c == '=' || c == '/').unwrap_or(rest.len());
        let name = &rest[..end];
        // (a stray "=" is skipped, so the loop always moves on)
        rest = if end == 0 { &rest[1..] } else { &rest[end..] };
        let mut value = "";
        if let Some(v) = rest.trim_start().strip_prefix('=').filter(|_| end > 0) {
            let v = v.trim_start();
            let q = v.chars().next().filter(|c| matches!(c, '"' | '\''));
            match q {
                Some(q) => {
                    let inner = &v[1..];
                    let e = inner.find(q).unwrap_or(inner.len());
                    value = &inner[..e];
                    rest = inner.get(e + 1..).unwrap_or("");
                }
                None => {
                    let e = v.find(|c: char| c.is_ascii_whitespace()).unwrap_or(v.len());
                    value = &v[..e];
                    rest = &v[e..];
                }
            }
        }
        if name.eq_ignore_ascii_case(key) {
            return Some(unescape(value));
        }
    }
}

const VOID: [&str; 14] = ["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];
/// These stand on a line of their own, so the words before and after them are apart.
const BLOCK: [&str; 14] = ["p", "div", "li", "ul", "ol", "dl", "dt", "dd", "section", "article", "h1", "h2", "h3", "h4"];

#[derive(Default)]
struct Reader {
    elements: Vec<Element>,
    open: Vec<(usize, Open)>,
    done: Vec<(usize, Open)>,
    count: usize,
    hidden: usize,
    /// The last heading of the page outside any table.
    heading: String,
    collecting: Option<String>,
}

impl Reader {
    fn place(&mut self) -> Option<&mut String> {
        if self.in_kind(Kind::Caption) {
            return self.open.last_mut().map(|(_, t)| &mut t.caption);
        }
        match self.open.last_mut() {
            Some((_, t)) => t.cell.as_mut().map(|c| &mut c.text),
            None => self.collecting.as_mut(),
        }
    }

    /// Whether the innermost table part that is open is `k`.
    fn in_kind(&self, k: Kind) -> bool {
        self.elements.iter().rev().find(|e| matches!(e.kind, Kind::Table | Kind::Cell | Kind::Caption)).is_some_and(|e| e.kind == k)
    }

    fn words(&mut self, text: &str) {
        if self.hidden == 0 && !text.is_empty() {
            if let Some(p) = self.place() {
                p.push_str(&unescape(text));
            }
        }
    }

    fn tag(&mut self, t: &Tag) {
        let name = t.name.as_str();
        if name.is_empty() {
            return;
        }
        if name == "br" || BLOCK.contains(&name) {
            self.words(" ");
        }
        if VOID.contains(&name) {
            return;
        }
        if t.close {
            self.close(name);
        } else {
            self.start(t);
        }
    }

    fn start(&mut self, t: &Tag) {
        let name = t.name.as_str();
        // the closing tags of these may be left out
        match name {
            "td" | "th" => self.close_within(&[Kind::Cell]),
            "tr" => self.close_within(&[Kind::Cell, Kind::Row]),
            "thead" | "tbody" | "tfoot" => {
                self.close_within(&[Kind::Cell, Kind::Row, Kind::Head]);
                self.next_part();
            }
            _ => {}
        }
        let role = attr(t.attrs, "role").unwrap_or_default().to_ascii_lowercase();
        let in_table = !self.open.is_empty();
        let kind = match name {
            "table" => Kind::Table,
            "thead" if in_table => Kind::Head,
            "tr" if in_table => Kind::Row,
            "td" | "th" if in_table => Kind::Cell,
            "caption" if in_table => Kind::Caption,
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if !in_table => Kind::Heading,
            _ => match role.as_str() {
                "table" | "grid" | "treegrid" => Kind::Table,
                "row" if in_table => Kind::Row,
                "cell" | "gridcell" | "columnheader" | "rowheader" if in_table => Kind::Cell,
                _ if in_table && is_hidden(t.attrs) => Kind::Hidden,
                _ if name == "sup" => Kind::Sup,
                _ => Kind::Other,
            },
        };
        let from = self.place().map_or(0, |p| p.len());
        match kind {
            Kind::Table => {
                let above = std::mem::take(&mut self.heading);
                // the next table under the same heading is told apart by its number
                self.heading.clone_from(&above);
                if let Some((_, outer)) = self.open.last_mut() {
                    outer.layout |= outer.cell.is_some();
                }
                let says_rows = attr(t.attrs, "aria-rowcount").and_then(|n| n.trim().parse().ok());
                let label = attr(t.attrs, "aria-label").or_else(|| attr(t.attrs, "summary")).unwrap_or_default();
                self.open.push((self.count, Open { above, label, says_rows, ..Default::default() }));
                self.count += 1;
            }
            Kind::Row => {
                let head = self.elements.iter().rev().take_while(|e| e.kind != Kind::Table).any(|e| e.kind == Kind::Head);
                if let Some((_, o)) = self.open.last_mut() {
                    o.end_row();
                    o.unseen += usize::from(is_hidden(t.attrs));
                    o.row = Some(RawRow { head, part: o.part, cells: Vec::new() });
                }
            }
            Kind::Cell => {
                if let Some((_, o)) = self.open.last_mut() {
                    o.end_cell();
                    let part = o.part;
                    o.row.get_or_insert_with(|| RawRow { part, ..Default::default() });
                    let n = |keys: [&str; 2], least: usize| keys.iter().find_map(|k| attr(t.attrs, k)).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(1).max(least);
                    o.cell = Some(RawCell {
                        text: String::new(),
                        header: name == "th" || role == "columnheader",
                        wide: n(["colspan", "aria-colspan"], 1).min(1000),
                        high: n(["rowspan", "aria-rowspan"], 0).min(65_534),
                    });
                }
            }
            Kind::Heading => self.collecting = Some(String::new()),
            Kind::Hidden => self.hidden += 1,
            _ => {}
        }
        self.elements.push(Element { name: t.name.clone(), kind, from });
    }

    /// Ends the innermost elements of these kinds, without leaving the table they are in.
    fn close_within(&mut self, kinds: &[Kind]) {
        let inside = self.elements.iter().rposition(|e| e.kind == Kind::Table).map_or(0, |p| p + 1);
        if let Some(p) = self.elements.iter().skip(inside).position(|e| kinds.contains(&e.kind)) {
            self.pop_to(inside + p);
        }
    }

    fn close(&mut self, name: &str) {
        let Some(p) = self.elements.iter().rposition(|e| e.name == name) else { return };
        // a stray end tag in a cell does not end what is around the table
        if name != "table" && self.elements.iter().skip(p + 1).any(|e| e.kind == Kind::Table) {
            return;
        }
        self.pop_to(p);
        if matches!(name, "thead" | "tbody" | "tfoot") {
            self.next_part();
        }
    }

    fn next_part(&mut self) {
        if let Some((_, o)) = self.open.last_mut() {
            o.part += 1;
        }
    }

    fn pop_to(&mut self, at: usize) {
        while self.elements.len() > at {
            let Some(e) = self.elements.pop() else { return };
            match e.kind {
                Kind::Table => self.end_table(),
                Kind::Row => {
                    if let Some((_, o)) = self.open.last_mut() {
                        o.end_row();
                    }
                }
                Kind::Cell => {
                    if let Some((_, o)) = self.open.last_mut() {
                        o.end_cell();
                    }
                }
                Kind::Hidden => self.hidden = self.hidden.saturating_sub(1),
                Kind::Heading => {
                    if let Some(h) = self.collecting.take() {
                        self.heading = tidy(&h);
                    }
                }
                Kind::Sup => {
                    // a footnote mark, [1] or [a], is no part of the figure it stands at
                    if let Some(p) = self.place() {
                        let mark = p.get(e.from..).map(str::trim).is_some_and(|m| m.len() <= 14 && m.starts_with('[') && m.ends_with(']'));
                        if mark {
                            p.truncate(e.from);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn end_table(&mut self) {
        if let Some((at, mut o)) = self.open.pop() {
            o.end_row();
            self.done.push((at, o));
        }
    }
}

fn is_hidden(attrs: &str) -> bool {
    let style: String = attr(attrs, "style").unwrap_or_default().to_ascii_lowercase().split_whitespace().collect();
    style.contains("display:none") || attr(attrs, "hidden").is_some()
}

fn tidy(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Puts every cell in its column and finds the heading rows. `None` when it is no table of data.
fn laid_out(t: Open) -> Option<Grid> {
    let mut notes = Vec::new();
    match t.unseen {
        0 => {}
        1 => notes.push("The page hides one row of this table. It is included here.".to_string()),
        n => notes.push(format!("The page hides {n} rows of this table. They are included here.")),
    }
    let high = t.rows.len();
    // where the part of each row ends
    let mut ends: Vec<usize> = vec![high; high];
    for i in (1..high).rev() {
        ends[i - 1] = if t.rows[i - 1].part == t.rows[i].part { ends[i] } else { i };
    }
    let mut rows: Vec<Vec<Cell>> = Vec::with_capacity(high);
    let mut facts: Vec<(bool, bool)> = Vec::with_capacity(high);
    // a cell several rows high: its column → (rows left, its words when they are repeated)
    let mut above: HashMap<usize, (usize, Option<String>)> = HashMap::new();
    let mut titles: Vec<String> = Vec::new();
    let mut across: Vec<(usize, String)> = Vec::new();
    let mut width = 0usize;
    let mut cells = 0usize;
    let mut numbers_once = 0usize;
    let whole_width = t.rows.iter().map(|r| r.cells.iter().map(|c| c.wide).sum::<usize>()).max().unwrap_or(0).min(MOST_COLUMNS);
    let mut full: Vec<bool> = Vec::new();
    for (RawRow { head: in_head, cells: raw, .. }, rows_left) in t.rows.into_iter().zip(ends.into_iter().enumerate().map(|(i, e)| e - i)) {
        if raw.is_empty() {
            above.retain(|_, (left, _)| {
                *left -= 1;
                *left > 0
            });
            continue;
        }
        let single = raw.len() == 1 && above.is_empty() && raw.first().is_some_and(|c| c.wide >= whole_width) && whole_width > 1;
        let header = in_head || raw.iter().all(|c| c.header);
        let mut row: Vec<Cell> = Vec::new();
        let mut waiting = raw.into_iter();
        let mut next = waiting.next();
        loop {
            let at = row.len();
            if at >= MOST_COLUMNS {
                break;
            }
            if let Some((left, words)) = above.get_mut(&at) {
                row.push(Cell { covered: words.is_none(), text: words.clone().unwrap_or_default() });
                *left -= 1;
                if *left == 0 {
                    above.remove(&at);
                }
                continue;
            }
            let Some(c) = next.take() else {
                // cells from above may still stand to the right
                if above.keys().any(|k| *k > at) {
                    row.push(Cell::default());
                    continue;
                }
                break;
            };
            next = waiting.next();
            let text = tidy(&c.text);
            let rows_high = if c.high == 0 { rows_left } else { c.high.min(rows_left) };
            for k in 0..c.wide {
                let col = row.len();
                if col >= MOST_COLUMNS {
                    break;
                }
                // in a heading the words hold for every column under them; in the rows they stand once
                let words = if k == 0 || header { text.clone() } else { String::new() };
                if rows_high > 1 {
                    // a name holds for every row beside it, but a figure repeated would be added up twice
                    let repeat = header || c.header || !is_figure(&words);
                    if !repeat {
                        numbers_once += 1;
                    }
                    above.insert(col, (rows_high - 1, repeat.then(|| words.clone())));
                }
                row.push(Cell { text: words, covered: false });
            }
        }
        cells += row.len();
        if cells > MOST_CELLS {
            return None;
        }
        width = width.max(row.len());
        facts.push((in_head, header));
        full.push(single);
        rows.push(row);
    }
    // a cell with a whole table in it is how a page is laid out, not data
    if t.layout && (rows.len() < 3 || width < 2) {
        return None;
    }
    let mut kept: Vec<Vec<Cell>> = Vec::with_capacity(rows.len());
    let mut heads = 0usize;
    let mut in_heads = true;
    for ((mut row, (in_head, header)), single) in rows.into_iter().zip(facts).zip(full) {
        if row.iter().all(|c| c.text.is_empty()) {
            continue;
        }
        if single {
            let words = row.first().map(|c| c.text.clone()).unwrap_or_default();
            if kept.is_empty() { titles.push(words) } else { across.push((kept.len(), words)) }
            continue;
        }
        row.resize(width, Cell::default());
        in_heads &= in_head || header;
        if in_heads {
            heads += 1;
        } else if heads > 0 && kept.iter().take(heads).any(|h| *h == row) {
            // the headings printed again further down
            continue;
        }
        kept.push(row);
    }
    if kept.is_empty() || width == 0 {
        return None;
    }
    // every row a heading: a table of names with the first row on top
    if heads == kept.len() {
        heads = 1;
    }
    if heads == 0 && kept.len() > 1 && kept.first().is_some_and(|r| r.iter().all(|c| !c.text.is_empty() && !is_figure(&c.text))) {
        heads = 1;
    }
    if numbers_once > 0 {
        notes.push("A figure that stands beside several rows is kept in the first of them only, so it is not added up twice.".into());
    }
    if let Some(n) = t.says_rows.filter(|n| *n > kept.len()) {
        notes.push(format!("The page shows only {} of this table's {n} rows at a time, so the rest is missing here.", kept.len() - heads));
    }
    let name = [t.caption, titles.first().cloned().unwrap_or_default(), t.label, t.above].iter().map(|n| tidy(n)).find(|n| !n.is_empty()).unwrap_or_default();
    Some(Grid { name, rows: kept, heads, across, notes })
}

pub(crate) fn short(s: &str) -> String {
    if s.chars().count() <= 60 { s.to_string() } else { format!("{}\u{2026}", s.chars().take(59).collect::<String>()) }
}

/// An amount; a year is a name.
fn is_figure(s: &str) -> bool {
    let digits = s.chars().filter(char::is_ascii_digit).count();
    let year = s.len() == 4 && digits == 4 && (s.starts_with("19") || s.starts_with("20"));
    digits > 0 && !year && !s.chars().any(char::is_alphabetic) && !s.contains('/') && !(s.matches('-').count() > 1)
}

/// `&amp;`, `&#8211;`, `&euro;`: the character each stands for. An unknown one stays as it is written.
pub(crate) fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.char_indices().skip(1).find(|(_, c)| !(c.is_ascii_alphanumeric() || *c == '#')).map_or(rest.len(), |(i, _)| i);
        let name = &rest[1..end];
        let ends = rest[end..].starts_with(';');
        let c = match name.strip_prefix('#') {
            Some(n) => match n.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok(),
                None => n.parse().ok(),
            }
            .and_then(numbered),
            // without ";" only the oldest names count, or "&copy=1" in an address would change
            None if ends || matches!(name, "amp" | "lt" | "gt" | "quot" | "nbsp") => NAMES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c),
            None => None,
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &rest[end + usize::from(ends)..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Pages write Windows' own numbers for some signs (&#150; is a dash).
fn numbered(n: u32) -> Option<char> {
    match n {
        0x80..=0x9F => crate::engine::decode_windows_1252(&[n as u8]).chars().next(),
        _ => char::from_u32(n).filter(|c| *c != '\0'),
    }
}

const NAMES: [(&str, char); 74] = [
    ("amp", '&'), ("lt", '<'), ("gt", '>'), ("quot", '"'), ("apos", '\''), ("nbsp", '\u{a0}'), ("ensp", '\u{2002}'), ("emsp", '\u{2003}'), ("thinsp", '\u{2009}'),
    ("ndash", '\u{2013}'), ("mdash", '\u{2014}'), ("minus", '\u{2212}'), ("hyphen", '\u{2010}'), ("shy", '\u{ad}'), ("lsquo", '\u{2018}'), ("rsquo", '\u{2019}'),
    ("ldquo", '\u{201c}'), ("rdquo", '\u{201d}'), ("laquo", '\u{ab}'), ("raquo", '\u{bb}'), ("hellip", '\u{2026}'), ("bull", '\u{2022}'), ("middot", '\u{b7}'),
    ("euro", '\u{20ac}'), ("pound", '\u{a3}'), ("yen", '\u{a5}'), ("cent", '\u{a2}'), ("dollar", '$'), ("percnt", '%'), ("num", '#'), ("comma", ','), ("period", '.'),
    ("colon", ':'), ("lpar", '('), ("rpar", ')'), ("plus", '+'), ("equals", '='), ("ast", '*'), ("sol", '/'), ("copy", '\u{a9}'), ("reg", '\u{ae}'), ("trade", '\u{2122}'),
    ("sect", '\u{a7}'), ("para", '\u{b6}'), ("deg", '\u{b0}'), ("plusmn", '\u{b1}'), ("times", '\u{d7}'), ("divide", '\u{f7}'), ("frac12", '\u{bd}'), ("frac14", '\u{bc}'),
    ("frac34", '\u{be}'), ("sup1", '\u{b9}'), ("sup2", '\u{b2}'), ("sup3", '\u{b3}'), ("micro", '\u{b5}'), ("dagger", '\u{2020}'), ("Dagger", '\u{2021}'), ("le", '\u{2264}'),
    ("ge", '\u{2265}'), ("ne", '\u{2260}'), ("larr", '\u{2190}'), ("uarr", '\u{2191}'), ("rarr", '\u{2192}'), ("darr", '\u{2193}'), ("agrave", '\u{e0}'), ("aacute", '\u{e1}'),
    ("eacute", '\u{e9}'), ("egrave", '\u{e8}'), ("iacute", '\u{ed}'), ("oacute", '\u{f3}'), ("uacute", '\u{fa}'), ("ntilde", '\u{f1}'), ("uuml", '\u{fc}'), ("ouml", '\u{f6}'),
];
