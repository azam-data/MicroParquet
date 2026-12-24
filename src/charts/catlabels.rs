//! Category labels (v6 V2, the prototype's rule): category names never run into each other. A name is written in full
//! when it fits its slot, else cut to what fits with "…" (at least two letters); the full name stays in the tooltip.
//! When even the shortest cut names would touch, only every n-th name is written, so two never overlap; the chart then
//! says the labels don't fit (and offers horizontal bars). The same rule in every renderer: the app and the PDF (one
//! layout), the PowerPoint, HTML, Excel and Python exports.
//!
//! v6 T4: periods ("Jan 2026", "2026 Q1") are never cut, a cut one ("Ma\u{2026}") could be March or May: every n-th is written in full.

/// The mark that ends a cut name.
pub const ELLIPSIS: char = '\u{2026}';

/// Letters a cut name keeps at least (before the "…").
pub const MIN_KEPT: usize = 2;

/// How the category labels of one axis are written.
#[derive(Clone, Debug)]
pub struct CatPlan {
    /// The labels as written (full or cut with "…"), same order as the categories.
    pub labels: Vec<String>,
    /// The height the labels need under the plot (one line).
    pub height: f32,
    /// Only every `step`-th label is written (1 = all of them).
    pub step: usize,
    /// True when at least one name was cut.
    pub cut: bool,
    /// The names are periods in time: the ones between two written ones are known, so leaving them out is no fault.
    pub periods: bool,
}

impl CatPlan {
    /// True when the label at `i` is written.
    pub fn shows(&self, i: usize) -> bool {
        i % self.step.max(1) == 0
    }

    /// False when names had to be left out (only every n-th written).
    pub fn fits(&self) -> bool {
        self.step <= 1 || self.periods
    }
}

/// `name` in full when it is at most `slot` wide, else cut to what fits with "…" (never shorter than two letters and "…").
pub fn fit_label(name: &str, slot: f32, width_of: &dyn Fn(&str) -> f32) -> String {
    if width_of(name) <= slot {
        return name.to_string();
    }
    let chars: Vec<char> = name.chars().collect();
    let mut keep = chars.len().saturating_sub(1);
    loop {
        let cut: String = chars.iter().take(keep).collect::<String>().trim_end().to_string();
        let s = format!("{}{}", cut, ELLIPSIS);
        if keep <= MIN_KEPT || width_of(&s) <= slot {
            return s;
        }
        keep -= 1;
    }
}

/// Every name (but "Other" and the blank one, at most two) has a year in it.
pub fn are_periods(names: &[String]) -> bool {
    let year = |n: &String| n.split(|c: char| !c.is_ascii_digit()).any(|d| d.len() == 4 && (d.starts_with("19") || d.starts_with("20")));
    let dated = names.iter().filter(|n| year(n)).count();
    dated >= 3 && dated + 2 >= names.len()
}

/// Plans the labels under a vertical axis: `band` is the width of one category, `width_of` measures a text, `line_h` is
/// the height of one line.
pub fn plan(names: &[String], band: f32, width_of: &dyn Fn(&str) -> f32, line_h: f32) -> CatPlan {
    let slot = (band - GAP_PX).max(1.0);
    let labels: Vec<String> = names.iter().map(|n| fit_label(n, slot, width_of)).collect();
    let cut = labels.iter().zip(names).any(|(l, n)| l != n);
    if cut && band > 0.0 && are_periods(names) {
        let step = ((longest(names, width_of) + GAP_PX) / band).ceil().max(1.0) as usize;
        return CatPlan { labels: names.to_vec(), height: line_h, step, cut: false, periods: true };
    }
    // the shortest cut names may still be wider than one band: write every n-th so neighbours keep a gap
    let widest = labels.iter().map(|l| width_of(l)).fold(0.0, f32::max);
    let step = if widest <= slot || band <= 0.0 { 1 } else { ((widest + GAP_PX) / band).ceil().max(1.0) as usize };
    CatPlan { labels, height: line_h, step, cut, periods: false }
}

/// The room kept between two neighbouring category names.
pub const GAP_PX: f32 = 4.0;

/// The widest label line (what a renderer reserves beside horizontal bars): the full names.
pub fn longest(names: &[String], width_of: &dyn Fn(&str) -> f32) -> f32 {
    names.iter().map(|n| width_of(n)).fold(0.0, f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wf(s: &str) -> f32 {
        s.chars().count() as f32 * 5.0
    }

    #[test]
    fn v2_names_fit_or_are_cut_with_an_ellipsis() {
        assert_eq!(fit_label("Jan", 60.0, &wf), "Jan");
        // 30 px holds 6 letters: 5 and the "…"
        assert_eq!(fit_label("Corporate deposits", 30.0, &wf), "Corpo\u{2026}");
        // a trailing space is not kept before the "…"
        assert_eq!(fit_label("Over 10 years", 30.0, &wf), "Over\u{2026}");
        // never shorter than two letters
        assert_eq!(fit_label("Treasury", 4.0, &wf), "Tr\u{2026}");
    }

    #[test]
    fn v2_plan_cuts_and_thins_so_no_two_names_touch() {
        let names: Vec<String> = ["1\u{2013}3 months", "6\u{2013}12 months", "Over 10 years"].map(String::from).to_vec();
        let p = plan(&names, 100.0, &wf, 13.0);
        assert_eq!((p.labels.clone(), p.step, p.cut), (names.clone(), 1, false));
        let p = plan(&names, 45.0, &wf, 13.0);
        assert!(p.cut && p.step == 1 && p.labels.iter().all(|l| wf(l) <= 41.0), "{:?}", p.labels);
        // bands narrower than "Ab…": every n-th name, with a gap between written ones
        let many: Vec<String> = (0..40).map(|i| format!("Branch {i}")).collect();
        let p = plan(&many, 8.0, &wf, 13.0);
        assert!(p.step > 1 && !p.fits());
        let widest = p.labels.iter().map(|l| wf(l)).fold(0.0, f32::max);
        assert!(p.step as f32 * 8.0 >= widest + GAP_PX);
    }

    #[test]
    fn t4_periods_are_thinned_not_cut() {
        let months: Vec<String> = (0..24).map(|i| format!("{} {}", ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][i % 12], 2025 + i / 12)).collect();
        let p = plan(&months, 20.0, &wf, 13.0);
        assert_eq!((p.labels.clone(), p.step, p.fits()), (months, 3, true));
        // account numbers and branch names are no periods
        assert!(!are_periods(&["Branch 1".to_string(), "Branch 2".to_string(), "Branch 3".to_string()]));
    }
}
