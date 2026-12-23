//! Test helper: which window pixels does no panel, frame or fill paint fully? The GPU clears the window first, and any
//! pixel the app's own shapes leave partly uncovered shows that clear colour through (the black strip and grey lines the
//! owner saw on Windows at 125%). Text and pictures are left out: only solid fills count as paint.

/// Pixels a frame leaves less than fully painted.
pub(crate) struct Uncovered {
    pub(crate) count: usize,
    /// a few of them, in pixels, for the failure message
    pub(crate) samples: Vec<(usize, usize, f32)>,
    /// the box round all of them, in pixels
    pub(crate) bounds: Option<(usize, usize, usize, usize)>,
    pub(crate) size: (usize, usize),
}

impl std::fmt::Display for Uncovered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} of {}x{} pixels not fully painted, within {:?}; e.g. (x, y, cover) {:?}", self.count, self.size.0, self.size.1, self.bounds, self.samples)
    }
}

/// Lays every solid triangle of the frame over an empty window, as the renderer blends them, and lists the pixels whose
/// total cover stays under 99.5%.
pub(crate) fn uncovered(ctx: &egui::Context, out: egui::FullOutput) -> Uncovered {
    let ppp = out.pixels_per_point;
    let screen = ctx.content_rect();
    let (w, h) = ((screen.width() * ppp).round() as usize, (screen.height() * ppp).round() as usize);
    let mut cover = vec![0.0f32; w * h];
    let prims = ctx.tessellate(out.shapes, ppp);
    for p in prims {
        let egui::epaint::Primitive::Mesh(m) = p.primitive else { continue };
        if m.texture_id != egui::TextureId::default() {
            continue; // pictures (emoji, charts) never stand in for a panel's fill
        }
        let clip = p.clip_rect;
        let (cx0, cy0) = ((clip.left() * ppp).max(0.0), (clip.top() * ppp).max(0.0));
        let (cx1, cy1) = ((clip.right() * ppp).min(w as f32), (clip.bottom() * ppp).min(h as f32));
        for t in m.indices.chunks_exact(3) {
            let (Some(a), Some(b), Some(c)) = (m.vertices.get(t[0] as usize), m.vertices.get(t[1] as usize), m.vertices.get(t[2] as usize)) else { continue };
            // a glyph samples the font atlas across the triangle; a solid fill samples one white texel
            if a.uv != b.uv || a.uv != c.uv {
                continue;
            }
            let (aa, ab, ac) = (a.color.a() as f32 / 255.0, b.color.a() as f32 / 255.0, c.color.a() as f32 / 255.0);
            if aa == 0.0 && ab == 0.0 && ac == 0.0 {
                continue;
            }
            let (p0, p1, p2) = (a.pos * ppp, b.pos * ppp, c.pos * ppp);
            let den = (p1.y - p2.y) * (p0.x - p2.x) + (p2.x - p1.x) * (p0.y - p2.y);
            if den.abs() < 1e-9 {
                continue;
            }
            let x0 = p0.x.min(p1.x).min(p2.x).max(cx0).floor().max(0.0) as usize;
            let x1 = (p0.x.max(p1.x).max(p2.x).min(cx1).ceil() as usize).min(w);
            let y0 = p0.y.min(p1.y).min(p2.y).max(cy0).floor().max(0.0) as usize;
            let y1 = (p0.y.max(p1.y).max(p2.y).min(cy1).ceil() as usize).min(h);
            let solid = aa >= 1.0 && ab >= 1.0 && ac >= 1.0;
            for y in y0..y1 {
                let py = y as f32 + 0.5;
                if py < cy0 || py > cy1 {
                    continue;
                }
                for x in x0..x1 {
                    let px = x as f32 + 0.5;
                    if px < cx0 || px > cx1 {
                        continue;
                    }
                    let l0 = ((p1.y - p2.y) * (px - p2.x) + (p2.x - p1.x) * (py - p2.y)) / den;
                    let l1 = ((p2.y - p0.y) * (px - p2.x) + (p0.x - p2.x) * (py - p2.y)) / den;
                    let l2 = 1.0 - l0 - l1;
                    if l0 < -1e-4 || l1 < -1e-4 || l2 < -1e-4 {
                        continue;
                    }
                    let alpha = if solid { 1.0 } else { (l0 * aa + l1 * ab + l2 * ac).clamp(0.0, 1.0) };
                    let i = y * w + x;
                    if let Some(cv) = cover.get_mut(i) {
                        *cv += alpha * (1.0 - *cv);
                    }
                }
            }
        }
    }
    let mut res = Uncovered { count: 0, samples: Vec::new(), bounds: None, size: (w, h) };
    for (i, cv) in cover.iter().enumerate() {
        if *cv < 0.995 {
            let (x, y) = (i % w, i / w);
            res.count += 1;
            if res.samples.len() < 8 {
                res.samples.push((x, y, *cv));
            }
            res.bounds = Some(match res.bounds {
                None => (x, y, x, y),
                Some((a, b, c, d)) => (a.min(x), b.min(y), c.max(x), d.max(y)),
            });
        }
    }
    res
}
