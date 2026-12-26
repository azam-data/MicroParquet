//! Jupyter notebook files (`.ipynb`, format 4): read into cells, and written with the cells' outputs so the file opens in
//! Jupyter as it looked here. Outputs in a file that is read are left out: they are another run's results, not this table's.

use super::kernel::Output;
use crate::saved_code::{CellKind, CodeCell};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

/// The tag of the cell the export adds at the top, so an import can leave it out.
const SETUP_TAG: &str = "pivotry-setup";

/// The cells of a notebook file, and a note for the person when something was changed on the way in.
pub fn read(text: &str) -> Result<(Vec<CodeCell>, Option<String>)> {
    let v: Value = serde_json::from_str(text).context("This is not a Jupyter notebook: the file can't be read as one")?;
    let Some(format) = v.get("nbformat").and_then(Value::as_u64) else { bail!("This is not a Jupyter notebook: it does not say its format.") };
    if format < 4 {
        bail!("This notebook has the old format {format}. Open it in Jupyter, save it there, and import it again.");
    }
    if format > 4 {
        bail!("This notebook has the newer format {format}, which this version can't read. In Jupyter, export it as a Python file (.py) and import that.");
    }
    let language = v.pointer("/metadata/kernelspec/language").or(v.pointer("/metadata/language_info/name")).and_then(Value::as_str).unwrap_or("python");
    if !language.eq_ignore_ascii_case("python") {
        bail!("This notebook is written in {language}. Only Python notebooks can be imported.");
    }
    let Some(list) = v.get("cells").and_then(Value::as_array) else { bail!("This notebook has no list of cells. Open it in Jupyter, save it there, and import it again.") };
    let mut cells = Vec::new();
    let mut commands = 0usize;
    for (i, c) in list.iter().enumerate() {
        let tagged = c.pointer("/metadata/tags").and_then(Value::as_array).is_some_and(|t| t.iter().any(|x| x.as_str() == Some(SETUP_TAG)));
        if tagged {
            continue;
        }
        let source = match c.get("source") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).collect(),
            _ => bail!("Cell {} of the notebook has no text that can be read.", i + 1),
        };
        match c.get("cell_type").and_then(Value::as_str) {
            Some("code") => {
                let (code, n) = without_commands(&source);
                commands += n;
                cells.push(CodeCell::code(code));
            }
            Some("markdown" | "raw") => cells.push(CodeCell::note(source)),
            other => bail!("Cell {} of the notebook is of a kind this version does not know ({}).", i + 1, other.unwrap_or("none")),
        }
    }
    if cells.is_empty() {
        bail!("This notebook has no cells.");
    }
    let note = (commands > 0).then(|| format!("{commands} line{} with a Jupyter command (%, !) {} made a comment: they are not Python.", if commands == 1 { "" } else { "s" }, if commands == 1 { "was" } else { "were" }));
    Ok((cells, note))
}

/// Lines that are commands to Jupyter itself (`%matplotlib inline`, `!pip install`) as comments, and how many there were.
/// Only a line that starts a statement can be one, so a `%` at the start of a line inside brackets or a text is left alone.
fn without_commands(code: &str) -> (String, usize) {
    let mut n = 0;
    let mut depth = 0i32;
    let mut open: Option<&str> = None;
    let mut joined = false;
    let mut out = Vec::new();
    for line in code.split('\n') {
        let t = line.trim_start();
        if open.is_none() && depth <= 0 && !joined && t.starts_with(['%', '!']) {
            n += 1;
            out.push(format!("{}# {t}", &line[..line.len() - t.len()]));
            continue;
        }
        (depth, open) = after_line(line, depth, open);
        joined = open.is_none() && line.trim_end().ends_with('\\');
        out.push(line.to_string());
    }
    (out.join("\n"), n)
}

/// How many brackets are open after `line`, and the triple quote that is.
fn after_line(line: &str, mut depth: i32, mut open: Option<&'static str>) -> (i32, Option<&'static str>)
{
    let mut rest = line;
    while let Some(ch) = rest.chars().next() {
        if let Some(q) = open {
            match rest.find(q) {
                Some(at) => {
                    rest = &rest[at + 3..];
                    open = None;
                    continue;
                }
                None => return (depth, open),
            }
        }
        if let Some(q) = ["\"\"\"", "'''"].into_iter().find(|q| rest.starts_with(q)) {
            open = Some(q);
            rest = &rest[3..];
            continue;
        }
        match ch {
            '#' => return (depth, None),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '"' | '\'' => {
                // to the end of this text
                let mut skip = false;
                let end = rest[1..].char_indices().find(|(_, c)| {
                    let hit = *c == ch && !skip;
                    skip = *c == '\\' && !skip;
                    hit
                });
                rest = end.map_or("", |(at, c)| &rest[1 + at + c.len_utf8()..]);
                continue;
            }
            _ => {}
        }
        rest = &rest[ch.len_utf8()..];
    }
    (depth, open)
}

/// One cell to write, with the number it ran as and what it showed.
pub struct CellOut<'a> {
    pub cell: &'a CodeCell,
    pub ran: Option<usize>,
    pub outputs: &'a [Output],
}

/// The notebook as a Jupyter file. `table` is the name of the table it ran on: the first cell reads it from a file, because
/// Jupyter has no open table.
pub fn write(cells: &[CellOut<'_>], table: &str) -> Result<String> {
    let mut list = vec![json!({"cell_type": "code", "id": "pivotry-setup", "metadata": {"tags": [SETUP_TAG]}, "execution_count": null, "outputs": [], "source": lines(&setup(table))})];
    for (i, c) in cells.iter().enumerate() {
        let id = format!("cell-{}", i + 1);
        list.push(match c.cell.kind {
            CellKind::Text => json!({"cell_type": "markdown", "id": id, "metadata": {}, "source": lines(&c.cell.text)}),
            CellKind::Code => json!({"cell_type": "code", "id": id, "metadata": {}, "execution_count": c.ran, "outputs": c.outputs.iter().map(output).collect::<Vec<_>>(), "source": lines(&c.cell.text)}),
        });
    }
    let v = json!({
        "cells": list,
        "metadata": {"kernelspec": {"display_name": "Python 3", "language": "python", "name": "python3"}, "language_info": {"name": "python"}},
        "nbformat": 4,
        "nbformat_minor": 5,
    });
    Ok(serde_json::to_string_pretty(&v).context("The notebook could not be written")? + "\n")
}

/// Text as Jupyter stores it: a list of lines, each with its line end.
fn lines(s: &str) -> Vec<&str> {
    s.split_inclusive('\n').collect()
}

fn output(o: &Output) -> Value {
    match o {
        Output::Text(t) => json!({"output_type": "stream", "name": "stdout", "text": lines(t)}),
        Output::Table { table: t, .. } => {
            let cell = |tag: &str, s: &str| format!("<{tag}>{}</{tag}>", s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"));
            let mut html = format!("<table><thead><tr>{}</tr></thead><tbody>", t.columns.iter().map(|c| cell("th", c)).collect::<String>());
            let mut plain = t.columns.join("\t");
            for r in &t.rows {
                html.push_str(&format!("<tr>{}</tr>", r.iter().map(|c| cell("td", c)).collect::<String>()));
                plain.push_str(&format!("\n{}", r.join("\t")));
            }
            html.push_str("</tbody></table>");
            if t.total_rows > t.rows.len() {
                html.push_str(&format!("<p>First {} of {} rows</p>", t.rows.len(), t.total_rows));
                plain.push_str(&format!("\nFirst {} of {} rows", t.rows.len(), t.total_rows));
            }
            json!({"output_type": "display_data", "metadata": {}, "data": {"text/html": [html], "text/plain": lines(&plain)}})
        }
        Output::Picture { picture: p, .. } => json!({"output_type": "display_data", "metadata": {"image/png": {"width": p.w / 2, "height": p.h / 2}}, "data": {"image/png": crate::templates::base64_encode(&p.png), "text/plain": ["<Figure>"]}}),
        Output::Error { message, trace, .. } => {
            let (name, value) = message.split_once(": ").unwrap_or(("Error", message));
            json!({"output_type": "error", "ename": name, "evalue": value, "traceback": if trace.is_empty() { vec![message.as_str()] } else { trace.lines().collect() }})
        }
    }
}

/// The cell that stands in for the app when the notebook is opened in Jupyter.
fn setup(table: &str) -> String {
    let name: String = table.chars().map(|c| if c.is_alphanumeric() || " -_.()".contains(c) { c } else { '_' }).collect();
    let file = serde_json::to_string(&format!("{name}.parquet")).unwrap_or_default();
    format!(
        r#"# Added by {app} so this notebook also runs in Jupyter. {app} leaves this cell out when it imports the file.
# In {app}, export the table as a Parquet file and put it next to this notebook.
import polars as pl

TABLE = {file}


class pivotry:
    @staticmethod
    def table(name=None):
        return pl.read_parquet(TABLE if name in (None, "self") else name + ".parquet")

    @staticmethod
    def output(result):
        display(result)

    @staticmethod
    def show(fig=None, data=None):
        import matplotlib.pyplot as plt
        fig = fig or plt.gcf()
        display(fig)
        plt.close(fig)


microparquet = pivotry
df = pivotry.table()"#,
        app = crate::edition::APP_NAME
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::python::Picture;
    use crate::sql_run::SqlPreview;

    #[test]
    fn a_notebook_goes_out_and_comes_back() {
        let cells = [CodeCell::note("# Totals\nby branch"), CodeCell::code("print('a < b')\ndf.head()"), CodeCell::code("1/0")];
        let table = SqlPreview { columns: vec!["Branch".into()], numeric: vec![false], rows: vec![vec!["A<B".into()]], total_rows: 9, millis: 0 };
        let out = [Output::Text("a < b\n".into()), Output::Table { table, keep: None }, Output::Picture { picture: Picture { png: vec![1, 2, 3], w: 20, h: 10 }, keep: None }];
        let err = [Output::Error { line: Some(1), message: "ZeroDivisionError: division by zero".into(), trace: String::new() }];
        let text = write(&[CellOut { cell: &cells[0], ran: None, outputs: &[] }, CellOut { cell: &cells[1], ran: Some(1), outputs: &out }, CellOut { cell: &cells[2], ran: Some(2), outputs: &err }], "Loans: Oct").unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["cells"].as_array().unwrap().len(), 4, "the set-up cell and the three");
        assert!(v["cells"][0]["source"].to_string().contains("Loans_ Oct.parquet"));
        assert_eq!(v["cells"][2]["execution_count"], 1);
        assert_eq!(v["cells"][2]["outputs"][2]["data"]["image/png"], "AQID");
        assert!(v["cells"][2]["outputs"][1]["data"]["text/html"].to_string().contains("A&lt;B"));
        assert_eq!(v["cells"][3]["outputs"][0]["ename"], "ZeroDivisionError");
        assert_eq!(read(&text).unwrap(), (cells.to_vec(), None), "the set-up cell and the outputs are left out");
    }

    #[test]
    fn jupyter_commands_become_comments_and_other_files_are_refused() {
        let nb = |cells: Value| json!({"nbformat": 4, "nbformat_minor": 2, "metadata": {}, "cells": cells}).to_string();
        let (cells, note) = read(&nb(json!([{"cell_type": "code", "source": ["%matplotlib inline\n", "x = (7\n", "% 4)\n", "s = \"\"\"\n", "!keep\n", "\"\"\"\n", "if x:\n", "    !pip install a"]}, {"cell_type": "raw", "source": "note"}]))).unwrap();
        assert_eq!(cells[0].text, "# %matplotlib inline\nx = (7\n% 4)\ns = \"\"\"\n!keep\n\"\"\"\nif x:\n    # !pip install a");
        assert_eq!(cells[1], CodeCell::note("note"));
        assert!(note.unwrap().starts_with("2 lines"));
        for (text, says) in [
            ("x = 1".to_string(), "not a Jupyter notebook"),
            (json!({"nbformat": 3, "worksheets": []}).to_string(), "old format 3"),
            (json!({"nbformat": 4, "metadata": {"kernelspec": {"language": "R"}}, "cells": []}).to_string(), "written in R"),
            (nb(json!([])), "no cells"),
            (nb(json!([{"cell_type": "chart", "source": ""}])), "Cell 1"),
        ] {
            let e = read(&text).unwrap_err().to_string();
            assert!(e.contains(says), "{e}");
        }
    }
}
