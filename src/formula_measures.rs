//! OB3d — DAX-Style Formula Measures (Parser, Filter-Context Evaluator, Memoized Cache).
//!
//! Supports:
//! - Base aggregations: `SUM(col)`, `AVG(col)`, `MIN(col)`, `MAX(col)`, `COUNT(col)`
//! - Measure references: `[MeasureName]` (resolved recursively with cycle detection)
//! - R11: weighted average `WAVG(rate, weight)` (sum of rate × weight over the sum of the weights; no rate when the weights have
//!   both signs or add up to 0), as MicroParquet weights a rate by its balance
//! - R11: columns of a linked lookup table, `'Branch master'[Region]` or `Branches[Region]`: the formula follows the model's link
//!   from the measure's table, "(no match)" for a key with no lookup row; a lookup whose key repeats is refused
//! - Arithmetic: `+`, `-`, `*`, `/`, unary `-`, parentheses, numeric literals
//! - Safe divide: `DIVIDE(num, den)` (returns explicit `DivideByZero` reason) or
//!   `DIVIDE(num, den, fallback)`
//! - Filter context modification: `CALCULATE(expr, filter1, filter2, ...)` where each
//!   filter is either:
//!   - Fixed equality filter: `Region = "Dhaka"` (or bare `Region = Dhaka`)
//!   - Filter removal: `ALL(Region)` (removes filter on `Region`) or `ALL()` (clears all filters)
//! - Ranking: `RANK(expr, col)` (1-based descending competition rank across all distinct
//!   values of `col` in the outer context)
//! - Running total: `RUNNING_TOTAL(expr, order_col)` (cumulative sum of `expr` for all
//!   distinct `order_col <= current_value` sorted lexicographically/chronologically)
//!
//! Performance: `FormulaEvalCache` memoizes every `(canonical_expr, filter_context)` pair
//! so `ALL(Region)` on a deep pivot is evaluated once instead of once per cell.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::merged_rows;
use anyhow::{anyhow, bail, Context, Result};
use polars::prelude::*;
use serde::{Deserialize, Serialize};

/// Filter context for a single pivot/chart cell: maps column name -> exact cell value.
pub type FilterContext = BTreeMap<String, String>;

/// Result of evaluating a formula in a filter context.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EvalValue {
    Number(f64),
    /// Explicit explanation when a safe divide hits zero or a cell has no matching rows.
    Blank { reason: String },
}

impl EvalValue {
    pub fn as_number(&self) -> Option<f64> {
        match self {
            EvalValue::Number(v) => Some(*v),
            EvalValue::Blank { .. } => None,
        }
    }

    pub fn reason(&self) -> Option<&str> {
        match self {
            EvalValue::Blank { reason } => Some(reason.as_str()),
            EvalValue::Number(_) => None,
        }
    }
}

/// Filter modifier inside `CALCULATE(...)`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FilterMod {
    /// Fix `column = value`.
    Equals { column: String, value: String },
    /// Remove any filter on `column`.
    AllColumn(String),
    /// Remove all filters in the current context.
    AllTable,
}

/// Binary arithmetic operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
}

/// Base aggregation function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AggFn {
    Sum,
    Avg,
    Min,
    Max,
    Count,
}

/// Parsed formula AST.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FormulaExpr {
    Number(f64),
    MeasureRef(String),
    Agg { func: AggFn, column: String },
    /// R11: the weighted average of `column` by `weight`.
    WAvg { column: String, weight: String },
    UnaryNeg(Box<FormulaExpr>),
    Binary { op: BinOp, left: Box<FormulaExpr>, right: Box<FormulaExpr> },
    Divide { num: Box<FormulaExpr>, den: Box<FormulaExpr>, alt: Option<Box<FormulaExpr>> },
    Calculate { expr: Box<FormulaExpr>, mods: Vec<FilterMod> },
    Rank { expr: Box<FormulaExpr>, column: String },
    RunningTotal { expr: Box<FormulaExpr>, order_column: String },
}

// ---------------------------------------------------------------------------
// Tokenizer & Recursive-Descent Parser
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Ident(String),
    Str(String),
    BracketIdent(String),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
    Comma,
    Eq,
}

fn tokenize(input: &str) -> Result<Vec<Token>> {
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut tokens = Vec::new();
    while i < bytes.len() {
        let ch = bytes[i] as char;
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        match ch {
            '+' => { tokens.push(Token::Plus); i += 1; }
            '-' => { tokens.push(Token::Minus); i += 1; }
            '*' => { tokens.push(Token::Star); i += 1; }
            '/' => { tokens.push(Token::Slash); i += 1; }
            '(' => { tokens.push(Token::LParen); i += 1; }
            ')' => { tokens.push(Token::RParen); i += 1; }
            ',' => { tokens.push(Token::Comma); i += 1; }
            '=' => { tokens.push(Token::Eq); i += 1; }
            '"' | '\'' => {
                let quote = bytes[i];
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                if i >= bytes.len() {
                    bail!("Unterminated string literal starting at byte {}", start);
                }
                tokens.push(Token::Str(input[start..i].to_string()));
                i += 1;
            }
            '[' => {
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i] != b']' {
                    i += 1;
                }
                if i >= bytes.len() {
                    bail!("Unterminated measure reference '[' at byte {}", start);
                }
                let name = input[start..i].trim().to_string();
                if name.is_empty() {
                    bail!("Empty measure reference '[]' at byte {}", start);
                }
                tokens.push(Token::BracketIdent(name));
                i += 1;
            }
            c if c.is_ascii_digit() || c == '.' => {
                let start = i;
                while i < bytes.len() && ((bytes[i] as char).is_ascii_digit() || bytes[i] == b'.') {
                    i += 1;
                }
                let val: f64 = input[start..i]
                    .parse()
                    .map_err(|_| anyhow!("Invalid number '{}' at byte {}", &input[start..i], start))?;
                tokens.push(Token::Number(val));
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let start = i;
                while i < bytes.len()
                    && ((bytes[i] as char).is_ascii_alphanumeric() || bytes[i] == b'_')
                {
                    i += 1;
                }
                tokens.push(Token::Ident(input[start..i].to_string()));
            }
            other => bail!("Unexpected character '{}' at byte {}", other, i),
        }
    }
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let t = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(t)
        } else {
            None
        }
    }

    fn expect(&mut self, expected: Token) -> Result<()> {
        match self.next() {
            Some(t) if t == expected => Ok(()),
            other => bail!("Expected {:?}, found {:?}", expected, other),
        }
    }

    fn parse_expr(&mut self) -> Result<FormulaExpr> {
        self.parse_add_sub()
    }

    fn parse_add_sub(&mut self) -> Result<FormulaExpr> {
        let mut lhs = self.parse_mul_div()?;
        while let Some(tok) = self.peek() {
            let op = match tok {
                Token::Plus => BinOp::Add,
                Token::Minus => BinOp::Sub,
                _ => break,
            };
            self.next();
            let rhs = self.parse_mul_div()?;
            lhs = FormulaExpr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_mul_div(&mut self) -> Result<FormulaExpr> {
        let mut lhs = self.parse_unary()?;
        while let Some(tok) = self.peek() {
            let op = match tok {
                Token::Star => BinOp::Mul,
                Token::Slash => BinOp::Div,
                _ => break,
            };
            self.next();
            let rhs = self.parse_unary()?;
            lhs = FormulaExpr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<FormulaExpr> {
        if matches!(self.peek(), Some(Token::Minus)) {
            self.next();
            let inner = self.parse_unary()?;
            return Ok(FormulaExpr::UnaryNeg(Box::new(inner)));
        }
        self.parse_primary()
    }

    fn parse_col_ident(&mut self) -> Result<String> {
        match self.next() {
            Some(Token::Ident(s)) | Some(Token::Str(s)) => Ok(self.linked_column(s)),
            Some(Token::BracketIdent(s)) => Ok(s),
            other => bail!("Expected column name, found {:?}", other),
        }
    }

    /// R11: `Table[Column]` or `'Table'[Column]` is the column of a linked lookup table, held as "Table · Column" (the name a
    /// lookup field has everywhere else); a name with no `[...]` after it is a column of the measure's own table.
    fn linked_column(&mut self, table: String) -> String {
        if let Some(Token::BracketIdent(c)) = self.peek().cloned() {
            self.next();
            return crate::model::field_name(table.trim(), &c);
        }
        table
    }

    fn parse_primary(&mut self) -> Result<FormulaExpr> {
        match self.next() {
            Some(Token::Number(n)) => Ok(FormulaExpr::Number(n)),
            Some(Token::BracketIdent(name)) => Ok(FormulaExpr::MeasureRef(name)),
            Some(Token::LParen) => {
                let inner = self.parse_expr()?;
                self.expect(Token::RParen)?;
                Ok(inner)
            }
            Some(Token::Ident(name)) => {
                let upper = name.to_ascii_uppercase();
                self.expect(Token::LParen)?;
                match upper.as_str() {
                    "SUM" | "AVG" | "AVERAGE" | "MIN" | "MAX" | "COUNT" => {
                        let col = self.parse_col_ident()?;
                        self.expect(Token::RParen)?;
                        let func = match upper.as_str() {
                            "SUM" => AggFn::Sum,
                            "AVG" | "AVERAGE" => AggFn::Avg,
                            "MIN" => AggFn::Min,
                            "MAX" => AggFn::Max,
                            _ => AggFn::Count,
                        };
                        Ok(FormulaExpr::Agg { func, column: col })
                    }
                    "WAVG" | "WEIGHTED_AVG" => {
                        let column = self.parse_col_ident()?;
                        if !matches!(self.peek(), Some(Token::Comma)) {
                            bail!("WAVG needs a rate and its weight: WAVG(Rate, Balance)");
                        }
                        self.next();
                        let weight = self.parse_col_ident()?;
                        self.expect(Token::RParen)?;
                        Ok(FormulaExpr::WAvg { column, weight })
                    }
                    "DIVIDE" => {
                        let num = self.parse_expr()?;
                        self.expect(Token::Comma)?;
                        let den = self.parse_expr()?;
                        let alt = if matches!(self.peek(), Some(Token::Comma)) {
                            self.next();
                            Some(Box::new(self.parse_expr()?))
                        } else {
                            None
                        };
                        self.expect(Token::RParen)?;
                        Ok(FormulaExpr::Divide {
                            num: Box::new(num),
                            den: Box::new(den),
                            alt,
                        })
                    }
                    "CALCULATE" => {
                        let expr = self.parse_expr()?;
                        let mut mods = Vec::new();
                        while matches!(self.peek(), Some(Token::Comma)) {
                            self.next();
                            mods.push(self.parse_filter_mod()?);
                        }
                        self.expect(Token::RParen)?;
                        Ok(FormulaExpr::Calculate {
                            expr: Box::new(expr),
                            mods,
                        })
                    }
                    "RANK" | "RANKX" => {
                        let expr = self.parse_expr()?;
                        self.expect(Token::Comma)?;
                        let column = self.parse_col_ident()?;
                        self.expect(Token::RParen)?;
                        Ok(FormulaExpr::Rank {
                            expr: Box::new(expr),
                            column,
                        })
                    }
                    "RUNNING_TOTAL" => {
                        let expr = self.parse_expr()?;
                        self.expect(Token::Comma)?;
                        let order_column = self.parse_col_ident()?;
                        self.expect(Token::RParen)?;
                        Ok(FormulaExpr::RunningTotal {
                            expr: Box::new(expr),
                            order_column,
                        })
                    }
                    _ => bail!("Unknown formula function '{}'", name),
                }
            }
            other => bail!("Unexpected token {:?} in formula", other),
        }
    }

    fn parse_filter_mod(&mut self) -> Result<FilterMod> {
        let first = match self.next() {
            Some(Token::Ident(s)) => s,
            // R11: 'Branch master'[Region] = "Dhaka"
            Some(Token::Str(s)) if matches!(self.peek(), Some(Token::BracketIdent(_))) => s,
            _ => bail!("Expected filter expression (e.g. Region = \"Dhaka\" or ALL(Region))"),
        };
        let first = if first.eq_ignore_ascii_case("ALL") { first } else { self.linked_column(first) };
        if first.eq_ignore_ascii_case("ALL") && matches!(self.peek(), Some(Token::LParen)) {
            self.next();
            if matches!(self.peek(), Some(Token::RParen)) {
                self.next();
                return Ok(FilterMod::AllTable);
            }
            let col = self.parse_col_ident()?;
            self.expect(Token::RParen)?;
            return Ok(FilterMod::AllColumn(col));
        }
        self.expect(Token::Eq)?;
        let val = match self.next() {
            Some(Token::Str(s)) | Some(Token::Ident(s)) => s,
            Some(Token::Number(n)) => n.to_string(),
            other => bail!("Expected filter value after '=', found {:?}", other),
        };
        Ok(FilterMod::Equals {
            column: first,
            value: val,
        })
    }
}

/// Parse a DAX-style formula string into a `FormulaExpr`.
pub fn parse_formula(input: &str) -> Result<FormulaExpr> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        bail!("Formula is empty");
    }
    let mut parser = Parser { tokens, pos: 0 };
    let expr = parser.parse_expr()?;
    if parser.pos < parser.tokens.len() {
        bail!("Unexpected trailing token {:?}", parser.tokens[parser.pos]);
    }
    Ok(expr)
}

// ---------------------------------------------------------------------------
// Memoized Filter-Context Evaluator
// ---------------------------------------------------------------------------

/// Named formula-measure library plus a memoized evaluation cache.
#[derive(Debug, Default)]
pub struct FormulaEngine {
    /// Named measures: `name -> parsed AST`.
    pub measures: BTreeMap<String, FormulaExpr>,
    /// Cache keyed by `(canonical_json_expr, sorted_context)` -> `EvalValue`.
    cache: BTreeMap<(String, FilterContext), EvalValue>,
    /// Single-pass Polars `group_by` cache keyed by `(agg_fn, target_col, sorted_ctx_cols)`
    /// mapping `sorted_ctx_vals -> EvalValue`. Avoids re-filtering the whole DataFrame per cell.
    agg_group_cache: HashMap<(AggFn, String, Vec<String>), HashMap<Vec<String>, EvalValue>>,
    /// R11: the same for `WAVG`, keyed by `(rate_col, weight_col, sorted_ctx_cols)`.
    wavg_group_cache: HashMap<(String, String, Vec<String>), HashMap<Vec<String>, EvalValue>>,
    /// Cached 1-based competition ranks keyed by `(expr_key, rank_col, outer_ctx)` -> `(peer_val -> rank)`.
    rank_cache: BTreeMap<(String, String, FilterContext), (HashMap<String, f64>, Vec<f64>)>,
    /// Cached prefix sums keyed by `(expr_key, order_col, outer_ctx)` -> `(order_val -> running_total)`.
    running_total_cache: BTreeMap<(String, String, FilterContext), HashMap<String, f64>>,
    /// The table the caches belong to. It is kept (its columns are shared, not copied), so that no other table can come to stand
    /// at the same address and be taken for it.
    cached_df: Option<DataFrame>,
    /// Number of cache hits (useful for performance diagnostics & tests).
    pub cache_hits: usize,
    /// Number of cache misses (actual DataFrame evaluations).
    pub cache_misses: usize,
}

impl Clone for FormulaEngine {
    fn clone(&self) -> Self {
        Self {
            measures: self.measures.clone(),
            ..Self::default()
        }
    }
}

/// True when both are the same table: the same columns, by name and by the memory they stand in. Both must be alive.
fn same_table(a: &DataFrame, b: &DataFrame) -> bool {
    let at = |c: &Series| c.chunks().iter().map(|x| x.as_ref() as *const _ as *const () as usize).collect::<Vec<_>>();
    a.height() == b.height() && a.width() == b.width() && a.get_columns().iter().zip(b.get_columns()).all(|(x, y)| x.name() == y.name() && at(x) == at(y))
}

impl FormulaEngine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse and register a named formula measure.
    pub fn define(&mut self, name: impl Into<String>, formula: &str) -> Result<()> {
        let ast = parse_formula(formula)?;
        self.measures.insert(name.into(), ast);
        self.clear_cache();
        Ok(())
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
        self.agg_group_cache.clear();
        self.wavg_group_cache.clear();
        self.rank_cache.clear();
        self.running_total_cache.clear();
        self.cached_df = None;
        self.cache_hits = 0;
        self.cache_misses = 0;
    }

    fn ensure_df_cache(&mut self, df: &DataFrame) {
        if !self.cached_df.as_ref().is_some_and(|c| same_table(c, df)) {
            self.cache.clear();
            self.agg_group_cache.clear();
            self.wavg_group_cache.clear();
            self.rank_cache.clear();
            self.running_total_cache.clear();
            self.cached_df = Some(df.clone());
        }
    }

    /// Evaluate a parsed `FormulaExpr` on `df` under `ctx` with memoization.
    pub fn eval(
        &mut self,
        df: &DataFrame,
        expr: &FormulaExpr,
        ctx: &FilterContext,
    ) -> Result<EvalValue> {
        self.ensure_df_cache(df);
        let mut visiting = BTreeSet::new();
        self.eval_inner(df, expr, ctx, &mut visiting)
    }

    /// Convenience: parse and evaluate a formula string directly.
    pub fn eval_str(
        &mut self,
        df: &DataFrame,
        formula: &str,
        ctx: &FilterContext,
    ) -> Result<EvalValue> {
        let expr = parse_formula(formula)?;
        self.eval(df, &expr, ctx)
    }


    fn eval_agg_cached(
        &mut self,
        df: &DataFrame,
        func: AggFn,
        column: &str,
        ctx: &FilterContext,
    ) -> Result<EvalValue> {
        if ctx.is_empty() {
            return eval_agg_unfiltered(df, func, column);
        }
        let ctx_cols: Vec<String> = ctx.keys().cloned().collect();
        let group_key = (func, column.to_string(), ctx_cols.clone());
        if !self.agg_group_cache.contains_key(&group_key) {
            let table = compute_grouped_agg(df, func, column, &ctx_cols)?;
            self.agg_group_cache.insert(group_key.clone(), table);
        }
        let ctx_vals: Vec<String> = ctx.values().cloned().collect();
        if let Some(val) = self
            .agg_group_cache
            .get(&group_key)
            .and_then(|m| m.get(&ctx_vals))
        {
            Ok(val.clone())
        } else {
            Ok(EvalValue::Blank {
                reason: format!("No rows match filter context for '{}'", column),
            })
        }
    }

    fn eval_wavg_cached(&mut self, df: &DataFrame, column: &str, weight: &str, ctx: &FilterContext) -> Result<EvalValue> {
        let ctx_cols: Vec<String> = ctx.keys().cloned().collect();
        let key = (column.to_string(), weight.to_string(), ctx_cols.clone());
        if !self.wavg_group_cache.contains_key(&key) {
            let table = compute_grouped_wavg(df, column, weight, &ctx_cols)?;
            self.wavg_group_cache.insert(key.clone(), table);
        }
        let ctx_vals: Vec<String> = ctx.values().cloned().collect();
        Ok(self.wavg_group_cache.get(&key).and_then(|m| m.get(&ctx_vals)).cloned().unwrap_or_else(|| EvalValue::Blank { reason: format!("No rows match filter context for '{}'", column) }))
    }

    fn eval_inner(
        &mut self,
        df: &DataFrame,
        expr: &FormulaExpr,
        ctx: &FilterContext,
        visiting: &mut BTreeSet<String>,
    ) -> Result<EvalValue> {
        let key_expr = serde_json::to_string(expr)?;
        let cache_key = (key_expr, ctx.clone());
        if let Some(cached) = self.cache.get(&cache_key) {
            self.cache_hits += 1;
            return Ok(cached.clone());
        }
        self.cache_misses += 1;

        let val = match expr {
            FormulaExpr::Number(n) => EvalValue::Number(*n),
            FormulaExpr::MeasureRef(name) => {
                if !visiting.insert(name.clone()) {
                    bail!("Circular measure reference detected: [{}]", name);
                }
                let target = self
                    .measures
                    .get(name)
                    .cloned()
                    .ok_or_else(|| anyhow!("Unknown measure [{}]", name))?;
                let res = self.eval_inner(df, &target, ctx, visiting);
                visiting.remove(name);
                res?
            }
            FormulaExpr::Agg { func, column } => self.eval_agg_cached(df, *func, column, ctx)?,
            FormulaExpr::WAvg { column, weight } => self.eval_wavg_cached(df, column, weight, ctx)?,
            FormulaExpr::UnaryNeg(inner) => match self.eval_inner(df, inner, ctx, visiting)? {
                EvalValue::Number(v) => EvalValue::Number(-v),
                blank => blank,
            },
            FormulaExpr::Binary { op, left, right } => {
                let lv = self.eval_inner(df, left, ctx, visiting)?;
                let rv = self.eval_inner(df, right, ctx, visiting)?;
                match (op, lv, rv) {
                    // Power BI / DAX semantics: BLANK is treated as 0 in addition and subtraction
                    // when the other operand is a number; BLANK + BLANK stays BLANK.
                    (BinOp::Add, EvalValue::Blank { .. }, EvalValue::Number(b)) => {
                        EvalValue::Number(b)
                    }
                    (BinOp::Add, EvalValue::Number(a), EvalValue::Blank { .. }) => {
                        EvalValue::Number(a)
                    }
                    (BinOp::Sub, EvalValue::Blank { .. }, EvalValue::Number(b)) => {
                        EvalValue::Number(-b)
                    }
                    (BinOp::Sub, EvalValue::Number(a), EvalValue::Blank { .. }) => {
                        EvalValue::Number(a)
                    }
                    (_, EvalValue::Blank { reason }, _) | (_, _, EvalValue::Blank { reason }) => {
                        EvalValue::Blank { reason }
                    }
                    (op, EvalValue::Number(a), EvalValue::Number(b)) => match op {
                        BinOp::Add => EvalValue::Number(a + b),
                        BinOp::Sub => EvalValue::Number(a - b),
                        BinOp::Mul => EvalValue::Number(a * b),
                        BinOp::Div => {
                            if b.abs() < 1e-15 {
                                EvalValue::Blank {
                                    reason: "Cannot divide by zero (denominator evaluated to 0)"
                                        .into(),
                                }
                            } else {
                                EvalValue::Number(a / b)
                            }
                        }
                    },
                }
            }
            FormulaExpr::Divide { num, den, alt } => {
                let nv = self.eval_inner(df, num, ctx, visiting)?;
                let dv = self.eval_inner(df, den, ctx, visiting)?;
                match (nv, dv) {
                    (EvalValue::Number(a), EvalValue::Number(b)) if b.abs() >= 1e-15 => {
                        EvalValue::Number(a / b)
                    }
                    (_, EvalValue::Number(_)) => {
                        if let Some(alt_expr) = alt {
                            self.eval_inner(df, alt_expr, ctx, visiting)?
                        } else {
                            EvalValue::Blank {
                                reason: "DIVIDE: denominator is 0 in current filter context".into(),
                            }
                        }
                    }
                    (EvalValue::Blank { reason }, _) | (_, EvalValue::Blank { reason }) => {
                        if let Some(alt_expr) = alt {
                            self.eval_inner(df, alt_expr, ctx, visiting)?
                        } else {
                            EvalValue::Blank { reason }
                        }
                    }
                }
            }
            FormulaExpr::Calculate { expr: inner, mods } => {
                let mut new_ctx = ctx.clone();
                for m in mods {
                    match m {
                        FilterMod::Equals { column, value } => {
                            new_ctx.insert(column.clone(), value.clone());
                        }
                        FilterMod::AllColumn(column) => {
                            new_ctx.remove(column);
                        }
                        FilterMod::AllTable => {
                            new_ctx.clear();
                        }
                    }
                }
                self.eval_inner(df, inner, &new_ctx, visiting)?
            }
            FormulaExpr::Rank { expr: inner, column } => {
                let mut outer_ctx = ctx.clone();
                outer_ctx.remove(column);
                let inner_key = serde_json::to_string(inner)?;
                let rkey = (inner_key, column.clone(), outer_ctx.clone());

                if !self.rank_cache.contains_key(&rkey) {
                    let peers = distinct_column_values(df, column, &outer_ctx)?;
                    let mut scored: Vec<(String, f64)> = Vec::with_capacity(peers.len());
                    for p in peers {
                        let mut peer_ctx = outer_ctx.clone();
                        peer_ctx.insert(column.clone(), p.clone());
                        if let Some(pv) =
                            self.eval_inner(df, inner, &peer_ctx, visiting)?.as_number()
                        {
                            scored.push((p, pv));
                        }
                    }
                    scored.sort_by(|a, b| {
                        b.1.partial_cmp(&a.1)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    });
                    let mut rank_map = HashMap::with_capacity(scored.len());
                    let mut sorted_vals = Vec::with_capacity(scored.len());
                    let mut i = 0usize;
                    while i < scored.len() {
                        let v = scored[i].1;
                        let rank = (i + 1) as f64;
                        let mut j = i;
                        while j < scored.len() && (scored[j].1 - v).abs() <= 1e-12 {
                            rank_map.insert(scored[j].0.clone(), rank);
                            sorted_vals.push(scored[j].1);
                            j += 1;
                        }
                        i = j;
                    }
                    self.rank_cache.insert(rkey.clone(), (rank_map, sorted_vals));
                }

                if let Some(cur_key) = ctx.get(column) {
                    if let Some(&rank) = self
                        .rank_cache
                        .get(&rkey)
                        .and_then(|(m, _)| m.get(cur_key))
                    {
                        EvalValue::Number(rank)
                    } else {
                        EvalValue::Blank {
                            reason: format!("RANK: inner expression is blank for '{}'", column),
                        }
                    }
                } else {
                    let Some(cur_val) = self.eval_inner(df, inner, ctx, visiting)?.as_number() else {
                        return Ok(EvalValue::Blank {
                            reason: format!("RANK: inner expression is blank for '{}'", column),
                        });
                    };
                    let higher_count = self
                        .rank_cache
                        .get(&rkey)
                        .map(|(_, vals)| vals.iter().take_while(|&&pv| pv > cur_val + 1e-12).count())
                        .unwrap_or(0);
                    EvalValue::Number((higher_count + 1) as f64)
                }
            }
            FormulaExpr::RunningTotal {
                expr: inner,
                order_column,
            } => {
                let Some(cur_ord) = ctx.get(order_column).cloned() else {
                    return Ok(EvalValue::Blank {
                        reason: format!(
                            "RUNNING_TOTAL: '{}' is not in the current row/filter context",
                            order_column
                        ),
                    });
                };
                let mut outer_ctx = ctx.clone();
                outer_ctx.remove(order_column);
                let inner_key = serde_json::to_string(inner)?;
                let rt_key = (inner_key, order_column.clone(), outer_ctx.clone());

                if !self.running_total_cache.contains_key(&rt_key) {
                    let mut ordered_vals = distinct_column_values(df, order_column, &outer_ctx)?;
                    sort_order_keys(order_column, &mut ordered_vals)?;
                    let mut rt_map = HashMap::with_capacity(ordered_vals.len());
                    let mut running = 0.0_f64;
                    for v in ordered_vals {
                        let mut step_ctx = outer_ctx.clone();
                        step_ctx.insert(order_column.clone(), v.clone());
                        if let Some(num) =
                            self.eval_inner(df, inner, &step_ctx, visiting)?.as_number()
                        {
                            running += num;
                        }
                        rt_map.insert(v, running);
                    }
                    self.running_total_cache.insert(rt_key.clone(), rt_map);
                }

                if let Some(&tot) = self
                    .running_total_cache
                    .get(&rt_key)
                    .and_then(|m| m.get(&cur_ord))
                {
                    EvalValue::Number(tot)
                } else {
                    EvalValue::Blank {
                        reason: format!(
                            "RUNNING_TOTAL: '{}' value '{}' not found in table",
                            order_column, cur_ord
                        ),
                    }
                }
            }
        };

        self.cache.insert(cache_key, val.clone());
        Ok(val)
    }
}

/// Compute a base aggregation over the full unfiltered `df`.
fn eval_agg_unfiltered(df: &DataFrame, func: AggFn, column: &str) -> Result<EvalValue> {
    if df.column(merged_rows::ROWS).is_ok() && matches!(func, AggFn::Count | AggFn::Avg) {
        // each line stands for several rows: the grouped way knows how many
        let one = df.clone().lazy().with_column(lit("").alias("__mp_all")).collect()?;
        let found = compute_grouped_agg(&one, func, column, &["__mp_all".to_string()])?;
        return Ok(found.into_values().next().unwrap_or(EvalValue::Blank { reason: format!("No rows match filter context for '{}'", column) }));
    }
    if df.height() == 0 {
        return Ok(EvalValue::Blank {
            reason: format!("No rows match filter context for '{}'", column),
        });
    }
    let series = df
        .column(column)
        .map_err(|_| anyhow!("Column '{}' not found in table", column))?;
    if matches!(func, AggFn::Count) {
        let non_null = series.len() - series.null_count();
        return Ok(EvalValue::Number(non_null as f64));
    }
    let f64_series = series
        .cast(&DataType::Float64)
        .map_err(|e| anyhow!("Column '{}' cannot be aggregated as numeric: {}", column, e))?;
    let ca = f64_series.f64()?;
    let opt = match func {
        AggFn::Sum => ca.sum(),
        AggFn::Avg => ca.mean(),
        AggFn::Min => ca.min(),
        AggFn::Max => ca.max(),
        AggFn::Count => unreachable!(),
    };
    match opt {
        Some(v) => Ok(EvalValue::Number(v)),
        None => Ok(EvalValue::Blank {
            reason: format!("All values in '{}' are null in current context", column),
        }),
    }
}

/// Compute `func(column)` grouped by `group_cols` in ONE single streaming Polars `group_by`.
fn compute_grouped_agg(
    df: &DataFrame,
    func: AggFn,
    column: &str,
    group_cols: &[String],
) -> Result<HashMap<Vec<String>, EvalValue>> {
    // Validate columns exist up front with clear messages.
    df.column(column)
        .map_err(|_| anyhow!("Column '{}' not found in table", column))?;
    for gc in group_cols {
        df.column(gc)
            .map_err(|_| anyhow!("Filter column '{}' not found in table", gc))?;
    }

    let val_alias = "__mp_agg_val";
    let key_aliases: Vec<String> = (0..group_cols.len())
        .map(|i| format!("__mp_grp_k_{i}"))
        .collect();

    let mut select_exprs: Vec<Expr> = Vec::with_capacity(group_cols.len() + 1);
    for (gc, alias) in group_cols.iter().zip(&key_aliases) {
        select_exprs.push(col(gc).cast(DataType::String).alias(alias));
    }
    let agg_src_alias = "__mp_agg_src";
    if matches!(func, AggFn::Count) {
        select_exprs.push(col(column).alias(agg_src_alias));
    } else {
        // Validate numeric castability so non-numeric columns fail loudly.
        let _ = df
            .column(column)?
            .cast(&DataType::Float64)
            .map_err(|e| anyhow!("Column '{}' cannot be aggregated as numeric: {}", column, e))?;
        select_exprs.push(col(column).cast(DataType::Float64).alias(agg_src_alias));
    }

    let merged = df.column(merged_rows::ROWS).is_ok();
    select_exprs.extend(merged_rows::carried(merged));
    let group_exprs: Vec<Expr> = key_aliases.iter().map(|a| col(a)).collect();
    let agg_expr = match func {
        AggFn::Sum => col(agg_src_alias).sum().alias(val_alias),
        AggFn::Avg => merged_rows::mean(merged, col(agg_src_alias)).alias(val_alias),
        AggFn::Min => col(agg_src_alias).min().alias(val_alias),
        AggFn::Max => col(agg_src_alias).max().alias(val_alias),
        AggFn::Count => merged_rows::count_where(merged, col(agg_src_alias).is_not_null()).cast(DataType::Float64).alias(val_alias),
    };
    let count_non_null_alias = "__mp_agg_nn";
    let grouped = df
        .clone()
        .lazy()
        .select(select_exprs)
        .group_by(group_exprs)
        .agg([
            agg_expr,
            col(agg_src_alias).count().alias(count_non_null_alias),
        ])
        .with_streaming(true)
        .collect()?;

    let key_cols: Vec<&StringChunked> = key_aliases
        .iter()
        .map(|a| grouped.column(a)?.str())
        .collect::<PolarsResult<Vec<_>>>()?;
    let val_col = grouped.column(val_alias)?.cast(&DataType::Float64)?;
    let val_ca = val_col.f64()?;
    let nn_col = grouped.column(count_non_null_alias)?.cast(&DataType::UInt64)?;
    let nn_ca = nn_col.u64()?;

    let mut out = HashMap::with_capacity(grouped.height());
    for row in 0..grouped.height() {
        let mut key = Vec::with_capacity(key_cols.len());
        let mut any_null_key = false;
        for kc in &key_cols {
            if let Some(s) = kc.get(row) {
                key.push(s.to_string());
            } else {
                any_null_key = true;
                break;
            }
        }
        if any_null_key {
            continue;
        }
        let nn = nn_ca.get(row).unwrap_or(0);
        let ev = if !matches!(func, AggFn::Count) && nn == 0 {
            EvalValue::Blank {
                reason: format!("All values in '{}' are null in current context", column),
            }
        } else if let Some(v) = val_ca.get(row) {
            EvalValue::Number(v)
        } else {
            EvalValue::Blank {
                reason: format!("All values in '{}' are null in current context", column),
            }
        };
        out.insert(key, ev);
    }
    Ok(out)
}

/// R11: `WAVG(column, weight)` by `group_cols` (no groups: one value for the whole table, under the empty key), in one group-by.
/// The rate is MicroParquet's (`summary::weighted_rate_exprs`): only rows with both numbers count; weights of both signs or adding
/// up to 0 give no rate, with the reason.
fn compute_grouped_wavg(df: &DataFrame, column: &str, weight: &str, group_cols: &[String]) -> Result<HashMap<Vec<String>, EvalValue>> {
    for (c, what) in [(column, "rate"), (weight, "weight")] {
        let s = df.column(c).map_err(|_| anyhow!("Column '{}' not found in table", c))?;
        let _ = s.cast(&DataType::Float64).map_err(|e| anyhow!("WAVG: the {} column '{}' is not a number column: {}", what, c, e))?;
        if s.dtype().is_string() {
            bail!("WAVG: the {} column '{}' is text. Set it to a number in the schema first.", what, c);
        }
    }
    for gc in group_cols {
        df.column(gc).map_err(|_| anyhow!("Filter column '{}' not found in table", gc))?;
    }
    let key_aliases: Vec<String> = (0..group_cols.len()).map(|i| format!("__mp_grp_k_{i}")).collect();
    let mut select: Vec<Expr> = group_cols.iter().zip(&key_aliases).map(|(g, a)| col(g.as_str()).cast(DataType::String).alias(a)).collect();
    select.push(col(column).cast(DataType::Float64).alias("__mp_r"));
    select.push(col(weight).cast(DataType::Float64).alias("__mp_w"));
    let (rate, mixed) = crate::summary::weighted_rate_exprs(col("__mp_r"), col("__mp_w"));
    let aggs = [rate.alias("__mp_rate"), mixed.alias("__mp_mixed"), col("__mp_r").is_not_null().and(col("__mp_w").is_not_null()).cast(DataType::UInt32).sum().alias("__mp_n")];
    let lf = df.clone().lazy().select(select);
    let grouped = if key_aliases.is_empty() { lf.select(aggs) } else { lf.group_by(key_aliases.iter().map(|a| col(a.as_str())).collect::<Vec<_>>()).agg(aggs) };
    let grouped = grouped.collect().with_context(|| format!("Could not work out WAVG({}, {})", column, weight))?;
    let keys: Vec<&StringChunked> = key_aliases.iter().map(|a| grouped.column(a)?.str()).collect::<PolarsResult<Vec<_>>>()?;
    let rate = grouped.column("__mp_rate")?.cast(&DataType::Float64)?;
    let rate = rate.f64()?;
    let mixed = grouped.column("__mp_mixed")?.cast(&DataType::Boolean)?;
    let mixed = mixed.bool()?;
    let n = grouped.column("__mp_n")?.cast(&DataType::UInt64)?;
    let n = n.u64()?;
    let mut out = HashMap::with_capacity(grouped.height());
    'rows: for r in 0..grouped.height() {
        let mut key = Vec::with_capacity(keys.len());
        for k in &keys {
            match k.get(r) {
                Some(v) => key.push(v.to_string()),
                None => continue 'rows,
            }
        }
        let v = match rate.get(r) {
            Some(x) if x.is_finite() => EvalValue::Number(x),
            _ if n.get(r).unwrap_or(0) == 0 => EvalValue::Blank { reason: format!("No rows with both '{}' and '{}' in current context", column, weight) },
            _ if mixed.get(r).unwrap_or(false) => EvalValue::Blank { reason: format!("The weights in '{}' have both signs here, so there is no weighted rate", weight) },
            _ => EvalValue::Blank { reason: format!("The weights in '{}' add up to 0 here, so there is no weighted rate", weight) },
        };
        out.insert(key, v);
    }
    Ok(out)
}

fn distinct_column_values(
    df: &DataFrame,
    column: &str,
    outer_ctx: &FilterContext,
) -> Result<Vec<String>> {
    df.column(column)
        .map_err(|_| anyhow!("Column '{}' not found in table", column))?;
    let mut lf = df.clone().lazy();
    for (col_name, expected) in outer_ctx {
        df.column(col_name)
            .map_err(|_| anyhow!("Filter column '{}' not found in table", col_name))?;
        lf = lf.filter(col(col_name).cast(DataType::String).eq(lit(expected.as_str())));
    }
    let uniq_df = lf
        .select([col(column).cast(DataType::String).drop_nulls().unique().alias("__u")])
        .with_streaming(true)
        .collect()?;
    let mut out: Vec<String> = uniq_df
        .column("__u")?
        .str()?
        .into_iter()
        .flatten()
        .map(str::to_string)
        .collect();
    out.sort();
    Ok(out)
}

/// Live preview result for the Measures formula editor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormulaLiveTest {
    pub syntax_ok: bool,
    pub value: Option<EvalValue>,
    pub error: Option<String>,
}

/// Test a formula string live against `df` and `ctx` (never panics; reports syntax or eval error).
pub fn test_formula_live(
    engine: &mut FormulaEngine,
    df: &DataFrame,
    formula: &str,
    ctx: &FilterContext,
) -> FormulaLiveTest {
    match parse_formula(formula) {
        Err(e) => FormulaLiveTest {
            syntax_ok: false,
            value: None,
            error: Some(e.to_string()),
        },
        Ok(ast) => match engine.eval(df, &ast, ctx) {
            Ok(v) => FormulaLiveTest {
                syntax_ok: true,
                value: Some(v),
                error: None,
            },
            Err(e) => FormulaLiveTest {
                syntax_ok: true,
                value: None,
                error: Some(e.to_string()),
            },
        },
    }
}

#[derive(Clone, Debug)]
enum OrderKey {
    Number(f64),
    Date(chrono::NaiveDate),
    Month(u8),
    Text,
}

fn classify_order_key(s: &str) -> OrderKey {
    let t = s.trim();
    if let Ok(n) = t.parse::<f64>() {
        if n.is_finite() {
            return OrderKey::Number(n);
        }
    }
    if let Some(d) = parse_order_date(t) {
        return OrderKey::Date(d);
    }
    if let Some(m) = parse_month_name(t) {
        return OrderKey::Month(m);
    }
    OrderKey::Text
}

/// Sorts `RUNNING_TOTAL` order keys numerically, chronologically, by calendar month
/// (`Jan`..`Dec` / `January`..`December`), or lexicographically for pure text.
/// Returns an explicit error when order keys mix dates/months with non-date text (or numbers).
fn sort_order_keys(order_column: &str, vals: &mut Vec<String>) -> Result<()> {
    let mut keyed: Vec<(String, OrderKey)> = vals
        .drain(..)
        .map(|s| {
            let k = classify_order_key(&s);
            (s, k)
        })
        .collect();

    let mut first_date_or_month: Option<&str> = None;
    let mut first_other: Option<&str> = None;
    let mut has_date = false;
    let mut has_month = false;
    let mut has_num = false;
    let mut has_text = false;

    for (raw, k) in &keyed {
        match k {
            OrderKey::Date(_) => {
                has_date = true;
                first_date_or_month.get_or_insert(raw.as_str());
            }
            OrderKey::Month(_) => {
                has_month = true;
                first_date_or_month.get_or_insert(raw.as_str());
            }
            OrderKey::Number(_) => {
                has_num = true;
                first_other.get_or_insert(raw.as_str());
            }
            OrderKey::Text => {
                has_text = true;
                first_other.get_or_insert(raw.as_str());
            }
        }
    }

    if (has_date || has_month) && (has_text || has_num || (has_date && has_month)) {
        let a = first_date_or_month.unwrap_or("?");
        let b = first_other.unwrap_or("?");
        bail!(
            "RUNNING_TOTAL on '{order_column}': order keys mix dates/months with non-date values ('{a}' vs '{b}') — standardize the column before computing a running total"
        );
    }

    keyed.sort_by(|(sa, ka), (sb, kb)| match (ka, kb) {
        (OrderKey::Number(a), OrderKey::Number(b)) => {
            a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal)
        }
        (OrderKey::Date(a), OrderKey::Date(b)) => a.cmp(b),
        (OrderKey::Month(a), OrderKey::Month(b)) => a.cmp(b),
        _ => sa.cmp(sb),
    });

    vals.extend(keyed.into_iter().map(|(s, _)| s));
    Ok(())
}

fn parse_month_name(s: &str) -> Option<u8> {
    match s.to_ascii_lowercase().as_str() {
        "jan" | "january" => Some(1),
        "feb" | "february" => Some(2),
        "mar" | "march" => Some(3),
        "apr" | "april" => Some(4),
        "may" => Some(5),
        "jun" | "june" => Some(6),
        "jul" | "july" => Some(7),
        "aug" | "august" => Some(8),
        "sep" | "sept" | "september" => Some(9),
        "oct" | "october" => Some(10),
        "nov" | "november" => Some(11),
        "dec" | "december" => Some(12),
        _ => None,
    }
}

fn parse_order_date(s: &str) -> Option<chrono::NaiveDate> {
    for fmt in ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y", "%Y/%m/%d", "%d-%b-%Y", "%d %b %Y"] {
        if let Ok(d) = chrono::NaiveDate::parse_from_str(s, fmt) {
            return Some(d);
        }
    }
    // Support YYYY-MM month strings as first day of month
    if s.len() == 7 && s.as_bytes()[4] == b'-' {
        if let Ok(d) = chrono::NaiveDate::parse_from_str(&format!("{s}-01"), "%Y-%m-%d") {
            return Some(d);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// R10: a measure's own rows (Stock = the last date only) and "How is this worked out?"
// ---------------------------------------------------------------------------

use crate::measures::{AcrossDates, MeasureKind, MeasureMeta, RagBand};

/// The rows a Stock measure reads: the balances of the last date of its snapshot column. `column` is empty when the table has no
/// date column (every row is then taken as one day).
#[derive(Clone, Debug, PartialEq)]
pub struct StockCut {
    pub column: String,
    pub date: Option<chrono::NaiveDate>,
    pub rows: usize,
    pub of_rows: usize,
    /// M2: an average balance reads every date: the number of dates its total is divided by (`None`: the closing balance).
    pub average_of: Option<usize>,
}

impl StockCut {
    /// "Balances on 31 Oct 2026, the last date in Process Date (1,204 of 14,400 rows)".
    pub fn words(&self) -> String {
        if let Some(n) = self.average_of.filter(|_| !self.column.is_empty()) {
            let day = self.date.map(crate::model_calendar::long_date).unwrap_or_else(|| "the last date".to_string());
            return format!(
                "An average balance (Stock): the balances of every date in {} added up and divided by its {} dates, to {} ({} rows)",
                self.column,
                crate::models::format_with_commas(n as f64, 0),
                day,
                crate::models::format_with_commas(self.rows as f64, 0)
            );
        }
        if self.column.is_empty() {
            return format!(
                "A balance (Stock): the table has no date column, so all {} rows are taken as one day",
                crate::models::format_with_commas(self.of_rows as f64, 0)
            );
        }
        let day = self.date.map(crate::model_calendar::long_date).unwrap_or_else(|| "the last date".to_string());
        format!(
            "A balance (Stock) is never added across dates: read on {}, the last date in {} ({} of {} rows)",
            day,
            self.column,
            crate::models::format_with_commas(self.rows as f64, 0),
            crate::models::format_with_commas(self.of_rows as f64, 0)
        )
    }
}

/// The date and date-time columns of `df`, in its order.
pub fn date_columns_of(df: &DataFrame) -> Vec<String> {
    df.get_columns()
        .iter()
        .filter(|c| matches!(c.dtype(), DataType::Date | DataType::Datetime(_, _)))
        .map(|c| c.name().to_string())
        .collect()
}

/// The snapshot column of a Stock measure `who` in `df`, or `None` when the table has no date column.
fn stock_column(df: &DataFrame, who: &str, meta: &MeasureMeta) -> Result<Option<String>> {
    let dates = date_columns_of(df);
    if let Some(p) = meta.date_column.as_ref().filter(|p| !p.trim().is_empty()) {
        if !dates.contains(p) {
            bail!("The balance measure [{}] closes on the date column '{}', which is not a date column of this table. Pick another in the measure's settings.", who, p);
        }
        return Ok(Some(p.clone()));
    }
    if crate::measures::no_snapshot_date(&dates) {
        return Ok(None);
    }
    match crate::measures::snapshot_column(&dates, None) {
        Some(c) => Ok(Some(c)),
        None => bail!(
            "[{}] is a balance (Stock), so it is read on the last date only, and the table has several date columns ({}). Pick the date the balances are on in the measure's settings.",
            who,
            dates.join(", ")
        ),
    }
}

/// How many distinct dates `column` holds.
fn distinct_dates(df: &DataFrame, column: &str) -> Result<usize> {
    let out = df.clone().lazy().select([col(column).drop_nulls().n_unique().alias("__n")]).collect()?;
    Ok(out.column("__n")?.cast(&DataType::UInt64)?.u64()?.get(0).unwrap_or(0) as usize)
}

/// The rows a measure reads: all of `df`, or for a Stock measure the rows of the last date of its snapshot column.
pub fn measure_rows(df: &DataFrame, who: &str, meta: &MeasureMeta) -> Result<(DataFrame, Option<StockCut>)> {
    measure_rows_on(df, who, meta, &LastDates::new())
}

/// The last date of each date column of a table before a pivot's or a card's filters: `df` may have no row on it any more.
pub type LastDates = BTreeMap<String, chrono::NaiveDate>;

/// [`measure_rows`] with the closing balance read on the table's last date in `last`, when it is there, not on that of the rows left.
fn measure_rows_on(df: &DataFrame, who: &str, meta: &MeasureMeta, last: &LastDates) -> Result<(DataFrame, Option<StockCut>)> {
    if meta.kind != MeasureKind::Stock {
        return Ok((df.clone(), None));
    }
    let Some(c) = stock_column(df, who, meta)? else {
        return Ok((df.clone(), Some(StockCut { column: String::new(), date: None, rows: merged_rows::height(df), of_rows: merged_rows::height(df), average_of: None })));
    };
    let day = col(c.as_str()).cast(DataType::Date);
    let average_of = match meta.across_dates {
        AcrossDates::Closing => None,
        AcrossDates::Average => Some(distinct_dates(df, &c)?),
    };
    // an average balance reads the rows of every date (with a date); a closing balance those of the last date
    let keep = match average_of {
        Some(_) => day.clone().is_not_null(),
        None => match last.get(&c) {
            Some(d) => day.clone().eq(lit(*d)),
            None => day.clone().eq(day.clone().max()),
        },
    };
    let cut = df.clone().lazy().filter(keep).collect().with_context(|| format!("Could not read the dates of '{}'", c))?;
    let date = cut
        .clone()
        .lazy()
        .select([col(c.as_str()).cast(DataType::Date).cast(DataType::Int32).max().alias("__d")])
        .collect()
        .ok()
        .and_then(|d| d.column("__d").ok().and_then(|x| x.i32().ok().and_then(|v| v.get(0))))
        .and_then(crate::dates::date_from_days)
        .or_else(|| last.get(&c).copied().filter(|_| average_of.is_none()));
    let rows = merged_rows::height(&cut);
    if average_of == Some(0) {
        bail!("[{}] is an average balance, and the date column '{}' has no dates.", who, c);
    }
    Ok((cut, Some(StockCut { column: c, date, rows, of_rows: merged_rows::height(df), average_of })))
}

/// M2: an average balance divides the formula's total over every date by the number of dates, which is the average of the daily
/// values only when the formula adds up (SUM or COUNT of columns, added, taken away, or multiplied or divided by a number). Any
/// other formula (a ratio, a weighted rate, MIN or MAX) is refused with what to do instead, never averaged wrongly.
pub fn average_refusal(engine: &FormulaEngine, who: &str, expr: &FormulaExpr, meta: &MeasureMeta) -> Result<()> {
    if meta.kind != MeasureKind::Stock || meta.across_dates != AcrossDates::Average {
        return Ok(());
    }
    fn adds_up(engine: &FormulaEngine, e: &FormulaExpr, seen: &mut BTreeSet<String>) -> bool {
        match e {
            FormulaExpr::Agg { func, .. } => matches!(func, AggFn::Sum | AggFn::Count),
            FormulaExpr::UnaryNeg(a) => adds_up(engine, a, seen),
            FormulaExpr::Binary { op: BinOp::Add | BinOp::Sub, left, right } => adds_up(engine, left, seen) && adds_up(engine, right, seen),
            FormulaExpr::Binary { op: BinOp::Mul, left, right } => match (left.as_ref(), right.as_ref()) {
                (FormulaExpr::Number(_), x) | (x, FormulaExpr::Number(_)) => adds_up(engine, x, seen),
                _ => false,
            },
            FormulaExpr::Binary { op: BinOp::Div, left, right } => matches!(right.as_ref(), FormulaExpr::Number(n) if *n != 0.0) && adds_up(engine, left, seen),
            FormulaExpr::Divide { num, den, .. } => matches!(den.as_ref(), FormulaExpr::Number(n) if *n != 0.0) && adds_up(engine, num, seen),
            FormulaExpr::Calculate { expr, .. } => adds_up(engine, expr, seen),
            FormulaExpr::MeasureRef(n) => seen.insert(n.clone()) && engine.measures.get(n).is_some_and(|x| adds_up(engine, x, seen)),
            _ => false,
        }
    }
    let mut seen = BTreeSet::new();
    seen.insert(who.to_string());
    if !adds_up(engine, expr, &mut seen) {
        bail!(
            "[{}] is set to the average balance across dates, which works only for a formula that adds up (SUM or COUNT, with + and \u{2212}). Set it to the closing balance, or make it a Ratio.",
            who
        );
    }
    Ok(())
}

/// M2: the value of an average balance: the total over every date divided by the number of dates (a closing balance is as it is).
pub fn per_date(v: EvalValue, cut: Option<&StockCut>) -> EvalValue {
    match (v, cut.and_then(|c| c.average_of)) {
        (EvalValue::Number(x), Some(n)) if n > 0 => EvalValue::Number(x / n as f64),
        (v, _) => v,
    }
}

/// The measures `expr` uses, directly or through other measures (each once).
pub fn referenced_measures(engine: &FormulaEngine, expr: &FormulaExpr) -> Vec<String> {
    fn walk(engine: &FormulaEngine, e: &FormulaExpr, out: &mut Vec<String>) {
        match e {
            FormulaExpr::MeasureRef(n) => {
                if !out.contains(n) {
                    out.push(n.clone());
                    if let Some(inner) = engine.measures.get(n) {
                        walk(engine, inner, out);
                    }
                }
            }
            FormulaExpr::UnaryNeg(a) => walk(engine, a, out),
            FormulaExpr::Binary { left, right, .. } => {
                walk(engine, left, out);
                walk(engine, right, out);
            }
            FormulaExpr::Divide { num, den, alt } => {
                walk(engine, num, out);
                walk(engine, den, out);
                if let Some(a) = alt {
                    walk(engine, a, out);
                }
            }
            FormulaExpr::Calculate { expr, .. } | FormulaExpr::Rank { expr, .. } | FormulaExpr::RunningTotal { expr, .. } => walk(engine, expr, out),
            FormulaExpr::Number(_) | FormulaExpr::Agg { .. } | FormulaExpr::WAvg { .. } => {}
        }
    }
    let mut out = Vec::new();
    walk(engine, expr, &mut out);
    out
}

/// R11: every column `expr` reads, directly or through the measures it uses (aggregated columns, filter columns, rank and running
/// total columns), each once, in the order met.
pub fn referenced_columns(engine: &FormulaEngine, expr: &FormulaExpr) -> Vec<String> {
    fn add(out: &mut Vec<String>, c: &str) {
        if !out.iter().any(|x| x == c) {
            out.push(c.to_string());
        }
    }
    fn walk(engine: &FormulaEngine, e: &FormulaExpr, out: &mut Vec<String>, seen: &mut BTreeSet<String>) {
        match e {
            FormulaExpr::MeasureRef(n) => {
                if seen.insert(n.clone()) {
                    if let Some(inner) = engine.measures.get(n) {
                        walk(engine, inner, out, seen);
                    }
                }
            }
            FormulaExpr::Agg { column, .. } => add(out, column),
            FormulaExpr::WAvg { column, weight } => {
                add(out, column);
                add(out, weight);
            }
            FormulaExpr::UnaryNeg(a) => walk(engine, a, out, seen),
            FormulaExpr::Binary { left, right, .. } => {
                walk(engine, left, out, seen);
                walk(engine, right, out, seen);
            }
            FormulaExpr::Divide { num, den, alt } => {
                walk(engine, num, out, seen);
                walk(engine, den, out, seen);
                if let Some(a) = alt {
                    walk(engine, a, out, seen);
                }
            }
            FormulaExpr::Calculate { expr, mods } => {
                for m in mods {
                    match m {
                        FilterMod::Equals { column, .. } | FilterMod::AllColumn(column) => add(out, column),
                        FilterMod::AllTable => {}
                    }
                }
                walk(engine, expr, out, seen);
            }
            FormulaExpr::Rank { expr, column } => {
                add(out, column);
                walk(engine, expr, out, seen);
            }
            FormulaExpr::RunningTotal { expr, order_column } => {
                add(out, order_column);
                walk(engine, expr, out, seen);
            }
            FormulaExpr::Number(_) => {}
        }
    }
    let mut out = Vec::new();
    walk(engine, expr, &mut out, &mut BTreeSet::new());
    out
}

/// The columns of a table that a formula measure of this thread can read: a pivot then keeps only those in memory. A column is left
/// out only when nothing names it: no formula or setting (in any case), no field of the pivot, no link, and it holds no dates.
pub fn columns_named(schema: &Schema, data_tab: &str, fields: &[&String]) -> Vec<String> {
    let all = || schema.iter_names().map(|n| n.to_string()).collect::<Vec<_>>();
    let Some(list) = measures_scope() else { return all() };
    let mut said = String::new();
    for m in list.iter() {
        said.push_str(&format!("{}\n{}\n{:?}\n", m.name, m.formula, m.meta).to_lowercase());
    }
    let keys: Vec<String> = crate::model::scope().map(|c| c.links.iter().filter(|l| data_tab.is_empty() || l.link.data_tab == data_tab).flat_map(|l| l.link.keys.iter().map(|k| k.data.clone())).collect()).unwrap_or_default();
    let odd = |n: &str| n.contains(['[', ']', '"', '\'', '\\']);
    let named: Vec<String> = schema
        .iter()
        .filter(|(n, dt)| {
            let n = n.as_str();
            odd(n) || n == merged_rows::ROWS || matches!(dt, DataType::Date | DataType::Datetime(..)) || fields.iter().any(|f| f.as_str() == n) || keys.iter().any(|k| k == n) || said.contains(n.trim().to_lowercase().as_str())
        })
        .map(|(n, _)| n.to_string())
        .collect();
    // no column at all would lose the number of rows
    if named.is_empty() { all() } else { named }
}

/// R11: `df` with the columns of linked lookup tables that `columns` name ("Branch master · Region") and `df` does not have, joined
/// by the model's link from the data tab `data_tab` (its project key). A text column says "(no match)" for a key with no lookup row
/// and "(blank key)" for a blank key; a number column is blank there. A lookup whose key repeats is refused with the Key check's
/// words (the join never multiplies rows). A name that is not a lookup field is left alone (the engine then says the column is
/// not in the table).
pub fn with_linked_columns(df: DataFrame, data_tab: &str, columns: &[String]) -> Result<DataFrame> {
    let df = with_own_table_columns(df, data_tab, columns)?;
    let wanted: Vec<&String> = columns.iter().filter(|c| df.column(c.as_str()).is_err() && c.contains(" \u{b7} ")).collect();
    if wanted.is_empty() {
        return Ok(df);
    }
    let Some(ctx) = crate::model::scope() else {
        let c = wanted[0];
        bail!("The formula reads '{}', a column of a linked table. Links between tables are part of a project's model: save the tabs as a project and link them with Ctrl+K \u{25b8} Model links first.", linked_text(c));
    };
    let mut wants: Vec<crate::model::LookupWant> = Vec::new();
    for c in wanted {
        let (table, column) = c.split_once(" \u{b7} ").unwrap_or((c.as_str(), ""));
        let to_table = |l: &&crate::model::ScopeLink| l.lookup.as_ref().is_some_and(|t| t.title.trim().eq_ignore_ascii_case(table.trim()));
        // the table's own link; a table whose project key is not known (a pivot on a tab with no calendar link) takes the one link
        // to that lookup whose key columns it has
        let found: Vec<&crate::model::ScopeLink> = if data_tab.is_empty() {
            ctx.links.iter().filter(to_table).filter(|l| l.link.keys.iter().all(|k| df.column(k.data.as_str()).is_ok())).collect()
        } else {
            ctx.links.iter().filter(to_table).filter(|l| l.link.data_tab == data_tab).collect()
        };
        if found.len() > 1 {
            bail!("The formula reads {}, and several tables are linked to '{}' by the same key columns. Work the measure out from a tab of the project, so its own link is used.", linked_text(c), table);
        }
        let Some(sl) = found.first().copied() else {
            let linked: Vec<String> = ctx.links.iter().filter(|l| data_tab.is_empty() || l.link.data_tab == data_tab).filter_map(|l| l.lookup.as_ref().map(|t| format!("'{}'", t.title))).collect();
            if linked.is_empty() {
                bail!("The formula reads {}, but this table has no links. Link it to '{}' with Ctrl+K \u{25b8} Model links first.", linked_text(c), table);
            }
            bail!("The formula reads {}, but this table is not linked to '{}' (it is linked to {}). Add the link with Ctrl+K \u{25b8} Model links, or check the table's name.", linked_text(c), table, linked.join(", "));
        };
        let link_name = crate::model::link_name("this table", table);
        wants.push(crate::model::LookupWant {
            field: crate::model::ModelFieldRef::new(&sl.link, &link_name, table, column),
            out: c.clone(),
            as_: crate::model::LookupAs::TextIfText,
            unmatched_out: None,
            blank_key_out: None,
        });
    }
    let lf = crate::model::with_lookup_columns(df.lazy(), &wants, "Measure")?;
    lf.collect().context("Measure: the linked table could not be joined")
}

/// Q3b: true when `table` (as typed in `Table[Column]`) names the data tab `data_tab` itself: its project key, its title, or its
/// title without a file extension ("alco_deposits" for "alco_deposits.csv"). Case is ignored. Never true for an unknown name.
pub fn names_own_table(table: &str, data_tab: &str) -> bool {
    let t = table.trim();
    if data_tab.is_empty() || t.is_empty() {
        return false;
    }
    if t.eq_ignore_ascii_case(data_tab) {
        return true;
    }
    table_titles_scope().is_some_and(|l| {
        l.iter().filter(|(k, _)| k == data_tab).any(|(_, title)| {
            let title = title.trim();
            let stem = std::path::Path::new(title).file_stem().and_then(|x| x.to_str()).unwrap_or(title);
            t.eq_ignore_ascii_case(title) || t.eq_ignore_ascii_case(stem.trim())
        })
    })
}

/// Q3b: a formula may name the measure's own table, as the prototype writes measures (`SUM(alco_deposits[Balance])` worked out
/// on alco_deposits). Such a column ("alco_deposits · Balance") is the table's own column (any case, one match only), added
/// under that name; it is never joined as a lookup. A name of another table is left for `with_linked_columns`.
fn with_own_table_columns(mut df: DataFrame, data_tab: &str, columns: &[String]) -> Result<DataFrame> {
    for c in columns {
        if df.column(c.as_str()).is_ok() {
            continue;
        }
        let Some((table, column)) = c.split_once(" \u{b7} ") else { continue };
        if !names_own_table(table, data_tab) {
            continue;
        }
        let matches: Vec<String> = df.get_column_names().iter().filter(|n| n.as_str().eq_ignore_ascii_case(column.trim())).map(|n| n.to_string()).collect();
        let found = match matches.as_slice() {
            [one] => one.clone(),
            [] => bail!("The formula reads {}, but '{}' has no column '{}'. Check the column's name.", linked_text(c), table.trim(), column.trim()),
            many => bail!("The formula reads {}, and '{}' has {} columns that differ only in case ({}). Rename one of them first.", linked_text(c), table.trim(), many.len(), many.join(", ")),
        };
        let mut own = df.column(found.as_str())?.clone();
        own.rename(c.as_str().into());
        df.with_column(own)?;
    }
    Ok(df)
}

// ---------------------------------------------------------------------------
// Q3b: the project's tables by key and title as a worker sees them (a formula may name its own table)
// ---------------------------------------------------------------------------

pub type TableTitles = Option<std::sync::Arc<Vec<(String, String)>>>;

thread_local! {
    static TABLE_TITLES: std::cell::RefCell<TableTitles> = const { std::cell::RefCell::new(None) };
}

/// The open project's tables as (project key, title), as this thread sees them (the app sets them each frame; a job takes the
/// ones current when it is submitted).
pub fn table_titles_scope() -> TableTitles {
    TABLE_TITLES.with(|m| m.borrow().clone())
}

pub fn set_table_titles_scope(list: TableTitles) {
    TABLE_TITLES.with(|m| *m.borrow_mut() = list);
}

/// Runs `f` with `list` as this thread's table titles, and puts the old ones back.
pub fn with_table_titles_scope<R>(list: TableTitles, f: impl FnOnce() -> R) -> R {
    let old = table_titles_scope();
    set_table_titles_scope(list);
    let r = f();
    set_table_titles_scope(old);
    r
}

// ---------------------------------------------------------------------------
// R11: the formula measures as a worker sees them (pivots and KPI cards)
// ---------------------------------------------------------------------------

thread_local! {
    static MEASURES: std::cell::RefCell<Option<std::sync::Arc<Vec<crate::model::SavedFormulaMeasure>>>> = const { std::cell::RefCell::new(None) };
}

/// The formula measures of the open project as this thread sees them (the app sets them each frame; a job takes the ones current
/// when it is submitted, as it does the model).
pub fn measures_scope() -> Option<std::sync::Arc<Vec<crate::model::SavedFormulaMeasure>>> {
    MEASURES.with(|m| m.borrow().clone())
}

pub fn set_measures_scope(list: Option<std::sync::Arc<Vec<crate::model::SavedFormulaMeasure>>>) {
    MEASURES.with(|m| *m.borrow_mut() = list);
}

/// Runs `f` with `list` as this thread's formula measures, and puts the old ones back.
pub fn with_measures_scope<R>(list: Option<std::sync::Arc<Vec<crate::model::SavedFormulaMeasure>>>, f: impl FnOnce() -> R) -> R {
    let old = measures_scope();
    set_measures_scope(list);
    let r = f();
    set_measures_scope(old);
    r
}

/// The saved formula measure `name` of this thread's measures, if there is one.
pub fn find_formula_measure(name: &str) -> Option<crate::model::SavedFormulaMeasure> {
    measures_scope().and_then(|l| l.iter().find(|f| f.name == name).cloned())
}

/// R11: one formula measure ready to be worked out cell by cell (a pivot's cells, a KPI card): the engine of every saved measure,
/// and the rows the measure reads (its linked columns joined, a Stock measure cut to its last date). Every cell goes through the
/// same engine and its caches, so a pivot of many cells groups the table once per aggregation.
pub struct MeasureRun {
    pub name: String,
    pub engine: FormulaEngine,
    pub expr: FormulaExpr,
    pub rows: DataFrame,
    pub cut: Option<StockCut>,
    pub meta: MeasureMeta,
}

impl MeasureRun {
    /// The measure `name` of this thread's measures over `df`, a table of the data tab `data_tab` (its project key; empty for a
    /// table outside a project).
    pub fn new(name: &str, df: DataFrame, data_tab: &str) -> Result<MeasureRun> {
        Self::new_for(name, df, data_tab, &[])
    }

    /// As `new`, with the linked columns the cells will filter on (`context_columns`, "Branch master · Region") joined too.
    pub fn new_for(name: &str, df: DataFrame, data_tab: &str, context_columns: &[String]) -> Result<MeasureRun> {
        Self::build(name, df, data_tab, context_columns, &LastDates::new())
    }

    /// As `new`, for rows that filters have left: a closing balance is read on the last date of the table before them (`last`).
    pub fn new_on(name: &str, df: DataFrame, data_tab: &str, last: &LastDates) -> Result<MeasureRun> {
        Self::build(name, df, data_tab, &[], last)
    }

    fn build(name: &str, df: DataFrame, data_tab: &str, context_columns: &[String], last: &LastDates) -> Result<MeasureRun> {
        let list = measures_scope().unwrap_or_default();
        let Some(own) = list.iter().find(|f| f.name == name) else {
            bail!("The measure [{}] is not in the project any more. Pick another in Values, or make it again in Measures.", name);
        };
        let mut engine = FormulaEngine::new();
        for f in list.iter() {
            if let Err(e) = engine.define(f.name.clone(), &f.formula) {
                if f.name == name {
                    bail!("The formula of [{}] can't be read: {}", name, e);
                }
            }
        }
        let expr = engine.measures.get(name).cloned().ok_or_else(|| anyhow!("Unknown measure [{}]", name))?;
        let metas: BTreeMap<String, MeasureMeta> = list.iter().map(|f| (f.name.clone(), f.meta.clone())).collect();
        let df = frame_for_measure(df, data_tab, &engine, &[&expr])?;
        let df = with_linked_columns(df, data_tab, context_columns)?;
        stock_use_refusal(&engine, &df, name, &expr, &own.meta, &metas)?;
        average_refusal(&engine, name, &expr, &own.meta)?;
        let (rows, cut) = measure_rows_on(&df, name, &own.meta, last)?;
        Ok(MeasureRun { name: name.to_string(), engine, expr, rows, cut, meta: own.meta.clone() })
    }

    /// The measure in the filter context `ctx` (column → value as text).
    pub fn at(&mut self, ctx: &FilterContext) -> Result<EvalValue> {
        let expr = self.expr.clone();
        let v = self.engine.eval(&self.rows, &expr, ctx)?;
        Ok(per_date(v, self.cut.as_ref()))
    }
}

/// R11: the report token of a measure's place in its target band: `{{Net interest band}}`.
pub fn band_token(name: &str) -> String {
    format!("{} band", name)
}

/// R11: "Green (green at 12 or more, red below 8)", or why there is no colour.
pub fn band_text(v: &EvalValue, b: RagBand) -> String {
    let rule = {
        let w = b.words();
        let mut c = w.chars();
        match c.next() {
            Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
            None => w,
        }
    };
    match v.as_number() {
        Some(x) => {
            let status = match b.evaluate(x) {
                crate::measures::RagStatus::Green => "Green",
                crate::measures::RagStatus::Amber => "Amber",
                crate::measures::RagStatus::Red => "Red",
            };
            format!("{} ({})", status, rule)
        }
        None => format!("no colour: the measure is blank ({})", rule),
    }
}

/// R11: the narrative text "Send to report text" adds for a measure: its value, and its band when it has one.
pub fn report_snippet(name: &str, meta: &MeasureMeta) -> String {
    match meta.target_band {
        Some(_) => format!("[{}]: {{{{{}}}}}, {{{{{}}}}}.", name, name, band_token(name)),
        None => format!("[{}]: {{{{{}}}}}.", name, name),
    }
}

/// R11: a measure's red/amber/green band as a KPI card's target: the target is the green limit, nothing more is green, and amber
/// runs to the red limit (as a percent of the target). The card then colours the number as the band does. A green limit of 0 has
/// no percent, so it is refused with what to do.
pub fn band_as_kpi_target(b: RagBand) -> Result<(crate::kpi::KpiTarget, crate::kpi::GoodDirection)> {
    if let Some(why) = b.refusal() {
        bail!("{}", why);
    }
    if b.green_threshold == 0.0 {
        bail!("The green limit is 0, and a card's bands are a percent of its target. Set the card's limits by hand in its settings instead.");
    }
    let amber = ((b.green_threshold - b.red_threshold).abs() / b.green_threshold.abs()) * 100.0;
    let target = crate::kpi::KpiTarget { source: crate::kpi::TargetSource::Stored(b.green_threshold), bands: crate::target::Bands { green_within_pct: 0.0, amber_within_pct: amber } };
    let dir = if b.higher_is_better { crate::kpi::GoodDirection::Up } else { crate::kpi::GoodDirection::Down };
    Ok((target, dir))
}

/// R11: a whole-table KPI card of the formula measure `name` on the data tab `tab` (its project key), with the measure's target
/// band when it has one. The card is worked out by the formula engine on every row of the tab after its steps and the page's
/// filters (`kpi::compute_kpi`).
pub fn kpi_card_for(name: &str, tab: &str, meta: &MeasureMeta) -> Result<crate::kpi::KpiSpec> {
    let value = crate::models::PivotValue { field: name.to_string(), agg: crate::models::PivotAgg::Formula, ..Default::default() };
    let mut spec = crate::kpi::KpiSpec { title: name.to_string(), source: crate::kpi::KpiSource::Value { tab: tab.to_string(), value }, table_stat: Some(crate::kpi::TableStat::Value), ..Default::default() };
    if meta.format == crate::measures::ValueFormat::Percent {
        spec.unit = crate::kpi::KpiUnit::Percent;
    } else if meta.kind == MeasureKind::Ratio {
        spec.unit = crate::kpi::KpiUnit::AsIs;
    }
    if let Some(b) = meta.target_band {
        let (t, dir) = band_as_kpi_target(b)?;
        spec.target = Some(t);
        spec.good_direction = dir;
    }
    Ok(spec)
}

/// Whether a formula's answer is a rate in percent as its column is: the weighted average, average, lowest or highest of a rate
/// column ("WAVG(Rate_Pct, Balance)"), also under a CALCULATE. `is_rate` says which columns are rates.
pub fn gives_a_rate(e: &FormulaExpr, is_rate: &dyn Fn(&str) -> bool) -> bool {
    let plain = |c: &str| is_rate(c.rsplit(" \u{b7} ").next().unwrap_or(c));
    match e {
        FormulaExpr::WAvg { column, .. } => plain(column),
        FormulaExpr::Agg { func: AggFn::Avg | AggFn::Min | AggFn::Max, column } => plain(column),
        FormulaExpr::Calculate { expr, .. } => gives_a_rate(expr, is_rate),
        _ => false,
    }
}

/// `'Branch master'[Region]` for the stored name "Branch master · Region"; any other column as it is.
pub fn linked_text(c: &str) -> String {
    match c.split_once(" \u{b7} ") {
        Some((t, col)) => format!("'{}'[{}]", t, col),
        None => c.to_string(),
    }
}

/// R11: `df` with every linked column the measure `name` (or the draft `expr`) reads, for the data tab `data_tab`.
pub fn frame_for_measure(df: DataFrame, data_tab: &str, engine: &FormulaEngine, exprs: &[&FormulaExpr]) -> Result<DataFrame> {
    let mut cols: Vec<String> = Vec::new();
    for e in exprs {
        for c in referenced_columns(engine, e) {
            if !cols.contains(&c) {
                cols.push(c);
            }
        }
    }
    let df = with_any_case(df, &cols)?;
    with_linked_columns(df, data_tab, &cols)
}

/// R11: a column typed in another case (`BALANCE` for Balance) is read as the table's column when only one column matches; two that
/// differ only in case are refused with both names (never a guess).
pub fn with_any_case(mut df: DataFrame, columns: &[String]) -> Result<DataFrame> {
    for c in columns {
        if df.column(c.as_str()).is_ok() || c.contains(" \u{b7} ") {
            continue;
        }
        let hits: Vec<String> = df.get_column_names().iter().filter(|n| n.as_str().eq_ignore_ascii_case(c.trim())).map(|n| n.to_string()).collect();
        match hits.len() {
            0 => {}
            1 => {
                let s = df.column(hits[0].as_str())?.clone().with_name(c.as_str().into());
                df.with_column(s)?;
            }
            _ => bail!("The formula reads '{}', and the table has {} that differ only in capitals. Write the name exactly as one of them.", c, hits.iter().map(|h| format!("'{}'", h)).collect::<Vec<_>>().join(" and ")),
        }
    }
    Ok(df)
}


/// A measure that is not a Stock and uses a Stock measure would add balances across dates: refused when the table holds more than
/// one date (a one-date table has nothing to add up).
fn stock_use_refusal(engine: &FormulaEngine, df: &DataFrame, who: &str, expr: &FormulaExpr, own: &MeasureMeta, metas: &BTreeMap<String, MeasureMeta>) -> Result<()> {
    if own.kind == MeasureKind::Stock {
        // M2: a balance read one way (closing) can't use a balance read the other way (average): it would show another number
        for r in referenced_measures(engine, expr) {
            if let Some(m) = metas.get(&r).filter(|m| m.kind == MeasureKind::Stock && m.across_dates != own.across_dates) {
                bail!(
                    "[{}] is a {} and uses [{}], a {}. Set both to the same choice under Across dates.",
                    who,
                    own.across_dates.label().to_lowercase(),
                    r,
                    m.across_dates.label().to_lowercase()
                );
            }
        }
        return Ok(());
    }
    for r in referenced_measures(engine, expr) {
        let Some(m) = metas.get(&r).filter(|m| m.kind == MeasureKind::Stock) else { continue };
        if let Some(c) = stock_column(df, &r, m)? {
            if distinct_dates(df, &c)? > 1 {
                bail!(
                    "[{}] uses [{}], a balance (Stock), over every date of '{}', which would add balances across dates. Mark [{}] as Stock too, so it is read on the last date only.",
                    who, r, c, who
                );
            }
        }
    }
    Ok(())
}

/// The value of `expr` as the measure `who` of kind `own.kind`: on its own rows (`measure_rows`), with the Stock rule checked.
/// Returns the value, the cut and the rows it read. Every path that shows a formula measure's number goes through here, so the
/// list, the report and "How is this worked out?" agree.
pub fn eval_measure_expr(engine: &mut FormulaEngine, df: &DataFrame, who: &str, expr: &FormulaExpr, own: &MeasureMeta, metas: &BTreeMap<String, MeasureMeta>) -> Result<(EvalValue, Option<StockCut>, DataFrame)> {
    stock_use_refusal(engine, df, who, expr, own, metas)?;
    average_refusal(engine, who, expr, own)?;
    let (rows, cut) = measure_rows(df, who, own)?;
    let v = engine.eval(&rows, expr, &FilterContext::new())?;
    Ok((per_date(v, cut.as_ref()), cut, rows))
}

/// The value of the saved measure `name` (see `eval_measure_expr`).
pub fn eval_measure(engine: &mut FormulaEngine, df: &DataFrame, name: &str, metas: &BTreeMap<String, MeasureMeta>) -> Result<(EvalValue, Option<StockCut>)> {
    let expr = engine.measures.get(name).cloned().ok_or_else(|| anyhow!("Unknown measure [{}]", name))?;
    let own = metas.get(name).cloned().unwrap_or_default();
    let (v, cut, _) = eval_measure_expr(engine, df, name, &expr, &own, metas)?;
    Ok((v, cut))
}

/// A number as the Measures panel shows it (2 decimals, commas), or why it is blank.
pub fn value_text(v: &EvalValue) -> String {
    match v {
        EvalValue::Number(n) => crate::models::format_with_commas(*n, 2),
        EvalValue::Blank { reason } => format!("(blank: {})", reason),
    }
}

/// A formula written back from its parts.
pub fn expr_text(e: &FormulaExpr) -> String {
    let agg = |f: AggFn| match f {
        AggFn::Sum => "SUM",
        AggFn::Avg => "AVG",
        AggFn::Min => "MIN",
        AggFn::Max => "MAX",
        AggFn::Count => "COUNT",
    };
    match e {
        FormulaExpr::Number(n) => {
            if n.fract() == 0.0 && n.abs() < 1e15 {
                format!("{}", *n as i64)
            } else {
                format!("{}", n)
            }
        }
        FormulaExpr::MeasureRef(n) => format!("[{}]", n),
        FormulaExpr::Agg { func, column } => format!("{}({})", agg(*func), linked_text(column)),
        FormulaExpr::WAvg { column, weight } => format!("WAVG({}, {})", linked_text(column), linked_text(weight)),
        FormulaExpr::UnaryNeg(a) => format!("-{}", expr_text(a)),
        FormulaExpr::Binary { op, left, right } => {
            let o = match op {
                BinOp::Add => "+",
                BinOp::Sub => "-",
                BinOp::Mul => "*",
                BinOp::Div => "/",
            };
            format!("({} {} {})", expr_text(left), o, expr_text(right))
        }
        FormulaExpr::Divide { num, den, alt } => match alt {
            Some(a) => format!("DIVIDE({}, {}, {})", expr_text(num), expr_text(den), expr_text(a)),
            None => format!("DIVIDE({}, {})", expr_text(num), expr_text(den)),
        },
        FormulaExpr::Calculate { expr, mods } => {
            let mut parts = vec![expr_text(expr)];
            parts.extend(mods.iter().map(filter_text));
            format!("CALCULATE({})", parts.join(", "))
        }
        FormulaExpr::Rank { expr, column } => format!("RANK({}, {})", expr_text(expr), linked_text(column)),
        FormulaExpr::RunningTotal { expr, order_column } => format!("RUNNING_TOTAL({}, {})", expr_text(expr), linked_text(order_column)),
    }
}

fn filter_text(m: &FilterMod) -> String {
    match m {
        FilterMod::Equals { column, value } => format!("{} = \"{}\"", linked_text(column), value),
        FilterMod::AllColumn(c) => format!("ALL({})", linked_text(c)),
        FilterMod::AllTable => "ALL()".to_string(),
    }
}

fn filter_words(m: &FilterMod) -> String {
    match m {
        FilterMod::Equals { column, value } => format!("only rows where {} is {}", column, value),
        FilterMod::AllColumn(c) => format!("any filter on {} is taken off (share of total)", c),
        FilterMod::AllTable => "every filter is taken off".to_string(),
    }
}

/// One line of "How is this worked out?": a part of the formula, how deep it sits, and its value in the same rows and filters.
#[derive(Clone, Debug, PartialEq)]
pub struct ExplainLine {
    pub depth: usize,
    pub text: String,
    pub value: String,
}

/// "How is this worked out?" for a formula measure: the formula, its filters, the rows it reads and each part's value. Every value
/// is worked out by the same engine on the same rows as the measure itself, so the parts add up to the number shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Explanation {
    pub name: String,
    pub formula: String,
    pub kind: MeasureKind,
    pub value: EvalValue,
    pub value_text: String,
    pub rows_read: usize,
    pub table_rows: usize,
    pub stock_note: Option<String>,
    pub filters: Vec<String>,
    pub lines: Vec<ExplainLine>,
    pub notes: Vec<String>,
    /// The columns the formula reads, and the first rows of them (as text).
    pub sample_columns: Vec<String>,
    pub sample: Vec<Vec<String>>,
}

/// The rows of the sample in "How is this worked out?".
pub const EXPLAIN_SAMPLE_ROWS: usize = 20;

fn rows_in_context(df: &DataFrame, ctx: &FilterContext) -> Result<usize> {
    if ctx.is_empty() {
        return Ok(df.height());
    }
    let mut lf = df.clone().lazy();
    for (c, v) in ctx {
        lf = lf.filter(col(c.as_str()).cast(DataType::String).eq(lit(v.as_str())));
    }
    let out = lf.select([len().alias("__n")]).collect()?;
    Ok(out.column("__n")?.cast(&DataType::UInt64)?.u64()?.get(0).unwrap_or(0) as usize)
}

struct Walk<'a> {
    df: &'a DataFrame,
    /// M2: the table's "Treat as" choices, for the notes on a rate or a balance.
    roles: &'a crate::treat_as::Roles,
    lines: Vec<ExplainLine>,
    filters: Vec<String>,
    notes: Vec<String>,
    columns: Vec<String>,
    visiting: BTreeSet<String>,
}

impl Walk<'_> {
    fn add_col(&mut self, c: &str) {
        if !self.columns.iter().any(|x| x == c) {
            self.columns.push(c.to_string());
        }
    }

    fn go(&mut self, engine: &mut FormulaEngine, e: &FormulaExpr, ctx: &FilterContext, depth: usize) -> Result<()> {
        let value = value_text(&engine.eval(self.df, e, ctx)?);
        let within = if ctx.is_empty() { String::new() } else { format!(" where {}", ctx.iter().map(|(c, v)| format!("{} is {}", c, v)).collect::<Vec<_>>().join(" and ")) };
        match e {
            FormulaExpr::Number(_) => {}
            FormulaExpr::MeasureRef(n) => {
                self.lines.push(ExplainLine { depth, text: format!("[{}]{}", n, within), value });
                if self.visiting.insert(n.clone()) {
                    if let Some(inner) = engine.measures.get(n).cloned() {
                        self.go(engine, &inner, ctx, depth + 1)?;
                    }
                    self.visiting.remove(n);
                }
            }
            FormulaExpr::Agg { func, column } => {
                self.add_col(column);
                let n = rows_in_context(self.df, ctx)?;
                let what = match func {
                    AggFn::Sum => "Sum",
                    AggFn::Avg => "Average",
                    AggFn::Min => "Smallest",
                    AggFn::Max => "Largest",
                    AggFn::Count => "Count of filled cells",
                };
                self.lines.push(ExplainLine { depth, text: format!("{} of {} over {} rows{}", what, linked_text(column), crate::models::format_with_commas(n as f64, 0), within), value });
                if *func == AggFn::Avg && self.roles.is_rate(column) {
                    let note = format!("AVG({}) is a plain average of a rate. A rate is usually weighted by its balance: WAVG({}, Balance).", column, column);
                    if !self.notes.contains(&note) {
                        self.notes.push(note);
                    }
                }
                if *func == AggFn::Sum && self.roles.is_balance(column) && self.df.height() > 0 {
                    let dates = date_columns_of(self.df);
                    if let Some(c) = crate::measures::snapshot_column(&dates, None) {
                        if distinct_dates(self.df, &c)? > 1 {
                            let note = format!("SUM({}) adds a balance over {} dates of {}. Mark the measure as Stock to read it on the last date only.", column, distinct_dates(self.df, &c)?, c);
                            if !self.notes.contains(&note) {
                                self.notes.push(note);
                            }
                        }
                    }
                }
            }
            FormulaExpr::WAvg { column, weight } => {
                self.add_col(column);
                self.add_col(weight);
                let n = rows_in_context(self.df, ctx)?;
                self.lines.push(ExplainLine { depth, text: format!("Weighted average of {} by {} over {} rows (sum of {} \u{d7} {}, over the sum of {}){}", linked_text(column), linked_text(weight), crate::models::format_with_commas(n as f64, 0), linked_text(column), linked_text(weight), linked_text(weight), within), value });
            }
            FormulaExpr::UnaryNeg(a) => {
                self.lines.push(ExplainLine { depth, text: "Minus".to_string(), value });
                self.go(engine, a, ctx, depth + 1)?;
            }
            FormulaExpr::Binary { op, left, right } => {
                let w = match op {
                    BinOp::Add => "Added",
                    BinOp::Sub => "First less second",
                    BinOp::Mul => "Multiplied",
                    BinOp::Div => "First divided by second",
                };
                self.lines.push(ExplainLine { depth, text: format!("{}: {}", w, expr_text(e)), value });
                self.go(engine, left, ctx, depth + 1)?;
                self.go(engine, right, ctx, depth + 1)?;
            }
            FormulaExpr::Divide { num, den, alt } => {
                self.lines.push(ExplainLine { depth, text: "Safe divide: the first over the second (blank, with the reason, when the second is 0)".to_string(), value });
                self.go(engine, num, ctx, depth + 1)?;
                self.go(engine, den, ctx, depth + 1)?;
                if let Some(a) = alt {
                    self.go(engine, a, ctx, depth + 1)?;
                }
            }
            FormulaExpr::Calculate { expr, mods } => {
                let mut new_ctx = ctx.clone();
                for m in mods {
                    let w = filter_words(m);
                    if !self.filters.contains(&w) {
                        self.filters.push(w);
                    }
                    match m {
                        FilterMod::Equals { column, value } => {
                            self.add_col(column);
                            new_ctx.insert(column.clone(), value.clone());
                        }
                        FilterMod::AllColumn(c) => {
                            new_ctx.remove(c);
                        }
                        FilterMod::AllTable => new_ctx.clear(),
                    }
                }
                self.lines.push(ExplainLine { depth, text: format!("With filters: {}", mods.iter().map(filter_text).collect::<Vec<_>>().join(", ")), value });
                self.go(engine, expr, &new_ctx, depth + 1)?;
            }
            FormulaExpr::Rank { expr, column } => {
                self.add_col(column);
                self.lines.push(ExplainLine { depth, text: format!("Rank of {} among the values of {} (1 = largest)", expr_text(expr), column), value });
            }
            FormulaExpr::RunningTotal { expr, order_column } => {
                self.add_col(order_column);
                self.lines.push(ExplainLine { depth, text: format!("Running total of {} in the order of {}", expr_text(expr), order_column), value });
            }
        }
        Ok(())
    }
}

fn cell_text(c: &Series, row: usize) -> String {
    match c.cast(&DataType::String) {
        Ok(s) => s.str().ok().and_then(|x| x.get(row).map(str::to_string)).unwrap_or_default(),
        Err(_) => String::new(),
    }
}

/// "How is this worked out?" for the saved formula measure `name` (or a draft: `draft` = its formula and settings).
pub fn explain_measure(engine: &mut FormulaEngine, df: &DataFrame, name: &str, draft: Option<(&str, &MeasureMeta)>, metas: &BTreeMap<String, MeasureMeta>, roles: &crate::treat_as::Roles) -> Result<Explanation> {
    let (formula, expr, own) = match draft {
        Some((f, m)) => (f.to_string(), parse_formula(f)?, m.clone()),
        None => {
            let expr = engine.measures.get(name).cloned().ok_or_else(|| anyhow!("Unknown measure [{}]", name))?;
            (expr_text(&expr), expr, metas.get(name).cloned().unwrap_or_default())
        }
    };
    let (value, cut, rows) = eval_measure_expr(engine, df, name, &expr, &own, metas)?;
    let mut w = Walk { df: &rows, roles, lines: Vec::new(), filters: Vec::new(), notes: Vec::new(), columns: Vec::new(), visiting: BTreeSet::new() };
    w.visiting.insert(name.to_string());
    w.go(engine, &expr, &FilterContext::new(), 0)?;
    // M2: the parts above are totals over every date; the value is the total divided by the dates
    if let Some(n) = cut.as_ref().and_then(|c| c.average_of) {
        w.lines.push(ExplainLine { depth: 0, text: format!("Divided by the {} dates, for the average balance", crate::models::format_with_commas(n as f64, 0)), value: value_text(&value) });
    }
    if let Some(c) = cut.as_ref().filter(|c| !c.column.is_empty()) {
        if !w.columns.contains(&c.column) {
            w.columns.insert(0, c.column.clone());
        }
    }
    let present: Vec<String> = w.columns.iter().filter(|c| rows.column(c).is_ok()).cloned().collect();
    let take = rows.height().min(EXPLAIN_SAMPLE_ROWS);
    let mut sample = Vec::with_capacity(take);
    if !present.is_empty() {
        let head = rows.select(present.iter().map(|s| s.as_str()))?.head(Some(take));
        for r in 0..head.height() {
            sample.push(head.get_columns().iter().map(|c| cell_text(c, r)).collect());
        }
    }
    Ok(Explanation {
        name: name.to_string(),
        formula,
        kind: own.kind,
        value_text: value_text(&value),
        value,
        rows_read: rows.height(),
        table_rows: df.height(),
        stock_note: cut.as_ref().map(StockCut::words),
        filters: w.filters,
        lines: w.lines,
        notes: w.notes,
        sample_columns: present,
        sample,
    })
}

/// R10: a formula measure renamed from `old` to `new`: the formulas that use `[old]` now use `[new]`.
pub fn rename_in_formulas(list: &mut [crate::model::SavedFormulaMeasure], old: &str, new: &str) {
    let from = format!("[{}]", old);
    let to = format!("[{}]", new);
    for f in list.iter_mut() {
        if f.formula.contains(&from) {
            f.formula = f.formula.replace(&from, &to);
        }
    }
}
