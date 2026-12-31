# Colourful palette and everyday charts: decisions (31 Dec 2026)

The owner's notes 1 and 4 for the next release: a colourful palette to choose in a chart's format options, not the default; and more
variations of the most used charts in the design gallery, such as a smooth line.

## The palette
- **Where.** Format tab ▸ Colour Palette, under Style Preset; the chart studio; "Colours" in More charts; the look "Colourful" of a design.
- **Per chart.** Every new and every older chart keeps the app's colours. The choice belongs to one chart and is one step to undo.
- **Eight colours**, in this order: violet, green, pink, amber, blue, orange, sky, red. Dark has its own shades. Neighbours stay apart for colour-blind readers (checked with a palette validator, light and dark).
- **Who wins.** A colour picked by hand and a house colour first, then the chart's palette, then the app's profile or the deck's theme.
- **A combo's line stays near black**, so it reads over bright bars.

## The shapes
- **Line and area:** straight, smooth or stepped; dots on or off. Also for a combo's line. **Bars:** rounded ends. **Donut:** donut, pie or half donut.
- **Smooth never invents a peak.** The curve passes through every point and stays between its two neighbours. In Excel and PowerPoint the curve is theirs and can go slightly past a point.
- **A pie has no middle**, so its total is written at the lower right.
- **A value inside a rounded bar** starts lower, where the round end is wide enough for it.
- **What other programs can't draw.** Excel: stepped line, smooth or stepped area, rounded bars, half donut. PowerPoint: rounded bars, half donut, smooth area. The nearest plain form is written with the same numbers; the Excel sheet says so. The Python script says it for rounded bars.

## The gallery
- **12 more cards** under All charts (29 in all): grouped bars, rounded columns, smooth, stepped and plain line, smooth, stacked and 100% area, stacked and 100% bar, pie, half donut.
- **12 designs** under Everyday charts (50 in all): smooth line, several lines, this year and last, steps, area, area mix, months, stacked columns, amount and rate, ranked bars, donut, pie. Each writes its heading from the numbers.
- Amount and rate are two bands, one above the other, never two scales on one picture.
- The monthly design shows a part last month as it stands.

## File format
31 (`Upgrade` 30 to 31). A project of the released apps opens unchanged: its charts have no palette or shape, which means the app's colours and the usual shapes.

## Faults found on the way, fixed
- The "Stepped line" tick did nothing on the Visuals page: the chart stayed straight there. Line Shape replaces it.
- The Python script of a 100% stacked area drew the plain amounts, not shares.
- SVG files showed thin stripes in see-through areas.

## Not in the prototype
Colour Palette, Line Shape, Shape, Dots on the line, Rounded bar ends, the Colours chips in More charts and the new cards. They use the prototype's own field, tick box, chip and card styles.

Pictures: `EVERYDAY_WRITE_SHOTS=1 cargo test --bins v6_everyday`. Exported files: `EVERYDAY_WRITE=<folder> cargo test --test v6_everyday`.

Proofs by stub: `the_palette_is_in_every_output_and_only_where_it_is_picked`, `a_smoothed_line_never_goes_past_its_numbers`.
