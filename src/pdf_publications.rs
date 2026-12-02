//! OB2p — Recipe-driven PDF Publication Importer, Vintage Series Store & Cross-Checks.
//!
//! Designed around complex statistical publications (starting with Bangladesh Bank
//! monthly reports) where heuristic "auto-find tables" would silently produce wrong
//! numbers. Every table is extracted via a versioned JSON recipe (`PdfTableRecipe`):
//! - If an anchor is missing or the column layout changed, import is **refused**
//!   with `PdfImportError::LayoutChanged` (never guessed).
//! - Missing tokens (`---`, `NA`, `N A`, `..`) become `None`, never `0.0`.
//! - Output is tidy long-format (`indicator`, `breakdown`, `period`, `value`,
//!   `unit`, `status`, `publication`, `issue`, `page`), ready for charts, pivots,
//!   and the `VintageStore` (which tracks provisional `P` -> revised `R` -> `final`
//!   revisions across monthly issues) plus explicit reconciliation checks.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{bail, Context, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};

/// A single positioned text box extracted from a text-based PDF page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfTextBox {
    /// 1-based page number.
    pub page: usize,
    /// Horizontal position in points (left = 0).
    pub x: f64,
    /// Vertical position in points (PDF bottom-up coordinates; higher = closer to top).
    pub y: f64,
    /// Text content of the box.
    pub text: String,
}

/// Column boundary in points (PDF x-coordinate range `[x_min, x_max)`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnBand {
    pub name: String,
    pub x_min: f64,
    pub x_max: f64,
}

/// How subtotal / total rows should be handled during extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SubtotalHandling {
    /// Keep subtotal/total rows and mark `is_subtotal = true`.
    #[default]
    Tag,
    /// Drop subtotal/total rows from the tidy series output.
    Drop,
}

/// Row-level transformation rules applied by a recipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct RowRules {
    /// Pair a value line with an immediately following bracketed percent-change line
    /// (e.g. `(+12.4%)` or `(3.8%)`), emitting a companion `*_pct_change` observation.
    #[serde(default)]
    pub pair_percent_line: bool,
    /// Carry a fiscal-year header line (e.g. `2024-25P`, `2024-25`) down to
    /// subsequent monthly/breakdown rows until the next FY header.
    #[serde(default)]
    pub carry_fiscal_year_down: bool,
    /// Tag or drop rows whose label matches `subtotal_keywords`.
    #[serde(default)]
    pub subtotal_handling: SubtotalHandling,
    /// Case-insensitive prefixes/tokens identifying subtotal/total rows.
    #[serde(default = "default_subtotal_keywords")]
    pub subtotal_keywords: Vec<String>,
    /// Stitch a table continued onto the immediately following page (`page + 1`).
    #[serde(default)]
    pub stitch_next_page: bool,
    /// Dictionary mapping inconsistent source labels to canonical names
    /// (e.g. `"Barisal" -> "Barishal"`, `"Sept" -> "September"`).
    #[serde(default)]
    pub label_map: BTreeMap<String, String>,
    /// Split trailing `P` (Provisional) or `R` (Revised) markers off period/value
    /// strings into the `status` column (`"P"`, `"R"`, or `"final"`).
    #[serde(default = "default_true")]
    pub split_status_markers: bool,
    /// Strings treated explicitly as missing (`None`), never `0.0`.
    #[serde(default = "default_missing_tokens")]
    pub missing_tokens: Vec<String>,
}

fn default_true() -> bool {
    true
}

fn default_subtotal_keywords() -> Vec<String> {
    vec![
        "total".into(),
        "sub-total".into(),
        "subtotal".into(),
        "grand total".into(),
    ]
}

fn default_missing_tokens() -> Vec<String> {
    vec![
        "---".into(),
        "--".into(),
        "-".into(),
        "NA".into(),
        "N A".into(),
        "N/A".into(),
        "..".into(),
        "...".into(),
        "".into(),
    ]
}

/// A saved, data-driven recipe describing how to extract one table from a publication.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfTableRecipe {
    pub id: String,
    pub publication: String,
    pub table_name: String,
    /// Unit stated on the table (e.g. `"BDT crore"`, `"million USD"`).
    pub unit: String,
    /// Required anchor substrings that MUST appear on the target page.
    /// If any anchor is missing, extraction fails loudly with `LayoutChanged`.
    pub anchors: Vec<String>,
    /// Expected column bands (first column is the row label / breakdown;
    /// remaining columns are value periods or indicators).
    pub columns: Vec<ColumnBand>,
    /// Vertical tolerance (points) used to group text boxes onto the same row.
    #[serde(default = "default_row_tolerance")]
    pub row_tolerance: f64,
    /// Optional Y-bounds `[y_min, y_max]` restricting the table region on the page.
    #[serde(default)]
    pub y_bounds: Option<(f64, f64)>,
    /// Indicator name used when columns represent periods; if empty, column names
    /// are used as indicators and the row label is used as period/breakdown.
    #[serde(default)]
    pub default_indicator: String,
    /// Minimum number of populated value columns expected on data rows.
    /// If fewer columns are populated across the entire table, layout is considered changed.
    #[serde(default = "default_min_value_cols")]
    pub min_populated_value_cols: usize,
    #[serde(default)]
    pub rules: RowRules,
}

fn default_row_tolerance() -> f64 {
    4.5
}

fn default_min_value_cols() -> usize {
    1
}

/// One tidy long-format observation extracted from a PDF publication.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TidyObservation {
    pub indicator: String,
    pub breakdown: String,
    pub period: String,
    pub value: Option<f64>,
    pub unit: String,
    /// `"P"` (provisional), `"R"` (revised), or `"final"`.
    pub status: String,
    pub publication: String,
    pub issue: String,
    pub page: usize,
    pub is_subtotal: bool,
}

/// Outcome of running a recipe on one PDF issue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeRunResult {
    pub recipe_id: String,
    pub publication: String,
    pub issue: String,
    pub matched_pages: Vec<usize>,
    pub observations: Vec<TidyObservation>,
}

/// Load a `PdfTableRecipe` from a JSON file on disk.
pub fn load_recipe(path: &Path) -> Result<PdfTableRecipe> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read PDF recipe {}", path.display()))?;
    serde_json::from_str(&raw)
        .with_context(|| format!("failed to parse PDF recipe JSON {}", path.display()))
}

/// Load all `.json` recipes in a directory (sorted by filename).
pub fn load_recipe_pack(dir: &Path) -> Result<Vec<PdfTableRecipe>> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .with_context(|| format!("failed to read recipe directory {}", dir.display()))?
        .filter_map(|e| e.ok().map(|de| de.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
        .collect();
    paths.sort();
    paths.iter().map(|p| load_recipe(p)).collect()
}

/// Pure-Rust text-layer extractor for uncompressed PDF content streams.
///
/// Parses PDF `stream ... endstream` content blocks for `BT ... ET` text objects,
/// tracking `Tm` / `Td` / `TD` / `T*` positioning and extracting literal `(...)`
/// strings from `Tj` and `TJ` operators. Each content stream containing text
/// operators is assigned a 1-based page index in document order.
pub fn extract_pdf_text_boxes(pdf_bytes: &[u8]) -> Result<Vec<PdfTextBox>> {
    if !pdf_bytes.starts_with(b"%PDF-") {
        bail!("Input does not start with %PDF- header");
    }
    let text = String::from_utf8_lossy(pdf_bytes);
    let mut boxes = Vec::new();
    let mut page_num = 0usize;
    let mut cursor = 0usize;

    while let Some(s_rel) = text[cursor..].find("stream") {
        let s_idx = cursor + s_rel + "stream".len();
        let after_s = &text[s_idx..];
        let body_start_rel = if after_s.starts_with("\r\n") {
            2
        } else if after_s.starts_with('\n') {
            1
        } else {
            cursor = s_idx;
            continue;
        };
        let body_start = s_idx + body_start_rel;
        let Some(e_rel) = text[body_start..].find("endstream") else {
            break;
        };
        let body = &text[body_start..body_start + e_rel];
        cursor = body_start + e_rel + "endstream".len();

        if !body.contains("BT") || !(body.contains("Tj") || body.contains("TJ")) {
            continue;
        }
        page_num += 1;
        parse_content_stream_text(body, page_num, &mut boxes);
    }

    if boxes.is_empty() {
        bail!("No text boxes found in PDF text layer (scanned or unsupported stream encoding)");
    }
    Ok(boxes)
}

fn parse_content_stream_text(stream: &str, page: usize, out: &mut Vec<PdfTextBox>) {
    let mut in_bt = false;
    let mut cur_x = 0.0_f64;
    let mut cur_y = 0.0_f64;
    let mut leading = 12.0_f64;

    for raw_line in stream.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line == "BT" || line.starts_with("BT ") {
            in_bt = true;
            cur_x = 0.0;
            cur_y = 0.0;
        }
        if !in_bt {
            continue;
        }
        if line == "ET" || line.ends_with(" ET") {
            in_bt = false;
            continue;
        }

        // Handle text matrix: a b c d e f Tm
        if let Some(prefix) = line.strip_suffix(" Tm") {
            let nums: Vec<f64> = prefix
                .split_whitespace()
                .filter_map(|t| t.parse::<f64>().ok())
                .collect();
            if nums.len() >= 6 {
                cur_x = nums[nums.len() - 2];
                cur_y = nums[nums.len() - 1];
            }
            continue;
        }
        // Handle leading: tl TL
        if let Some(prefix) = line.strip_suffix(" TL") {
            if let Some(v) = prefix.split_whitespace().last().and_then(|t| t.parse::<f64>().ok()) {
                leading = v;
            }
            continue;
        }
        // Handle relative move: tx ty Td / TD
        if let Some(prefix) = line.strip_suffix(" Td").or_else(|| line.strip_suffix(" TD")) {
            let nums: Vec<f64> = prefix
                .split_whitespace()
                .filter_map(|t| t.parse::<f64>().ok())
                .collect();
            if nums.len() >= 2 {
                cur_x += nums[nums.len() - 2];
                cur_y += nums[nums.len() - 1];
                if line.ends_with(" TD") {
                    leading = -nums[nums.len() - 1];
                }
            }
            continue;
        }
        if line == "T*" {
            cur_y -= leading;
            continue;
        }
        // Extract literal strings from Tj or TJ operators.
        if line.ends_with(" Tj") || line.ends_with(" TJ") || line.contains(") Tj") || line.contains("] TJ") {
            let extracted = extract_pdf_literal_strings(line);
            let trimmed = extracted.trim();
            if !trimmed.is_empty() {
                out.push(PdfTextBox {
                    page,
                    x: cur_x,
                    y: cur_y,
                    text: trimmed.to_string(),
                });
            }
        }
    }
}

fn extract_pdf_literal_strings(s: &str) -> String {
    let mut out = String::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'(' {
            i += 1;
            let mut depth = 1usize;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    match bytes[i] {
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        other => out.push(other as char),
                    }
                } else if bytes[i] == b'(' {
                    depth += 1;
                    out.push('(');
                } else if bytes[i] == b')' {
                    depth -= 1;
                    if depth > 0 {
                        out.push(')');
                    }
                } else {
                    out.push(bytes[i] as char);
                }
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out
}

/// Split a trailing `P` (Provisional) or `R` (Revised) marker from a token.
pub fn split_status_marker(raw: &str) -> (String, String) {
    let t = raw.trim();
    if t.len() >= 2 {
        let last = t.as_bytes()[t.len() - 1];
        let prev = t.as_bytes()[t.len() - 2];
        if (last == b'P' || last == b'R') && (prev.is_ascii_digit() || prev == b' ' || prev == b')') {
            let base = t[..t.len() - 1].trim().to_string();
            return (base, (last as char).to_string());
        }
    }
    (t.to_string(), "final".to_string())
}

/// Normalize a label using the recipe's dictionary (exact match or token-level).
fn normalize_label(raw: &str, map: &BTreeMap<String, String>) -> String {
    let trimmed = raw.trim();
    if let Some(mapped) = map.get(trimmed) {
        return mapped.clone();
    }
    let mut out = trimmed.to_string();
    for (k, v) in map {
        if out.contains(k.as_str()) && k != v {
            out = out.replace(k.as_str(), v.as_str());
        }
    }
    out
}

/// Parse a numeric cell value, returning `Ok(None)` for explicit missing tokens
/// (`---`, `NA`, `N A`, etc.) and `Err` on unreadable garbage (fail loudly!).
fn parse_cell_value(raw: &str, missing_tokens: &[String]) -> Result<(Option<f64>, Option<String>)> {
    let trimmed = raw.trim();
    if missing_tokens.iter().any(|m| m.eq_ignore_ascii_case(trimmed)) {
        return Ok((None, None));
    }
    let (cleaned, status) = split_status_marker(trimmed);
    let status_opt = if status == "final" { None } else { Some(status) };
    let no_commas = cleaned.replace(',', "").replace(' ', "");
    if missing_tokens.iter().any(|m| m.eq_ignore_ascii_case(&no_commas)) {
        return Ok((None, status_opt));
    }
    // Support bracketed percentages like (+12.4%) or (-3.2%) or (3.8%)
    let inner = no_commas
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(&no_commas);
    let num_str = inner.strip_suffix('%').unwrap_or(inner);
    let val = num_str
        .parse::<f64>()
        .with_context(|| format!("unreadable numeric value in PDF table cell: {:?}", raw))?;
    Ok((Some(val), status_opt))
}

fn is_bracketed_percent_row(cells: &[Option<String>]) -> bool {
    let non_empty: Vec<&str> = cells
        .iter()
        .skip(1)
        .filter_map(|c| c.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if non_empty.is_empty() {
        return false;
    }
    non_empty
        .iter()
        .all(|s| s.starts_with('(') && s.ends_with(')') && s.contains('%'))
}

fn looks_like_fiscal_year_header(label: &str) -> bool {
    let (base, _) = split_status_marker(label);
    let parts: Vec<&str> = base.split('-').collect();
    parts.len() == 2
        && parts[0].len() == 4
        && parts[0].chars().all(|c| c.is_ascii_digit())
        && (parts[1].len() == 2 || parts[1].len() == 4)
        && parts[1].chars().all(|c| c.is_ascii_digit())
}

/// Run a `PdfTableRecipe` against positioned text boxes from a PDF issue.
///
/// Fails loudly with an error mentioning `"Layout changed"` if:
/// - No page contains all required `anchors`.
/// - Fewer than `min_populated_value_cols` value columns match the recipe's column bands.
pub fn run_recipe(
    recipe: &PdfTableRecipe,
    boxes: &[PdfTextBox],
    issue: &str,
) -> Result<RecipeRunResult> {
    if recipe.columns.len() < 2 {
        bail!("Recipe '{}' must define at least 2 columns (label + >=1 value column)", recipe.id);
    }

    // Group text boxes by page.
    let mut by_page: BTreeMap<usize, Vec<&PdfTextBox>> = BTreeMap::new();
    for b in boxes {
        by_page.entry(b.page).or_default().push(b);
    }

    // Find the first page matching ALL required anchors.
    let anchor_page = by_page.iter().find_map(|(&pg, page_boxes)| {
        let joined: String = page_boxes
            .iter()
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let all_found = recipe
            .anchors
            .iter()
            .all(|a| joined.to_lowercase().contains(&a.to_lowercase()));
        if all_found { Some(pg) } else { None }
    });

    let Some(start_page) = anchor_page else {
        bail!(
            "Layout changed for recipe '{}': required anchors {:?} were not found on any page",
            recipe.id,
            recipe.anchors
        );
    };

    let mut matched_pages = vec![start_page];
    if recipe.rules.stitch_next_page && by_page.contains_key(&(start_page + 1)) {
        matched_pages.push(start_page + 1);
    }

    let mut observations = Vec::new();
    let mut populated_value_cols = vec![false; recipe.columns.len()];
    let mut current_fy: Option<(String, String)> = None;
    let mut last_row_label: Option<String> = None;

    for &pg in &matched_pages {
        let page_boxes = &by_page[&pg];
        // Filter by optional y_bounds.
        let mut filtered: Vec<&PdfTextBox> = page_boxes
            .iter()
            .copied()
            .filter(|b| {
                if let Some((y_min, y_max)) = recipe.y_bounds {
                    b.y >= y_min && b.y <= y_max
                } else {
                    true
                }
            })
            .collect();
        // Sort top-to-bottom (higher y first in PDF coordinates), then left-to-right.
        filtered.sort_by(|a, b| {
            b.y.partial_cmp(&a.y)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
        });

        // Cluster boxes into horizontal rows using `row_tolerance`.
        let mut rows: Vec<Vec<&PdfTextBox>> = Vec::new();
        for b in filtered {
            if let Some(last_row) = rows.last_mut() {
                if (last_row[0].y - b.y).abs() <= recipe.row_tolerance {
                    last_row.push(b);
                    continue;
                }
            }
            rows.push(vec![b]);
        }

        for row in rows {
            let mut cells: Vec<Option<String>> = vec![None; recipe.columns.len()];
            for b in &row {
                for (ci, col) in recipe.columns.iter().enumerate() {
                    if b.x >= col.x_min && b.x < col.x_max {
                        match &mut cells[ci] {
                            Some(existing) => {
                                existing.push(' ');
                                existing.push_str(b.text.trim());
                            }
                            None => cells[ci] = Some(b.text.trim().to_string()),
                        }
                        break;
                    }
                }
            }

            let raw_label = cells[0].as_deref().unwrap_or("").trim();
            let has_values = cells.iter().skip(1).any(|c| c.is_some());

            // Skip header / title rows that match anchors or column headers.
            if recipe.anchors.iter().any(|a| raw_label.eq_ignore_ascii_case(a))
                || recipe.columns[0].name.eq_ignore_ascii_case(raw_label)
            {
                continue;
            }

            // Fiscal-year carry-down header line (e.g. "2024-25P" with no values).
            if recipe.rules.carry_fiscal_year_down
                && !raw_label.is_empty()
                && !has_values
                && looks_like_fiscal_year_header(raw_label)
            {
                let (fy_clean, fy_status) = if recipe.rules.split_status_markers {
                    split_status_marker(raw_label)
                } else {
                    (raw_label.to_string(), "final".to_string())
                };
                let fy_norm = normalize_label(&fy_clean, &recipe.rules.label_map);
                current_fy = Some((fy_norm, fy_status));
                continue;
            }

            // Bracketed percent-change line paired with previous value row.
            if recipe.rules.pair_percent_line
                && raw_label.is_empty()
                && is_bracketed_percent_row(&cells)
            {
                if let Some(prev_label) = &last_row_label {
                    for ci in 1..recipe.columns.len() {
                        if let Some(cell_txt) = &cells[ci] {
                            let (val, st_opt) =
                                parse_cell_value(cell_txt, &recipe.rules.missing_tokens)?;
                            populated_value_cols[ci] = true;
                            let col_name = &recipe.columns[ci].name;
                            let (period_clean, col_status) = if recipe.rules.split_status_markers {
                                split_status_marker(col_name)
                            } else {
                                (col_name.clone(), "final".to_string())
                            };
                            observations.push(TidyObservation {
                                indicator: format!("{prev_label} (% change)"),
                                breakdown: prev_label.clone(),
                                period: normalize_label(&period_clean, &recipe.rules.label_map),
                                value: val,
                                unit: "%".to_string(),
                                status: st_opt.unwrap_or(col_status),
                                publication: recipe.publication.clone(),
                                issue: issue.to_string(),
                                page: pg,
                                is_subtotal: false,
                            });
                        }
                    }
                }
                continue;
            }

            if raw_label.is_empty() || !has_values {
                continue;
            }

            let (label_clean, label_status) = if recipe.rules.split_status_markers {
                split_status_marker(raw_label)
            } else {
                (raw_label.to_string(), "final".to_string())
            };
            let norm_label = normalize_label(&label_clean, &recipe.rules.label_map);

            let is_subtotal = recipe
                .rules
                .subtotal_keywords
                .iter()
                .any(|kw| norm_label.to_lowercase().contains(&kw.to_lowercase()));
            if is_subtotal && recipe.rules.subtotal_handling == SubtotalHandling::Drop {
                continue;
            }

            last_row_label = Some(norm_label.clone());

            for ci in 1..recipe.columns.len() {
                let Some(cell_txt) = &cells[ci] else {
                    continue;
                };
                // Skip repeated column-header rows on stitched pages.
                if cell_txt.eq_ignore_ascii_case(&recipe.columns[ci].name) {
                    continue;
                }
                let (val, cell_status) =
                    parse_cell_value(cell_txt, &recipe.rules.missing_tokens)?;
                populated_value_cols[ci] = true;

                let col_name = &recipe.columns[ci].name;
                let (col_clean, col_status) = if recipe.rules.split_status_markers {
                    split_status_marker(col_name)
                } else {
                    (col_name.clone(), "final".to_string())
                };
                let col_norm = normalize_label(&col_clean, &recipe.rules.label_map);

                let (indicator, breakdown, period, base_status) =
                    if let Some((fy, fy_st)) = &current_fy {
                        let ind = if recipe.default_indicator.is_empty() {
                            col_norm.clone()
                        } else {
                            recipe.default_indicator.clone()
                        };
                        let per = format!("{fy} {norm_label}");
                        let st = if label_status != "final" {
                            label_status.clone()
                        } else {
                            fy_st.clone()
                        };
                        (ind, norm_label.clone(), per, st)
                    } else if !recipe.default_indicator.is_empty() {
                        (
                            recipe.default_indicator.clone(),
                            norm_label.clone(),
                            col_norm.clone(),
                            if label_status != "final" {
                                label_status.clone()
                            } else {
                                col_status
                            },
                        )
                    } else {
                        (
                            norm_label.clone(),
                            norm_label.clone(),
                            col_norm.clone(),
                            if label_status != "final" {
                                label_status.clone()
                            } else {
                                col_status
                            },
                        )
                    };

                observations.push(TidyObservation {
                    indicator,
                    breakdown,
                    period,
                    value: val,
                    unit: recipe.unit.clone(),
                    status: cell_status.unwrap_or(base_status),
                    publication: recipe.publication.clone(),
                    issue: issue.to_string(),
                    page: pg,
                    is_subtotal,
                });
            }
        }
    }

    let n_populated = populated_value_cols.iter().skip(1).filter(|&&v| v).count();
    if n_populated < recipe.min_populated_value_cols || observations.is_empty() {
        bail!(
            "Layout changed for recipe '{}': expected at least {} populated value columns, found {} ({} observations)",
            recipe.id,
            recipe.min_populated_value_cols,
            n_populated,
            observations.len()
        );
    }

    Ok(RecipeRunResult {
        recipe_id: recipe.id.clone(),
        publication: recipe.publication.clone(),
        issue: issue.to_string(),
        matched_pages,
        observations,
    })
}

/// Convert tidy observations to a Polars `DataFrame` with the canonical 9-column schema:
/// `indicator`, `breakdown`, `period`, `value`, `unit`, `status`, `publication`, `issue`, `page`.
pub fn observations_to_df(obs: &[TidyObservation]) -> Result<DataFrame> {
    let indicators: Vec<&str> = obs.iter().map(|o| o.indicator.as_str()).collect();
    let breakdowns: Vec<&str> = obs.iter().map(|o| o.breakdown.as_str()).collect();
    let periods: Vec<&str> = obs.iter().map(|o| o.period.as_str()).collect();
    let values: Vec<Option<f64>> = obs.iter().map(|o| o.value).collect();
    let units: Vec<&str> = obs.iter().map(|o| o.unit.as_str()).collect();
    let statuses: Vec<&str> = obs.iter().map(|o| o.status.as_str()).collect();
    let publications: Vec<&str> = obs.iter().map(|o| o.publication.as_str()).collect();
    let issues: Vec<&str> = obs.iter().map(|o| o.issue.as_str()).collect();
    let pages: Vec<u32> = obs.iter().map(|o| o.page as u32).collect();

    Ok(DataFrame::new(vec![
        Series::new("indicator".into(), indicators),
        Series::new("breakdown".into(), breakdowns),
        Series::new("period".into(), periods),
        Series::new("value".into(), values),
        Series::new("unit".into(), units),
        Series::new("status".into(), statuses),
        Series::new("publication".into(), publications),
        Series::new("issue".into(), issues),
        Series::new("page".into(), pages),
    ])?)
}

/// One revision entry comparing an earlier issue against a later issue for the same series key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RevisionEntry {
    pub indicator: String,
    pub breakdown: String,
    pub period: String,
    pub old_issue: String,
    pub old_value: Option<f64>,
    pub old_status: String,
    pub new_issue: String,
    pub new_value: Option<f64>,
    pub new_status: String,
    pub delta: Option<f64>,
}

/// Append-only series store tracking vintages across monthly publication issues.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VintageStore {
    pub entries: Vec<TidyObservation>,
}

impl VintageStore {
    /// Append observations from a new issue.
    pub fn append_issue(&mut self, obs: Vec<TidyObservation>) {
        self.entries.extend(obs);
    }

    /// Return the latest vintage for each `(indicator, breakdown, period)` key.
    /// Later appended issues supersede earlier ones while preserving history in `self.entries`.
    pub fn latest_series(&self) -> Vec<TidyObservation> {
        let mut map: BTreeMap<(String, String, String), TidyObservation> = BTreeMap::new();
        for o in &self.entries {
            let key = (o.indicator.clone(), o.breakdown.clone(), o.period.clone());
            map.insert(key, o.clone());
        }
        map.into_values().collect()
    }

    /// Return all revisions where a subsequent issue changed the value or status of an existing key.
    pub fn revisions_view(&self) -> Vec<RevisionEntry> {
        let mut prev: BTreeMap<(String, String, String), &TidyObservation> = BTreeMap::new();
        let mut revs = Vec::new();
        for o in &self.entries {
            let key = (o.indicator.clone(), o.breakdown.clone(), o.period.clone());
            if let Some(old) = prev.get(&key) {
                let val_changed = match (old.value, o.value) {
                    (Some(a), Some(b)) => (a - b).abs() > 1e-9,
                    (None, None) => false,
                    _ => true,
                };
                let status_changed = old.status != o.status;
                if val_changed || status_changed {
                    let delta = match (old.value, o.value) {
                        (Some(a), Some(b)) => Some(b - a),
                        _ => None,
                    };
                    revs.push(RevisionEntry {
                        indicator: o.indicator.clone(),
                        breakdown: o.breakdown.clone(),
                        period: o.period.clone(),
                        old_issue: old.issue.clone(),
                        old_value: old.value,
                        old_status: old.status.clone(),
                        new_issue: o.issue.clone(),
                        new_value: o.value,
                        new_status: o.status.clone(),
                        delta,
                    });
                }
            }
            prev.insert(key, o);
        }
        revs
    }
}

/// Kind of reconciliation check performed on extracted PDF observations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CheckKind {
    ComponentsVsTotal,
    MonthsVsFiscalYear,
    CrossTable,
}

/// A discrepancy detected by a reconciliation check (reported loudly, never silently fixed).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReconciliationDiff {
    pub kind: CheckKind,
    pub label: String,
    pub expected: f64,
    pub actual: f64,
    pub diff: f64,
    pub pages: Vec<usize>,
}

/// Check that non-subtotal component rows sum to the tagged `Total` row for each `(indicator, period)`.
pub fn check_components_vs_total(
    obs: &[TidyObservation],
    tolerance: f64,
) -> Vec<ReconciliationDiff> {
    let mut comp_sum: BTreeMap<(String, String), (f64, Vec<usize>)> = BTreeMap::new();
    let mut totals: BTreeMap<(String, String), (f64, usize)> = BTreeMap::new();

    for o in obs {
        let Some(v) = o.value else { continue };
        let key = (o.indicator.clone(), o.period.clone());
        if o.is_subtotal {
            totals.insert(key, (v, o.page));
        } else {
            let entry = comp_sum.entry(key).or_insert_with(|| (0.0, Vec::new()));
            entry.0 += v;
            if !entry.1.contains(&o.page) {
                entry.1.push(o.page);
            }
        }
    }

    let mut diffs = Vec::new();
    for (key, (total_val, total_pg)) in totals {
        if let Some((sum_val, mut pages)) = comp_sum.remove(&key) {
            let diff = sum_val - total_val;
            if diff.abs() > tolerance {
                if !pages.contains(&total_pg) {
                    pages.push(total_pg);
                }
                pages.sort_unstable();
                diffs.push(ReconciliationDiff {
                    kind: CheckKind::ComponentsVsTotal,
                    label: format!("{} [{}]", key.0, key.1),
                    expected: total_val,
                    actual: sum_val,
                    diff,
                    pages,
                });
            }
        }
    }
    diffs
}

/// Check that the same `(indicator, period)` figure matches across two tables
/// (e.g. Remittance Annex-I vs Annex-II).
pub fn check_cross_table(
    table_a: &[TidyObservation],
    table_b: &[TidyObservation],
    tolerance: f64,
) -> Vec<ReconciliationDiff> {
    let mut map_a: BTreeMap<(String, String), (f64, usize)> = BTreeMap::new();
    for o in table_a {
        if let Some(v) = o.value {
            map_a.insert((o.indicator.clone(), o.period.clone()), (v, o.page));
        }
    }
    let mut diffs = Vec::new();
    for o in table_b {
        let Some(vb) = o.value else { continue };
        let key = (o.indicator.clone(), o.period.clone());
        if let Some(&(va, pga)) = map_a.get(&key) {
            let diff = vb - va;
            if diff.abs() > tolerance {
                let mut pages = vec![pga];
                if o.page != pga {
                    pages.push(o.page);
                }
                pages.sort_unstable();
                diffs.push(ReconciliationDiff {
                    kind: CheckKind::CrossTable,
                    label: format!("{} [{}]", key.0, key.1),
                    expected: va,
                    actual: vb,
                    diff,
                    pages,
                });
            }
        }
    }
    diffs
}
