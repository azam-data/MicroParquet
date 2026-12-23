//! Q3b: the table a formula measure is worked out on. Before, it was always the open tab, so a measure gave "Column 'Balance'
//! not found" on a visual tab, and one that named its table (`SUM(alco_deposits[Balance])`, as the prototype writes measures)
//! failed even on that table. Now, in this order:
//! 1. a table the formula names (`alco_deposits[...]`) that is an open table of the project and not a lookup of its links;
//! 2. a table linked to every lookup table the formula names (R11: the open tab if it is, else the one tab that is);
//! 3. the open table, or the table a visual, pivot or chart on screen is drawn from, when it has every column the formula reads;
//! 4. else the one open table that has them all.
//!
//! A table other than the open one is said in a note, so the number is never shown without saying where it came from.

use crate::ui::prelude::*;

impl MicroParquetApp {
    /// The tab at `i` itself when it is a plain table, else the table it is drawn from (`None` when there is none).
    pub(crate) fn data_tab_behind_index(&self, i: usize) -> Option<usize> {
        self.data_tab_behind(i)
    }

    /// An open tab that holds rows of its own (not a chart, not a pivot, opened).
    fn plain_table(&self, i: usize) -> bool {
        self.tabs.get(i).is_some_and(|t| !self.chart_tabs.contains_key(&t.id) && !self.tab_is_pivot(i) && !matches!(t.source, TabSource::Unavailable { .. }))
    }

    /// The table the tab on screen is drawn from: itself for a plain table, a chart's source, a pivot's origin.
    fn data_tab_behind(&self, i: usize) -> Option<usize> {
        let t = self.tabs.get(i)?;
        if self.plain_table(i) {
            return Some(i);
        }
        let id = match self.chart_tabs.get(&t.id) {
            Some(info) => info.source_tab?,
            None => self.pivot_origin_tab(t.id)?,
        };
        self.tab_position(id).filter(|j| self.plain_table(*j))
    }

    /// R11 + Q3b: the tab a formula measure is worked out on and, when it is not the open tab, why (see the module note).
    pub(crate) fn measure_tab_for(&self, name: &str, draft: Option<&str>) -> (usize, Option<String>) {
        use micro_parquet::formula_measures as fm;
        let active = self.active_tab;
        let (engine, _) = self.project.model.formula_engine();
        let expr = match draft {
            Some(f) => fm::parse_formula(f).ok(),
            None => engine.measures.get(name).cloned(),
        };
        let Some(expr) = expr else { return (active, None) };
        let cols = fm::referenced_columns(&engine, &expr);
        let open_title = self.tabs.get(active).map(|t| t.title.clone()).unwrap_or_default();
        let key_of = |i: usize| self.tabs.get(i).and_then(|t| self.project.keys.get(&t.id)).cloned().unwrap_or_default();
        let mut titles: Vec<String> = Vec::new();
        for t in cols.iter().filter_map(|c| c.split_once(" \u{b7} ").map(|(t, _)| t.trim().to_string())) {
            if !titles.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                titles.push(t);
            }
        }
        let note = |i: usize, why: String| if i == active { (i, None) } else { (i, Some(why)) };

        // 1. a table the formula names itself (a lookup table of the model's links is a linked table, not the measure's own)
        let links = self.project.model.all_links();
        let is_lookup = |i: usize| links.iter().any(|l| l.lookup_tab == key_of(i));
        let own: Vec<usize> = (0..self.tabs.len()).filter(|i| self.plain_table(*i) && !is_lookup(*i) && titles.iter().any(|t| self.names_tab(*i, t))).collect();
        if let [i] = own.as_slice() {
            let used = self.tabs[*i].title.clone();
            return note(*i, format!("Worked out on '{used}', the table the formula names; the open tab is '{open_title}'."));
        }
        let lookups: Vec<&String> = titles.iter().filter(|t| !own.iter().any(|i| self.names_tab(*i, t))).collect();

        // 2. the table linked to every lookup the formula names
        if !lookups.is_empty() && self.project.active {
            let covers = |key: &str| lookups.iter().all(|t| links.iter().any(|l| l.data_tab == key && self.model_tab_title(&l.lookup_tab).trim_end_matches(" (not open)").trim().eq_ignore_ascii_case(t)));
            let base = self.data_tab_behind(active).unwrap_or(active);
            if covers(&key_of(base)) {
                return note(base, format!("Worked out on '{}', the table the open tab '{open_title}' is drawn from.", self.tabs[base].title));
            }
            let mut keys: Vec<String> = links.iter().map(|l| l.data_tab.clone()).filter(|k| covers(k)).collect();
            keys.sort();
            keys.dedup();
            let found: Vec<usize> = keys.iter().filter_map(|k| self.model_tab_id(k)).filter_map(|id| self.tab_position(id)).collect();
            if let [i] = found.as_slice() {
                let used = self.tabs[*i].title.clone();
                let names = lookups.iter().map(|t| format!("'{t}'")).collect::<Vec<_>>().join(" and ");
                return note(*i, format!("Worked out on '{used}', the table linked to {names}; the open table '{open_title}' is not linked to it."));
            }
            return (active, None);
        }

        // 3. and 4. a formula on the table's own columns
        let plain: Vec<&String> = cols.iter().filter(|c| !c.contains(" \u{b7} ")).collect();
        let has_all = |i: usize| {
            let have = self.tabs[i].available_columns();
            plain.iter().all(|c| have.iter().any(|h| h.eq_ignore_ascii_case(c)))
        };
        let base = self.data_tab_behind(active);
        if let Some(b) = base.filter(|b| has_all(*b)) {
            return note(b, format!("Worked out on '{}', the table the open tab '{open_title}' is drawn from.", self.tabs[b].title));
        }
        if plain.is_empty() {
            return (base.unwrap_or(active), None);
        }
        let all: Vec<usize> = (0..self.tabs.len()).filter(|i| self.plain_table(*i) && has_all(*i)).collect();
        match all.as_slice() {
            [i] => note(*i, format!("Worked out on '{}', the one open table with the columns the formula reads.", self.tabs[*i].title)),
            _ => (base.unwrap_or(active), None),
        }
    }

    /// True when `name` (as typed before `[Column]`) names the tab at `i`: its title, its title without a file extension, or its
    /// project key. Case is ignored.
    pub(crate) fn names_tab(&self, i: usize, name: &str) -> bool {
        let Some(t) = self.tabs.get(i) else { return false };
        let key = self.project.keys.get(&t.id).cloned().unwrap_or_default();
        let title = t.title.trim();
        let stem = std::path::Path::new(title).file_stem().and_then(|x| x.to_str()).unwrap_or(title).trim();
        let n = name.trim();
        n.eq_ignore_ascii_case(title) || n.eq_ignore_ascii_case(stem) || (!key.is_empty() && n.eq_ignore_ascii_case(&key))
    }

    /// Q3b: a KPI card set to a formula measure (made on the Measures page) as the card the engine works out: the measure on
    /// every row of its table (`formula_measures::kpi_card_for`), keeping the card's own title, format and target. `None` for
    /// any other card. Before, a card looked only in the Model's column measures and said the measure "is not in the model".
    pub(crate) fn kpi_formula_spec(&self, card: &micro_parquet::kpi::KpiSpec) -> Result<Option<micro_parquet::kpi::KpiSpec>, String> {
        use micro_parquet::kpi::KpiSource;
        let KpiSource::Measure(name) = &card.source else { return Ok(None) };
        if name.is_empty() || self.project.model.measures.iter().any(|m| m.name() == name) {
            return Ok(None);
        }
        let Some(rec) = self.project.model.formula_measures.iter().find(|f| &f.name == name) else { return Ok(None) };
        let (i, _) = self.measure_tab_for(name, None);
        let Some(t) = self.tabs.get(i).filter(|_| self.plain_table(i)) else {
            return Err(format!("Open the table the measure [{name}] is worked out on: the card reads it."));
        };
        let Some(key) = self.project.keys.get(&t.id) else {
            return Err(format!("Save the project once so the card can find '{}', the table of [{name}].", t.title));
        };
        let made = micro_parquet::formula_measures::kpi_card_for(name, key, &rec.meta).map_err(|e| format!("{e:#}"))?;
        let mut spec = card.clone();
        spec.source = made.source;
        spec.table_stat = made.table_stat;
        if spec.unit == micro_parquet::kpi::KpiUnit::default() {
            spec.unit = made.unit;
        }
        if spec.target.is_none() {
            spec.target = made.target;
            spec.good_direction = made.good_direction;
        }
        Ok(Some(spec))
    }
}
