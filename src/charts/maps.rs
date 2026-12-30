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
use crate::design::Rgb;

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
    /// Each ring's fill as triangles (indexes into the ring), worked out once when the pack is read.
    pub fills: Vec<Vec<[usize; 3]>>,
}

impl GeoFeature {
    /// Whether `place` is this region: its name or one of the other names in the pack's `aliases` ("Barisal|Barishal"), in any case.
    pub fn is_called(&self, place: &str) -> bool {
        let same = |n: &str| n.trim().to_lowercase() == place.trim().to_lowercase();
        same(&self.name) || self.properties.get("aliases").is_some_and(|a| a.split('|').any(same))
    }

    /// The middle of the region's largest part, as `(lon, lat)`: where a name or the end of an arrow goes.
    pub fn centre(&self) -> (f64, f64) {
        let mut best = (0.0, (0.0, 0.0));
        for ring in &self.polygons {
            let (mut area, mut x, mut y) = (0.0, 0.0, 0.0);
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                let cross = a.0 * b.1 - b.0 * a.1;
                area += cross;
                x += (a.0 + b.0) * cross;
                y += (a.1 + b.1) * cross;
            }
            if area.abs() > best.0 {
                best = (area.abs(), (x / (3.0 * area), y / (3.0 * area)));
            }
        }
        best.1
    }
}

/// A ring cut into triangles by clipping its ears. A ring that crosses itself is filled as far as it can be.
pub(crate) fn triangles(ring: &[(f64, f64)]) -> Vec<[usize; 3]> {
    let cross = |a: (f64, f64), b: (f64, f64), c: (f64, f64)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let mut left: Vec<usize> = (0..ring.len()).collect();
    if ring.len() > 1 && ring.first() == ring.last() {
        left.pop();
    }
    let area: f64 = (0..left.len()).map(|i| { let (a, b) = (ring[i], ring[(i + 1) % left.len()]); a.0 * b.1 - b.0 * a.1 }).sum();
    if area < 0.0 {
        left.reverse();
    }
    let mut out = Vec::with_capacity(left.len());
    let (mut i, mut missed) = (0usize, 0usize);
    while left.len() > 3 && missed <= left.len() {
        let n = left.len();
        i %= n;
        let (p, q, r) = (left[(i + n - 1) % n], left[i], left[(i + 1) % n]);
        let (a, b, c) = (ring[p], ring[q], ring[r]);
        let turn = cross(a, b, c);
        let inside = |k: &usize| {
            let v = ring[*k];
            v != a && v != b && v != c && cross(a, b, v) >= 0.0 && cross(b, c, v) >= 0.0 && cross(c, a, v) >= 0.0
        };
        if turn >= 0.0 && (turn == 0.0 || !left.iter().any(inside)) {
            if turn > 0.0 {
                out.push([p, q, r]);
            }
            left.remove(i);
            i = i.saturating_sub(1);
            missed = 0;
        } else {
            i += 1;
            missed += 1;
        }
    }
    if let [p, q, r] = left[..] {
        out.push([p, q, r]);
    }
    out
}

/// Fits a map's `(min_lon, min_lat, max_lon, max_lat)` into `plot`, in the middle: a degree of longitude is drawn as wide as it is at
/// the map's own latitude, so a country keeps its shape.
pub fn projection(bbox: (f64, f64, f64, f64), plot: Rect) -> impl Fn((f64, f64)) -> Pos2 {
    let (min_lon, min_lat, max_lon, max_lat) = bbox;
    let squeeze = ((min_lat + max_lat) / 2.0).to_radians().cos().max(0.2);
    let (w, h) = (((max_lon - min_lon) * squeeze).max(1e-6), (max_lat - min_lat).max(1e-6));
    let scale = (plot.width() as f64 / w).min(plot.height() as f64 / h);
    let x0 = plot.center().x as f64 - w * scale / 2.0;
    let y0 = plot.center().y as f64 - h * scale / 2.0;
    move |(lon, lat)| pos2((x0 + (lon - min_lon) * squeeze * scale) as f32, (y0 + (max_lat - lat) * scale) as f32)
}

/// Where the app keeps its map packs: one folder for the screen, the dashboard and the exports.
fn packs_dir() -> PathBuf {
    crate::models::portable_root_dir().join("map_packs")
}

/// The packs of the app's folder, or those of the source tree when it has none (a developer's run).
pub fn packs() -> Vec<MapPackInfo> {
    let own = discover_map_packs(&packs_dir());
    if own.is_empty() { discover_map_packs(Path::new("assets/map_packs")) } else { own }
}

/// A pack's name for people: "bangladesh_districts" is "Bangladesh districts".
pub fn pack_title(id: &str) -> String {
    let s = id.replace('_', " ");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// The pack named `id`, or in plain words why there is none.
pub fn load_pack(id: &str) -> Result<GeoFeatureCollection> {
    match packs().into_iter().find(|p| p.id == id) {
        Some(p) => load_geojson_file(&p.path),
        None => bail!("The map '{id}' is not in the app's map_packs folder. Copy its .geojson file there, or pick another map."),
    }
}

/// Copies a map file picked by the user into the app's map folder, so that a saved chart finds it again. Returns the pack's name.
pub fn keep_pack(path: &Path) -> Result<String> {
    let geo = load_geojson_file(path)?;
    let dir = packs_dir();
    let to = dir.join(format!("{}.geojson", geo.map_name));
    if to.exists() {
        if std::fs::read(&to).ok() != std::fs::read(path).ok() {
            bail!("A map named '{}' is already there. Rename the file, then import it again.", geo.map_name);
        }
        return Ok(geo.map_name);
    }
    std::fs::create_dir_all(&dir).with_context(|| format!("The folder {} could not be made", dir.display()))?;
    std::fs::copy(path, &to).with_context(|| format!("The map could not be copied to {}", dir.display()))?;
    Ok(geo.map_name)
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
                fills: polygons.iter().map(|p| triangles(p)).collect(),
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
        for other in f.properties.get("aliases").map(|a| a.split('|')).into_iter().flatten() {
            canonical_by_lower.entry(other.trim().to_lowercase()).or_insert_with(|| f.name.clone());
        }
    }
    // a region's own name wins over another region's alias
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
    let pal = super::wave_a::drawing_palette(dark);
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
    let pal = super::wave_a::drawing_palette(dark);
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
    let at = projection(geo.bbox, plot);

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

        let mut width = 0.0_f32;
        for (ring, tris) in feat.polygons.iter().zip(&feat.fills) {
            let pts: Vec<Pos2> = ring.iter().map(|p| at(*p)).collect();
            let (lo, hi) = pts.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| (a.min(p.x), b.max(p.x)));
            width = width.max(hi - lo);
            out.prims.push(Prim::Tris { tris: tris.iter().map(|t| t.map(|i| pts[i])).collect(), fill });
            for win in pts.windows(2) {
                out.prims.push(Prim::Line { a: win[0], b: win[1], w: 1.0, col: border_col });
            }
        }
        // a name is written where it fits its region
        let w = feat.name.chars().count() as f32 * 9.0 * 0.5;
        if width >= w * 0.9 {
            out.texts.push(LText {
                rect: Rect::from_center_size(at(feat.centre()), vec2(w, 12.0)),
                text: feat.name.clone(),
                pt: 9.0,
                face: Face::Regular,
                colour: rgb32(pal.text.primary),
                angle: 0.0,
                role: Role::Category,
            });
        }
    }

    (out, report)
}
