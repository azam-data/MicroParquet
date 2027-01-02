//! Renderer A of the chart studio (Phase 7 C1): the in-app painter. The geometry is worked out by
//! `micro_parquet::charts::layout` (one rectangle per mark, one per text, every collision checked);
//! this file draws it with the egui painter at the window's scale, in light and dark, and adds the
//! interaction: an outline and tooltip on the mark under the pointer, a crosshair with every series'
//! value on lines and areas, and the Table view. The app draws it itself: egui_plot cannot meet the mark
//! specs (rounded data-ends, 2 px gaps, collision-checked labels).

use crate::ui::prelude::*;
use micro_parquet::charts::data::{ChartData, MarkRef};
use micro_parquet::charts::layout::{hit_target, hit_test, layout_chart, tooltip_rect, ChartLayout, Face, Hover, LayoutOpts, Measure, Prim, TOOLTIP_PADDING};
use micro_parquet::charts::tokens as ct;
use std::cell::{Cell, RefCell};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

thread_local! {
    static LAYOUT_CALL_COUNT: Cell<u64> = const { Cell::new(0) };
}

/// Number of `layout_chart` invocations performed on the current thread since last reset.
#[cfg(test)]
pub fn chart_layout_call_count() -> u64 {
    LAYOUT_CALL_COUNT.with(|c| c.get())
}

/// Resets the thread-local `layout_chart` call counter (for deterministic DS3 performance tests).
#[cfg(test)]
pub fn reset_chart_layout_call_count() {
    LAYOUT_CALL_COUNT.with(|c| c.set(0));
}

/// Clears the thread-local chart layout cache (for deterministic DS3 cache tests).
pub fn clear_chart_layout_cache() {
    CHART_CACHE.with(|c| {
        let mut cache = c.borrow_mut();
        cache.layouts.clear();
        cache.needed_heights.clear();
    });
}

/// DS8.3: Builds a concise screen-reader summary of a painted chart (kind, title/measure, categories, series).
pub fn chart_accessible_summary(data: &ChartData) -> String {
    let title = if !data.spec.title.is_empty() {
        data.spec.title.clone()
    } else {
        data.measure_names
            .first()
            .cloned()
            .unwrap_or_else(|| "Chart".to_string())
    };
    let n_cat = data.categories.len();
    let n_ser = data.series.len().max(1);
    format!(
        "{:?} chart: {} ({} categories, {} series, {} rows)",
        data.spec.kind, title, n_cat, n_ser, data.total_rows
    )
}

#[derive(Default)]
struct ChartCache {
    layouts: HashMap<LayoutCacheKey, Arc<ChartLayout>>,
    needed_heights: HashMap<HeightCacheKey, f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct HeightCacheKey {
    data_hash: u64,
    opts_hash: u64,
    theme_hash: u64,
    width_q: i32,
    avail_h_q: i32,
    ppp_q: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct LayoutCacheKey {
    data_hash: u64,
    opts_hash: u64,
    theme_hash: u64,
    min_x_q: i32,
    min_y_q: i32,
    width_q: i32,
    height_q: i32,
    ppp_q: u32,
}

thread_local! {
    static CHART_CACHE: RefCell<ChartCache> = RefCell::new(ChartCache::default());
}

struct HashWriter<'a>(&'a mut DefaultHasher);
impl std::fmt::Write for HashWriter<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write(s.as_bytes());
        Ok(())
    }
}

fn hash_chart_data(data: &ChartData) -> u64 {
    let mut h = DefaultHasher::new();
    let _ = write!(HashWriter(&mut h), "{:?}", data.spec);
    data.categories.hash(&mut h);
    data.series.hash(&mut h);
    data.values.len().hash(&mut h);
    for row in &data.values {
        row.len().hash(&mut h);
        for v in row {
            match v {
                Some(x) => {
                    1u8.hash(&mut h);
                    x.to_bits().hash(&mut h);
                }
                None => 0u8.hash(&mut h),
            }
        }
    }
    data.total_rows.hash(&mut h);
    data.distinct_categories.hash(&mut h);
    data.folded_categories.hash(&mut h);
    data.notes.hash(&mut h);
    data.measure_names.hash(&mut h);
    data.extra.len().hash(&mut h);
    for e in &data.extra {
        e.values.len().hash(&mut h);
        for r in &e.values {
            for v in r {
                v.map(f64::to_bits).hash(&mut h);
            }
        }
    }
    data.size.is_some().hash(&mut h);
    if let Some(sz) = &data.size {
        for r in &sz.values {
            for v in r {
                v.map(f64::to_bits).hash(&mut h);
            }
        }
    }
    data.facets.len().hash(&mut h);
    for f in &data.facets {
        let _ = write!(HashWriter(&mut h), "{:?}", f);
    }
    data.points.len().hash(&mut h);
    for p in &data.points {
        p.x.to_bits().hash(&mut h);
        p.y.to_bits().hash(&mut h);
        p.size.map(f64::to_bits).hash(&mut h);
        p.series.hash(&mut h);
    }
    data.points_total.hash(&mut h);
    data.hist.is_some().hash(&mut h);
    if let Some(hist) = &data.hist {
        let _ = write!(HashWriter(&mut h), "{:?}", hist);
    }
    data.boxes.len().hash(&mut h);
    for b in &data.boxes {
        let _ = write!(HashWriter(&mut h), "{:?}", b);
    }
    h.finish()
}

fn hash_layout_opts(opts: &LayoutOpts) -> u64 {
    let mut h = DefaultHasher::new();
    opts.dark.hash(&mut h);
    opts.divisor.to_bits().hash(&mut h);
    opts.decimals.hash(&mut h);
    opts.unit.hash(&mut h);
    opts.bare.hash(&mut h);
    let _ = write!(HashWriter(&mut h), "{:?}", opts.colours);
    h.finish()
}

fn hash_active_theme(dark: bool) -> u64 {
    let mut h = DefaultHasher::new();
    let pal = micro_parquet::design::active_palette(dark);
    let custom = micro_parquet::design::is_custom_theme_active();
    custom.hash(&mut h);
    let _ = write!(HashWriter(&mut h), "{:?}", pal);
    let _ = write!(HashWriter(&mut h), "{:?}", micro_parquet::charts::colours::house::list());
    h.finish()
}

/// Measures text with the real fonts (Source Sans 3 regular and semibold).
pub struct EguiMeasure<'a>(pub &'a egui::Context);

pub fn chart_font(pt: f32, face: Face) -> egui::FontId {
    match face {
        Face::Regular => egui::FontId::new(pt, egui::FontFamily::Proportional),
        Face::Semibold => egui::FontId::new(pt, theme::family_semibold()),
        Face::Bold => egui::FontId::new(pt, theme::family_bold()),
    }
}

impl Measure for EguiMeasure<'_> {
    fn size(&self, text: &str, pt: f32, semibold: bool) -> egui::Vec2 {
        let font = chart_font(pt, if semibold { Face::Semibold } else { Face::Regular });
        self.0.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE).size())
    }
}

/// What `show_chart` drew (the render tests read it).
/// Read only by the screen tests (R17: kept out of the zero-warnings count without hiding anything else).
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug)]
pub struct ChartShown {
    pub layout: Arc<ChartLayout>,
    /// The whole chart, in screen coordinates.
    pub rect: egui::Rect,
    pub hover: Option<Hover>,
    /// The tooltip box, when one is shown.
    pub tooltip: Option<egui::Rect>,
    /// What a click or the right-click menu asked for this frame (W6); the caller carries it out.
    pub action: Option<ChartAction>,
}

/// What a click on a mark may do where a chart is drawn (Phase 8 W6). `None` passed to `show_chart_with` means the chart is
/// only looked at, as before.
#[derive(Clone, Debug, Default)]
pub struct DrillCtx {
    /// The kind of chart can be clicked (a scatter, a histogram, a box plot and a waterfall cannot).
    pub kind_ok: bool,
    /// The chart has drill levels, so its tooltip says what a click does.
    pub has_drill: bool,
    /// A click goes one level down: there is a level below.
    pub can_down: bool,
    /// The level below, for the tooltip.
    pub next_level: String,
    /// Why "Show rows" cannot open a tab (shown on the greyed menu item); `None` when it can.
    pub rows_unavailable: Option<String>,
    /// Why nothing here can change the chart (a chart tab that cannot be calculated again): every menu item is greyed with it.
    pub blocked: Option<String>,
    /// The chart is an item on a dashboard page (Phase 10 D3): a click filters the page, and the menu has "Drill down" and
    /// "Filter the page by this" only (the numbers of the chart's tab are not changed from a page).
    pub page: bool,
    /// v6 V1: a left click does not drill (the Visuals page's "↓" is off); the right-click menu still does.
    pub click_off: bool,
}

/// What a click or a menu item asked for, with the mark it was on.
#[derive(Clone, Debug, PartialEq)]
pub enum ChartAction {
    DrillDown(MarkRef),
    ShowRows(MarkRef),
    Keep(MarkRef),
    Exclude(MarkRef),
    /// The colour picker for the item the mark stands for (Phase 8 W7).
    Colour(MarkRef),
    /// A click on a dashboard item: the page is filtered by this mark (Phase 10 D3).
    CrossFilter(MarkRef),
    /// A dashboard item: go to the chart's own tab in the main view.
    OpenSource,
}

/// The layout of the chart last shown under `id` (tests, and the "Open as tab" / save paths).
pub fn last_shown(ctx: &egui::Context, id: egui::Id) -> Option<ChartShown> {
    ctx.data(|d| d.get_temp::<ChartShown>(id))
}

fn round(r: [f32; 4]) -> egui::epaint::CornerRadiusF32 {
    egui::epaint::CornerRadiusF32 { nw: r[0], ne: r[1], sw: r[2], se: r[3] }
}

/// A layout laid out at the origin, moved by `delta` onto the screen (the extended chart forms are laid out from (0, 0)).
pub fn layout_moved(mut l: ChartLayout, delta: egui::Vec2) -> ChartLayout {
    use micro_parquet::charts::layout::Prim;
    l.rect = l.rect.translate(delta);
    for p in &mut l.prims {
        match p {
            Prim::Rect { rect: r, .. } => *r = r.translate(delta),
            Prim::Line { a, b, .. } => {
                *a += delta;
                *b += delta;
            }
            Prim::Tris { tris, .. } => {
                for t in tris {
                    for v in t {
                        *v += delta;
                    }
                }
            }
            Prim::Flat { tris, outline, .. } => tris.iter_mut().flatten().chain(outline.iter_mut().flatten()).for_each(|v| *v += delta),
            Prim::Circle { c, .. } | Prim::Outline { c, .. } => *c += delta,
            Prim::Image { rect, .. } => *rect = rect.translate(delta),
        }
    }
    for t in &mut l.texts {
        t.rect = t.rect.translate(delta);
    }
    l
}

#[cfg(test)]
thread_local! {
    /// The pictures made into textures, by texture name, so the screenshot tool can draw them.
    static TEST_PICTURES: std::cell::RefCell<std::collections::HashMap<String, ::image::RgbaImage>> = Default::default();
}

#[cfg(test)]
pub(crate) fn picture_for_test(name: &str) -> Option<::image::RgbaImage> {
    TEST_PICTURES.with(|m| m.borrow().get(name).cloned())
}

/// v6 P3: a Python chart's picture as a texture, decoded once per picture (kept by the hash of its bytes).
fn picture_texture(ctx: &egui::Context, pic: &micro_parquet::dashboard::ImageSpec) -> Option<egui::TextureId> {
    picture_at(ctx, pic, u32::MAX)
}

/// The picture at most `side` pixels wide and high: one drawn much smaller than it is would lose its thin lines.
pub(crate) fn picture_at(ctx: &egui::Context, pic: &micro_parquet::dashboard::ImageSpec, side: u32) -> Option<egui::TextureId> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (&pic.png_b64, side).hash(&mut h);
    let id = egui::Id::unique(("python_chart_picture", h.finish()));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(t.id());
    }
    let img = pic.png().ok().and_then(|b| ::image::load_from_memory(&b).ok())?;
    // a picture larger than the screen's biggest texture is made to fit it (the drawn size is the layout's, not the picture's)
    let max = ctx.input(|i| i.max_texture_side).max(1) as u32;
    let max = max.min(side.max(1));
    let img = if img.width().max(img.height()) > max { img.resize(max, max, ::image::imageops::FilterType::Triangle) } else { img }.to_rgba8();
    let colour = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    let name = format!("python-chart-{}", h.finish());
    #[cfg(test)]
    TEST_PICTURES.with(|m| m.borrow_mut().insert(name.clone(), img.clone()));
    let tex = ctx.load_texture(name, colour, egui::TextureOptions::LINEAR);
    let tid = tex.id();
    ctx.data_mut(|d| d.insert_temp(id, tex));
    Some(tid)
}

/// Paints a finished layout.
pub fn paint_layout(painter: &egui::Painter, l: &ChartLayout) {
    let full = egui::Rect::from_min_size(l.rect.min, egui::vec2(l.rect.width(), l.needed_height.max(l.rect.height())));
    let bg = if l.surface == theme::hex(ct::INK_LIGHT.surface) {
        theme::hex(ct::tile_surface(false))
    } else if l.surface == theme::hex(ct::INK_DARK.surface) {
        theme::hex(ct::tile_surface(true))
    } else {
        l.surface
    };
    painter.rect_filled(full, 0.0, bg);
    let grid_light = theme::hex(ct::INK_LIGHT.grid);
    let grid_dark = theme::hex(ct::INK_DARK.grid);
    let mut i = 0;
    while i < l.prims.len() {
        match &l.prims[i] {
            Prim::Rect { rect, fill, round: r } => {
                painter.rect_filled(*rect, round(*r), *fill);
                i += 1;
            }
            Prim::Line { a, b, w, col } => {
                // DS2.1: quiet horizontal gridlines at 60% alpha.
                let is_grid = *col == grid_light || *col == grid_dark;
                let stroke_col = if is_grid { col.linear_multiply(0.60) } else { *col };
                let stroke = egui::Stroke::new(*w, stroke_col);
                // DS3.2: batch consecutive connected segments of the same stroke into one polyline shape.
                let mut pts = vec![*a, *b];
                let mut j = i + 1;
                while j < l.prims.len() {
                    if let Prim::Line { a: na, b: nb, w: nw, col: ncol } = &l.prims[j] {
                        if (*nw - *w).abs() < 1e-4 && *ncol == *col && (*na - *pts.last().unwrap()).length_sq() < 1e-4 {
                            pts.push(*nb);
                            j += 1;
                            continue;
                        }
                    }
                    break;
                }
                if pts.len() == 2 {
                    painter.line_segment([pts[0], pts[1]], stroke);
                } else {
                    painter.add(egui::Shape::line(pts, stroke));
                }
                i = j;
            }
            Prim::Tris { tris, fill } => {
                // DS2.1: soft vertical gradient under translucent area fills (full alpha at top, fading toward baseline).
                let (mut y_min, mut y_max) = (f32::MAX, f32::MIN);
                if fill.a() < 250 {
                    for tri in tris {
                        for v in tri {
                            y_min = y_min.min(v.y);
                            y_max = y_max.max(v.y);
                        }
                    }
                }
                let span = (y_max - y_min).max(1.0);
                let mut mesh = egui::epaint::Mesh::default();
                for t in tris {
                    let base = mesh.vertices.len() as u32;
                    for v in t {
                        let c = if fill.a() < 250 {
                            let frac = ((v.y - y_min) / span).clamp(0.0, 1.0);
                            let a = ((fill.a() as f32) * (1.15 - 0.85 * frac)).round().clamp(8.0, 255.0) as u8;
                            egui::Color32::from_rgba_unmultiplied(fill.r(), fill.g(), fill.b(), a)
                        } else {
                            *fill
                        };
                        mesh.colored_vertex(*v, c);
                    }
                    mesh.add_triangle(base, base + 1, base + 2);
                }
                painter.add(egui::Shape::mesh(mesh));
                i += 1;
            }
            Prim::Flat { tris, fill, .. } => {
                let mut mesh = egui::epaint::Mesh::default();
                for t in tris {
                    let base = mesh.vertices.len() as u32;
                    for v in t {
                        mesh.colored_vertex(*v, *fill);
                    }
                    mesh.add_triangle(base, base + 1, base + 2);
                }
                painter.add(egui::Shape::mesh(mesh));
                i += 1;
            }
            Prim::Circle { c, r, fill, ring } => {
                if let Some((w, col)) = ring {
                    painter.circle_filled(*c, *r + *w, *col);
                }
                painter.circle_filled(*c, *r, *fill);
                i += 1;
            }
            Prim::Outline { c, r, w, col } => {
                painter.circle_stroke(*c, *r, egui::Stroke::new(*w, *col));
                i += 1;
            }
            Prim::Image { rect, pic } => {
                if let Some(tex) = picture_texture(painter.ctx(), pic) {
                    painter.image(tex, *rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                }
                i += 1;
            }
        }
    }
    for t in &l.texts {
        let font = chart_font(t.pt, t.face);
        if t.angle != 0.0 {
            // turned about the corner it starts at
            let galley = painter.layout_no_wrap(t.text.clone(), font, t.colour);
            let pos = t.turned_corner(galley.size().x, galley.size().y);
            painter.add(egui::epaint::TextShape::new(pos, galley, t.colour).with_angle(t.angle));
        } else if t.text.contains('\n') {
            // a label on two lines: each line centred
            let mut job = egui::text::LayoutJob::single_section(t.text.clone(), egui::TextFormat::simple(font, t.colour));
            job.halign = egui::Align::Center;
            let galley = painter.layout_job(job);
            painter.galley(egui::pos2(t.rect.center().x, t.rect.top()), galley, t.colour);
        } else {
            painter.text(t.rect.left_top(), egui::Align2::LEFT_TOP, &t.text, font, t.colour);
        }
    }
}

/// The tooltip box and the outline or crosshair of the hovered mark, in a layer above everything.
fn paint_hover(ctx: &egui::Context, id: egui::Id, l: &ChartLayout, h: &Hover, pos: egui::Pos2) -> egui::Rect {
    let ink = ct::ink(l.dark);
    let rgb = theme::hex;
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, id.with("hover")));
    if let Some(r) = h.rect {
        painter.rect_stroke(r.expand(ct::GRID_PX), egui::epaint::CornerRadiusF32::same(ct::BAR_RADIUS_PX), egui::Stroke::new(ct::LINE_PX, rgb(ink.ink)), egui::StrokeKind::Middle);
    }
    if let Some((x, y0, y1)) = h.cross {
        painter.line_segment([egui::pos2(x, y0), egui::pos2(x, y1)], egui::Stroke::new(ct::GRID_PX, rgb(ink.muted)));
    }
    let galley = ctx.fonts_mut(|f| f.layout(h.tip.clone(), chart_font(ct::LABEL_PT, Face::Regular), rgb(ink.ink), theme::CHART_TOOLTIP_W));
    let size = galley.size() + egui::vec2(TOOLTIP_PADDING * 2.0, TOOLTIP_PADDING * 2.0);
    let bounds = egui::Rect::from_min_max(l.rect.min, egui::pos2(l.rect.right(), l.rect.top() + l.needed_height.max(l.rect.height())));
    let box_rect = tooltip_rect(pos, size, bounds.union(egui::Rect::from_min_size(pos, egui::Vec2::ZERO)));
    painter.rect(box_rect, egui::epaint::CornerRadiusF32::same(ct::BAR_RADIUS_PX), rgb(ink.surface), egui::Stroke::new(ct::GRID_PX, rgb(ink.baseline)), egui::StrokeKind::Middle);
    painter.galley(box_rect.min + egui::vec2(TOOLTIP_PADDING, TOOLTIP_PADDING), galley, rgb(ink.ink));
    box_rect
}

/// Draws a finished layout (made for a `rect` at 0, 0) in `rect`, and the numbers of the mark under the pointer.
pub fn paint_with_tips(ui: &egui::Ui, id: egui::Id, rect: egui::Rect, layout: ChartLayout) {
    let l = layout_moved(layout, rect.min.to_vec2());
    paint_layout(&ui.painter_at(rect), &l);
    if let Some(pos) = ui.input(|i| i.pointer.hover_pos()).filter(|p| rect.contains(*p) && ui.rect_contains_pointer(rect)) {
        if let Some(h) = hit_test(&l, pos) {
            paint_hover(ui.ctx(), id, &l, &h, pos);
        }
    }
}

/// Draws the chart in the space the ui has (`height` if given), with hover. Facet charts that need more
/// height than there is make the ui taller (put the chart in a vertical scroll area).
#[cfg(test)]
pub fn show_chart(ui: &mut egui::Ui, id: egui::Id, data: &ChartData, opts: &LayoutOpts, height: Option<f32>) -> ChartShown {
    show_chart_with(ui, id, data, opts, height, None)
}

/// `show_chart` with clicks: a click on a mark drills one level down, a right-click opens the menu (Drill down, Show rows,
/// Keep only this, Exclude this). What was asked for comes back in `ChartShown::action`.
pub fn show_chart_with(ui: &mut egui::Ui, id: egui::Id, data: &ChartData, opts: &LayoutOpts, height: Option<f32>, drill: Option<&DrillCtx>) -> ChartShown {
    let ctx = ui.ctx().clone();
    let m = EguiMeasure(&ctx);
    let width = ui.available_width().max(theme::CHART_MIN_W);
    // linked panels each need the least height of one chart (a scrolling panel then scrolls to the rest)
    let floor = (theme::CHART_MIN_H * data.spec.panels.len().max(1) as f32).min(theme::CHART_MAX_H);
    let avail_h = height.unwrap_or_else(|| ui.available_height().clamp(floor, theme::CHART_MAX_H));

    let data_hash = hash_chart_data(data);
    let opts_hash = hash_layout_opts(opts);
    // (a chart sized for a view box (v6 V2, Visuals) is cached apart from the same chart elsewhere)
    let theme_hash = hash_active_theme(opts.dark) ^ (micro_parquet::charts::tokens::view_box_w().to_bits() as u64).rotate_left(29);
    let ppp_q = (ctx.pixels_per_point() * 100.0).round() as u32;
    let width_q = width.round() as i32;
    let avail_h_q = avail_h.round() as i32;

    let h_key = HeightCacheKey { data_hash, opts_hash, theme_hash, width_q, avail_h_q, ppp_q };
    // Small multiples can need more height than they were given; cache the probed needed_height
    // so steady-state frames make 0 layout_chart calls instead of 2.
    let needed_h = if data.facets.is_empty() {
        avail_h
    } else if let Some(cached_h) = CHART_CACHE.with(|c| c.borrow().needed_heights.get(&h_key).copied()) {
        cached_h
    } else {
        LAYOUT_CALL_COUNT.with(|c| c.set(c.get() + 1));
        let probe = layout_chart(data, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, avail_h)), opts, &m);
        let nh = probe.needed_height.max(avail_h);
        CHART_CACHE.with(|c| {
            let mut cache = c.borrow_mut();
            if cache.needed_heights.len() > 128 {
                cache.needed_heights.clear();
            }
            cache.needed_heights.insert(h_key, nh);
        });
        nh
    };

    let h = needed_h.max(avail_h);
    let live = drill.filter(|d| d.kind_ok);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, h), if live.is_some() { egui::Sense::click() } else { egui::Sense::hover() });

    let l_key = LayoutCacheKey {
        data_hash,
        opts_hash,
        theme_hash,
        min_x_q: rect.min.x.round() as i32,
        min_y_q: rect.min.y.round() as i32,
        width_q: rect.width().round() as i32,
        height_q: rect.height().round() as i32,
        ppp_q,
    };

    let layout: Arc<ChartLayout> = if let Some(cached) = CHART_CACHE.with(|c| c.borrow().layouts.get(&l_key).cloned()) {
        cached
    } else {
        LAYOUT_CALL_COUNT.with(|c| c.set(c.get() + 1));
        let built = Arc::new(layout_chart(data, rect, opts, &m));
        CHART_CACHE.with(|c| {
            let mut cache = c.borrow_mut();
            if cache.layouts.len() > 96 {
                cache.layouts.clear();
            }
            cache.layouts.insert(l_key, built.clone());
        });
        built
    };

    paint_layout(&ui.painter_at(rect), &layout);
    // DS8.3: Expose structured text summary of painted chart for screen readers / accessibility.
    let a11y_summary = chart_accessible_summary(data);
    resp.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Unknown, true, a11y_summary.clone()));
    let mut hover = None;
    let mut tooltip = None;
    let mut action: Option<ChartAction> = None;
    let target_at = |pos: egui::Pos2| hit_target(&layout, pos).and_then(|t| data.mark_ref(t.panel, t.series, t.category));
    if let Some(pos) = ui.input(|i| i.pointer.hover_pos()).filter(|p| resp.hovered() && rect.contains(*p)) {
        hover = hit_test(&layout, pos);
        if let Some(hv) = &hover {
            // a chart with drill levels says what a click does (or that it does nothing at the last level)
            let mut hv = hv.clone();
            if live.is_some_and(|d| d.page) {
                hv.tip.push_str("\n\u{2192} Click to filter the page by this");
                if let Some(dc) = live.filter(|d| d.has_drill && d.can_down) {
                    hv.tip.push_str(&format!(" \u{b7} right-click to drill into {}", dc.next_level));
                }
            } else if let Some(dc) = live.filter(|d| d.has_drill) {
                hv.tip.push_str(&if dc.can_down && dc.click_off { format!("\n\u{2192} Right-click to drill into {}", dc.next_level) } else if dc.can_down { format!("\n\u{2192} Click to drill into {}", dc.next_level) } else { "\n\u{2192} Last level: a click does nothing".to_string() });
            }
            if live.is_some_and(|d| d.page || (d.can_down && !d.click_off)) {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            tooltip = Some(paint_hover(ui.ctx(), id, &layout, &hv, pos));
        }
    }
    if let Some(dc) = live {
        if resp.clicked_by(egui::PointerButton::Primary) && ((dc.can_down && !dc.click_off) || dc.page) {
            if let Some(mark) = resp.interact_pointer_pos().and_then(&target_at) {
                action = Some(if dc.page { ChartAction::CrossFilter(mark) } else { ChartAction::DrillDown(mark) });
            }
        }
        // the mark under the pointer when the menu was asked for stays the menu's mark while the pointer moves over it
        let menu_id = id.with("drill_menu_mark");
        if resp.secondary_clicked() {
            let at = resp.interact_pointer_pos().and_then(&target_at);
            ui.ctx().data_mut(|d| d.insert_temp(menu_id, at));
        }
        crate::ui::kit::overlays::context_menu_keep_open(&resp, |ui| {
            let Some(mark) = ui.ctx().data(|d| d.get_temp::<Option<MarkRef>>(menu_id)).flatten() else {
                ui.close();
                return;
            };
            let (down_ok, down_why) = if dc.can_down {
                (true, String::new())
            } else if dc.has_drill {
                (false, "This is the last level: there is nothing below it.".to_string())
            } else {
                (false, "This chart has no drill levels. Add them under Drill levels in the chart studio.".to_string())
            };
            let blocked = dc.blocked.clone();
            let mut item = |ui: &mut egui::Ui, label: &str, enabled: bool, why: &str, what: ChartAction| {
                let (enabled, why) = match &blocked {
                    Some(b) => (false, b.as_str()),
                    None => (enabled, why),
                };
                let b = ui.add_enabled(enabled, egui::Button::new(label));
                let b = if enabled { b } else { b.on_disabled_hover_text(why) };
                if b.clicked() {
                    action = Some(what);
                    ui.close();
                }
            };
            if dc.page {
                item(ui, "Filter the page by this", true, "", ChartAction::CrossFilter(mark.clone()));
                item(ui, "Drill down", down_ok, &down_why, ChartAction::DrillDown(mark.clone()));
                item(ui, "Open in the main view", true, "", ChartAction::OpenSource);
                return;
            }
            // v6 V1: the menu is headed by the item it is for (the prototype's popMenu title)
            ui.label(egui::RichText::new(&mark.category).size(theme::CHART_MENU_HEAD).strong().color(ui.visuals().weak_text_color()));
            ui.separator();
            item(ui, "Drill down", down_ok, &down_why, ChartAction::DrillDown(mark.clone()));
            item(ui, "Show rows", dc.rows_unavailable.is_none(), dc.rows_unavailable.as_deref().unwrap_or(""), ChartAction::ShowRows(mark.clone()));
            item(ui, "Keep only this", true, "", ChartAction::Keep(mark.clone()));
            item(ui, "Exclude this", true, "", ChartAction::Exclude(mark.clone()));
            // the colour of an item does not change the numbers, so it is not held back by a chart that cannot be calculated again
            if ui.button("Colour\u{2026}").on_hover_text("Pick the colour of this item (a series, or a part of a donut)").clicked() {
                action = Some(ChartAction::Colour(mark.clone()));
                ui.close();
            }
        });
    }
    let shown = ChartShown { layout, rect, hover, tooltip, action };
    ui.ctx().data_mut(|d| d.insert_temp(id, shown.clone()));
    shown
}

/// The Table view: the chart's `ChartData` as a table, one row per category and one column per series
/// (per measure when there are several).
pub fn show_table(ui: &mut egui::Ui, data: &ChartData, opts: &LayoutOpts) {
    let tk = *theme::tokens(opts.dark);
    if let Some(r) = data.empty_reason() {
        ui.label(egui::RichText::new(format!("No data to chart: {}.", r)).color(tk.muted));
        return;
    }
    use micro_parquet::charts::axis::{value_text, ValueKind};
    let fmt = |v: Option<f64>| match v {
        Some(x) => value_text(x / opts.divisor, ValueKind::Amount, opts.decimals, false),
        None => String::new(),
    };
    egui::ScrollArea::both().auto_shrink([false, true]).show(ui, |ui| {
        egui::Grid::new(ui.scope_id().with("chart_table")).striped(true).num_columns(2).spacing(egui::vec2(theme::SPACE_M, theme::SPACE_XS)).show(ui, |ui| {
            ui.label(theme::semibold(data.spec.axis_word()));
            let mut heads: Vec<(usize, usize)> = Vec::new();
            for m in 0..data.measure_count() {
                for s in 0..data.series.len().max(1) {
                    heads.push((m, s));
                }
            }
            for (m, s) in &heads {
                let name = data.measure_names.get(*m).cloned().unwrap_or_default();
                let ser = data.series.get(*s).cloned().unwrap_or_default();
                ui.label(theme::semibold(if ser.is_empty() { name } else { format!("{} \u{b7} {}", ser, name) }));
            }
            ui.label(theme::semibold("Rows"));
            ui.end_row();
            for (i, c) in data.categories.iter().enumerate() {
                ui.label(c);
                for (m, s) in &heads {
                    let v = data.measure(*m).and_then(|md| md.values.get(*s).and_then(|r| r.get(i)).copied().flatten());
                    ui.label(fmt(v));
                }
                let rows: u64 = data.rows.iter().map(|r| r.get(i).copied().unwrap_or(0)).sum();
                ui.label(micro_parquet::models::format_with_commas(rows as f64, 0));
                ui.end_row();
            }
        });
    });
}
