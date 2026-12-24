# v6 T4: linked-table fields, Bullet target, Pop out, Analytics

Project format 20 (chart values from linked tables, forecast bands).

## What was chosen
- **Linked fields in Visuals:** the field list shows the visual's own table, then each table it is linked to on the Model page.
  A broken link is greyed with its reason. The engine joins the column on the data table's rows, so the row count never changes.
- **A linked rate** (by name, or marked "Rate %" in its own table) is weighted by the balance of the data table, in pivots,
  dashboard pivots and visuals. A pivot used to add up a linked rate that was only marked as a rate.
- **Date parts** (Year, Quarter, Month-Year ...) are listed under each date, as on the Pivots page. Forecast needs them. A date
  axis goes in time and "All Items" keeps every period (up to 240).
- **Period labels** are written in full, every n-th when there is no room. They used to be cut to "Ma…" (March or May?).
- **Bullet:** the right well becomes "Target (Bullet Tick)". Each bar gets its own tick from that column. With no target column
  the tick is the target or average line, else the average of the bars, and the chart says which. A target in another unit than
  the bars is not drawn, and the chart says so.
- **More charts > Bullet is removed:** it drew an invented target (75% of the largest value).
- **Treemap** drills like the other charts.
- **A rate on its own axis** now shows its % (7.49%, was 7.5).
- **Pop out:** several visuals can be out at once, one window each. Its icon was an empty box; it is now the two squares.
- **Analytics:** the Bands list works (80% and 95%, or 95% only). Target and average lines are drawn on horizontal bars too. An
  option that a chart type can't draw is greyed with the reason. Switching the callout off keeps the other notes.
- **Notes under the chart** (two lines, all of it on hover): back-test error, blanks left out, a stock added over dates.

## Not matched
- The prototype lists every table of the project; here only linked ones, as others have no row to join on.
- "Target (Bullet Tick)" is new wording: the prototype has no well for a target.
- The prototype's trend joins the first and last point; here it is the least-squares line.
- The PDF, dashboard and report draw the tick; Excel, PowerPoint, HTML and Python files show the target as a second set of bars.

## Still not built
- Drill buttons "Next level" and "Expand all" on Visuals stay greyed.
- Gauge and Small Multiples under More charts still draw invented numbers, so dashboards and reports refuse them.
