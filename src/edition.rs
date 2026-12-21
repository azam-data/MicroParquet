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
pub const APP_VERSION: &str = "0.1.0";

#[cfg(feature = "banking")]
pub const APP_ABOUT: &str = "Portable CSV/Parquet & Banking Analytics Engine";
#[cfg(not(feature = "banking"))]
pub const APP_ABOUT: &str = "Offline Portable BI & CSV/Parquet Workstation";

#[cfg(feature = "banking")]
pub const PROJECT_EXT: &str = "mpproj";
#[cfg(not(feature = "banking"))]
pub const PROJECT_EXT: &str = "pvproj";

#[cfg(feature = "banking")]
pub const PROJECT_FILTER_LABEL: &str = "MicroParquet project (.mpproj)";
#[cfg(not(feature = "banking"))]
pub const PROJECT_FILTER_LABEL: &str = "Pivotry project (.pvproj, .mpproj)";

#[cfg(feature = "banking")]
pub const ACCEPTED_PROJECT_EXTS: &[&str] = &["mpproj"];
#[cfg(not(feature = "banking"))]
pub const ACCEPTED_PROJECT_EXTS: &[&str] = &["pvproj", "mpproj"];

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
            assert_eq!(PROJECT_EXT, "mpproj");
            assert_eq!(ACCEPTED_PROJECT_EXTS, &["mpproj"]);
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
            assert_eq!(PROJECT_EXT, "pvproj");
            assert_eq!(ACCEPTED_PROJECT_EXTS, &["pvproj", "mpproj"]);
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
        assert!(is_project_extension("mpproj"));
        assert!(is_project_extension(".mpproj"));
        assert!(is_project_extension("MPPROJ"));
        assert!(is_project_extension(".MpProj"));
        assert!(!is_project_extension("csv"));
        assert!(!is_project_extension(""));
        assert!(!is_project_extension("."));

        #[cfg(feature = "banking")]
        assert!(!is_project_extension("pvproj"));
        #[cfg(not(feature = "banking"))]
        {
            assert!(is_project_extension("pvproj"));
            assert!(is_project_extension(".PVPROJ"));
        }
    }
}
