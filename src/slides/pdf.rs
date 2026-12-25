//! A deck as a PDF: every slide of the file on a page of its own size, drawn from the same marks as the page on screen.

use super::scene::{self, Ctx};
use crate::charts::pdf::{add_fonts, draw_layout, ChartArea, PdfMeasure};
use anyhow::{bail, Context, Result};
use printpdf::{Mm, PdfDocument};

const MM_PER_PT: f32 = 25.4 / 72.0;

pub fn build(ctx: &Ctx, title: &str) -> Result<Vec<u8>> {
    let list = ctx.out();
    if list.is_empty() {
        bail!("The deck has no slides to save. Add a slide first.");
    }
    if let Some(p) = super::checks::points(ctx).into_iter().find(|p| p.text.contains(super::checks::STILL_WORKING)) {
        bail!("Slide {} {}. Wait a moment, then save again.", ctx.number_of(p.slide), p.text);
    }
    let (w, h) = ctx.deck.size.points();
    let (w, h) = (Mm(w * MM_PER_PT), Mm(h * MM_PER_PT));
    let (doc, page, layer) = PdfDocument::new(title, w, h, "Slide");
    let fonts = add_fonts(&doc)?;
    let m = PdfMeasure::new();
    for (n, (i, part)) in list.iter().enumerate() {
        let Some(s) = ctx.deck.slides.get(*i) else { continue };
        let (page, layer) = if n == 0 { (page, layer) } else { doc.add_page(w, h, "Slide") };
        let mut l = scene::slide(ctx, s, *part, &m);
        // the paper goes a little over the page, so that no hairline of the page shows at its edge
        if let Some(crate::charts::layout::Prim::Rect { rect, .. }) = l.prims.first_mut() {
            *rect = rect.expand(2.0);
        }
        draw_layout(&doc.get_page(page).get_layer(layer), &fonts, &l, ChartArea { left_mm: 0.0, top_mm: h.0, width_mm: w.0, height_mm: h.0 });
    }
    doc.save_to_bytes().context("The PDF could not be made")
}

pub fn write(path: &std::path::Path, ctx: &Ctx, title: &str) -> Result<()> {
    super::write_file(path, &build(ctx, title)?, "the PDF reader")
}
