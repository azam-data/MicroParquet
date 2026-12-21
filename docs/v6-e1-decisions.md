# v6 E1: the step language

## What was built
- `src/steps_lang/`: the written form of every Data step and the reader that turns it back into exactly the same step.
  - `syntax.rs`: the text form. `Page.Command(Prev, value, …, name = value)`; values are "text" (JSON escapes), numbers
    (written with serde_json, so every f64 reads back bit for bit), true, false, none, [lists] and {records}. `//` notes.
  - `guide.rs` (+ `guide_bank.rs` in MicroParquet): one entry per command: syntax, arguments with kind and default, what it
    does, an example, the errors. The reader and writer use only these entries, so the guide is the language.
  - `mod.rs`: `write_step`, `write_steps`, `read_step`, `read_steps`, `guide_text`.
- `docs/v6-step-guide.md`: the whole guide, written out from the code by the test (UPDATE_GOLDEN=1 rewrites it).
- Data page ▸ Steps: each step's second line is now its written form, in mono at the prototype's 10 px
  (`theme_steps::STEP_CODE_SIZE`), as the prototype's Steps list shows `st.code` under the name.
- Tests `tests/v6_e1_step_language.rs`: every step kind has a command; every guide argument is a saved field and every
  saved field an argument; every example reads back to itself; every step in every test fixture (both editions) is
  written and read back to the same saved JSON; mistakes are named with their line.

## Choices
- **Arguments are the saved fields, under the same names** (`old_name`, `keep_matching` …). So the written form and the
  project file can never mean different things, and the coverage test can check the guide against the code.
- **Exactness**: `read(write(step))` saves the same JSON as `step`, and `write(read(text))` gives the same text for any
  line the app wrote. Defaults are left out when writing and filled from the guide when reading (never guessed).
- **Command names** follow the prototype where it has one (`Table.Round`, `Text.NormaliseNames`) and the plan's `Table.RoundUp`;
  the prototype's `Table.AddColumn` became `Table.AddConditionalColumn` and `Table.AddMathColumn` (two step kinds). Others: Table.SelectColumns, RenameColumn, ToNumber, Filter
  (FilterGroup), FilterColumn (the old one-condition filter), Sort, AddConditionalColumn, AddMathColumn, Text.CleanLineBreaks,
  Table.Group (old group step), Table.Pivot, Table.Sql, Table.SplitDate; banking: Bank.MaturityBucket, RateBand, RateShock,
  FtpCurve, HygieneAudit, Duration, ClassifyProvision, LimitUtilisation, Ecl, ClassifyOverdue.
- **Turned-off steps** are written with `off = true` (no separate command).
- **Banking steps** are always written by name with no defaults, so Pivotry (which keeps them untouched) writes and reads
  them back as themselves. A step saved by a newer version is written `Step.Unavailable(Prev, kind = …, raw = …)`.
- **Every step starts with `Prev`**. Step names (`Typed = Table.DetectTypes(Source, …)` in the prototype) are not in the
  language: steps have no names in the project file, so a name could not be read back exactly.
- No format change (still version 10): the written form is made from the saved step whenever it is needed.

## Not done / does not match (tell the owner)
- **Only Data steps have a written form.** The prototype's step log also shows Model.Link, Measure.Add, Pivot.New,
  Visual.New, Kpi.Add, Dashboard.Place/Filter and Report.Block/Page lines. Those pages save their changes as before/after
  snapshots with a plain label (F2), not as commands, so there is nothing to write back exactly yet. E2 (step log editor)
  must decide: give those changes commands, or show their plain label.
- Prototype commands with no step behind them are not in the language: Parquet.Read (the tab's source, not a step),
  Table.DetectTypes, Table.Trim, Table.TransformColumns/Text.Upper, Table.Scale, Check.Total, Table.AddColumn with a
  formula. They wait for the D1 items the owner has not yet decided.
- The written form is long for steps with records (filters, pivots): records show every saved field. It is exact, but
  not as short as the prototype's examples.
- The Steps card itself is still the old card (frame, buttons, row count); only its second line changed.
- Left from F1 and not done here (out of the E1 plan line): `#[serde(default)]` on nested step types and the old
  `GroupByPivot` step kind (still made by a few tools; 49 uses).
