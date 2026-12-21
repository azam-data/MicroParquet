# v6 G2: SQL and Python read every table linked in the Model

The owner's ask (21 Dec): the SQL and Python editors worked on one table only, while the Model links several files. Make
both see every linked table by name, keep `self` / `table()` as the open table, save the names a step used, and refuse a
missing or changed table in plain words. Build it so a later "Sources / next month" page can change file paths and re-run
everything.

## Chosen
- **Which tables**: every table the project's Model links: the data and lookup tables of each link, the data and plan
  tables of each plan, and the calendar (`Model::table_keys`). A tab that is open but not linked is not offered; link it
  in Model first. Outside a project only the open table is there.
- **Names**: a table is read by its tab name. SQL: `FROM "Branch master"` (double quotes when the name is not one plain
  word; `Rates` alone works). Python: `pivotry.table("Branch master")`. `self` / `df` / `table()` stay the open table.
- **What the step keeps** (`linked_tables::StepTable`): the name of each table it reads and the columns that table had
  when the step was saved. Never a file path. The SQL editor finds the names in the query (a word or a "quoted" name that
  is a linked tab's name, outside text and notes); the Python editor finds `table("…")` calls. **Format is now 12**
  (`SqlQuery.tables`, `PythonScript.tables`); a version 11 file is refused like every older one. Fixtures and version
  tests moved to 12; the step-language guide was regenerated (`tables` argument, default `[]`).
- **On every run** the names are looked up again in the open model (`linked_tables::resolve`). It stops, in words, when:
  the project is not open; no linked table has the name (renamed or unlinked: the message lists the names there are);
  two linked tables share the name; the table lost a column the step saved ("has changed since this step was saved",
  names the column); the table reads itself through SQL or Python (a loop). New columns are fine. A step never reads
  another table quietly.
- **One place for file paths**: a table's file stays only in its tab's source, as before. Steps hold names, so the
  "Sources / next month" page only has to change tab sources: every SQL and Python step that reads that table follows.
  When the model's tables change (a new file, a rename), each table whose SQL or Python step reads one is worked out
  again (`ui/model.rs`, with the M3 time-pivot refresh).
- **Python**: each linked table the script asks for is written as its own Parquet beside the open table's; the helper's
  `table(name)` reads it. The reuse of a good run now also hashes those tables, so a changed lookup re-runs Python.
- **Editors**: "Tables and columns" lists `self` / `df` and each linked table (as the code writes it) with its columns;
  one snippet reads the first linked table; the ready line says linked tables are read by their tab names; the step's
  line ends "· reads Branch master".
- **Python export** (Share ▸ .py) of a step that reads linked tables is refused with the existing "can't follow links
  between tabs" message, as lookup fields are.
- **Size caps**: `engine.rs` and `models.rs` shrank (4510 and 3452 lines) and their recorded caps were lowered to match.

## Not matched / tell the owner
- The prototype's SQL editor shows demo tables (`alco_deposits` …) in "Tables and columns"; the app lists the project's
  linked tables. No new screen elements beyond the list rows and one snippet.
- A word in a query that equals a linked tab's name (for example a column called the same as a table) also records that
  table; the step then needs it to be there on replay. Rename the column or the tab if this gets in the way.
- A table that is open but not linked in Model is not offered (by design: the Model is the list of the project's tables).
- Step names the owner may want for the Sources page (which file feeds which table) are not shown yet; that page is a
  later session and reads `Model::table_keys` plus each tab's source.
