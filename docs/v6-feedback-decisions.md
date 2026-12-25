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
