//! Whether two sets of numbers of an item are the same: the author's, from the rows, and those the file gives.

use crate::dashboard::ItemData;
use serde_json::Value;

/// How far apart two numbers may be: adding the same amounts in another order moves the last digits.
const RELATIVE: f64 = 1e-9;
/// The same against the largest number of its row or column, for a total that comes out near zero.
const OF_LARGEST: f64 = 1e-12;

/// `Err` says where they differ first.
pub fn same(a: &ItemData, b: &ItemData) -> Result<(), String> {
    let json = |d: &ItemData| serde_json::to_value(d).map_err(|e| e.to_string());
    walk(&json(a)?, &json(b)?, 0.0, "")
}

fn largest(a: &[Value]) -> f64 {
    a.iter().filter_map(Value::as_f64).fold(0.0, |m, x| m.max(x.abs()))
}

fn walk(a: &Value, b: &Value, size: f64, at: &str) -> Result<(), String> {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
            let room = (RELATIVE * x.abs().max(y.abs())).max(OF_LARGEST * size);
            if (x - y).abs() <= room {
                Ok(())
            } else {
                Err(format!("{at}: {x} and {y}"))
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            let size = largest(x);
            x.iter().zip(y).enumerate().try_for_each(|(i, (p, q))| walk(p, q, size, &format!("{at}[{i}]")))
        }
        (Value::Object(x), Value::Object(y)) if x.len() == y.len() => x.iter().try_for_each(|(k, p)| {
            // the settings differ on purpose (the author's own filters are settled in the file); `Whole` and `Number` are both numbers
            if matches!(k.as_str(), "spec" | "chart") {
                return Ok(());
            }
            match y.get(k) {
                Some(q) => walk(p, q, 0.0, &format!("{at}.{k}")),
                None if k == "Whole" || k == "Number" => match y.get("Whole").or(y.get("Number")) {
                    Some(q) => walk(p, q, 0.0, &format!("{at}.{k}")),
                    None => Err(format!("{at}: another kind of values")),
                },
                None => Err(format!("{at}: no {k}")),
            }
        }),
        _ if a == b => Ok(()),
        _ => Err(format!("{at}: {} and {}", short(a), short(b))),
    }
}

fn short(v: &Value) -> String {
    v.to_string().chars().take(120).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kpi::KpiValue;

    #[test]
    fn a_number_that_is_off_is_seen_and_the_last_digits_are_not() {
        let k = |v: f64| ItemData::Kpi(Box::new(KpiValue { current: Some(v), ..Default::default() }));
        assert!(same(&k(1e10), &k(1e10 + 0.001)).is_ok());
        assert!(same(&k(7.25), &k(7.2501)).is_err());
        assert!(same(&k(7.25), &ItemData::Problem("x".into())).is_err());
    }
}
