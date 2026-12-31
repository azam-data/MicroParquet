//! Data-label spots (v6 V2, the prototype's `placeChartLabels`): each label has a short list of places in order of
//! preference, and takes the first one that stays inside the chart and touches no other text, mark or line. A label with
//! no free place is left out and counted ("2 labels hidden to avoid overlap · point to a bar for its value"); its value
//! stays in the tooltip. A child of `layout`, so it works on the layout's own builder.

use super::*;

/// The steps a value inside a column moves down when the spot above is taken (the prototype's 14, 30, 46, 62 px from the
/// top, measured from the text's top).
const INSIDE_STEPS: [f32; 4] = [4.0, 20.0, 36.0, 52.0];

/// A column's value that did not fit above it: inside its end, in white or ink by contrast with the fill, at the first free
/// step. Takes the label off the hidden count when it is placed.
pub(super) fn inside_column(b: &mut Builder, key: super::super::labels::LabelKey, text: &str, positive: bool) {
    let (pidx, si, c) = key;
    let Some(r) = b.out.marks.iter().find(|m| m.panel == pidx && m.series == si && m.category == c && m.kind == MarkKind::Bar).map(|m| m.rect) else { return };
    let Some((fill, round)) = b.out.prims.iter().rev().find_map(|p| if let Prim::Rect { rect, fill, round } = p { (*rect == r).then_some((*fill, round.iter().copied().fold(0.0, f32::max))) } else { None }) else { return };
    let pt = t::data_label_pt();
    let sz = b.size(text, pt, LABEL_FACE);
    if r.width() < sz.x + 4.0 {
        return;
    }
    // a rounded end is narrower than the bar: the value starts where the round is wide enough for it
    let end = super::looks::round_inset(round, r.width() / 2.0, sz.x / 2.0 + 2.0);
    for d in INSIDE_STEPS.map(|d| d.max(end)) {
        if r.height() < d + sz.y + 2.0 {
            break;
        }
        let (anchor, at) = if positive { (Anchor::TopCentre, pos2(r.center().x, r.top() + d)) } else { (Anchor::BottomCentre, pos2(r.center().x, r.bottom() - d)) };
        let rect = b.rect_for(text, pt, LABEL_FACE, anchor, at);
        if b.out.texts.iter().any(|x| x.rect.intersects(rect)) {
            continue;
        }
        b.put(Role::Cell, text, anchor, at, pt, LABEL_FACE, contrast_text(fill));
        b.out.dropped.retain(|k| *k != key);
        return;
    }
}

/// A point's value on a line: above the point, else below, right, left, each clear of every text, mark and drawn line (the
/// prototype keeps a line's values off the line and its markers); with no clear spot it is left out and counted.
pub(super) fn point_label(b: &mut Builder, key: super::super::labels::LabelKey, text: &str, pt: Pos2, colour: Color32) {
    let off = t::MARKER_PX + 2.0;
    let spots = [
        (Anchor::BottomCentre, pos2(pt.x, pt.y - off)),
        (Anchor::TopCentre, pos2(pt.x, pt.y + off)),
        (Anchor::MidLeft, pos2(pt.x + off, pt.y)),
        (Anchor::MidRight, pos2(pt.x - off, pt.y)),
    ];
    let size = t::data_label_pt();
    for (anchor, at) in spots {
        if b.try_put_clear(Role::Label, text, anchor, at, size, LABEL_FACE, colour).is_some() {
            return;
        }
    }
    b.out.dropped.push(key);
}
