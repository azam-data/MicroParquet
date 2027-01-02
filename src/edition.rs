//! Edition-specific branding, file extensions, and feature flags.
//!
//! Selected at compile time via the `banking` Cargo feature:
//! - Default (`banking` enabled): MicroParquet
//! - `--no-default-features` (`banking` disabled): Pivotry

pub const HAS_BANKING: bool = cfg!(feature = "banking");

#[cfg(feature = "banking")]
pub const APP_NAME: &str = "MicroParquet";
#[cfg(not(feature = "banking"))]
pub const APP_NAME: &str = "Pivotry";

#[cfg(feature = "banking")]
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
#[cfg(not(feature = "banking"))]
pub const APP_VERSION: &str = "0.4.0";

#[cfg(feature = "banking")]
pub const APP_ABOUT: &str = "Portable CSV/Parquet & Banking Analytics Engine";
#[cfg(not(feature = "banking"))]
pub const APP_ABOUT: &str = "Offline Portable BI & CSV/Parquet Workstation";

/// The ending a new project file gets (`.mpproj` and `.pvproj` until 29 Dec 2026; those files keep opening and keep their ending).
#[cfg(feature = "banking")]
pub const PROJECT_EXT: &str = "mpbi";
#[cfg(not(feature = "banking"))]
pub const PROJECT_EXT: &str = "pvbi";

/// The file type shown in the window that saves a project.
#[cfg(feature = "banking")]
pub const PROJECT_SAVE_LABEL: &str = "MicroParquet project (.mpbi)";
#[cfg(not(feature = "banking"))]
pub const PROJECT_SAVE_LABEL: &str = "Pivotry project (.pvbi)";

/// The file type shown in the window that opens a project. Both apps read each other's projects.
#[cfg(feature = "banking")]
pub const PROJECT_FILTER_LABEL: &str = "Project or viewer file (.mpbi, .mpproj, .mpfull, .pvbi, .pvproj, .pvfull, .mpview, .pvview)";
#[cfg(not(feature = "banking"))]
pub const PROJECT_FILTER_LABEL: &str = "Project or viewer file (.pvbi, .pvproj, .pvfull, .mpbi, .mpproj, .mpfull, .pvview, .mpview)";

#[cfg(feature = "banking")]
pub const ACCEPTED_PROJECT_EXTS: &[&str] = &["mpbi", "mpproj", "pvbi", "pvproj"];
#[cfg(not(feature = "banking"))]
pub const ACCEPTED_PROJECT_EXTS: &[&str] = &["pvbi", "pvproj", "mpbi", "mpproj"];

/// v6 E2: the step log and recipe file (the step language as text). Both apps read both names.
#[cfg(feature = "banking")]
pub const LOG_EXT: &str = "mplog";
#[cfg(not(feature = "banking"))]
pub const LOG_EXT: &str = "pivlog";
pub const ACCEPTED_LOG_EXTS: &[&str] = &["mplog", "pivlog"];

#[cfg(feature = "banking")]
pub const PORTABLE_DIR_NAME: &str = "portable_data";
#[cfg(not(feature = "banking"))]
pub const PORTABLE_DIR_NAME: &str = "pivotry_data";

#[cfg(feature = "banking")]
pub const MACOS_APP_SUPPORT_DIR: &str = "MicroParquet";
#[cfg(not(feature = "banking"))]
pub const MACOS_APP_SUPPORT_DIR: &str = "Pivotry";

#[cfg(feature = "banking")]
pub const DEFAULT_MONEY_UNIT: &str = "Crore";
#[cfg(not(feature = "banking"))]
pub const DEFAULT_MONEY_UNIT: &str = "Plain";

/// The money scale a new session, pack or headless export starts with: Crore in MicroParquet,
/// plain numbers (full amounts with commas) in Pivotry.
pub fn default_number_format() -> crate::models::NumberDisplayFormat {
    if HAS_BANKING {
        crate::models::NumberDisplayFormat::BdtCrore
    } else {
        crate::models::NumberDisplayFormat::StandardCommas
    }
}

/// The unit a dashboard item or KPI card shows money in when it does not say: Crore in
/// MicroParquet, whole amounts in Pivotry.
pub fn default_item_unit() -> crate::dashboard::ItemUnit {
    if HAS_BANKING {
        crate::dashboard::ItemUnit::Crore
    } else {
        crate::dashboard::ItemUnit::Absolute
    }
}

#[cfg(feature = "banking")]
pub const EDITION_ID: &str = "microparquet";
#[cfg(not(feature = "banking"))]
pub const EDITION_ID: &str = "pivotry";

/// What the window that opens a project lists: projects, projects with their data, and protected viewer files.
pub fn openable_exts() -> Vec<&'static str> {
    ACCEPTED_PROJECT_EXTS.iter().chain(&crate::project_data::ENDINGS).chain(&crate::viewer_file::file::ENDINGS).copied().collect()
}

/// Returns true if `ext` (with or without a leading `.`) matches an accepted project file extension
/// for the current edition (case-insensitive).
pub fn is_project_extension(ext: &str) -> bool {
    let trimmed = ext.strip_prefix('.').unwrap_or(ext);
    ACCEPTED_PROJECT_EXTS
        .iter()
        .any(|accepted| trimmed.eq_ignore_ascii_case(accepted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edition_constants_match_feature() {
        #[cfg(feature = "banking")]
        {
            assert!(HAS_BANKING);
            assert_eq!(APP_NAME, "MicroParquet");
            assert_eq!(APP_ABOUT, "Portable CSV/Parquet & Banking Analytics Engine");
            assert_eq!(PROJECT_EXT, "mpbi");
            assert_eq!(PORTABLE_DIR_NAME, "portable_data");
            assert_eq!(MACOS_APP_SUPPORT_DIR, "MicroParquet");
            assert_eq!(DEFAULT_MONEY_UNIT, "Crore");
            assert_eq!(default_number_format(), crate::models::NumberDisplayFormat::BdtCrore);
            assert_eq!(default_item_unit(), crate::dashboard::ItemUnit::Crore);
            assert_eq!(EDITION_ID, "microparquet");
        }
        #[cfg(not(feature = "banking"))]
        {
            assert!(!HAS_BANKING);
            assert_eq!(APP_NAME, "Pivotry");
            assert_eq!(APP_ABOUT, "Offline Portable BI & CSV/Parquet Workstation");
            assert_eq!(PROJECT_EXT, "pvbi");
            assert_eq!(PORTABLE_DIR_NAME, "pivotry_data");
            assert_eq!(MACOS_APP_SUPPORT_DIR, "Pivotry");
            assert_eq!(DEFAULT_MONEY_UNIT, "Plain");
            assert_eq!(default_number_format(), crate::models::NumberDisplayFormat::StandardCommas);
            assert_eq!(default_item_unit(), crate::dashboard::ItemUnit::Absolute);
            assert_eq!(EDITION_ID, "pivotry");
        }
    }

    #[test]
    fn project_extension_check_handles_case_and_leading_dot() {
        // the ending of new files comes first; both apps open both apps' files, old endings too
        assert_eq!(ACCEPTED_PROJECT_EXTS[0], PROJECT_EXT);
        for ext in ["mpbi", "pvbi", "mpproj", "pvproj", ".mpbi", ".PVBI", ".PVPROJ"] {
            assert!(is_project_extension(ext), "{ext}");
        }
        assert!(is_project_extension("MPPROJ"));
        assert!(is_project_extension(".MpProj"));
        assert!(!is_project_extension("csv"));
        assert!(!is_project_extension(""));
        assert!(!is_project_extension("."));
    }
}
