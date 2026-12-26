//! The one number formatter (v6 F3): the six display units and the rules every screen, chart and
//! export follows. Plain functions, no drawing.
//!
//! * Units: Plain, K (thousand), L (lakh), M (million), Cr (crore), B (billion).
//! * Axis ticks never repeat: if two ticks would read the same, decimals are added until they differ
//!   (so "1B, 1B, 0B" never happens).
//! * Bar values keep two significant figures on the smallest bar (120.3 M shown in billions reads
//!   0.12 B, not 0.1 B).

/// A display unit for amounts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Plain,
    K,
    L,
    M,
    Cr,
    B,
}

impl Unit {
    /// Menu order.
    pub const ALL: [Unit; 6] = [Unit::Plain, Unit::K, Unit::L, Unit::M, Unit::Cr, Unit::B];

    /// What the amount is divided by.
    pub fn divisor(self) -> f64 {
        match self {
            Unit::Plain => 1.0,
            Unit::K => 1_000.0,
            Unit::L => 100_000.0,
            Unit::M => 1_000_000.0,
            Unit::Cr => 10_000_000.0,
            Unit::B => 1_000_000_000.0,
        }
    }

    /// The text after the number; empty for Plain.
    pub fn suffix(self) -> &'static str {
        match self {
            Unit::Plain => "",
            Unit::K => "K",
            Unit::L => "L",
            Unit::M => "M",
            Unit::Cr => "Cr",
            Unit::B => "B",
        }
    }

    /// The word for menus.
    pub fn label(self) -> &'static str {
        match self {
            Unit::Plain => "Plain",
            Unit::K => "Thousand",
            Unit::L => "Lakh",
            Unit::M => "Million",
            Unit::Cr => "Crore",
            Unit::B => "Billion",
        }
    }
}

/// The unit an amount divided by `divisor` is in; `None` for a divisor that is not one of the six.
pub fn unit_of_divisor(divisor: f64) -> Option<Unit> {
    Unit::ALL.into_iter().find(|u| (u.divisor() - divisor).abs() < 1e-9 * u.divisor())
}

/// What a chart writes after an amount on its labels and value axis (v6 V2, the prototype's `fmtNum`): "583.0M", "1.2B",
/// "45K", but "12.5 Cr" and "3.0 L" with a space; nothing for Plain or a scale that is not one of the six units.
pub fn chart_suffix(divisor: f64) -> &'static str {
    match unit_of_divisor(divisor) {
        Some(Unit::K) => "K",
        Some(Unit::L) => " L",
        Some(Unit::M) => "M",
        Some(Unit::Cr) => " Cr",
        Some(Unit::B) => "B",
        _ => "",
    }
}

/// The text shown for a number that is missing or not finite. Never "0".
pub const NO_NUMBER: &str = "\u{2014}";

/// `value` in `unit` with `decimals`, thousands separators and the suffix ("25.00 M"); Plain has no suffix.
pub fn format(value: f64, unit: Unit, decimals: usize) -> String {
    if !value.is_finite() {
        return NO_NUMBER.to_string();
    }
    let body = crate::models::format_with_commas(value / unit.divisor(), decimals);
    match unit {
        Unit::Plain => body,
        u => format!("{} {}", body, u.suffix()),
    }
}

/// Decimals for the value labels of bars: at least `base`, and enough that the smallest non-zero value
/// (already divided into the unit) shows two significant figures, up to 3 decimals.
pub fn label_decimals(scaled_values: impl IntoIterator<Item = f64>, base: usize) -> usize {
    let min = scaled_values.into_iter().filter(|v| v.is_finite() && *v != 0.0).map(f64::abs).fold(f64::INFINITY, f64::min);
    if !min.is_finite() {
        return base;
    }
    let need = (1.0 - min.log10().floor()).clamp(1.0, 3.0) as usize;
    base.max(need)
}

/// Decimals for the tick labels of an axis: `start` (what the step needs), raised until no two tick
/// labels read the same. Gives up at 6.
pub fn distinct_tick_decimals(ticks: &[f64], start: usize) -> usize {
    let mut d = start;
    while d < 6 {
        let mut seen = std::collections::HashSet::new();
        let all_distinct = ticks.iter().all(|t| seen.insert(crate::models::format_with_commas(*t, d)));
        if all_distinct {
            return d;
        }
        d += 1;
    }
    d
}

/// Decimals for the labels of an axis whose gridlines need not sit on round numbers: the fewest that keep every label within
/// 1% of a gridline gap of the value it marks, and no two alike. 2.5 is never written "3".
pub fn true_tick_decimals(ticks: &[f64]) -> usize {
    let gap = ticks.windows(2).map(|w| (w[1] - w[0]).abs()).filter(|g| *g > 0.0).fold(f64::INFINITY, f64::min);
    if !gap.is_finite() {
        return 0;
    }
    let off = |d: usize| {
        let f = 10f64.powi(d as i32);
        ticks.iter().map(|t| ((t * f).round() / f - t).abs()).fold(0.0, f64::max)
    };
    let d = (0..12).find(|d| off(*d) <= gap * 0.01).unwrap_or(12);
    distinct_tick_decimals(ticks, d)
}

/// A money scale: the value is divided by `divisor` and shown with `suffix`
/// ("2.50 Cr"); reports name it in the header with `unit` ("Balance (USD Cr)", or "Balance (Cr)" with no currency).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoneyScale {
    pub divisor: f64,
    pub suffix: &'static str,
}

pub const SCALE_THOUSAND: MoneyScale = MoneyScale { divisor: 1_000.0, suffix: "K" };
pub const SCALE_MILLION: MoneyScale = MoneyScale { divisor: 1_000_000.0, suffix: "M" };
pub const SCALE_LAKH: MoneyScale = MoneyScale { divisor: 100_000.0, suffix: "L" };
pub const SCALE_CRORE: MoneyScale = MoneyScale { divisor: 10_000_000.0, suffix: "Cr" };
pub const SCALE_BILLION: MoneyScale = MoneyScale { divisor: 1_000_000_000.0, suffix: "B" };

/// The currency the user typed (Settings, "Money shown in"); empty = none is shown. No currency is ever assumed.
static CURRENCY: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());

/// The longest currency text that is kept.
pub const MAX_CURRENCY_CHARS: usize = 8;

pub fn set_currency(text: &str) {
    let clean: String = text.trim().chars().filter(|c| !c.is_control()).take(MAX_CURRENCY_CHARS).collect();
    *CURRENCY.write().unwrap_or_else(|e| e.into_inner()) = clean;
}

pub fn currency() -> String {
    CURRENCY.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `word` with the currency before it: "USD Crore"; whichever of the two is empty is left out.
pub fn with_currency(word: &str) -> String {
    let c = currency();
    match (c.is_empty(), word.is_empty()) {
        (true, _) => word.to_string(),
        (false, true) => c,
        (false, false) => format!("{c} {word}"),
    }
}

impl MoneyScale {
    /// The unit a column heading names: "Cr", or "USD Cr" once a currency is set.
    pub fn unit(&self) -> String {
        with_currency(self.suffix)
    }

    /// `value` divided by the scale, with thousands separators and the suffix: "25.00 M".
    pub fn format(&self, value: f64, decimals: usize) -> String {
        if !value.is_finite() {
            return NO_NUMBER.to_string();
        }
        format!("{} {}", crate::models::format_with_commas(value / self.divisor, decimals), self.suffix)
    }
}
