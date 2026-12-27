//! What the recipe engine draws, as the app's own shapes: the screen, the PDF, the slides and the web page all draw these.
//!
//! The engine answers with SVG text of a known kind (Vega writes it, or one of the app's own designs): groups, paths, lines, rectangles, text, clip areas and colour
//! ramps. Curves become short straight pieces, filled outlines become triangles, and everything is cut to its clip area here.

use super::engine::Kind;
use crate::charts::layout::{Face, LText, Mark, MarkKind, Prim, Role};
use egui::{pos2, vec2, Color32, Pos2, Rect, Vec2};
use serde::Deserialize;
use std::collections::HashMap;

/// Height of a line of text, and where its baseline is from the top, as parts of the text size.
const LINE_EM: f32 = 1.257;
const BASELINE_EM: f32 = 0.9685;
/// More shapes than this would make the page slow.
const MOST: usize = 60_000;
/// Colour steps of a ramp.
const STEPS: usize = 28;
/// Height of the boxes that stand for a shape under the pointer, and the least width of a line there.
const TIP_ROW: f32 = 5.0;
const TIP_LINE: f32 = 8.0;
/// How much the box behind words hides.
const HALO: f32 = 0.8;

/// A recipe's drawing, from (0, 0) to `size`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    pub size: Vec2,
    pub prims: Vec<Prim>,
    pub texts: Vec<LText>,
    pub marks: Vec<Mark>,
    pub notes: Vec<String>,
    /// How far a shape reached past the edge before it was cut there; 0 when nothing was cut.
    pub past: f32,
}

#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
struct Answer {
    error: Option<String>,
    svg: String,
    tips: Vec<(f32, f32, f32, f32, String)>,
    notes: Vec<String>,
}

/// Reads the engine's answer. `width` measures a text at 100 px.
pub fn read(answer: &str, kind: Kind, width: &dyn Fn(&str, bool) -> f32) -> Result<Picture, String> {
    let a: Answer = serde_json::from_str(answer).map_err(|_| format!("The {} engine gave no drawing.", kind.name()))?;
    if let Some(e) = a.error {
        return Err(e);
    }
    let mut out = picture(&a.svg, kind, width)?;
    out.notes = a.notes;
    let by = first_shift(&a.svg);
    for (x1, y1, x2, y2, tip) in a.tips {
        let rect = Rect::from_min_max(pos2(x1, y1) + by, pos2(x2, y2) + by).intersect(Rect::from_min_size(Pos2::ZERO, out.size));
        if rect.is_positive() || (rect.width() >= 0.0 && rect.height() >= 0.0) {
            out.marks.push(Mark { rect, kind: MarkKind::Cell, panel: 0, series: 0, category: 0, value: None, tip, slice: None });
        }
    }
    Ok(out)
}

// ------------------------------------------------------------------------------------------------ reading the text

#[derive(Debug, Default)]
struct Node {
    tag: String,
    attrs: HashMap<String, String>,
    children: Vec<Node>,
    text: String,
}

fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&#x9;", "\t").replace("&#xA;", "\n").replace("&#xD;", "\r").replace("&nbsp;", "\u{a0}").replace("&amp;", "&")
}

/// Vega's SVG: tags, quoted attributes and text, nothing else.
fn tree(svg: &str) -> Option<Node> {
    let mut stack = vec![Node::default()];
    let mut rest = svg;
    while let Some(i) = rest.find('<') {
        let words = &rest[..i];
        if !words.is_empty() {
            stack.last_mut()?.text.push_str(&unescape(words));
        }
        rest = &rest[i + 1..];
        if rest.starts_with(['?', '!']) {
            rest = &rest[rest.find('>')? + 1..];
            continue;
        }
        if let Some(r) = rest.strip_prefix('/') {
            rest = &r[r.find('>')? + 1..];
            let done = stack.pop()?;
            stack.last_mut()?.children.push(done);
            continue;
        }
        let end = rest.find(|c: char| c.is_whitespace() || c == '>' || c == '/')?;
        let mut node = Node { tag: rest[..end].to_string(), ..Default::default() };
        rest = &rest[end..];
        let closed = loop {
            rest = rest.trim_start();
            if let Some(r) = rest.strip_prefix("/>") {
                rest = r;
                break true;
            }
            if let Some(r) = rest.strip_prefix('>') {
                rest = r;
                break false;
            }
            let eq = rest.find('=')?;
            let key = rest[..eq].trim().to_string();
            rest = rest[eq + 1..].strip_prefix('"')?;
            let q = rest.find('"')?;
            node.attrs.insert(key, unescape(&rest[..q]));
            rest = &rest[q + 1..];
        };
        if closed {
            stack.last_mut()?.children.push(node);
        } else {
            stack.push(node);
        }
    }
    let mut root = stack.pop()?;
    if !stack.is_empty() || root.children.is_empty() {
        return None;
    }
    Some(root.children.swap_remove(0))
}

/// The numbers of an attribute.
fn numbers(s: &str) -> Vec<f32> {
    let mut out = Vec::new();
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if !(c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.')) {
            i += 1;
            continue;
        }
        let from = i;
        let (mut dot, mut exp) = (c == b'.', false);
        i += 1;
        while i < b.len() {
            match b[i] {
                b'0'..=b'9' => {}
                b'.' if !dot && !exp => dot = true,
                b'e' | b'E' if !exp => {
                    exp = true;
                    if matches!(b.get(i + 1), Some(b'-' | b'+')) {
                        i += 1;
                    }
                }
                _ => break,
            }
            i += 1;
        }
        if let Ok(v) = s[from..i].parse::<f32>() {
            out.push(v);
        }
    }
    out
}

/// A turn, a scale and a shift.
#[derive(Clone, Copy, Debug)]
struct Place([f32; 6]);

impl Place {
    const HERE: Place = Place([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    fn then(self, o: [f32; 6]) -> Place {
        let m = self.0;
        Place([m[0] * o[0] + m[2] * o[1], m[1] * o[0] + m[3] * o[1], m[0] * o[2] + m[2] * o[3], m[1] * o[2] + m[3] * o[3], m[0] * o[4] + m[2] * o[5] + m[4], m[1] * o[4] + m[3] * o[5] + m[5]])
    }

    fn at(self, p: Pos2) -> Pos2 {
        let m = self.0;
        pos2(m[0] * p.x + m[2] * p.y + m[4], m[1] * p.x + m[3] * p.y + m[5])
    }

    fn scale(self) -> f32 {
        (self.0[0] * self.0[3] - self.0[1] * self.0[2]).abs().sqrt()
    }

    fn angle(self) -> f32 {
        self.0[1].atan2(self.0[0])
    }

    fn read(self, s: &str) -> Place {
        let mut out = self;
        for part in s.split(')') {
            let Some((name, args)) = part.split_once('(') else { continue };
            let v = numbers(args);
            let n = |i: usize| v.get(i).copied();
            out = match name.trim_matches(|c: char| c.is_whitespace() || c == ',') {
                "translate" => out.then([1.0, 0.0, 0.0, 1.0, n(0).unwrap_or(0.0), n(1).unwrap_or(0.0)]),
                "scale" => {
                    let x = n(0).unwrap_or(1.0);
                    out.then([x, 0.0, 0.0, n(1).unwrap_or(x), 0.0, 0.0])
                }
                "rotate" => {
                    let (s, c) = n(0).unwrap_or(0.0).to_radians().sin_cos();
                    let (x, y) = (n(1).unwrap_or(0.0), n(2).unwrap_or(0.0));
                    out.then([1.0, 0.0, 0.0, 1.0, x, y]).then([c, s, -s, c, 0.0, 0.0]).then([1.0, 0.0, 0.0, 1.0, -x, -y])
                }
                _ => out,
            };
        }
        out
    }
}

/// How far the marks' own coordinates are from the picture's corner: the shift of the group around them.
fn first_shift(svg: &str) -> Vec2 {
    tree(svg).and_then(|t| t.children.into_iter().find(|c| c.tag == "g")).and_then(|g| g.attrs.get("transform").map(|t| Place::HERE.read(t).at(Pos2::ZERO).to_vec2())).unwrap_or_default()
}

// ------------------------------------------------------------------------------------------------ outlines

/// One outline of a path; a closed one ends where it starts.
#[derive(Clone, Debug, Default)]
struct Ring {
    pts: Vec<Pos2>,
    closed: bool,
}

/// A path as straight pieces, in the picture's own coordinates.
fn outline(d: &str, place: Place) -> Vec<Ring> {
    let mut rings: Vec<Ring> = Vec::new();
    let (mut at, mut start, mut control) = (Pos2::ZERO, Pos2::ZERO, None::<Pos2>);
    let k = place.scale();
    let commands: Vec<(usize, char)> = d.char_indices().filter(|(_, c)| c.is_ascii_alphabetic() && !matches!(c, 'e' | 'E')).collect();
    for (n, (i, c)) in commands.iter().enumerate() {
        let end = commands.get(n + 1).map_or(d.len(), |x| x.0);
        let args = &d[i + 1..end];
        let v = if c.eq_ignore_ascii_case(&'a') { arc_numbers(args) } else { numbers(args) };
        let rel = c.is_ascii_lowercase();
        let up = c.to_ascii_uppercase();
        let size = match up {
            'M' | 'L' | 'T' => 2,
            'H' | 'V' => 1,
            'Q' | 'S' => 4,
            'C' => 6,
            'A' => 7,
            _ => 0,
        };
        if up == 'Z' {
            if let Some(r) = rings.last_mut() {
                r.closed = true;
            }
            at = start;
            control = None;
            continue;
        }
        if size == 0 {
            continue;
        }
        for (m, a) in v.chunks_exact(size).enumerate() {
            let base = if rel { at.to_vec2() } else { Vec2::ZERO };
            let p = |j: usize| pos2(a[j], a[j + 1]) + base;
            if up == 'M' && m == 0 {
                (at, start) = (p(0), p(0));
                rings.push(Ring { pts: vec![place.at(at)], closed: false });
                control = None;
                continue;
            }
            if rings.last().is_none_or(|r| r.closed) {
                rings.push(Ring { pts: vec![place.at(at)], closed: false });
            }
            let Some(ring) = rings.last_mut() else { break };
            let to = match up {
                'H' => pos2(a[0] + base.x, at.y),
                'V' => pos2(at.x, a[0] + base.y),
                _ => p(size - 2),
            };
            let mut bend = None;
            match up {
                'C' | 'S' => {
                    let (c1, c2) = if up == 'C' { (p(0), p(2)) } else { (control.map_or(at, |c| at + (at - c)), p(0)) };
                    let long = ((c1 - at).length() + (c2 - c1).length() + (to - c2).length()) * k;
                    let steps = (long / 5.0).ceil().clamp(2.0, 48.0) as usize;
                    for s in 1..=steps {
                        let t = s as f32 / steps as f32;
                        let u = 1.0 - t;
                        ring.pts.push(place.at((at.to_vec2() * (u * u * u) + c1.to_vec2() * (3.0 * u * u * t) + c2.to_vec2() * (3.0 * u * t * t) + to.to_vec2() * (t * t * t)).to_pos2()));
                    }
                    bend = Some(c2);
                }
                'Q' => {
                    let c1 = p(0);
                    let steps = (((c1 - at).length() + (to - c1).length()) * k / 5.0).ceil().clamp(2.0, 48.0) as usize;
                    for s in 1..=steps {
                        let t = s as f32 / steps as f32;
                        let u = 1.0 - t;
                        ring.pts.push(place.at((at.to_vec2() * (u * u) + c1.to_vec2() * (2.0 * u * t) + to.to_vec2() * (t * t)).to_pos2()));
                    }
                }
                'A' => arc(&mut ring.pts, place, at, to, a[0].abs(), a[1].abs(), a[2].to_radians(), a[3] != 0.0, a[4] != 0.0),
                _ => ring.pts.push(place.at(to)),
            }
            control = bend;
            at = to;
        }
    }
    for r in &mut rings {
        r.pts.retain(|p| p.x.is_finite() && p.y.is_finite());
        r.pts.dedup_by(|a, b| (*a - *b).length_sq() < 1e-8);
    }
    rings.retain(|r| !r.pts.is_empty());
    rings
}

/// An arc's numbers: its two flags may be written without a space after them ("0,01,5").
fn arc_numbers(s: &str) -> Vec<f32> {
    let mut out = Vec::new();
    let mut rest = s;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
        if rest.is_empty() {
            return out;
        }
        let len = if matches!(out.len() % 7, 3 | 4) {
            1
        } else {
            let b = rest.as_bytes();
            let (mut i, mut dot) = (usize::from(matches!(b[0], b'-' | b'+')), false);
            while i < b.len() && (b[i].is_ascii_digit() || (b[i] == b'.' && !dot) || matches!(b[i], b'e' | b'E') || (matches!(b[i], b'-' | b'+') && matches!(b[i - 1], b'e' | b'E'))) {
                dot |= b[i] == b'.';
                i += 1;
                if i >= b.len() {
                    break;
                }
            }
            i
        };
        let Some(v) = rest.get(..len.max(1)).and_then(|t| t.parse::<f32>().ok()) else { return out };
        out.push(v);
        rest = &rest[len.max(1)..];
    }
}

/// The SVG arc from `a` to `b` (W3C SVG 1.1, F.6.5).
#[allow(clippy::too_many_arguments)]
fn arc(out: &mut Vec<Pos2>, place: Place, a: Pos2, b: Pos2, rx: f32, ry: f32, turn: f32, large: bool, sweep: bool) {
    if rx < 1e-6 || ry < 1e-6 || a == b {
        out.push(place.at(b));
        return;
    }
    let (s, c) = (turn.sin() as f64, turn.cos() as f64);
    let (dx, dy) = (((a.x - b.x) / 2.0) as f64, ((a.y - b.y) / 2.0) as f64);
    let (x1, y1) = (c * dx + s * dy, -s * dx + c * dy);
    let (mut rx, mut ry) = (rx as f64, ry as f64);
    let over = (x1 / rx).powi(2) + (y1 / ry).powi(2);
    if over > 1.0 {
        rx *= over.sqrt();
        ry *= over.sqrt();
    }
    let num = (rx * ry).powi(2) - (rx * y1).powi(2) - (ry * x1).powi(2);
    let den = (rx * y1).powi(2) + (ry * x1).powi(2);
    let f = if den == 0.0 { 0.0 } else { (num / den).max(0.0).sqrt() } * if large == sweep { -1.0 } else { 1.0 };
    let (cx, cy) = (f * rx * y1 / ry, -f * ry * x1 / rx);
    let centre = (c * cx - s * cy + ((a.x + b.x) / 2.0) as f64, s * cx + c * cy + ((a.y + b.y) / 2.0) as f64);
    let a0 = ((y1 - cy) / ry).atan2((x1 - cx) / rx);
    let mut sweep_by = ((-y1 - cy) / ry).atan2((-x1 - cx) / rx) - a0;
    let full = std::f64::consts::TAU;
    if sweep && sweep_by < 0.0 {
        sweep_by += full;
    } else if !sweep && sweep_by > 0.0 {
        sweep_by -= full;
    }
    let steps = ((sweep_by.abs() * rx.max(ry) * place.scale() as f64 / 4.0).ceil()).max((sweep_by.abs() / full * 20.0).ceil()).clamp(1.0, 160.0) as usize;
    for i in 1..=steps {
        let t = a0 + sweep_by * i as f64 / steps as f64;
        let (x, y) = (rx * t.cos(), ry * t.sin());
        out.push(if i == steps { place.at(b) } else { place.at(pos2((c * x - s * y + centre.0) as f32, (s * x + c * y + centre.1) as f32)) });
    }
}

type Tri = [Pos2; 3];

fn cross(a: Pos2, b: Pos2, c: Pos2) -> f32 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn area(ring: &[Pos2]) -> f32 {
    (0..ring.len()).map(|i| ring[i].to_vec2() - ring[0].to_vec2()).zip((1..=ring.len()).map(|i| ring[i % ring.len()].to_vec2() - ring[0].to_vec2())).map(|(a, b)| a.x * b.y - b.x * a.y).sum::<f32>() / 2.0
}

/// The inside of the outlines as triangles.
fn fill(rings: &[Ring]) -> Vec<Tri> {
    let rings: Vec<&[Pos2]> = rings.iter().map(|r| r.pts.as_slice()).filter(|p| p.len() > 2).collect();
    let boxes: Vec<Rect> = rings.iter().map(|r| Rect::from_points(r)).collect();
    let apart = boxes.iter().enumerate().all(|(i, a)| boxes[i + 1..].iter().all(|b| !a.intersects(*b)));
    let mut out = Vec::new();
    if apart {
        for r in &rings {
            let points: Vec<(f64, f64)> = r.iter().map(|p| (p.x as f64, p.y as f64)).collect();
            let tris: Vec<Tri> = crate::charts::maps::triangles(&points).into_iter().map(|t| t.map(|i| r[i])).collect();
            let covered: f32 = tris.iter().map(|t| cross(t[0], t[1], t[2]).abs() / 2.0).sum();
            // an outline that crosses itself is not covered by cutting its corners off
            if (covered - area(r).abs()).abs() <= 0.5 + covered * 0.002 {
                out.extend(tris);
            } else {
                bands(&[r], &mut out);
            }
        }
    } else {
        bands(&rings, &mut out);
    }
    out
}

/// The inside of outlines that lie in each other or cross themselves, in thin bands (the non-zero rule of SVG).
fn bands(rings: &[&[Pos2]], out: &mut Vec<Tri>) {
    let mut ys: Vec<f32> = rings.iter().flat_map(|r| r.iter().map(|p| p.y)).collect();
    ys.sort_by(f32::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.02);
    let edges: Vec<(Pos2, Pos2)> = rings.iter().flat_map(|r| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()]))).filter(|(a, b)| a.y != b.y).collect();
    for w in ys.windows(2) {
        let (from, to) = (w[0], w[1]);
        let n = ((to - from) / 1.5).ceil().max(1.0) as usize;
        let mid = (from + to) / 2.0;
        let near: Vec<&(Pos2, Pos2)> = edges.iter().filter(|(a, b)| a.y.min(b.y) <= mid && a.y.max(b.y) > mid).collect();
        let x = |e: &(Pos2, Pos2), y: f32| e.0.x + (y - e.0.y) / (e.1.y - e.0.y) * (e.1.x - e.0.x);
        let sorted = |y: f32| {
            let mut v: Vec<(f32, usize)> = near.iter().enumerate().map(|(i, e)| (x(e, y), i)).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v
        };
        // one band is enough where no two sides cross
        let same = |a: &[(f32, usize)], b: &[(f32, usize)]| a.iter().zip(b).all(|(p, q)| p.1 == q.1);
        let eps = (to - from) * 0.001;
        let n = if same(&sorted(from + eps), &sorted(to - eps)) { 1 } else { n };
        for k in 0..n {
            let (y0, y1) = (from + (to - from) * k as f32 / n as f32, from + (to - from) * (k + 1) as f32 / n as f32);
            let mut inside = 0i32;
            let mut left: Option<usize> = None;
            for (_, i) in sorted((y0 + y1) / 2.0) {
                let before = inside;
                inside += if near[i].1.y > near[i].0.y { 1 } else { -1 };
                if before == 0 {
                    left = Some(i);
                } else if inside == 0 {
                    if let Some(l) = left.take() {
                        let q = [pos2(x(near[l], y0), y0), pos2(x(near[i], y0), y0), pos2(x(near[i], y1), y1), pos2(x(near[l], y1), y1)];
                        out.push([q[0], q[1], q[2]]);
                        out.push([q[0], q[2], q[3]]);
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------ clip areas

/// Areas a drawing is cut to, each a set of convex pieces, their corners in one turning direction.
type Clip = Vec<Vec<Vec<Pos2>>>;

fn turned_right(mut p: Vec<Pos2>) -> Vec<Pos2> {
    if area(&p) < 0.0 {
        p.reverse();
    }
    p
}

fn cut_convex(shape: Vec<Pos2>, by: &[Pos2]) -> Vec<Pos2> {
    let mut out = shape;
    for i in 0..by.len() {
        let (a, b) = (by[i], by[(i + 1) % by.len()]);
        if out.is_empty() {
            break;
        }
        let mut next = Vec::with_capacity(out.len() + 1);
        for j in 0..out.len() {
            let (p, q) = (out[j], out[(j + 1) % out.len()]);
            let (dp, dq) = (cross(a, b, p), cross(a, b, q));
            if dp >= 0.0 {
                next.push(p);
            }
            if (dp > 0.0 && dq < 0.0) || (dp < 0.0 && dq > 0.0) {
                next.push(p + (q - p) * (dp / (dp - dq)));
            }
        }
        out = next;
    }
    out
}

fn cut_line(a: Pos2, b: Pos2, by: &[Pos2]) -> Option<(Pos2, Pos2)> {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for i in 0..by.len() {
        let (p, q) = (by[i], by[(i + 1) % by.len()]);
        let (da, db) = (cross(p, q, a), cross(p, q, b));
        if da < 0.0 && db < 0.0 {
            return None;
        }
        if da < 0.0 {
            t0 = t0.max(da / (da - db));
        } else if db < 0.0 {
            t1 = t1.min(da / (da - db));
        }
    }
    (t0 < t1 || (t0 == t1 && a == b)).then(|| (a + (b - a) * t0, a + (b - a) * t1))
}

fn inside(clip: &Clip, p: Pos2) -> bool {
    clip.iter().all(|level| level.iter().any(|c| (0..c.len()).all(|i| cross(c[i], c[(i + 1) % c.len()], p) >= -0.5)))
}

fn cut_tris(tris: Vec<Tri>, clip: &Clip) -> Vec<Tri> {
    let mut now = tris;
    for level in clip {
        let mut next = Vec::with_capacity(now.len());
        for t in now {
            for c in level {
                let p = cut_convex(t.to_vec(), c);
                for i in 1..p.len().saturating_sub(1) {
                    next.push([p[0], p[i], p[i + 1]]);
                }
            }
        }
        now = next;
    }
    now
}

fn cut_lines(lines: Vec<(Pos2, Pos2)>, clip: &Clip) -> Vec<(Pos2, Pos2)> {
    let mut now = lines;
    for level in clip {
        now = now.into_iter().flat_map(|(a, b)| level.iter().filter_map(move |c| cut_line(a, b, c)).collect::<Vec<_>>()).collect();
    }
    now
}

/// The outlines cut to `room`; none when the clip area is no rectangle.
fn cut_rings(rings: &[Ring], room: Option<Rect>) -> Vec<Vec<Pos2>> {
    let Some(room) = room else { return Vec::new() };
    let edge = [room.left_top(), room.right_top(), room.right_bottom(), room.left_bottom()];
    rings.iter().filter(|r| r.pts.len() > 2).map(|r| if room.contains_rect(Rect::from_points(&r.pts)) { r.pts.clone() } else { cut_convex(r.pts.clone(), &edge) }).filter(|p| p.len() > 2).collect()
}

/// The upright rectangle a clip leaves, when every area of it is one.
fn upright(clip: &Clip) -> Option<Rect> {
    let mut out = Rect::EVERYTHING;
    for level in clip {
        let [c] = level.as_slice() else { return None };
        out = out.intersect(upright_box(c)?);
    }
    Some(out)
}

fn upright_box(p: &[Pos2]) -> Option<Rect> {
    if p.len() != 4 {
        return None;
    }
    let r = Rect::from_points(p);
    let corner = |q: &Pos2| ((q.x - r.left()).abs() < 0.01 || (q.x - r.right()).abs() < 0.01) && ((q.y - r.top()).abs() < 0.01 || (q.y - r.bottom()).abs() < 0.01);
    let straight = (0..4).all(|i| {
        let (a, b) = (p[i], p[(i + 1) % 4]);
        ((a.x - b.x).abs() < 0.01) != ((a.y - b.y).abs() < 0.01)
    });
    (straight && p.iter().all(corner)).then_some(r)
}

// ------------------------------------------------------------------------------------------------ colours

#[derive(Clone, Debug)]
struct Ramp {
    round: bool,
    /// `span` is a place in the picture, not parts of the shape's box.
    fixed: bool,
    /// x1, y1, x2, y2 of a straight ramp, or the centre and radius of a round one, as parts of the shape's box.
    span: [f32; 4],
    stops: Vec<(f32, Color32)>,
}

impl Ramp {
    fn colour(&self, t: f32) -> Color32 {
        let mut last = self.stops.first().copied().unwrap_or((0.0, Color32::TRANSPARENT));
        for s in &self.stops {
            if t <= s.0 {
                let k = if s.0 > last.0 { (t - last.0) / (s.0 - last.0) } else { 1.0 };
                let (a, b) = (last.1.to_srgba_unmultiplied(), s.1.to_srgba_unmultiplied());
                let mix = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * k.clamp(0.0, 1.0)).round() as u8;
                return Color32::from_rgba_unmultiplied(mix(0), mix(1), mix(2), mix(3));
            }
            last = *s;
        }
        last.1
    }

    fn at(&self, p: Pos2, room: Rect) -> f32 {
        let q = if self.fixed { p.to_vec2() } else { vec2((p.x - room.left()) / room.width().max(1e-3), (p.y - room.top()) / room.height().max(1e-3)) };
        let [a, b, c, d] = self.span;
        if self.round {
            return (q - vec2(a, b)).length() / c.max(1e-3);
        }
        let way = vec2(c - a, d - b);
        (q - vec2(a, b)).dot(way) / way.length_sq().max(1e-6)
    }
}

#[derive(Clone, Copy, Debug)]
enum Paint<'a> {
    Plain(Color32),
    Ramp(&'a Ramp),
}

/// "rgb(1, 2, 3)" or "rgba(1, 2, 3, 0.5)": the engine writes no other form.
fn colour(s: &str) -> Option<Color32> {
    if let Some(h) = s.strip_prefix('#') {
        let v = u32::from_str_radix(h, 16).ok()?;
        return (h.len() == 6).then(|| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
    }
    if !s.starts_with("rgb") {
        return None;
    }
    let v = numbers(s);
    let ch = |i: usize| v.get(i).map(|x| x.round().clamp(0.0, 255.0) as u8);
    Some(Color32::from_rgba_unmultiplied(ch(0)?, ch(1)?, ch(2)?, (v.get(3).copied().unwrap_or(1.0).clamp(0.0, 1.0) * 255.0).round() as u8))
}

fn faded(c: Color32, k: f32) -> Color32 {
    if k >= 0.999 {
        return c;
    }
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (a as f32 * k.max(0.0)).round() as u8)
}

// ------------------------------------------------------------------------------------------------ drawing

#[derive(Clone, Debug)]
struct Style {
    fill: String,
    stroke: String,
    opacity: f32,
    fill_opacity: f32,
    stroke_opacity: f32,
    width: f32,
    dash: Vec<f32>,
    /// The ends of a line are round.
    round: bool,
    size: f32,
    bold: bool,
    anchor: String,
}

struct Pen<'a> {
    out: Picture,
    ramps: HashMap<String, Ramp>,
    clips: HashMap<String, &'a Node>,
    width: &'a dyn Fn(&str, bool) -> f32,
    /// One of the app's own designs, which uses a little more than Vega does.
    design: bool,
}

fn picture(svg: &str, kind: Kind, width: &dyn Fn(&str, bool) -> f32) -> Result<Picture, String> {
    let odd = || format!("The {}'s drawing could not be read.", kind.name());
    let root = tree(svg).filter(|r| r.tag == "svg").ok_or_else(odd)?;
    let side = |k: &str| root.attrs.get(k).and_then(|v| numbers(v).first().copied()).filter(|v| v.is_finite() && *v > 0.0);
    let size = vec2(side("width").ok_or_else(odd)?, side("height").ok_or_else(odd)?);
    let mut pen = Pen { out: Picture { size, ..Default::default() }, ramps: HashMap::new(), clips: HashMap::new(), width, design: kind == Kind::Design };
    pen.defs(&root);
    let style = Style { fill: "none".into(), stroke: "none".into(), opacity: 1.0, fill_opacity: 1.0, stroke_opacity: 1.0, width: 1.0, dash: Vec::new(), round: false, size: 11.0, bold: false, anchor: "start".into() };
    // nothing is drawn past the picture's edge
    let edge = vec![vec![vec![Pos2::ZERO, pos2(size.x, 0.0), pos2(size.x, size.y), pos2(0.0, size.y)]]];
    pen.children(&root, Place::HERE, &style, &edge);
    if pen.out.prims.len() + pen.out.texts.len() > MOST {
        return Err(format!("The {} draws more than {} shapes, too many to show. Give it fewer rows.", kind.name(), crate::models::format_with_commas(MOST as f64, 0)));
    }
    Ok(pen.out)
}

impl<'a> Pen<'a> {
    fn defs(&mut self, n: &'a Node) {
        for c in &n.children {
            let id = c.attrs.get("id").cloned().unwrap_or_default();
            let v = |k: &str, d: f32| c.attrs.get(k).and_then(|v| numbers(v).first().copied().map(|x| if v.contains('%') { x / 100.0 } else { x })).unwrap_or(d);
            match c.tag.as_str() {
                "clipPath" => {
                    self.clips.insert(id, c);
                }
                "linearGradient" | "radialGradient" => {
                    let round = c.tag == "radialGradient";
                    let stops = c.children.iter().filter_map(|s| {
                        let n = |k: &str| s.attrs.get(k).and_then(|v| numbers(v).first().copied().map(|x| if v.contains('%') { x / 100.0 } else { x }));
                        Some((n("offset").unwrap_or(0.0), faded(colour(s.attrs.get("stop-color")?)?, n("stop-opacity").unwrap_or(1.0))))
                    }).collect();
                    let span = if round { [v("cx", 0.5), v("cy", 0.5), v("r", 0.5), 0.0] } else { [v("x1", 0.0), v("y1", 0.0), v("x2", 1.0), v("y2", 0.0)] };
                    let fixed = c.attrs.get("gradientUnits").is_some_and(|u| u == "userSpaceOnUse");
                    self.ramps.insert(id, Ramp { round, fixed, span, stops });
                }
                _ => self.defs(c),
            }
        }
    }

    fn children(&mut self, n: &'a Node, place: Place, style: &Style, clip: &Clip) {
        for c in &n.children {
            if self.out.prims.len() > MOST {
                return;
            }
            self.node(c, place, style, clip);
        }
    }

    fn style(&self, n: &Node, up: &Style) -> Style {
        let mut s = up.clone();
        let num = |v: &String| numbers(v).first().copied();
        for (k, v) in &n.attrs {
            match k.as_str() {
                "fill" => s.fill = v.clone(),
                "stroke" => s.stroke = v.clone(),
                // a group's opacity is put on each of its marks
                "opacity" => s.opacity *= num(v).unwrap_or(1.0),
                "fill-opacity" => s.fill_opacity = num(v).unwrap_or(1.0),
                "stroke-opacity" => s.stroke_opacity = num(v).unwrap_or(1.0),
                "stroke-width" => s.width = num(v).unwrap_or(1.0),
                "stroke-linecap" => s.round = v == "round",
                "stroke-dasharray" => s.dash = if v == "none" { Vec::new() } else { numbers(v) },
                "font-size" => s.size = num(v).unwrap_or(11.0),
                "font-weight" => s.bold = v == "bold" || num(v).is_some_and(|w| w >= 600.0),
                "text-anchor" => s.anchor = v.clone(),
                _ => {}
            }
        }
        s
    }

    fn paint(&self, s: &str) -> Option<Paint<'_>> {
        match s.strip_prefix("url(#").and_then(|u| u.strip_suffix(')')) {
            Some(id) => self.ramps.get(id).map(Paint::Ramp),
            None => colour(s).map(Paint::Plain),
        }
    }

    fn node(&mut self, n: &'a Node, place: Place, up: &Style, clip: &Clip) {
        if matches!(n.tag.as_str(), "defs" | "clipPath" | "linearGradient" | "radialGradient" | "title" | "desc" | "style") || n.attrs.get("display").is_some_and(|d| d == "none") {
            return;
        }
        let style = self.style(n, up);
        let place = n.attrs.get("transform").map_or(place, |t| place.read(t));
        let mut own: Option<Clip> = None;
        if let Some(area) = n.attrs.get("clip-path").and_then(|c| c.strip_prefix("url(#")).and_then(|c| c.strip_suffix(')')).and_then(|id| self.clips.get(id)) {
            let mut pieces: Vec<Vec<Pos2>> = Vec::new();
            for c in &area.children {
                let rings = shape(c, place);
                match rings.as_slice() {
                    [r] if upright_box(&r.pts).is_some() => pieces.push(turned_right(r.pts.clone())),
                    _ => pieces.extend(fill(&rings).into_iter().map(|t| turned_right(t.to_vec()))),
                }
            }
            let mut c = clip.clone();
            c.push(pieces);
            own = Some(c);
        }
        let clip = own.as_ref().unwrap_or(clip);
        match n.tag.as_str() {
            "g" | "a" | "svg" => self.children(n, place, &style, clip),
            "text" => self.text(n, place, &style, clip),
            _ => {
                let rings = shape(n, place);
                if self.design {
                    self.tip(n, &rings, &style, clip, place.scale());
                }
                self.shape(n, rings, &style, clip, place.scale());
            }
        }
    }

    fn shape(&mut self, n: &Node, rings: Vec<Ring>, s: &Style, clip: &Clip, k: f32) {
        if rings.is_empty() {
            return;
        }
        let inked = |c: Color32, o: f32| Some(faded(c, o)).filter(|c| c.a() > 0);
        let whole = Rect::from_points(&rings.iter().flat_map(|r| r.pts.iter().copied()).collect::<Vec<_>>());
        let line_w = s.width * k;
        let mut prims: Vec<Prim> = Vec::new();
        let room = upright(clip);
        let disc = disc_of(n, &rings, whole).filter(|_| room.is_some_and(|r| r.contains_rect(whole)));
        let stroke = self.paint(&s.stroke).filter(|_| line_w > 0.0);
        match self.paint(&s.fill) {
            Some(Paint::Plain(c)) => {
                if let Some(c) = inked(c, s.opacity * s.fill_opacity) {
                    let one = match rings.as_slice() {
                        [r] => upright_box(&r.pts).or_else(|| (self.design && corner(n, k).is_some()).then_some(whole)).zip(room),
                        _ => None,
                    };
                    let soft = one.filter(|_| self.design).and_then(|(b, room)| Some((b, room, corner(n, k)?)));
                    if let Some((b, _, by)) = soft.filter(|(b, room, _)| room.contains_rect(*b)) {
                        prims.push(Prim::Rect { rect: b, fill: c, round: [by; 4] });
                    } else if let Some((centre, r)) = disc {
                        prims.push(Prim::Circle { c: centre, r, fill: c, ring: None });
                    } else if let Some((r, room)) = one {
                        let r = r.intersect(room);
                        if r.width() > 0.0 && r.height() > 0.0 {
                            prims.push(Prim::Rect { rect: r, fill: c, round: [0.0; 4] });
                        }
                    } else {
                        let tris = cut_tris(fill(&rings), clip);
                        let outline = cut_rings(&rings, room);
                        // triangles have hard edges on the screen: a hairline of the same colour softens them
                        if c.a() == 255 && stroke.is_none() && !tris.is_empty() {
                            for (a, b) in cut_lines(sides(&rings, true), clip) {
                                prims.push(Prim::Line { a, b, w: 0.6, col: c });
                            }
                        }
                        if !tris.is_empty() {
                            prims.push(Prim::Flat { tris, outline, fill: c });
                        }
                    }
                }
            }
            Some(Paint::Ramp(ramp)) => {
                for (c, tris) in ramped(ramp, fill(&rings), whole) {
                    let tris = cut_tris(tris, clip);
                    if let Some(c) = inked(c, s.opacity * s.fill_opacity).filter(|_| !tris.is_empty()) {
                        prims.push(Prim::Flat { tris, outline: Vec::new(), fill: c });
                    }
                }
                // the strips have hard edges on the screen, as any triangles do
                if self.design && stroke.is_none() {
                    for (a, b) in cut_lines(sides(&rings, true), clip) {
                        if let Some(col) = inked(ramp.colour(ramp.at(a + (b - a) * 0.5, whole)), s.opacity * s.fill_opacity * 0.5) {
                            prims.push(Prim::Line { a, b, w: 0.6, col });
                        }
                    }
                }
            }
            None => {}
        }
        if let Some(p) = stroke {
            let o = s.opacity * s.stroke_opacity;
            let dash: Vec<f32> = s.dash.iter().map(|d| d * k).collect();
            match p {
                Paint::Plain(c) => {
                    if let Some(col) = inked(c, o) {
                        match disc.filter(|_| dash.is_empty()) {
                            Some((c, r)) => prims.push(Prim::Outline { c, r, w: line_w, col }),
                            // the pieces of a wide see-through line would show where they meet, so it is one shape
                            None if (col.a() < 250 && line_w >= 1.5 || self.design && line_w >= 2.0) && dash.iter().sum::<f32>() <= 0.1 => {
                                for r in &rings {
                                    let (tris, edge) = ribbon(r, line_w);
                                    let tris = cut_tris(tris, clip);
                                    if !tris.is_empty() {
                                        // a hairline of the same colour softens the hard edge, as for a filled shape
                                        if self.design && col.a() == 255 {
                                            for (a, b) in cut_lines(sides(&edge, true), clip) {
                                                prims.push(Prim::Line { a, b, w: 0.6, col });
                                            }
                                        }
                                        prims.push(Prim::Flat { tris, outline: cut_rings(&edge, room), fill: col });
                                    }
                                    if self.design && s.round && !r.closed && col.a() == 255 {
                                        for c in [r.pts.first(), r.pts.last()].into_iter().flatten().filter(|p| inside(clip, **p)) {
                                            prims.push(Prim::Circle { c: *c, r: line_w / 2.0, fill: col, ring: None });
                                        }
                                    }
                                }
                            }
                            None => {
                                let lines = if dash.iter().sum::<f32>() > 0.1 { dashed(&rings, &dash) } else { sides(&rings, false) };
                                prims.extend(cut_lines(lines, clip).into_iter().map(|(a, b)| Prim::Line { a, b, w: line_w, col }));
                            }
                        }
                    }
                }
                Paint::Ramp(ramp) => {
                    for (a, b) in cut_lines(sides(&rings, false), clip) {
                        if let Some(col) = inked(ramp.colour(ramp.at(a + (b - a) * 0.5, whole)), o) {
                            prims.push(Prim::Line { a, b, w: line_w, col });
                        }
                    }
                }
            }
        }
        // a shape with a clip area of its own is meant to be cut
        if clip.len() == 1 && !prims.is_empty() {
            let edge = Rect::from_min_size(Pos2::ZERO, self.out.size);
            let by = (edge.left() - whole.left()).max(edge.top() - whole.top()).max(whole.right() - edge.right()).max(whole.bottom() - edge.bottom());
            self.out.past = self.out.past.max(by);
        }
        self.out.prims.extend(prims);
    }

    /// What the pointer says over a shape that has something to say. A shape that is no box or disc gets a row of thin boxes inside it,
    /// so that its neighbours keep their own.
    fn tip(&mut self, n: &Node, rings: &[Ring], s: &Style, clip: &Clip, k: f32) {
        let Some(tip) = n.attrs.get("data-tip") else { return };
        let edge = Rect::from_min_size(Pos2::ZERO, self.out.size);
        let whole = Rect::from_points(&rings.iter().flat_map(|r| r.pts.iter().copied()).collect::<Vec<_>>());
        let room = upright(clip).unwrap_or(edge);
        let mut put = |rect: Rect, kind: MarkKind| {
            let rect = rect.intersect(room);
            if rect.width() > 0.0 && rect.height() > 0.0 {
                self.out.marks.push(Mark { rect, kind, panel: 0, series: 0, category: 0, value: None, tip: tip.clone(), slice: None });
            }
        };
        if matches!(n.tag.as_str(), "rect" | "circle") {
            return put(whole, MarkKind::Cell);
        }
        let tris: Vec<Tri> = if s.fill == "none" { rings.iter().flat_map(|r| ribbon(r, (s.width * k).max(TIP_LINE)).0).collect() } else { fill(rings) };
        let rows = ((whole.height() / TIP_ROW).ceil() as usize).clamp(1, 80);
        let high = whole.height().max(1.0) / rows as f32;
        for i in 0..rows {
            let y = whole.top() + (i as f32 + 0.5) * high;
            let mut spans: Vec<(f32, f32)> = tris
                .iter()
                .filter_map(|t| {
                    let x: Vec<f32> = (0..3).map(|j| (t[j], t[(j + 1) % 3])).filter(|(a, b)| (a.y <= y) != (b.y <= y)).map(|(a, b)| a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x)).collect();
                    (x.len() == 2).then(|| (x[0].min(x[1]), x[0].max(x[1])))
                })
                .collect();
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut joined: Vec<(f32, f32)> = Vec::new();
            for (a, b) in spans {
                match joined.last_mut() {
                    Some(l) if a <= l.1 + 0.5 => l.1 = l.1.max(b),
                    _ => joined.push((a, b)),
                }
            }
            for (a, b) in joined {
                put(Rect::from_min_max(pos2(a, y - high / 2.0), pos2(b, y + high / 2.0)), MarkKind::Region);
            }
        }
    }

    fn text(&mut self, n: &Node, place: Place, s: &Style, clip: &Clip) {
        let Some(Paint::Plain(c)) = self.paint(&s.fill) else { return };
        let c = faded(c, s.opacity * s.fill_opacity);
        let pt = s.size * place.scale();
        if c.a() == 0 || pt < 0.5 || !inside(clip, place.at(Pos2::ZERO)) {
            return;
        }
        let mut lines: Vec<(Vec2, String)> = Vec::new();
        if n.children.is_empty() {
            // Vega places every text by its group; a design writes where it goes
            let v = |k: &str| n.attrs.get(k).and_then(|v| numbers(v).first().copied()).unwrap_or(0.0);
            lines.push(if self.design { (vec2(v("x"), v("y")), n.text.clone()) } else { (Vec2::ZERO, short_number(&n.text)) });
        }
        let mut at = Vec2::ZERO;
        for t in n.children.iter().filter(|c| c.tag == "tspan") {
            let v = |k: &str| t.attrs.get(k).and_then(|v| numbers(v).first().copied());
            at = vec2(v("x").unwrap_or(at.x), v("y").unwrap_or(at.y + v("dy").unwrap_or(0.0)));
            lines.push((at, short_number(&t.text)));
        }
        for (by, text) in lines {
            if text.trim().is_empty() {
                continue;
            }
            let w = (self.width)(&text, s.bold) * pt / 100.0;
            let start = place.at(by.to_pos2());
            let angle = place.angle();
            let along = Vec2::angled(angle);
            let down = vec2(-along.y, along.x);
            let start = start - along * match s.anchor.as_str() {
                "middle" => w / 2.0,
                "end" => w,
                _ => 0.0,
            };
            // the corner where the line of text starts, and the box around it once turned
            let corner = start - down * (BASELINE_EM * pt);
            let mut rect = Rect::from_points(&[corner, corner + along * w, corner + down * (LINE_EM * pt), corner + along * w + down * (LINE_EM * pt)]);
            if self.design {
                // a design's words are moved in from the edge, never cut there
                let room = self.out.size - rect.size();
                rect = Rect::from_min_size(pos2(rect.left().clamp(0.0, room.x.max(0.0)), rect.top().clamp(0.0, room.y.max(0.0))), rect.size());
            }
            let angle = if angle.abs() < 1e-3 { 0.0 } else { angle };
            // words over a busy place: a soft box in the page's colour behind them
            if let Some(halo) = n.attrs.get("data-halo").and_then(|h| colour(h)) {
                self.out.prims.push(Prim::Rect { rect: rect.shrink2(vec2(0.0, rect.height() * 0.12)).expand2(vec2(2.0, 0.0)), fill: faded(halo, HALO), round: [3.0; 4] });
            }
            self.out.texts.push(LText { text, rect, pt, face: if s.bold { Face::Semibold } else { Face::Regular }, colour: c, role: Role::Label, angle });
        }
    }
}

/// A long number written by the recipe, in Crore or in K, M and B as on the app's other charts; every other text as it is.
fn short_number(text: &str) -> String {
    use crate::numfmt::{chart_suffix, Unit};
    let t = text.trim();
    let digits = t.trim_start_matches(['-', '\u{2212}']);
    let whole = digits.split('.').next().unwrap_or_default();
    // only what is written as an amount: 12,500,000 and never an account number or a year
    let grouped = whole.contains(',') && whole.split(',').enumerate().all(|(i, g)| g.bytes().all(|b| b.is_ascii_digit()) && if i == 0 { (1..=3).contains(&g.len()) } else { g.len() == 3 });
    let Some(v) = grouped.then(|| digits.replace(',', "").parse::<f64>().ok()).flatten() else { return text.to_string() };
    let steps: &[(f64, Unit)] = if crate::edition::HAS_BANKING { &[(1e7, Unit::Cr)] } else { &[(1e9, Unit::B), (1e6, Unit::M), (1e4, Unit::K)] };
    let Some((_, unit)) = steps.iter().find(|s| v >= s.0) else { return text.to_string() };
    let x = v / unit.divisor();
    let d = (0..2).find(|d| (x * 10f64.powi(*d) - (x * 10f64.powi(*d)).round()).abs() < 1e-6).unwrap_or(2) as usize;
    format!("{}{}{}", if digits.len() < t.len() { "\u{2212}" } else { "" }, crate::models::format_with_commas(x, d), chart_suffix(unit.divisor()))
}

/// A node's outlines.
fn shape(n: &Node, place: Place) -> Vec<Ring> {
    let v = |k: &str| n.attrs.get(k).and_then(|v| numbers(v).first().copied()).unwrap_or(0.0);
    match n.tag.as_str() {
        "path" => n.attrs.get("d").map(|d| outline(d, place)).unwrap_or_default(),
        "rect" => {
            let (x, y, w, h) = (v("x"), v("y"), v("width").max(0.0), v("height").max(0.0));
            let r = v("rx").min(w / 2.0).min(h / 2.0);
            if r > 0.0 {
                let (l, t, e, b) = (x + r, y + r, x + w, y + h);
                let d = format!("M{l} {y}H{0}A{r} {r} 0 0 1 {e} {t}V{1}A{r} {r} 0 0 1 {0} {b}H{l}A{r} {r} 0 0 1 {x} {1}V{t}A{r} {r} 0 0 1 {l} {y}Z", e - r, b - r);
                return outline(&d, place);
            }
            vec![Ring { pts: [pos2(x, y), pos2(x + w, y), pos2(x + w, y + h), pos2(x, y + h)].map(|p| place.at(p)).to_vec(), closed: true }]
        }
        "circle" => {
            let (x, y, r) = (v("cx"), v("cy"), v("r"));
            outline(&format!("M{0} {y}A{r} {r} 0 1 1 {1} {y}A{r} {r} 0 1 1 {0} {y}Z", x - r, x + r), place)
        }
        "line" => vec![Ring { pts: vec![place.at(pos2(v("x1"), v("y1"))), place.at(pos2(v("x2"), v("y2")))], closed: false }],
        _ => Vec::new(),
    }
}

/// How round the corners of a rectangle are, in the picture's own size.
fn corner(n: &Node, k: f32) -> Option<f32> {
    let v = |a: &str| n.attrs.get(a).and_then(|v| numbers(v).first().copied()).unwrap_or(0.0);
    let r = v("rx").min(v("width") / 2.0).min(v("height") / 2.0) * k;
    (n.tag == "rect" && r > 0.0).then_some(r)
}

/// A round symbol: Vega draws one as two half arcs.
fn disc_of(n: &Node, rings: &[Ring], whole: Rect) -> Option<(Pos2, f32)> {
    let [r] = rings else { return None };
    if n.tag == "circle" {
        return (whole.width() > 0.0).then_some((whole.center(), whole.width() / 2.0));
    }
    let d = n.attrs.get("d")?;
    let arcs = d.bytes().filter(|b| *b == b'A' || *b == b'a').count();
    let others = d.bytes().filter(|b| b.is_ascii_alphabetic() && !matches!(b, b'A' | b'a' | b'M' | b'Z' | b'z' | b'e')).count();
    let c = whole.center();
    let radius = whole.width() / 2.0;
    (arcs == 2 && others == 0 && radius > 0.0 && (whole.width() - whole.height()).abs() < 0.05 * radius + 0.02 && r.pts.iter().all(|p| ((*p - c).length() - radius).abs() < 0.05 * radius + 0.02)).then_some((c, radius))
}

/// The sides of the outlines; `all` closes the open ones too (a fill's edge).
fn sides(rings: &[Ring], all: bool) -> Vec<(Pos2, Pos2)> {
    let mut out = Vec::new();
    for r in rings {
        out.extend(r.pts.windows(2).map(|w| (w[0], w[1])));
        if let (true, [a, .., b]) = (r.closed || all, r.pts.as_slice()) {
            if a != b {
                out.push((*b, *a));
            }
        }
    }
    out
}

/// A line `w` wide as a shape: its triangles and its edge (a closed line has an outer and an inner one).
fn ribbon(r: &Ring, w: f32) -> (Vec<Tri>, Vec<Ring>) {
    let mut p = r.pts.clone();
    let loops = r.closed || p.len() > 2 && p.first() == p.last();
    if loops && p.first() == p.last() {
        p.pop();
    }
    let n = p.len();
    if n < 2 {
        return (Vec::new(), Vec::new());
    }
    let side = |i: usize| {
        let before = if i > 0 { Some(p[i] - p[i - 1]) } else { loops.then(|| p[0] - p[n - 1]) };
        let after = if i + 1 < n { Some(p[i + 1] - p[i]) } else { loops.then(|| p[0] - p[n - 1]) };
        let across = |v: Vec2| vec2(-v.y, v.x).normalized();
        match (before.map(across), after.map(across)) {
            (Some(a), Some(b)) => {
                let m = (a + b).normalized();
                // a sharp corner is cut off, not drawn out to a long point
                m * (w / 2.0 / m.dot(a).max(0.35))
            }
            (Some(a), None) | (None, Some(a)) => a * (w / 2.0),
            _ => Vec2::ZERO,
        }
    };
    let left: Vec<Pos2> = (0..n).map(|i| p[i] + side(i)).collect();
    let right: Vec<Pos2> = (0..n).map(|i| p[i] - side(i)).collect();
    let mut tris = Vec::with_capacity(n * 2);
    for i in 0..if loops { n } else { n - 1 } {
        let j = (i + 1) % n;
        tris.push([left[i], left[j], right[j]]);
        tris.push([left[i], right[j], right[i]]);
    }
    let back: Vec<Pos2> = right.into_iter().rev().collect();
    let edge = if loops { vec![Ring { pts: left, closed: true }, Ring { pts: back, closed: true }] } else { vec![Ring { pts: left.into_iter().chain(back).collect(), closed: true }] };
    (tris, edge)
}

fn dashed(rings: &[Ring], dash: &[f32]) -> Vec<(Pos2, Pos2)> {
    let mut out = Vec::new();
    for r in rings {
        let (mut i, mut left) = (0usize, dash[0].max(0.05));
        for (a, b) in sides(std::slice::from_ref(r), false) {
            let long = (b - a).length();
            let mut at = 0.0f32;
            while at < long && out.len() <= MOST {
                let to = (at + left).min(long);
                if i % 2 == 0 {
                    out.push((a + (b - a) * (at / long), a + (b - a) * (to / long)));
                }
                left -= to - at;
                at = to;
                if left <= 1e-4 {
                    i += 1;
                    left = dash[i % dash.len()].max(0.05);
                }
            }
        }
    }
    out
}

/// The triangles of a shape with a colour ramp, by colour: cut in strips along a straight ramp, in small pieces for a round one.
fn ramped(ramp: &Ramp, tris: Vec<Tri>, room: Rect) -> Vec<(Color32, Vec<Tri>)> {
    let mut out: Vec<(Color32, Vec<Tri>)> = (0..STEPS).map(|i| (ramp.colour((i as f32 + 0.5) / STEPS as f32), Vec::new())).collect();
    let step = |t: f32| ((t * STEPS as f32) as usize).min(STEPS - 1);
    if ramp.round {
        let mut left = tris;
        while let Some(t) = left.pop() {
            let sides = [(t[1] - t[0]).length(), (t[2] - t[1]).length(), (t[0] - t[2]).length()];
            let i = (0..3).max_by(|a, b| sides[*a].total_cmp(&sides[*b])).unwrap_or(0);
            if sides[i] > 5.0 && left.len() < 20_000 {
                let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
                let m = a + (b - a) * 0.5;
                left.push([a, m, c]);
                left.push([m, b, c]);
            } else {
                let c = pos2((t[0].x + t[1].x + t[2].x) / 3.0, (t[0].y + t[1].y + t[2].y) / 3.0);
                out[step(ramp.at(c, room).max(0.0))].1.push(t);
            }
        }
        return out;
    }
    for t in tris {
        let at = t.map(|p| ramp.at(p, room));
        let (lo, hi) = (at.iter().copied().fold(f32::MAX, f32::min), at.iter().copied().fold(f32::MIN, f32::max));
        for (i, strip) in out.iter_mut().enumerate() {
            let from = if i == 0 { f32::MIN } else { i as f32 / STEPS as f32 };
            let to = if i == STEPS - 1 { f32::MAX } else { (i + 1) as f32 / STEPS as f32 };
            if hi < from || lo > to {
                continue;
            }
            let half = |shape: Vec<(Pos2, f32)>, keep: &dyn Fn(f32) -> f32| {
                let mut next = Vec::with_capacity(shape.len() + 1);
                for j in 0..shape.len() {
                    let (p, q) = (shape[j], shape[(j + 1) % shape.len()]);
                    let (a, b) = (keep(p.1), keep(q.1));
                    if a >= 0.0 {
                        next.push(p);
                    }
                    if (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0) {
                        let k = a / (a - b);
                        next.push((p.0 + (q.0 - p.0) * k, p.1 + (q.1 - p.1) * k));
                    }
                }
                next
            };
            let mut p: Vec<(Pos2, f32)> = t.iter().copied().zip(at).collect();
            if i > 0 {
                p = half(p, &|v| v - from);
            }
            if i < STEPS - 1 {
                p = half(p, &|v| to - v);
            }
            for j in 1..p.len().saturating_sub(1) {
                strip.1.push([p[0].0, p[j].0, p[j + 1].0]);
            }
        }
    }
    out
}
