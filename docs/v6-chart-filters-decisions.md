# Filters on a visual

Owner's request (28 Dec 2026): a Filters box in the Visuals side panel for any column, and filters on the fields already on X and Y.
The prototype has no such box, so it takes the look of the panel's own wells and of the Pivots page's filter box.

## What was chosen

- **Where.** A Filters well under Right Y on the Build tab. "+ Add" lists every column of the visual's table and of the tables it is
  linked to; a field can also be dragged onto the well. Every chip on X, Left Y and Right Y has a small funnel that opens the same
  box for that field. The funnel is filled, in the accent, when the field is filtered.
- **One list.** These are the chart's own filters (`ChartSpec::filters`), the ones "Keep only this" and "Exclude this" write, so
  those now show as chips and can be changed or removed. The file format stays 29.
- **Tick lists** either keep the ticked values or leave them out. Leave out is there for monthly work: a new A/C type in next
  month's file is then shown, where a "keep" list would drop it. Changing between the two shows the same rows.
- **A chart is never emptied by a tick.** None (or, for Leave out, All) says what to do and leaves the chart as it is.
- **Numbers and dates** also take a limit: at least, at most, more than, less than, between. A number starts there.
- **A limit tests rows, not totals.** The box says so. Filtering on a bar's total is Top N, or a later request.
- **A limit is a full figure** (10,000,000). "1 Cr" is refused, not guessed; charts are shown in several units.
- **Closing balances.** A balance is read on the last date of the rows that are left. When a filter takes out every row of the
  table's last date, the balances are of an earlier date. This was already so for "Keep only this", with no word about it. The chart
  now says it under itself: "The filters leave no rows on the last date, 18 Dec 2026: the balances shown are of 30 Nov 2026."
- **Undo** takes back each change.

## Not done

- A Python chart and a gallery design have side panels of their own, without this box.

## Checks

`src/ui/v6_vf_tests.rs` presses, ticks and types on the real page at two sizes and compares the totals with sums worked out by hand;
`src/charts/visual_filters.rs` and `src/charts/closing.rs` test the rules. Pictures: `VF_WRITE_SHOTS=1`.
