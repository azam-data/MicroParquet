# The 11 charts from the roadmap

Project format 25 (the Fan Chart's months ahead and the Flow Map's map). Asked for by the owner on 26 Dec 2026, from the Financial Times'
"Visual vocabulary" poster. The poster gave the ideas only: every chart is our own drawing, with none of its pictures or words.

They are in Visuals ▸ More charts and maps, row "Rank, spread, share and flow", in both apps. None of them existed before.

## Rules for all
- Real columns only, over every row. A balance is read on its last date, a rate is weighted by the balance. Every note goes with the exports.
- A table that can't fill a chart gets one sentence that says why.
- Hovering a dot, bar or arrow shows its whole number.

## Each chart
| Chart | Shows | Choices |
|---|---|---|
| Lollipop | A value per category | 25 rows, the rest in Other, which stays last |
| Dot Plot | Two values per category, joined | With one value: its lowest and highest row. A rate and an amount can't share the axis |
| Spine | Two sides from a middle line | The side column must hold exactly two values |
| Bump | Rank over time | Ranks count all categories, also those not drawn. Equal values share a rank. Six lines have a colour, the rest are grey |
| Surplus and Deficit | A line, filled above and below zero or a second value | Dates are spaced as they are; the fill changes side where the lines cross |
| Fan Chart | Past months and a range ahead | The app's own forecast, 3 to 12 months, with the 80% and 95% ranges. Needs 6 months with none missing |
| Dot Strip | A dot per row, a line per category | Rows at the same place are one darker dot |
| Beeswarm | A dot per category value, none hiding another | Up to 500 dots; the size can be an amount |
| Marimekko | Shares of shares | Up to 8 parts. The width is the column's share |
| Arc | Shares as dots in a half circle | 200 dots, 0.5% each. Whole numbers with a total of 10 to 400 get one dot each (seats, people) |
| Flow Map | Amounts between places | Up to 40 arrows. Finds the map by the names; lists what is not on it, with its amount |

Spine, Marimekko, Arc and Flow Map refuse rates and negative totals: neither has a share.

## Maps
- New, offline: 64 districts of Bangladesh and 241 countries. The 8 divisions now have their real outline (they were rough boxes).
- `world_regions.geojson` (five rectangles) is gone.
- Old and other names work: Chittagong, Jessore, UAE, UK.
- The filled map (Choropleth) now fills the real shapes. It used to draw a box around each region.
- Sources and licences: `assets/map_packs/README.md`. The Bangladesh outlines need their credit line kept.

## Exports
- HTML, PDF and PowerPoint show the same drawing as the screen; in PowerPoint it is made of shapes.
- **Excel** has native charts where it can: Lollipop and Spine as bars, Surplus and Fan as lines, Bump as lines on a turned-over axis, Marimekko
  as 100% columns of equal width. Dot Plot, Dot Strip, Beeswarm, Arc and Flow Map are tables of their numbers. The sheet says so.

## Fault fixed on the way
- "760 rows with a blank value left out" under a More charts form: the rows were not blank, they were of earlier dates. They are not
  counted now. "On the last date of each date" is gone too.

## The prototype
- It has none of these charts, so there was nothing to match. They use the same page, chips, pickers, colours and text sizes as the others.

## Stub proofs
- A month reads the balance of the whole table's last date instead of its own: `the_fan_starts_from_real_months_and_widens` fails.
- Equal values get different ranks: `bump_ranks_count_every_category_and_equal_values_share_one` fails.
