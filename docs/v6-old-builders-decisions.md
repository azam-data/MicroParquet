# The 4 old builder windows (27 Dec 2026)

Group 4 of `pivotry/old-windows/old-windows-list.md`: the last windows with the old look, rebuilt on the window guide the owner
approved on 25 Dec (`docs/v6-window-guide-decisions.md`). The project format does not change.

| Old window | Now | Opens from |
|---|---|---|
| Chart window | **Chart** | Chart gallery, Data > View > Chart panel |
| Pivot builder | **Pivot table** | Re-run with changes on a saved pivot |
| Pivot & WAVG Builder | **Group and summarise** | Editing an old group step |
| Add Mathematical Calculated Column | **Calculated column** | Editing an old maths step |

## Choices
- **Nothing was removed.** Every control of the old windows is still there.
- **Size.** All four are the guide's large window. Chart and Pivot table use its greatest size (1180 × 820) also where that is more
  than 78 % of the screen, because the owner asked for a wide preview on a laptop (U2, U3). "Bigger chart" and "Bigger preview" give
  them the whole screen; Pop out is kept.
- **Chart, Pivot table:** settings at the left, the chart or the areas and the preview on the canvas at the right. The layout switch
  (Side by side / Nested) stands beside the preview's heading, as it changes only how the pivot is shown.
- **Pivot table:** opening a group of fields moves it to the top of the list, so its fields are in view. The four areas share one row
  when they fit, else two by two (always so for a weighted average, whose chip has two boxes).
- **Group and summarise, Calculated column:** got the live preview of the other windows. It works on the same step the button saves.
- One value can be removed from Group and summarise; before, only all of them.
- Saving a step keeps what these windows cannot show (for example a pivot column in an old step).

## Faults fixed
- Group and summarise without a ticked column, or without a value, saved a step that did nothing and said nothing. The button is now
  greyed and says why. The same for a column that is gone from the table.
- Calculated column could save a division by 0.
- The list of calculations of a value could open upwards over its own box on a low screen.

## Not matched, and why
- The prototype does not draw these windows, so they follow the guide and its samples, not a drawing.
- As in every rebuilt window: an open list looks like the app's own list, not the browser's, and a text box has no soft glow around
  it while typing.
- A field carried from the list shows its name beside the pointer, not a see-through copy of the row as a browser does.

## Tests
`src/ui/v6_ob_tests.rs`: each window centred and inside three screen sizes; the preview, then what the button saves; the greyed
buttons. `OB_WRITE_SHOTS=<folder>` writes the pictures (kept in `pivotry/v6-shots/old-builders/`). The older tests of the pivot and
chart windows were moved to the new layout.

## Tests proved against a stub

Each was seen to fail with its rule switched off, then restored: `ob_group_and_summarise_needs_a_group…` (the "no group" check) and `ob_the_calculated_column_preview…` (the "divide by 0" check), both in `src/ui/v6_ob_tests.rs`.
