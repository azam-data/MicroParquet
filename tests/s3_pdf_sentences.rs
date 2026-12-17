//! S3: values read from sentences of a PDF. On the Major Economic Indicators: Monthly Update (October 2026):
//! page 33 "The foreign exchange reserves of September 2026 were sufficient to pay the import cost of goods and
//! services for 4.8 months" (the period in the sentence), and page 4 "headline inflation eased slightly to 8.27 percent
//! in October 2026" with the name in the sentence, and with the period from the page heading instead.

use std::path::Path;

use micro_parquet::pdf_publications::{extract_pdf_text_boxes, run_recipe, PdfTableRecipe, PdfTextBox};
use micro_parquet::pdf_sentences::*;
use micro_parquet::pdf_table_maker::{blank_recipe, recipe_id};

const MEI: &str = "tests/fixtures/pdf/10.Oct2026.pdf";

fn boxes() -> Vec<PdfTextBox> {
    extract_pdf_text_boxes(&std::fs::read(Path::new(MEI)).unwrap()).unwrap()
}

/// Developer aid: `S3_FIND="reserves of" cargo test --test s3_pdf_sentences find -- --nocapture`.
#[test]
fn find_when_asked() {
    let Ok(f) = std::env::var("S3_FIND") else { return };
    let w = page_words(&boxes());
    for r in sentences(&w) {
        let t = w[r.clone()].iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join(" ");
        if t.to_lowercase().contains(&f.to_lowercase()) {
            println!("p{} [{}..{}] {t}", w[r.start].page, r.start, r.end);
        }
    }
}

/// The sentence of `words` that holds `text`, as its range and its words.
fn sentence(words: &[PageWord], text: &str) -> (std::ops::Range<usize>, Vec<String>) {
    let all: Vec<_> = sentences(words)
        .into_iter()
        .filter(|r| words[r.clone()].iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join(" ").contains(text))
        .collect();
    assert_eq!(all.len(), 1, "one sentence holds {text}");
    let r = all[0].clone();
    (r.clone(), words[r].iter().map(|x| x.text.clone()).collect())
}

fn at(s: &[String], w: &str) -> usize {
    s.iter().position(|x| x == w).unwrap_or_else(|| panic!("{w} in {s:?}"))
}

fn recipe(picks: Vec<SentencePick>) -> PdfTableRecipe {
    let mut r = blank_recipe();
    r.publication = "Major Economic Indicators".into();
    r.table_name = "Headline values".into();
    r.id = recipe_id(&r.publication, &r.table_name);
    r.anchors = sentence_anchors(&picks);
    r.sentences = picks;
    r
}

/// The reserves (named by the user, period in the sentence) and inflation (name in the sentence, period from the heading).
fn picks(b: &[PdfTextBox]) -> Vec<SentencePick> {
    let w = page_words(b);
    let (r1, s1) = sentence(&w, "sufficient to pay");
    let m1 = SentenceMarks { value: Some(at(&s1, "4.8")), period: Some((at(&s1, "September"), at(&s1, "September") + 1)), ..Default::default() };
    let a = make_sentence_pick(&w, r1, &m1, "Reserves, months of import", "").unwrap();
    let (r2, s2) = sentence(&w, "headline inflation eased");
    let h = at(&s2, "headline");
    let mut m2 = SentenceMarks { value: Some(at(&s2, "8.27")), name: Some((h, h + 1)), ..Default::default() };
    // "eased slightly" changes from issue to issue: any words there.
    m2.any = vec![at(&s2, "eased"), at(&s2, "slightly")];
    let b2 = make_sentence_pick(&w, r2, &m2, "", "Monthly Update").unwrap();
    vec![a, b2]
}

fn values(r: &PdfTableRecipe, b: &[PdfTextBox]) -> anyhow::Result<Vec<(String, String, Option<f64>)>> {
    Ok(run_recipe(r, b, "October 2026")?.observations.into_iter().map(|o| (o.indicator, o.period, o.value)).collect())
}

#[test]
fn s3_values_are_read_from_sentences() {
    let b = boxes();
    let r = recipe(picks(&b));
    assert_eq!(
        values(&r, &b).unwrap(),
        vec![
            ("Reserves, months of import".to_string(), "September 2026".to_string(), Some(4.8)),
            ("headline inflation".to_string(), "October 2026".to_string(), Some(8.27)),
        ]
    );
    // Saved and loaded again, it reads the same.
    let back: PdfTableRecipe = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
    assert_eq!(values(&back, &b).unwrap(), values(&r, &b).unwrap());
    assert_eq!(pattern_text(&r.sentences[0].pattern).matches("[value]").count(), 1);
}

/// The boxes with some words changed, word by word, on one page.
fn changed(b: &[PdfTextBox], page: usize, map: &[(&str, &str)]) -> Vec<PdfTextBox> {
    let mut out = b.to_vec();
    for x in out.iter_mut().filter(|x| x.page == page) {
        x.text = x.text.split_whitespace().map(|w| map.iter().find(|(a, _)| *a == w).map_or(w, |(_, z)| *z)).collect::<Vec<_>>().join(" ");
    }
    out
}

#[test]
fn s3_a_later_issue_reads_its_own_numbers_and_period() {
    let b0 = boxes();
    let r = recipe(picks(&b0));
    // The next issue: other numbers, months and verbs; the fixed words stay.
    let b = changed(&b0, 33, &[("4.8", "4.6"), ("September", "October")]);
    let b = changed(&b, 4, &[("8.27", "8.10"), ("eased", "rose"), ("slightly", "sharply"), ("October", "November"), ("(October", "(November")]);
    assert_eq!(
        values(&r, &b).unwrap(),
        vec![
            ("Reserves, months of import".to_string(), "October 2026".to_string(), Some(4.6)),
            ("headline inflation".to_string(), "November 2026".to_string(), Some(8.10)),
        ]
    );
}

#[test]
fn s3_a_sentence_found_another_number_of_times_is_refused() {
    let b0 = boxes();
    let r = recipe(picks(&b0));
    // Without the reserves sentence.
    let w = page_words(&b0);
    let (rg, _) = sentence(&w, "sufficient to pay");
    let gone: Vec<String> = w[rg].iter().map(|x| x.text.clone()).collect();
    let b: Vec<PdfTextBox> = b0.iter().filter(|x| !(x.page == 33 && x.text.contains("sufficient"))).cloned().collect();
    assert!(gone.iter().any(|x| x == "sufficient"));
    let e = format!("{:#}", values(&r, &b).unwrap_err());
    assert!(e.contains("found 0 time(s)") && e.contains("Reserves, months of import"), "{e}");
}

#[test]
fn s3_marks_that_could_not_be_found_again_are_refused() {
    let b = boxes();
    let w = page_words(&b);
    let (r, s) = sentence(&w, "sufficient to pay");
    let v = at(&s, "4.8");
    // The value is a number.
    let e = make_sentence_pick(&w, r.clone(), &SentenceMarks { value: Some(at(&s, "pay")), ..Default::default() }, "X", "Update").unwrap_err().to_string();
    assert!(e.contains("not a number"), "{e}");
    // A name and a period are needed.
    let e = make_sentence_pick(&w, r.clone(), &SentenceMarks { value: Some(v), ..Default::default() }, "", "Update").unwrap_err().to_string();
    assert!(e.contains("Type a name"), "{e}");
    let e = make_sentence_pick(&w, r.clone(), &SentenceMarks { value: Some(v), ..Default::default() }, "X", "").unwrap_err().to_string();
    assert!(e.contains("period"), "{e}");
    // A period line that is not on the page is refused when the pick is made.
    let e = format!("{:#}", make_sentence_pick(&w, r, &SentenceMarks { value: Some(v), ..Default::default() }, "X", "No such words here").unwrap_err());
    assert!(e.contains("No such words here"), "{e}");
}

#[test]
fn s3_period_in_line() {
    let p = |s: &str| period_in_line(&s.split_whitespace().collect::<Vec<_>>());
    assert_eq!(p("Major Economic Indicators: Monthly Update (October 2026)").as_deref(), Some("October 2026"));
    assert_eq!(p("Volume: 10/2026 October 2026").as_deref(), Some("October 2026"));
    assert_eq!(p("as on 22 November 2026").as_deref(), Some("22 November 2026"));
    assert_eq!(p("September, 2026").as_deref(), Some("September 2026"));
    assert_eq!(p("Weekly update Oct-26").as_deref(), Some("Oct-26"));
    assert_eq!(p("Monthly Update"), None);
}
