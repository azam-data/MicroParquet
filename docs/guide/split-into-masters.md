# Split into master tables

## 1. What it does

Takes names and addresses that repeat on every row out of a big file. Each ID column (branch, GL, customer, product) gets a small master table with one row per ID. The amounts and the IDs stay in the main table, and the masters are linked to it on the Model page. A pivot, chart or measure of the main table can then use "Branch Name" as before.

## 2. When to use it

- A file from the core banking system repeats the branch name, GL name, customer name and address on every row.
- You want one place to see which IDs carry two different names.

It is not a way to make pivots faster than one Parquet file: see the limits below.

## 3. How to use it

1. Open the CSV or Parquet file and save the project. The links are kept in the project.
2. Data ▸ Home ▸ "Split into masters…" (or Ctrl+K).
3. Check the masters the app recognised. For each one, pick the ID column and tick the columns that belong to it. "Add a master table" makes one that was not recognised. If one ID is not enough (a product code used in two wings), pick a second ID column.
4. The preview shows how many rows the master would have, and any ID with two names.
5. Press "Split table". The main table, the masters and the table "Split check" open, and the links are made. The full table stays open and is not changed; you can close it.

Next month: use [Sources and next month](sources-and-next-month.md) and give the new file. The masters are built again from it, with new branches and customers, and stay linked. The confirmation says how many lines the Split check has.

## 4. Example

Branch B01 is "Motijheel" on two rows and "Motijhil" on one. The Branch master has one row for B01 with "Motijheel", and the Split check lists "Motijhil" with 1 row.

## 5. What it refuses and why

- An ID stored as a number with decimals: set it to Text in Columns & types first. Two almost equal numbers could be one ID.
- A table that does not come straight from a file (a pivot, a SQL or Python result, an Excel sheet, a pasted table).
- A column in two masters.

What it lists in the Split check, and never decides silently:

- One ID with different values: the value on most rows is used; if two are equal, the first in the file.
- A blank ID: the row and its amount stay in the main table, with no name.
- IDs that look alike, such as "007" and "7": they stay two IDs.
- A blank name filled from other rows of the same ID.

Limits: on made-up data of 3 million rows and 33 columns, a pivot took 3 to 4 seconds from the CSV, under 1 second after the split and about half a second or less from one Parquet file with everything in it. The first pivot from a CSV took about 19 seconds. The app keeps a copy of the file for the split in its temporary folder and deletes it when it has not been used for a week.

## 6. Python export

None. The split is part of the table's source, not a step.

## 7. Saved in

The project (`.mpbi`, `.pvbi`): the file, the masters you chose and the links. Not the rows.

## 8. Related tools

[Links between tabs](model-links.md) · [Key check](key-check.md) · [Sources and next month](sources-and-next-month.md) · [Stack](stack.md) · [Projects](projects.md)
