//! DS4 integration & lint tests:
//! - Verifies `docs/design/kit.md` documents all 7 DS4 component groups (DS4.1..DS4.7).
//! - Verifies `src/ui/kit/*.rs` contains zero raw RGB/hex colour literals (all colours come from `src/design/`).

use std::path::Path;

#[test]
fn ds4_kit_spec_doc_covers_all_seven_groups() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let doc = std::fs::read_to_string(manifest.join("docs/design/kit.md")).expect("read docs/design/kit.md");
    for id in ["DS4.1", "DS4.2", "DS4.3", "DS4.4", "DS4.5", "DS4.6", "DS4.7"] {
        assert!(doc.contains(id), "docs/design/kit.md must document {id}");
    }
}

#[test]
fn ds4_kit_modules_contain_zero_raw_rgb_literals() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let kit_dir = manifest.join("src/ui/kit");
    let mut checked = 0usize;
    for entry in std::fs::read_dir(&kit_dir).expect("read src/ui/kit") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked += 1;
        let src = std::fs::read_to_string(&path).expect("read kit file");
        for (idx, line) in src.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with("//") {
                continue;
            }
            assert!(
                !trimmed.contains("Color32::from_rgb("),
                "{}:{} uses raw Color32::from_rgb instead of src/design/ tokens",
                path.display(),
                idx + 1
            );
            assert!(
                !trimmed.contains("theme::hex("),
                "{}:{} uses raw theme::hex instead of src/design/ tokens",
                path.display(),
                idx + 1
            );
        }
    }
    assert!(checked >= 8, "expected at least 8 files in src/ui/kit/, found {checked}");
}
