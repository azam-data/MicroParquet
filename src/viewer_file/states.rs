//! The states a reader can bring an item to: a value of each filter, a click on another item, and the levels gone down.

use super::held::{state_key, Answers};
use crate::dashboard::{ItemData, PageFilter};
use anyhow::{bail, Result};
use std::collections::BTreeSet;

pub type Picks = Vec<(PageFilter, Vec<String>)>;

/// A filter or a click that reaches the item, with the values it can take.
#[derive(Clone, Debug)]
pub struct Axis {
    pub filter: PageFilter,
    pub values: Vec<String>,
    pub is_click: bool,
}

/// The numbers of the item in a state.
pub type Compute<'a> = &'a dyn Fn(&Picks, &[String]) -> Result<ItemData>;

/// The marks a reader can go down from.
fn below(d: &ItemData, depth: usize) -> Vec<String> {
    let ItemData::Chart(c) = d else { return Vec::new() };
    if !c.spec.has_drill() || c.spec.at_last_level() || depth >= c.spec.drill.len() {
        return Vec::new();
    }
    c.categories.iter().filter(|v| crate::charts::spec::ChartSpec::refuse_other(v).is_ok()).cloned().collect()
}

/// The single picks of a filter: each of its values, or a spread of ranges between the smallest and the largest date it has.
fn choices(a: &Axis) -> Vec<Vec<String>> {
    let kind = a.filter.kind;
    if !kind.is_range() {
        return a.values.iter().map(|v| vec![v.clone()]).collect();
    }
    let [lo, hi] = a.values.as_slice() else { return Vec::new() };
    let at = |t: f64| crate::slicers::slider_value(kind, lo, hi, t).unwrap_or_else(|| hi.clone());
    let open = String::new();
    vec![vec![open.clone(), at(0.5)], vec![at(0.5), open], vec![at(0.3), at(0.7)], vec![lo.clone(), lo.clone()]]
}

fn one(a: &Axis, v: &[String]) -> (PageFilter, Vec<String>) {
    (a.filter.clone(), v.to_vec())
}

/// A spread of the states, at most `most`, for the check of the totals: nothing picked, single values, pairs, several ticks, every
/// filter at once, clicks, and the way down to the lowest level, each with and without a pick.
pub fn sample(axes: &[Axis], most: usize, compute: Compute) -> Result<Vec<(Picks, Vec<String>)>> {
    let all: Vec<(&Axis, Vec<Vec<String>>)> = axes.iter().map(|a| (a, choices(a))).collect();
    let mut picks: Vec<Picks> = vec![Vec::new()];
    let filters: Vec<&Axis> = axes.iter().filter(|a| !a.is_click).collect();
    picks.extend(all.iter().flat_map(|(a, v)| v.first().into_iter().chain(v.last().filter(|_| v.len() > 1)).map(|v| vec![one(a, v)]).collect::<Vec<_>>()));
    picks.extend(filters.iter().filter(|a| a.filter.multi && a.values.len() > 2).map(|a| vec![(a.filter.clone(), a.values.iter().step_by(2).cloned().collect())]));
    if filters.len() > 1 {
        picks.push(all.iter().filter(|(a, _)| !a.is_click).filter_map(|(a, v)| v.first().map(|v| one(a, v))).collect());
    }
    for (i, (a, v)) in all.iter().enumerate() {
        for (b, w) in all.iter().skip(i + 1).filter(|(b, _)| !(a.is_click && b.is_click)) {
            if let (Some(x), Some(y)) = (v.last(), w.first()) {
                picks.push(vec![one(a, x), one(b, y)]);
            }
        }
    }
    // the rest of the values, as far as there is room
    let longest = all.iter().map(|(_, v)| v.len()).max().unwrap_or(0);
    let rest: Vec<Picks> = (1..longest.saturating_sub(1)).flat_map(|i| all.iter().filter(move |(_, v)| i + 1 < v.len()).filter_map(move |(a, v)| v.get(i).map(|v| vec![one(a, v)]))).take(most).collect();

    let mut out: Vec<(Picks, Vec<String>)> = Vec::new();
    let mut paths: Vec<Vec<String>> = Vec::new();
    for from_end in [false, true] {
        let mut path: Vec<String> = Vec::new();
        loop {
            let next = below(&compute(&Vec::new(), &path)?, path.len());
            let Some(v) = (if from_end { next.last() } else { next.first() }) else { break };
            path.push(v.clone());
            paths.push(path.clone());
        }
    }
    paths.dedup();
    out.extend(picks.iter().map(|p| (p.clone(), Vec::new())));
    for path in &paths {
        out.extend(picks.iter().take(4).map(|p| (p.clone(), path.clone())));
    }
    out.extend(rest.into_iter().map(|p| (p, Vec::new())));
    out.truncate(most.max(1));
    Ok(out)
}

/// The number of states that go down from nothing picked, at most `most` + 1.
fn count_down(compute: Compute, path: &mut Vec<String>, seen: &mut usize, most: usize) -> Result<()> {
    *seen += 1;
    if *seen > most {
        return Ok(());
    }
    for v in below(&compute(&Vec::new(), path)?, path.len()) {
        path.push(v);
        count_down(compute, path, seen, most)?;
        path.pop();
        if *seen > most {
            break;
        }
    }
    Ok(())
}

fn combined(axes: &[&Axis]) -> Vec<Picks> {
    let mut out: Vec<Picks> = vec![Vec::new()];
    for a in axes {
        let more: Vec<Picks> = out.iter().flat_map(|p| a.values.iter().map(|v| p.iter().cloned().chain([one(a, std::slice::from_ref(v))]).collect())).collect();
        out.extend(more);
    }
    out
}

/// The answer of every state, for an item whose numbers can't be added up from totals. With more than `most`, only one pick at a time,
/// then without the clicks; `now` (the page as it is saved) is always in it. A range has no end of answers: each state is kept with no
/// range and with the ranges of `now`.
pub fn answers(axes: &[Axis], now: &Picks, most: usize, compute: Compute, scrub: impl Fn(&mut ItemData)) -> Result<Answers> {
    let mut levels = 0;
    count_down(compute, &mut Vec::new(), &mut levels, most)?;
    let ranges: Picks = now.iter().filter(|(f, _)| f.kind.is_range()).cloned().collect();
    if !ranges.is_empty() {
        levels *= 2;
    }
    let axes: Vec<&Axis> = axes.iter().filter(|a| !a.filter.kind.is_range()).collect();
    let (clicks, filters): (Vec<&Axis>, Vec<&Axis>) = axes.iter().partition(|a| a.is_click);
    let single = |a: &[&Axis]| a.iter().map(|a| a.values.len()).fold(0usize, usize::saturating_add);
    let product = filters.iter().map(|a| a.values.len().saturating_add(1)).fold(1usize, usize::saturating_mul);
    let fits = |n: usize| n.saturating_mul(levels) <= most;
    let singly = |a: &[&Axis]| -> Vec<Picks> { std::iter::once(Vec::new()).chain(a.iter().flat_map(|a| a.values.iter().map(|v| vec![one(a, std::slice::from_ref(v))]))).collect() };
    let (mut picks, one_pick) = if fits(product.saturating_mul(1 + single(&clicks))) {
        let base = combined(&filters);
        let with_click: Vec<Picks> = base.iter().flat_map(|p| clicks.iter().flat_map(move |a| a.values.iter().map(move |v| p.iter().cloned().chain([one(a, std::slice::from_ref(v))]).collect::<Picks>()))).collect();
        (base.into_iter().chain(with_click).collect::<Vec<_>>(), false)
    } else if fits(1 + single(&filters) + single(&clicks)) {
        (singly(&axes), true)
    } else if fits(1 + single(&filters)) {
        (singly(&filters), true)
    } else {
        bail!("it has more than {most} combinations of levels and filter values, and its numbers can't be added up from smaller ones");
    };
    if !ranges.is_empty() {
        let more: Vec<Picks> = picks.iter().map(|p| p.iter().chain(&ranges).cloned().collect()).collect();
        picks.extend(more);
    }
    picks.push(now.clone());

    let mut out = Answers { list: Vec::new(), one_pick };
    let mut done: BTreeSet<String> = BTreeSet::new();
    for p in picks {
        let mut open: Vec<Vec<String>> = vec![Vec::new()];
        while let Some(path) = open.pop() {
            let key = state_key(&p, &path);
            if !done.insert(key.clone()) {
                continue;
            }
            // a pick that leaves nothing says so on the card, as the author sees it
            let mut d = compute(&p, &path).unwrap_or_else(|e| ItemData::Problem(format!("{e:#}")));
            open.extend(below(&d, path.len()).into_iter().map(|v| path.iter().cloned().chain([v]).collect()));
            scrub(&mut d);
            out.list.push((key, d));
        }
    }
    Ok(out)
}
