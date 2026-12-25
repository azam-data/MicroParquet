//! "Check slides": what to look at before the deck is saved.

use super::content::{self, SlideData};
use super::scene::{self, Ctx};
use super::{spec, SlideItem, What};

/// The words of a point about a number that is not there yet.
pub const STILL_WORKING: &str = "still being worked out";

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    /// The slide's position on the page.
    pub slide: usize,
    /// To look at; `false` is for information.
    pub bad: bool,
    /// "has no title": the words after "Slide n".
    pub text: String,
}

fn point(slide: usize, bad: bool, text: impl Into<String>) -> Point {
    Point { slide, bad, text: text.into() }
}

/// Everything to say about the slides that go into the file, in their order.
pub fn points(ctx: &Ctx) -> Vec<Point> {
    let mut out = Vec::new();
    let (w, _) = ctx.deck.size.points();
    for (i, s) in ctx.deck.slides.iter().enumerate().filter(|(_, s)| !s.left_out) {
        let title = ctx.title(s);
        if title.trim().is_empty() {
            out.push(point(i, true, "has no title"));
        }
        if s.layout.is_plain() {
            continue;
        }
        let rects = s.rects(ctx.deck.size);
        match rects.iter().enumerate().filter(|(j, _)| s.item(*j).is_none()).count() {
            0 => {}
            1 => out.push(point(i, true, "has an empty space")),
            n => out.push(point(i, true, format!("has {n} empty spaces"))),
        }
        let parts = ctx.parts(s);
        if parts > 1 {
            out.push(point(i, false, format!("has a long table, so it becomes {parts} slides")));
        }
        if content::wide(&title, spec::TITLE_PT, true) > w - spec::EDGE - spec::TITLE_RIGHT {
            out.push(point(i, true, "has a title longer than one line"));
        }
        for (j, it) in s.items() {
            let Some(r) = rects.get(j) else { continue };
            if let Some(p) = item_point(ctx, it, r.rect.size()) {
                out.push(point(i, true, p));
            }
        }
    }
    out
}

fn item_point(ctx: &Ctx, it: &SlideItem, room: egui::Vec2) -> Option<String> {
    if let What::Words { size, .. } = &it.what {
        let text = scene::live_text(it, ctx.numbers);
        if text.trim().is_empty() {
            return Some("has an empty text box".into());
        }
        for (k, n) in it.live_names().iter().enumerate() {
            match ctx.numbers.get(&it.live_key(k)) {
                Some(SlideData::Problem(_)) => return Some(format!("has a live number that is not in this project: {n}")),
                None => return Some(format!("has a live number that is still being worked out: {n}")),
                _ => {}
            }
        }
        let (_, h) = scene::word_lines(&text, size.points(), room.x, &content::wide);
        return (h > room.y + 2.0).then(|| "has more text than fits".into());
    }
    let name = (ctx.name_of)(it);
    match ctx.numbers.get(&it.id) {
        None if ctx.deck.frozen.is_some() => Some(format!("has an item added after the deck was frozen: {name}")),
        None => Some(format!("is still being worked out: {name}")),
        Some(SlideData::Problem(m)) => Some(format!("can't show {name}: {m}")),
        Some(SlideData::Kpi(k)) if k.blank => Some(format!("has a card with no number: {name}")),
        Some(SlideData::Table(_)) => {
            let p = content::plan_of(it, ctx.numbers, room, 0)?;
            p.pending.then(|| if ctx.deck.frozen.is_some() { format!("can't show {name}: {}", content::words::FREEZE_AGAIN) } else { format!("is still being worked out: {name}") })
        }
        _ => None,
    }
}

/// Whether the rows of every table on the slides, "Other" among them, add up to its total. `None` when no table has both.
pub fn tables_add_up(ctx: &Ctx) -> Option<bool> {
    let mut seen = false;
    for s in ctx.deck.slides.iter().filter(|s| !s.left_out) {
        let rects = s.rects(ctx.deck.size);
        for (j, it) in s.items() {
            let (Some(SlideData::Table(t)), Some(r)) = (ctx.numbers.get(&it.id), rects.get(j)) else { continue };
            // a table with groups has lines that are sums of others
            if t.fields.len() != 1 {
                continue;
            }
            for k in (0..t.names.len()).filter(|k| t.additive.get(*k).copied().unwrap_or(false)) {
                let Some(total) = t.total.as_ref().and_then(|x| x.nums.get(k).copied().flatten()) else { continue };
                let Some(first) = content::plan_of(it, ctx.numbers, r.rect.size(), 0) else { continue };
                if first.pending {
                    continue;
                }
                let one_group = t.long(it.long) == super::LongTable::Top;
                let lines: Vec<content::Line> = if one_group { first.lines } else { t.lines.clone() };
                let sum: f64 = lines.iter().filter_map(|l| l.nums.get(k).copied().flatten()).sum();
                seen = true;
                if (sum - total).abs() > 0.005_f64.max(total.abs() * 1e-9) {
                    return Some(false);
                }
            }
        }
    }
    seen.then_some(true)
}

#[cfg(test)]
mod tests {
    use super::super::content::tests::depositors;
    use super::super::content::Numbers;
    use super::super::{LayoutKind, LongTable, SlideBook, WordSize};
    use super::*;
    use crate::dashboard::DashItemKind;

    #[test]
    fn every_point_is_found() {
        let mut b = SlideBook::default();
        b.add_deck("D");
        let title = b.new_slide(LayoutKind::Title, "");
        let two = b.new_slide(LayoutKind::Two, &"A very long title that never fits on the one line it has ".repeat(3));
        let table = b.new_slide(LayoutKind::Three, "Table");
        let mut out = b.new_slide(LayoutKind::One, "");
        out.left_out = true;
        b.insert(None, vec![title, two, table, out]);
        b.add_item(1, None, What::Words { text: "Many words. ".repeat(200), size: WordSize::Large }, "");
        b.add_item(2, None, What::Item(DashItemKind::Pivot("p".into())), "P");
        let id = {
            let it = b.deck_mut().unwrap().slides[2].item_mut(0).unwrap();
            it.long = LongTable::Next;
            it.id.clone()
        };
        let n: Numbers = [(id, SlideData::Table(Box::new(depositors(20))))].into();
        let name = |_: &SlideItem| "Depositors".to_string();
        let ctx = Ctx { deck: b.deck().unwrap(), numbers: &n, as_of: "", name_of: &name };
        let got: Vec<(usize, bool, String)> = points(&ctx).into_iter().map(|p| (p.slide, p.bad, p.text)).collect();
        let want = [(0, true, "has no title"), (1, true, "has an empty space"), (1, true, "has a title longer than one line"), (1, true, "has more text than fits"), (2, true, "has 2 empty spaces"), (2, false, "has a long table, so it becomes 2 slides")];
        assert_eq!(got, want.map(|(a, b, c)| (a, b, c.to_string())).to_vec());
        assert_eq!(tables_add_up(&ctx), Some(true));
        // a total that is not the sum of its rows is said, never passed over
        let mut bad = depositors(20);
        bad.total.as_mut().unwrap().nums[0] = Some(211.0);
        let wrong: Numbers = n.keys().map(|k| (k.clone(), SlideData::Table(Box::new(bad.clone())))).collect();
        assert_eq!(tables_add_up(&Ctx { numbers: &wrong, ..ctx }), Some(false));
    }
}
