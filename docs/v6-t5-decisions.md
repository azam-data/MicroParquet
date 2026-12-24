# v6 T5: Dashboard, Report and Home tools

## Already there on main (nothing built)
- Dashboard card header: grip, title, Filters / Immune, Focus, Delete (buttons show on hover, as in the prototype).
- Report block toolbar: drag grip, `/`, duplicate, delete (on hover). A test now covers it.
- Projects ▾ ▸ Quit, with the unsaved-changes question.
The 22 Dec audit marked these missing because its screen test never hovered or because they were added later.

## Built
- Home: "Import Power BI / JSON Blueprint" and the prototype's blueprint window. Dashboard ▸ Export ▾ ▸ "Import JSON blueprint…" (was greyed) opens the same window.
- Pivots ▸ Export ▾ ▸ "Copy rich table": HTML plus tab-separated text, over every row, formatted as the grid shows it.
- Ctrl+N / O / S / Shift+S / Q, shown in the Projects menu. The Save tooltip already promised Ctrl+S, but no key was bound.

## Blueprint choices
- A blueprint is this app's own "Export JSON blueprint" file, now version 2: it names its tables so another project can match them. Version 1 files are refused (nothing could import them).
- Matching is by name: same name, or the same but for capitals, spaces, `_` and `-`. No invented percentages. Two equally good names are no match.
- A card using a name with no match is left out and counted, never pointed at another column.
- Pages are added after the existing ones, as one undo step. Readers' filter picks are not carried over; bookmarks are.
- Columns a chart reads through a table link or date part are kept as they are; the card says so if the link is missing.
- Design background pictures are not in a blueprint.

## Differs from the prototype
- `.pbit` / `.pbix` files are not read (the importer is deferred by the project plan); the window says so.
- "Open file…" added: the prototype only has a text box with sample JSON.
- The left caption is "Blueprint JSON" (the prototype adds "/ Extracted .pbit Layout").
- Slot lines say "Match: same name" in place of "Match 99%".
- A sample blueprint is not pre-filled.

## Stub proof
- `t5_slots_match_by_name_and_a_card_without_a_match_is_left_out` fails when unmatched cards are kept.
