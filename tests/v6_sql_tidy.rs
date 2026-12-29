//! The SQL editor's Tidy / Format button (`sql_tidy::tidy`): one main part per line, indentation corrected, and never a
//! change of what the query does.

use micro_parquet::sql_run::run_step;
use micro_parquet::sql_tidy::tidy;
use polars::prelude::*;

fn t(q: &str) -> String {
    tidy(q).unwrap_or_else(|e| panic!("{q}\n{e:#}"))
}

#[test]
fn a_query_on_one_line_gets_one_line_per_main_part() {
    assert_eq!(
        t("select branch, sum(balance) as total from self where rate > 5 and balance>0 group by branch having sum(balance) > 10 order by total desc limit 5 offset 2;"),
        "SELECT branch, SUM(balance) AS total\nFROM self\nWHERE rate > 5 AND balance > 0\nGROUP BY branch\nHAVING SUM(balance) > 10\nORDER BY total DESC\nLIMIT 5 OFFSET 2;\n"
    );
}

#[test]
fn a_long_list_and_a_long_condition_are_split_and_indented() {
    let q = "select branch_code, branch_name, sum(balance) as total_balance, sum(balance * rate) / sum(balance) as average_rate from self where balance > 1000000 and rate between 5 and 9 and (segment = 'Corporate' or segment = 'SME') and branch_name is not null";
    let want = "\
SELECT
    branch_code,
    branch_name,
    SUM(balance) AS total_balance,
    SUM(balance * rate) / SUM(balance) AS average_rate
FROM self
WHERE balance > 1000000
    AND rate BETWEEN 5 AND 9
    AND (segment = 'Corporate' OR segment = 'SME')
    AND branch_name IS NOT NULL
";
    assert_eq!(t(q), want);
}

#[test]
fn wrong_indentation_is_corrected() {
    let q = "      SELECT Branch,\n  Balance\n             FROM self\n   \t      WHERE Balance > 5\n AND Rate > 2\n";
    assert_eq!(t(q), "SELECT Branch, Balance\nFROM self\nWHERE Balance > 5 AND Rate > 2\n");
}

#[test]
fn joins_named_queries_inner_queries_and_unions_are_laid_out() {
    let q = "with big as (select * from self where balance > 5), names as (select code, name from \"Branch master\") select b.code, n.name from big b left join names n on b.code = n.code and n.name <> 'From here to there, a long text' inner join (select code from self) z on z.code = b.code union all select code, 'x' from self";
    let want = "\
WITH big AS (
    SELECT *
    FROM self
    WHERE balance > 5
),
names AS (
    SELECT code, name
    FROM \"Branch master\"
)
SELECT b.code, n.name
FROM big b
LEFT JOIN names n
    ON b.code = n.code AND n.name <> 'From here to there, a long text'
INNER JOIN (
    SELECT code
    FROM self
) z ON z.code = b.code
UNION ALL
SELECT code, 'x'
FROM self
";
    assert_eq!(t(q), want);
}

#[test]
fn a_long_case_is_split_at_when_and_else() {
    let q = "select sum(case when rate > 9 and balance > 100 then balance when rate > 5 then balance / 2 else 0 end) as weighted_total from self";
    let want = "\
SELECT SUM(CASE
    WHEN rate > 9 AND balance > 100 THEN balance
    WHEN rate > 5 THEN balance / 2
    ELSE 0
END) AS weighted_total
FROM self
";
    assert_eq!(t(q), want);
}

#[test]
fn quoted_text_quoted_names_and_notes_stay_as_they_are() {
    let q = "select 'it''s  from   where', \"group  by\", `order by` -- from here,  select\n, 'two\n\n\n   lines  \n' /* where  x */ from self -- limit 5   \n-- the end, and  more\nwhere x = 1 -- last";
    let out = t(q);
    for part in ["'it''s  from   where'", "\"group  by\"", "`order by` -- from here,  select\n", "'two\n\n\n   lines  \n' /* where  x */", "FROM self -- limit 5\n-- the end, and  more\nWHERE x = 1 -- last\n"] {
        assert!(out.contains(part), "{part:?} is missing in\n{out}");
    }
}

#[test]
fn a_note_never_takes_in_the_code_after_it() {
    assert_eq!(t("select a -- first\n, b -- second\nfrom self"), "SELECT\n    a -- first\n    , b -- second\nFROM self\n");
    assert_eq!(t("select a from self where x = 1 -- why\nand y = 2"), "SELECT a\nFROM self\nWHERE x = 1 -- why\n    AND y = 2\n");
    assert_eq!(t("-- top\n\nselect sum(a -- in\n+ b) from self\n-- foot"), "-- top\nSELECT SUM(a -- in\n    + b)\nFROM self\n-- foot\n");
}

#[test]
fn a_name_that_looks_like_a_keyword_keeps_its_case() {
    // Column names are case-sensitive in the data engine: `AS desc` in capitals would rename the result's column.
    for q in ["select a as desc from self", "select self.left, by, end from self", "select a desc from self", "select LEFT(b, 2) as limit from self order by limit desc"] {
        let out = t(q);
        let words = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        for (was, now) in words(q).iter().zip(words(&out)) {
            if !["select", "from", "as", "order"].contains(&was.as_str()) && !(was == "by" && now == "BY" && q.contains("order by")) && !(q.ends_with("limit desc") && was == "desc") {
                assert_eq!(*was, now, "in {out}");
            }
        }
    }
}

#[test]
fn function_names_are_in_capitals_and_column_names_stay_as_typed() {
    assert_eq!(
        t("SELECT Brancd, SUM(Balance) as total from self group by Brancd HAVING sum(Balance) > 1000000 order by sum(Balance) DESC LIMIT 10"),
        "SELECT Brancd, SUM(Balance) AS total\nFROM self\nGROUP BY Brancd\nHAVING SUM(Balance) > 1000000\nORDER BY SUM(Balance) DESC\nLIMIT 10\n"
    );
    // a column with a function's name, a named query with its columns, a type's size, and a file reader keep their case
    for (q, want) in [
        ("select sum, Count, max(sum) as m from self", "SELECT sum, Count, MAX(sum) AS m\nFROM self\n"),
        ("select round(coalesce(sum(a), 0), 2) from self", "SELECT ROUND(COALESCE(SUM(a), 0), 2)\nFROM self\n"),
        ("with p(b, s) as (select b, sum(a) from self group by b) select s from p", "WITH p(b, s) AS (\n    SELECT b, SUM(a)\n    FROM self\n    GROUP BY b\n)\nSELECT s\nFROM p\n"),
        ("select x.c1 from self x(c1, c2)", "SELECT x.c1\nFROM self x(c1, c2)\n"),
        ("select cast(a as decimal(10, 2)), a::decimal(10, 2) from self", "SELECT CAST(a AS decimal(10, 2)), a::decimal(10, 2)\nFROM self\n"),
        ("select a from read_csv('x.csv')", "SELECT a\nFROM read_csv('x.csv')\n"),
        ("select \"sum\"(a) from self", "SELECT \"sum\"(a)\nFROM self\n"),
        ("select a from self x join self y on lower(x.b) = lower(y.b)", "SELECT a\nFROM self x\nJOIN self y ON LOWER(x.b) = LOWER(y.b)\n"),
    ] {
        assert_eq!(t(q), want);
        assert_eq!(t(want), want, "a second press changes nothing");
    }
}

#[test]
fn a_blank_line_the_user_left_is_kept_once() {
    assert_eq!(t("select 'from' from self   \n\n\n\nlimit 2"), "SELECT 'from'\nFROM self\n\nLIMIT 2\n");
}

#[test]
fn a_query_that_is_not_finished_is_left_alone_with_a_plain_reason() {
    for (q, why) in [
        ("select 'abc from self", "quote"),
        ("select \"abc from self", "quote"),
        ("select a /* note from self", "note"),
        ("select sum(a from self", "bracket"),
        ("select a) from self", "bracket"),
        ("select case when a > 1 then 2 from self", "END"),
        ("select $$from$$ from self", "$"),
    ] {
        let e = tidy(q).expect_err(q).to_string();
        assert!(e.contains(why), "{q}: {e}");
    }
    let deep = format!("select {}1{} from self", "(".repeat(5000), ")".repeat(5000));
    assert!(tidy(&deep).is_err(), "very deep brackets are refused, not a crash");
    assert_eq!(t(""), "");
}

fn data() -> DataFrame {
    df!(
        "a" => &[1i64, 2, 3, 4, 5, 6],
        "b" => &["x", "y", "x", "z", "y", "x"],
        "c" => &[1.5f64, -2.0, 0.25, 8.0, 5.5, -1.0],
        "by" => &[3i64, 1, 2, 3, 1, 2],
        "left" => &[10i64, 20, 30, 40, 50, 60],
        "From" => &["p", "q", "p", "q", "p", "q"],
    )
    .expect("table")
}

fn result(q: &str) -> Result<DataFrame, String> {
    run_step(data().lazy(), q, &[]).and_then(|l| Ok(l.collect()?)).map_err(|e| format!("{e:#}"))
}

const QUERIES: &[&str] = &[
    "select * from self",
    "select*from self where a>=2 and c<>8.0 order by a desc",
    "select a, b as desc, c as limit from self order by a asc limit 3 offset 1",
    "select a end_, by, left from self order by a",
    "select a desc from self order by a",
    "select self.left, self.by from self where by in(1,2) order by self.left desc",
    "select b, sum(c) as total, count(*) as n, sum(case when c > 0 then c when c between -1 and 0 then 0 else -c end) as weighted from self where a between 1 and 5 and (b = 'x' or b = 'y') group by b having sum(c) > -100 order by total desc, b",
    "select b, sum(c) / sum(a) as r, 'from, -- where' as txt, \"From\" from self group by b, \"From\" order by b, \"From\"",
    "with p as (select b, sum(a) as s from self group by b), q as (select b, max(c) as m from self group by b) select p.b, p.s, q.m from p inner join q on p.b = q.b order by p.b",
    "select x.a, y.c from self x left join (select a, c from self where c > 0) y on x.a = y.a order by x.a",
    "select a from self where a < 3 union all select by as a from self where a > 4",
    "select a from self where a in (select by from self where c > 0) order by a",
    "select a, c from self where not (a = 1 or a = 2) and b is not null and b like 'x%' order by a",
    "select a - -1 as p, a*-1 as m, c::int as k, 1.5e3 as e, -c as neg from self order by a",
    "select distinct b from self order by b",
    "select count(distinct b) as n from self",
    "select b, sum(c), count(*), round(avg(a), 1) from self group by b having sum(c) > -100 order by sum(c) desc",
    "select upper(b), coalesce(left, 0), abs(c), substr(b, 1, 1) as s, cast(a as double) as d from self where length(b) > 0 order by a",
    "select a, sum(c) over (partition by b) as s from self order by a",
    "select case b when 'x' then 1 else case when a > 3 then 2 else 3 end end as k, a from self order by a",
    "select a -- the 'first' \n, b /* and , ( */ from self -- where a = 1\norder by a -- desc",
    "-- top\nselect 'one\n\n  two  ' as t, a from self\n\n\n-- why\nwhere a > 1 -- and a > 5\nand a < 5 order by a;",
];

/// The real check: the engine gives the same table, with the same column names, for the query before and after.
#[test]
fn the_engine_gives_the_same_result_before_and_after() {
    for q in QUERIES {
        let before = result(q).unwrap_or_else(|e| panic!("the test's own query fails: {q}\n{e}"));
        let out = t(q);
        let after = result(&out).unwrap_or_else(|e| panic!("{q}\nbecame\n{out}\n{e}"));
        assert_eq!(before.get_column_names(), after.get_column_names(), "{out}");
        assert!(before.equals_missing(&after), "{q}\nbecame\n{out}");
        assert_eq!(t(&out), out, "a second press changes nothing");
    }
}

/// The same, with line breaks, spaces and notes put at random between the words of every query (fixed seed).
#[test]
fn random_spacing_and_notes_never_change_the_result() {
    let mut seed = 20261228u64;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    let gaps = [" ", "  ", "\n", "\n\n\n", "\t", "\r\n", "\u{a0}", " -- it's from (a,\n", "\n-- select \" \n", " /* where ' */ ", "\n/* a\n\n b */\n", " /* x */ -- y\n"];
    for q in QUERIES {
        let before = result(q).expect("runs");
        for _ in 0..25 {
            let mut messy = String::new();
            // Only a space outside quotes and notes may change; queries with a note of their own are cut at no space.
            let (mut quote, plain) = (None, !q.contains("--") && !q.contains("/*"));
            for ch in q.chars() {
                match (quote, ch) {
                    (None, '\'' | '"') => quote = Some(ch),
                    (Some(c), _) if c == ch => quote = None,
                    _ => {}
                }
                if ch == ' ' && quote.is_none() && plain {
                    messy.push_str(if next(2) == 0 { " " } else { gaps[next(gaps.len())] });
                } else {
                    messy.push(ch);
                }
            }
            let out = t(&messy);
            let after = result(&out).unwrap_or_else(|e| panic!("{messy}\nbecame\n{out}\n{e}"));
            assert_eq!(before.get_column_names(), after.get_column_names(), "{messy}\nbecame\n{out}");
            assert!(before.equals_missing(&after), "{messy}\nbecame\n{out}");
            assert_eq!(t(&out), out, "a second press changes nothing; from\n{messy}");
        }
    }
}

/// Whatever is typed, Tidy gives a layout that a second press keeps, or a plain reason. It never stops the app.
#[test]
fn any_text_is_tidied_or_refused_without_a_crash() {
    let bits = [
        "select", "from", "where", "and", "or", "between", "case", "when", "then", "else", "end", "as", "group by", "order by", "partition by", "over", "(", ")", "[", "]", ",", ",", ".", ";", "*", "-", "--n\n", "/*b*/", "'t'", "\"q\"", "'", "\n", "\n\n", "a", "self", "1.5e", "7", "=", "<", ">", "with", "union all", "left", "join", "on", "limit", "offset", "not", "null", "distinct", "শাখা", "é", "\u{a0}", "e'\\'", "::", "?", "\\", "\r", "desc", "in",
    ];
    let mut seed = 77u64;
    let (mut done, mut refused) = (0, 0);
    for _ in 0..20_000 {
        let mut q = String::new();
        for _ in 0..(seed % 24) + 1 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            q.push_str(bits[(seed % bits.len() as u64) as usize]);
            q.push_str(if seed >> 60 < 3 { "" } else { " " });
        }
        match tidy(&q) {
            Ok(out) => {
                done += 1;
                assert_eq!(tidy(&out).ok().as_ref(), Some(&out), "from {q:?}");
            }
            Err(e) => {
                refused += 1;
                assert!(!e.to_string().contains("safely"), "the last check should never be needed: {q:?}");
            }
        }
    }
    assert!(done > 1000 && refused > 1000, "{done} tidied, {refused} refused");
}
