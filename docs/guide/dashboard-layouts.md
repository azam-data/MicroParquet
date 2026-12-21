# Dashboard layouts

## 1. What it does

A page is a grid (items in order, one to four to a row, rows sharing the page height) or a Free page where each item sits where you put it and has its own size. The page is 1000 units wide; its height follows its shape.

## 2. When to use it

- Grid: a quick page that stays tidy by itself.
- Free: a page for print or a slide, with the big chart at the left and three cards on the right.

## 3. How to use it

1. The layout select in the Dashboard bar lists **12-column grid** (new pages), **Grid** with 1 to 4 per row, and **Free**. A switch happens at once; Ctrl+Z undoes it.
2. On the 12-column grid each card has a width in columns (3 to 12) and a height in pixels (96 to 520): drag its corner (whole columns, 8 px steps) or use the Card Inspector's sliders. Drag a card by its title onto another to swap places in the order.
3. Going to Free gives each card its exact place on the page. Going back to a grid puts the cards in order of their place.
4. On a Free page drag a card by its title to move it and a corner to resize it. Arrow keys move the selected card; Shift+arrows resize it by 10. Places snap to 10 units.
5. **Allow overlap** (in the layout select, on Free pages) lets cards stack; off, a move onto another card stops at the last free place.

![A Free page with items placed by hand](img/dashboard-free.png)
![The same, dark](img/dashboard-free-dark.png)

## 4. Example

Two items on a Free page. Dragging the second onto the first is not taken: it stays at the last place that was free, and with **Allow overlap** on it goes where you drop it. Switching to Grid with two to a row puts the items in the order of their places, and switching back to Free gives the same places for items that sat on the grid.

Test: `d4_items_may_not_overlap_unless_the_page_allows_it_and_a_blocked_drag_keeps_the_last_good_place`

## 5. What it refuses and why

- A place off the page is moved inside it; items cannot be smaller than the minimum size.
- A Free page with no 300 × 200 free place refuses a new item in words.
- A layout switch never loses an item.

## 6. Python export

None.

## 7. Saved in

The project file: layout, items per row, each Free item's place, and whether overlap is allowed (written only when set).

## 8. Related tools

[Dashboards](dashboards.md), [Designs](dashboard-templates.md), [PDF pages](export-pdf-pages.md) (a Free page keeps its positions).
