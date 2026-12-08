//! OB3d — DAX-Style Formula Measures (Parser, Filter-Context Evaluator, Memoized Cache).
//!
//! Supports:
//! - Base aggregations: `SUM(col)`, `AVG(col)`, `MIN(col)`, `MAX(col)`, `COUNT(col)`
//! - Measure references: `[MeasureName]` (resolved recursively with cycle detection)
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
            Some(Token::Ident(s)) | Some(Token::Str(s)) | Some(Token::BracketIdent(s)) => Ok(s),
            other => bail!("Expected column name, found {:?}", other),
        }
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
        let Some(Token::Ident(first)) = self.next() else {
            bail!("Expected filter expression (e.g. Region = \"Dhaka\" or ALL(Region))");
        };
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
    /// Cached 1-based competition ranks keyed by `(expr_key, rank_col, outer_ctx)` -> `(peer_val -> rank)`.
    rank_cache: BTreeMap<(String, String, FilterContext), (HashMap<String, f64>, Vec<f64>)>,
    /// Cached prefix sums keyed by `(expr_key, order_col, outer_ctx)` -> `(order_val -> running_total)`.
    running_total_cache: BTreeMap<(String, String, FilterContext), HashMap<String, f64>>,
    /// Signature of the DataFrame currently cached (`height`, `width`, `first_col_name`, `first_col_ptr`).
    df_sig: Option<(usize, usize, String, usize)>,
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

fn dataframe_signature(df: &DataFrame) -> (usize, usize, String, usize) {
    let (name, ptr) = df
        .get_columns()
        .first()
        .map(|c| {
            let p = c.chunks().first().map(|a| a.as_ref() as *const _ as *const () as usize).unwrap_or(0);
            (c.name().to_string(), p)
        })
        .unwrap_or_default();
    (df.height(), df.width(), name, ptr)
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
        self.rank_cache.clear();
        self.running_total_cache.clear();
        self.df_sig = None;
        self.cache_hits = 0;
        self.cache_misses = 0;
    }

    fn ensure_df_cache(&mut self, df: &DataFrame) {
        let sig = dataframe_signature(df);
        if self.df_sig.as_ref() != Some(&sig) {
            self.cache.clear();
            self.agg_group_cache.clear();
            self.rank_cache.clear();
            self.running_total_cache.clear();
            self.df_sig = Some(sig);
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

    /// Collect a full `LazyFrame` (streaming) and evaluate `formula` under `ctx`.
    pub fn eval_lazy_str(
        &mut self,
        lf: LazyFrame,
        formula: &str,
        ctx: &FilterContext,
    ) -> Result<EvalValue> {
        let expr = parse_formula(formula)?;
        let df = lf.with_streaming(true).collect()?;
        self.eval(&df, &expr, ctx)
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

    let group_exprs: Vec<Expr> = key_aliases.iter().map(|a| col(a)).collect();
    let agg_expr = match func {
        AggFn::Sum => col(agg_src_alias).sum().alias(val_alias),
        AggFn::Avg => col(agg_src_alias).mean().alias(val_alias),
        AggFn::Min => col(agg_src_alias).min().alias(val_alias),
        AggFn::Max => col(agg_src_alias).max().alias(val_alias),
        AggFn::Count => col(agg_src_alias).count().cast(DataType::Float64).alias(val_alias),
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

use crate::measures::{MeasureKind, MeasureMeta};

/// The rows a Stock measure reads: the balances of the last date of its snapshot column. `column` is empty when the table has no
/// date column (every row is then taken as one day).
#[derive(Clone, Debug, PartialEq)]
pub struct StockCut {
    pub column: String,
    pub date: Option<chrono::NaiveDate>,
    pub rows: usize,
    pub of_rows: usize,
}

impl StockCut {
    /// "Balances on 31 Oct 2026, the last date in Process Date (1,204 of 14,400 rows)".
    pub fn words(&self) -> String {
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
    if dates.is_empty() {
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
    if meta.kind != MeasureKind::Stock {
        return Ok((df.clone(), None));
    }
    let Some(c) = stock_column(df, who, meta)? else {
        return Ok((df.clone(), Some(StockCut { column: String::new(), date: None, rows: df.height(), of_rows: df.height() })));
    };
    let day = col(c.as_str()).cast(DataType::Date);
    let cut = df.clone().lazy().filter(day.clone().eq(day.clone().max())).collect().with_context(|| format!("Could not read the last date of '{}'", c))?;
    let date = cut
        .clone()
        .lazy()
        .select([col(c.as_str()).cast(DataType::Date).cast(DataType::Int32).max().alias("__d")])
        .collect()
        .ok()
        .and_then(|d| d.column("__d").ok().and_then(|x| x.i32().ok().and_then(|v| v.get(0))))
        .and_then(crate::dates::date_from_days);
    let rows = cut.height();
    Ok((cut, Some(StockCut { column: c, date, rows, of_rows: df.height() })))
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
            FormulaExpr::Number(_) | FormulaExpr::Agg { .. } => {}
        }
    }
    let mut out = Vec::new();
    walk(engine, expr, &mut out);
    out
}

/// A measure that is not a Stock and uses a Stock measure would add balances across dates: refused when the table holds more than
/// one date (a one-date table has nothing to add up).
fn stock_use_refusal(engine: &FormulaEngine, df: &DataFrame, who: &str, expr: &FormulaExpr, own: &MeasureMeta, metas: &BTreeMap<String, MeasureMeta>) -> Result<()> {
    if own.kind == MeasureKind::Stock {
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
    let (rows, cut) = measure_rows(df, who, own)?;
    let v = engine.eval(&rows, expr, &FilterContext::new())?;
    Ok((v, cut, rows))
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
        FormulaExpr::Agg { func, column } => format!("{}({})", agg(*func), column),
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
        FormulaExpr::Rank { expr, column } => format!("RANK({}, {})", expr_text(expr), column),
        FormulaExpr::RunningTotal { expr, order_column } => format!("RUNNING_TOTAL({}, {})", expr_text(expr), order_column),
    }
}

fn filter_text(m: &FilterMod) -> String {
    match m {
        FilterMod::Equals { column, value } => format!("{} = \"{}\"", column, value),
        FilterMod::AllColumn(c) => format!("ALL({})", c),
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
                self.lines.push(ExplainLine { depth, text: format!("{} of {} over {} rows{}", what, column, crate::models::format_with_commas(n as f64, 0), within), value });
                if *func == AggFn::Avg && crate::summary::is_rate_like_name(column) {
                    let note = format!("AVG({}) is a plain average of a rate. A rate is usually weighted by its balance; for that, use a KPI card's weighted average.", column);
                    if !self.notes.contains(&note) {
                        self.notes.push(note);
                    }
                }
                if *func == AggFn::Sum && crate::measures::suggest(column) == Some(crate::measures::ColumnTag::Balance) && self.df.height() > 0 {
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
pub fn explain_measure(engine: &mut FormulaEngine, df: &DataFrame, name: &str, draft: Option<(&str, &MeasureMeta)>, metas: &BTreeMap<String, MeasureMeta>) -> Result<Explanation> {
    let (formula, expr, own) = match draft {
        Some((f, m)) => (f.to_string(), parse_formula(f)?, m.clone()),
        None => {
            let expr = engine.measures.get(name).cloned().ok_or_else(|| anyhow!("Unknown measure [{}]", name))?;
            (expr_text(&expr), expr, metas.get(name).cloned().unwrap_or_default())
        }
    };
    let (value, cut, rows) = eval_measure_expr(engine, df, name, &expr, &own, metas)?;
    let mut w = Walk { df: &rows, lines: Vec::new(), filters: Vec::new(), notes: Vec::new(), columns: Vec::new(), visiting: BTreeSet::new() };
    w.visiting.insert(name.to_string());
    w.go(engine, &expr, &FilterContext::new(), 0)?;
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
