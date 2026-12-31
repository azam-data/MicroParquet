//! The donut, the pie and the half donut of the chart studio's look (`looks::RoundShape`): the parts of a whole, each with its name and
//! share beside it, and a legend with the values. A child of `layout`, so it works on the layout's own builder.

use super::super::looks::RoundShape;
use super::*;

pub(super) fn donut_form(b: &mut Builder, data: &ChartData, body: Rect, opts: &LayoutOpts, cm: &mut ColourMap) {
    let ink = b.ink;
    let shape = data.spec.marks.round;
    let half = shape == RoundShape::HalfDonut;
    let ink_c = rgb(ink.ink);
    let ink2_c = rgb(ink.ink2);
    let vk = value_kind(&data.spec, 0);
    let parts: Vec<(String, f64, u64)> = data
        .categories
        .iter()
        .enumerate()
        .filter_map(|(i, c)| data.values.first().and_then(|r| r.get(i)).copied().flatten().map(|v| (c.clone(), v, data.rows.first().and_then(|r| r.get(i)).copied().unwrap_or(0))))
        .collect();
    let refuse = |b: &mut Builder, msg: &str| {
        let w = b.width_fn(t::SUBTITLE_PT, Face::Regular);
        let lines = wrap_text(msg, body.width().min(520.0), &w);
        let lh = b.size("Ag", t::SUBTITLE_PT, Face::Regular).y;
        let top = body.center().y - lh * lines.len() as f32 / 2.0;
        for (i, l) in lines.iter().enumerate() {
            b.put(Role::Message, l, Anchor::TopCentre, pos2(body.center().x, top + lh * i as f32), t::SUBTITLE_PT, Face::Regular, ink2_c);
        }
        b.out.message = Some(msg.to_string());
    };
    if parts.len() < 2 {
        refuse(b, &format!("A {} needs at least 2 parts. Use a bar chart for a single value.", shape.word()));
        return;
    }
    if parts.iter().any(|p| p.1 < 0.0) {
        refuse(b, &format!("A {} shows parts of a whole, so every part must be positive. Use a bar chart for values with negatives.", shape.word()));
        return;
    }
    let total: f64 = parts.iter().map(|p| p.1).sum();
    if total <= 0.0 {
        refuse(b, &format!("A {} needs parts that add up to more than zero.", shape.word()));
        return;
    }
    cm.assign_all(&parts.iter().map(|p| p.0.clone()).collect::<Vec<_>>());
    let value_labels = b.lp.kind_on(vk);
    let legend_w = parts.iter().map(|p| b.size(&if value_labels { format!("{}  {} ({}%)", p.0, b.lp.text(p.1, vk, false), crate::models::format_with_commas(p.1 / total * 100.0, 0)) } else { p.0.clone() }, t::label_pt(), Face::Regular).x).fold(0.0, f32::max) + 40.0;
    let ring_area = Rect::from_min_max(body.min, pos2((body.right() - legend_w - t::MIN_SPACE_PX).max(body.left() + 60.0), body.bottom()));
    // labels outside the ring ("HC  64%"), with leader lines, when the ring area has room for them on both sides
    let share_on = b.lp.mode != LabelMode::None && b.lp.percent;
    let ring_texts: Vec<Option<String>> = parts
        .iter()
        .map(|(n, v, _)| {
            let share = *v / total * 100.0;
            // a part under 1% has no label on the ring (it is in the legend and the tooltip)
            (share >= 1.0).then(|| if share_on { format!("{}  {}%", n, crate::models::format_with_commas(share, 0)) } else { n.clone() })
        })
        .collect();
    let ring_label_w = ring_texts.iter().flatten().map(|x| b.size(x, t::label_pt(), Face::Regular).x).fold(0.0, f32::max);
    let ring_lh = b.size("Ag", t::label_pt(), Face::Regular).y;
    let with_labels = ring_texts.iter().any(|x| x.is_some()) && ring_area.width().min(ring_area.height() * 1.6) / 2.0 - ring_label_w - 3.0 * t::MIN_SPACE_PX >= 40.0;
    // a half donut has the whole height for its radius
    let tall = if half { ring_area.height() } else { ring_area.height() / 2.0 };
    let r_out = if with_labels {
        (ring_area.width() / 2.0 - ring_label_w - 3.0 * t::MIN_SPACE_PX).min(tall - ring_lh).max(10.0)
    } else {
        (ring_area.width() / 2.0).min(tall) - t::MIN_SPACE_PX
    }
    .max(10.0);
    let c = if half { pos2(ring_area.center().x, ring_area.center().y + r_out / 2.0) } else { ring_area.center() };
    let r_in = r_out * shape.hole(DONUT_HOLE);
    let (start, sweep) = shape.sweep();
    let gap_angle = t::SEGMENT_GAP_PX / ((r_out + r_in) / 2.0);
    let mut a = start;
    for (i, (name, v, rows)) in parts.iter().enumerate() {
        let frac = (*v / total) as f32;
        let (a0, a1) = (a, a + frac * sweep);
        a = a1;
        let colour = rgb(cm.get(name).unwrap_or(Colour::Slot(i)).hex(opts.dark));
        let (s0, s1) = (a0 + gap_angle / 2.0, (a1 - gap_angle / 2.0).max(a0 + gap_angle / 2.0));
        let steps = (((s1 - s0) / 0.05).ceil() as usize).max(1);
        let pt = |ang: f32, r: f32| pos2(c.x + r * ang.sin(), c.y - r * ang.cos());
        let mut tris = Vec::new();
        for k in 0..steps {
            let (x0, x1) = (s0 + (s1 - s0) * k as f32 / steps as f32, s0 + (s1 - s0) * (k + 1) as f32 / steps as f32);
            tris.push([pt(x0, r_out), pt(x1, r_out), pt(x1, r_in)]);
            tris.push([pt(x0, r_out), pt(x1, r_in), pt(x0, r_in)]);
        }
        b.out.prims.push(Prim::Tris { tris, fill: colour });
        let mid = (a0 + a1) / 2.0;
        let rect = Rect::from_center_size(pt(mid, (r_out + r_in) / 2.0), vec2(r_out - r_in, r_out - r_in));
        let tip = format!("{}: {}\n{}: {}\n{}% of the total\n{} rows", data.spec.axis_word(), name, data.measure_names.first().cloned().unwrap_or_else(|| "Value".to_string()), value_text(scaled(*v, vk, opts), vk, opts.decimals, false), crate::models::format_with_commas(*v / total * 100.0, 1), crate::models::format_with_commas(*rows as f64, 0));
        b.out.marks.push(Mark { rect, kind: MarkKind::Slice, panel: 0, series: 0, category: i, value: Some(*v), tip, slice: Some(SliceShape { centre: c, r_in, r_out, a0, a1 }) });
    }
    if with_labels {
        // each label on its side of the ring, nudged apart vertically so none overlaps another; a label that finds no room stays out
        let top = ring_area.top() + ring_lh / 2.0;
        let bottom = ring_area.bottom() - ring_lh / 2.0;
        let mut acc = start;
        let mut placed: Vec<(usize, f32, bool, Pos2, Pos2)> = Vec::new(); // (part, label y, right side, ring point, elbow)
        for (i, (_, v, _)) in parts.iter().enumerate() {
            let frac = (*v / total) as f32 * sweep;
            let mid = acc + frac / 2.0;
            acc += frac;
            if ring_texts[i].is_none() {
                continue;
            }
            let pt = |r: f32| pos2(c.x + r * mid.sin(), c.y - r * mid.cos());
            let (p0, p1) = (pt(r_out + 2.0), pt(r_out + 12.0));
            placed.push((i, p1.y.clamp(top, bottom), mid.sin() >= 0.0, p0, p1));
        }
        for right in [true, false] {
            let mut side: Vec<&mut (usize, f32, bool, Pos2, Pos2)> = placed.iter_mut().filter(|p| p.2 == right).collect();
            // in the order of the parts' own places on the ring (not of the clamped label heights), so leader lines never cross
            side.sort_by(|a, c2| a.4.y.partial_cmp(&c2.4.y).unwrap_or(std::cmp::Ordering::Equal));
            let gap = ring_lh + 2.0;
            for k in 1..side.len() {
                if side[k].1 < side[k - 1].1 + gap {
                    side[k].1 = side[k - 1].1 + gap;
                }
            }
            // the last ones pushed below the area are moved back up (and dropped if they still do not fit)
            for k in (0..side.len()).rev() {
                let limit = if k + 1 < side.len() { side[k + 1].1 - gap } else { bottom };
                if side[k].1 > limit {
                    side[k].1 = limit;
                }
            }
        }
        let leader = rgb(ink.muted);
        let mut last_y: [f32; 2] = [f32::NEG_INFINITY; 2];
        placed.sort_by(|a, c2| a.1.partial_cmp(&c2.1).unwrap_or(std::cmp::Ordering::Equal));
        for (i, y, right, p0, p1) in placed {
            let side_ix = right as usize;
            if y < top - 0.5 || y < last_y[side_ix] + ring_lh {
                continue;
            }
            let x = if right { c.x + r_out + 26.0 } else { c.x - r_out - 26.0 };
            let text = ring_texts[i].clone().unwrap_or_default();
            let anchor = if right { Anchor::MidLeft } else { Anchor::MidRight };
            let end = pos2(if right { x - 3.0 } else { x + 3.0 }, y);
            if b.try_put(Role::Label, &text, anchor, pos2(x, y), t::label_pt(), Face::Regular, ink_c).is_some() {
                last_y[side_ix] = y;
                b.out.prims.push(Prim::Line { a: p0, b: p1, w: t::GRID_PX, col: leader });
                b.out.prims.push(Prim::Line { a: p1, b: end, w: t::GRID_PX, col: leader });
            }
        }
    }
    // the total: in the hole, on the base line of a half donut, or under the legend of a pie, which has no hole
    let total_text = value_text(scaled(total, vk, opts), vk, opts.decimals, false);
    let total_at = match shape {
        RoundShape::Donut => Some(pos2(c.x, c.y - 2.0)),
        RoundShape::HalfDonut => Some(pos2(c.x, c.y - t::TITLE_PT * 1.4)),
        RoundShape::Pie => None,
    };
    if let Some(at) = total_at {
        b.put(Role::Centre, &total_text, Anchor::Centre, at, t::TITLE_PT, Face::Semibold, ink_c);
        b.put(Role::Centre, "Total", Anchor::TopCentre, pos2(at.x, at.y + 2.0 + t::TITLE_PT * 0.6), t::label_pt(), Face::Regular, ink2_c);
    }
    // legend on the right with the values and shares
    let line_h = b.size("Ag", t::label_pt(), Face::Regular).y;
    // many parts: the legend lines close up, and the ones that still do not fit are named "and N more" (all are on the ring and in the tooltip)
    let mut lh = line_h + 8.0;
    if lh * parts.len() as f32 > body.height() {
        lh = (body.height() / parts.len() as f32).max(line_h + 1.0);
    }
    let shown_parts = ((body.height() / lh).floor() as usize).clamp(1, parts.len());
    let more = parts.len() - shown_parts;
    let shown_parts = if more > 0 { shown_parts.saturating_sub(1).max(1) } else { shown_parts };
    let more = parts.len() - shown_parts;
    let top = body.center().y - lh * (shown_parts + usize::from(more > 0)) as f32 / 2.0;
    let sw = t::MARKER_PX + 2.0;
    if more > 0 {
        let x = body.right() - legend_w;
        b.put(Role::Legend, &format!("and {} more", more), Anchor::MidLeft, pos2(x + sw + 6.0, top + lh * shown_parts as f32 + lh / 2.0), t::label_pt(), Face::Regular, ink2_c);
    }
    for (i, (name, v, _)) in parts.iter().enumerate().take(shown_parts) {
        let y = top + lh * i as f32;
        let colour = rgb(cm.get(name).unwrap_or(Colour::Slot(i)).hex(opts.dark));
        let x = body.right() - legend_w;
        let swatch = Rect::from_min_size(pos2(x, y + (lh - sw) / 2.0), vec2(sw, sw));
        b.rect(swatch, colour, [2.0; 4]);
        let text = if value_labels { format!("{}  {} ({}%)", name, b.lp.text(*v, vk, false), crate::models::format_with_commas(*v / total * 100.0, 0)) } else { name.to_string() };
        let tr = b.put(Role::Legend, &text, Anchor::MidLeft, pos2(x + sw + 6.0, y + lh / 2.0), t::label_pt(), Face::Regular, ink2_c);
        b.out.legend.push(LegendItem { name: name.clone(), swatch, text: tr, colour });
    }
    if total_at.is_none() {
        let y = top + lh * (shown_parts + usize::from(more > 0)) as f32 + lh / 2.0;
        if y + line_h / 2.0 <= body.bottom() {
            b.put(Role::Centre, &format!("Total  {total_text}"), Anchor::MidLeft, pos2(body.right() - legend_w + sw + 6.0, y), t::label_pt(), Face::Semibold, ink_c);
        }
    }
    b.out.panels.push(PanelLayout { kind: ChartKind::Donut, title: String::new(), plot: ring_area, lo: 0.0, hi: 1.0, horizontal: false, ticks: Vec::new() });
}
