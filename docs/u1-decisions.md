# U1: wording and small fixes (decisions)

- Dialog titles: "Columns and types" (CSV and Parquet), "Export tabs", "Manage columns", in both editions.
- Pivotry's column list: headings "Type" and "Hide personal data"; type and mask choices in plain words (`plain_label`). MicroParquet keeps the old words.
- Dr/Cr column: always shown in MicroParquet. In Pivotry it shows only when a column of the file carries Dr/Cr (or already has a sign set), so a file with Dr/Cr amounts can still be fixed; the load refuses such a column otherwise.
- Status bar: "Opened 2,000 rows." (or "Opened." if the count failed, never 0). The parse-failure chip shows only when there are failures (both editions).
- Pivot builder: the empty-shelves hint is grey; only a real error is red.
- Auto-Explore: the "Double-click a card..." sentence is in the Explore banner once; each card shows it on hover only.
- Dashboard template placeholders use the Small text size (14 page units) instead of Medium.
- Error messages that still say "Schema & Ingestion" are left for a later wording pass (about 40 messages and tests).
