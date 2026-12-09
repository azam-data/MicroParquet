//! U1: plain wording in Pivotry's column list.
use micro_parquet::models::{ColDataType, PiiMaskMode};

#[test]
fn u1_plain_labels_have_no_jargon() {
    for dt in ColDataType::all() {
        let l = dt.plain_label();
        assert!(!l.contains("Utf8") && !l.contains("Float64") && !l.contains("Int64"), "{l}");
    }
    for m in [PiiMaskMode::None, PiiMaskMode::ClientNameHash, PiiMaskMode::AccountNumber] {
        assert!(!m.plain_label().contains("Mask Acct"), "{}", m.plain_label());
    }
}

#[test]
fn u1_pivot_empty_hint_is_guidance() {
    assert!(micro_parquet::tab_jobs::PIVOT_EMPTY_HINT.starts_with("Drag fields"));
}
