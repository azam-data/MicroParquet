//! The Python editor's Tidy / Format button (`python::tidy`): the same spacing, long lines broken inside brackets, blocks
//! indented by 4, and a line whose indentation fits no block named, never moved. No Python is needed.

use micro_parquet::python::tidy::tidy;

fn t(s: &str) -> String {
    tidy(s).unwrap_or_else(|r| panic!("{s}\nline {}: {}", r.line, r.why))
}

fn no(s: &str) -> (usize, String) {
    let r = tidy(s).expect_err(s);
    (r.line, r.why)
}

#[test]
fn spacing_is_made_the_same_everywhere() {
    assert_eq!(t("x=1+2*-3\ny =df[ 'a' ] .sum( )\n"), "x = 1 + 2 * -3\ny = df['a'].sum()\n");
    assert_eq!(t("f (a ,b = 1,* c,** d)\ndef g(x:int=1,y=lambda q=2:q)->int :\n  return-x\n"), "f(a, b=1, *c, **d)\ndef g(x: int = 1, y=lambda q=2: q) -> int:\n    return -x\n");
    // slices, powers and numbers keep what was typed
    assert_eq!(t("a=b[1 : n-1]+b[:,0]+x**2+1e-5\nfrom . import y\nfrom ..m import *\n"), "a = b[1 : n - 1] + b[:, 0] + x**2 + 1e-5\nfrom . import y\nfrom ..m import *\n");
}

#[test]
fn quoted_text_and_notes_are_copied_as_they_are() {
    let s = "# %%\nq = \"\"\"  a =1   \n\n\n\t b\"\"\"\nz = f\"{d[\"k\"]  :>10}\"#why   \n# %% [markdown]\n#    a  =  1\n";
    assert_eq!(t(s), "# %%\nq = \"\"\"  a =1   \n\n\n\t b\"\"\"\nz = f\"{d[\"k\"]  :>10}\"  #why\n# %% [markdown]\n#    a  =  1\n");
}

#[test]
fn blocks_are_indented_by_four_and_brackets_keep_their_lines() {
    let s = "for a in b:\n  if a:\n          c(a,\n      d)\n  # next\n  else:\n      e()\n\n\n\nx = {\n'k':1,\n}\n";
    assert_eq!(t(s), "for a in b:\n    if a:\n        c(a,\n            d)\n    # next\n    else:\n        e()\n\nx = {\n    'k': 1,\n}\n");
}

#[test]
fn a_wrong_indentation_is_named_and_nothing_is_moved() {
    assert_eq!(no("a = 1\n    b = 2\n"), (2, "it is indented more than the line above, which does not end with :".to_string()));
    assert_eq!(no("if a:\nb = 2\n"), (2, "it should be indented, because line 1 ends with :".to_string()));
    assert_eq!(no("if a:\n    b\n  c\n"), (3, "its indentation matches no line above".to_string()));
    assert_eq!(no("if a:\n\tb\n        c\n").0, 3);
    assert_eq!(no("if a:\n").0, 1);
    assert_eq!(no("x = (1,\ny = 2\n"), (1, "the ( is not closed".to_string()));
    assert_eq!(no("x = 1\ny = 'a\n"), (2, "a quote mark is not closed".to_string()));
}

#[test]
fn a_long_method_chain_is_put_in_brackets_one_call_per_line() {
    let s = "df = df.filter(pl.col(\"Balance\") > 1000000).group_by(\"Branch\").agg(pl.col(\"Balance\").sum().alias(\"Total\")).sort(\"Total\", descending=True)\n";
    let want = "\
df = (
    df.filter(pl.col(\"Balance\") > 1000000)
    .group_by(\"Branch\")
    .agg(pl.col(\"Balance\").sum().alias(\"Total\"))
    .sort(\"Total\", descending=True)
)
";
    assert_eq!(t(s), want);
    assert_eq!(t(want), want);
}

#[test]
fn a_long_call_is_broken_inside_its_brackets() {
    let s = "def report():\n    result = summarise_by_branch(balances_table, group_column=\"Branch\", value_column=\"Balance\", top=10)\n";
    let want = "\
def report():
    result = summarise_by_branch(
        balances_table, group_column=\"Branch\", value_column=\"Balance\", top=10
    )
";
    assert_eq!(t(s), want);
    let long = "a = [alpha_balance_total, beta_balance_total, gamma_balance_total, delta_balance_total, epsilon_total_x]\n";
    assert_eq!(t(long), "a = [\n    alpha_balance_total,\n    beta_balance_total,\n    gamma_balance_total,\n    delta_balance_total,\n    epsilon_total_x\n]\n");
}
