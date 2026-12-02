//! OB4 — Pivotry v0.1 Release Packaging, Icons, Notices & Governance Verification.

use std::path::Path;

#[test]
fn ob4_pivotry_icon_assets_are_present_and_well_formed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let icon_dir = root.join("assets").join("icon");

    let svg = std::fs::read_to_string(icon_dir.join("pivotry.svg"))
        .expect("assets/icon/pivotry.svg must exist");
    assert!(svg.contains("<svg") && svg.contains("#138A80"));

    let png = std::fs::read(icon_dir.join("pivotry_256.png"))
        .expect("assets/icon/pivotry_256.png must exist");
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));

    let rgba = std::fs::read(icon_dir.join("pivotry_icon_256.rgba"))
        .expect("assets/icon/pivotry_icon_256.rgba must exist");
    assert_eq!(rgba.len(), 256 * 256 * 4, "RGBA icon must be exact 256x256x4 bytes");

    let ico = std::fs::read(icon_dir.join("pivotry.ico"))
        .expect("assets/icon/pivotry.ico must exist");
    assert!(ico.starts_with(&[0x00, 0x00, 0x01, 0x00]), "valid ICO header");

    let icns = std::fs::read(icon_dir.join("pivotry.icns"))
        .expect("assets/icon/pivotry.icns must exist");
    assert!(icns.starts_with(b"icns"), "valid macOS ICNS header");
}

#[test]
fn ob4_docs_notices_governance_and_release_workflow_are_complete() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));

    let readme_pv = std::fs::read_to_string(root.join("README-PIVOTRY.md"))
        .expect("README-PIVOTRY.md must exist");
    for needle in [
        "nothing leaves the machine",
        "Connect",
        "Explore",
        "Prepare",
        "Model",
        "Build",
        "Share",
        "What Pivotry is not",
        "MicroParquet is the banking edition",
        "--no-default-features --bin pivotry",
    ] {
        assert!(
            readme_pv.contains(needle),
            "README-PIVOTRY.md missing required section/phrase: {needle}"
        );
    }

    let contrib = std::fs::read_to_string(root.join("CONTRIBUTING.md"))
        .expect("CONTRIBUTING.md must exist");
    assert!(contrib.contains("Signed-off-by"));
    assert!(contrib.contains("Nothing leaves the machine"));

    let coc = std::fs::read_to_string(root.join("CODE_OF_CONDUCT.md"))
        .expect("CODE_OF_CONDUCT.md must exist");
    assert!(coc.contains("Contributor Covenant"));

    let notices = std::fs::read_to_string(root.join("THIRD_PARTY_NOTICES.md"))
        .expect("THIRD_PARTY_NOTICES.md must exist");
    for needle in ["Pivotry", "MicroParquet", "SIL Open Font License 1.1", "Apache ECharts", "NOTICE"] {
        assert!(notices.contains(needle), "THIRD_PARTY_NOTICES.md missing: {needle}");
    }

    let rel_notes = std::fs::read_to_string(root.join("docs/release-notes/pivotry-v0.1.0.md"))
        .expect("docs/release-notes/pivotry-v0.1.0.md must exist");
    assert!(rel_notes.contains("Pivotry-Windows-x64-Portable.zip"));
    assert!(rel_notes.contains("Pivotry-macOS-AppleSilicon-App.zip"));

    let workflow = std::fs::read_to_string(root.join(".github/workflows/main.yml"))
        .expect(".github/workflows/main.yml must exist");
    for needle in [
        "Pivotry-Windows-x64-Portable.zip",
        "Pivotry-macOS-AppleSilicon-App.zip",
        "MicroParquet-Windows-x64-Portable.zip",
        "MicroParquet-macOS-AppleSilicon-App.zip",
        "assets/icon/pivotry.icns",
        "THIRD_PARTY_NOTICES.md",
        "--no-default-features",
        "pivotry-v*",
    ] {
        assert!(workflow.contains(needle), ".github/workflows/main.yml missing: {needle}");
    }

    #[cfg(feature = "banking")]
    assert_eq!(micro_parquet::edition::APP_NAME, "MicroParquet");
    #[cfg(not(feature = "banking"))]
    assert_eq!(micro_parquet::edition::APP_NAME, "Pivotry");
}
