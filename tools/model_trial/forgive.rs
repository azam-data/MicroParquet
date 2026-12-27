//! Reads commands the way a small model tends to write them, and writes them again the way the app's reader wants them. Only
//! what can mean one thing is put right (`:` for `=`, a number for its text, one name for a list of one); anything else is left
//! as it was, for the app to refuse. Nothing is ever guessed.

use micro_parquet::steps_lang::guide::CommandGuide;
use micro_parquet::steps_lang::{self, guide_pages, syntax};
use serde_json::{json, Map, Value};

/// A value as written: a word outside quotes is kept apart, as it may be `Prev` or a name.
#[derive(Clone, PartialEq, Debug)]
enum Val {
    Json(Value),
    Word(String),
}

struct Line {
    command: String,
    args: Vec<(Option<String>, Val)>,
    line: usize,
}

struct Reader<'a> {
    text: &'a str,
    pos: usize,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        self.text.get(self.pos..).unwrap_or_default()
    }

    fn skip(&mut self) {
        loop {
            let rest = self.rest();
            let trimmed = rest.trim_start();
            let gap = rest.len() - trimmed.len();
            let note = if trimmed.starts_with("//") || trimmed.starts_with("```") { trimmed.find('\n').unwrap_or(trimmed.len()) } else { 0 };
            self.pos += gap + note;
            if note == 0 {
                return;
            }
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.skip();
        let found = self.rest().starts_with(c);
        if found {
            self.pos += c.len_utf8();
        }
        found
    }

    fn word(&mut self) -> Option<String> {
        self.skip();
        let rest = self.rest();
        let n = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len());
        let w = rest.get(..n)?.to_string();
        if !w.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            return None;
        }
        self.pos += n;
        Some(w)
    }

    fn quoted(&mut self) -> Option<String> {
        let rest = self.rest();
        let quote = rest.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let mut escaped = false;
        for (i, c) in rest.char_indices().skip(1) {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '\n' => return None,
                c if c == quote => {
                    let inside = rest.get(1..i)?.to_string();
                    self.pos += i + 1;
                    let raw = if quote == '\'' { inside.replace('"', "\\\"").replace("\\'", "'") } else { inside };
                    return serde_json::from_str(&format!("\"{raw}\"")).ok();
                }
                _ => {}
            }
        }
        None
    }

    fn value(&mut self) -> Option<Val> {
        self.skip();
        let first = self.rest().chars().next()?;
        match first {
            '"' | '\'' => self.quoted().map(|s| Val::Json(Value::String(s))),
            '[' => {
                self.pos += 1;
                let mut items = Vec::new();
                while !self.eat(']') {
                    items.push(self.plain()?);
                    if !self.eat(',') {
                        if !self.eat(']') {
                            return None;
                        }
                        break;
                    }
                }
                Some(Val::Json(Value::Array(items)))
            }
            '{' => {
                self.pos += 1;
                let mut map = Map::new();
                while !self.eat('}') {
                    self.skip();
                    let key = self.quoted().or_else(|| self.word())?;
                    if !self.eat('=') && !self.eat(':') {
                        return None;
                    }
                    let v = self.plain()?;
                    if map.insert(key, v).is_some() {
                        return None;
                    }
                    if !self.eat(',') {
                        if !self.eat('}') {
                            return None;
                        }
                        break;
                    }
                }
                Some(Val::Json(Value::Object(map)))
            }
            c if c.is_ascii_digit() || c == '-' => {
                let rest = self.rest();
                let n = rest.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '_'))).unwrap_or(rest.len());
                let number = rest.get(..n)?.replace('_', "");
                let v = serde_json::from_str::<Value>(&number).ok()?;
                self.pos += n;
                Some(Val::Json(v))
            }
            _ => {
                let w = self.word()?;
                Some(match w.to_lowercase().as_str() {
                    "true" => Val::Json(json!(true)),
                    "false" => Val::Json(json!(false)),
                    "none" | "null" => Val::Json(Value::Null),
                    _ => Val::Word(w),
                })
            }
        }
    }

    /// A value inside a list or a record, where a word can only be text.
    fn plain(&mut self) -> Option<Value> {
        Some(match self.value()? {
            Val::Json(v) => v,
            Val::Word(w) if w == "Prev" => return None,
            Val::Word(w) => Value::String(w),
        })
    }

    fn line(&mut self) -> Option<Line> {
        self.skip();
        let line = self.text.get(..self.pos)?.matches('\n').count() + 1;
        let page = self.word()?;
        if !self.eat('.') {
            return None;
        }
        let command = format!("{page}.{}", self.word()?);
        if !self.eat('(') {
            return None;
        }
        if command == "Table.Sql" {
            if let Some(args) = self.query() {
                return Some(Line { command, args, line });
            }
        }
        let mut args = Vec::new();
        while !self.eat(')') {
            let save = self.pos;
            let name = self.word().filter(|_| self.eat('=') || self.eat(':'));
            if name.is_none() {
                self.pos = save;
            }
            args.push((name, self.value()?));
            if !self.eat(',') {
                if !self.eat(')') {
                    return None;
                }
                break;
            }
        }
        self.eat(';');
        Some(Line { command, args, line })
    }

    /// The query of Table.Sql, which may hold line ends and column names in double quotes: it runs to the last `")` before the
    /// next command.
    fn query(&mut self) -> Option<Vec<(Option<String>, Val)>> {
        let rest = self.rest();
        let next = ["Table.", "Text.", "Check.", "Bank.", "Model.", "Measure.", "Pivot.", "Visual.", "Kpi."].iter().filter_map(|p| rest.find(&format!("\n{p}"))).min();
        let line = rest.get(..next.unwrap_or(rest.len()))?;
        let size = line.len();
        let line = line.replace("\"\"\"", "\"");
        let (from, to) = (line.find('"')?, line.rfind("\")")?);
        let inside = line.get(from + 1..to)?;
        if !line.get(to + 2..)?.trim_matches(|c: char| c == ';' || c.is_whitespace()).is_empty() || inside.contains("Table.") {
            return None;
        }
        let head = line.get(..from)?.replace([' ', ','], "");
        if !["", "Prev", "Prevquery=", "query="].contains(&head.as_str()) {
            return None;
        }
        let query = inside.replace("\\\"", "\"").replace("\\n", " ").replace('\n', " ").replace("\\'", "'");
        self.pos += size;
        Some(vec![(None, Val::Word("Prev".into())), (None, Val::Json(Value::String(query)))])
    }
}

fn guide(name: &str) -> Option<&'static CommandGuide> {
    steps_lang::commands().chain(guide_pages::all_commands().iter()).find(|c| c.name == name)
}

fn is_step(name: &str) -> bool {
    ["Table.", "Text.", "Check.", "Bank."].iter().any(|p| name.starts_with(p))
}

fn text_of(v: &Value) -> Option<Value> {
    match v {
        Value::Number(n) => Some(Value::String(n.to_string())),
        Value::Bool(b) => Some(Value::String(b.to_string())),
        Value::Null => Some(Value::String(String::new())),
        _ => None,
    }
}

/// The app's name for a comparison written another way.
fn comparison(v: &mut Value, equals: [&str; 4]) {
    let Some(s) = v.as_str() else { return };
    let [eq, not, blank, filled] = equals;
    let found = match s.to_lowercase().replace([' ', '_'], "").as_str() {
        "=" | "==" | "eq" | "equals" | "equal" | "is" => eq,
        "!=" | "<>" | "ne" | "neq" | "noteq" | "notequals" | "notequal" => not,
        ">" | "gt" | "greaterthan" => "Gt",
        ">=" | "gte" | "ge" => "Gte",
        "<" | "lt" | "lessthan" => "Lt",
        "<=" | "lte" | "le" => "Lte",
        "isnull" | "isblank" | "isempty" => blank,
        "isnotnull" | "isnotblank" | "isnotempty" | "notblank" => filled,
        "in" | "inlist" => "InList",
        "notin" | "notinlist" => "NotInList",
        _ => return,
    };
    *v = Value::String(found.into());
}

const FILTER_WORDS: [&str; 4] = ["Equals", "NotEquals", "IsBlank", "IsNotBlank"];
const RULE_WORDS: [&str; 4] = ["Eq", "NotEq", "IsNull", "IsNotNull"];

fn each_record(v: &mut Value, mut f: impl FnMut(&mut Map<String, Value>)) {
    if v.is_object() {
        *v = json!([v.clone()]);
    }
    for r in v.as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
        f(r);
    }
}

fn texts(r: &mut Map<String, Value>, keys: &[&str]) {
    for k in keys {
        if let Some(t) = r.get(*k).and_then(text_of) {
            r.insert((*k).into(), t);
        }
    }
}

/// A list of texts written as one text, or as "" for none.
fn list_of_text(r: &mut Map<String, Value>, key: &str) {
    let list = match r.get(key) {
        Some(Value::String(s)) if s.is_empty() => json!([]),
        Some(Value::Null) => json!([]),
        Some(Value::String(s)) => json!([s]),
        Some(Value::Array(a)) => Value::Array(a.iter().map(|v| text_of(v).unwrap_or_else(|| v.clone())).collect()),
        _ => return,
    };
    r.insert(key.into(), list);
}

fn settle(command: &str, name: &str, v: &mut Value) {
    match (command, name) {
        ("Table.SetToDate", _) => {
            let order: String = v.as_str().unwrap_or_default().to_lowercase().chars().filter(|c| matches!(c, 'd' | 'm' | 'y')).collect();
            let found = match order.as_str() {
                "dmy" | "ddmmyyyy" | "ddmmyy" => "Dmy",
                "mdy" | "mmddyyyy" | "mmddyy" => "Mdy",
                "ymd" | "yyyymmdd" => "Iso",
                _ => return,
            };
            *v = found.into();
        }
        (_, "calendar") => {
            if let Some(day) = v.get("week_start").and_then(Value::as_str).and_then(|d| d.get(..3)).map(str::to_string) {
                v["week_start"] = day.into();
            }
        }
        (_, "conditions") => each_record(v, |r| {
            if let Some(op) = r.get_mut("op") {
                comparison(op, FILTER_WORDS);
            }
            texts(r, &["value", "value2"]);
            list_of_text(r, "values");
        }),
        ("Table.AddConditionalColumn", "rules") => each_record(v, |r| {
            if let Some(op) = r.get_mut("op") {
                comparison(op, RULE_WORDS);
            }
            texts(r, &["compare_val", "output_val"]);
            list_of_text(r, "values");
            for (k, d) in [("compare_is_col", json!(false)), ("values", json!([]))] {
                r.entry(k).or_insert(d);
            }
        }),
        ("Table.FilterColumn", "operator") => comparison(v, RULE_WORDS),
        ("Table.Sort", "levels") => {
            if v.is_string() {
                *v = json!([v.clone()]);
            }
            for l in v.as_array_mut().into_iter().flatten() {
                if l.is_string() {
                    *l = json!({"column": l.clone(), "descending": false});
                }
            }
        }
        (_, "values" | "aggs") => each_record(v, |r| {
            for k in ["agg", "func"] {
                let word = r.get(k).and_then(Value::as_str).unwrap_or_default().to_lowercase().replace(['_', ' '], "");
                let mean = if k == "agg" { "Average" } else { "Mean" };
                let found = match word.as_str() {
                    "sum" | "total" => "Sum",
                    "count" => "Count",
                    "avg" | "average" | "mean" => mean,
                    "min" => "Min",
                    "max" => "Max",
                    "weightedavg" | "weightedaverage" | "wavg" => "WeightedAvg",
                    _ => continue,
                };
                r.insert(k.into(), found.into());
            }
            if r.contains_key("agg") {
                r.entry("weight_col").or_insert(Value::Null);
            }
        }),
        (_, "filters") => each_record(v, |r| list_of_text(r, "values")),
        _ => {}
    }
}

/// A formula of a new column: `[Balance]` and `Table[Balance]` mean the column Balance of the open table.
fn row_formula(s: &str, table: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('[') {
        let Some(len) = rest.get(i..).and_then(|r| r.find(']')) else { break };
        let before = rest.get(..i).unwrap_or_default();
        let before = before.strip_suffix("Table").or_else(|| before.strip_suffix(table)).unwrap_or(before);
        out.push_str(before);
        out.push_str(&format!("\"{}\"", rest.get(i + 1..i + len).unwrap_or_default()));
        rest = rest.get(i + len + 1..).unwrap_or_default();
    }
    out + rest
}

/// A measure's formula: `Table[Balance]` and `SUM([Balance])` mean the open table, when Balance is one of its columns.
fn measure_formula(s: &str, table: &str, columns: &[String]) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('[') {
        let Some(len) = rest.get(i..).and_then(|r| r.find(']')) else { break };
        let before = rest.get(..i).unwrap_or_default();
        let column = rest.get(i + 1..i + len).unwrap_or_default();
        let ours = columns.iter().any(|c| c == column);
        let word = before.rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '\'')).next().unwrap_or_default();
        if ours && word == "Table" {
            out.push_str(before.strip_suffix("Table").unwrap_or(before));
            out.push_str(table);
        } else {
            out.push_str(before);
            if ours && word.is_empty() {
                out.push_str(table);
            }
        }
        out.push_str(&format!("[{column}]"));
        rest = rest.get(i + len + 1..).unwrap_or_default();
    }
    out + rest
}

fn fix(l: &mut Line, table: &str, columns: &[String]) {
    let Some(g) = guide(&l.command) else { return };
    let step = is_step(&l.command);
    let is_prev = |a: Option<&(Option<String>, Val)>| matches!(a, Some((n, Val::Word(w))) if n.as_deref().is_none_or(|n| n == "Prev") && (w == "Prev" || (step && w == table)));
    if is_prev(l.args.first()) {
        l.args.remove(0);
    }
    if l.command == "Table.KeepRows" {
        let top = matches!(l.args.first(), Some((_, Val::Json(Value::String(s)))) if s != "Range");
        let named = l.args.iter().any(|a| a.0.as_deref() == Some("first"));
        if top && !named && l.args.len() == 2 {
            l.args.insert(1, (Some("first".into()), Val::Json(json!(0))));
            if let Some(a) = l.args.get_mut(2) {
                a.0 = Some("count".into());
            }
        }
    }
    if l.command == "Table.Sort" && l.args.len() == 2 && l.args.iter().all(|a| a.0.is_none()) {
        // the columns, then Asc or Desc for each
        let list = |v: &Val| -> Vec<String> {
            match v {
                Val::Json(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                Val::Json(Value::String(s)) | Val::Word(s) => vec![s.clone()],
                _ => Vec::new(),
            }
        };
        let (names, ways) = (list(&l.args[0].1), list(&l.args[1].1));
        let ways: Vec<Option<bool>> = ways.iter().map(|w| match w.to_lowercase().as_str() { "desc" | "descending" => Some(true), "asc" | "ascending" => Some(false), _ => None }).collect();
        if !names.is_empty() && names.len() == ways.len() && ways.iter().all(Option::is_some) {
            let levels = names.iter().zip(&ways).map(|(n, w)| json!({"column": n, "descending": w})).collect();
            l.args = vec![(None, Val::Json(Value::Array(levels)))];
        }
    }
    if l.command == "Bank.MaturityBucket" && l.args.iter().any(|a| a.0.as_deref() == Some("null_as_sight") && a.1 == Val::Json(json!(true))) {
        // blanks go to Sight, so the label for the other choice is never shown
        for (n, v) in &mut l.args {
            if let (Some("bucket_def"), Val::Json(Value::Object(def))) = (n.as_deref(), v) {
                def.entry("null_long_label").or_insert_with(|| json!("Long"));
            }
        }
    }
    if l.command == "Table.SplitDate" && !l.args.iter().any(|a| a.0.as_deref() == Some("calendar")) && l.args.len() < 3 {
        // the project's calendar, as the app's own dialog fills it in
        l.args.push((Some("calendar".into()), Val::Json(json!({"fy_start_month": 7, "week_start": "Sun"}))));
    }
    let mut place = 0;
    for (name, v) in &mut l.args {
        let arg = match name {
            Some(n) => g.args.iter().find(|a| a.name == n),
            None => {
                place += 1;
                g.args.get(place - 1)
            }
        };
        let Some(arg) = arg else { continue };
        if let Val::Word(w) = v {
            *v = Val::Json(Value::String(w.clone()));
        }
        let Val::Json(j) = v else { continue };
        settle(&l.command, arg.name, j);
        if arg.kind.starts_with("list of") && j.is_string() {
            *j = if j.as_str() == Some("") { json!([]) } else { json!([j.clone()]) };
        }
        if arg.kind == "text" && !j.is_null() {
            if let Some(t) = text_of(j) {
                *j = t;
            }
        }
        if arg.kind.starts_with("one of") {
            let word = j.as_str().unwrap_or_default().to_string();
            if let Some(o) = arg.kind.split([':', ',']).skip(1).map(str::trim).find(|o| o.eq_ignore_ascii_case(&word)) {
                *j = o.into();
            }
        }
        let text = j.as_str().map(str::to_string);
        match (l.command.as_str(), arg.name, text) {
            ("Table.AddColumn", "formula" | "expression" | "expr", Some(s)) => *j = row_formula(&s, table).into(),
            ("Table.Sql", "query", Some(s)) => {
                // the open table by its own name is self
                let words: Vec<String> = s.split(' ').map(str::to_string).collect();
                let mut out = words.clone();
                for i in 1..words.len() {
                    if words[i - 1].eq_ignore_ascii_case("from") && words[i] == table {
                        out[i] = "self".into();
                    }
                }
                *j = out.join(" ").into();
            }
            ("Measure.Add" | "Measure.Edit", "formula", Some(s)) => *j = measure_formula(&s, table, columns).into(),
            ("Measure.Add" | "Measure.Edit", "name", Some(s)) => *j = s.trim_start_matches('[').trim_end_matches(']').into(),
            _ => {}
        }
    }
    if step {
        l.args.insert(0, (None, Val::Word("Prev".into())));
    }
}

fn write(l: &Line) -> String {
    let args: Vec<String> = l
        .args
        .iter()
        .map(|(n, v)| {
            let v = match v {
                Val::Json(j) => syntax::write_value(j),
                Val::Word(w) => w.clone(),
            };
            n.as_ref().map_or(v.clone(), |n| format!("{n} = {v}"))
        })
        .collect();
    format!("{}({})", l.command, args.join(", "))
}

/// `text` as the app's reader wants it, each command on its own line as before; `text` itself where it can't be read.
pub fn tidy(text: &str, table: &str, columns: &[String]) -> String {
    let mut closed = text.to_string();
    // a name in a record with only its first quote: {"field = "Units"}
    for k in ["field", "agg", "column", "op", "value", "weight_col"] {
        closed = closed.replace(&format!("\"{k} = \""), &format!("{k} = \""));
    }
    let mut r = Reader { text: &closed, pos: 0 };
    let mut out = String::new();
    let mut at = 1;
    loop {
        r.skip();
        if r.rest().is_empty() {
            return out;
        }
        let Some(mut l) = r.line() else { return text.to_string() };
        fix(&mut l, table, columns);
        while at < l.line {
            out.push('\n');
            at += 1;
        }
        if !out.is_empty() && !out.ends_with('\n') {
            out.push(' ');
        }
        out.push_str(&write(&l));
    }
}

/// (as a model may write it, as the app wants it), with Sales open.
const PAIRS: &[(&str, &str)] = &[
    (r#"Table.Filter([{"column": "Units", "op": ">", "value": 50, "values": ""}])"#, r#"Table.Filter(Prev, [{column = "Units", op = "Gt", value = "50", values = []}])"#),
    (r#"Table.Filter(Sales, {column: Region, op: Equals, value: 'North'})"#, r#"Table.Filter(Prev, [{column = "Region", op = "Equals", value = "North"}])"#),
    ("Table.Sort(Prev, \"Units\")\nTable.KeepRows(Prev, \"Top\", 5)", "Table.Sort(Prev, [{column = \"Units\", descending = false}])\nTable.KeepRows(Prev, \"Top\", first = 0, count = 5)"),
    (r#"Table.ChangeType(Prev, "Units", "Text");"#, r#"Table.ChangeType(Prev, ["Units"], "Text")"#),
    (r#"Table.AddColumn("Price", "Sales[Amount] / [Units]")"#, r#"Table.AddColumn(Prev, "Price", "\"Amount\" / \"Units\"")"#),
    ("Table.Sql(Prev, \"SELECT \"Region\",\n SUM(Units) AS N\n FROM self GROUP BY Region\")\nTable.Trim(Prev, \"Region\")", "Table.Sql(Prev, \"SELECT \\\"Region\\\",  SUM(Units) AS N  FROM self GROUP BY Region\")\n\n\nTable.Trim(Prev, [\"Region\"])"),
    (r#"Measure.Add("[Units Sold]", "SUM(Table[Units])")"#, r#"Measure.Add("Units Sold", "SUM(Sales[Units])")"#),
    (r#"Measure.Add("Per Unit", "DIVIDE(SUM([Amount]), [Total Units])")"#, r#"Measure.Add("Per Unit", "DIVIDE(SUM(Sales[Amount]), [Total Units])")"#),
    (r#"Pivot.Add("P", "Sales", rows = "Region", values = [{field: "Units", agg: "sum"}])"#, r#"Pivot.Add("P", "Sales", rows = ["Region"], values = [{agg = "Sum", field = "Units", weight_col = none}])"#),
    ("Table.Sql(\"\"\"SELECT Region FROM Sales\"\"\")", r#"Table.Sql(Prev, "SELECT Region FROM self")"#),
    (r#"Table.Sort(Prev, ["Region", "Units"], ["ASC", "DESC"])"#, r#"Table.Sort(Prev, [{column = "Region", descending = false}, {column = "Units", descending = true}])"#),
    (r#"Table.Pivot(Prev, values = [{"field = "Units", agg = "Sum"}])"#, r#"Table.Pivot(Prev, values = [{agg = "Sum", field = "Units", weight_col = none}])"#),
    // not clear what is meant: left for the app to refuse
    ("Table.Sort(Prev, Net Amount)", "Table.Sort(Prev, Net Amount)"),
];

/// What `tidy` makes of each pair; a problem for every one that differs.
pub fn problems() -> Vec<String> {
    let columns: Vec<String> = ["Region", "Units", "Amount"].iter().map(|c| c.to_string()).collect();
    PAIRS.iter().filter_map(|(loose, want)| Some(tidy(loose, "Sales", &columns)).filter(|got| got != want).map(|got| format!("{loose} was read as {got}, not as {want}"))).collect()
}
