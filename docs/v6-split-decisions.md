# Split into master tables

Asked for by the owner on 26 Dec 2026: a CSV of 33 columns and 3 million rows repeats branch, GL, customer and product names on every row.
Project format 27 (a new saved run, `split`). In both apps.

## Choices
- **Part of the source, not a step.** Each table of a split is `TabSource::SplitTable`: the file, the steps before the split, the masters and which part it is. So a project opens without the full table, and Sources and next month sees one file for all of them.
- **One name per ID.** The value on most rows wins; when two are equal, the first in the file. Everything else goes to the table "Split check", and the window shows it before the split. A blank ID, look-alike IDs and filled-in blanks are listed too.
- **IDs stay as written**: "007" and "7" are two IDs. An ID with decimals is refused.
- **Up to three ID columns** for one master, as the Model's links allow.
- **A kept copy.** The full table is written once as Parquet in the temporary folder and every part is read from it. It is made again when the file, the steps or the masking key change, and deleted after a week without use.
- **Needs a project**, because the links live there. The window has a Save project button.
- Refused: Excel and pasted tables, pivots, SQL and Python results, and tables that are already split.

## Measured (made-up data, 3,000,000 rows, 33 columns, CSV of 1.46 GB, 4 cores)
| | CSV | One Parquet file | Split |
|---|---|---|---|
| Balance by branch name | 19.5 s (first read) | 0.28 s | 0.65 s |
| by GL group and name | 4.4 s | 0.52 s | 0.97 s |
| by customer sector | 2.6 s | 0.12 s | 0.83 s |
| by currency (no name) | 2.6 s | 0.13 s | 0.16 s |
| one branch by product name | 3.4 s | 0.10 s | 0.63 s |
| File size | 1,457 MB | 279 MB | 228 MB |

The gain comes from Parquet, not from the split: joining the names back costs up to about 0.7 s a pivot. The split is for clean masters and
the check, and makes the file 18% smaller. Making the split took about 40 seconds the first time and 4.3 GB of memory at its peak.

## Not in the prototype
The button "Split into masters…" and its window. Built with the approved window guide.

## Not built
- Changing the masters of a split that was already made: split the full table again.
- Pivots and dashboards already made on the full table stay on it. Split before building them.
