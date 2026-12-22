# v6 G4: suggestions in the step, SQL and Python editors

- One box, one set of keys for all three editors (it was already the step editor's from E3). It now opens under the word being typed (x of the word's first letter, just below its line; above the line when there is no room below) instead of a fixed spot.
- SQL (`src/steps_lang/complete_code.rs`): columns of the open table (`self`) and every Model-linked table, keywords and functions (inserted in capitals), table names after FROM/JOIN (first there), `table.` + letter lists that table's columns. Names that need quotes are inserted with quotes; inside "quotes" without. Nothing in a `--` note or a 'text'.
- Python: Python's keywords, Polars words and the helper's (`pivotry.table`, `pivotry.output`), columns (inserted quoted; inside a string bare), linked table names inside `table("…")`.
- Step editor: table names inside a quoted text (first after `Table(`), next to the columns. Commands for every page were already offered (G3).
- Offered from two letters (one after a dot), at most six, never the word itself (same as E3).
- Not matched / limits: matching is by the start of a word only (no fuzzy match); no column offered per alias (`b.Bal` after `FROM x AS b` is not resolved, only `table.`); Python is not parsed, so `df.` offers Polars words, not the real methods. The prototype shows the box at a fixed spot; the owner asked for the cursor.
- Format stays 13. Tests: tests/v6_g4_complete_code.rs, src/ui/v6_g4_tests.rs (G4_WRITE_SHOTS=1).
