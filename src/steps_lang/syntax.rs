//! v6 E1: the text form of the step language: reading a line into a call, and writing values back.
//!
//! A call is `Page.Command(arg, arg, name = value, …)`. Values are text in double quotes (JSON escapes), numbers, `true`,
//! `false`, `none`, lists `[a, b]`, records `{name = value, …}` and the word `Prev` (the table of the step before).
//! `//` starts a note that runs to the end of the line. This module knows nothing about steps; `steps_lang` maps calls to them.

use serde_json::{Map, Number, Value};

/// A value as written. `Word` is a bare name such as `Prev`.
#[derive(Clone, Debug, PartialEq)]
pub enum Lit {
    Value(Value),
    Word(String),
}

/// One argument: `name = value`, or a value by its place.
#[derive(Clone, Debug, PartialEq)]
pub struct Arg {
    pub name: Option<String>,
    pub value: Lit,
}

/// One command as written, with the line it starts on (from 1).
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub command: String,
    pub args: Vec<Arg>,
    pub line: usize,
}

struct Reader<'a> {
    text: &'a str,
    pos: usize,
}

fn is_word_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

impl<'a> Reader<'a> {
    fn line(&self) -> usize {
        self.text[..self.pos].matches('\n').count() + 1
    }

    fn fail<T>(&self, what: impl std::fmt::Display) -> anyhow::Result<T> {
        anyhow::bail!("Line {}: {}", self.line(), what)
    }

    fn peek(&self) -> Option<char> {
        self.text[self.pos..].chars().next()
    }

    /// Skips spaces, line ends and `//` notes.
    fn skip_space(&mut self) {
        loop {
            let rest = &self.text[self.pos..];
            let trimmed = rest.trim_start();
            self.pos += rest.len() - trimmed.len();
            if trimmed.starts_with("//") {
                self.pos += trimmed.find('\n').unwrap_or(trimmed.len());
            } else {
                return;
            }
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.skip_space();
        if self.peek() == Some(c) {
            self.pos += c.len_utf8();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, c: char, after: &str) -> anyhow::Result<()> {
        if self.eat(c) {
            Ok(())
        } else {
            let found = self.peek().map_or("the end of the text".to_string(), |f| format!("'{f}'"));
            self.fail(format!("expected '{c}' {after}, found {found}."))
        }
    }

    fn word(&mut self) -> Option<String> {
        self.skip_space();
        let rest = &self.text[self.pos..];
        if !rest.chars().next().is_some_and(is_word_start) {
            return None;
        }
        let n = rest.find(|c: char| !is_word_char(c)).unwrap_or(rest.len());
        self.pos += n;
        Some(rest[..n].to_string())
    }

    /// A text in double quotes, with JSON escapes (`\"`, `\\`, `\n`, `\u00e9` …).
    fn string(&mut self) -> anyhow::Result<String> {
        let start = self.pos;
        let bytes = self.text.as_bytes();
        let mut i = start + 1;
        while i < bytes.len() {
            match bytes[i] {
                b'\\' => i += 2,
                b'"' => {
                    let raw = &self.text[start..=i];
                    self.pos = i + 1;
                    return serde_json::from_str::<String>(raw).or_else(|e| self.fail(format!("the text {raw} has a wrong escape ({e}). A backslash is written twice, so a file's location is \"C:\\\\Reports\\\\logo.png\" (or \"C:/Reports/logo.png\").")));
                }
                b'\n' => break,
                _ => i += 1,
            }
        }
        self.fail("a text is not closed: add the closing \" on the same line (write a line break inside text as \\n).")
    }

    fn number(&mut self) -> anyhow::Result<Number> {
        let rest = &self.text[self.pos..];
        let n = rest
            .char_indices()
            .find(|&(i, c)| !(c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E') || (matches!(c, '-' | '+') && (i == 0 || matches!(rest.as_bytes()[i - 1], b'e' | b'E')))))
            .map_or(rest.len(), |(i, _)| i);
        let raw = &rest[..n];
        match serde_json::from_str::<Number>(raw) {
            Ok(num) => {
                self.pos += n;
                Ok(num)
            }
            Err(_) => self.fail(format!("'{raw}' is not a number. Write numbers like 2, -0.5 or 2099558191.43 (no commas).")),
        }
    }

    fn value(&mut self) -> anyhow::Result<Lit> {
        self.skip_space();
        match self.peek() {
            Some('"') => Ok(Lit::Value(Value::String(self.string()?))),
            Some(c) if c.is_ascii_digit() || c == '-' => Ok(Lit::Value(Value::Number(self.number()?))),
            Some('[') => {
                self.pos += 1;
                let mut items = Vec::new();
                while !self.eat(']') {
                    match self.value()? {
                        Lit::Value(v) => items.push(v),
                        Lit::Word(w) => return self.fail(format!("'{w}' cannot be in a list. Put text in double quotes.")),
                    }
                    if !self.eat(',') {
                        self.expect(']', "to close the list")?;
                        break;
                    }
                }
                Ok(Lit::Value(Value::Array(items)))
            }
            Some('{') => {
                self.pos += 1;
                let mut map = Map::new();
                while !self.eat('}') {
                    self.skip_space();
                    let key = if self.peek() == Some('"') {
                        self.string()?
                    } else {
                        match self.word() {
                            Some(w) => w,
                            None => return self.fail("expected a name in the record ({name = value, …})."),
                        }
                    };
                    self.expect('=', &format!("after '{key}' in the record"))?;
                    let v = match self.value()? {
                        Lit::Value(v) => v,
                        Lit::Word(w) => return self.fail(format!("'{w}' cannot be in a record. Put text in double quotes.")),
                    };
                    if map.insert(key.clone(), v).is_some() {
                        return self.fail(format!("'{key}' is given twice in the record."));
                    }
                    if !self.eat(',') {
                        self.expect('}', "to close the record")?;
                        break;
                    }
                }
                Ok(Lit::Value(Value::Object(map)))
            }
            Some(c) if is_word_start(c) => {
                let w = self.word().unwrap_or_default();
                Ok(match w.as_str() {
                    "true" => Lit::Value(Value::Bool(true)),
                    "false" => Lit::Value(Value::Bool(false)),
                    "none" => Lit::Value(Value::Null),
                    _ => Lit::Word(w),
                })
            }
            Some(c) => self.fail(format!("'{c}' cannot start a value. Values are \"text\", numbers, true, false, none, [lists] or {{records}}.")),
            None => self.fail("the text ends where a value was expected."),
        }
    }

    fn call(&mut self) -> anyhow::Result<Call> {
        self.skip_space();
        let line = self.line();
        let Some(page) = self.word() else {
            let found: String = self.text[self.pos..].chars().take(20).collect();
            return self.fail(format!("expected a command like Table.Round(…), found '{found}'."));
        };
        if !self.eat('.') {
            return self.fail(format!("'{page}' is not a command. Commands are written Page.Command(…), e.g. Table.Round(Prev, \"Balance\", 2)."));
        }
        let Some(name) = self.word() else {
            return self.fail(format!("expected a command name after '{page}.'."));
        };
        let command = format!("{page}.{name}");
        self.expect('(', &format!("after {command}"))?;
        let mut args = Vec::new();
        while !self.eat(')') {
            // `name = value` or a value by its place
            let save = self.pos;
            let mut arg = None;
            if let Some(w) = self.word() {
                if self.eat('=') {
                    arg = Some(Arg { name: Some(w), value: self.value()? });
                } else {
                    self.pos = save;
                }
            }
            let arg = match arg {
                Some(a) => a,
                None => Arg { name: None, value: self.value()? },
            };
            args.push(arg);
            if !self.eat(',') {
                self.expect(')', &format!("to close {command}( … )"))?;
                break;
            }
        }
        Ok(Call { command, args, line })
    }
}

/// Reads every call in `text`, one after another (a call may run over several lines).
pub fn read_calls(text: &str) -> anyhow::Result<Vec<Call>> {
    let mut r = Reader { text, pos: 0 };
    let mut calls = Vec::new();
    loop {
        r.skip_space();
        if r.pos >= text.len() {
            return Ok(calls);
        }
        calls.push(r.call()?);
    }
}

/// The calls that can be read while the text is being typed: a line with a mistake is skipped instead of stopping. Only for
/// showing step numbers; running or saving always uses `read_calls`.
pub fn read_calls_while_typing(text: &str) -> Vec<Call> {
    let mut r = Reader { text, pos: 0 };
    let mut calls = Vec::new();
    loop {
        r.skip_space();
        if r.pos >= text.len() {
            return calls;
        }
        let from = r.pos;
        match r.call() {
            Ok(c) => calls.push(c),
            Err(_) => r.pos = text[from..].find('\n').map_or(text.len(), |n| from + n + 1),
        }
    }
}

/// True when `s` can be written without quotes as a record name.
fn is_plain_name(s: &str) -> bool {
    s.chars().next().is_some_and(is_word_start) && s.chars().all(is_word_char) && !matches!(s, "true" | "false" | "none")
}

/// Writes a value the way `read_calls` reads it back to the same value.
pub fn write_value(v: &Value) -> String {
    match v {
        Value::Null => "none".to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => Value::String(s.clone()).to_string(),
        Value::Array(items) => format!("[{}]", items.iter().map(write_value).collect::<Vec<_>>().join(", ")),
        Value::Object(map) => {
            let fields: Vec<String> = map
                .iter()
                .map(|(k, v)| {
                    let key = if is_plain_name(k) { k.clone() } else { Value::String(k.clone()).to_string() };
                    format!("{key} = {}", write_value(v))
                })
                .collect();
            format!("{{{}}}", fields.join(", "))
        }
    }
}

/// Reads one value on its own (a default in the guide, for example).
pub fn read_value(text: &str) -> anyhow::Result<Value> {
    let mut r = Reader { text, pos: 0 };
    let v = r.value()?;
    r.skip_space();
    if r.pos < text.len() {
        return r.fail(format!("unexpected text after the value: '{}'.", &text[r.pos..]));
    }
    match v {
        Lit::Value(v) => Ok(v),
        Lit::Word(w) => r.fail(format!("'{w}' is not a value. Put text in double quotes.")),
    }
}
