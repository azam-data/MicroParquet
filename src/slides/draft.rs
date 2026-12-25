//! "Build from dashboard": a first draft of slides from the items of a dashboard page.

use super::{LayoutKind, Slide, SlideBook, SlideItem, TitleFrom, What, WordSize};
use crate::dashboard::{DashItem, DashItemKind, TextSize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BuildStyle {
    /// KPI cards and charts together, fewer slides.
    #[default]
    LikeDashboard,
    OneEach,
}

pub mod words {
    pub const OVERVIEW: &str = "Overview";
    pub const KEY_FIGURES: &str = "Key figures";
    pub const COMMENTS: &str = "Comments";
}

/// The width of the left side when a chart stands beside something else.
const SPLIT: u8 = 58;

pub struct Build<'a> {
    pub style: BuildStyle,
    /// The title and the line of a title slide first; `None` for none.
    pub cover: Option<(String, String)>,
    /// The items to put on slides with their names, in the dashboard's order.
    pub items: Vec<(&'a DashItem, String)>,
}

fn is_chart(k: &DashItemKind) -> bool {
    matches!(k, DashItemKind::Chart(_) | DashItemKind::TableChart(_) | DashItemKind::Extended(_) | DashItemKind::Image(_))
}

/// A dashboard item as a slide item: the same chart, table or card, with the name and the unit it has there.
pub fn item_of(book: &mut SlideBook, d: &DashItem) -> SlideItem {
    let what = match &d.kind {
        DashItemKind::Text(t) => What::Words {
            text: t.text.clone(),
            size: match t.size {
                TextSize::Small => WordSize::Small,
                TextSize::Medium => WordSize::Medium,
                TextSize::Large | TextSize::Title => WordSize::Large,
            },
        },
        k => What::Item(k.clone()),
    };
    let mut it = book.new_item(what);
    it.name = d.title_override.clone().filter(|t| !t.trim().is_empty());
    it.unit = d.unit;
    it
}

/// The slides, not yet in the deck.
pub fn build(book: &mut SlideBook, b: &Build) -> Vec<Slide> {
    let mut out = Vec::new();
    if let Some((title, sub)) = &b.cover {
        let mut s = book.new_slide(LayoutKind::Title, title);
        s.sub = sub.clone();
        out.push(s);
    }
    let (cards, rest): (Vec<_>, Vec<_>) = b.items.iter().partition(|(d, _)| matches!(d.kind, DashItemKind::Kpi(_)));
    let four = |book: &mut SlideBook, k: usize| -> Vec<Option<SlideItem>> { (0..4).map(|i| cards.get(k * 4 + i).map(|(d, _)| item_of(book, d))).collect() };
    if b.style == BuildStyle::OneEach {
        for k in 0..cards.len().div_ceil(4) {
            let mut s = book.new_slide(LayoutKind::Four, words::KEY_FIGURES);
            s.items = four(book, k);
            out.push(s);
        }
        for (d, name) in rest {
            out.push(one(book, d, name));
        }
        return out;
    }
    let (mut charts, others): (Vec<_>, Vec<_>) = rest.into_iter().partition(|(d, _)| is_chart(&d.kind));
    if !cards.is_empty() {
        let two: Vec<_> = charts.drain(..charts.len().min(2)).collect();
        let mut s = book.new_slide(if two.len() > 1 { LayoutKind::Cards2 } else { LayoutKind::Cards1 }, words::OVERVIEW);
        s.items = four(book, 0);
        s.items.extend(two.iter().map(|(d, _)| Some(item_of(book, d))));
        s.items.resize(s.layout.spaces(s.split).len(), None);
        out.push(s);
        // the cards after the first four
        for k in 1..cards.len().div_ceil(4) {
            let mut s = book.new_slide(LayoutKind::Four, words::KEY_FIGURES);
            s.items = four(book, k);
            out.push(s);
        }
    }
    let list: Vec<_> = charts.into_iter().chain(others).collect();
    for pair in list.chunks(2) {
        let mut pair = pair.to_vec();
        pair.sort_by_key(|(d, _)| matches!(d.kind, DashItemKind::Text(_)));
        if let [(d, name)] = pair.as_slice() {
            out.push(one(book, d, name));
            continue;
        }
        let mut s = book.new_slide(LayoutKind::Two, "");
        s.split = SPLIT;
        s.items = pair.iter().map(|(d, _)| Some(item_of(book, d))).collect();
        head(&mut s, pair.first().map(|(d, n)| (*d, n.as_str())));
        out.push(s);
    }
    out
}

/// The first item gives the slide its title, so its name is not written twice.
fn head(s: &mut Slide, first: Option<(&DashItem, &str)>) {
    let Some((d, name)) = first else { return };
    if matches!(d.kind, DashItemKind::Text(_)) {
        s.title = words::COMMENTS.to_string();
        return;
    }
    s.title = name.to_string();
    s.title_from = TitleFrom::Own;
    if let Some(it) = s.item_mut(0) {
        it.head = false;
    }
}

fn one(book: &mut SlideBook, d: &DashItem, name: &str) -> Slide {
    let mut s = book.new_slide(LayoutKind::One, "");
    s.items = vec![Some(item_of(book, d))];
    head(&mut s, Some((d, name)));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<DashItem> {
        let it = |id: &str, kind: DashItemKind| DashItem { id: id.into(), kind, ..Default::default() };
        let mut v: Vec<DashItem> = (0..5).map(|i| it(&format!("k{i}"), DashItemKind::Kpi(Default::default()))).collect();
        v.push(it("text", DashItemKind::Text(crate::dashboard::TextSpec { text: "Words".into(), ..Default::default() })));
        v.extend((0..3).map(|i| it(&format!("c{i}"), DashItemKind::Chart(format!("chart{i}")))));
        v.push(it("p", DashItemKind::Pivot("piv".into())));
        v
    }

    fn made(style: BuildStyle) -> Vec<(LayoutKind, String, usize)> {
        let list = items();
        let mut b = SlideBook::default();
        b.add_deck("D");
        let s = build(&mut b, &Build { style, cover: Some(("Book".into(), "Position".into())), items: list.iter().map(|d| (d, d.id.clone())).collect() });
        // every item is on exactly one slide, each with a name of its own
        let mut ids: Vec<&str> = s.iter().flat_map(|s| s.items().map(|(_, i)| i.id.as_str())).collect();
        assert_eq!(ids.len(), list.len());
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), list.len());
        s.iter().map(|s| (s.layout, s.title.clone(), s.items().count())).collect()
    }

    #[test]
    fn like_the_dashboard_puts_cards_and_charts_together() {
        assert_eq!(
            made(BuildStyle::LikeDashboard),
            vec![(LayoutKind::Title, "Book".into(), 0), (LayoutKind::Cards2, "Overview".into(), 6), (LayoutKind::Four, "Key figures".into(), 1), (LayoutKind::Two, "c2".into(), 2), (LayoutKind::One, "p".into(), 1)]
        );
    }

    #[test]
    fn one_each_gives_every_item_its_slide() {
        let m = made(BuildStyle::OneEach);
        assert_eq!(m.iter().map(|x| x.0).collect::<Vec<_>>(), [vec![LayoutKind::Title, LayoutKind::Four, LayoutKind::Four], vec![LayoutKind::One; 5]].concat());
        assert_eq!(m[3].1, "Comments");
    }
}
