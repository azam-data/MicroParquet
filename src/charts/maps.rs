//! Chart Wave C — Offline Filled Choropleth Maps with External Map Data Packs & GeoJSON Import.
//!
//! Boundary files are NEVER compiled into the core binary; they live as optional external
//! `.geojson` files in `<data_dir>/map_packs/` (or user-imported `.geojson` paths) so the
//! Standard executable stays small and fast on 8 GB laptops.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use egui::{pos2, vec2, Color32, Pos2, Rect};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as JsonValue};

use crate::charts::colours::ColourMap;
use crate::charts::layout::{ChartLayout, Face, LText, Prim, Role};
use crate::design::{active_palette, Rgb};

fn rgb32(c: Rgb) -> Color32 {
    Color32::from_rgb(c.r, c.g, c.b)
}

fn hex_str(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

/// One geographic region extracted from a GeoJSON `Feature`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeoFeature {
    pub name: String,
    pub properties: BTreeMap<String, String>,
    /// Outer rings of one or more polygons as `(lon, lat)` pairs.
    pub polygons: Vec<Vec<(f64, f64)>>,
}

/// Parsed offline GeoJSON boundary pack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeoFeatureCollection {
    pub map_name: String,
    pub features: Vec<GeoFeature>,
    /// Bounding box `(min_lon, min_lat, max_lon, max_lat)`.
    pub bbox: (f64, f64, f64, f64),
    /// Raw GeoJSON value preserved for direct offline `echarts.registerMap(name, geoJson)`.
    pub raw_geojson: JsonValue,
}

/// Metadata for an external map pack discovered beside the executable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapPackInfo {
    pub id: String,
    pub path: PathBuf,
    pub bytes: u64,
}

/// Discover optional `.geojson` boundary packs in `dir` (e.g. `<data_dir>/map_packs`).
pub fn discover_map_packs(dir: &Path) -> Vec<MapPackInfo> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut packs: Vec<MapPackInfo> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("geojson"))
                .unwrap_or(false)
        })
        .filter_map(|p| {
            let id = p.file_stem()?.to_string_lossy().to_string();
            let bytes = std::fs::metadata(&p).ok()?.len();
            Some(MapPackInfo { id, path: p, bytes })
        })
        .collect();
    packs.sort_by(|a, b| a.id.cmp(&b.id));
    packs
}

/// Load and parse an external GeoJSON file from disk (custom user GeoJSON or optional map pack).
pub fn load_geojson_file(path: &Path) -> Result<GeoFeatureCollection> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("failed to read GeoJSON file {}", path.display()))?;
    let map_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("custom_map")
        .to_string();
    parse_geojson_str(&map_name, &raw)
}

/// Parse an RFC 7946 GeoJSON `FeatureCollection` string (`Polygon` & `MultiPolygon`).
pub fn parse_geojson_str(map_name: &str, json_str: &str) -> Result<GeoFeatureCollection> {
    let val: JsonValue =
        serde_json::from_str(json_str).context("GeoJSON is not valid JSON")?;
    if val.get("type").and_then(|v| v.as_str()) != Some("FeatureCollection") {
        bail!("GeoJSON root must have \"type\": \"FeatureCollection\"");
    }
    let Some(arr) = val.get("features").and_then(|v| v.as_array()) else {
        bail!("GeoJSON FeatureCollection is missing \"features\" array");
    };

    let mut features = Vec::new();
    let mut min_lon = f64::INFINITY;
    let mut min_lat = f64::INFINITY;
    let mut max_lon = f64::NEG_INFINITY;
    let mut max_lat = f64::NEG_INFINITY;

    for (idx, feat) in arr.iter().enumerate() {
        let mut props = BTreeMap::new();
        if let Some(pobj) = feat.get("properties").and_then(|v| v.as_object()) {
            for (k, v) in pobj {
                let s = match v {
                    JsonValue::String(s) => s.clone(),
                    other => other.to_string(),
                };
                props.insert(k.clone(), s);
            }
        }
        let name = ["name", "NAME", "ADM2_EN", "ADM1_EN", "district", "division", "ISO_A3", "id"]
            .iter()
            .find_map(|k| props.get(*k).cloned())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Region {}", idx + 1));

        let Some(geom) = feat.get("geometry") else {
            continue;
        };
        let gtype = geom.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let mut polygons = Vec::new();
        match gtype {
            "Polygon" => {
                if let Some(rings) = geom.get("coordinates").and_then(|v| v.as_array()) {
                    if let Some(outer) = rings.first().and_then(|v| v.as_array()) {
                        let pts = parse_ring(outer);
                        if pts.len() >= 3 {
                            for &(x, y) in &pts {
                                min_lon = min_lon.min(x);
                                max_lon = max_lon.max(x);
                                min_lat = min_lat.min(y);
                                max_lat = max_lat.max(y);
                            }
                            polygons.push(pts);
                        }
                    }
                }
            }
            "MultiPolygon" => {
                if let Some(polys) = geom.get("coordinates").and_then(|v| v.as_array()) {
                    for poly in polys {
                        if let Some(outer) = poly
                            .as_array()
                            .and_then(|r| r.first())
                            .and_then(|v| v.as_array())
                        {
                            let pts = parse_ring(outer);
                            if pts.len() >= 3 {
                                for &(x, y) in &pts {
                                    min_lon = min_lon.min(x);
                                    max_lon = max_lon.max(x);
                                    min_lat = min_lat.min(y);
                                    max_lat = max_lat.max(y);
                                }
                                polygons.push(pts);
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        if !polygons.is_empty() {
            features.push(GeoFeature {
                name,
                properties: props,
                polygons,
            });
        }
    }

    if features.is_empty() || !min_lon.is_finite() {
        bail!("GeoJSON '{}' contains no valid Polygon or MultiPolygon features", map_name);
    }

    Ok(GeoFeatureCollection {
        map_name: map_name.to_string(),
        features,
        bbox: (min_lon, min_lat, max_lon, max_lat),
        raw_geojson: val,
    })
}

fn parse_ring(coords: &[JsonValue]) -> Vec<(f64, f64)> {
    coords
        .iter()
        .filter_map(|pt| {
            let a = pt.as_array()?;
            let lon = a.first()?.as_f64()?;
            let lat = a.get(1)?.as_f64()?;
            Some((lon, lat))
        })
        .collect()
}

/// Specification for a filled choropleth map.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChoroplethSpec {
    pub title: String,
    pub unit: String,
    /// `region_name -> value`
    pub values: BTreeMap<String, f64>,
    /// Optional aliases (e.g. `"Barisal" -> "Barishal"`).
    #[serde(default)]
    pub region_aliases: BTreeMap<String, String>,
}

/// Result of joining user data onto a GeoJSON map pack (reports unmatched regions loudly).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChoroplethJoinReport {
    pub matched: BTreeMap<String, f64>,
    pub unmatched_data_regions: Vec<String>,
    pub missing_map_regions: Vec<String>,
}

/// Join `spec.values` onto `geo.features` using case-insensitive + alias matching.
pub fn join_choropleth_data(
    spec: &ChoroplethSpec,
    geo: &GeoFeatureCollection,
) -> ChoroplethJoinReport {
    let mut canonical_by_lower: BTreeMap<String, String> = BTreeMap::new();
    for f in &geo.features {
        canonical_by_lower.insert(f.name.to_lowercase(), f.name.clone());
    }

    let mut matched = BTreeMap::new();
    let mut unmatched_data_regions = Vec::new();
    for (raw_name, &val) in &spec.values {
        let aliased = spec
            .region_aliases
            .get(raw_name)
            .map(String::as_str)
            .unwrap_or(raw_name.as_str());
        if let Some(canon) = canonical_by_lower.get(&aliased.to_lowercase()) {
            matched.insert(canon.clone(), val);
        } else {
            unmatched_data_regions.push(raw_name.clone());
        }
    }

    let missing_map_regions: Vec<String> = geo
        .features
        .iter()
        .filter(|f| !matched.contains_key(&f.name))
        .map(|f| f.name.clone())
        .collect();

    ChoroplethJoinReport {
        matched,
        unmatched_data_regions,
        missing_map_regions,
    }
}

/// Build an offline Apache ECharts GeoJSON choropleth option (plus `map_name` & `geoJson` payload).
pub fn choropleth_echarts_option(
    spec: &ChoroplethSpec,
    geo: &GeoFeatureCollection,
    dark: bool,
) -> (JsonValue, ChoroplethJoinReport) {
    let pal = active_palette(dark);
    let report = join_choropleth_data(spec, geo);
    let min_v = report.matched.values().copied().fold(f64::INFINITY, f64::min);
    let max_v = report.matched.values().copied().fold(f64::NEG_INFINITY, f64::max);
    let (lo, hi) = if min_v.is_finite() && max_v.is_finite() {
        (min_v, max_v.max(min_v + 1.0))
    } else {
        (0.0, 100.0)
    };

    let data: Vec<JsonValue> = report
        .matched
        .iter()
        .map(|(k, v)| json!({ "name": k, "value": v }))
        .collect();

    let option = json!({
        "backgroundColor": hex_str(pal.surfaces.surface),
        "title": {
            "text": spec.title,
            "subtext": format!("Map pack: {} ({})", geo.map_name, spec.unit),
            "textStyle": { "color": hex_str(pal.text.primary) },
            "subtextStyle": { "color": hex_str(pal.text.secondary) }
        },
        "tooltip": { "trigger": "item" },
        "visualMap": {
            "min": lo,
            "max": hi,
            "calculable": true,
            "orient": "horizontal",
            "left": "center",
            "bottom": 10,
            "inRange": { "color": [hex_str(pal.brand.soft), hex_str(pal.brand.brand)] }
        },
        "series": [{
            "name": spec.title,
            "type": "map",
            "map": geo.map_name,
            "roam": true,
            "emphasis": { "label": { "show": true } },
            "data": data
        }]
    });

    (option, report)
}

/// Project GeoJSON polygons into a native `ChartLayout` choropleth preview (desktop & PDF).
pub fn layout_choropleth(
    spec: &ChoroplethSpec,
    geo: &GeoFeatureCollection,
    width: f32,
    height: f32,
    dark: bool,
) -> (ChartLayout, ChoroplethJoinReport) {
    let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(width.max(260.0), height.max(200.0)));
    let pal = active_palette(dark);
    let report = join_choropleth_data(spec, geo);

    let mut out = ChartLayout {
        rect,
        prims: Vec::new(),
        texts: Vec::new(),
        marks: Vec::new(),
        crosshairs: Vec::new(),
        legend: Vec::new(),
        panels: Vec::new(),
        title: None,
        subtitle: None,
        footnote: None,
        message: None,
        colour_map: ColourMap::default(),
        dropped: Vec::new(),
        segment_labels: Vec::new(),
        labels_dont_fit: false,
        needed_height: rect.height(),
        surface: rgb32(pal.surfaces.surface),
        dark,
    };

    out.texts.push(LText {
        rect: Rect::from_min_size(pos2(14.0, 12.0), vec2(260.0, 18.0)),
        text: spec.title.clone(),
        pt: 13.0,
        face: Face::Semibold,
        colour: rgb32(pal.text.primary),
        angle: 0.0,
        role: Role::Title,
    });

    let plot = Rect::from_min_max(pos2(20.0, 42.0), pos2(rect.max.x - 20.0, rect.max.y - 24.0));
    let (min_lon, min_lat, max_lon, max_lat) = geo.bbox;
    let lon_span = (max_lon - min_lon).max(1e-6);
    let lat_span = (max_lat - min_lat).max(1e-6);
    let scale = (plot.width() as f64 / lon_span).min(plot.height() as f64 / lat_span);
    let x_off = plot.min.x as f64 + (plot.width() as f64 - lon_span * scale) * 0.5;
    let y_off = plot.min.y as f64 + (plot.height() as f64 - lat_span * scale) * 0.5;

    let min_v = report.matched.values().copied().fold(f64::INFINITY, f64::min);
    let max_v = report.matched.values().copied().fold(f64::NEG_INFINITY, f64::max);
    let v_span = if min_v.is_finite() && max_v.is_finite() {
        (max_v - min_v).max(1e-6)
    } else {
        1.0
    };

    let border_col = rgb32(pal.lines.border_subtle);
    let base_rgb = pal.brand.brand;
    let soft_rgb = pal.brand.soft;

    for feat in &geo.features {
        let fill = if let Some(&v) = report.matched.get(&feat.name) {
            let t = ((v - min_v) / v_span).clamp(0.0, 1.0) as f32;
            let r = (soft_rgb.r as f32 * (1.0 - t) + base_rgb.r as f32 * t).round() as u8;
            let g = (soft_rgb.g as f32 * (1.0 - t) + base_rgb.g as f32 * t).round() as u8;
            let b = (soft_rgb.b as f32 * (1.0 - t) + base_rgb.b as f32 * t).round() as u8;
            Color32::from_rgb(r, g, b)
        } else {
            rgb32(pal.surfaces.canvas)
        };

        for ring in &feat.polygons {
            let pts: Vec<Pos2> = ring
                .iter()
                .map(|&(lon, lat)| {
                    let sx = (x_off + (lon - min_lon) * scale) as f32;
                    let sy = (y_off + (max_lat - lat) * scale) as f32;
                    pos2(sx, sy)
                })
                .collect();
            if pts.len() >= 3 {
                let min_x = pts.iter().map(|p| p.x).fold(f32::INFINITY, f32::min);
                let max_x = pts.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
                let min_y = pts.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
                let max_y = pts.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
                out.prims.push(Prim::Rect {
                    rect: Rect::from_min_max(pos2(min_x, min_y), pos2(max_x, max_y)),
                    fill,
                    round: [2.0; 4],
                });
                for win in pts.windows(2) {
                    out.prims.push(Prim::Line {
                        a: win[0],
                        b: win[1],
                        w: 1.0,
                        col: border_col,
                    });
                }
                let cx = (min_x + max_x) * 0.5;
                let cy = (min_y + max_y) * 0.5;
                out.texts.push(LText {
                    rect: Rect::from_center_size(pos2(cx, cy), vec2(56.0, 12.0)),
                    text: feat.name.clone(),
                    pt: 9.0,
                    face: Face::Regular,
                    colour: rgb32(pal.text.primary),
                    angle: 0.0,
                    role: Role::Category,
                });
            }
        }
    }

    (out, report)
}
