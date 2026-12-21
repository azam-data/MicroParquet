# v6 E3 + E5: editor suggestions, guide and snippets for each page

## What was built
- **E3, the code editor.** E2 already built the line numbers, the colours (`.tok-*`), the result pane on the right, the
  reference panel below and both splitters (260 px to 70 % and 90 px to 60 %). E3 adds what was missing: the
  **suggestions box** (prototype `updateIdeAutocomplete`, `#ide-ac`). It opens from 2 letters, offers up to 6 names, and
  replaces the word typed so far. The prototype's box is mouse only; here Down/Up choose, Tab or Enter accept, a click
  accepts, Esc closes the box (and only the box: a second Esc closes the editor).
- **What is offered** (`src/steps_lang/complete.rs`, tested in `tests/v6_e3_complete.rs`): the commands of this edition from
  the guide (so a new command is offered at once), `Data.Table`, `Prev` and the open tables' column names. A word matches
  from its start or from the part after the dot (`round` offers `Table.Round`). At the start of a line the commands come
  first; further along the columns come first (they are what an argument usually is) and are written with quotes. Inside
  a "quoted" text only the column names are offered, without quotes. Nothing is offered in a `//` note.
- **Pointing at a command** in the text shows its guide (plan decision 3: "the same text shows in the editor's reference
  panel and when you point at a command").
- **E5, guide pages and snippets for each page.** The reference panel has two modes, **Snippets** and **Guide**, beside Hide.
  Snippets: one per command of the page (title from the command's name, code = the guide's example, which reads back to
  the same step: tested). Guide: the page's commands on the left, the chosen command's guide on the right
  (`guide::command_text`), or the rules every command shares. Both columns scroll. The page is the one chosen in the left
  list; "All" shows the Data commands, since those are the only commands.
- The three hand-picked snippets and `SNIPPET_LIST` are gone (the generated list replaces them).

## Choices
- **Only Data has commands** (E2's decision: other pages save changes as before/after states with a label). So Model,
  Measures, Pivots, Visuals, KPIs, Dashboard and Report show a plain note ("has no commands yet: what you change on it is
  saved as a note … change it on the page itself") instead of invented commands. Giving them commands is a format change.
- **Snippet titles are made from the command name** ("Round up" from `Table.RoundUp`), so they cannot fall behind.

## Not matched / not done (tell the owner)
- The box sits at the prototype's fixed place (`left-14 top-10` of the editor), not under the cursor. egui can place it
  at the cursor; kept as the prototype has it.
- The prototype's three snippets (`Check.Total`, `Table.AddColumn` with a formula, `Table.Trim`) have no step behind them.
- The Snippets / Guide buttons are new (the prototype has no guide mode); they use the prototype's small button.
- The tip over a command is egui's standard tip, not a prototype element.
- Other pages have no commands to list (see above).
