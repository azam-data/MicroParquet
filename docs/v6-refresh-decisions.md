# Refresh everywhere, and editing bin steps: decisions

The owner made a rate-band column and a pivot on it (2 Jan 2027). "Edit…" on the bin step was greyed out, and after deleting the
column and making it again there was no way to refresh the pivot. The owner then asked for Refresh and Refresh all on the pivots,
measures, KPIs, charts, dashboards, reports and slides.

## The causes
- **Edit was greyed out** because the newer windows (Bin / Bucket, Index, Duplicate, Window / Rank, Split, Keep rows, Unpivot) could
  only add a step, never open one. It had nothing to do with the pivot.
- **A pivot kept the old bands** because a pivot tab holds its own copy of its table's steps, taken when the pivot is made. Charts,
  cards, measures, dashboards, reports and slides read the table itself, so they followed by themselves.
- **Found on the way:** after Refresh on the Data page with a changed file, a page with only cards or pivots kept the old numbers.

## What was built
- Every step of those windows opens filled in and is saved in place. A step with no window says so under the greyed "Edit…".
- **Refresh** and **Refresh all** in the top bar, so they are in the same place on every page (`src/ui/v6/refresh.rs`).
  - Refresh works the open page out again from the tables as they are now. On the Data page it reads the open table's files again.
  - Refresh all reads every file again, fetches the web tables and works everything out.
- A pivot finds its fields again by name. If a column it uses is gone, it stays as it was and the message names the column.
- Refresh turns blue when a pivot is behind its table, and says which one on hover.

## Choices
- **Pivots do not follow by themselves.** They wait for Refresh, as in Excel: on a big file each change of a step would otherwise
  rebuild every pivot.
- **Refreshing a pivot is not an undo step** (Undo on the table, then Refresh). It is written to the step log.
- **Refresh all goes online** (the owner, 2 Jan 2027: otherwise old web tables pass for new ones). It fetches every open table
  that came from the web, and the Bangladesh Bank reports whose tables are open, looking for issues from two months before the
  table was last written. Refresh on a page does not go online, except on the Data page for its own table; its message says so.
- **What Refresh all could not update is named in a window**, with the reason; the table keeps what it had. Small notes about an
  update that went well, and tables pasted in (nothing to read again), are only in the status line.
- **A project saved with its data inside** has its web tables fetched too (changed 2 Jan 2027, `v6-prerelease-check-decisions.md`).
- **Viewer mode** has no Refresh buttons.
- **No change of the file format.** The link from a pivot to its table is not saved. A pivot saved while it was up to date finds
  its table again by its steps. One saved while it was behind asks once which table it was made from.
- Tables joined, appended or summarised from another table follow it on Refresh, as pivots do (changed 2 Jan 2027).

## Not in the prototype
- The two top bar buttons (the prototype has none) use its small button style. In a narrow window they become icons.
