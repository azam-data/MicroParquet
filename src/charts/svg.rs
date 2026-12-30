//! R15: a `ChartLayout` as one SVG picture, for the offline HTML page. The layout is the one the app and the PDF draw (same
//! geometry, same numbers), so the page shows the chart as it is on the dashboard. No scripts and no fonts are embedded; text takes
//! the page's font.

use super::layout::{ChartLayout, Face, Prim};
use egui::{Color32, Pos2};
use std::fmt::Write;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn paint(c: Color32) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    if a == 255 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("rgba({r},{g},{b},{:.3})", a as f32 / 255.0)
    }
}

fn n(v: f32) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The SVG text of `l`, `alt` as its spoken description.
pub fn layout_svg(l: &ChartLayout, alt: &str) -> String {
    let r = l.rect;
    let mut o = String::new();
    let _ = write!(o, "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\" role=\"img\" aria-label=\"{}\" preserveAspectRatio=\"xMidYMid meet\">", n(r.min.x), n(r.min.y), n(r.width()), n(r.height()), esc(alt));
    for p in &l.prims {
        match p {
            Prim::Rect { rect, fill, round } => {
                if round.iter().all(|x| *x <= 0.01) {
                    let _ = write!(o, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>", n(rect.min.x), n(rect.min.y), n(rect.width()), n(rect.height()), paint(*fill));
                } else {
                    // corners nw, ne, sw, se
                    let [nw, ne, sw, se] = round.map(|x| x.max(0.0).min(rect.width() / 2.0));
                    let (l0, t0, r0, b0) = (rect.left(), rect.top(), rect.right(), rect.bottom());
                    let _ = write!(
                        o,
                        "<path d=\"M{} {}H{}A{} {} 0 0 1 {} {}V{}A{} {} 0 0 1 {} {}H{}A{} {} 0 0 1 {} {}V{}A{} {} 0 0 1 {} {}Z\" fill=\"{}\"/>",
                        n(l0 + nw), n(t0), n(r0 - ne), n(ne), n(ne), n(r0), n(t0 + ne), n(b0 - se), n(se), n(se), n(r0 - se), n(b0), n(l0 + sw), n(sw), n(sw), n(l0), n(b0 - sw), n(t0 + nw), n(nw), n(nw), n(l0 + nw), n(t0), paint(*fill)
                    );
                }
            }
            Prim::Line { a, b, w, col } => {
                let _ = write!(o, "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"round\"/>", n(a.x), n(a.y), n(b.x), n(b.y), paint(*col), n(*w));
            }
            Prim::Tris { tris, fill } => {
                let d: String = tris.iter().map(|t| format!("M{} {}L{} {}L{} {}Z", n(t[0].x), n(t[0].y), n(t[1].x), n(t[1].y), n(t[2].x), n(t[2].y))).collect();
                let c = paint(*fill);
                // the hairline closes the seams of a solid shape; on a see-through one it would show as stripes
                let seam = if fill.a() == 255 { format!(" stroke=\"{c}\" stroke-width=\"0.3\"") } else { String::new() };
                let _ = write!(o, "<path d=\"{d}\" fill=\"{c}\"{seam}/>");
            }
            Prim::Flat { tris, outline, fill } => {
                let shapes: Vec<&[Pos2]> = if outline.is_empty() { tris.iter().map(|t| t.as_slice()).collect() } else { outline.iter().map(|r| r.as_slice()).collect() };
                let mut d = String::new();
                for s in shapes {
                    for (i, p) in s.iter().enumerate() {
                        let _ = write!(d, "{}{} {}", if i == 0 { 'M' } else { 'L' }, n(p.x), n(p.y));
                    }
                    d.push('Z');
                }
                let _ = write!(o, "<path d=\"{d}\" fill=\"{}\"/>", paint(*fill));
            }
            Prim::Circle { c, r, fill, ring } => {
                if let Some((w, col)) = ring {
                    let _ = write!(o, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"/>", n(c.x), n(c.y), n(*r + *w), paint(*col));
                }
                let _ = write!(o, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"/>", n(c.x), n(c.y), n(*r), paint(*fill));
            }
            Prim::Outline { c, r, w, col } => {
                let _ = write!(o, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{}\"/>", n(c.x), n(c.y), n(*r), paint(*col), n(*w));
            }
            Prim::Image { rect, pic } => {
                let _ = write!(o, "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" href=\"data:image/png;base64,{}\"/>", n(rect.min.x), n(rect.min.y), n(rect.width()), n(rect.height()), pic.png_b64);
            }
        }
    }
    for t in &l.texts {
        let weight = match t.face {
            Face::Semibold => " font-weight=\"600\"",
            Face::Bold => " font-weight=\"700\"",
            Face::Regular => "",
        };
        if t.angle != 0.0 {
            let size = t.turned_size();
            let p = t.turned_base(size.x, size.y);
            let _ = write!(o, "<text x=\"{x}\" y=\"{y}\" font-size=\"{}\" fill=\"{}\"{weight} transform=\"rotate({} {x} {y})\">{}</text>", n(t.pt), paint(t.colour), n(t.angle.to_degrees()), esc(&t.text), x = n(p.x), y = n(p.y));
            continue;
        }
        let lines: Vec<&str> = t.text.lines().collect();
        let count = lines.len().max(1) as f32;
        let line_h = t.rect.height() / count;
        for (i, line) in lines.iter().enumerate() {
            let y = t.rect.top() + line_h * (i as f32 + 0.5) + t.pt * 0.34;
            if lines.len() > 1 {
                let _ = write!(o, "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"{}\"{weight} text-anchor=\"middle\">{}</text>", n(t.rect.center().x), n(y), n(t.pt), paint(t.colour), esc(line));
            } else {
                let _ = write!(o, "<text x=\"{}\" y=\"{}\" font-size=\"{}\" fill=\"{}\"{weight}>{}</text>", n(t.rect.left()), n(y), n(t.pt), paint(t.colour), esc(line));
            }
        }
    }
    o.push_str("</svg>");
    o
}

/// A web page with one drawing: it needs no other file, no script and no network. Resting the pointer on a mark shows its numbers.
pub fn layout_page(l: &ChartLayout, title: &str, notes: &[String]) -> String {
    let mut spots = String::new();
    for m in &l.marks {
        let r = m.rect.expand(1.0);
        let _ = write!(spots, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"transparent\"><title>{}</title></rect>", n(r.min.x), n(r.min.y), n(r.width()), n(r.height()), esc(&m.tip));
    }
    // a line chart has a strip for each period, from half way to the one before to half way to the next
    for (i, c) in l.crosshairs.iter().enumerate() {
        let left = i.checked_sub(1).and_then(|k| l.crosshairs.get(k)).map(|b| (b.x + c.x) / 2.0).unwrap_or(c.x - 4.0);
        let right = l.crosshairs.get(i + 1).map(|b| (b.x + c.x) / 2.0).unwrap_or(c.x + 4.0);
        let _ = write!(spots, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"transparent\"><title>{}</title></rect>", n(left), n(c.y0), n(right - left), n(c.y1 - c.y0), esc(&c.tip));
    }
    let svg = layout_svg(l, title).replace("</svg>", &format!("{spots}</svg>"));
    let notes: String = notes.iter().map(|x| format!("<p>{}</p>", esc(x))).collect();
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\"/>\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"/>\n<title>{0}</title>\n<style>body{{margin:0 auto;padding:24px;max-width:1200px;background:{1};color:#475569;font-family:system-ui,sans-serif;font-size:13px}}svg{{width:100%;height:auto;max-height:85vh}}p{{margin:4px 0}}</style>\n</head>\n<body>\n{svg}\n{notes}\n</body>\n</html>\n",
        esc(title),
        paint(l.surface)
    )
}
