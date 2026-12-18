//! S3: values read from a sentence of a PDF ("The foreign exchange reserves of September 2026 were sufficient to pay
//! the import cost of goods and services for 4.8 months"). A pick keeps the sentence as a pattern: its fixed words, the
//! words that change from issue to issue (numbers, months), and where the value, the name and the period are. Each issue
//! finds the sentence again by its fixed words; the value, and the name or period when they are in the sentence, are
//! read from it. The period can instead come from another line of the same page (the page heading "... Monthly Update
//! (October 2026)"). The sentence must be found exactly as many times as when the pick was made, or it is refused.

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

use crate::pdf_publications::{is_month_word, normalize_pdf_text, parse_cell_value, PdfTableRecipe, PdfTextBox, RecipeRunResult, TidyObservation};

/// One word of a sentence pattern.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "text")]
pub enum SentToken {
    /// A word that must read the same (compared without case and the punctuation round it).
    Word(String),
    /// Any one word (a number or month that changes from issue to issue, or a word the user let change).
    Any,
    /// The value: one number.
    Value,
    /// The name: one or more words, up to the next fixed word.
    Name,
    /// The period: one or more words, up to the next fixed word.
    Period,
}

/// S3: one value read from a sentence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SentencePick {
    /// The name the value is imported under, when the sentence holds no name (`SentToken::Name`).
    #[serde(default)]
    pub name: String,
    pub pattern: Vec<SentToken>,
    /// When the sentence holds no period: the fixed words of the line on the same page that names it (the period is the
    /// first month and year, or day, month and year, printed on that line).
    #[serde(default)]
    pub period_line: String,
    /// Which of the sentences that match holds the value (0: the first), and how many matched when the pick was made.
    #[serde(default)]
    pub nth: usize,
    #[serde(default = "one")]
    pub count: usize,
    /// The sentence as printed when the pick was made (shown in the editor).
    #[serde(default)]
    pub printed: String,
    /// The longest run of the matched words, as printed, that stays the same: the recipe finds the page by it.
    #[serde(default)]
    pub anchor: String,
}

fn one() -> usize {
    1
}

/// A word of the page's text: where it is, and the word as printed.
#[derive(Debug, Clone, PartialEq)]
pub struct PageWord {
    pub page: usize,
    pub line: usize,
    pub text: String,
}

/// Line spacing tolerance used to put a page's words into lines (points).
const LINE_TOL: f64 = 3.0;
/// Fixed words kept after the last value, name or period of a pick ("months").
const WORDS_AFTER: usize = 2;
/// Fixed words kept before the first one ("foreign exchange reserves of").
const WORDS_BEFORE: usize = 5;
/// The most words a name or period read from a sentence can have.
const SLOT_MAX: usize = 12;

/// Every word of the file, page by page and line by line, top to bottom and left to right.
pub fn page_words(boxes: &[PdfTextBox]) -> Vec<PageWord> {
    let mut pages: Vec<usize> = boxes.iter().map(|b| b.page).collect();
    pages.sort_unstable();
    pages.dedup();
    let mut out = Vec::new();
    for p in pages {
        let mut v: Vec<&PdfTextBox> = boxes.iter().filter(|b| b.page == p && !b.text.trim().is_empty()).collect();
        v.sort_by(|a, b| b.y.partial_cmp(&a.y).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal)));
        let mut lines: Vec<Vec<&PdfTextBox>> = Vec::new();
        for b in v {
            match lines.last_mut() {
                Some(l) if (l[0].y - b.y).abs() <= LINE_TOL => l.push(b),
                _ => lines.push(vec![b]),
            }
        }
        for (li, l) in lines.iter_mut().enumerate() {
            l.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
            for b in l.iter() {
                for w in normalize_pdf_text(&b.text).split_whitespace() {
                    out.push(PageWord { page: p, line: li, text: w.to_string() });
                }
            }
        }
    }
    out
}

/// A word without the punctuation round it, lower case ("(October" and "2026)," read "october" and "2026").
fn bare(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric() && c != '%').to_lowercase()
}

/// A word that changes from issue to issue: it has a digit or is a month.
fn changes(w: &str) -> bool {
    let b = bare(w);
    b.chars().any(|c| c.is_ascii_digit()) || is_month_word(&b) || b.split(['-', '/', '\'']).any(is_month_word)
}

/// The value a word prints ("4.8", "12.97%", "(3.1)", "1,234.5,"): `None` when it is no number.
pub fn word_value(w: &str) -> Option<f64> {
    let t = w.trim_end_matches(['.', ',', ';', ':']);
    if !t.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    parse_cell_value(t, &[]).ok().and_then(|(v, _)| v)
}

/// The sentences of the file: words from one ending in "." (not a number such as "4.8") or a bullet to the next,
/// and a new page starts a sentence. Each sentence is the range of its words in `words`.
pub fn sentences(words: &[PageWord]) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let mut start = 0;
    for i in 0..words.len() {
        let w = &words[i].text;
        let bullet = w.chars().all(|c| !c.is_alphanumeric()) && !w.chars().any(|c| c == '(' || c == '-' || c == '%');
        if bullet || (i > start && words[i].page != words[i - 1].page) {
            if i > start {
                out.push(start..i);
            }
            start = if bullet { i + 1 } else { i };
            continue;
        }
        let ends = (w.ends_with('.') || w.ends_with('?') || w.ends_with('!')) && !w.trim_end_matches('.').chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',');
        if ends {
            out.push(start..i + 1);
            start = i + 1;
        }
    }
    if start < words.len() {
        out.push(start..words.len());
    }
    out.retain(|r| !r.is_empty());
    out
}

/// What the user marked in a sentence (word positions within it).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SentenceMarks {
    pub value: Option<usize>,
    pub name: Option<(usize, usize)>,
    pub period: Option<(usize, usize)>,
    /// Words the user let change ("rose" or "fell").
    pub any: Vec<usize>,
}

/// The pattern of a sentence with its marks: from a few fixed words before the first mark to a few after the last,
/// numbers and months that are not marked read as any word.
pub fn make_pattern(sentence: &[String], marks: &SentenceMarks) -> Result<Vec<SentToken>> {
    let Some(v) = marks.value else { bail!("Click the number to read.") };
    if word_value(sentence.get(v).map(String::as_str).unwrap_or("")).is_none() {
        bail!("\"{}\" is not a number. Click the number to read.", sentence.get(v).map(String::as_str).unwrap_or(""));
    }
    let mut slots = vec![(v, v)];
    slots.extend(marks.name);
    slots.extend(marks.period);
    for (a, b) in &slots {
        if a > b || *b >= sentence.len() {
            bail!("A marked part is outside the sentence.");
        }
        if b - a + 1 > SLOT_MAX {
            bail!("A name or period of more than {SLOT_MAX} words can't be read from a sentence. Mark fewer words.");
        }
    }
    for (i, x) in slots.iter().enumerate() {
        for y in &slots[i + 1..] {
            if x.0 <= y.1 && y.0 <= x.1 {
                bail!("The value, the name and the period must not share words.");
            }
        }
    }
    let first = slots.iter().map(|s| s.0).min().unwrap_or(v);
    let last = slots.iter().map(|s| s.1).max().unwrap_or(v);
    // A few fixed words round the marks find the sentence; a number or month there reads as any word.
    let mut lo = first;
    let mut fixed = 0;
    while lo > 0 && fixed < WORDS_BEFORE {
        lo -= 1;
        if !changes(&sentence[lo]) {
            fixed += 1;
        }
    }
    let mut hi = last;
    let mut fixed = 0;
    while hi + 1 < sentence.len() && fixed < WORDS_AFTER {
        hi += 1;
        if !changes(&sentence[hi]) {
            fixed += 1;
        }
        if sentence[hi].ends_with([',', ';', ':']) {
            break;
        }
    }
    let mut pat = Vec::new();
    let mut i = lo;
    while i <= hi {
        if i == v {
            pat.push(SentToken::Value);
        } else if let Some((a, b)) = marks.name.filter(|(a, _)| *a == i) {
            pat.push(SentToken::Name);
            i = b.max(a);
        } else if let Some((a, b)) = marks.period.filter(|(a, _)| *a == i) {
            pat.push(SentToken::Period);
            i = b.max(a);
        } else if marks.any.contains(&i) || changes(&sentence[i]) {
            pat.push(SentToken::Any);
        } else {
            let b = bare(&sentence[i]);
            pat.push(if b.is_empty() { SentToken::Any } else { SentToken::Word(b) });
        }
        i += 1;
    }
    // A name or period is read up to the next fixed word, so one must follow it.
    for (k, t) in pat.iter().enumerate() {
        let next_fixed = pat[k + 1..].iter().find(|x| !matches!(x, SentToken::Any));
        if matches!(t, SentToken::Name | SentToken::Period) && !matches!(next_fixed, Some(SentToken::Word(_)) | Some(SentToken::Value)) {
            bail!("A marked name or period must be followed by a word that stays the same in every issue, so its end can be found.");
        }
    }
    if pat.iter().filter(|t| matches!(t, SentToken::Word(_))).count() < 3 {
        bail!("The sentence has fewer than three words that stay the same round the marked parts, so it could not be found again. Mark a longer sentence, or fewer words as any word.");
    }
    Ok(pat)
}

/// One place where a pattern matched: the words of the value, name and period, and the page.
#[derive(Debug, Clone, PartialEq)]
pub struct SentenceMatch {
    pub page: usize,
    /// Index of the first word matched in `words`.
    pub at: usize,
    /// One past the last word matched.
    pub end: usize,
    pub value: usize,
    pub name: Option<(usize, usize)>,
    pub period: Option<(usize, usize)>,
}

fn match_at(words: &[PageWord], at: usize, pat: &[SentToken]) -> Option<SentenceMatch> {
    let page = words.get(at)?.page;
    let mut m = SentenceMatch { page, at, end: at, value: 0, name: None, period: None };
    if go(words, at, pat, page, &mut m) {
        Some(m)
    } else {
        None
    }
}

fn go(words: &[PageWord], i: usize, pat: &[SentToken], page: usize, m: &mut SentenceMatch) -> bool {
    let Some((t, rest)) = pat.split_first() else {
        m.end = i;
        return true;
    };
    let w = match words.get(i) {
        Some(w) if w.page == page => w,
        _ => return false,
    };
    match t {
        SentToken::Word(x) => bare(&w.text) == *x && go(words, i + 1, rest, page, m),
        SentToken::Any => go(words, i + 1, rest, page, m),
        SentToken::Value => {
            if word_value(&w.text).is_none() {
                return false;
            }
            m.value = i;
            go(words, i + 1, rest, page, m)
        }
        SentToken::Name | SentToken::Period => {
            for n in 1..=SLOT_MAX {
                let end = i + n - 1;
                if words.get(end).map_or(true, |w| w.page != page) {
                    return false;
                }
                let slot = Some((i, end));
                if matches!(t, SentToken::Name) {
                    m.name = slot;
                } else {
                    m.period = slot;
                }
                if go(words, end + 1, rest, page, m) {
                    return true;
                }
            }
            false
        }
    }
}

/// Every place in the file the pattern matches.
pub fn find_all(words: &[PageWord], pat: &[SentToken]) -> Vec<SentenceMatch> {
    (0..words.len()).filter_map(|i| match_at(words, i, pat)).collect()
}

fn joined(words: &[PageWord], (a, b): (usize, usize)) -> String {
    let t = words[a..=b].iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    t.trim_matches(|c: char| !c.is_alphanumeric() && c != '%' && c != ')' && c != '\'').trim_end_matches(')').to_string()
}

/// The period a line prints: its first "Month Year", "Day Month Year", "Mon-YY" or "Month'YY" (punctuation round the
/// words left out): "Major Economic Indicators: Monthly Update (October 2026)" gives "October 2026".
pub fn period_in_line(line: &[&str]) -> Option<String> {
    let b: Vec<String> = line.iter().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '-').to_string()).collect();
    let is_year = |w: &str| w.len() == 4 && w.chars().all(|c| c.is_ascii_digit());
    for (i, w) in b.iter().enumerate() {
        if is_month_word(w) {
            if let Some(y) = b.get(i + 1).filter(|y| is_year(y)) {
                let day = i.checked_sub(1).and_then(|d| b.get(d)).filter(|d| d.len() <= 2 && d.parse::<u32>().is_ok_and(|n| (1..=31).contains(&n)));
                return Some(match day {
                    Some(d) => format!("{d} {w} {y}"),
                    None => format!("{} {y}", w.trim_end_matches(',')),
                });
            }
        }
        // "Oct-26", "June'26"
        if let Some((m, y)) = w.split_once(['-', '\'']) {
            if is_month_word(m) && y.len() == 2 && y.chars().all(|c| c.is_ascii_digit()) {
                return Some(w.clone());
            }
        }
    }
    None
}

/// The period from the line of `page` that holds `needle` (fixed words, case ignored); the nearest such line above
/// the sentence (line `near`), else the nearest below.
fn period_from_line(words: &[PageWord], page: usize, near: usize, needle: &str) -> Option<String> {
    let needle = normalize_pdf_text(needle).to_lowercase();
    let mut lines: std::collections::BTreeMap<usize, Vec<&str>> = std::collections::BTreeMap::new();
    for w in words.iter().filter(|w| w.page == page) {
        lines.entry(w.line).or_default().push(w.text.as_str());
    }
    let mut hits: Vec<(usize, &Vec<&str>)> = lines.iter().filter(|(_, l)| l.join(" ").to_lowercase().contains(&needle)).map(|(k, l)| (*k, l)).collect();
    hits.sort_by_key(|(k, _)| if *k <= near { (0, near - k) } else { (1, k - near) });
    hits.into_iter().find_map(|(_, l)| period_in_line(l))
}

/// The fixed words of a line, for finding it again in a later issue: the line without its numbers and months.
pub fn line_needle(line: &[&str]) -> String {
    crate::pdf_table_maker::stable_words(&line.join(" "))
}

/// What a pick reads at one match: name, period, value.
fn read_match(pick: &SentencePick, words: &[PageWord], m: &SentenceMatch, recipe_name: &str) -> Result<(String, String, Option<f64>, Option<String>)> {
    let name = match m.name {
        Some(r) => joined(words, r),
        None => pick.name.trim().to_string(),
    };
    if name.is_empty() {
        bail!("A value read from a sentence of \"{recipe_name}\" has no name. Type one, or mark the name in the sentence.");
    }
    let period = match m.period {
        Some(r) => joined(words, r),
        None if !pick.period_line.trim().is_empty() => period_from_line(words, m.page, words[m.at].line, &pick.period_line).ok_or_else(|| {
            anyhow::anyhow!("Layout changed for \"{recipe_name}\": no line with \"{}\" and a month on page {} names the period of \"{name}\"", pick.period_line, m.page)
        })?,
        None => bail!("\"{name}\" has no period: mark it in the sentence, or click the line of the page that names it."),
    };
    let raw = &words[m.value].text;
    let t = raw.trim_end_matches(['.', ',', ';', ':']);
    let (value, status) = parse_cell_value(t, &[]).map_err(|e| anyhow::anyhow!("\"{raw}\" for \"{name}\": {e}"))?;
    Ok((name, period, value, status))
}

/// The observations of a recipe of sentence picks on one file. Refused, in words, when a sentence is not found the
/// number of times it was when picked, or a period is not found.
pub fn read_sentences(recipe: &PdfTableRecipe, boxes: &[PdfTextBox], issue: &str) -> Result<RecipeRunResult> {
    let label = if recipe.table_name.is_empty() { recipe.id.clone() } else { recipe.table_name.clone() };
    let words = page_words(boxes);
    let mut obs = Vec::with_capacity(recipe.sentences.len());
    let mut pages = Vec::new();
    for p in &recipe.sentences {
        let hits = find_all(&words, &p.pattern);
        let what = if p.name.trim().is_empty() { p.printed.chars().take(60).collect::<String>() } else { p.name.clone() };
        if hits.len() != p.count {
            bail!(
                "Layout changed for \"{label}\": the sentence of \"{what}\" is found {} time(s) in this file; when it was picked it was found {} time(s) (\"{}\")",
                hits.len(),
                p.count,
                pattern_text(&p.pattern)
            );
        }
        let Some(m) = hits.get(p.nth) else { bail!("Recipe \"{label}\" is damaged: the sentence of \"{what}\" is not there. Pick it again.") };
        let (name, period, value, status) = read_match(p, &words, m, &label)?;
        pages.push(m.page);
        obs.push(TidyObservation {
            indicator: name,
            breakdown: String::new(),
            period,
            value,
            unit: recipe.unit.clone(),
            status: status.unwrap_or_else(|| "final".into()),
            publication: recipe.publication.clone(),
            issue: issue.to_string(),
            page: m.page,
            is_subtotal: false,
        });
    }
    let mut seen = std::collections::BTreeSet::new();
    for o in &obs {
        if !seen.insert((o.indicator.to_lowercase(), o.period.to_lowercase())) {
            bail!("Two values of \"{label}\" are both called \"{}\" for \"{}\". Give one of them another name.", o.indicator, o.period);
        }
    }
    pages.sort_unstable();
    pages.dedup();
    Ok(RecipeRunResult { recipe_id: recipe.id.clone(), publication: recipe.publication.clone(), issue: issue.to_string(), matched_pages: pages, observations: obs, regions: Vec::new(), grid: None })
}

/// A pattern as words, for messages: "foreign exchange reserves of [period] were ... for [value] months".
pub fn pattern_text(pat: &[SentToken]) -> String {
    pat.iter()
        .map(|t| match t {
            SentToken::Word(w) => w.clone(),
            SentToken::Any => "\u{2026}".into(),
            SentToken::Value => "[value]".into(),
            SentToken::Name => "[name]".into(),
            SentToken::Period => "[period]".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// S3: a pick made in the editor from the sentence `range` of `words`, with its marks. The pick must read back from this
/// file, and its name and period must be known (typed, marked in the sentence, or from a line of the page).
pub fn make_sentence_pick(words: &[PageWord], range: std::ops::Range<usize>, marks: &SentenceMarks, name: &str, period_line: &str) -> Result<SentencePick> {
    let Some(sentence) = words.get(range.clone()) else { bail!("The sentence is not on this page.") };
    let texts: Vec<String> = sentence.iter().map(|w| w.text.clone()).collect();
    let pattern = make_pattern(&texts, marks)?;
    if marks.name.is_none() && name.trim().is_empty() {
        bail!("Type a name for the value, or mark the words of the sentence that name it.");
    }
    if marks.period.is_none() && period_line.trim().is_empty() {
        bail!("Mark the words of the sentence that name the period, or click the line of the page that names it.");
    }
    let hits = find_all(words, &pattern);
    let Some(nth) = hits.iter().position(|m| m.value == range.start + marks.value.unwrap_or(0)) else {
        bail!("The sentence could not be found again in this file (\"{}\").", pattern_text(&pattern));
    };
    let m = &hits[nth];
    let window = words[m.at..m.end].iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    let anchor = crate::pdf_table_maker::stable_words(&window);
    if anchor.chars().filter(|c| c.is_alphabetic()).count() < 3 {
        bail!("The sentence has too few words that stay the same, so its page could not be found again.");
    }
    let pick = SentencePick {
        anchor,
        name: if marks.name.is_some() { String::new() } else { name.trim().to_string() },
        pattern,
        period_line: if marks.period.is_some() { String::new() } else { period_line.trim().to_string() },
        nth,
        count: hits.len(),
        printed: texts.join(" "),
    };
    read_match(&pick, words, &hits[nth], "this recipe")?;
    Ok(pick)
}

/// S3: anchor words for a recipe of sentence picks: the first pick's fixed run of words, as printed. (A file is
/// matched when one page holds every anchor, and the picks can be on different pages; each pick is then found on its
/// own, or refused.)
pub fn sentence_anchors(picks: &[SentencePick]) -> Vec<String> {
    picks.iter().map(|p| p.anchor.clone()).find(|a| !a.is_empty()).into_iter().collect()
}
