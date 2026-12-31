//! What an item of a page reads of its table: the fields that make its groups at every level the author designed, the filters that reach
//! it, and the values with the way each is added up. The merged table of a viewer file (`merge`) holds this and nothing else.

use crate::charts::extended::{is_design, is_recipe, wells, Well};
use crate::charts::spec::{ChartAgg, ChartKind, ChartSpec};
use crate::dashboard::{ItemSource, PageFilter};
use crate::dates::DateFieldRef;
use crate::formula_measures::{AggFn, FilterMod, FormulaExpr};
use crate::kpi::{KpiSource, KpiSpec, TableStat, TargetSource};
use crate::measures::NamedMeasure;
use crate::model::{ModelFieldRef, SavedFormulaMeasure};
use crate::models::{CondOp, FilterCondition, PivotAgg, PivotFilter, PivotSpec, PivotValue, TimeAgg};
use crate::slicers::SlicerKind;
use crate::treat_as::Roles;
use polars::prelude::{DataType, Schema};
use std::collections::{BTreeMap, BTreeSet};

/// How the rows of a column become one number.
#[derive(Clone, Debug, PartialEq)]
pub enum Use {
    Sum,
    /// Averaged with the weights of this column.
    Weighted(String),
    Min,
    Max,
}

/// A choice of rows the author made (the item's own filter, or a page filter left out of the file).
#[derive(Clone, Debug)]
pub enum RowTest {
    Conditions(Vec<FilterCondition>),
    /// The filters of this pivot.
    Pivot(Box<PivotSpec>),
    /// A design's "Only the rows where".
    Only(crate::designs::OnlyRows),
}

/// The column that says whether a row passes the author's own filters ("1") or only names a date of the table ("0").
pub const KEEP: &str = "__mp_keep";

/// The column of a measure's own filters.
pub fn flag_name(i: usize) -> String {
    format!("__mp_m{i}")
}

/// `column` is "1".
pub fn is_on(column: &str) -> FilterCondition {
    FilterCondition { column: column.to_string(), op: CondOp::InList, values: vec!["1".to_string()], ..Default::default() }
}

#[derive(Clone, Debug, Default)]
pub struct Needs {
    /// Columns whose values make groups, as they are.
    pub dims: BTreeSet<String>,
    /// Date columns kept by day.
    pub days: BTreeSet<String>,
    /// The dates balances are read on: kept for every row of the table, filtered or not.
    pub clock: BTreeSet<String>,
    /// Dates used only by a part of them (the month): one date of each part is kept.
    pub parts: Vec<DateFieldRef>,
    pub lookups: Vec<ModelFieldRef>,
    pub values: BTreeMap<String, Use>,
    /// Columns whose filled cells are counted.
    pub counted: BTreeSet<String>,
    /// A row passes all of these, or is left out of every number.
    pub tests: Vec<RowTest>,
    /// The own filters of each named measure that has some.
    pub flags: Vec<Vec<FilterCondition>>,
    pub measures: Vec<NamedMeasure>,
    pub formulas: Vec<SavedFormulaMeasure>,
    pub calendar: bool,
    /// Every column the item names, also those of a kind of total that can't be merged.
    pub named: BTreeSet<String>,
    /// It looks at every column of the table.
    pub whole: bool,
    /// Why totals of its rows can't give this item's numbers. Its answers are then kept one by one.
    pub why_not: Option<String>,
}

/// What the needs are read against.
pub struct Table<'a> {
    pub schema: &'a Schema,
    pub roles: &'a Roles,
    pub data_tab: &'a str,
    /// Of the table's own balances.
    pub snapshot: Option<String>,
    /// The column linked to the Calendar.
    pub link: Option<String>,
    pub calendar_tab: String,
}

impl<'a> Table<'a> {
    pub fn new(schema: &'a Schema, roles: &'a Roles, data_tab: &'a str) -> Table<'a> {
        let cal = crate::model::scope().and_then(|c| c.calendar.clone());
        Table {
            schema,
            roles,
            data_tab,
            snapshot: crate::charts::closing::date_of(schema),
            link: cal.as_ref().and_then(|k| k.date_links.iter().find(|l| l.data_tab == data_tab).map(|l| l.column.clone())),
            calendar_tab: cal.map(|k| k.tab).unwrap_or_default(),
        }
    }

    fn is_date(&self, c: &str) -> bool {
        matches!(self.schema.get(c), Some(DataType::Date | DataType::Datetime(_, _)))
    }

    fn on_calendar(&self, m: &ModelFieldRef) -> bool {
        !self.calendar_tab.is_empty() && m.lookup_tab == self.calendar_tab
    }

    /// Whether a filter picks dates of the table, so that it moves the day a balance is read on.
    fn picks_dates(&self, column: &str, lookup: Option<&ModelFieldRef>) -> bool {
        match lookup {
            Some(m) => self.on_calendar(m),
            None => self.snapshot.as_deref() == Some(column) || self.link.as_deref() == Some(column),
        }
    }
}

impl Needs {
    fn refuse(&mut self, why: impl Into<String>) {
        self.why_not.get_or_insert(why.into());
    }

    fn see(&mut self, c: &str) {
        self.named.insert(c.to_string());
    }

    fn day(&mut self, c: &str) {
        self.days.insert(c.to_string());
    }

    /// The day balances are read on, and the day of the Calendar.
    fn clocks(&mut self, t: &Table) {
        for c in [&t.snapshot, &t.link].into_iter().flatten() {
            self.clock.insert(c.clone());
            self.day(c);
        }
    }

    fn column(&mut self, t: &Table, c: &str) {
        self.see(c);
        match t.schema.get(c) {
            // a date and time makes groups by its time as well
            Some(DataType::Date) => self.day(c),
            Some(_) => {
                self.dims.insert(c.to_string());
            }
            None => self.refuse(format!("the column '{c}' is not in the table")),
        }
    }

    fn lookup(&mut self, t: &Table, m: &ModelFieldRef) {
        if t.on_calendar(m) {
            self.calendar = true;
            self.clocks(t);
        } else if !self.lookups.contains(m) {
            self.lookups.push(m.clone());
        }
    }

    fn label(&mut self, t: &Table, name: &str, part: Option<&DateFieldRef>, model: Option<&ModelFieldRef>) {
        match (part.filter(|p| p.name == name), model.filter(|m| m.name == name)) {
            (Some(p), _) => {
                if !self.parts.contains(p) {
                    self.parts.push(p.clone());
                }
            }
            (None, Some(m)) => self.lookup(t, m),
            (None, None) => self.column(t, name),
        }
    }

    /// A page filter, or a click on another item, that can reach this one.
    pub fn pick(&mut self, t: &Table, f: &PageFilter) {
        self.label(t, &f.field, None, f.model.as_ref());
    }

    fn value(&mut self, t: &Table, c: &str, how: Use) {
        self.see(c);
        if !t.schema.get(c).is_some_and(|d| d.is_numeric()) {
            return self.refuse(format!("'{c}' is not a number column"));
        }
        if t.roles.is_balance(c) {
            self.clocks(t);
        }
        match self.values.get(c) {
            Some(old) if *old != how => self.refuse(format!("'{c}' is added up in two different ways")),
            _ => {
                self.values.insert(c.to_string(), how);
            }
        }
    }

    fn weighted(&mut self, t: &Table, c: &str, w: Option<&str>) {
        self.see(c);
        match w.map(str::trim).filter(|w| !w.is_empty()) {
            Some(w) => {
                self.value(t, c, Use::Weighted(w.to_string()));
                self.value(t, w, Use::Sum);
            }
            None => self.refuse(format!("the average of '{c}' has no weight")),
        }
    }

    fn time(&mut self, t: &Table, name: &str, agg: TimeAgg, weight: Option<&str>) {
        self.calendar = true;
        self.clocks(t);
        self.see(name);
        match agg {
            TimeAgg::Measure => self.measure(t, name),
            TimeAgg::CountAtClosing => {
                self.counted.insert(name.to_string());
            }
            TimeAgg::DistinctCountAtClosing => self.refuse("different values are counted, and such counts don't add up"),
            TimeAgg::WAvgAtClosing => self.weighted(t, name, weight),
            TimeAgg::ClosingBalance | TimeAgg::OpeningBalance | TimeAgg::AverageBalance | TimeAgg::TotalFlow | TimeAgg::PeriodAmount => self.value(t, name, Use::Sum),
        }
    }

    fn measure(&mut self, t: &Table, name: &str) {
        if self.measures.iter().any(|m| m.name() == name) {
            return;
        }
        let Some(m) = crate::measures::find_measure(name) else { return self.refuse(format!("the measure '{name}' is not in the model")) };
        let at = self.measures.len();
        self.measures.push(m.clone());
        match m {
            NamedMeasure::Base { column, aggregation, filters, weight, .. } => {
                self.time(t, &column, aggregation, weight.as_deref());
                let (dates, rows) = self.split(t, filters);
                let mut kept = dates;
                if !rows.is_empty() {
                    kept.push(is_on(&flag_name(self.flags.len())));
                    self.flags.push(rows);
                }
                if let NamedMeasure::Base { filters, .. } = &mut self.measures[at] {
                    *filters = kept;
                }
            }
            NamedMeasure::Ratio { numerator, denominator, .. } => {
                for term in numerator.iter().chain(&denominator) {
                    self.measure(t, &term.measure);
                }
            }
            NamedMeasure::Plan { .. } => self.refuse("it is set against a budget table"),
        }
    }

    /// The conditions that pick dates stay as they are; the others only pick rows, and are settled when the file is made.
    fn split(&mut self, t: &Table, all: Vec<FilterCondition>) -> (Vec<FilterCondition>, Vec<FilterCondition>) {
        let (dates, rows): (Vec<_>, Vec<_>) = all.into_iter().partition(|c| t.picks_dates(&c.column, c.lookup.as_ref()));
        for c in &dates {
            match &c.lookup {
                Some(m) => self.lookup(t, m),
                None => self.day(&c.column),
            }
        }
        (dates, rows)
    }

    fn formula(&mut self, t: &Table, name: &str) {
        if self.formulas.iter().any(|f| f.name == name) {
            return;
        }
        let Some(f) = crate::formula_measures::find_formula_measure(name) else { return self.refuse(format!("the measure [{name}] is not in the project")) };
        self.formulas.push(f.clone());
        if f.meta.kind == crate::measures::MeasureKind::Stock {
            self.clocks(t);
            if let Some(d) = f.meta.date_column.as_deref().filter(|d| t.is_date(d)) {
                self.clock.insert(d.to_string());
                self.day(d);
            }
        }
        match crate::formula_measures::parse_formula(&f.formula) {
            Ok(e) => self.expr(t, &e),
            Err(_) => self.refuse(format!("the formula of [{name}] can't be read")),
        }
    }

    /// A column as a formula names it: in any case, or behind its own table's name.
    fn named(&mut self, t: &Table, c: &str) -> Option<String> {
        let own = match c.split_once(" \u{b7} ") {
            Some((table, column)) if crate::formula_measures::names_own_table(table, t.data_tab) => column,
            Some(_) => {
                self.refuse(format!("its formula reads {}, a column of a linked table", crate::formula_measures::linked_text(c)));
                return None;
            }
            None => c,
        };
        let found = t.schema.iter_names().find(|n| n.as_str() == own).or_else(|| t.schema.iter_names().find(|n| n.eq_ignore_ascii_case(own.trim())));
        if found.is_none() {
            self.refuse(format!("the column '{own}' is not in the table"));
        }
        found.map(|n| n.to_string())
    }

    fn expr(&mut self, t: &Table, e: &FormulaExpr) {
        match e {
            FormulaExpr::Number(_) => {}
            FormulaExpr::MeasureRef(n) => self.formula(t, n),
            FormulaExpr::Agg { func, column } => {
                let Some(c) = self.named(t, column) else { return };
                match func {
                    AggFn::Sum | AggFn::Avg => self.value(t, &c, Use::Sum),
                    AggFn::Min => self.value(t, &c, Use::Min),
                    AggFn::Max => self.value(t, &c, Use::Max),
                    AggFn::Count => {
                        self.counted.insert(c);
                    }
                }
            }
            FormulaExpr::WAvg { column, weight } => {
                if let (Some(c), Some(w)) = (self.named(t, column), self.named(t, weight)) {
                    self.weighted(t, &c, Some(&w));
                }
            }
            FormulaExpr::UnaryNeg(a) => self.expr(t, a),
            FormulaExpr::Binary { left, right, .. } => {
                self.expr(t, left);
                self.expr(t, right);
            }
            FormulaExpr::Divide { num, den, alt } => {
                self.expr(t, num);
                self.expr(t, den);
                if let Some(a) = alt {
                    self.expr(t, a);
                }
            }
            FormulaExpr::Calculate { expr, mods } => {
                for m in mods {
                    if let FilterMod::Equals { column, .. } | FilterMod::AllColumn(column) = m {
                        if let Some(c) = self.named(t, column) {
                            self.column(t, &c);
                        }
                    }
                }
                self.expr(t, expr);
            }
            FormulaExpr::Rank { expr, column } | FormulaExpr::RunningTotal { expr, order_column: column } => {
                if let Some(c) = self.named(t, column) {
                    self.column(t, &c);
                }
                self.expr(t, expr);
            }
        }
    }

    fn chart(&mut self, t: &Table, s: &mut ChartSpec) {
        if s.python.is_some() {
            self.refuse("Python draws it");
        }
        if matches!(s.kind, ChartKind::Scatter | ChartKind::Bubble | ChartKind::Histogram | ChartKind::BoxPlot) {
            self.refuse("it draws the rows themselves");
        }
        for m in s.value_model_fields() {
            self.lookup(t, &m.clone());
            self.refuse("it adds up a column of a linked table");
        }
        if s.drill.is_empty() {
            self.label(t, &s.category, s.category_part.as_ref(), s.category_model.as_ref());
        }
        for l in &s.drill {
            self.label(t, &l.name, l.part.as_ref(), l.model.as_ref());
        }
        for (name, part, model) in [(&s.series, &s.series_part, &s.series_model), (&s.facet, &s.facet_part, &s.facet_model)] {
            if let Some(n) = name.as_deref().filter(|n| !n.trim().is_empty()) {
                self.label(t, n, part.as_ref(), model.as_ref());
            }
        }
        for m in s.measure_list().iter().chain(s.size.iter()) {
            let column = m.column.as_deref().unwrap_or_default();
            self.see(column);
            if let Some(time) = m.time {
                self.time(t, column, time.agg, m.weight.as_deref());
                continue;
            }
            match m.agg {
                ChartAgg::Count => {}
                ChartAgg::Sum | ChartAgg::Average => self.value(t, column, Use::Sum),
                ChartAgg::Min => self.value(t, column, Use::Min),
                ChartAgg::Max => self.value(t, column, Use::Max),
                ChartAgg::WeightedAvg => self.weighted(t, column, m.weight.as_deref()),
            }
        }
        if !s.data_tab.is_empty() && s.measure_list().iter().any(|m| m.column.as_deref().is_some_and(|c| tagged_balance(t.data_tab, c))) {
            self.clocks(t);
        }
        let (dates, rows) = self.split(t, std::mem::take(&mut s.filters));
        s.filters = dates;
        if !rows.is_empty() {
            self.tests.push(RowTest::Conditions(rows));
        }
    }

    fn pivot_value(&mut self, t: &Table, v: &PivotValue) {
        if let Some(time) = v.time {
            return self.time(t, &v.field, time.agg, v.weight_col.as_deref());
        }
        if tagged_balance(t.data_tab, &v.field) {
            self.clocks(t);
        }
        self.see(&v.field);
        match v.agg {
            PivotAgg::Sum | PivotAgg::Average => self.value(t, &v.field, Use::Sum),
            PivotAgg::Min => self.value(t, &v.field, Use::Min),
            PivotAgg::Max => self.value(t, &v.field, Use::Max),
            PivotAgg::Count => {
                self.counted.insert(v.field.clone());
            }
            PivotAgg::CountDistinct => self.refuse("different values are counted, and such counts don't add up"),
            PivotAgg::WeightedAvg => self.weighted(t, &v.field, v.weight_col.as_deref()),
            PivotAgg::Formula => self.formula(t, &v.field),
        }
    }

    fn pivot(&mut self, t: &Table, s: &mut PivotSpec, on_page: &[PageFilter]) {
        let find = |s: &PivotSpec, name: &str| (s.date_fields.iter().find(|d| d.name == name).cloned(), s.model_fields.iter().find(|m| m.name == name).cloned());
        for f in s.rows.iter().chain(&s.columns) {
            let (part, model) = find(s, f);
            self.label(t, f, part.as_ref(), model.as_ref());
        }
        for m in s.model_fields.iter().filter(|m| s.values.iter().any(|v| m.name == v.field || Some(&m.name) == v.weight_col.as_ref())) {
            self.lookup(t, m);
            self.refuse("it adds up a column of a linked table");
        }
        for v in &s.values {
            self.pivot_value(t, v);
        }
        let mut settled: Vec<PivotFilter> = Vec::new();
        for f in std::mem::take(&mut s.filters) {
            let (part, model) = find(s, &f.field);
            let column = part.as_ref().map(|p| p.column.as_str()).unwrap_or(&f.field);
            // a pick on the page takes the place of the pivot's own filter on that field, so the field stays
            if f.values.is_empty() || t.picks_dates(column, model.as_ref()) || on_page.iter().any(|p| p.field == f.field) {
                self.label(t, &f.field, part.as_ref(), model.as_ref());
                s.filters.push(f);
            } else {
                settled.push(f);
            }
        }
        if !settled.is_empty() {
            self.tests.push(RowTest::Pivot(Box::new(PivotSpec { filters: settled, date_fields: s.date_fields.clone(), model_fields: s.model_fields.clone(), data_tab: s.data_tab.clone(), ..Default::default() })));
        }
        // fields the pivot no longer uses are not in the file
        let (m, d) = (std::mem::take(&mut s.model_fields), std::mem::take(&mut s.date_fields));
        s.model_fields = m.into_iter().filter(|f| s.uses_field(&f.name)).collect();
        s.date_fields = d.into_iter().filter(|f| s.uses_field(&f.name)).collect();
    }

    fn card(&mut self, t: &Table, k: &KpiSpec) {
        let Some(stat) = &k.table_stat else {
            self.calendar = true;
            self.clocks(t);
            match &k.source {
                KpiSource::Measure(n) => self.measure(t, n),
                KpiSource::Value { value, .. } => self.time(t, &value.field, value.time.unwrap_or_default().agg, value.weight_col.as_deref()),
            }
            if let Some(TargetSource::Measure(n)) = k.target.as_ref().map(|x| &x.source) {
                self.measure(t, n);
            }
            return;
        };
        if let Some(d) = k.closing_on.as_deref().filter(|d| t.is_date(d)) {
            self.clock.insert(d.to_string());
            self.day(d);
        }
        let KpiSource::Value { value, .. } = &k.source else { return self.refuse("its measure is not a column") };
        match stat {
            TableStat::Rows => {}
            TableStat::Value => self.pivot_value(t, value),
            TableStat::TopShare { dim, .. } => {
                self.column(t, dim);
                self.value(t, &value.field, Use::Sum);
            }
            TableStat::BlankCells => {
                self.whole = true;
                self.refuse("it looks at every cell of the table");
            }
        }
    }

    fn extended(&mut self, t: &Table, c: &crate::project::SavedExtendedChart) {
        let amount = |me: &mut Needs, name: &str| {
            if c.is_rate(name) {
                me.weighted(t, name, Some(&c.weight_col));
            } else {
                me.value(t, name, Use::Sum);
            }
        };
        if is_recipe(&c.kind) {
            let Some(r) = &c.recipe else { return };
            if r.every_row {
                self.refuse("it draws the rows themselves");
            }
            for f in &r.fields {
                match r.pick(&f.key) {
                    Some(p) if p.total && !r.every_row => amount(self, &p.column),
                    Some(p) => self.column(t, &p.column),
                    None => {}
                }
            }
            return;
        }
        if is_design(&c.kind) {
            let Some(u) = &c.design else { return };
            let Ok(d) = u.design() else { return self.refuse("its design is not known") };
            let picked = |k: crate::designs::Part| d.roles.iter().filter(move |r| r.kind == k).filter_map(|r| u.column(&r.key));
            let own = picked(crate::designs::Part::Amount).next();
            let weight = own.or(Some(c.weight_col.as_str()).filter(|w| t.schema.get(w).is_some_and(|x| x.is_numeric())));
            for r in &d.roles {
                let Some(column) = u.column(&r.key) else { continue };
                match r.kind {
                    crate::designs::Part::Rate => self.weighted(t, column, weight),
                    k if k.is_value() => self.value(t, column, Use::Sum),
                    // the hour of a date and time, and nothing finer, is what the design shows
                    _ => self.column(t, column),
                }
            }
            if let Some(o) = u.only.as_ref().filter(|o| !o.column.trim().is_empty()) {
                self.column(t, &o.column);
                if !t.picks_dates(&o.column, None) {
                    self.tests.push(RowTest::Only(o.clone()));
                }
            }
            return;
        }
        let kind = c.kind.trim().to_ascii_lowercase();
        if matches!(kind.as_str(), "dot strip" | "candlestick" | "gantt") || (kind == "dot plot" && c.val2_col.is_empty()) {
            self.refuse("it draws the rows themselves");
        }
        for d in wells(&c.kind) {
            let column = c.column(d.well);
            if column.is_empty() {
                continue;
            }
            match d.well {
                Well::Value | Well::Value2 | Well::Target => amount(self, column),
                Well::Category | Well::Level2 | Well::Date | Well::End => self.column(t, column),
            }
        }
    }

    /// What `source` reads, with the author's own filters taken out of it (they are settled in the stored rows). `picks` are the page
    /// filters and the clicks that can reach it.
    pub fn of(t: &Table, source: &mut ItemSource, picks: &[PageFilter]) -> Needs {
        let mut n = Needs::default();
        match source {
            ItemSource::Chart { spec, .. } => n.chart(t, spec),
            ItemSource::Pivot { spec, .. } => n.pivot(t, spec, picks),
            ItemSource::Kpi { spec, .. } => n.card(t, spec),
            ItemSource::Extended { chart, .. } => n.extended(t, chart),
            ItemSource::Text(_) | ItemSource::Image(_) | ItemSource::Slicer { .. } | ItemSource::Protected(_) => {}
        }
        for f in picks {
            n.pick(t, f);
        }
        // a pick only on part of a date moves the day of a balance, which the whole table's dates decide
        let clock: Vec<String> = n.parts.iter().map(|p| p.column.clone()).filter(|c| n.clock.contains(c) || n.days.contains(c)).collect();
        n.days.extend(clock);
        let twice: Vec<String> = n.values.keys().filter(|c| n.dims.contains(*c)).cloned().collect();
        if let Some(c) = twice.first() {
            n.refuse(format!("'{c}' makes groups and is added up"));
        }
        n
    }

    /// A page filter left out of the file, with what it had picked: the file holds only those rows. One on the dates stays a filter.
    pub fn settle(&mut self, t: &Table, source: &ItemSource, f: &PageFilter, values: &[String]) -> bool {
        // (a pivot takes a range of dates as a list of them, which can stand in for its own filter on that date)
        let dates = f.kind == SlicerKind::DateRange && matches!(source, ItemSource::Pivot { .. });
        if dates || t.picks_dates(&f.field, f.model.as_ref()) {
            self.pick(t, f);
            return false;
        }
        if f.kind.is_range() {
            self.tests.push(RowTest::Conditions(crate::slicers::condition(f, values).into_iter().collect()));
            return true;
        }
        let picks = [(f.clone(), values.to_vec())];
        self.tests.push(match source {
            ItemSource::Pivot { .. } | ItemSource::Kpi { .. } => RowTest::Pivot(Box::new(crate::dashboard::pivot_spec_with(&PivotSpec::default(), &picks))),
            _ => RowTest::Conditions(crate::dashboard::chart_spec_with(&ChartSpec::default(), &picks).filters),
        });
        true
    }

    /// The columns of the table to read for all this. In the table's order.
    pub fn columns(&self, t: &Table) -> Vec<String> {
        let links = crate::model::scope().map(|c| c.links.clone()).unwrap_or_default();
        let mut out: BTreeSet<String> = self.dims.iter().chain(&self.days).chain(&self.counted).chain(self.values.keys()).cloned().collect();
        out.extend(self.values.values().filter_map(|u| if let Use::Weighted(w) = u { Some(w.clone()) } else { None }));
        out.extend(self.parts.iter().map(|p| p.column.clone()));
        let link = |m: &ModelFieldRef, out: &mut BTreeSet<String>| {
            for l in links.iter().filter(|l| l.link.data_tab == m.data_tab && l.link.lookup_tab == m.lookup_tab) {
                out.extend(l.link.keys.iter().map(|k| k.data.clone()));
            }
        };
        out.extend(self.named.iter().cloned());
        for m in &self.lookups {
            link(m, &mut out);
        }
        let conditions = self.tests.iter().filter_map(|x| if let RowTest::Conditions(c) = x { Some(c) } else { None }).chain(&self.flags).flatten();
        for c in conditions {
            match &c.lookup {
                Some(m) => link(m, &mut out),
                None => {
                    out.insert(c.column.clone());
                }
            }
        }
        for x in &self.tests {
            match x {
                RowTest::Pivot(s) => {
                    for f in &s.filters {
                        match (s.date_fields.iter().find(|d| d.name == f.field), s.model_fields.iter().find(|m| m.name == f.field)) {
                            (Some(d), _) => {
                                out.insert(d.column.clone());
                            }
                            (None, Some(m)) => link(m, &mut out),
                            (None, None) => {
                                out.insert(f.field.clone());
                            }
                        }
                    }
                }
                RowTest::Only(o) => {
                    out.insert(o.column.clone());
                }
                RowTest::Conditions(_) => {}
            }
        }
        // the date the balances are on is found among all the dates of a table
        out.extend(t.schema.iter_names().filter(|n| t.is_date(n)).map(|n| n.to_string()));
        t.schema.iter_names().map(|n| n.to_string()).filter(|n| self.whole || out.contains(n)).collect()
    }
}

fn tagged_balance(data_tab: &str, column: &str) -> bool {
    crate::model::scope().is_some_and(|c| c.kinds.iter().any(|k| k.tab == data_tab && k.column == column && k.kind == crate::measures::ColumnTag::Balance))
}
