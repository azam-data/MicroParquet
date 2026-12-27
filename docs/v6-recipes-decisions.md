# Chart recipes

Project format 28 (a chart keeps its recipe). Asked for by the owner on 26 Dec 2026: read Deneb-style recipes, offline.

A recipe is a chart written as text in **Vega or Vega-Lite**. Its list is the Recipes tab of the design gallery (More charts… on the Build tab, or More charts and maps ▸
Pick a recipe). 16 come with the app; the user's own are opened from a file or pasted, and kept in `chart_recipes` next to the program.

## How they are drawn
- By the real Vega (6.4.5) and Vega-Lite (6.5.0), inside a small script engine (QuickJS). The first plan was our own reader of the common part
  of Vega-Lite. It was dropped: all 62 templates of the collection offered to the owner are in full Vega, which such a reader could not draw.
- The result is turned into the app's own shapes. So the screen, dashboard, report, PDF, PowerPoint, HTML page and Excel table all work,
  and texts and colours follow the app's theme.
- New dependency: `rquickjs-core` (MIT). It adds about 2 MB to the program, needs no installation and starts only when a recipe is used.

## How much works (measured, `tests/v6_recipes_corpus.rs`)
| Collection | Files | Draw | Refused, saying what is missing | Not drawn with the test's numbers |
|---|---|---|---|---|
| Deneb-Vega-Templates | 63 | 58 | 1 | 4 |
| Vega-Lite's own examples | 636 | 577 | 45 | 14 |

"Draw" was checked by comparing the number of marks with the untouched Vega (577 of 581 the same) and by eye, not pixel by pixel.
Two of the four Deneb files that did not draw need matching ids (network, flow map) and two have a fixed axis range.

Not supported, and said so: pictures, anything from the internet, maps a recipe loads by itself, animation, word clouds, smooth heat pictures, a second table.
Parts that answer to the mouse are drawn as they are at the start.

## Safety
- The engine has no file or network functions, `eval` is removed and expressions are interpreted, never run as code.
- Limits: 384 MB, 20 seconds, 10,000 rows, 5 MB of text. A recipe over a limit is stopped and the app goes on.

## The numbers
- The app works out the totals and the recipe draws them: a rate is weighted by its balance, a balance is read on its last date.
- A recipe that counts, averages or spreads rows by itself is given the rows. If it adds up or averages a rate, or adds a balance across dates, it is refused.
- More than 10,000 rows are refused, never sampled. A recipe's fixed axis range is dropped when it does not fit; most marks outside is a refusal.
- A filter inside a recipe that names a value is told in a note.
- Large amounts on the chart are written in Crore (K, M, B in Pivotry), as on the other charts. The Excel table has the whole numbers.

## The 16 recipes
Six are from Deneb-Vega-Templates (MIT), ten are ours; `assets/chart_recipes/README.md` lists them and what was changed. Templates whose picture
could mislead were left out or rewritten: both sides of Back-to-back bars and Population pyramid now share one scale, and the bubble,
connected scatter, heatmap and parallel coordinates templates had no axes or legend, so ours have them.

## Not the same as in Power BI
- See-through shapes that overlap are mixed with the page colour in the PDF. Italic text is upright.
- The title inside a recipe is left out; the chart's own title is used.

## The prototype
It has no recipe window, so there was nothing to match. The window uses the shared parts and the sizes of the chart gallery.

## For the design gallery
`recipes::library::bundled()` and `own(folder)` give every recipe with its name, words, author, licence, columns and picture.

## Stub proofs
- A rate is added instead of weighted: `a_rate_is_weighted_and_a_balance_is_read_on_its_last_date` fails.
- The watch on a recipe's own sums is taken out: `a_recipe_that_adds_up_rates_itself_is_stopped` fails.
