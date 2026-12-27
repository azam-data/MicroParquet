# Chart recipes that come with the app

Each recipe is a `.json` file (Vega or Vega-Lite) and a `.png` picture of it, drawn by the app with made-up numbers
(`RECIPE_SHOTS=<folder> cargo test --test v6_recipes every_recipe`). They are listed in `src/recipes/library.rs`.

## From Deneb-Vega-Templates (MIT, © 2024 Andrzej Leszkiewicz)

https://github.com/avatorl/Deneb-Vega-Templates. The licence text is in `THIRD_PARTY_NOTICES.md`. Names, descriptions and column names
are ours, and the templates' own preview pictures are left out.

| File | Template | Also changed |
|---|---|---|
| sankey | flow/sankey | |
| violin | distribution/violin-plot | |
| barcode | distribution/barcode-plot | |
| proportional_symbols | magnitude/proportional-symbol | |
| back_to_back_bars | deviation/back-to-back-bar-chart | both sides on one scale, numbers instead of percent, the columns' names as headings |
| population_pyramid | distribution/population-pyramid | both sides on one scale |

## Written for this app

box_and_points, running_share, heatmap, bubbles, connected_scatter, parallel_coordinates, stream, shares_over_time, small_lines, low_to_high.
