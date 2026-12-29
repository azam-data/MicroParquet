# The order of a field in charts and pivots

Owner's request (29 Dec 2026): sort a chart by a custom list, and find Ascending and Descending in a pivot. The prototype has no such
menu, so it takes the look of the Pivots page's boxes.

## What was chosen

- **One menu for both** (`src/ui/v6/order_menu.rs`). A visual's X field and a pivot's Rows or Columns field open the same box:
  Ascending | Descending at the top with a line that says what it gives ("Largest first"), then what it goes by: Name, a value, your
  sort lists, or Tenor, Calendar and Ranges. "Edit sort lists…" opens the Settings page.
- **A new choice** starts ascending; a value starts largest first, as the Sort button does.
- **Blanks stay last, and so do values a list does not name**, in both directions. The Sort step already works so.
- **"Name" returns a chart to its normal order**; before, only Undo did.
- **The X field shows an arrow** for the direction. The Sort ▼/▲ button stays as the prototype has it.
- **One order per chart**: with several X fields every level uses it, and the box says so. A list names only its own field's values, so
  other levels fall back to their names.
- **Chart values**: the left value only. A pivot offers each of its values, for Rows only, as before.
- **A chart keeps its own copy of a list**, as pivots do. When the list was edited since, the box says so; a click takes the new one.
- **Charts of time values** (closing balances by month) ignored the chosen order and Sort. They follow it now.

## File format 30

`PivotFieldOrder.descending` and `ChartSpec.order_descending`, written only when on. `FIRST_RELEASE` is set to 29 here, so the owner's
projects from the last test builds (format 29) open: that upgrade changes nothing, as such a file can only mean "ascending". The release
branch sets the same number.

## Not done

- With 27 columns the names under the bars are cut to a letter or two, whatever the order (as before). Bar shows them in full.
- Python charts and gallery designs have panels of their own, without this menu.

## Checks

`src/ui/v6_ord_tests.rs` (27 terms, a sort list, real presses, both pages), `ord_` tests in `tests/phase6/u3.rs` and
`tests/phase9/m4.rs`. Pictures: `ORD_WRITE_SHOTS=1`.
