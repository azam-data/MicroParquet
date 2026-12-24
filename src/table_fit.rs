//! How a table is made to fit the paper: the dashboard's PDF cards and PowerPoint slides ask here for a text size, column widths and
//! headings on as many lines as they need, so that no text ever lies over its neighbour.

use crate::charts::axis::wrap_text;

/// The label column takes at most this share of the width; a longer label goes on to a second line, or is cut.
const LABEL_SHARE: f32 = 0.35;

pub(crate) struct Fit {
    /// The text size, one of the sizes offered.
    pub(crate) pt: f32,
    /// The width of the label column and of each value column that fits.
    pub(crate) widths: Vec<f32>,
    /// The heading of each of those columns, in lines.
    pub(crate) head: Vec<Vec<String>>,
}

impl Fit {
    pub(crate) fn head_lines(&self) -> usize {
        self.head.iter().map(Vec::len).max().unwrap_or(1).max(1)
    }
}

/// Fits the first columns of a table (`rows` begin with their label) in `room`: at the largest of `sizes` at which every column fits,
/// else at the smallest with as many columns as fit (the label and one value at least). `size` measures (text, points, bold) in the
/// unit of `room`; `pad` is the air of one cell, both sides together.
pub(crate) fn fit(head: &[String], rows: &[Vec<String>], room: f32, sizes: &[f32], pad: f32, size: &dyn Fn(&str, f32, bool) -> f32) -> Fit {
    let widest = |j: usize, pt: f32| rows.iter().filter_map(|r| r.get(j)).map(|c| size(c, pt, false)).fold(0.0, f32::max);
    // the narrowest a column can be: its widest number, and the longest word of its heading
    let need = |j: usize, pt: f32| {
        let word = head[j].split_whitespace().map(|w| size(w, pt, true)).fold(0.0, f32::max);
        let w = widest(j, pt).max(word) + pad;
        if j == 0 && head.len() > 1 { w.min(room * LABEL_SHARE) } else { w }
    };
    let smallest = sizes.last().copied().unwrap_or(8.0);
    let pt = sizes.iter().copied().find(|pt| (0..head.len()).map(|j| need(j, *pt)).sum::<f32>() <= room).unwrap_or(smallest);
    let mut widths: Vec<f32> = Vec::new();
    let mut used = 0.0;
    for j in 0..head.len() {
        let w = need(j, pt);
        if j > 1 && used + w > room {
            break;
        }
        used += w;
        widths.push(w);
    }
    // what is left goes to the headings that would like one line
    let wish: Vec<f32> = widths.iter().enumerate().map(|(j, w)| (size(&head[j], pt, true) + pad - w).max(0.0)).collect();
    let (left, wished) = ((room - used).max(0.0), wish.iter().sum::<f32>());
    if wished > 0.0 {
        let k = (left / wished).min(1.0);
        widths.iter_mut().zip(&wish).for_each(|(w, x)| *w += x * k);
    }
    let head = widths.iter().enumerate().map(|(j, w)| wrap_text(&head[j], w - pad + 0.01, &|t| size(t, pt, true))).collect();
    Fit { pt, widths, head }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letters(t: &str, pt: f32, _: bool) -> f32 {
        t.chars().count() as f32 * pt / 10.0
    }

    fn table(cols: usize) -> (Vec<String>, Vec<Vec<String>>) {
        let head = std::iter::once("Branch".to_string()).chain((1..cols).map(|i| format!("Weighted average {i}"))).collect();
        let row = std::iter::once("Motijheel".to_string()).chain((1..cols).map(|_| "123,456.78".to_string())).collect();
        (head, vec![row])
    }

    #[test]
    fn a_narrow_table_keeps_the_first_size_and_one_line() {
        let (h, r) = table(3);
        let f = fit(&h, &r, 100.0, &[10.0, 8.0], 2.0, &letters);
        assert_eq!((f.pt, f.widths.len(), f.head_lines()), (10.0, 3, 1));
    }

    #[test]
    fn a_wider_one_gets_smaller_text_and_headings_on_more_lines() {
        let (h, r) = table(8);
        let f = fit(&h, &r, 90.0, &[10.0, 8.0], 2.0, &letters);
        assert_eq!((f.pt, f.widths.len()), (8.0, 8));
        assert!(f.head_lines() > 1);
        assert!(f.widths.iter().sum::<f32>() <= 90.01);
        for (j, w) in f.widths.iter().enumerate() {
            assert!(f.head[j].iter().all(|l| letters(l, 8.0, true) <= w - 2.0 + 0.02), "a heading is wider than its column");
            assert!(letters(&r[0][j], 8.0, false) <= w - 2.0 + 0.02, "a number is wider than its column");
        }
    }

    #[test]
    fn columns_that_cannot_fit_are_left_for_the_next_part() {
        let (h, r) = table(30);
        let f = fit(&h, &r, 90.0, &[10.0, 8.0], 2.0, &letters);
        assert!(f.widths.len() > 1 && f.widths.len() < 30);
        assert!(f.widths.iter().sum::<f32>() <= 90.01);
    }
}
