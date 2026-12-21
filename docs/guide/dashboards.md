# Dashboards

## 1. What it does

A dashboard is one or more pages of charts, pivots and KPI cards that read the tabs of your project. Every item shows the numbers of its own tab, calculated by the same code as the tab itself, so a bar on the dashboard and the same chart on its tab never disagree. Page filters and a click on a bar change what the items show; the layout can be a grid or placed by hand. The dashboard belongs to the project and is saved with it.

## 2. When to use it

- The monthly ALCO page: deposits, advances, CASA ratio and the margin on one screen instead of five tabs.
- A pack you refresh every month: relink the files, open the dashboard, export it ([A monthly dashboard routine](monthly-dashboard-routine.md)).
- Showing one number to a colleague without handing over the whole project.

## 3. How to use it

1. Save or open a project first. A dashboard belongs to a project; outside one the Dashboard view says "Dashboards belong to a project. Save or open a project first."
2. Click **Dashboard** on the left rail (or Ctrl+K, "Dashboard"). The dashboard is a view of its own, beside Report, Data and Model, and has no tab strip.
3. The Card Inspector on the right adds cards: **+ KPI Metric Card**, **+ KPI from a column…**, **+ Picture** (PNG or JPEG, kept in the project, made smaller than 1600 px on its longest side), **+ Bar Chart Card** (an open visual or pivot) and **+ Dynamic Narrative Card** (a text box: size, bold, left, centre or right). A new page uses the **12-column grid**: drag a card's corner, or use the Inspector's **Width (Grid Columns)** and **Height (Pixels)** sliders; drag a card by its title to move it. **16:9 / 16:10 / 4:3** set the page shape.
4. Right-click a card and choose **Open source** to go to the chart, pivot or table it reads. Point to a card for its buttons: **Immune** (page filters leave it alone), **Focus** (the card alone, Esc to go back) and **✕** (remove). The tab it reads is not touched.
5. **+ Page** in the pages column makes another page; right-click a page to rename, duplicate, move or delete it.
6. A pivot card has "Item unit" in the Inspector (Crore, Lakh, Million, Thousand or Absolute). Crore is the default; counts and shares keep their own form.
7. **+ Filter** and clicks: [Filters, clicks and drill](dashboard-filters-and-drill.md). The layout select (12-column grid, Grid 1 to 4 per row, Free) and **Templates**: [Layouts](dashboard-layouts.md), [Designs](dashboard-templates.md). **Auto-Explore** shows a starter page made from the open table; "Add as a dashboard page" adds it. **Export**: [HTML](export-html-report.md), [PowerPoint](export-pptx.md), [PDF](export-pdf-pages.md).

![A dashboard page with two charts, a pivot and a card](img/dashboard-page.png)
![The same, dark](img/dashboard-page-dark.png)

## 4. Example

A bar item "Balance by region" on a tab of eight accounts shows the sums of the tab's own chart: Ctg 100, Dhaka 180, Sylhet 45.

| Region | Sum of Balance |
| --- | ---: |
| Ctg | 100.00 |
| Dhaka | 180.00 |
| Sylhet | 45.00 |

Test: `d9_the_example_tables_of_the_notes_are_made_by_the_dashboards_own_calls`

## 5. What it refuses and why

- An item whose tab is gone (a tab closed, a file relinked wrongly) shows the reason in words in its place; it never shows an empty chart or a zero.
- A page cannot take an item that would run off it; a Free page that is full says so.
- Deleting the last page is allowed; the dashboard is then empty and Export says "Nothing to export."

## 6. Python export

A dashboard has no Python script. Each chart and pivot tab it reads still has its own ([Pivot](pivot.md), [Charts](charts.md)).

## 7. Saved in

- The project file (`.mpproj`), under `dashboard`: pages, items, filters, the click, drill paths and layout. A project saved before Phase 10 opens with no dashboard and is written the same as before until you make one.
- Not in macros or saved tool runs.
- Designs: `portable_data/dashboard_templates/` and a copy inside the project.

## 8. Related tools

[KPI cards](dashboard-kpi-cards.md), [Filters, clicks and drill](dashboard-filters-and-drill.md), [Layouts](dashboard-layouts.md), [Designs](dashboard-templates.md), [Projects](projects.md), [Pivot table](pivot.md), [Charts](charts.md).
