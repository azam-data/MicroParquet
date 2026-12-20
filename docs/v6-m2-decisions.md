# v6 M2: Measures page: decisions

Session M2 of the Pivotry v6 build plan (Opus). Both editions. Checked against `Pivotry-v6.html` (`renderMeasuresWorkspace`,
`STATE.measures`), measured with `getBoundingClientRect` in a Tailwind 3 build at 1536 × 864. Pictures: `pivotry/v6-shots/m2/`
(prototype_*.png, app_microparquet_*.png, compare_*.png).

## What changed
- **Measures page** in `src/ui/v6/measures.rs` (the old panel in `ui/shell6.rs` and `render_measures_live` in `app.rs` are deleted).
  Left: the 290 px list with "Measures (N)", "+ New", "Search measures…" (name or folder) and one item per measure: name, its value on
  the open table, "folder · presets" (or "Base"). Right: the 780 px card with Measure Name, Display Folder, Live Evaluated Value, Formula
  Expression with "? Syntax" and "▶ Test live", Format / Decimals / Scale Unit, Kind of value (Stock (balance), Flow (sums over time),
  Ratio) with "Across dates: Closing balance / Average balance", the six time presets and "Enable red / amber / green targets" with
  Green Target and Amber Warning. Sizes in the theme (`MEAS_*`, each with the prototype's class).
- **List values** are worked out on the worker (`JobKind::MeasureValues`), by the same function and engine path as the report's measures,
  so the list, the report and "How is this worked out?" agree. A measure that can't be worked out shows "!" with the reason on hover.
  Column, ratio and plan measures show "—": their number depends on the period of the pivot or KPI card.
- **Average balance across dates** (engine, `formula_measures`): a Stock formula measure set to Average reads every date of its snapshot
  column and divides the total by the number of dates, so a branch with no row on a day counts as 0 that day (sum of daily balances ÷
  days). The pivot and KPI path (`MeasureRun::at`) divides the same way. Only formulas that add up can be averaged (SUM, COUNT, + and −,
  times or over a number, CALCULATE of those, measures made of those); any other (WAVG, DIVIDE of two sums, MIN, MAX) is refused with
  what to do, never averaged wrongly. A Stock measure that uses a Stock measure read the other way is refused too.
- **Format, Decimals, Scale Unit** are saved on the measure: currency on Auto uses the app's unit ("36,182.25 M"), percent adds "%" to
  the stored number (rates are stored in percent, never × 100), integer has no decimals. They apply on the Measures page and in
  "How is this worked out?".
- **Targets**: the prototype's two numbers. Green Target is the green limit, Amber Warning the red limit; a green above amber means
  higher is better, below means lower is better (the old "Higher is better" box is gone; it is read from the two numbers).
- **Ctrl+K** now finds every measure (group "Measure", folder and kind on the right; Enter opens it on the Measures page) and the
  columns of the other open tables (group "Field", "table · column"; Enter opens that table with the column in the inspector). The open
  table's columns are listed as before.
- **File format 7.** The measure settings are new saved fields, so by the one-format rule the version goes from 6 to 7 (projects and
  macros); fixtures, tests, CLAUDE.md and the guide say 7. A version 6 file is refused as "made by an older version".
- Wording: "Flow (period sum)" → "Flow (sums over time)", "Ratio (%)" → "Ratio", "Same period last year" → "SPLY" (prototype words).
- **"Treat as" now drives rate and balance** (D2's setting in Columns and types, owner rule: a rate is always a balance-weighted average).
  `treat_as::Roles` holds a table's choices; with no choice a column is read from its name, as before. Wired into: the pivot builder's
  default aggregation (a Rate % field is weighted by the control column, else by the table's balance column; before, a rate with no
  control column was a plain average), the Visuals shelves (rate default, weight, "looks like a balance", plain-table stock tags), the
  dashboard's quick KPI card (rate weighting, balance closing on the last date, unit), the weight picker (`rate_weight_column`: a column
  marked Balance first, one marked Plain / Rate % / ID never picked by name) and the notes under "How is this worked out?". Not wired:
  Auto-Explore (it reads a bare frame, not a tab) and the totals row (D2 already sets it).
- Old code removed: the R10 panel (list with chips, editor, explanation), `MeasuresView` in shell6, two unused badge tones.

## Not matched, told to the owner
1. **Save, Delete, "How is this worked out?", Send to ▾** sit in a row under the targets. The prototype edits live and has no buttons;
   the app saves on Save so a half-typed formula is never used, and every save goes through the change path (undo, step log).
2. **"＋ New"** is "+ New": the full-width plus is not in the app's fonts (as M1).
3. **Values in the unit** read "36,182.25 M" with a space (the app's one number formatter, F3); the prototype writes "2,099.56M".
4. **The live value** is JetBrains Mono SemiBold, not Bold (the app has no bold mono font).
5. **Selects** are the app's drop-down (box with a caret, list under it), not the system's; the focus ring of a select is the accent
   border only.
6. **Column, ratio and plan measures** open read-only in the formula box (their calculation is in Model ▸ Measures, "Change the
   calculation…"); their kind and across-dates follow the calculation and are greyed. Folder, format, presets and targets save.
7. **Format, decimals and scale unit** show on the Measures page and in the explanation only. KPI cards, pivots and the report keep
   their own number settings for now (a later session can make them follow the measure).
8. **Date column** of a Stock formula measure: when the open table has more than one date column, a "Date column:" list appears after
   Across dates (not in the prototype, needed so a balance is never read on the wrong date).
9. The top bar is 30 px (owner's choice), so the page starts 8 px higher than in the prototype pictures.

## Tests (`src/ui/v6_m2_tests.rs`)
Average = daily balances ÷ dates (a missing day counts as 0) on the page path and the pivot/KPI path; formulas that don't add up and
mixed closing/average are refused; formats (currency Auto/None, percent never × 100, integer, plain app units); the page's sizes against
the prototype (list 290, items 52.9, card 780 centred, inputs 30.1, formula 102, xs buttons 22.5) and nothing off the window at 125%;
the list's values are the engine's; search by name or folder; + New; Average picked and saved through the change path and undone;
the explanation's last line divides by the dates; Ctrl+K finds measures and fields and opens them; "Treat as" decides rate and balance
in the pivot builder, shelves, quick KPI card and measure notes (`m2_treat_as_decides_rate_and_balance_in_pivots_kpi_cards_shelves_and_measures`). `M2_WRITE_SHOTS=1` writes the pictures.
Stub proofs (run): `per_date` returning the value unchanged fails `m2_an_average_balance_is_the_daily_balances_added_up_over_the_number_of_dates`
and `m2_the_pivot_and_kpi_path_gives_the_same_average_as_the_measures_page` (and the two other average tests); `Roles::is_rate` ignoring
the choice fails `m2_treat_as_decides_rate_and_balance_in_pivots_kpi_cards_shelves_and_measures`. Both restored.
