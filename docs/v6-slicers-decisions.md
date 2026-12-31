# Slicers: decisions (31 Dec 2026)

The owner asked for slicers like Power BI's in this release. The page filters of the top bar already filtered the page; they are extended, there is no second system.

## What a slicer is
- **A page filter, with or without a card.** The page keeps the filter (`DashPage::filters`) and the pick (`DashPage::state.filter_picks`), as before. A card (`DashItemKind::Slicer`) names its filter by id and says how it looks. It holds no pick, so the pill, the card and a bookmark can't disagree.
- **For code outside the screens** (the protected viewer file): `src/slicers.rs` says what a pick holds and turns it into a condition. Nothing in it needs the window.
- **Kinds:** values, a range of numbers, a range of dates. **Looks for values:** list, dropdown, buttons. A range has one look: two boxes and a slider.
- **8 on a page** (it was 4). Pills that don't fit in the top bar are one more pill, "+2 more", so no filter in force is out of reach.
- **A slicer with a card is not in the top bar too.** Deleting the card deletes the slicer: a filter nobody can see would still change the numbers.

## Numbers
- **Every number is worked out again by the engine** with the pick as a condition. The screen adds up nothing.
- **Closing balances.** A date slicer (a range, a date, a month) moves the closing date to the last date it leaves, in charts, pivots and cards alike. Cards did not follow a date filter before; now they do. A number range or a region never moves the date.
- **A range tests rows, not totals.** "100,000 or more" on Balance keeps the rows of that size. Both ends count. Blanks are not in a range.
- **A range that keeps no rows shows no rows**, never all of them.
- **Pivots take lists only**, so a date range becomes the list of the table's dates in it, and a number range a yes/no column. "Show rows" writes the range itself.
- The end of the slider is an open end, so next month's larger figures stay in. A slider gives round figures; an exact one is typed.

## Files
- **HTML:** a value slicer's card works in the file, one value at a time, as the filters there always have. A range stays as it is set when the file is made, and the page says so: every answer is worked out beforehand, and a range has no end of answers.
- **PDF:** the card says what is picked. **PowerPoint and Excel:** no slide or sheet for a slicer; the filters in force are written as before (Excel now lists them on its Contents sheet).
- **Slides page:** a slicer can't be put on a slide.

## File format
32 (`Upgrade` 31 to 32): each page filter says its kind (values, until now), and a page has room for 8 picks. Projects of the released apps open unchanged.

## Not as in the prototype
The prototype has slicers as pills only (`renderSlicer`). The cards are new and take the studio's own sizes, fonts and colours: the card frame, the Card Inspector's boxes and slider, the top bar's select and switch. The starting sizes of the cards and "+2 more" are ours too.

## Left as it was
- Blank cells are not offered as a value to pick.
- A slicer reaches the cards that read its table, not cards of another table that shares a lookup.
- One slicer for all pages (Power BI's "sync slicers") is not built; copy the page instead.

## Proof
Taking the date rule out of `slicers::as_of_left` fails three tests of `tests/phase9/slicers.rs`.
