//! Titles written from the numbers of a slide: "Corporate and SME hold 71% of Balance". They follow the data, so next month they
//! change by themselves. A title is offered only when it is true: shares only of values that add up, never over dates.

use super::content::{Numbers, SlideData, TableText};
use super::{Slide, TitleFrom, What};
use crate::chart::OTHER_LABEL;
use crate::charts::data::ChartData;
use crate::charts::layout::value_kind;
use crate::charts::spec::{ChartAgg, ChartKind, Transform};
use crate::models::format_with_commas;
use crate::pivot_table::BLANK_LABEL;

/// The title a new slide takes when it has titles from the numbers: the two largest.
pub const USUAL: u8 = 1;

/// Names with a value each, and what the values are.
struct Ranked {
    /// The value's name ("Balance").
    measure: String,
    items: Vec<(String, f64)>,
    /// The sum of all, those without a name of their own ("Other") too; `None` when the values don't add up to a total.
    total: Option<f64>,
    /// The highest rate, when there is one.
    top_rate: Option<(String, f64)>,
    dated: bool,
}

/// `Total_Balance` as words.
fn words_of(name: &str) -> String {
    name.replace('_', " ").trim().to_string()
}

/// Names that are dates, months or years: a share of a sum over dates says nothing.
fn looks_dated(names: &[(String, f64)]) -> bool {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let year = |s: &str| s.split(|c: char| !c.is_ascii_digit()).any(|d| d.len() == 4 && (d.starts_with("19") || d.starts_with("20")));
    let month = |s: &str| {
        let s = s.trim().to_lowercase();
        MONTHS.iter().any(|m| s.starts_with(m)) && s.split([' ', '-']).next().is_some_and(|w| w.len() == 3 || matches!(w, "january" | "february" | "march" | "april" | "june" | "july" | "august" | "september" | "october" | "november" | "december"))
    };
    !names.is_empty() && names.iter().all(|(n, _)| year(n) || month(n))
}

fn is_name(n: &str) -> bool {
    !n.trim().is_empty() && n != OTHER_LABEL && n != BLANK_LABEL
}

fn highest(items: impl Iterator<Item = (String, Option<f64>)>) -> Option<(String, f64)> {
    items.filter(|(n, _)| is_name(n)).filter_map(|(n, v)| v.map(|v| (n, v))).fold(None, |best: Option<(String, f64)>, x| match best {
        Some(b) if b.1 >= x.1 => Some(b),
        _ => Some(x),
    })
}

fn of_chart(c: &ChartData) -> Option<Ranked> {
    if c.picture.is_some() || !c.facets.is_empty() || !matches!(c.spec.kind, ChartKind::Bar | ChartKind::Donut | ChartKind::Line | ChartKind::Area) {
        return None;
    }
    let measures = c.spec.measure_list();
    let first = measures.first()?;
    let n = c.categories.len();
    let adds = first.time.is_none() && matches!(first.agg, ChartAgg::Sum | ChartAgg::Count) && first.transform == Transform::None && !first.pct;
    let sums: Vec<Option<f64>> = (0..n)
        .map(|i| {
            let v: Vec<f64> = c.values.iter().filter_map(|s| s.get(i).copied().flatten()).collect();
            (!v.is_empty()).then(|| v.iter().sum())
        })
        .collect();
    let items: Vec<(String, f64)> = c.categories.iter().cloned().zip(sums).filter_map(|(n, v)| v.map(|v| (n, v))).collect();
    // the categories left out of the chart are in "Other"; without that line the whole is not known
    let whole = c.folded_categories == 0 || c.categories.iter().any(|x| x == OTHER_LABEL);
    let total = (adds && whole && items.iter().all(|(_, v)| *v >= 0.0)).then(|| items.iter().map(|(_, v)| v).sum::<f64>()).filter(|t| *t > 0.0);
    // the first rate among the measures, on its own bar for each name (no series)
    let rate = measures.iter().enumerate().find(|(k, m)| {
        matches!(m.agg, ChartAgg::WeightedAvg | ChartAgg::Average) && m.time.is_none() && value_kind(&c.spec, *k) == crate::charts::axis::ValueKind::Plain && m.column.as_deref().is_some_and(crate::summary::is_rate_like_name)
    });
    let top_rate = rate.filter(|_| c.series.len() <= 1).and_then(|(k, _)| {
        let row = if k == 0 { c.values.first() } else { c.extra.get(k - 1).and_then(|e| e.values.first()) }?;
        highest(c.categories.iter().cloned().zip(row.iter().copied()))
    });
    let measure = first.column.clone().filter(|_| first.agg != ChartAgg::Count).or_else(|| (first.agg == ChartAgg::Count).then(|| "all rows".to_string()))?;
    Some(Ranked { measure: words_of(&measure), dated: looks_dated(&items), items, total, top_rate })
}

fn of_table(t: &TableText) -> Option<Ranked> {
    if t.fields.len() != 1 || t.labels != 1 || t.lines.len() < 2 {
        return None;
    }
    let name = |l: &super::content::Line| l.cells.first().cloned().unwrap_or_default();
    let sum = |l: &super::content::Line| -> Option<f64> {
        let v: Vec<f64> = t.rank.iter().filter_map(|k| l.nums.get(*k).copied().flatten()).collect();
        (!v.is_empty()).then(|| v.iter().sum())
    };
    let adds = !t.rank.is_empty() && t.rank.iter().all(|k| t.additive.get(*k).copied().unwrap_or(false));
    let items: Vec<(String, f64)> = t.lines.iter().filter_map(|l| sum(l).map(|v| (name(l), v))).collect();
    let total = (adds && items.iter().all(|(_, v)| *v >= 0.0)).then(|| items.iter().map(|(_, v)| v).sum::<f64>()).filter(|t| *t > 0.0);
    let top_rate = t.rate.and_then(|k| highest(t.lines.iter().map(|l| (name(l), l.nums.get(k).copied().flatten()))));
    Some(Ranked { measure: words_of(&t.measure), dated: t.dated || looks_dated(&items), items, total, top_rate })
}

/// The titles the slide's first chart or table offers; `None` in a place whose title would not be true. Always three places, so a
/// picked title stays the same one when the data changes.
pub fn ideas(slide: &Slide, numbers: &Numbers) -> [Option<String>; 3] {
    let first = slide.items().map(|(_, i)| i).find_map(|i| match numbers.get(&i.id) {
        Some(SlideData::Chart { data, .. }) => of_chart(data),
        Some(SlideData::Table(t)) => of_table(t),
        _ => None,
    });
    let Some(r) = first.filter(|r| !r.dated) else { return [None, None, None] };
    let of = match &slide.filter {
        Some(f) if f.values.len() == 1 => format!("{} {}", f.words(), r.measure),
        _ => r.measure.clone(),
    };
    let mut named: Vec<&(String, f64)> = r.items.iter().filter(|(n, _)| is_name(n)).collect();
    named.sort_by(|a, b| b.1.total_cmp(&a.1));
    let share = |v: f64| r.total.map(|t| format_with_commas(v / t * 100.0, 0));
    let (a, b) = (named.first(), named.get(1));
    let enough = named.len() > 1;
    [
        a.filter(|_| enough).and_then(|a| Some(format!("{} holds {}% of {}", a.0, share(a.1)?, of))),
        a.zip(b).filter(|_| r.items.len() > 2).and_then(|(a, b)| Some(format!("{} and {} hold {}% of {}", a.0, b.0, share(a.1 + b.1)?, of))),
        r.top_rate.filter(|_| enough).map(|(n, v)| format!("{} has the highest rate, {}%", n, format_with_commas(v, 2))),
    ]
}

/// The title on the slide. A title from the numbers that can't be written now (no data yet, or no longer true) falls back to
/// another of the three, then to the typed one, then to the name of the first item.
pub fn title_of(slide: &Slide, numbers: &Numbers, name_of: &dyn Fn(&super::SlideItem) -> String) -> String {
    let TitleFrom::Idea(k) = slide.title_from else { return slide.title.clone() };
    let mut all = ideas(slide, numbers);
    if let Some(t) = all.get_mut(k as usize).and_then(|t| t.take()) {
        return t;
    }
    if let Some(t) = all.into_iter().flatten().next() {
        return t;
    }
    if !slide.title.trim().is_empty() {
        return slide.title.clone();
    }
    slide.items().map(|(_, i)| i).find(|i| !matches!(i.what, What::Words { .. })).map(name_of).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::super::content::tests::depositors;
    use super::super::{LayoutKind, SlideBook};
    use super::*;
    use crate::charts::data::MeasureData;
    use crate::charts::spec::MeasureSpec;
    use crate::dashboard::DashItemKind;

    fn slide(what: DashItemKind) -> Slide {
        let mut b = SlideBook::default();
        b.add_deck("D");
        let mut s = b.new_slide(LayoutKind::One, "");
        s.items = vec![Some(b.new_item(What::Item(what)))];
        s.title_from = TitleFrom::Idea(USUAL);
        s
    }

    fn numbers(s: &Slide, d: SlideData) -> Numbers {
        [(s.item(0).unwrap().id.clone(), d)].into()
    }

    fn chart(cats: &[&str], balance: &[f64], rate: &[f64]) -> ChartData {
        let m = |c: &str, agg: ChartAgg| MeasureSpec { column: Some(c.into()), agg, ..Default::default() };
        let mut c = ChartData { categories: cats.iter().map(|s| s.to_string()).collect(), series: vec![String::new()], values: vec![balance.iter().map(|v| Some(*v)).collect()], ..Default::default() };
        c.spec.measures = vec![m("Total_Balance", ChartAgg::Sum), m("Rate", ChartAgg::WeightedAvg)];
        c.extra = vec![MeasureData { values: vec![rate.iter().map(|v| Some(*v)).collect()], ..Default::default() }];
        c
    }

    fn data(c: ChartData) -> SlideData {
        SlideData::Chart { data: Box::new(c), scale: (1.0, 2, String::new()) }
    }

    #[test]
    fn a_chart_gives_three_true_titles() {
        let s = slide(DashItemKind::Chart("c".into()));
        let n = numbers(&s, data(chart(&["Retail", "Corporate", "SME"], &[20.0, 50.0, 30.0], &[4.0, 6.0, 9.25])));
        let [a, b, c] = ideas(&s, &n);
        assert_eq!(a.as_deref(), Some("Corporate holds 50% of Total Balance"));
        assert_eq!(b.as_deref(), Some("Corporate and SME hold 80% of Total Balance"));
        assert_eq!(c.as_deref(), Some("SME has the highest rate, 9.25%"));
        assert_eq!(title_of(&s, &n, &|_| "Name".into()), b.unwrap());
        // before the numbers are there, the item's name stands in
        assert_eq!(title_of(&s, &Numbers::new(), &|_| "Name".into()), "Name");
    }

    #[test]
    fn no_share_is_written_when_it_would_not_be_true() {
        let s = slide(DashItemKind::Chart("c".into()));
        let share = |c: ChartData| ideas(&s, &numbers(&s, data(c)))[0].clone();
        // over dates, with a negative value, of an average, or when the chart leaves names out without an "Other"
        assert_eq!(share(chart(&["Jan 2026", "Feb 2026"], &[1.0, 2.0], &[1.0, 1.0])), None);
        assert_eq!(share(chart(&["A", "B"], &[-1.0, 2.0], &[1.0, 1.0])), None);
        let mut avg = chart(&["A", "B"], &[1.0, 2.0], &[1.0, 1.0]);
        avg.spec.measures[0].agg = ChartAgg::Average;
        assert_eq!(share(avg), None);
        let mut cut = chart(&["A", "B"], &[1.0, 2.0], &[1.0, 1.0]);
        cut.folded_categories = 5;
        assert_eq!(share(cut.clone()), None);
        // with "Other" it counts in the whole, and is never the largest name
        cut.categories.push(OTHER_LABEL.into());
        cut.values[0].push(Some(97.0));
        cut.extra[0].values[0].push(Some(1.0));
        assert_eq!(share(cut).as_deref(), Some("B holds 2% of Total Balance"));
        // a name that starts like a month is no month
        assert!(share(chart(&["Marine", "Mayor Fund"], &[1.0, 2.0], &[1.0, 1.0])).is_some());
    }

    #[test]
    fn a_table_and_a_filter_are_in_the_title() {
        let mut s = slide(DashItemKind::Pivot("p".into()));
        s.filter = Some(super::super::ShowOnly { field: Default::default(), values: vec!["Corporate".into()] });
        let n = numbers(&s, SlideData::Table(Box::new(depositors(4))));
        let [a, _, c] = ideas(&s, &n);
        assert_eq!(a.as_deref(), Some("Name 4 holds 40% of Corporate Balance"));
        assert_eq!(c.as_deref(), Some("Name 4 has the highest rate, 0.40%"));
        s.title_from = TitleFrom::Own;
        s.title = "Mine".into();
        assert_eq!(title_of(&s, &n, &|_| String::new()), "Mine");
    }
}
