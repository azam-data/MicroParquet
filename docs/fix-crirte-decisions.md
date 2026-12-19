# Fix: Auto-Explore added up the interest rate ("Total Crirte")

- Cause: rate columns are found by name. "Crirte" (the CBS interest-rate column) holds none of the rate words, so it was a plain measure and got a "Total" card.
- Fix (small, as agreed): "crirte" is a rate-name token in `summary::RATE_NAME_TOKENS` (used by pivots, KPI cards, shelves), and Auto-Explore also asks `summary::is_rate_like_name`, so it follows the same rule as the rest of the app. A rate card is a balance-weighted average.
- Not done: a "this column is a rate" tick in the schema screen (later); Explore's own substring list still wrongly matches words like "corporate" and "minimum" (left alone).
- Test: `crirte_is_a_rate_and_is_never_summed` in `tests/r2_explore_engine.rs` (fails without the fix).
