# v6 F3: the v6 look and one number formatter

## What was chosen

- **One formatter: `src/numfmt.rs`.** It holds the six units (Plain, K, L, M, Cr, B), `format`, and the two chart rules below. A missing or non-finite number shows "—", never a silent 0 (`MoneyScale::format` does the same now).
- **Billion (B) added everywhere a unit is picked:** `NumberDisplayFormat`, `MetricFormatType`, `PivotScale`, `ChartScale`, `LabelUnit`, `ItemUnit`, `KpiUnit` (which also gained Thousand, it had none), and a "Show money in Billions" command (Ctrl+K, Settings). Old files still open: only variants were added, so the project format stays at version 5.
- **Axis ticks never repeat.** `numfmt::distinct_tick_decimals` raises the decimals until no two tick labels read the same. Used by the chart layout, so the app, PDF, PowerPoint, Excel and HTML charts follow it.
- **Bar values keep 2 significant figures.** `numfmt::label_decimals` raises the label decimals so the smallest non-zero bar shows two figures (120.3 M in billions reads 0.12 B, not 0.1 B), capped at 3 decimals. Applied through `LabelPlan::for_data`, which every renderer now uses. Decimals typed by hand on a chart are never changed.

## What was not changed, and why

- **Fonts, colours and spacing.** Source Sans 3 and JetBrains Mono, the DS1 colour tokens (royal blue by default, teal and emerald as presets) and the spacing constants already live in one place (`src/ui/theme.rs` and `src/design/`), shared by both editions. The prototype's values match that system, so nothing was re-skinned. Changing the Pivotry default colour to the prototype's teal is the owner's call.
- **Wording of existing unit names** ("Absolute", "Plain (BDT)", "Raw") is unchanged; each menu now also offers Billion. Merging those names is left for the wording pass in C1.

## Tests

`tests/v6_f3_numfmt.rs`: unit table, formatting and the dash, Billion in every list, ticks never repeat, two significant figures (and hand-set decimals kept).

## Side effect to know

The two-figure rule looks at the smallest non-zero bar of the chart. One tiny bar (for example 0.04 beside 120.0) raises every label to three decimals, as in the prototype. Typing the decimals on the chart turns the rule off. The two Phase 8 label-fitting tests (`tests/phase8/w11.rs`) now type one decimal so they keep testing fit, not decimals.
