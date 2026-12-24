//! R4: the date a plain table's balances close on. (The R4 shelves were replaced by the v6 Visuals page, V1.)

#[test]
fn r4_the_snapshot_date_column_is_the_one_picked_named_or_only() {
    use crate::ui::visuals_shelf::snapshot_column;
    let v = |x: &[&str]| x.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(snapshot_column(&v(&["Opndat", "Process Date", "Matdat"]), None).as_deref(), Some("Process Date"));
    assert_eq!(snapshot_column(&v(&["Report Date"]), None).as_deref(), Some("Report Date"));
    assert_eq!(snapshot_column(&v(&["Date"]), None).as_deref(), Some("Date"), "the only date column");
    for own in ["Open Date", "Matdat", "Maturity Date", "Due Date"] {
        assert_eq!(snapshot_column(&v(&[own]), None), None, "{own} is a deal's own date: balances are not kept on its last date only");
    }
    assert_eq!(snapshot_column(&v(&["As of", "Maturity"]), None).as_deref(), Some("As of"));
    assert_eq!(snapshot_column(&v(&["Opndat", "Matdat"]), None), None, "two dates, neither named: the user picks");
    assert_eq!(snapshot_column(&v(&["Opndat", "Matdat"]), Some(&"Matdat".to_string())).as_deref(), Some("Matdat"));
    assert_eq!(snapshot_column(&v(&[]), None), None);
}
