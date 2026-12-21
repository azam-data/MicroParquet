use polars::prelude::DataFrame;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[cfg(feature = "banking")]
use std::path::{Path, PathBuf};
#[cfg(not(feature = "banking"))]
use std::path::PathBuf;

/// Automatically initializes the zero-registry portable directory next to the executable
#[derive(Clone, Debug)]
pub struct PortablePaths {
    pub root_dir: PathBuf,
    pub macros_dir: PathBuf,
    pub schemas_dir: PathBuf,
    pub curves_dir: PathBuf,
    pub buckets_file: PathBuf,
    pub temp_dir: PathBuf,
}

/// The data folder (`portable_data`): next to the executable, or on macOS next to the `.app`
/// bundle (with `~/Library/Application Support/MicroParquet` as the fallback). Falls back to
/// the working directory when the executable path is unknown. See `paths::choose_portable_root`.
pub fn portable_root_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_else(|_| {
        std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")).join("MicroParquet")
    });
    let home = std::env::var_os("HOME").map(PathBuf::from);
    crate::paths::choose_portable_root(
        &exe,
        cfg!(target_os = "macos"),
        home.as_deref(),
        &crate::paths::dir_is_writable,
    )
}

impl PortablePaths {
    pub fn init() -> Self {
        let root_dir = portable_root_dir();
        let recipes_folder = root_dir.join("macros");
        let schema_folder = root_dir.join("schemas");
        let curve_folder = root_dir.join("curves");
        let temp_folder = root_dir.join("temp_scratch");
        let buckets_file = root_dir.join("buckets.json");

        let _ = std::fs::create_dir_all(&recipes_folder);
        let _ = std::fs::create_dir_all(&schema_folder);
        let _ = std::fs::create_dir_all(&curve_folder);
        let _ = std::fs::create_dir_all(&temp_folder);

        std::env::set_var("POLARS_TEMP_DIR", &temp_folder);

        Self {
            root_dir,
            macros_dir: recipes_folder,
            schemas_dir: schema_folder,
            curves_dir: curve_folder,
            buckets_file,
            temp_dir: temp_folder,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ColDataType {
    #[default]
    Utf8,
    Float64,
    Int64,
    DateMDY,
    DateDMY,
    DateISO,
}

impl ColDataType {
    pub fn all() -> &'static [ColDataType] {
        &[
            ColDataType::Utf8,
            ColDataType::Float64,
            ColDataType::Int64,
            ColDataType::DateMDY,
            ColDataType::DateDMY,
            ColDataType::DateISO,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            ColDataType::Utf8 => "Text / ID (Utf8 - Keeps Zeros)",
            ColDataType::Float64 => "Decimal / Balance (Float64)",
            ColDataType::Int64 => "Whole Integer (Int64)",
            ColDataType::DateMDY => "Date (M/D/YYYY or M-D-YYYY)",
            ColDataType::DateDMY => "Date (D/M/YYYY or D-M-YYYY)",
            ColDataType::DateISO => "Date (YYYY-MM-DD)",
        }
    }

    /// Plain words for Pivotry's list of columns.
    pub fn plain_label(&self) -> &'static str {
        match self {
            ColDataType::Utf8 => "Text (keeps leading zeros)",
            ColDataType::Float64 => "Number with decimals",
            ColDataType::Int64 => "Whole number",
            ColDataType::DateMDY => "Date (month/day/year)",
            ColDataType::DateDMY => "Date (day/month/year)",
            ColDataType::DateISO => "Date (year-month-day)",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PiiMaskMode {
    #[default]
    None,
    ClientNameHash,
    AccountNumber,
}

impl PiiMaskMode {
    pub fn label(&self) -> &'static str {
        match self {
            PiiMaskMode::None => "No Masking",
            PiiMaskMode::ClientNameHash => "Mask Name (CLIENT_XXXX)",
            PiiMaskMode::AccountNumber => "Mask Acct (ACCT_XXXX)",
        }
    }

    /// Plain words for Pivotry's list of columns.
    pub fn plain_label(&self) -> &'static str {
        match self {
            PiiMaskMode::None => "Show as it is",
            PiiMaskMode::ClientNameHash => "Hide names (CLIENT_XXXX)",
            PiiMaskMode::AccountNumber => "Hide account numbers (ACCT_XXXX)",
        }
    }
}

/// Which side of a Dr/Cr marked amount is positive. `Unset` refuses to load a column whose
/// values carry Dr/Cr, so the sign is never guessed.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SignConvention {
    #[default]
    Unset,
    DrPositive,
    CrPositive,
}

impl SignConvention {
    pub fn all() -> &'static [SignConvention] {
        &[
            SignConvention::Unset,
            SignConvention::DrPositive,
            SignConvention::CrPositive,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            SignConvention::Unset => "Dr/Cr: not set",
            SignConvention::DrPositive => "Dr is +",
            SignConvention::CrPositive => "Cr is +",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ColumnSchemaConfig {
    pub name: String,
    pub dtype: ColDataType,
    pub pii_mask: PiiMaskMode,
    pub sample_values: Vec<String>,
    /// Sign of Dr/Cr marked amounts in a Float64 column.
    #[serde(default)]
    pub sign_convention: SignConvention,
    /// Auto-detect saw Dr/Cr markers in this column's sample (the schema modal highlights it).
    #[serde(default)]
    pub has_dr_cr: bool,
    /// Parquet sources: the column's type in the file ("String", "Float64", "Date", ...).
    /// Empty for CSV.
    #[serde(default)]
    pub source_dtype: String,
    /// The name the column has from the schema on (Phase 6 U1). Blank or missing keeps the
    /// file's name. Applied after typing, Dr/Cr and masking, before any step.
    #[serde(default)]
    pub rename_to: Option<String>,
    /// Phase 11: the column is left out of the table (not kept). Old schemas keep every column.
    #[serde(default, skip_serializing_if = "is_false")]
    pub drop: bool,
    /// Phase 11: every value of this number column is multiplied by -1 after typing (advance
    /// balances that arrive negative).
    #[serde(default, skip_serializing_if = "is_false")]
    pub reverse_sign: bool,
    /// v6 D2 "Treat as" (`treat_as::TreatAs`); none = the app's guess from the name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub treat_as: Option<crate::treat_as::TreatAs>,
}

impl ColumnSchemaConfig {
    /// The name after the rename: "Rename to" when it has text, else the file's own name.
    pub fn final_name(&self) -> String {
        match self.rename_to.as_deref().map(str::trim) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => self.name.clone(),
        }
    }
}

/// The column type a Parquet column already has, from its `source_dtype` label; `None` for
/// types that cannot be converted here (Boolean, List, ...).
pub fn parquet_native_type(source_dtype: &str) -> Option<ColDataType> {
    match source_dtype {
        "String" => Some(ColDataType::Utf8),
        "Float32" | "Float64" | "Decimal" => Some(ColDataType::Float64),
        "Int8" | "Int16" | "Int32" | "Int64" | "UInt8" | "UInt16" | "UInt32" | "UInt64" => {
            Some(ColDataType::Int64)
        }
        "Date" | "Datetime" => Some(ColDataType::DateISO),
        _ => None,
    }
}

/// True when a Parquet column must be read as text and converted: its type was changed from
/// the file's own, or it has a PII mask. A type with no counterpart here (Boolean, List...)
/// shown as Text counts as unchanged.
pub fn parquet_needs_conversion(c: &ColumnSchemaConfig) -> bool {
    if c.pii_mask != PiiMaskMode::None {
        return true;
    }
    match parquet_native_type(&c.source_dtype) {
        Some(native) => native != c.dtype,
        None => c.dtype != ColDataType::Utf8,
    }
}

/// Non-blank values of one typed column that could not be converted and became null.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParseFailure {
    pub column: String,
    pub count: usize,
    /// Up to 5 raw values, as read.
    pub examples: Vec<String>,
}

/// Text encoding of a CSV file.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CsvTextEncoding {
    #[default]
    Utf8,
    Windows1252,
}

impl CsvTextEncoding {
    pub fn label(&self) -> &'static str {
        match self {
            CsvTextEncoding::Utf8 => "UTF-8",
            CsvTextEncoding::Windows1252 => "Windows-1252 (ANSI)",
        }
    }
}

pub fn default_csv_separator() -> char {
    ','
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IngestionConfig {
    pub columns: Vec<ColumnSchemaConfig>,
    pub sanitize_linebreaks: bool,
    /// Set when the Schema & Ingestion box made the recorded "Clean line breaks" step: masked text
    /// columns are still trimmed before they are masked, so a mask is the same as it was before
    /// Phase 5. Old files do not have it.
    #[serde(default)]
    pub trim_before_mask: bool,
    pub parse_accounting_negatives: bool,
    pub heal_broken_csv_lines: bool,
    pub pii_salt: String,
    /// Column separator: ',', '|', ';' or tab.
    #[serde(default = "default_csv_separator")]
    pub separator: char,
    /// Title lines above the header row.
    #[serde(default)]
    pub skip_rows: usize,
    #[serde(default)]
    pub encoding: CsvTextEncoding,
    /// A saved template with this ticked opens matching files without asking (Phase 6 U1).
    #[serde(default)]
    pub auto_apply: bool,
}

impl IngestionConfig {
    /// (the file's name, the new name) of every column the schema renames.
    pub fn rename_pairs(&self) -> Vec<(String, String)> {
        self.columns.iter().filter(|c| !c.drop).filter_map(|c| (c.final_name() != c.name).then(|| (c.name.clone(), c.final_name()))).collect()
    }

    /// The columns that stay in the table.
    pub fn kept(&self) -> impl Iterator<Item = &ColumnSchemaConfig> {
        self.columns.iter().filter(|c| !c.drop)
    }

    /// The names (as the file has them) of the columns left out.
    pub fn dropped_names(&self) -> Vec<String> {
        self.columns.iter().filter(|c| c.drop).map(|c| c.name.clone()).collect()
    }

    /// The column names after the renames, in column order.
    pub fn final_names(&self) -> Vec<String> {
        self.columns.iter().map(|c| c.final_name()).collect()
    }

    /// What is wrong with the final names, by column index: a name that is empty after trimming,
    /// or one that another column has too. Empty when the names are fine.
    pub fn rename_problems(&self) -> Vec<(usize, String)> {
        let finals = self.final_names();
        let mut out = Vec::new();
        if !self.columns.is_empty() && self.columns.iter().all(|c| c.drop) {
            out.push((0, "Every column is left out. Keep at least one column.".to_string()));
        }
        for (i, c) in self.columns.iter().enumerate() {
            if c.reverse_sign && !c.drop && !matches!(c.dtype, ColDataType::Float64 | ColDataType::Int64) {
                out.push((i, format!("\"{}\": Reverse sign works on number columns. Set the type to a number or untick it.", c.name)));
            }
        }
        for (i, f) in finals.iter().enumerate() {
            if self.columns[i].drop {
                continue;
            }
            if f.trim().is_empty() {
                out.push((i, "This column has no name. Type a name in \"Rename to\".".to_string()));
                continue;
            }
            // names are the same when they differ only in capitals or spaces at the ends (Excel and SQL see them so)
            let same_name = |a: &str, b: &str| a.trim().to_lowercase() == b.trim().to_lowercase();
            let same: Vec<usize> = finals.iter().enumerate().filter(|(j, g)| !self.columns[*j].drop && same_name(g, f)).map(|(j, _)| j).collect();
            if same.len() > 1 {
                let others: Vec<String> = same.iter().filter(|j| **j != i).map(|j| format!("\"{}\"", self.columns[*j].name)).collect();
                out.push((i, format!("\"{}\" is also the name of {}. Every column needs its own name: change one \"Rename to\".", f, others.join(", "))));
            }
        }
        out
    }
}

impl Default for IngestionConfig {
    fn default() -> Self {
        Self {
            columns: Vec::new(),
            sanitize_linebreaks: true,
            trim_before_mask: false,
            parse_accounting_negatives: true,
            heal_broken_csv_lines: false,
            pii_salt: "BANK_ASIA_ALM_2026".to_string(),
            separator: default_csv_separator(),
            skip_rows: 0,
            encoding: CsvTextEncoding::Utf8,
            auto_apply: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParquetDialect {
    ArchiveZstd,
    PowerBiSnappy,
}

impl ParquetDialect {
    pub fn label(&self) -> &'static str {
        match self {
            ParquetDialect::ArchiveZstd => "Archive / Zstd (Smallest Size)",
            ParquetDialect::PowerBiSnappy => "Power BI Safe / Snappy (100% PBI)",
        }
    }
}

/// Global Monetary Scale for Balance/Amount columns
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberDisplayFormat {
    Raw,
    StandardCommas,
    BdtLakh,
    BdtCrore,
    BdtThousand,
    BdtMillion,
    BdtBillion,
}

pub use crate::numfmt::{MoneyScale, SCALE_BILLION, SCALE_CRORE, SCALE_LAKH, SCALE_MILLION, SCALE_THOUSAND};

impl NumberDisplayFormat {
    pub fn label(&self) -> &'static str {
        match self {
            NumberDisplayFormat::Raw => "Raw Numbers",
            NumberDisplayFormat::StandardCommas => "Commas (1,234.56)",
            NumberDisplayFormat::BdtThousand => "BDT Thousand (÷ 1,000)",
            NumberDisplayFormat::BdtMillion => "BDT Million (÷ 1,000,000)",
            NumberDisplayFormat::BdtBillion => "BDT Billion (÷ 1,000,000,000)",
            NumberDisplayFormat::BdtLakh => "BDT Lakh (÷ 100,000)",
            NumberDisplayFormat::BdtCrore => "BDT Crore (÷ 10,000,000)",
        }
    }

    /// The scale this format divides by, or `None` for plain numbers.
    pub fn scale(&self) -> Option<MoneyScale> {
        match self {
            NumberDisplayFormat::BdtThousand => Some(SCALE_THOUSAND),
            NumberDisplayFormat::BdtMillion => Some(SCALE_MILLION),
            NumberDisplayFormat::BdtLakh => Some(SCALE_LAKH),
            NumberDisplayFormat::BdtCrore => Some(SCALE_CRORE),
            NumberDisplayFormat::BdtBillion => Some(SCALE_BILLION),
            NumberDisplayFormat::Raw | NumberDisplayFormat::StandardCommas => None,
        }
    }

    /// Every scale in menu order: Billion, Crore, Lakh, Million, Thousand, then plain.
    pub fn all() -> &'static [NumberDisplayFormat] {
        &[
            NumberDisplayFormat::BdtBillion,
            NumberDisplayFormat::BdtCrore,
            NumberDisplayFormat::BdtLakh,
            NumberDisplayFormat::BdtMillion,
            NumberDisplayFormat::BdtThousand,
            NumberDisplayFormat::StandardCommas,
            NumberDisplayFormat::Raw,
        ]
    }
}

/// Per-Column & Per-Metric Display Format Type (v1.2)
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricFormatType {
    Auto,            // Smart-detects Monetary vs Rate (%) vs Duration/Count
    BdtCrore,        // Divide by 10,000,000 + " Cr"
    BdtLakh,         // Divide by 100,000 + " L"
    BdtThousand,     // Divide by 1,000 + " K"
    BdtMillion,      // Divide by 1,000,000 + " M"
    BdtBillion,      // Divide by 1,000,000,000 + " B"
    StandardCommas,  // 1,234.56
    Raw,             // Unformatted float
    PercentAsIs,     // e.g. 8.5 -> "8.50%"
    PercentDiv100,   // e.g. 0.085 -> "8.50%"
}

impl MetricFormatType {
    pub fn all() -> &'static [MetricFormatType] {
        &[
            MetricFormatType::Auto,
            MetricFormatType::BdtBillion,
            MetricFormatType::BdtCrore,
            MetricFormatType::BdtLakh,
            MetricFormatType::BdtMillion,
            MetricFormatType::BdtThousand,
            MetricFormatType::StandardCommas,
            MetricFormatType::PercentAsIs,
            MetricFormatType::PercentDiv100,
            MetricFormatType::Raw,
        ]
    }

    /// The money scale of this format, or `None` (percent, plain numbers, Auto).
    pub fn scale(&self) -> Option<MoneyScale> {
        match self {
            MetricFormatType::BdtCrore => Some(SCALE_CRORE),
            MetricFormatType::BdtLakh => Some(SCALE_LAKH),
            MetricFormatType::BdtThousand => Some(SCALE_THOUSAND),
            MetricFormatType::BdtMillion => Some(SCALE_MILLION),
            MetricFormatType::BdtBillion => Some(SCALE_BILLION),
            _ => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            MetricFormatType::Auto => "Auto (Smart Detect)",
            MetricFormatType::BdtCrore => "BDT Crore (Cr)",
            MetricFormatType::BdtLakh => "BDT Lakh (L)",
            MetricFormatType::BdtThousand => "BDT Thousand (K)",
            MetricFormatType::BdtMillion => "BDT Million (M)",
            MetricFormatType::BdtBillion => "BDT Billion (B)",
            MetricFormatType::StandardCommas => "Decimal / Commas",
            MetricFormatType::PercentAsIs => "Percent (% as-is, e.g. 8.5%)",
            MetricFormatType::PercentDiv100 => "Percent (÷100 & %, e.g. 0.085 -> 8.5%)",
            MetricFormatType::Raw => "Raw Number",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnFormatSpec {
    pub fmt_type: MetricFormatType,
    pub decimals: usize,
}

impl Default for ColumnFormatSpec {
    fn default() -> Self {
        Self {
            fmt_type: MetricFormatType::Auto,
            decimals: 2,
        }
    }
}

/// R13: how the grid shows a null cell.
pub const GRID_NULL_TEXT: &str = "\u{2013}";

/// R13: one cell as the tab's grid shows it, in the column's number format (the grid and the Report studio's data tables
/// both use this, so a printed table reads as the screen). `None` for a null (the grid shows `GRID_NULL_TEXT`).
pub fn grid_cell_text(
    c: &polars::prelude::Series,
    r_idx: usize,
    col_formats: &HashMap<String, ColumnFormatSpec>,
    num_format: NumberDisplayFormat,
    global_decimals: usize,
) -> Option<String> {
    use polars::prelude::AnyValue;
    let cname = c.name().as_str();
    let spec = col_formats.get(cname);
    match c.get(r_idx) {
        Ok(AnyValue::Null) => None,
        Ok(AnyValue::Float64(v)) => Some(format_metric_value(v, cname, spec, num_format, global_decimals)),
        Ok(AnyValue::Float32(v)) => Some(format_metric_value(v as f64, cname, spec, num_format, global_decimals)),
        Ok(AnyValue::String(s)) if s.is_empty() => Some("(blank)".to_string()),
        Ok(AnyValue::String(s)) => Some(s.to_string()),
        Ok(AnyValue::Int64(v)) if !TabState::is_likely_id_column(cname) => Some(format_with_commas(v as f64, 0)),
        Ok(other) => Some(format!("{}", other)),
        Err(_) => Some(String::new()),
    }
}

/// Formats any f64 value respecting per-column format overrides, smart column name detection,
/// global monetary scale, and adjustable decimal precision (0..=6).
pub fn format_metric_value(
    val: f64,
    col_name: &str,
    col_spec: Option<&ColumnFormatSpec>,
    global_monetary_fmt: NumberDisplayFormat,
    global_decimals: usize,
) -> String {
    let (fmt_type, dec) = match col_spec {
        Some(spec) => (spec.fmt_type, spec.decimals),
        None => (MetricFormatType::Auto, global_decimals),
    };

    let resolved_type = if fmt_type == MetricFormatType::Auto {
        classify_column_auto_format(col_name)
    } else {
        fmt_type
    };

    match resolved_type {
        MetricFormatType::BdtCrore
        | MetricFormatType::BdtLakh
        | MetricFormatType::BdtThousand
        | MetricFormatType::BdtMillion
        | MetricFormatType::BdtBillion => match resolved_type.scale() {
            Some(sc) => sc.format(val, dec),
            None => format_with_commas(val, dec),
        },
        MetricFormatType::StandardCommas => format_with_commas(val, dec),
        MetricFormatType::PercentAsIs => format!("{}%", format_with_commas(val, dec)),
        MetricFormatType::PercentDiv100 => format!("{}%", format_with_commas(val * 100.0, dec)),
        MetricFormatType::Raw => format!("{}", val),
        MetricFormatType::Auto => match global_monetary_fmt.scale() {
            Some(sc) => sc.format(val, dec),
            None => match global_monetary_fmt {
                NumberDisplayFormat::StandardCommas => format_with_commas(val, dec),
                _ => format!("{}", val),
            },
        },
    }
}

/// The money scale a column is shown in: its own format, or for Auto money columns the global
/// scale. `None` for percentages, durations, counts and plain-number settings.
pub fn resolved_scale(
    col_name: &str,
    col_spec: Option<&ColumnFormatSpec>,
    global_monetary_fmt: NumberDisplayFormat,
) -> Option<MoneyScale> {
    let fmt_type = col_spec.map(|s| s.fmt_type).unwrap_or(MetricFormatType::Auto);
    let resolved = if fmt_type == MetricFormatType::Auto {
        classify_column_auto_format(col_name)
    } else {
        fmt_type
    };
    match resolved {
        MetricFormatType::Auto => global_monetary_fmt.scale(),
        other => other.scale(),
    }
}

pub fn classify_column_auto_format(col_name: &str) -> MetricFormatType {
    // Whole-token matches only: "Utility_Bill_Amount" is money, not utilisation
    const BPS_TOKENS: &[&str] = &["bps", "bp"];
    const PLAIN_NUMBER_TOKENS: &[&str] = &[
        "duration", "years", "yrs", "tenor", "days", "count", "cnt", "num", "nos", "freq",
    ];
    const PERCENT_TOKENS: &[&str] = &[
        "rate", "pct", "percent", "yield", "spread", "util", "utilization", "utilisation", "ratio",
        "wavg",
    ];
    let tokens = column_name_tokens(col_name);
    let has_any = |set: &[&str]| tokens.iter().any(|t| set.contains(&t.as_str()));

    // 1. Basis points are plain numbers, even when the name also says "rate"
    if has_any(BPS_TOKENS) {
        return MetricFormatType::StandardCommas;
    }
    // 2. Duration / tenor / day / count columns display as plain numbers
    if has_any(PLAIN_NUMBER_TOKENS)
        || col_name.to_lowercase().starts_with("no_of")
        || tokens.starts_with(&["no".to_string(), "of".to_string()])
    {
        return MetricFormatType::StandardCommas;
    }
    // 3. Rates are stored in percent and must never be divided into Crore
    if has_any(PERCENT_TOKENS) {
        return MetricFormatType::PercentAsIs;
    }
    // 4. Everything else (Balance, Amount, BFP, Provision, NII, EVE, DV01, Limit) is money
    MetricFormatType::Auto
}

/// Splits a column name into lowercase tokens on `_`, space, `-`, `.` and camelCase
/// boundaries: "BranchCode" -> ["branch", "code"], "CIFNumber" -> ["cif", "number"].
pub fn column_name_tokens(col_name: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for part in col_name.split(['_', ' ', '-', '.']) {
        let chars: Vec<char> = part.chars().collect();
        let mut cur = String::new();
        for (i, &c) in chars.iter().enumerate() {
            if c.is_uppercase() && !cur.is_empty() {
                let prev = chars.get(i.wrapping_sub(1)).copied().unwrap_or(' ');
                let next_is_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
                if prev.is_lowercase() || prev.is_ascii_digit() || (prev.is_uppercase() && next_is_lower) {
                    tokens.push(cur.to_lowercase());
                    cur.clear();
                }
            }
            cur.push(c);
        }
        if !cur.is_empty() {
            tokens.push(cur.to_lowercase());
        }
    }
    tokens
}

pub fn format_with_commas(val: f64, decimals: usize) -> String {
    if val.is_nan() || val.is_infinite() {
        return "0.00".to_string();
    }
    let sign = if val < 0.0 { "-" } else { "" };
    let abs_val = val.abs();
    let formatted = format!("{:.*}", decimals, abs_val);
    let parts: Vec<&str> = formatted.split('.').collect();
    let int_part = parts[0];
    let dec_part = parts.get(1).copied().unwrap_or("");

    let mut result = String::new();
    let chars: Vec<char> = int_part.chars().collect();
    let len = chars.len();
    for (i, c) in chars.iter().enumerate() {
        result.push(*c);
        let pos_from_right = len - 1 - i;
        if pos_from_right > 0 && pos_from_right % 3 == 0 {
            result.push(',');
        }
    }
    if decimals > 0 && !dec_part.is_empty() {
        format!("{}{}.{}", sign, result, dec_part)
    } else {
        format!("{}{}", sign, result)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchDirection {
    CsvToParquet,
    ParquetToCsv,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchSchemaStrategy {
    SmartSafeAutoDetect,
    MasterSchemaTemplate,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FilterOp {
    #[default]
    Eq,
    NotEq,
    Gt,
    Gte,
    Lt,
    Lte,
    Contains,
    StartsWith,
    IsNull,
    IsNotNull,
    InList,
    /// Not any of the picked values (Phase 6 U7).
    NotInList,
}

impl FilterOp {
    pub fn all() -> &'static [FilterOp] {
        &[
            FilterOp::Eq,
            FilterOp::NotEq,
            FilterOp::Gt,
            FilterOp::Gte,
            FilterOp::Lt,
            FilterOp::Lte,
            FilterOp::Contains,
            FilterOp::StartsWith,
            FilterOp::IsNull,
            FilterOp::IsNotNull,
            FilterOp::InList,
            FilterOp::NotInList,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            FilterOp::Eq => "== (Equals)",
            FilterOp::NotEq => "!= (Not Equals)",
            FilterOp::Gt => "> (Greater Than)",
            FilterOp::Gte => ">= (Greater or Equal)",
            FilterOp::Lt => "< (Less Than)",
            FilterOp::Lte => "<= (Less or Equal)",
            FilterOp::Contains => "Contains Text",
            FilterOp::StartsWith => "Starts With",
            FilterOp::IsNull => "Is Null / Blank",
            FilterOp::IsNotNull => "Is Not Null",
            FilterOp::InList => "In List (a, b, c)",
            FilterOp::NotInList => "Not in List",
        }
    }
}

/// Operators of the multi-condition filter (T1).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CondOp {
    #[default]
    Equals,
    NotEquals,
    Gt,
    Gte,
    Lt,
    Lte,
    Between,
    Contains,
    StartsWith,
    EndsWith,
    InList,
    IsBlank,
    IsNotBlank,
    /// Not any of the picked values (Phase 6 U7).
    NotInList,
}

impl CondOp {
    pub fn all() -> &'static [CondOp] {
        &[
            CondOp::Equals,
            CondOp::NotEquals,
            CondOp::Gt,
            CondOp::Gte,
            CondOp::Lt,
            CondOp::Lte,
            CondOp::Between,
            CondOp::Contains,
            CondOp::StartsWith,
            CondOp::EndsWith,
            CondOp::InList,
            CondOp::NotInList,
            CondOp::IsBlank,
            CondOp::IsNotBlank,
        ]
    }

    /// Short text for chips and the editor.
    pub fn label(&self) -> &'static str {
        match self {
            CondOp::Equals => "equals",
            CondOp::NotEquals => "does not equal",
            CondOp::Gt => ">",
            CondOp::Gte => "\u{2265}",
            CondOp::Lt => "<",
            CondOp::Lte => "\u{2264}",
            CondOp::Between => "between",
            CondOp::Contains => "contains",
            CondOp::StartsWith => "starts with",
            CondOp::EndsWith => "ends with",
            CondOp::InList => "is in list",
            CondOp::NotInList => "is not in list",
            CondOp::IsBlank => "is blank",
            CondOp::IsNotBlank => "is not blank",
        }
    }

    /// The operators a date part can be compared with (Phase 8 W9): the comparisons and the lists, not the text tests.
    pub fn supports_part(&self) -> bool {
        matches!(self, CondOp::Equals | CondOp::NotEquals | CondOp::Gt | CondOp::Gte | CondOp::Lt | CondOp::Lte | CondOp::Between | CondOp::InList | CondOp::NotInList)
    }

    /// Compares a value with a limit rather than picking values from a list (>, ≥, <, ≤, between).
    pub fn is_comparison(&self) -> bool {
        matches!(self, CondOp::Gt | CondOp::Gte | CondOp::Lt | CondOp::Lte | CondOp::Between)
    }

    /// Needs no value (is blank / is not blank).
    pub fn is_unary(&self) -> bool {
        matches!(self, CondOp::IsBlank | CondOp::IsNotBlank)
    }

    /// The equivalent of an old single-condition operator.
    pub fn from_filter_op(op: FilterOp) -> CondOp {
        match op {
            FilterOp::Eq => CondOp::Equals,
            FilterOp::NotEq => CondOp::NotEquals,
            FilterOp::Gt => CondOp::Gt,
            FilterOp::Gte => CondOp::Gte,
            FilterOp::Lt => CondOp::Lt,
            FilterOp::Lte => CondOp::Lte,
            FilterOp::Contains => CondOp::Contains,
            FilterOp::StartsWith => CondOp::StartsWith,
            FilterOp::IsNull => CondOp::IsBlank,
            FilterOp::IsNotNull => CondOp::IsNotBlank,
            FilterOp::InList => CondOp::InList,
            FilterOp::NotInList => CondOp::NotInList,
        }
    }
}

/// One condition of a filter: "Balance > 1000", "Opndat between 2026-09-01 and 2026-09-30".
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct FilterCondition {
    pub column: String,
    pub op: CondOp,
    #[serde(default)]
    pub value: String,
    /// Upper bound of `Between` (inclusive).
    #[serde(default)]
    pub value2: String,
    /// The values picked from the column's list (Phase 6 U7). When there are some, they are the
    /// ones compared (a value with a comma in it is one value); `value` is then only a summary.
    /// Dates and numbers are matched as typed values, not as text.
    #[serde(default)]
    pub values: Vec<String>,
    /// "(blank)" was picked as well: blank values match (or, for "not in list", are left out too).
    #[serde(default)]
    pub or_blank: bool,
    /// The value picker's "By" choice (Phase 8 W2): the condition matches a part of the date column (its Day
    /// name, its Month-Year …) instead of the date. `None`: the column itself (every condition before W2).
    #[serde(default)]
    pub part: Option<crate::dates::DateFieldRef>,
    /// The condition is on a lookup column seen from this tab (Phase 9 M1): `column` is the field's name ("Branch master · Region") and
    /// the rows are kept (or left out) by the lookup row their key matches. `None`: a column of the table (every condition before M1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lookup: Option<crate::model::ModelFieldRef>,
    /// "(no match)" was picked on a lookup field (Phase 9 M1-4): the data rows whose key has no row in the lookup match (or, for "not
    /// in list", are left out). A flag of its own, never a value, so a real value can't collide with it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub no_match: bool,
    /// "(blank key)" was picked on a lookup field (Phase 9 M1-12): the data rows whose key is blank (missing, empty or only spaces)
    /// match. A flag of its own, apart from "(blank)" (a matched lookup row with a blank cell) and "(no match)".
    #[serde(default, skip_serializing_if = "is_false")]
    pub blank_key: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Up to `n` values for a chip: "DHAKA NORTH; Khulna, West (+3)".
pub fn values_summary(values: &[String], blank: bool, n: usize) -> String {
    values_summary_nm(values, blank, false, n)
}

/// `values_summary` with "(no match)" (a lookup field's flag) after "(blank)".
pub fn values_summary_nm(values: &[String], blank: bool, no_match: bool, n: usize) -> String {
    values_summary_flags(values, blank, false, no_match, n)
}

/// `values_summary` with a lookup field's three labels in their order: "(blank)", "(blank key)", "(no match)".
pub fn values_summary_flags(values: &[String], blank: bool, blank_key: bool, no_match: bool, n: usize) -> String {
    let mut s = values.iter().take(n).cloned().collect::<Vec<_>>().join("; ");
    let more = values.len().saturating_sub(n);
    if more > 0 {
        s.push_str(&format!(" (+{})", more));
    }
    if blank {
        if !s.is_empty() {
            s.push_str("; ");
        }
        s.push_str("(blank)");
    }
    if blank_key {
        if !s.is_empty() {
            s.push_str("; ");
        }
        s.push_str(crate::model::BLANK_KEY_LABEL);
    }
    if no_match {
        if !s.is_empty() {
            s.push_str("; ");
        }
        s.push_str(crate::model::NO_MATCH_LABEL);
    }
    s
}

impl FilterCondition {
    /// What the value picker shows ticked: the picked values and, on a lookup field, "(no match)" when its flag is on.
    pub fn picked_with_no_match(&self, mut picked: Vec<String>) -> Vec<String> {
        if self.blank_key && self.lookup.is_some() {
            picked.push(crate::model::BLANK_KEY_LABEL.to_string());
        }
        if self.no_match && self.lookup.is_some() {
            picked.push(crate::model::NO_MATCH_LABEL.to_string());
        }
        picked
    }

    /// Takes what the picker returned: on a lookup field "(no match)" becomes the flag and is not kept as a value.
    pub fn set_picked(&mut self, mut values: Vec<String>) {
        if self.lookup.is_some() {
            self.no_match = values.iter().any(|v| v == crate::model::NO_MATCH_LABEL);
            self.blank_key = values.iter().any(|v| v == crate::model::BLANK_KEY_LABEL);
            values.retain(|v| v != crate::model::NO_MATCH_LABEL && v != crate::model::BLANK_KEY_LABEL);
        }
        self.values = values;
    }

    /// True when the condition compares with picked values rather than a typed text.
    pub fn uses_values(&self) -> bool {
        matches!(self.op, CondOp::Equals | CondOp::NotEquals | CondOp::InList | CondOp::NotInList) && (!self.values.is_empty() || self.or_blank || self.no_match || self.blank_key)
    }

    /// The chip text: "Brancd equals DHK", "Balance between 1000 and 5000", "Open Date › Day name in list Fri; Sat".
    pub fn describe(&self) -> String {
        let subject = self.subject();
        if self.uses_values() {
            return format!("{} {} {}", subject, self.op.label(), values_summary_flags(&self.values, self.or_blank, self.blank_key, self.no_match, 3));
        }
        match self.op {
            CondOp::IsBlank | CondOp::IsNotBlank => format!("{} {}", subject, self.op.label()),
            CondOp::Between => format!("{} between {} and {}", subject, self.value.trim(), self.value2.trim()),
            _ => format!("{} {} {}", subject, self.op.label(), self.value.trim()),
        }
    }

    /// What the condition tests: the column, or "Open Date › Day name" for a date part (W2).
    pub fn subject(&self) -> String {
        if let Some(l) = &self.lookup {
            return l.picker();
        }
        match &self.part {
            Some(p) => crate::dates::picker_label(&self.column, p.part),
            None => self.column.clone(),
        }
    }
}

/// How the conditions of a filter combine.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum GroupJoin {
    /// A row must meet every condition.
    #[default]
    And,
    /// A row must meet at least one condition.
    Or,
}

impl GroupJoin {
    pub fn label(&self) -> &'static str {
        match self {
            GroupJoin::And => "and",
            GroupJoin::Or => "or",
        }
    }
}

fn default_true() -> bool {
    true
}

/// The currency an FTP step reads curves in unless it says otherwise.
#[cfg(feature = "banking")]
pub fn default_ftp_currency() -> String {
    "BDT".to_string()
}

/// Header mark for each sorted column: its level (1-based) and whether it is highest first. The
/// last sort step decides the order, so its levels are the ones shown.
pub fn sort_marks(steps: &[TransformStep]) -> HashMap<String, (usize, bool)> {
    let mut marks = HashMap::new();
    if let Some(levels) = steps.iter().rev().find_map(|s| s.sort_levels()) {
        for (i, l) in levels.iter().enumerate() {
            marks.entry(l.column.clone()).or_insert((i + 1, l.descending));
        }
    }
    marks
}

/// The text of a sort mark: "1 \u{2191}" (lowest first) or "2 \u{2193}" (highest first).
pub fn sort_mark_label(level: usize, descending: bool) -> String {
    format!("{} {}", level, if descending { "\u{2193}" } else { "\u{2191}" })
}

/// What a column's summary cell computes (T3).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SummaryAgg {
    #[default]
    None,
    Count,
    CountDistinct,
    Sum,
    Average,
    Min,
    Max,
    WeightedAvg,
}

impl SummaryAgg {
    pub fn all() -> &'static [SummaryAgg] {
        &[
            SummaryAgg::None,
            SummaryAgg::Count,
            SummaryAgg::CountDistinct,
            SummaryAgg::Sum,
            SummaryAgg::Average,
            SummaryAgg::Min,
            SummaryAgg::Max,
            SummaryAgg::WeightedAvg,
        ]
    }

    /// The label in the selector row and on exported totals rows.
    pub fn label(&self) -> &'static str {
        match self {
            SummaryAgg::None => "None",
            SummaryAgg::Count => "Count",
            SummaryAgg::CountDistinct => "Count distinct",
            SummaryAgg::Sum => "Sum",
            SummaryAgg::Average => "Average",
            SummaryAgg::Min => "Min",
            SummaryAgg::Max => "Max",
            SummaryAgg::WeightedAvg => "W.Avg",
        }
    }
}

/// A column's summary choice. `weight_col` is the weight of a weighted average.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct SummarySpec {
    #[serde(default)]
    pub agg: SummaryAgg,
    #[serde(default)]
    pub weight_col: Option<String>,
}

/// One level of a multi-level sort.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct SortLevel {
    pub column: String,
    /// false = lowest first (A to Z, smallest, oldest); true = highest first.
    #[serde(default)]
    pub descending: bool,
    /// How text values are ordered: Natural (Phase 3), a custom list or Tenor (Phase 6 U3). Steps
    /// saved before U3 have none and sort naturally.
    #[serde(default)]
    pub order: crate::sort_lists::SortOrder,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CondRule {
    pub col_name: String,
    pub op: FilterOp,
    /// The value to compare with, or (when `compare_is_col`) the name of the column to compare with.
    pub compare_val: String,
    pub output_val: String,
    /// The right-hand side is another column, not a value.
    #[serde(default)]
    pub compare_is_col: bool,
    /// The values picked from the column's list for =, ≠, "In list" and "Not in list" (Phase 6 U7);
    /// when there are some they are the ones compared.
    #[serde(default)]
    pub values: Vec<String>,
}

/// What a conditional column gives a row when a column in one of its rules is blank (null, or
/// text that is empty after trimming).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub enum BlankRule {
    /// Steps saved before this choice existed: a blank never matches, so the next rule (or
    /// ELSE) decides.
    #[default]
    FallThrough,
    /// The row gets this value at once, without trying the other rules (empty: a blank cell).
    Result(String),
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathOp {
    Add,
    Sub,
    Mul,
    Div,
}

impl MathOp {
    pub fn symbol(&self) -> &'static str {
        match self {
            MathOp::Add => "+",
            MathOp::Sub => "-",
            MathOp::Mul => "*",
            MathOp::Div => "/",
        }
    }
}

/// Custom Maturity Bucket Rule & Preset Definition (v1.2 — Saved to ./portable_data/buckets.json)
#[cfg(feature = "banking")]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BucketRuleItem {
    pub max_days: i64,
    pub label: String,
}

#[cfg(feature = "banking")]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CustomBucketDef {
    pub name: String,
    pub rules: Vec<BucketRuleItem>,
    pub overflow_label: String,
    pub overdue_label: String,
    pub null_sight_label: String,
    pub null_long_label: String,
}

#[cfg(feature = "banking")]
impl CustomBucketDef {
    pub fn default_presets() -> Vec<CustomBucketDef> {
        vec![
            CustomBucketDef {
                name: "Bangladesh Bank SLP (9 Liquidity Buckets)".to_string(),
                rules: vec![
                    BucketRuleItem { max_days: 1, label: "01. Overnight / 1 Day".to_string() },
                    BucketRuleItem { max_days: 7, label: "02. 2 to 7 Days".to_string() },
                    BucketRuleItem { max_days: 30, label: "03. 8 to 30 Days".to_string() },
                    BucketRuleItem { max_days: 90, label: "04. 1 to 3 Months (31-90d)".to_string() },
                    BucketRuleItem { max_days: 180, label: "05. 3 to 6 Months (91-180d)".to_string() },
                    BucketRuleItem { max_days: 365, label: "06. 6 to 12 Months (181-365d)".to_string() },
                    BucketRuleItem { max_days: 1095, label: "07. 1 to 3 Years".to_string() },
                    BucketRuleItem { max_days: 1825, label: "08. 3 to 5 Years".to_string() },
                ],
                overflow_label: "09. Over 5 Years".to_string(),
                overdue_label: "10. Overdue / Matured Unencashed".to_string(),
                null_sight_label: "01. Overnight / Sight (Non-Maturing)".to_string(),
                null_long_label: "09. Over 5 Years (Core)".to_string(),
            },
            CustomBucketDef {
                name: "Basel III LCR / NSFR (5 Buckets)".to_string(),
                rules: vec![
                    BucketRuleItem { max_days: 30, label: "01. Within 30 Days (LCR Window)".to_string() },
                    BucketRuleItem { max_days: 90, label: "02. 31 to 90 Days".to_string() },
                    BucketRuleItem { max_days: 180, label: "03. 91 to 180 Days".to_string() },
                    BucketRuleItem { max_days: 365, label: "04. 181 to 365 Days".to_string() },
                ],
                overflow_label: "05. Over 1 Year (NSFR Stable)".to_string(),
                overdue_label: "06. Overdue / Past Maturity".to_string(),
                null_sight_label: "01. Sight / Open Maturity".to_string(),
                null_long_label: "05. Over 1 Year (Non-Maturing)".to_string(),
            },
        ]
    }

    pub fn load_all_presets(buckets_file: &Path) -> Vec<CustomBucketDef> {
        let mut presets = Self::default_presets();
        if let Ok(txt) = std::fs::read_to_string(buckets_file) {
            if let Ok(customs) = serde_json::from_str::<Vec<CustomBucketDef>>(&txt) {
                presets.extend(customs);
            }
        }
        presets
    }

    pub fn save_custom_preset(buckets_file: &Path, new_preset: CustomBucketDef) -> anyhow::Result<()> {
        let mut customs: Vec<CustomBucketDef> = std::fs::read_to_string(buckets_file)
            .ok()
            .and_then(|txt| serde_json::from_str(&txt).ok())
            .unwrap_or_default();

        customs.retain(|p| !p.name.eq_ignore_ascii_case(&new_preset.name));
        customs.push(new_preset);

        let json = serde_json::to_string_pretty(&customs)?;
        std::fs::write(buckets_file, json)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------- rate profile

/// How the rate bands are laid out.
#[cfg(feature = "banking")]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum RateBandMode {
    /// Equal bands from `start_pct` to `end_pct`, `step_pct` wide (all in percent).
    Fixed { start_pct: f64, end_pct: f64, step_pct: f64 },
    /// Bands between the listed edges (percent).
    Custom { edges: Vec<f64> },
}

/// A rate profile: the bands of an interest-rate column (saved as a preset in
/// `portable_data/rate_bands.json`, like the maturity bucket presets).
#[cfg(feature = "banking")]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RateBandDef {
    pub name: String,
    pub mode: RateBandMode,
    /// `false`: a band is (a, b], so 9.00 falls in 8%–9%. `true`: a band is [a, b), so 9.00
    /// falls in 9%–10%.
    #[serde(default)]
    pub lower_inclusive: bool,
    /// The labels carry a serial number ("09. 8%–9%") so that they sort in band order as text (every step,
    /// preset and macro saved before Phase 8). The Rate profile dialog makes new steps without it
    /// ("8%–9%"), and the step declares the band order instead (Phase 8 W3).
    #[serde(default = "default_true")]
    pub numbered: bool,
}

/// The most bands a profile may have.
#[cfg(feature = "banking")]
pub const RATE_BANDS_MAX: usize = 500;

/// The labels of a profile.
#[cfg(feature = "banking")]
#[derive(Clone, Debug, PartialEq)]
pub struct RateBandLabels {
    /// The band edges in percent, starting at 0.
    pub edges: Vec<f64>,
    /// "00. 0%" ("0%" unnumbered): exactly zero.
    pub zero: String,
    /// "Below 0%".
    pub below: String,
    /// One label per band: `bands[k]` is the band between `edges[k]` and `edges[k + 1]`.
    pub bands: Vec<String>,
    /// "> 15%" (or "≥ 15%" for lower-inclusive bands): beyond the last edge.
    pub above: String,
    /// "No rate": blank.
    pub blank: String,
}

/// A percentage as a banker writes it: 8, 8.25, 0.5 (no trailing zeros).
#[cfg(feature = "banking")]
pub fn fmt_pct(x: f64) -> String {
    let t = format!("{:.4}", x);
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// "0, 5, 7.5, 9" -> edges. Commas, semicolons and spaces separate; anything that is not a
/// number is an error that names it.
#[cfg(feature = "banking")]
pub fn parse_rate_edges(text: &str) -> anyhow::Result<Vec<f64>> {
    let mut out = Vec::new();
    for tok in text.split(|c: char| c == ',' || c == ';' || c.is_whitespace()).map(str::trim).filter(|t| !t.is_empty()) {
        let t = tok.trim_end_matches('%');
        let v: f64 = t.parse().map_err(|_| anyhow::anyhow!("'{}' is not a number. Write the band edges as numbers in percent, like 0, 5, 7, 9, 12.", tok))?;
        out.push(v);
    }
    Ok(out)
}

#[cfg(feature = "banking")]
impl RateBandDef {
    pub fn fixed(name: &str, start_pct: f64, end_pct: f64, step_pct: f64) -> Self {
        Self { name: name.to_string(), mode: RateBandMode::Fixed { start_pct, end_pct, step_pct }, lower_inclusive: false, numbered: true }
    }

    pub fn custom(name: &str, edges: Vec<f64>) -> Self {
        Self { name: name.to_string(), mode: RateBandMode::Custom { edges }, lower_inclusive: false, numbered: true }
    }

    /// The default profile: 0% to 15% in steps of 1%.
    pub fn default_profile() -> Self {
        Self::fixed("0% to 15% by 1%", 0.0, 15.0, 1.0)
    }

    /// The edges, checked, in ascending order and starting at 0 (a profile that starts above 0
    /// gets a first band from 0).
    pub fn edges(&self) -> anyhow::Result<Vec<f64>> {
        let round = |x: f64| (x * 1_000_000.0).round() / 1_000_000.0;
        let mut e: Vec<f64> = match &self.mode {
            RateBandMode::Fixed { start_pct, end_pct, step_pct } => {
                let (a, b, st) = (*start_pct, *end_pct, *step_pct);
                if !(a.is_finite() && b.is_finite() && st.is_finite()) {
                    anyhow::bail!("The start, end and step of the rate bands must be numbers.");
                }
                if st <= 0.0 {
                    anyhow::bail!("The step of the rate bands must be more than 0.");
                }
                if b <= a {
                    anyhow::bail!("The end of the rate bands ({}%) must be above the start ({}%).", fmt_pct(b), fmt_pct(a));
                }
                let n = (b - a) / st;
                if (n - n.round()).abs() > 1e-6 {
                    anyhow::bail!(
                        "From {}% to {}% is not a whole number of steps of {}%. Change the end or the step.",
                        fmt_pct(a),
                        fmt_pct(b),
                        fmt_pct(st)
                    );
                }
                let n = n.round() as usize;
                if n > RATE_BANDS_MAX {
                    anyhow::bail!("{} bands is too many (the most is {}). Use a wider step.", n, RATE_BANDS_MAX);
                }
                (0..=n).map(|i| round(a + i as f64 * st)).collect()
            }
            RateBandMode::Custom { edges } => {
                if edges.iter().any(|x| !x.is_finite()) {
                    anyhow::bail!("The band edges must be numbers.");
                }
                let mut v: Vec<f64> = edges.iter().map(|x| round(*x)).collect();
                v.sort_by(|a, b| a.total_cmp(b));
                v.dedup();
                v
            }
        };
        if let Some(first) = e.first() {
            if *first < 0.0 {
                anyhow::bail!("A band edge ({}%) is below 0. Negative rates are put in 'Below 0%'; start the edges at 0 or above.", fmt_pct(*first));
            }
        }
        if e.first().is_some_and(|f| *f > 0.0) {
            e.insert(0, 0.0);
        }
        if e.len() < 2 {
            anyhow::bail!("Give at least one band edge above 0, like 0, 5, 7, 9, 12.");
        }
        if e.len() - 1 > RATE_BANDS_MAX {
            anyhow::bail!("{} bands is too many (the most is {}).", e.len() - 1, RATE_BANDS_MAX);
        }
        Ok(e)
    }

    /// The labels of every band: numbered ("09. 8%–9%") so that they sort in band order as text, or plain
    /// ("8%–9%") when `numbered` is off.
    pub fn labels(&self) -> anyhow::Result<RateBandLabels> {
        let edges = self.edges()?;
        let m = edges.len() - 1;
        let w = m.to_string().len().max(2);
        let num = |k: usize| if self.numbered { format!("{:0w$}. ", k, w = w) } else { String::new() };
        let bands = (1..=m).map(|k| format!("{}{}%\u{2013}{}%", num(k), fmt_pct(edges[k - 1]), fmt_pct(edges[k]))).collect();
        let last = fmt_pct(edges[m]);
        Ok(RateBandLabels {
            zero: format!("{}0%", num(0)),
            below: "Below 0%".to_string(),
            bands,
            above: if self.lower_inclusive { format!("\u{2265} {}%", last) } else { format!("> {}%", last) },
            blank: "No rate".to_string(),
            edges,
        })
    }

    /// Every label in band order: Below 0%, 0%, the bands, the top band, No rate (the order an unnumbered
    /// band column declares).
    pub fn band_order(&self) -> anyhow::Result<Vec<String>> {
        let l = self.labels()?;
        let mut v = vec![l.below, l.zero];
        v.extend(l.bands);
        v.push(l.above);
        v.push(l.blank);
        Ok(v)
    }

    /// The label of one rate (percent; `None` = blank).
    pub fn label_for(&self, rate: Option<f64>) -> anyhow::Result<String> {
        let l = self.labels()?;
        Ok(match rate {
            None => l.blank,
            Some(x) if x.is_nan() => l.blank,
            Some(x) if x == 0.0 => l.zero,
            Some(x) if x < 0.0 => l.below,
            Some(x) => {
                let hit = (1..l.edges.len()).find(|k| if self.lower_inclusive { x < l.edges[*k] } else { x <= l.edges[*k] });
                match hit {
                    Some(k) => l.bands[k - 1].clone(),
                    None => l.above,
                }
            }
        })
    }

    pub fn default_presets() -> Vec<RateBandDef> {
        vec![
            Self::default_profile(),
            Self::fixed("0% to 20% by 2%", 0.0, 20.0, 2.0),
            Self::custom("Edges 0, 5, 7, 9, 12", vec![0.0, 5.0, 7.0, 9.0, 12.0]),
        ]
    }

    /// The built-in presets and those saved in `rate_bands.json`.
    pub fn load_all_presets(file: &Path) -> Vec<RateBandDef> {
        let mut presets = Self::default_presets();
        if let Ok(txt) = std::fs::read_to_string(file) {
            if let Ok(customs) = serde_json::from_str::<Vec<RateBandDef>>(&txt) {
                for c in customs {
                    presets.retain(|p| !p.name.eq_ignore_ascii_case(&c.name));
                    presets.push(c);
                }
            }
        }
        presets
    }

    pub fn save_custom_preset(file: &Path, new_preset: RateBandDef) -> anyhow::Result<()> {
        let mut customs: Vec<RateBandDef> = std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        customs.retain(|p| !p.name.eq_ignore_ascii_case(&new_preset.name));
        customs.push(new_preset);
        std::fs::write(file, serde_json::to_string_pretty(&customs)?)?;
        Ok(())
    }
}

#[cfg(feature = "banking")]
impl PortablePaths {
    /// The folder of the gap limit files (`gap_limits/<preset>.json`).
    pub fn gap_limits_dir(&self) -> PathBuf {
        self.root_dir.join(crate::banking::GAP_LIMITS_DIR)
    }

    /// Where the rate profile presets are saved.
    pub fn rate_bands_file(&self) -> PathBuf {
        self.root_dir.join("rate_bands.json")
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum AggFunc {
    Sum,
    Count,
    Mean,
    Min,
    Max,
    WeightedAvg,
    PctOfTotal,
}

impl AggFunc {
    pub fn all() -> &'static [AggFunc] {
        &[
            AggFunc::Sum,
            AggFunc::Count,
            AggFunc::Mean,
            AggFunc::Min,
            AggFunc::Max,
            AggFunc::WeightedAvg,
            AggFunc::PctOfTotal,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            AggFunc::Sum => "Sum",
            AggFunc::Count => "Count",
            AggFunc::Mean => "Simple Average",
            AggFunc::Min => "Minimum",
            AggFunc::Max => "Maximum",
            AggFunc::WeightedAvg => "Weighted Average (WAVG)",
            AggFunc::PctOfTotal => "% of Grand Total",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AggSpec {
    pub target_col: String,
    pub func: AggFunc,
    pub weight_col: Option<String>,
    pub alias: String,
    #[serde(default)]
    pub format_spec: ColumnFormatSpec,
}

// ---------------------------------------------------------------------------- pivot table (V1)

/// How one value field of a pivot table is aggregated.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PivotAgg {
    #[default]
    Sum,
    Count,
    CountDistinct,
    Average,
    Min,
    Max,
    WeightedAvg,
    /// R11: a formula measure of the project (its name is the value's field), worked out by the formula engine for each cell, with
    /// the cell's labels as its filters. Not in `all()`: the pickers list the measures by name.
    Formula,
}

impl PivotAgg {
    pub fn all() -> &'static [PivotAgg] {
        &[
            PivotAgg::Sum,
            PivotAgg::Count,
            PivotAgg::CountDistinct,
            PivotAgg::Average,
            PivotAgg::Min,
            PivotAgg::Max,
            PivotAgg::WeightedAvg,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            PivotAgg::Sum => "Sum",
            PivotAgg::Count => "Count",
            PivotAgg::CountDistinct => "Count distinct",
            PivotAgg::Average => "Average",
            PivotAgg::Min => "Min",
            PivotAgg::Max => "Max",
            PivotAgg::WeightedAvg => "W.Avg",
            PivotAgg::Formula => "Measure",
        }
    }

    /// True when the cells of a row or column add up to its total (so a share of the total means something).
    pub fn is_additive(&self) -> bool {
        matches!(self, PivotAgg::Sum | PivotAgg::Count)
    }
}

/// A time aggregation of a value on a date-linked data tab (Phase 9 M3). The period of the cell is the Calendar fields of its row
/// and column (M4 adds windows and shifts), its end cut at the as-of date; see `measures.rs`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TimeAgg {
    /// The value at the last snapshot date in the period.
    #[default]
    ClosingBalance,
    /// The value at the last snapshot date before the period.
    OpeningBalance,
    /// The mean of the value over every calendar day of the period, carried forward over days without data (Daily tabs); on a
    /// Month-end tab the mean of the month-ends.
    AverageBalance,
    /// The sum of the rows dated in the period.
    TotalFlow,
    /// A YTD balance's movement in the period.
    PeriodAmount,
    /// Rows at the last snapshot date in the period.
    CountAtClosing,
    DistinctCountAtClosing,
    /// The weighted average of the rows at the last snapshot date in the period.
    WAvgAtClosing,
    /// A named measure (Phase 9 M5): the value's `field` is the measure's name; its own aggregation, filters and sign are in the model.
    Measure,
}

/// The window of a time value (Phase 9 M4): the days its aggregation reads.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TimeWindow {
    /// The cell's own period (a Calendar field of Rows or Columns).
    #[default]
    Period,
    /// The month of the anchor, up to the anchor.
    Mtd,
    /// The fiscal quarter of the anchor, up to the anchor.
    Qtd,
    /// The fiscal year of the anchor, up to the anchor. For a flow this is the **running total that resets each fiscal year**: on a
    /// Month-Year row each month shows the total from the start of its fiscal year to its own end.
    Ytd,
    /// The 3 calendar months ending with the anchor's month (Phase 12).
    Rolling3,
    /// The 12 calendar months ending with the anchor's month (Phase 12).
    Rolling12,
}

impl TimeWindow {
    pub fn all() -> &'static [TimeWindow] {
        &[TimeWindow::Period, TimeWindow::Mtd, TimeWindow::Qtd, TimeWindow::Ytd, TimeWindow::Rolling3, TimeWindow::Rolling12]
    }
    /// The months a rolling window reads (`None` for the others).
    pub fn rolling_months(self) -> Option<i32> {
        match self {
            TimeWindow::Rolling3 => Some(3),
            TimeWindow::Rolling12 => Some(12),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            TimeWindow::Period => "Period",
            TimeWindow::Mtd => "MTD",
            TimeWindow::Qtd => "QTD",
            TimeWindow::Ytd => "YTD",
            TimeWindow::Rolling3 => "Rolling 3M",
            TimeWindow::Rolling12 => "Rolling 12M",
        }
    }
}

/// A moving average of a value over the last few periods of its own Calendar field (Phase 12): the mean of this period's number and
/// the numbers of the periods before it. It is blank, with the reason, when any of those periods has no number.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Smooth {
    #[default]
    None,
    Moving3,
    Moving6,
    Moving12,
}

impl Smooth {
    pub fn all() -> &'static [Smooth] {
        &[Smooth::None, Smooth::Moving3, Smooth::Moving6, Smooth::Moving12]
    }
    pub fn periods(self) -> usize {
        match self {
            Smooth::None => 1,
            Smooth::Moving3 => 3,
            Smooth::Moving6 => 6,
            Smooth::Moving12 => 12,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Smooth::None => "None",
            Smooth::Moving3 => "Moving average of 3 periods",
            Smooth::Moving6 => "Moving average of 6 periods",
            Smooth::Moving12 => "Moving average of 12 periods",
        }
    }
    /// How a heading names it.
    pub fn short(self) -> &'static str {
        match self {
            Smooth::None => "",
            Smooth::Moving3 => "3-period moving average",
            Smooth::Moving6 => "6-period moving average",
            Smooth::Moving12 => "12-period moving average",
        }
    }
}

/// Which earlier window a time value is set against.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TimeShift {
    #[default]
    None,
    /// The window one of its own units back (a month, a quarter, a year; a Period by its field's unit).
    PriorPeriod,
    /// The window one year back (same period last year).
    Sply,
}

impl TimeShift {
    pub fn all() -> &'static [TimeShift] {
        &[TimeShift::None, TimeShift::PriorPeriod, TimeShift::Sply]
    }
    pub fn label(self) -> &'static str {
        match self {
            TimeShift::None => "None",
            TimeShift::PriorPeriod => "Prior period",
            TimeShift::Sply => "Same period last year",
        }
    }
    /// How a heading names it.
    pub fn short(self) -> &'static str {
        match self {
            TimeShift::None => "",
            TimeShift::PriorPeriod => "Prior period",
            TimeShift::Sply => "SPLY",
        }
    }
}

/// What a time value shows once it has its window and shift.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TimeShow {
    /// The value of the window (of the shifted window, when there is a shift).
    #[default]
    Value,
    /// This window's value minus the shifted window's.
    Difference,
    /// (this - earlier) / |earlier| in percent.
    PercentChange,
}

impl TimeShow {
    pub fn all() -> &'static [TimeShow] {
        &[TimeShow::Value, TimeShow::Difference, TimeShow::PercentChange]
    }
    pub fn label(self) -> &'static str {
        match self {
            TimeShow::Value => "Value",
            TimeShow::Difference => "Difference",
            TimeShow::PercentChange => "% change",
        }
    }
}

/// What the shifted window covers when the current window is cut by the as-of date.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TimePartial {
    /// The same day numbers (1-24 Nov 2026 against 1-24 Nov 2025).
    #[default]
    SameDays,
    /// The whole shifted period (all of Nov 2025).
    FullPeriod,
}

impl TimePartial {
    pub fn all() -> &'static [TimePartial] {
        &[TimePartial::SameDays, TimePartial::FullPeriod]
    }
    pub fn label(self) -> &'static str {
        match self {
            TimePartial::SameDays => "Same days",
            TimePartial::FullPeriod => "Full period",
        }
    }
}

fn is_default_choice<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// The time part of a value (`PivotValue.time`, `MeasureSpec.time`): its aggregation (M3) and, from M4, its window, shift, what it
/// shows and how a partial period is shifted. The M4 choices are not written while they are the defaults, so M3 files keep their bytes.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct TimeValue {
    #[serde(default)]
    pub agg: TimeAgg,
    #[serde(default, skip_serializing_if = "is_default_choice")]
    pub window: TimeWindow,
    #[serde(default, skip_serializing_if = "is_default_choice")]
    pub shift: TimeShift,
    #[serde(default, skip_serializing_if = "is_default_choice")]
    pub show: TimeShow,
    #[serde(default, skip_serializing_if = "is_default_choice")]
    pub partial: TimePartial,
    /// A moving average over the last periods (Phase 12); needs the cell's own period (window Period) and no shift.
    #[serde(default, skip_serializing_if = "is_default_choice")]
    pub smooth: Smooth,
}

impl TimeValue {
    /// A value with the aggregation and every M4 choice at its default.
    pub fn of(agg: TimeAgg) -> TimeValue {
        TimeValue { agg, ..Default::default() }
    }

    /// True when the value uses a window, shift or show of M4 (the M3 numbers are those of the other values).
    pub fn is_m4(&self) -> bool {
        self.window != TimeWindow::Period || self.shift != TimeShift::None || self.show != TimeShow::Value || self.smooth != Smooth::None
    }

    /// The heading: "Closing balance of Balance", "Average balance of Balance \u{b7} YTD \u{b7} vs SPLY %". `month_end` is true on a
    /// Month-end tab, where the average is of the month-ends.
    pub fn heading(&self, field: &str, weight: Option<&str>, month_end: bool) -> String {
        let mut h = self.agg.heading(field, weight, month_end);
        if self.window != TimeWindow::Period {
            h.push_str(&format!(" \u{b7} {}", self.window.label()));
        }
        if self.smooth != Smooth::None {
            h.push_str(&format!(" \u{b7} {}", self.smooth.short()));
        }
        if self.shift != TimeShift::None {
            match self.show {
                TimeShow::Value => h.push_str(&format!(" \u{b7} {}", self.shift.short())),
                TimeShow::Difference => h.push_str(&format!(" \u{b7} vs {}", self.shift.short())),
                TimeShow::PercentChange => h.push_str(&format!(" \u{b7} vs {} %", self.shift.short())),
            }
            if self.partial == TimePartial::FullPeriod {
                h.push_str(" \u{b7} full period");
            }
        }
        h
    }
}

/// One value field of a pivot table.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct PivotValue {
    pub field: String,
    #[serde(default)]
    pub agg: PivotAgg,
    /// The weight column of a weighted average (also of "W.Avg at closing").
    #[serde(default)]
    pub weight_col: Option<String>,
    /// A time aggregation (Phase 9 M3): when set it is the aggregation and `agg` is not used. Not written when none, so old pivots
    /// keep their bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<TimeValue>,
}

impl PivotValue {
    /// "Sum of Balance", "W.Avg of Rate by Balance", "Closing balance of Balance".
    pub fn label(&self) -> String {
        if let Some(t) = &self.time {
            return t.heading(&self.field, self.weight_col.as_deref().map(str::trim).filter(|w| !w.is_empty()), false);
        }
        match (&self.agg, self.weight_col.as_deref().map(str::trim).filter(|w| !w.is_empty())) {
            (PivotAgg::WeightedAvg, Some(w)) => format!("W.Avg of {} by {}", self.field, w),
            // R11: a formula measure is headed by its name
            (PivotAgg::Formula, _) => self.field.clone(),
            (a, _) => format!("{} of {}", a.label(), self.field),
        }
    }
}

/// A filter of a pivot table: only rows whose field is one of `values` are used; `None` is a blank value.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct PivotFilter {
    pub field: String,
    #[serde(default)]
    pub values: Vec<Option<String>>,
}

/// "Show values as" of a pivot table.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PivotShowAs {
    #[default]
    NoCalculation,
    PctOfRowTotal,
    PctOfColumnTotal,
    PctOfGrandTotal,
}

impl PivotShowAs {
    pub fn all() -> &'static [PivotShowAs] {
        &[PivotShowAs::NoCalculation, PivotShowAs::PctOfRowTotal, PivotShowAs::PctOfColumnTotal, PivotShowAs::PctOfGrandTotal]
    }

    pub fn label(&self) -> &'static str {
        match self {
            PivotShowAs::NoCalculation => "No calculation",
            PivotShowAs::PctOfRowTotal => "% of row total",
            PivotShowAs::PctOfColumnTotal => "% of column total",
            PivotShowAs::PctOfGrandTotal => "% of grand total",
        }
    }
}

/// The scale a pivot's value columns are shown in. The numbers stay in BDT; this sets each value
/// column's display format (so the global scale is not applied a second time).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PivotScale {
    /// As set in the View menu.
    #[default]
    Global,
    Plain,
    Thousand,
    Lakh,
    Million,
    Crore,
    Billion,
}

impl PivotScale {
    pub fn all() -> &'static [PivotScale] {
        &[PivotScale::Global, PivotScale::Plain, PivotScale::Thousand, PivotScale::Lakh, PivotScale::Million, PivotScale::Crore, PivotScale::Billion]
    }

    pub fn label(&self) -> &'static str {
        match self {
            PivotScale::Global => "As in View",
            PivotScale::Plain => "Plain",
            PivotScale::Thousand => "Thousand",
            PivotScale::Lakh => "Lakh",
            PivotScale::Million => "Million",
            PivotScale::Crore => "Crore",
            PivotScale::Billion => "Billion",
        }
    }

    /// The column format that shows this scale; `None` follows the global setting.
    pub fn format_type(&self) -> Option<MetricFormatType> {
        match self {
            PivotScale::Global => None,
            PivotScale::Plain => Some(MetricFormatType::StandardCommas),
            PivotScale::Thousand => Some(MetricFormatType::BdtThousand),
            PivotScale::Lakh => Some(MetricFormatType::BdtLakh),
            PivotScale::Million => Some(MetricFormatType::BdtMillion),
            PivotScale::Crore => Some(MetricFormatType::BdtCrore),
            PivotScale::Billion => Some(MetricFormatType::BdtBillion),
        }
    }
}

/// "Sort by value": the rows are ordered by the row total of one value field instead of by their labels.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PivotSortByValue {
    /// Index into the pivot's value fields.
    pub value_index: usize,
    /// Highest first.
    #[serde(default)]
    pub descending: bool,
}

/// How a pivot is shown (Phase 9 P2). The pivot step's result is the flat table in both; this only chooses how the screen, the Excel
/// export and the PDF export draw it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PivotLayout {
    /// One column for each Rows field, subtotals (when ticked) on rows of their own: the layout of every pivot made before Phase 9.
    #[default]
    SideBySide,
    /// Excel's Compact form: all Rows fields in one "Row Labels" column, each parent row carrying its subtotal, children indented.
    Nested {
        /// An empty line after each top-level group.
        #[serde(default)]
        blank_line_after_group: bool,
    },
}

impl PivotLayout {
    pub fn is_default(&self) -> bool {
        *self == PivotLayout::SideBySide
    }

    pub fn is_nested(&self) -> bool {
        matches!(self, PivotLayout::Nested { .. })
    }

    pub fn label(&self) -> &'static str {
        match self {
            PivotLayout::SideBySide => "Side by side",
            PivotLayout::Nested { .. } => "Nested (Excel style)",
        }
    }

    /// "Blank line after each group" (false for Side by side).
    pub fn blank_line(&self) -> bool {
        matches!(self, PivotLayout::Nested { blank_line_after_group: true })
    }
}

/// Everything a pivot table is made of (the step `PivotTable`, the builder dialog and the engine share it).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct PivotSpec {
    #[serde(default)]
    pub rows: Vec<String>,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub values: Vec<PivotValue>,
    #[serde(default)]
    pub filters: Vec<PivotFilter>,
    #[serde(default = "default_true")]
    pub row_totals: bool,
    #[serde(default = "default_true")]
    pub column_totals: bool,
    #[serde(default)]
    pub subtotals: bool,
    #[serde(default)]
    pub show_as: PivotShowAs,
    #[serde(default)]
    pub scale: PivotScale,
    #[serde(default)]
    pub sort_by_value: Option<PivotSortByValue>,
    /// The order of the labels of a Rows or Columns field other than Natural (Phase 6 U3).
    #[serde(default)]
    pub field_orders: Vec<PivotFieldOrder>,
    /// Date parts used as fields ("Open Date · Month", Phase 8 W2): added as columns before grouping.
    #[serde(default)]
    pub date_fields: Vec<crate::dates::DateFieldRef>,
    /// Lookup columns used as fields ("Branch master · Region", Phase 9 M1): joined on the worker before grouping, never added to the tab.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model_fields: Vec<crate::model::ModelFieldRef>,
    /// How the pivot is shown (Phase 9 P2). Side by side is not written, so pivots made before keep their bytes.
    #[serde(default, skip_serializing_if = "PivotLayout::is_default")]
    pub layout: PivotLayout,
    /// The data tab the pivot was made on, by its project key (Phase 9 M3): its date link gives the time aggregations their dates and
    /// its column tags give the stock warning. Empty (not written) outside a project and on every pivot made before M3.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub data_tab: String,
}

impl PivotSpec {
    /// True when a value is a time aggregation.
    pub fn has_time_values(&self) -> bool {
        self.values.iter().any(|v| v.time.is_some())
    }

    /// True when the field is in Rows, Columns, Filters or Values.
    pub fn uses_field(&self, name: &str) -> bool {
        self.labels_with(name) || self.values.iter().any(|v| v.field == name || v.weight_col.as_deref() == Some(name))
    }

    /// True when the field labels the pivot (Rows, Columns or Filters), where a lookup field is text.
    pub fn labels_with(&self, name: &str) -> bool {
        self.rows.iter().chain(self.columns.iter()).any(|f| f == name) || self.filters.iter().any(|f| f.field == name)
    }
}

/// The order chosen for one Rows or Columns field of a pivot (Phase 6 U3).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct PivotFieldOrder {
    #[serde(default)]
    pub field: String,
    #[serde(default)]
    pub order: crate::sort_lists::SortOrder,
}

#[cfg(feature = "banking")]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FtpPoint {
    pub tenor_days: i64,
    pub ftp_rate: f64,
}

#[cfg(feature = "banking")]
impl Default for FtpPoint {
    fn default() -> Self {
        Self {
            tenor_days: 30,
            ftp_rate: 8.5,
        }
    }
}

/// How a tenor between two curve points gets its FTP rate.
#[cfg(feature = "banking")]
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FtpInterpolation {
    /// Straight line on days between the two surrounding points (flat outside the curve).
    #[default]
    Linear,
    /// The rate of the next tenor point at or above the deal's tenor (Phase 1 behaviour).
    NextPointUp,
}

#[cfg(feature = "banking")]
impl FtpInterpolation {
    pub fn label(&self) -> &'static str {
        match self {
            FtpInterpolation::Linear => "Linear between tenor points",
            FtpInterpolation::NextPointUp => "Next tenor point up (step)",
        }
    }
}

/// Hygiene audit: status codes that mean "active" by default.
#[cfg(feature = "banking")]
pub fn default_active_statuses() -> Vec<String> {
    ["ACT", "ACTIVE", "A", "OPEN"].iter().map(|s| s.to_string()).collect()
}

/// Hygiene audit: rates above this (percent) are outliers by default.
#[cfg(feature = "banking")]
pub fn default_rate_max_pct() -> f64 {
    25.0
}

/// Which yield curve an FTP step uses (Phase 4 V4).
#[cfg(feature = "banking")]
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
pub enum FtpCurveMode {
    /// The points typed in the step (its `curve`): what every step saved before Phase 4 does.
    #[default]
    Inline,
    /// The curve of the store dated on or before `date` (YYYY-MM-DD), for every deal.
    FixedDate { date: String },
    /// For each deal, the latest curve of the store dated on or before its open date. A deal opened
    /// before the earliest curve is an error, unless `use_earliest_for_older`: then the earliest
    /// curve is used and `FTP_Note` says so.
    OriginationDate {
        #[serde(default)]
        use_earliest_for_older: bool,
    },
}

#[cfg(feature = "banking")]
pub fn default_bd_ftp_curve() -> Vec<FtpPoint> {
    vec![
        FtpPoint { tenor_days: 1, ftp_rate: 8.00 },
        FtpPoint { tenor_days: 7, ftp_rate: 8.25 },
        FtpPoint { tenor_days: 30, ftp_rate: 8.75 },
        FtpPoint { tenor_days: 91, ftp_rate: 9.50 },
        FtpPoint { tenor_days: 182, ftp_rate: 10.10 },
        FtpPoint { tenor_days: 364, ftp_rate: 10.65 },
        FtpPoint { tenor_days: 730, ftp_rate: 11.20 },
        FtpPoint { tenor_days: 1825, ftp_rate: 11.75 },
    ]
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SqlJoinKind {
    Left,
    Inner,
    Full,
    Anti,
    Semi,
}

macro_rules! define_transform_step {
    (
        $(
            $(#[doc = $doc:literal])*
            $(#[cfg($cfg_meta:meta)])?
            $variant:ident {
                $(
                    $(#[doc = $fdoc:literal])*
                    $(#[serde($($serde_arg:tt)*)])?
                    $field:ident : $fty:ty
                ),* $(,)?
            }
        ),* $(,)?
    ) => {
        /// Serializable transformation step stored in a Tab's Applied Steps and in recipe files
        #[derive(Clone, Debug)]
        pub enum TransformStep {
            $(
                $(#[doc = $doc])*
                $(#[cfg($cfg_meta)])?
                $variant {
                    $(
                        $(#[doc = $fdoc])*
                        $field: $fty,
                    )*
                },
            )*
            /// A step saved by another edition (e.g. a banking step opened in Pivotry).
            /// Preserved untouched on save so round-tripping never silently drops steps.
            Unavailable {
                kind: String,
                raw: serde_json::Value,
            },
        }

        #[derive(Deserialize)]
        enum KnownTransformStep {
            $(
                $(#[cfg($cfg_meta)])?
                $variant {
                    $(
                        $(#[serde($($serde_arg)*)])?
                        $field: $fty,
                    )*
                },
            )*
        }

        impl From<KnownTransformStep> for TransformStep {
            fn from(k: KnownTransformStep) -> Self {
                match k {
                    $(
                        $(#[cfg($cfg_meta)])?
                        KnownTransformStep::$variant { $($field),* } => TransformStep::$variant { $($field),* },
                    )*
                }
            }
        }

        #[derive(Serialize)]
        enum KnownTransformStepRef<'a> {
            $(
                $(#[cfg($cfg_meta)])?
                $variant {
                    $(
                        $(#[serde($($serde_arg)*)])?
                        $field: &'a $fty,
                    )*
                },
            )*
        }

        const KNOWN_STEP_VARIANTS: &[&str] = &[
            $(
                $(#[cfg($cfg_meta)])?
                stringify!($variant),
            )*
        ];

        impl Serialize for TransformStep {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                match self {
                    TransformStep::Unavailable { raw, .. } => raw.serialize(serializer),
                    $(
                        $(#[cfg($cfg_meta)])?
                        TransformStep::$variant { $($field),* } => {
                            KnownTransformStepRef::$variant { $($field),* }.serialize(serializer)
                        }
                    )*
                }
            }
        }

        impl<'de> Deserialize<'de> for TransformStep {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let val = serde_json::Value::deserialize(deserializer)?;
                let unknown_kind = match &val {
                    serde_json::Value::Object(map) if map.len() == 1 => {
                        let k = map.keys().next().unwrap();
                        (!KNOWN_STEP_VARIANTS.contains(&k.as_str())).then(|| k.clone())
                    }
                    serde_json::Value::String(s) if !KNOWN_STEP_VARIANTS.contains(&s.as_str()) => {
                        Some(s.clone())
                    }
                    _ => None,
                };
                if let Some(kind) = unknown_kind {
                    return Ok(TransformStep::Unavailable { kind, raw: val });
                }
                KnownTransformStep::deserialize(val)
                    .map(Into::into)
                    .map_err(serde::de::Error::custom)
            }
        }
    };
}

define_transform_step! {
    SelectAndReorderColumns {
        cols: Vec<String>,
    },
    RenameColumn {
        old_name: String,
        new_name: String,
    },
    /// Text columns read as numbers (Float64) with the rules of a Float64 schema column: the
    /// pre-export warning offers it ("Set to Number").
    ConvertToNumber {
        columns: Vec<String>,
    },
    FilterRows {
        column: String,
        operator: FilterOp,
        value: String,
        keep_matching: bool,
    },
    /// A step that is turned off: it stays in the list and in macros but changes nothing (T4).
    Skipped {
        step: Box<TransformStep>,
    },
    /// Sort by several columns, blanks always last, ties keep their earlier order (T2).
    SortRows {
        #[serde(default)]
        levels: Vec<SortLevel>,
    },
    /// Several conditions joined by And / Or (T1). Rows whose test is unknown (a null compared
    /// with a value) do not match: "Keep matching" drops them, "Delete matching" keeps them.
    FilterGroup {
        #[serde(default)]
        conditions: Vec<FilterCondition>,
        #[serde(default)]
        join: GroupJoin,
        #[serde(default = "default_true")]
        keep_matching: bool,
    },
    ConditionalColumn {
        new_col: String,
        rules: Vec<CondRule>,
        fallback: String,
        output_as_float: bool,
        /// The result when a column a rule looks at is blank on either side.
        #[serde(default)]
        blank_result: BlankRule,
    },
    MathFormula {
        new_col: String,
        left_col: String,
        op: MathOp,
        right_is_col: bool,
        right_val_or_col: String,
    },
    NormalizeEntity {
        source_col: String,
        new_col: String,
    },
    /// Replaces every run of line breaks (\r\n, \n or \r) inside the text values of the chosen
    /// columns (all text columns when none are listed) with one space and trims the ends of the
    /// values that had one. With `trim_all` the ends of every text value are trimmed of spaces,
    /// as the old Schema & Ingestion check box did. Never applied automatically.
    CleanLineBreaks {
        #[serde(default)]
        columns: Vec<String>,
        /// "Trim spaces on all text values": on for the step the Schema & Ingestion box makes,
        /// off from the Transform menu.
        #[serde(default)]
        trim_all: bool,
    },
    #[cfg(feature = "banking")]
    MaturityBucket {
        mat_col: String,
        cutoff_date: String,
        bucket_def: CustomBucketDef,
        null_as_sight: bool,
        new_col: String,
    },
    /// Puts a rate column into labelled bands ("09. 8%–9%"), like the maturity bucketer.
    #[cfg(feature = "banking")]
    RateBand {
        rate_col: String,
        band_def: RateBandDef,
        new_col: String,
    },
    #[cfg(feature = "banking")]
    RateShockSim {
        bal_col: String,
        rate_col: String,
        mat_col: String,
        cutoff_date: String,
        shock_bps: f64,
        /// Asset/liability side column; None = old macro, treated as asset (flagged in output)
        #[serde(default)]
        side_col: Option<String>,
        /// The date a floating rate reprices (V5): the effective repricing date is the earlier of
        /// this and the maturity. `None`: the maturity (every step saved before Phase 4).
        #[serde(default)]
        reprice_col: Option<String>,
        /// A file in `portable_data/betas` (without `.json`) with the pass-through % of each
        /// product; products that are not in it pass through 100%.
        #[serde(default)]
        beta_file: Option<String>,
        /// The column with the product codes the beta file is read against.
        #[serde(default)]
        product_col: Option<String>,
        /// The shocked rate never goes below this (percent); the rate change is cut to fit.
        #[serde(default)]
        floor_pct: Option<f64>,
    },
    #[cfg(feature = "banking")]
    FtpCurveMap {
        opndat_col: String,
        matdat_col: String,
        bal_col: String,
        rate_col: String,
        curve: Vec<FtpPoint>,
        is_liability: bool,
        /// How rates between curve points are read. Required in the file: a missing value is refused, never guessed.
        interpolation: FtpInterpolation,
        /// Which curve: the points typed in the step (`curve`; every step saved before Phase 4), the
        /// curve of the store on a fixed date, or each deal's own curve by its open date (V4).
        #[serde(default)]
        curve_mode: FtpCurveMode,
        /// The currency of the curves a step that reads the store uses (default BDT); curves of
        /// other currencies are skipped with a note.
        #[serde(default = "default_ftp_currency")]
        currency: String,
    },
    #[cfg(feature = "banking")]
    BankingHygieneAudit {
        opndat_col: String,
        matdat_col: String,
        clsdat_col: String,
        acstat_col: String,
        bal_col: String,
        rate_col: String,
        actnum_col: String,
        cutoff_date: String,
        only_exceptions: bool,
        /// Status codes that mean "active", matched trimmed and case-insensitive.
        #[serde(default = "default_active_statuses")]
        active_statuses: Vec<String>,
        /// Rates outside [rate_min_pct, rate_max_pct] are flagged as outliers.
        #[serde(default)]
        rate_min_pct: f64,
        #[serde(default = "default_rate_max_pct")]
        rate_max_pct: f64,
    },
    #[cfg(feature = "banking")]
    DurationAnalysis {
        bal_col: String,
        rate_col: String,
        mat_col: String,
        cutoff_date: String,
        compounding_freq: usize,
        shock_bps: f64,
        default_sight_years: f64,
        /// Asset/liability side column; None = old macro, treated as asset (flagged in output)
        #[serde(default)]
        side_col: Option<String>,
    },
    #[cfg(feature = "banking")]
    LoanClassificationProvision {
        bal_col: String,
        cl_status_col: String,
        segment_col: Option<String>,
        suspense_col: Option<String>,
        security_col: Option<String>,
        /// YYYY-MM-DD; empty = today (flagged in a Cutoff_Assumed column)
        #[serde(default)]
        cutoff_date: String,
        /// Collateral type column; DEPOSIT_LIEN etc. skip the 15% BFP floor
        #[serde(default)]
        collateral_type_col: Option<String>,
    },
    #[cfg(feature = "banking")]
    LoanLimitUtilization {
        limit_col: String,
        bal_col: String,
        ccf_pct: f64,
    },
    /// IFRS 9 staging and expected credit loss (Phase 5 R7, BRPD Circular 06/2026): adds `Stage`,
    /// `Stage_Reason`, `EAD`, `ECL`, `ECL_Rule_File` and `ECL_Params_File`.
    #[cfg(feature = "banking")]
    IfrsEcl {
        #[serde(default)]
        segment_col: Option<String>,
        #[serde(default)]
        fixed_segment: String,
        #[serde(default)]
        drawn_col: String,
        #[serde(default)]
        undrawn_col: Option<String>,
        /// The effective interest rate, in percent.
        #[serde(default)]
        eir_col: String,
        #[serde(default)]
        maturity_col: String,
        #[serde(default)]
        dpd_col: Option<String>,
        #[serde(default)]
        grade_col: Option<String>,
        /// Classified grades (SS, DF, B/L) are Stage 3.
        #[serde(default)]
        classified_stage3: bool,
        #[serde(default)]
        forborne_col: Option<String>,
        #[serde(default)]
        sicr_unassessed_col: Option<String>,
        #[serde(default)]
        rating_orig_col: Option<String>,
        #[serde(default)]
        rating_now_col: Option<String>,
        #[serde(default)]
        prev_stage_col: Option<String>,
        #[serde(default)]
        days_performing_col: Option<String>,
        /// YYYY-MM-DD.
        #[serde(default)]
        cutoff_date: String,
    },
    /// Loan classification from the overdue period (Phase 5 R4, BRPD Circular 15/2024): adds
    /// `Overdue_Months`, `CL_Objective`, `CL_Final` and `CL_Rule_File`.
    #[cfg(feature = "banking")]
    ClassifyOverdue {
        /// The loan category column (codes go through `loan_category_map.json`); empty = `fixed_category` for every row.
        #[serde(default)]
        category_col: Option<String>,
        #[serde(default)]
        fixed_category: String,
        /// The overdue-since date column, or the days-past-due column (one of the two).
        #[serde(default)]
        since_col: Option<String>,
        #[serde(default)]
        dpd_col: Option<String>,
        /// The optional subjective/override grade column.
        #[serde(default)]
        override_col: Option<String>,
        /// The optional overdue amount column: a row with an amount above 0 and a blank overdue date stops the run.
        #[serde(default)]
        overdue_amount_col: Option<String>,
        /// YYYY-MM-DD.
        #[serde(default)]
        cutoff_date: String,
    },
    GroupByPivot {
        group_cols: Vec<String>,
        pivot_col: Option<String>,
        aggs: Vec<AggSpec>,
        sort_by_col: Option<String>,
        top_n: Option<usize>,
    },
    /// The pivot builder's table (Phase 4 V1): Rows, Columns, Values and Filters, with totals.
    /// `GroupByPivot` steps from older macros stay as they were.
    PivotTable {
        #[serde(default)]
        rows: Vec<String>,
        #[serde(default)]
        columns: Vec<String>,
        #[serde(default)]
        values: Vec<PivotValue>,
        #[serde(default)]
        filters: Vec<PivotFilter>,
        #[serde(default = "default_true")]
        row_totals: bool,
        #[serde(default = "default_true")]
        column_totals: bool,
        #[serde(default)]
        subtotals: bool,
        #[serde(default)]
        show_as: PivotShowAs,
        #[serde(default)]
        scale: PivotScale,
        #[serde(default)]
        sort_by_value: Option<PivotSortByValue>,
        #[serde(default)]
        field_orders: Vec<PivotFieldOrder>,
        /// Date parts used as fields (Phase 8 W2).
        #[serde(default)]
        date_fields: Vec<crate::dates::DateFieldRef>,
        /// Lookup columns used as fields (Phase 9 M1).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        model_fields: Vec<crate::model::ModelFieldRef>,
        /// How the pivot is shown (Phase 9 P2); the table the step gives is the same.
        #[serde(default, skip_serializing_if = "PivotLayout::is_default")]
        layout: PivotLayout,
        /// The data tab the pivot was made on, by project key (Phase 9 M3); see `PivotSpec.data_tab`.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        data_tab: String,
    },
    /// `tables` (v6 G2): the model tables the query reads by name, with their columns when it was saved (`linked_tables`).
    SqlQuery { query: String, tables: Vec<crate::linked_tables::StepTable> },
    /// v6 P2: a Python script run on the table with the Python pack, in a separate process. The table is `df`; the result
    /// is what the script hands to `pivotry.output(...)`, or `df` when it calls nothing. `tables` as for `SqlQuery`.
    PythonScript { script: String, tables: Vec<crate::linked_tables::StepTable> },
    /// Split date (Phase 8 W1): adds one column per date part ("Open Date Year", "Open Date Month" …) from a
    /// Date or Datetime column, with the calendar the step was made with (a later change in View ▸ Calendar…
    /// does not change it). A blank date gives blank parts.
    SplitDate {
        #[serde(default)]
        column: String,
        #[serde(default)]
        parts: Vec<crate::dates::DatePart>,
        #[serde(default)]
        calendar: crate::dates::CalendarSettings,
        /// The start of the new names; empty = the column's name.
        #[serde(default)]
        prefix: String,
    },
    /// v6 D1: one number column rounded in place (Round, Round up, Round down; 0 to 6 places): see `crate::round`.
    RoundColumn { column: String, mode: crate::round::RoundMode, places: u8 },
    ChangeCase { columns: Vec<String>, case: crate::text_steps::TextCase },
    TrimText { columns: Vec<String> },
    FormulaColumn { new_col: String, formula: String },
    CheckTotal { column: String, expected: f64, tolerance: f64 },
}

/// The saved names of the step kinds a person can make (all but `Unavailable`), for the v6 D1 ribbon test.
pub fn step_kind_names() -> &'static [&'static str] { KNOWN_STEP_VARIANTS }

impl TransformStep {
    /// A filter step as conditions, for the chip bar and the editor: a `FilterGroup`, or an old
    /// single `FilterRows` shown as a one-condition group. `None` for every other step.
    /// The step with a "turned off" wrapper removed.
    pub fn inner(&self) -> &TransformStep {
        match self {
            TransformStep::Skipped { step } => step.inner(),
            other => other,
        }
    }

    /// A named measure was renamed (Phase 9 M5 follow-up): the pivot values that use it follow. True when something changed.
    pub fn rename_measure(&mut self, old: &str, new: &str) -> bool {
        match self {
            TransformStep::Skipped { step } => step.rename_measure(old, new),
            TransformStep::PivotTable { values, .. } => {
                let mut changed = false;
                for v in values.iter_mut().filter(|v| v.field == old && v.time.is_some_and(|t| t.agg == TimeAgg::Measure)) {
                    v.field = new.to_string();
                    changed = true;
                }
                changed
            }
            _ => false,
        }
    }

    /// True for a step that is turned off.
    pub fn is_skipped(&self) -> bool {
        matches!(self, TransformStep::Skipped { .. })
    }

    /// True for a step saved by another edition (or a `Skipped` wrapper around one).
    pub fn is_unavailable(&self) -> bool {
        matches!(self.inner(), TransformStep::Unavailable { .. })
    }

    /// True for a filter that is turned on (rows are removed by it, so the control total is
    /// expected to differ from the source's).
    pub fn is_active_filter(&self) -> bool {
        matches!(self, TransformStep::FilterRows { .. } | TransformStep::FilterGroup { .. })
    }

    /// The name of the kind of step ("Filter", "Sort", "Calc column"), for the timeline.
    pub fn title(&self) -> &'static str {
        match self.inner() {
            TransformStep::SelectAndReorderColumns { .. } => "Columns",
            TransformStep::RenameColumn { .. } => "Rename",
            TransformStep::ConvertToNumber { .. } => "Set to Number",
            TransformStep::FilterRows { .. } | TransformStep::FilterGroup { .. } => "Filter",
            TransformStep::SortRows { .. } => "Sort",
            TransformStep::ConditionalColumn { .. } => "Conditional column",
            TransformStep::MathFormula { .. } => "Calc column",
            TransformStep::NormalizeEntity { .. } => "Normalise names",
            TransformStep::CleanLineBreaks { .. } => "Clean line breaks",
            #[cfg(feature = "banking")]
            TransformStep::MaturityBucket { .. } => "Maturity buckets",
            #[cfg(feature = "banking")]
            TransformStep::RateBand { .. } => "Rate profile",
            #[cfg(feature = "banking")]
            TransformStep::RateShockSim { .. } => "Rate shock",
            #[cfg(feature = "banking")]
            TransformStep::FtpCurveMap { .. } => "FTP",
            #[cfg(feature = "banking")]
            TransformStep::BankingHygieneAudit { .. } => "Hygiene audit",
            #[cfg(feature = "banking")]
            TransformStep::DurationAnalysis { .. } => "Duration / \u{394}EVE",
            #[cfg(feature = "banking")]
            TransformStep::LoanClassificationProvision { .. } => "Provision",
            #[cfg(feature = "banking")]
            TransformStep::LoanLimitUtilization { .. } => "Limits",
            #[cfg(feature = "banking")]
            TransformStep::ClassifyOverdue { .. } => "Classify by overdue",
            #[cfg(feature = "banking")]
            TransformStep::IfrsEcl { .. } => "IFRS 9 ECL",
            TransformStep::GroupByPivot { .. } | TransformStep::PivotTable { .. } => "Pivot",
            TransformStep::SqlQuery { .. } => "SQL",
            TransformStep::PythonScript { .. } => "Python",
            TransformStep::SplitDate { .. } => "Split date",
            TransformStep::RoundColumn { mode, .. } => mode.label(),
            s @ (TransformStep::ChangeCase { .. } | TransformStep::TrimText { .. } | TransformStep::FormulaColumn { .. } | TransformStep::CheckTotal { .. }) => crate::text_steps::kind_label(s),
            TransformStep::Unavailable { .. } => "Unavailable step",
            TransformStep::Skipped { .. } => "Off",
        }
    }

    /// The sort levels of a `SortRows` step.
    pub fn sort_levels(&self) -> Option<&[SortLevel]> {
        match self {
            TransformStep::SortRows { levels } => Some(levels),
            _ => None,
        }
    }

    pub fn as_filter_group(&self) -> Option<(Vec<FilterCondition>, GroupJoin, bool)> {
        match self {
            TransformStep::FilterGroup { conditions, join, keep_matching } => {
                Some((conditions.clone(), *join, *keep_matching))
            }
            TransformStep::FilterRows { column, operator, value, keep_matching } => Some((
                vec![FilterCondition {
                    column: column.clone(),
                    op: CondOp::from_filter_op(*operator),
                    value: value.clone(),
                    value2: String::new(),
                    ..Default::default()
                }],
                GroupJoin::And,
                *keep_matching,
            )),
            _ => None,
        }
    }

    pub fn short_label(&self) -> String {
        match self {
            TransformStep::SelectAndReorderColumns { cols } => format!("Select/Order {} Cols", cols.len()),
            TransformStep::RenameColumn { old_name, new_name } => format!("Rename {} -> {}", old_name, new_name),
            TransformStep::RoundColumn { column, mode, places } => crate::round::step_label(column, *mode, *places),
            s @ (TransformStep::ChangeCase { .. } | TransformStep::TrimText { .. } | TransformStep::FormulaColumn { .. } | TransformStep::CheckTotal { .. }) => crate::text_steps::short_label(s),
            TransformStep::ConvertToNumber { columns } => {
                format!("Set to Number: {}", columns.join(", "))
            }
            TransformStep::Skipped { step } => format!("Off: {}", step.short_label()),
            TransformStep::SortRows { levels } => {
                let parts: Vec<String> = levels
                    .iter()
                    .map(|l| format!("{} {}", l.column, if l.descending { "\u{2193}" } else { "\u{2191}" }))
                    .collect();
                format!("Sort: {}", parts.join(", "))
            }
            TransformStep::FilterGroup { conditions, join, keep_matching } => {
                let mode = if *keep_matching { "Keep" } else { "Delete" };
                let parts: Vec<String> = conditions.iter().map(|c| c.describe()).collect();
                format!("{}: {}", mode, parts.join(&format!(" {} ", join.label())))
            }
            TransformStep::FilterRows {
                column,
                operator,
                value,
                keep_matching,
            } => {
                let mode = if *keep_matching { "Keep" } else { "Delete" };
                format!("{}: {} {:?} '{}'", mode, column, operator, value)
            }
            TransformStep::ConditionalColumn { new_col, .. } => {
                format!("+Cond Col: {}", new_col)
            }
            TransformStep::MathFormula {
                new_col,
                left_col,
                op,
                right_val_or_col,
                ..
            } => format!(
                "+Math: {} = {} {} {}",
                new_col,
                left_col,
                op.symbol(),
                right_val_or_col
            ),
            TransformStep::NormalizeEntity { new_col, .. } => {
                format!("+Normalize Entity: {}", new_col)
            }
            TransformStep::CleanLineBreaks { columns, trim_all } => {
                let trim = if *trim_all { ", trim spaces on all values" } else { "" };
                if columns.is_empty() {
                    format!("Clean line breaks (all text columns{})", trim)
                } else {
                    format!("Clean line breaks ({}{})", columns.join(", "), trim)
                }
            }
            #[cfg(feature = "banking")]
            TransformStep::MaturityBucket {
                new_col,
                bucket_def,
                ..
            } => {
                format!("+Bucket ({}): {}", bucket_def.name, new_col)
            }
            #[cfg(feature = "banking")]
            TransformStep::RateBand { new_col, band_def, .. } => {
                format!("+Rate profile ({}): {}", band_def.name, new_col)
            }
            #[cfg(feature = "banking")]
            TransformStep::RateShockSim { shock_bps, .. } => {
                format!("+ΔNII Shock ({:+.0} bps)", shock_bps)
            }
            #[cfg(feature = "banking")]
            TransformStep::FtpCurveMap { .. } => "+FTP Yield Curve Spread".to_string(),
            #[cfg(feature = "banking")]
            TransformStep::BankingHygieneAudit {
                only_exceptions, ..
            } => {
                if *only_exceptions {
                    "Audit Exceptions Only".to_string()
                } else {
                    "+Banking Hygiene Flags".to_string()
                }
            }
            #[cfg(feature = "banking")]
            TransformStep::DurationAnalysis { shock_bps, .. } => {
                format!("+Duration & ΔEVE ({:+.0} bps)", shock_bps)
            }
            #[cfg(feature = "banking")]
            TransformStep::LoanClassificationProvision { .. } => {
                "+BB CL Provision & BFP".to_string()
            }
            #[cfg(feature = "banking")]
            TransformStep::LoanLimitUtilization { .. } => {
                "+Limit Util & Undrawn CCF".to_string()
            }
            #[cfg(feature = "banking")]
            TransformStep::IfrsEcl { cutoff_date, .. } => {
                format!("+IFRS 9 ECL (cutoff {})", cutoff_date.trim())
            }
            #[cfg(feature = "banking")]
            TransformStep::ClassifyOverdue { cutoff_date, .. } => {
                format!("+Classify by overdue (cutoff {})", cutoff_date.trim())
            }
            TransformStep::GroupByPivot { group_cols, .. } => {
                format!("Group/Pivot by {:?}", group_cols)
            }
            TransformStep::PivotTable { rows, columns, values, .. } => {
                let mut t = format!("Pivot: {}", values.iter().map(|v| v.label()).collect::<Vec<_>>().join(", "));
                if !rows.is_empty() {
                    t.push_str(&format!(" by {}", rows.join(" / ")));
                }
                if !columns.is_empty() {
                    t.push_str(&format!(" across {}", columns.join(" / ")));
                }
                t
            }
            TransformStep::SqlQuery { tables, .. } => format!("SQL Query Transform{}", crate::linked_tables::summary(tables)),
            TransformStep::PythonScript { script, tables } => format!("Python script: {}{}", crate::python::runner::first_line(script), crate::linked_tables::summary(tables)),
            TransformStep::SplitDate { column, parts, .. } => {
                format!("Split date: {} \u{2192} {} column{}", column, parts.len(), if parts.len() == 1 { "" } else { "s" })
            }
            TransformStep::Unavailable { kind, .. } => {
                format!("Unavailable step (needs the Banking add-on): {}", kind)
            }
        }
    }

    /// A one-part Split date that makes a date field's part a column of the field's name ("Open Date · Month"):
    /// how the value lists of a date field are read (W2).
    pub fn date_field_step(f: &crate::dates::DateFieldRef) -> TransformStep {
        let label = f.part.label();
        let prefix = f.name.strip_suffix(label).map(|p| p.trim_end().to_string()).unwrap_or_else(|| f.name.clone());
        TransformStep::SplitDate { column: f.column.clone(), parts: vec![f.part], calendar: f.calendar, prefix }
    }

    /// The names of the columns a Split date step adds, in its part order: "<prefix> <Part>" (the prefix
    /// defaults to the column's name). Empty for any other step.
    pub fn split_date_names(&self) -> Vec<(crate::dates::DatePart, String)> {
        match self {
            TransformStep::SplitDate { column, parts, prefix, .. } => {
                let p = if prefix.trim().is_empty() { column.trim() } else { prefix.trim() };
                parts.iter().map(|part| (*part, format!("{} {}", p, part.label()))).collect()
            }
            _ => Vec::new(),
        }
    }
}

impl TransformStep {
    /// This step is a pivot table (the Report view lists a tab with one).
    pub fn is_pivot(&self) -> bool {
        matches!(self.inner(), TransformStep::PivotTable { .. })
    }

    /// The pivot table settings of a `PivotTable` step.
    pub fn as_pivot_spec(&self) -> Option<PivotSpec> {
        match self.inner() {
            TransformStep::PivotTable { rows, columns, values, filters, row_totals, column_totals, subtotals, show_as, scale, sort_by_value, field_orders, date_fields, model_fields, layout, data_tab } => Some(PivotSpec {
                rows: rows.clone(),
                columns: columns.clone(),
                values: values.clone(),
                filters: filters.clone(),
                row_totals: *row_totals,
                column_totals: *column_totals,
                subtotals: *subtotals,
                show_as: *show_as,
                scale: *scale,
                sort_by_value: *sort_by_value,
                field_orders: field_orders.clone(),
                date_fields: date_fields.clone(),
                model_fields: model_fields.clone(),
                layout: *layout,
                data_tab: data_tab.clone(),
            }),
            _ => None,
        }
    }

    /// A `PivotTable` step from settings.
    pub fn from_pivot_spec(spec: PivotSpec) -> TransformStep {
        TransformStep::PivotTable {
            rows: spec.rows,
            columns: spec.columns,
            values: spec.values,
            filters: spec.filters,
            row_totals: spec.row_totals,
            column_totals: spec.column_totals,
            subtotals: spec.subtotals,
            show_as: spec.show_as,
            scale: spec.scale,
            sort_by_value: spec.sort_by_value,
            field_orders: spec.field_orders,
            date_fields: spec.date_fields,
            model_fields: spec.model_fields,
            layout: spec.layout,
            data_tab: spec.data_tab,
        }
    }
}

impl TabSource {
    /// The name a column has in the file when the schema renamed it (Phase 6 U1): the Column
    /// inspector says "From file: <name>". `None` when the column keeps its name or is not a
    /// column of a file (a result of a tool, a join).
    pub fn file_name_of(&self, final_name: &str) -> Option<String> {
        let from = |c: &IngestionConfig| c.columns.iter().find(|c| c.final_name() == final_name && c.name != final_name).map(|c| c.name.clone());
        match self {
            TabSource::SingleFile { config, .. } => from(config),
            TabSource::VerticalStack { files, .. } => files.iter().find_map(|(_, _, c)| from(c)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum TabSource {
    SingleFile {
        path: PathBuf,
        is_parquet: bool,
        config: IngestionConfig,
    },
    VerticalStack {
        files: Vec<(PathBuf, bool, IngestionConfig)>,
        include_source_col: bool,
    },
    JoinedTabs {
        left_source: Box<TabSource>,
        left_steps: Vec<TransformStep>,
        right_source: Box<TabSource>,
        right_steps: Vec<TransformStep>,
        join_kind: SqlJoinKind,
        join_keys: Vec<String>,
        right_cols_to_keep: Vec<String>,
        /// Keep the first right-side row per key instead of failing on duplicated keys.
        /// (TabSource is not serialised, so there is no serde attribute to add.)
        keep_first_duplicate_right: bool,
    },
    PeriodReconcile {
        prev_source: Box<TabSource>,
        prev_steps: Vec<TransformStep>,
        curr_source: Box<TabSource>,
        curr_steps: Vec<TransformStep>,
        key_col: String,
        bal_col: String,
        rate_col: Option<String>,
        cl_status_col: Option<String>,
    },
    /// The repricing-gap summary of a rate shock (Phase 4 V5): the tab's rows (its source and
    /// steps) put into repricing buckets, with the ΔNII of the shock in `spec`.
    #[cfg(feature = "banking")]
    RepricingGap {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        spec: crate::banking::RateShockSpec,
    },
    /// The liquidity gap ladder (Phase 4 V3): inflows and outflows of the chosen tabs by maturity bucket.
    #[cfg(feature = "banking")]
    GapLadder {
        inputs: Vec<GapTabInput>,
        preset: CustomBucketDef,
        cutoff_date: String,
        null_as_sight: bool,
        /// The limits read from `portable_data/gap_limits` when the tab was built.
        limits: Option<crate::banking::GapLimitsFile>,
        /// The behaviour profile applied (Phase 5 R2); `None` gives the Phase 4 ladder.
        behaviour: Option<crate::banking::GapBehaviour>,
    },
    /// The IRRBB cash-flow ladder (Phase 5 R1): the dated cash flows of the chosen tabs in the 19
    /// buckets of the Bangladesh Bank guideline, by currency.
    #[cfg(feature = "banking")]
    IrrbbLadder {
        inputs: Vec<CfTabInput>,
        cutoff_date: String,
        mode: crate::cashflow::CashFlowMode,
        scenario: crate::cashflow::Scenario,
        /// The behaviour profile used (its file name and content when the tab was built).
        behaviour: Option<(String, crate::behaviour::BehaviourFile)>,
        /// "Treat blank maturity as O/N".
        blank_maturity_on: bool,
    },
    /// The IFRS 9 summary (Phase 5 R7): ECL, regulatory provision, higher of and shortfall by grade
    /// group and by stage, from a tab that has the "IFRS 9 ECL" step's columns.
    #[cfg(feature = "banking")]
    EclSummary {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        spec: crate::ecl::EclSummarySpec,
    },
    /// The CL-1 summary (Phase 5 R5): the loans of a tab by loan category and grade group.
    #[cfg(feature = "banking")]
    Cl1Summary {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        spec: crate::cl1::Cl1Spec,
        /// The template when the tab was built (the tab and its Excel layout follow it).
        template: Box<crate::cl1::Cl1Template>,
    },
    /// LCR and NSFR from the GL balances of a tab (Phase 5 R6).
    #[cfg(feature = "banking")]
    Liquidity {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        spec: crate::liquidity::LiqSpec,
        /// The map as read when the tab was built, and its file name.
        map: Box<crate::liquidity::LiqMap>,
        map_file: String,
        view: LiquidityView,
    },
    /// The six-scenario IRRBB run (Phase 5 R3): `view` says which of its two tables this tab shows.
    #[cfg(feature = "banking")]
    Irrbb {
        inputs: Vec<CfTabInput>,
        spec: Box<crate::irrbb::IrrbbSpec>,
        view: IrrbbView,
    },
    /// The Mudaraba profit distribution of the Islamic window (Phase 6 P5): the deposit tab's rows
    /// (its source and steps), shared by the parameters of `portable_data/islamic`.
    #[cfg(feature = "banking")]
    MudarabaPool {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        spec: crate::islamic::MudarabaSpec,
    },
    /// The data-quality scorecard (Phase 6 P4): the rules run over the tab's rows (its source and steps).
    DqScorecard {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        rules: Box<crate::dq::DqRuleSet>,
        view: DqView,
    },
    /// Month-on-month variance (Phase 6 P3): the balances of two months by key, the interest
    /// effects, and the commentary; `view` says which of the two tables this tab shows.
    MomVariance {
        prev_source: Box<TabSource>,
        prev_steps: Vec<TransformStep>,
        curr_source: Box<TabSource>,
        curr_steps: Vec<TransformStep>,
        spec: crate::mom::MomSpec,
        view: MomView,
    },
    /// Top movers (Phase 13): for each month of the tab's data, the lines whose balance moved most against the month before.
    TopMovers {
        source: Box<TabSource>,
        steps: Vec<TransformStep>,
        spec: crate::movers::MoversSpec,
    },
    /// The CL migration matrix of two months (Phase 4 V2).
    #[cfg(feature = "banking")]
    ClMigration {
        prev_source: Box<TabSource>,
        prev_steps: Vec<TransformStep>,
        curr_source: Box<TabSource>,
        curr_steps: Vec<TransformStep>,
        spec: crate::banking::ClMigrationSpec,
    },
    /// A tab of a project that could not be opened (Phase 8 W4): no rows, nothing to export. The reason is
    /// shown in the main area; the project keeps the tab's recipe, so saving the project again does not lose it.
    Unavailable { reason: String },
    /// The model's Calendar (Phase 9 M2): one row per day from 1 January of `first_year` to 31 December of `last_year`, made from
    /// the model's settings. It has no file; the project keeps this recipe, not the rows.
    Calendar { settings: crate::dates::CalendarSettings, first_year: i32, last_year: i32 },
}

/// Which table of the data-quality run a tab shows.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DqView {
    /// The scorecard: a row per rule and the overall score.
    #[default]
    Scorecard,
    /// Every failing row of rule number `n` (counting from 0).
    Failing(usize),
}

/// Which table of the month-on-month run a tab shows.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum MomView {
    /// "MoM variance": a row per key with the changes and the interest effects.
    #[default]
    Variance,
    /// "MoM commentary": one sentence per row.
    Commentary,
    /// "MoM bridge" (Phase 11): prior interest, volume, mix, rate, current interest (or the balance bridge when there is no rate).
    Bridge,
}

/// Which table of the LCR / NSFR run a tab shows.
#[cfg(feature = "banking")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum LiquidityView {
    /// "LCR/NSFR lines": the line detail (code, label, amount, factor, weighted).
    #[default]
    Lines,
    /// "LCR/NSFR summary": HQLA, net cash outflows, ASF, RSF, the two ratios and their flags.
    Summary,
}

/// Which table of the six-scenario run a tab shows.
#[cfg(feature = "banking")]
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
pub enum IrrbbView {
    /// "IRRBB results": the scenarios, their EVE change, loss and ΔNII.
    #[default]
    Results,
    /// "IRRBB cash flows": the cash-flow ladder with the base present values.
    CashFlows,
}

/// A tab that feeds the IRRBB cash-flow tools: where its rows come from and what its columns mean.
#[cfg(feature = "banking")]
#[derive(Clone, Debug)]
pub struct CfTabInput {
    pub source: TabSource,
    pub steps: Vec<TransformStep>,
    pub spec: crate::cashflow::CfInputSpec,
}

/// A tab that feeds the liquidity gap ladder: where its rows come from and how they count.
#[cfg(feature = "banking")]
#[derive(Clone, Debug)]
pub struct GapTabInput {
    pub source: TabSource,
    pub steps: Vec<TransformStep>,
    pub spec: crate::banking::GapInputSpec,
}

#[derive(Clone)]
pub struct TabState {
    /// Stable identity of the tab (survives closing other tabs); background results use it.
    pub id: u64,
    pub title: String,
    pub source: TabSource,
    pub steps: Vec<TransformStep>,
    pub col_formats: HashMap<String, ColumnFormatSpec>,
    pub total_rows: usize,
    pub control_col: Option<String>,
    pub control_sum: Option<f64>,
    pub baseline_control_sum: Option<f64>,
    pub viewport_offset: usize,
    /// Row offset of `cached_slice` (differs from `viewport_offset` while a new page is loading).
    pub slice_offset: usize,
    pub viewport_limit: usize,
    pub cached_slice: DataFrame,
    pub sql_scratchpad: String,
    /// Values of the tab's source that could not be converted to their column type.
    pub parse_failures: Vec<ParseFailure>,
    /// For a joined tab: rows and control sum against the left table, and dropped duplicates.
    pub join_status: Option<JoinStatus>,
    /// What the status bar shows for rows and control sum (None = "—", with the reason).
    pub totals: ControlTotals,
    /// CSV sources: rows read against the file's data lines (status-bar warning when short).
    pub row_check: Option<RowCountCheck>,
    /// The summary choices the user made per column (saved with the tab and in macros).
    pub summary: HashMap<String, SummarySpec>,
    /// The computed summary of the whole result (empty until the background job finishes).
    pub summary_cells: Vec<crate::summary::SummaryCell>,
    /// Steps that cannot run against the columns they would see (T4).
    pub issues: Vec<crate::engine::StepIssue>,
    /// How many steps the table runs: all of them, or those before the first broken one.
    pub exec_steps: usize,
    /// Undo / redo of changes to the steps, control column, summary choices and column formats.
    pub history: crate::change::UndoStack<crate::steps_edit::TabSnapshot>,
    /// Rows after each step: index 0 is the source, index i is after step i. `None` = not counted yet.
    pub step_counts: Vec<Option<usize>>,
    /// Key of each entry of `step_counts`: the source identity plus the steps up to it
    /// (see `steps_edit::count_keys`).
    pub step_hashes: Vec<u64>,
    /// Statistics of the column the inspector shows (computed on the worker).
    pub column_stats: Option<crate::column_stats::ColumnStats>,
    /// The page could not be read: the reason. The table keeps the last page, dimmed and marked
    /// "Out of date", until a page is read again.
    pub page_error: Option<String>,
    /// The summary row could not be computed: the reason (the band shows "—" with it on hover).
    pub summary_error: Option<String>,
    /// Original source path for imported files (e.g. `.xlsx`, `.json`, `.html`) snapshotted to a temp Parquet.
    pub import_source_path: Option<PathBuf>,
    /// Worksheet name for `.xlsx` imports (so the tab can be refreshed from the same sheet).
    pub import_sheet_name: Option<String>,
}

/// What kind of line the row-count details list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineIssue {
    /// A record whose quoted value holds a line break, so it takes several physical lines.
    QuotedLineBreak,
    /// A record with another number of fields than the header has.
    WrongFieldCount,
}

/// One entry of the row-count details: where it starts in the file and what it looks like.
#[derive(Clone, Debug, PartialEq)]
pub struct LineDetail {
    /// 1-based number of the physical line the record starts on.
    pub line: usize,
    pub issue: LineIssue,
    /// Physical lines the record takes.
    pub span: usize,
    pub fields: usize,
    pub expected_fields: usize,
    /// The first 80 characters of that line.
    pub text: String,
}

/// How many entries the details list.
pub const ROW_DETAILS_LIMIT: usize = 20;

/// Rows read from a CSV against its non-empty lines (minus the header and title lines), and, when
/// fewer rows were read than there are lines, why.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowCountCheck {
    pub nonempty_lines: usize,
    pub skip_rows: usize,
    pub parsed_rows: usize,
    /// Records with a line break inside quotes.
    pub multiline_records: usize,
    /// The non-empty lines those records take beyond their first.
    pub explained_lines: usize,
    /// Records with the wrong number of fields.
    pub malformed_records: usize,
    /// The first `ROW_DETAILS_LIMIT` of both kinds, in file order.
    pub details: Vec<LineDetail>,
}

impl RowCountCheck {
    /// True when every line missing from the row count is the continuation of a record with a line
    /// break inside quotes, and no record has the wrong number of fields: the file is fine.
    pub fn is_explained(&self) -> bool {
        let missing = self.data_lines().saturating_sub(self.parsed_rows);
        self.parsed_rows > 0 && missing > 0 && self.malformed_records == 0 && self.explained_lines == missing
    }

    /// The text for the status bar: the quiet explanation (grey) or the short warning; `None` when
    /// the counts agree.
    pub fn status_text(&self) -> Option<String> {
        if self.is_explained() {
            return Some(format!(
                "{} rows from {} lines: {} records contain line breaks inside quotes",
                format_with_commas(self.parsed_rows as f64, 0),
                format_with_commas(self.data_lines() as f64, 0),
                format_with_commas(self.multiline_records as f64, 0)
            ));
        }
        self.warning().map(|_| {
            format!(
                "\u{26A0} Rows read {} vs file data lines {}",
                format_with_commas(self.parsed_rows as f64, 0),
                format_with_commas(self.data_lines() as f64, 0)
            )
        })
    }

    /// Non-empty lines minus the header line and the title lines above it.
    pub fn data_lines(&self) -> usize {
        self.nonempty_lines.saturating_sub(1 + self.skip_rows)
    }

    /// A warning when fewer rows were read than the file has data lines, or none at all from a
    /// non-empty file. Not an error: quoted values may legitimately span lines.
    pub fn warning(&self) -> Option<String> {
        if self.nonempty_lines > 0 && self.parsed_rows == 0 {
            return Some(format!(
                "0 rows read from a file with {} non-empty lines ({} data lines). Check the separator, title lines and encoding.",
                format_with_commas(self.nonempty_lines as f64, 0),
                format_with_commas(self.data_lines() as f64, 0)
            ));
        }
        if self.parsed_rows < self.data_lines() {
            return Some(format!(
                "Read {} rows but the file has {} data lines ({} non-empty lines − 1 header − {} title lines). Check for unclosed quotes or broken lines.",
                format_with_commas(self.parsed_rows as f64, 0),
                format_with_commas(self.data_lines() as f64, 0),
                format_with_commas(self.nonempty_lines as f64, 0),
                format_with_commas(self.skip_rows as f64, 0)
            ));
        }
        None
    }
}

/// Rows and control sum for the status bar. `None` is shown as "—"; `note` says why.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ControlTotals {
    pub rows: Option<usize>,
    pub sum: Option<f64>,
    pub note: Option<String>,
}

/// Rows and control sum of a join next to the left table's, for the status bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JoinStatus {
    pub left_rows: usize,
    pub left_sum: Option<f64>,
    pub rows: usize,
    pub sum: Option<f64>,
    /// Key combinations that appeared more than once on the right side ("Keep first row per key").
    pub duplicate_keys: usize,
    /// Right-side rows dropped by "Keep first row per key".
    pub dropped_rows: usize,
}

impl JoinStatus {
    pub fn summary(&self) -> String {
        let fmt_sum = |s: Option<f64>| match s {
            Some(v) => format!("{:.2} Cr", v / 10_000_000.0),
            None => "—".to_string(),
        };
        let mut out = format!(
            "Join: {} rows (left {}), control {} (left {})",
            format_with_commas(self.rows as f64, 0),
            format_with_commas(self.left_rows as f64, 0),
            fmt_sum(self.sum),
            fmt_sum(self.left_sum)
        );
        if self.duplicate_keys > 0 {
            out.push_str(&format!(
                " ⚠ kept first row for {} duplicated right key(s), {} right row(s) dropped",
                format_with_commas(self.duplicate_keys as f64, 0),
                format_with_commas(self.dropped_rows as f64, 0)
            ));
        }
        out
    }
}

impl TabState {
    /// A tab of a project that could not be opened (Phase 8 W4): no rows, the reason in the main area.
    pub fn unavailable(id: u64, title: String, reason: String, steps: Vec<TransformStep>) -> TabState {
        let n = steps.len();
        TabState {
            id,
            title,
            source: TabSource::Unavailable { reason },
            steps,
            col_formats: HashMap::new(),
            total_rows: 0,
            control_col: None,
            control_sum: None,
            baseline_control_sum: None,
            viewport_offset: 0,
            slice_offset: 0,
            viewport_limit: 100,
            cached_slice: DataFrame::empty(),
            sql_scratchpad: "SELECT * FROM self LIMIT 100".to_string(),
            parse_failures: Vec::new(),
            join_status: None,
            totals: Default::default(),
            row_check: None,
            summary: Default::default(),
            summary_cells: Vec::new(),
            issues: Vec::new(),
            exec_steps: n,
            history: Default::default(),
            step_counts: Vec::new(),
            step_hashes: Vec::new(),
            column_stats: None,
            page_error: None,
            summary_error: None,
            import_source_path: None,
            import_sheet_name: None,
        }
    }

    /// True when the pipeline has a filter step that is turned on.
    pub fn has_active_filter(&self) -> bool {
        self.steps.iter().any(|s| s.is_active_filter())
    }

    /// A column is an ID (kept as text) when one whole token is an ID word and no token is a
    /// money, rate or date word. "Account_Balance" is a balance, "Customer_ID" is an ID.
    pub fn is_likely_id_column(col_name: &str) -> bool {
        const ID_TOKENS: &[&str] = &[
            "brancd", "branch", "actnum", "account", "acct", "glcode", "gl", "code", "cif", "id",
            "tin", "nid", "phone", "mobile", "routing",
        ];
        const VALUE_TOKENS: &[&str] = &[
            "bal", "balance", "amt", "amount", "outstanding", "limit", "sum", "total", "rate",
            "int", "interest", "prov", "provision", "value", "val", "date", "dt", "maturity",
            "profit",
        ];
        let tokens = column_name_tokens(col_name);
        tokens.iter().any(|t| ID_TOKENS.contains(&t.as_str()))
            && !tokens.iter().any(|t| VALUE_TOKENS.contains(&t.as_str()))
    }

    pub fn available_columns(&self) -> Vec<String> {
        self.cached_slice
            .get_columns()
            .iter()
            .map(|c| c.name().to_string())
            .collect()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MacroRecipe {
    pub name: String,
    pub description: String,
    pub created_at: String,
    pub enforce_balance_control: bool,
    pub control_column: Option<String>,
    pub optional_ingestion_schema: Option<IngestionConfig>,
    pub steps: Vec<TransformStep>,
    /// The tab's summary choices per column (columns left out use their default).
    pub summary: HashMap<String, SummarySpec>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitExportFormat {
    Parquet,
    Csv,
    Xlsx,
}

impl SplitExportFormat {
    pub fn label(&self) -> &'static str {
        match self {
            SplitExportFormat::Parquet => "Parquet Files (.parquet)",
            SplitExportFormat::Csv => "CSV Files (.csv)",
            SplitExportFormat::Xlsx => "Excel Workbooks (.xlsx)",
        }
    }
}

/// How a cell of a result table is shaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    None,
    /// A limit is breached (the liquidity gap ladder).
    Breach,
    /// To a better grade.
    Upgrade,
    /// To a worse grade.
    Downgrade,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_step_round_trips_losslessly() {
        let json = serde_json::json!({
            "FutureBankingStep": {
                "balance_col": "Balance",
                "shock_bps": 200,
                "nested": { "flag": true, "items": [1, "a"] }
            }
        });
        let step: TransformStep = serde_json::from_value(json.clone()).expect("unknown tag deserializes as Unavailable");
        assert!(step.is_unavailable());
        assert!(!step.is_skipped());
        match &step {
            TransformStep::Unavailable { kind, raw } => {
                assert_eq!(kind, "FutureBankingStep");
                assert_eq!(raw, &json);
            }
            other => panic!("expected Unavailable, got {:?}", other),
        }
        let reserialized = serde_json::to_value(&step).expect("Unavailable serializes");
        assert_eq!(reserialized, json);
    }

    #[test]
    fn skipped_unavailable_step_round_trips_losslessly() {
        let json = serde_json::json!({
            "Skipped": {
                "step": {
                    "FutureBankingStep": {
                        "balance_col": "Balance",
                        "shock_bps": 200
                    }
                }
            }
        });
        let step: TransformStep = serde_json::from_value(json.clone()).expect("Skipped(Unavailable) deserializes");
        assert!(step.is_skipped());
        assert!(step.is_unavailable());
        let reserialized = serde_json::to_value(&step).expect("Skipped(Unavailable) serializes");
        assert_eq!(reserialized, json);
    }

    #[test]
    fn malformed_known_step_still_fails_loudly() {
        let json = serde_json::json!({
            "RenameColumn": {
                "old_name": 123
            }
        });
        let res: Result<TransformStep, _> = serde_json::from_value(json);
        assert!(res.is_err(), "malformed known step should fail deserialization");
    }
}
