# Chart recipes

## 1. What it does

A recipe is a chart written as text in Vega or Vega-Lite, as used by Deneb in Power BI. The app draws it offline. 16 recipes come with the app; you can add your own.

## 2. When to use it

You have a recipe you like, or you want a chart the app does not have.

## 3. How to use it

1. Open **Visuals Studio ▸ + New Visual ▸ More charts… ▸ Recipes**, or under More charts press **Pick a recipe**.
2. Click a recipe to see what it needs. For your own, press **Open a recipe file…** or **Paste a recipe**.
3. Press **Use this recipe**, then pick your columns.

## 4. Example

Take the Sankey recipe, pick two category columns and an amount, and the flows between them are drawn.

## 5. What it refuses and why

- Pictures, anything from the internet, animation, word clouds, a second table and maps a recipe loads itself are not supported, and it says so.
- A recipe that adds or averages a rate, or adds a balance across dates, is refused.
- More than 10,000 rows are refused, never sampled. A recipe over the time or memory limit is stopped.
- A recipe has no access to files or the internet.

## 6. Python export

None.

## 7. Saved in

The project keeps the chart's recipe. Your own recipes are in `chart_recipes` next to the program.

## 8. Related tools

[Visuals](visuals.md) · [Design gallery](design-gallery.md)

The title inside a recipe is not used; give the chart its own title.
