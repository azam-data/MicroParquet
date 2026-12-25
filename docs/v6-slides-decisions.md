# v6: the Slides page (Slide Deck Studio)

Owner's wish of 25 Dec 2026, approved from a design sample the same day (artifact https://claude.ai/artifact/78nHcTNdkha8r5hjbqsioP).
The page is built to that sample. The owner also said: fixed layouts are right, and the bank has no template that slides must follow.

## What it does
- A project holds several decks (`Project::slides`, file format 24). "Build from the dashboard" makes one: a cover, a summary, one
  slide for each larger item, a closing slide. Charts, pivots, tables and cards can also be sent from their own pages.
- Slides have fixed layouts with places. An item is dropped in a place; two items can trade places. Nothing is dragged freely.
- A slide shows the live numbers, worked out by the same code as the dashboard. Switching a deck from Live to Frozen keeps the numbers of today in it.
- Titles can be written from the numbers ("Dhaka holds 34% of Balance"). They follow the numbers until the title is typed over.
- A long table shows its largest rows and one "Other" row, or goes on over the next slides. "Other" is the
  engine's own total over just those rows, so its rate is a true weighted average. A table with groups inside groups always goes on.
- Check looks for empty places, missing titles, text that does not fit, items without a number, numbers still being worked out, long tables, and whether each table's rows add up
  to its total.
- Save writes PowerPoint (charts and tables stay editable, notes go along) or PDF, in the background.

## Choices
- Name in the rail: Slides, after Report. A deck colour is its own (royal blue at first), not the app's theme.
- Fonts: Segoe UI, Calibri and Arial only, because the file does not carry its fonts.
- "Take colours from a PowerPoint file" takes the colours and the font, not the file's layouts.
- "Show only" filters one slide by one field. The slide says which filter it has.
- Every change goes through the one change path, so undo and the step log know it.
- Dashboard > Export has "Arrange as slides"; the older one-item-per-slide PowerPoint export is unchanged.

## Not the same as the sample
- The deck's name in the toolbar is medium weight, not semibold (the app has no semibold at that size).
- The screen and the PDF draw in Source Sans 3. The deck's own font shows in PowerPoint.
- "Show only" has two boxes (the field, then the value); the sample has one.
- Titles name the measure as the project does, and say "has the highest rate" for a rate.
- The watermark lies behind the items and has no wide letter spacing.
- Colours set by hand on a chart win over the deck's colours.
- Check compares a table's rows with its total. The sample spoke of a control balance, which a deck does not have.
- A new deck's footer is empty.
- PowerPoint draws its own axis steps and legend, so they can differ a little from the screen.
- A KPI card on a slide is a copy: changing the dashboard's card later does not change it.
- "Copy from another deck" is grey until another deck has slides.
- The star is the icon font's own sparkle. In the save window's warning the word "Show" is not underlined; the whole box can be clicked.

## Tests
- `tests/slides_files.rs` (files), the tests in `src/slides/`, `src/ui/v6_slides_tests.rs` (clicks and pictures).
- Proved by breaking the code once: "Other" without its filter fails `slides_a_long_table_adds_up_the_rest_and_show_only_filters_every_item`;
  a frozen deck that reads the live numbers fails `slides_a_frozen_deck_keeps_its_numbers_when_the_data_changes`.
