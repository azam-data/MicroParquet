//! The grid's kept cell texts (`table::cached_cell_text`): a page never shows the texts of a page that was closed.
use crate::ui::table::cached_cell_text;
use micro_parquet::models::NumberDisplayFormat;
use polars::prelude::*;
use std::collections::HashMap;

#[test]
fn a_new_page_never_shows_the_texts_of_a_closed_one() {
    // one page after another, each closed before the next is read: the memory of the old page is used again for the new one
    for page in 0..500 {
        let names: Vec<String> = (0..3).map(|r| format!("Branch {page}-{r}")).collect();
        let s = Series::new("Branch".into(), &names);
        for (r, want) in names.iter().enumerate() {
            let (text, _) = cached_cell_text(&s, r, &HashMap::new(), NumberDisplayFormat::StandardCommas, 2);
            assert_eq!(&*text, want.as_str(), "page {page}, row {r}");
        }
        let again = cached_cell_text(&s, 0, &HashMap::new(), NumberDisplayFormat::StandardCommas, 2).0;
        assert!(std::sync::Arc::ptr_eq(&again, &cached_cell_text(&s, 0, &HashMap::new(), NumberDisplayFormat::StandardCommas, 2).0), "an open page's texts are kept");
    }
}
