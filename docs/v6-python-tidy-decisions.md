# Python Tidy / Format: spacing, long lines, wrong indentation

The second half of the owner's 28 Dec 2026 ask (the SQL half: `docs/v6-sql-tidy-decisions.md`). Code: `src/python/tidy.rs`.
Tests: `tests/v6_python_tidy.rs`. It works on the text only, so Python is not needed.

## What it does
- One space round `=` and operators and after commas; none inside brackets or round a named argument (`f(a=1)`).
- Blocks are indented by 4 spaces. This is done only when Python already reads the blocks without doubt.
- A line over 88 characters is broken inside its brackets. A long `x = a.b().c()` is put in brackets, one call per line.
- Line breaks the user made inside brackets are kept, and lined up.
- Two spaces before a note at the end of a line; at most one empty line in a row.

## A line whose indentation is wrong
Nothing is changed. The message names the line (in a notebook, the cell and its line) and says why. Python reads
indentation as code, so moving the line would be a guess about what the script should do.

The same happens for a quote or bracket that is not closed, and for text Tidy can't read (for example `!pip`).

## What it never changes
Quoted text (the old Tidy trimmed spaces and empty lines inside `"""` text), the words of a note, and the spaces round `:`
in a slice and round `**`. The result is read again and refused if the code or the block of any line differs.

## Not done
- A long quoted text, or a long condition outside brackets, stays long.
- No empty lines are added round `def` or `class`.
