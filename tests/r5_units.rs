//! R5: Pivotry shows plain amounts by default, MicroParquet keeps Crore. The edition decides, nothing else.

use micro_parquet::dashboard::{heading_with_unit, CellKind, ItemUnit};
use micro_parquet::edition;
use micro_parquet::kpi::{resolved_unit, KpiSpec, KpiUnit};
use micro_parquet::models::format_metric_value;

#[test]
fn r5_default_money_scale_follows_the_edition() {
    let shown = format_metric_value(25_000_000.0, "Revenue", None, edition::default_number_format(), 2);
    if edition::HAS_BANKING {
        assert_eq!(shown, "2.50 Cr");
    } else {
        assert_eq!(shown, "25,000,000.00");
        assert!(!shown.contains("Cr"));
    }
}

#[test]
fn r5_dashboard_items_and_kpi_cards_use_the_edition_unit() {
    let unit = ItemUnit::default();
    let heading = heading_with_unit("Revenue", CellKind::Money, unit);
    let card = resolved_unit(&KpiSpec::default(), false, KpiUnit::Auto);
    if edition::HAS_BANKING {
        assert_eq!(unit, ItemUnit::Crore);
        assert_eq!(heading, "Revenue (Cr)");
        assert_eq!(card, KpiUnit::Crore);
    } else {
        assert_eq!(unit, ItemUnit::Absolute);
        assert_eq!(heading, "Revenue");
        assert_eq!(card, KpiUnit::Absolute);
    }
    // A unit the user chose is never overridden.
    assert_eq!(resolved_unit(&KpiSpec::default(), false, KpiUnit::Lakh), KpiUnit::Lakh);
}
