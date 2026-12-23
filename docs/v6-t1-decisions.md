# v6 T1: the Data page tools that change data

Built: Append (Stack), Keep / remove rows, Use first row as headers, Unpivot (ribbon and "Unpivot Other Columns"), Fill Down
(ribbon and heading menu), Detect Types, Split Column, Bin / Bucket, Index, Duplicate, Window / Rank.

The prototype's buttons for most of these only show a message, so the behaviour below is our choice.

- **Each is one step**, so undo, the step log, projects and the Python export all have it. Project format is now **17**.
- **Append** works like Merge: it opens a new tab. Columns are matched by name; a missing one is blank. The same name with a
  different type is refused.
- **Remove rows with errors** stays dimmed: the app has no error cells (an unreadable value loads blank and is listed).
- **Unpivot** keeps blank values (Power Query drops them). Columns of different types become decimal numbers if all are numbers,
  else text.
- **Detect Types** uses the file import's rules (leading zeros and account columns stay text; D/M/Y first). Dr/Cr amounts stay text.
- **Split Column** and **Set to Date** stop, naming the value and row, rather than lose or blank anything.
- **Window / Rank**: largest value first; equal values share a rank. A running total of a rate is refused.
- **Bin / Bucket**: the prototype's two presets, with edges you can edit.
- **Python export of Set to Date** reads one date layout and stops on others (the app accepts more).
- New steps can't be edited in place: delete and add again (or use the step log editor).

## Not as the prototype
- The Add Column windows use the app's dialog frame at its width, not the prototype's 78% x 76% window with a header chip, and
  labels sit beside the boxes, not above.
- The other tool windows (Append, Keep rows, Unpivot, Split) are not drawn in the prototype.
