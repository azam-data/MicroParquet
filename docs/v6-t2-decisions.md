# v6 T2: the Data page's View tools

Built: Quality, Distribution, Formula Bar, Grid Zoom (View tab and "Grid Zoom: 100%" in the status bar), Refresh, Parameters,
and the Add Column windows (Bin / Bucket, Index, Duplicate, Window / Rank) redrawn as the prototype draws them.

- **Quality** (on at start, as the prototype) counts blank values over the whole table: empty, or text of spaces only. Error is
  always 0%: the app loads an unreadable value as blank and lists it. The empty share is drawn grey.
- **Distribution** counts distinct non-blank values over the whole table, four columns at a time to spare memory.
- Both run on the worker and are counted again after any step or Refresh. Nothing is stored in the project.
- **Formula Bar** shows the last step that ran, in the step language (the source file when there are no steps). Read-only.
- **Grid Zoom** (50 to 150%) scales the grid only. It is not saved; a restart goes back to 100%.
- **Refresh** reads the table's files again and takes the control total again from the source. Every tab reading those files is
  rebuilt. An Excel sheet is read again into the app's copy. Tables copied in from PDF, JSON, HTML or the clipboard cannot be
  read again and say so.
- **Parameters** holds the As-of Date (the model's; needs the model calendar). It is undone from the Model page, like other
  as-of date changes. Coordinator's choice while the owner was away: the prototype's USD/BDT rate and large-depositor limit are
  left out, because nothing in the app would use them.

## Not as the prototype
- Parameters: no USD/BDT rate or large-depositor limit; the date is typed (DD/MM/YYYY), not a browser date picker.
- Add Column: the preview shows the first columns, the source column and the new one (not fixed Account_ID, Counterparty,
  Balance); the bin window keeps the app's editable Edges box.
- Calculated Column, Conditional Column and Date Parts keep their own older windows (not part of this task).
