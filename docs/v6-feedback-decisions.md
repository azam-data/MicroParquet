# v6: the owner's test feedback of 25 Dec 2026

The owner tested the Windows build and sent seven points. This file says what was chosen for points 1 to 6 (7, the Slide Deck
Studio, has its own session). Where a point differs from the v6 prototype, the owner's words win.

## 1. Home, "Bring data in"
- The prototype always colours PDF publication. Now every choice is plain; the colour goes to the one pointed at, and stays on the
  one just picked until something else is clicked or Home is left.

## 2. Columns and types, Preview
- The type badge stands at the left edge of the heading and the name is centred over its values. A narrow column is made wide
  enough for that (the badge's room is kept on both sides of the name).

## 3. Data > View
- SQL Editor, Python Editor and Quick Analytics are plain buttons like the rest (the prototype fills or outlines them). Buttons on
  the other tabs are unchanged.

## 4. Change the type from the type icon
- A click on the icon of a Data heading opens the list of types: Decimal number, Whole number, Date (three ways of writing it),
  Text, and Columns and types. The heading menu's Change Type shows the same list.
- Text to a decimal number and text to a date stay the older steps (Set to Number, Set to Date). Everything else is one new step,
  `Table.ChangeType`. File format 22.
- Nothing is changed silently: a value that does not fit stops the step and is named with its row. 2.5 is not cut to 2 (Round is
  the tool for that), and a whole number too long for an exact decimal is refused.
- A date with a time becomes a date by dropping the time. A date becomes text as 2026-10-31, which reads back without doubt.
- A number is never read as a date.

## 5. Step numbers
- The Steps panel counted the source file as 1, so its numbers were one more than the messages'. The source now has no number.
- The Advanced Step Editor shows "Step N" beside the line number. Steps count from 1 for each table; the commands of another page
  count from 1 for that page. The numbers follow the text while it is typed.
- Found on the way: since the egui upgrade the text of the three code editors stood 12 px above its line numbers. Fixed.

## 6. SQL and Python editors
Not in the prototype: the list at the left, the cells and their bar. They are made from the prototype's own parts (the step
log's pages list, its small buttons, the result table).

### Saved code (file format 23)
- Each query and notebook has a name and is saved in the project file (`Project::saved_code`). There is no Save button: the code is
  kept when it is run, when another is opened, and when the editor closes or the project is saved. Code that was not changed from
  what it started as is not kept.
- A table's editor opens on the code last used on that table. New code is named after the table ("Loans query") and can be renamed.
- "Used in steps and charts" lists every query, script and Python chart in use. A click opens a copy; the step or chart is only
  changed by Save as Step or Save Chart.
- Saving, changing, renaming and deleting code go in the step log. Undo does not bring deleted code back, so Delete asks first.
- Without a project the code is lost when the app closes; the list says so.

### Cells
- One Python stays open between cells (`src/python/kernel.rs`). It has the open table as `df`, read once when it starts. When the
  table's steps change, a line says so until Restart Python.
- Run Script, Save as Step and Save as Chart do not use it: they run every cell from the top in a new process, as before. So a
  number that is kept can never come from cells run in another order.
- Stop interrupts the cell and keeps the variables. A cell that does not answer in 4 seconds is ended by closing Python, and the
  message says the variables are gone. Cells have no time limit (Run Script keeps its 120 seconds).
- As in Jupyter: Shift+Enter, Ctrl+Enter and Alt+Enter, In [n], the last line of a cell is shown, a failed cell stops the ones
  waiting, text cells in Markdown (headings, bullets, bold, code). Left out: Jupyter's single-letter keys (A, B, DD), magic
  commands, widgets, and input().
- Results are not saved in the project (they may hold customer rows and grow the file). They stay while the app is open, and an
  exported .ipynb has them.
- As one script the cells are parted by `# %%` lines, the mark VS Code and Spyder use. A step or .py file opens again as cells.

### Jupyter files
- Import reads format 4 (Jupyter since 2015) with code and text cells; old results are left out. Lines with `%` or `!` commands
  become comments and are counted in the message. An older format or another language is refused in plain words.
- Export adds a first cell that stands in for the app: it reads the table from a Parquet file next to the notebook. Import leaves
  that cell out again.

### Toolbar wording that differs from the prototype
- "Import .py" is "Import .py / .ipynb", and "Export .ipynb" is new.
