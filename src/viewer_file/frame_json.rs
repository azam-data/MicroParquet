//! A small table (a pivot's numbers) as JSON, for the answers a viewer file keeps ready-made: names, types and values, nothing else.

use polars::prelude::*;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Serialize, Deserialize)]
enum Values {
    Text(Vec<Option<String>>),
    Number(Vec<Option<f64>>),
    Whole(Vec<Option<i64>>),
    /// Days since 1 Jan 1970.
    Day(Vec<Option<i32>>),
}

pub fn serialize<S: Serializer>(df: &DataFrame, s: S) -> Result<S::Ok, S::Error> {
    let bad = |e: PolarsError| serde::ser::Error::custom(e.to_string());
    let mut out: Vec<(String, Values)> = Vec::new();
    for c in df.get_columns() {
        let v = match c.dtype() {
            DataType::Date => Values::Day(c.cast(&DataType::Int32).map_err(bad)?.i32().map_err(bad)?.into_iter().collect()),
            t if t.is_integer() => Values::Whole(c.cast(&DataType::Int64).map_err(bad)?.i64().map_err(bad)?.into_iter().collect()),
            // a number that is not finite is blank, as it is drawn
            t if t.is_numeric() => Values::Number(c.cast(&DataType::Float64).map_err(bad)?.f64().map_err(bad)?.into_iter().map(|v| v.filter(|x| x.is_finite())).collect()),
            _ => Values::Text(c.cast(&DataType::String).map_err(bad)?.str().map_err(bad)?.into_iter().map(|v| v.map(str::to_string)).collect()),
        };
        out.push((c.name().to_string(), v));
    }
    out.serialize(s)
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<DataFrame, D::Error> {
    let bad = |e: PolarsError| serde::de::Error::custom(e.to_string());
    let mut columns: Vec<Series> = Vec::new();
    for (name, v) in Vec::<(String, Values)>::deserialize(d)? {
        let n = PlSmallStr::from(name.as_str());
        let s = match v {
            Values::Text(v) => Series::new(n, v),
            Values::Number(v) => Series::new(n, v),
            Values::Whole(v) => Series::new(n, v),
            Values::Day(v) => Series::new(n, v).cast(&DataType::Date).map_err(bad)?,
        };
        columns.push(s);
    }
    DataFrame::new(columns).map_err(bad)
}
