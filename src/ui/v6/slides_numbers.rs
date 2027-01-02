//! The numbers of the open deck. Every chart, table and card on a slide is worked out by the dashboard's own path (`dash_request`),
//! with the slide's "Show only" as a page filter, so a slide, the dashboard and the report never disagree. This file asks for what
//! is out of date, turns the answers into what the slides engine draws (`Numbers`), and keeps each slide laid out until something it
//! shows changes.

use crate::ui::dashboard::{HashWriter, ItemView};
use crate::ui::prelude::*;
use micro_parquet::charts::layout::ChartLayout;
use micro_parquet::dashboard::{DashItem, DashItemKind, DashPage, ItemSource, ItemUnit, PageFilter};
use micro_parquet::kpi::{KpiSource, KpiSpec, KpiUnit};
use micro_parquet::slides::content::{plan_of, rest_pivot, slide_data, Numbers, SlideData};
use micro_parquet::slides::scene::{self, Ctx};
use micro_parquet::slides::{Deck, Slide, SlideBook, SlideItem, What};
use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

pub mod words {
    pub const NO_FIELD: &str = "This item does not have the field that \"Show only\" uses, so it can't be shown for";
    pub const FREEZE_WAIT: &str = "The numbers are still being worked out. Freeze again in a moment.";
    pub const ITEM: &str = "Item";
}

/// The open deck as it is drawn: its numbers, and what follows from them.
#[derive(Clone, Debug, Default)]
pub struct DeckView {
    pub numbers: Arc<Numbers>,
    /// Each item's own name.
    pub names: Arc<BTreeMap<String, String>>,
    pub as_of: String,
    /// How many slides each slide of the page takes in the file, the number of its first, and its title.
    pub parts: Vec<usize>,
    pub first: Vec<usize>,
    pub titles: Vec<String>,
    /// The titles written from the numbers each slide can have.
    pub ideas: Vec<[Option<String>; 3]>,
    /// The tables that are too long for their space, by item id; with why, when their rows can't be added up as "Other".
    pub long: BTreeMap<String, Option<&'static str>>,
    /// The slides of the file: (position on the page, part).
    pub out: Vec<(usize, usize)>,
    /// What each slide is drawn from: it is laid out again when this changes.
    keys: Vec<u64>,
}

impl DeckView {
    /// The name an item has on its slide.
    pub fn name(&self, it: &SlideItem) -> String {
        it.name.clone().filter(|n| !n.trim().is_empty()).or_else(|| self.own_name(it)).unwrap_or_else(|| words::ITEM.to_string())
    }

    /// The name of the chart, table or card itself.
    pub fn own_name(&self, it: &SlideItem) -> Option<String> {
        match self.numbers.get(&it.id) {
            Some(SlideData::Kpi(k)) if !k.title.is_empty() => Some(k.title.clone()),
            _ => self.names.get(&it.id).filter(|n| !n.is_empty()).cloned(),
        }
    }

    pub fn ctx<'a>(&'a self, deck: &'a Deck, name_of: &'a dyn Fn(&SlideItem) -> String) -> Ctx<'a> {
        Ctx { deck, numbers: &self.numbers, as_of: &self.as_of, name_of }
    }
}

/// What is kept between frames.
#[derive(Debug, Default)]
pub struct SlidesWork {
    asked: u64,
    answered: u64,
    viewed: u64,
    /// Goes up when the numbers changed.
    pub rev: u64,
    pub view: Arc<DeckView>,
    scenes: HashMap<(String, usize), (u64, Arc<ChartLayout>)>,
}

impl SlidesWork {
    /// The numbers are asked for again on the next frame.
    pub(crate) fn forget(&mut self) {
        self.asked = 0;
    }
}

fn hash_debug(h: &mut DefaultHasher, v: &dyn std::fmt::Debug) {
    let _ = write!(HashWriter(h), "{v:?}");
}

/// The slide's "Show only" as the filter of a page.
fn page_of(s: &Slide) -> DashPage {
    let mut p = DashPage { id: s.id.clone(), ..Default::default() };
    if let Some(f) = &s.filter {
        p.filters.push(f.field.clone());
        p.state.filter_picks[0] = Some(f.values.clone());
    }
    p
}

/// What a slide asks for: (key among the numbers, what, unit).
fn wanted(s: &Slide) -> Vec<(String, DashItem)> {
    let mut out = Vec::new();
    for (_, it) in s.items() {
        match &it.what {
            What::Item(k) => out.push((it.id.clone(), DashItem { id: it.id.clone(), kind: k.clone(), unit: it.unit, ..Default::default() })),
            What::Words { .. } => {
                for (k, name) in it.live_names().into_iter().enumerate() {
                    let id = it.live_key(k);
                    let spec = KpiSpec { title: name.clone(), source: KpiSource::Measure(name), ..Default::default() };
                    out.push((id.clone(), DashItem { id, kind: DashItemKind::Kpi(spec), ..Default::default() }));
                }
            }
        }
    }
    out
}

impl MicroParquetApp {
    fn slides_kpi_unit(&self) -> KpiUnit {
        self.project.dashboard.as_ref().map(|d| d.default_kpi_unit).unwrap_or_default()
    }

    /// Called every frame the page, a window of it or Present is open: asks for what is out of date and brings the view up to date.
    pub(crate) fn slides_tick(&mut self, book: &SlideBook, ctx: &egui::Context) {
        let Some(deck) = book.deck() else { return };
        if deck.as_of && deck.frozen.is_none() {
            self.report_tick();
        }
        let mut h = DefaultHasher::new();
        deck.id.hash(&mut h);
        deck.size.points().0.to_bits().hash(&mut h);
        hash_debug(&mut h, &deck.slides);
        match &deck.frozen {
            Some(f) => (true, &f.at, f.items.len()).hash(&mut h),
            None => {
                self.dash_inputs_hash(&mut h);
                hash_debug(&mut h, &(self.num_format, self.global_decimals, self.slides_kpi_unit()));
                hash_debug(&mut h, &self.project.model.formula_measures);
            }
        }
        let asked = h.finish();
        let ask = asked != self.shell6.slides_page.work.asked;
        if ask && deck.frozen.is_none() {
            for s in &deck.slides {
                let page = page_of(s);
                for (id, item) in wanted(s) {
                    if matches!(item.kind, DashItemKind::Image(_)) {
                        continue;
                    }
                    let Ok(res) = self.dash_resolve(&item) else { continue };
                    let (picks, _) = self.dash_picks_for(&page, res.data_tab.as_deref(), &id);
                    self.dash_request(&id, res, picks, Vec::new());
                }
            }
        }
        let answered = self.slides_answers(deck);
        let work = &mut self.shell6.slides_page.work;
        if ask || answered != work.answered {
            work.asked = asked;
            let (numbers, names) = match &deck.frozen {
                Some(f) => (f.items.clone(), self.slides_names(deck)),
                None => self.slides_numbers(deck),
            };
            // asking for an "Other" changes what is waited for
            let answered = self.slides_answers(deck);
            let work = &mut self.shell6.slides_page.work;
            work.answered = answered;
            work.rev += 1;
            let view = Arc::make_mut(&mut work.view);
            view.numbers = Arc::new(numbers);
            view.names = Arc::new(names);
            ctx.request_repaint();
        }
        self.slides_view(deck, ctx);
    }

    /// Where the answers for a deck stand; it changes when one comes in.
    fn slides_answers(&self, deck: &Deck) -> u64 {
        let mut h = DefaultHasher::new();
        if deck.frozen.is_some() {
            return h.finish();
        }
        let mut add = |id: &str| {
            if let Some(v) = self.dashboard_ui.items.get(id) {
                (id, &v.sig, &v.pending, &v.error, v.data.is_some()).hash(&mut h);
            }
        };
        for s in &deck.slides {
            for (id, _) in wanted(s) {
                add(&id);
                add(&format!("{id}.rest"));
            }
        }
        h.finish()
    }

    fn slides_names(&self, deck: &Deck) -> BTreeMap<String, String> {
        deck.slides.iter().flat_map(wanted).filter_map(|(id, item)| Some((id, self.dash_resolve(&item).ok()?.title))).collect()
    }

    /// The answers as the slides draw them. A number that is being worked out again is left out, so an old one is never shown under
    /// a new footer.
    fn slides_numbers(&mut self, deck: &Deck) -> (Numbers, BTreeMap<String, String>) {
        let usual = self.slides_kpi_unit();
        let (mut out, mut names) = (Numbers::new(), BTreeMap::new());
        for s in &deck.slides {
            let page = page_of(s);
            for (id, item) in wanted(s) {
                if let DashItemKind::Image(i) = &item.kind {
                    names.insert(id.clone(), i.name.clone());
                    out.insert(id, SlideData::Image(Box::new(i.clone())));
                    continue;
                }
                let res = match self.dash_resolve(&item) {
                    Ok(r) => r,
                    Err(e) => {
                        out.insert(id, SlideData::Problem(e));
                        continue;
                    }
                };
                names.insert(id.clone(), res.title.clone());
                let (_, not_reached) = self.dash_picks_for(&page, res.data_tab.as_deref(), &id);
                if let (false, Some(f)) = (not_reached.is_empty(), &s.filter) {
                    out.insert(id, SlideData::Problem(format!("{} {}.", words::NO_FIELD, f.words())));
                    continue;
                }
                let scale = match &item.kind {
                    DashItemKind::Extended(_) => (1.0, 2, String::new()),
                    _ => res.scale.clone().unwrap_or_else(|| micro_parquet::report_html::unit_scale(ItemUnit::default())),
                };
                let kpi = match &item.kind {
                    DashItemKind::Kpi(k) => Some((k, usual)),
                    _ => None,
                };
                if let Some(d) = self.dashboard_ui.items.get(&id).and_then(|v| answer(v, &scale, item.unit, kpi)) {
                    out.insert(id, d);
                }
            }
            self.slides_rest(deck, s, &page, &mut out);
        }
        (out, names)
    }

    /// The "Other" lines of a slide's long tables: the pivot's own total over just the rows that are left out, asked for once the
    /// table itself is there.
    fn slides_rest(&mut self, deck: &Deck, s: &Slide, page: &DashPage, out: &mut Numbers) {
        let rects = s.rects(deck.size);
        for (i, it) in s.items() {
            let (What::Item(kind), Some(space)) = (&it.what, rects.get(i)) else { continue };
            let Some(labels) = plan_of(it, out, space.rect.size(), 0).map(|p| p.rest).filter(|r| !r.is_empty()) else { continue };
            let item = DashItem { id: it.id.clone(), kind: kind.clone(), unit: it.unit, ..Default::default() };
            let Ok(mut res) = self.dash_resolve(&item) else { continue };
            let ItemSource::Pivot { spec, .. } = &mut res.source else { continue };
            let Some(rest) = rest_pivot(spec, &labels) else { continue };
            *spec = rest;
            let key = it.rest_key();
            let (picks, _) = self.dash_picks_for(page, res.data_tab.as_deref(), &it.id);
            self.dash_request(&key, res, picks, Vec::new());
            let scale = micro_parquet::report_html::unit_scale(it.unit.unwrap_or_default());
            match self.dashboard_ui.items.get(&key).and_then(|v| answer(v, &scale, it.unit, None)) {
                Some(SlideData::Table(mut t)) => {
                    t.of = labels;
                    out.insert(key, SlideData::Table(t));
                }
                // no "Other" line: the table says why instead of waiting for it for ever
                Some(SlideData::Problem(m)) => {
                    out.insert(it.id.clone(), SlideData::Problem(m));
                }
                _ => {}
            }
        }
    }

    /// Titles, numbers and parts of the slides, worked out again when the deck or its numbers changed.
    fn slides_view(&mut self, deck: &Deck, ctx: &egui::Context) {
        let as_of = self.report_as_of_text().unwrap_or_default();
        let work = &mut self.shell6.slides_page.work;
        let mut h = DefaultHasher::new();
        (work.rev, &as_of, ctx.pixels_per_point().to_bits(), &deck.id, &deck.font, &deck.footer).hash(&mut h);
        hash_debug(&mut h, &(&deck.size, &deck.look, &deck.cover, &deck.logo, deck.show_logo, deck.number, deck.as_of, &deck.watermark));
        deck.frozen.as_ref().map(|f| (&f.at, &f.as_of)).hash(&mut h);
        let deck_key = h.finish();
        hash_debug(&mut h, &deck.slides);
        let viewed = h.finish();
        if viewed == work.viewed {
            return;
        }
        work.viewed = viewed;
        let mut v = (*work.view).clone();
        v.as_of = as_of;
        let (mut parts, mut first, mut titles, mut keys) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut ideas, mut long) = (Vec::new(), BTreeMap::new());
        {
            let name = |it: &SlideItem| v.name(it);
            let c = v.ctx(deck, &name);
            let mut n = 1;
            for s in &deck.slides {
                let p = c.parts(s);
                let mut h = DefaultHasher::new();
                (deck_key, n).hash(&mut h);
                hash_debug(&mut h, s);
                parts.push(p);
                first.push(n);
                titles.push(c.title(s));
                ideas.push(micro_parquet::slides::titles::ideas(s, c.numbers));
                let rects = s.rects(deck.size);
                for (j, it) in s.items() {
                    let (Some(SlideData::Table(t)), Some(r)) = (c.numbers.get(&it.id), rects.get(j)) else { continue };
                    if micro_parquet::slides::content::plan_of(it, c.numbers, r.rect.size(), 0).is_some_and(|p| p.fit < t.lines.len()) {
                        long.insert(it.id.clone(), t.no_other());
                    }
                }
                keys.push(h.finish());
                n += if s.left_out { 0 } else { p };
            }
        }
        v.out = deck.slides.iter().zip(&parts).enumerate().filter(|(_, (s, _))| !s.left_out).flat_map(|(i, (_, n))| (0..*n).map(move |p| (i, p))).collect();
        (v.parts, v.first, v.titles, v.keys, v.ideas, v.long) = (parts, first, titles, keys, ideas, long);
        work.view = Arc::new(v);
        work.scenes.retain(|(id, _), _| deck.slides.iter().any(|s| &s.id == id));
    }

    /// Slide `i` (part `part` of it) laid out in points, from the store when nothing on it changed.
    pub(crate) fn slide_scene(&mut self, deck: &Deck, i: usize, part: usize, ctx: &egui::Context) -> Option<Arc<ChartLayout>> {
        let s = deck.slides.get(i)?;
        let work = &mut self.shell6.slides_page.work;
        let v = work.view.clone();
        let key = *v.keys.get(i)?;
        let at = (s.id.clone(), part);
        if let Some((k, l)) = work.scenes.get(&at) {
            if *k == key {
                return Some(l.clone());
            }
        }
        let name = |it: &SlideItem| v.name(it);
        let l = Arc::new(scene::slide(&v.ctx(deck, &name), s, part, &crate::ui::chart_render::EguiMeasure(ctx)));
        work.scenes.insert(at, (key, l.clone()));
        Some(l)
    }

    /// Paints slide `i` with its top left corner at `at`, `k` pixels to a point.
    pub(crate) fn paint_slide(&mut self, p: &egui::Painter, deck: &Deck, i: usize, part: usize, at: egui::Pos2, k: f32) {
        let ctx = p.ctx().clone();
        if let Some(l) = self.slide_scene(deck, i, part, &ctx) {
            crate::ui::chart_render::paint_layout(p, &scene::scaled((*l).clone(), k, at.to_vec2()));
        }
    }

    /// The deck's numbers as they are now, to freeze it with; refused while one is still being worked out.
    pub(crate) fn slides_freeze(&self, deck: &Deck) -> Result<micro_parquet::slides::FrozenDeck, String> {
        let v = &self.shell6.slides_page.work.view;
        let name = |it: &SlideItem| v.name(it);
        if micro_parquet::slides::checks::points(&v.ctx(deck, &name)).iter().any(|p| p.text.contains(micro_parquet::slides::checks::STILL_WORKING)) {
            return Err(words::FREEZE_WAIT.to_string());
        }
        // (a slide that is left out is frozen too)
        let missing = deck.slides.iter().flat_map(wanted).any(|(id, _)| !v.numbers.contains_key(&id));
        if missing {
            return Err(words::FREEZE_WAIT.to_string());
        }
        let at = chrono::Local::now().format("%d %b %Y %H:%M").to_string();
        Ok(micro_parquet::slides::FrozenDeck { at, as_of: v.as_of.clone(), items: (*v.numbers).clone() })
    }

    /// The fields "Show only" can use on slide `s`: those of the table its first item reads.
    pub(crate) fn slide_filter_fields(&self, s: &Slide) -> Vec<PageFilter> {
        let Some(tab) = wanted(s).iter().find_map(|(_, item)| self.dash_resolve(item).ok()?.data_tab) else { return Vec::new() };
        let Some(id) = self.dash_index_of_key(&tab).and_then(|i| self.tabs.get(i)).map(|t| t.id) else { return Vec::new() };
        self.dash_field_choices(id).into_iter().map(|(field, model)| PageFilter { id: format!("only.{}", s.id), label: field.clone(), tab: tab.clone(), field, model, ..Default::default() }).collect()
    }

    /// The values of a field, once they are read.
    pub(crate) fn slide_filter_values(&mut self, f: &PageFilter) -> crate::ui::dashboard::FilterValues {
        self.dash_tick_items(&DashPage { filters: vec![f.clone()], ..Default::default() });
        self.dashboard_ui.values.get(&f.id).cloned().unwrap_or_default()
    }
}

/// What the worker answered; `None` while it is being worked out.
fn answer(v: &ItemView, scale: &(f64, usize, String), unit: Option<ItemUnit>, kpi: Option<(&KpiSpec, KpiUnit)>) -> Option<SlideData> {
    if v.pending.is_some() {
        return None;
    }
    match (&v.data, &v.error) {
        (_, Some(e)) => Some(SlideData::Problem(e.clone())),
        (Some(d), None) => Some(slide_data(d, scale, unit, kpi)),
        (None, None) => None,
    }
}
