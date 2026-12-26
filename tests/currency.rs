//! The currency is never assumed: none is shown until one is typed, then it goes beside every unit.
//! One test only: the currency is process-wide, and this file is its own test program.

#[cfg(feature = "banking")]
use micro_parquet::cl1::unit_line;
use micro_parquet::dashboard::ItemUnit;
#[cfg(feature = "banking")]
use micro_parquet::models::NumberDisplayFormat;
use micro_parquet::numfmt::{currency, set_currency, with_currency, SCALE_CRORE};

#[test]
fn the_typed_currency_goes_beside_units_and_headings_and_none_is_assumed() {
    assert_eq!(currency(), "");
    assert_eq!(SCALE_CRORE.unit(), "Cr");
    #[cfg(feature = "banking")]
    assert_eq!(unit_line(NumberDisplayFormat::BdtCrore), "Figures in Crore");
    #[cfg(feature = "banking")]
    assert_eq!(unit_line(NumberDisplayFormat::Raw), "");

    set_currency("  USD ");
    assert_eq!(SCALE_CRORE.unit(), "USD Cr");
    assert_eq!(SCALE_CRORE.format(25_000_000.0, 2), "2.50 Cr", "the value itself keeps its short unit");
    #[cfg(feature = "banking")]
    assert_eq!(unit_line(NumberDisplayFormat::BdtCrore), "Figures in USD Crore");
    #[cfg(feature = "banking")]
    assert_eq!(unit_line(NumberDisplayFormat::Raw), "Figures in USD");
    assert_eq!(with_currency(ItemUnit::Absolute.short()), "USD");

    set_currency("");
    assert_eq!(with_currency(ItemUnit::Absolute.short()), "");
}
