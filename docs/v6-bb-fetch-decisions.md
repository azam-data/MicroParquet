# Bangladesh Bank reports: decisions (1 Jan 2027)

The owner asked for a web scraper for Bangladesh Bank and chose all five reports he named: securities yields, remittance, Selected
Economic Indicators, Major Economic Indicators and government domestic borrowing.

## How it works
- Home ▸ "BB reports" (also Ctrl+K). The short name keeps all buttons on one row at 1920, as the owner asked; with "From web" beside it the page is up to 1580 wide in MicroParquet (1420 in Pivotry). The requests are made by `src/web_import/net.rs`, shared with "From web". `src/bb_data/` does the work, `src/ui/v6/bb_fetch.rs` only asks and tells.
- One Parquet file per report in a folder the user picks. They are ordinary files: no change to projects or the file format (still 32).
- **The newest issue decides.** New periods are added; an older issue only fills gaps; a revised figure is replaced and listed in
  "BB changed figures.parquet". A figure printed with fewer decimals is not a revision: the longer one stays ("Decimals" keeps how it was
  printed). Money tables print whole thousands as "27,101.00" in some months, so those count as whole.
- **Nothing is guessed.** Each table is found by its headings and line names, and its sums are checked where the report has them. A table
  that moved, a figure printed twice with two values and a misprinted cell are left out and named.
- One report that fails leaves its table as it was; the others go on. If the site does not answer at all, the rest are not tried.

## MicroParquet only, with a master file and a ready project (owner, 1 Jan 2027, after trying the first build)
- The whole feature is behind the `banking` feature: Pivotry has no button, command, setting or code of it. A general web table import for both apps is its own work.
- **All tables of the PDFs are read**: 33 tables of the Major Economic Indicators and the two annexes of the borrowing report. Where the bank's
  own sums or changes do not fit, the line or year is left out and named.
- **"BB master.parquet"** has every figure of every report in one long table, auctions too, and is put together again after each fetch from
  the reports' tables, which only grow. A report whose table was moved away keeps its rows. Two columns are there for charts that move on
  by themselves: "Newest" (Yes for the newest period of a table) and "Months back". "Item" is the line's name without what its
  whole table shares ("Saudi Arabia", "Knitwear"): charts and pivots of remittance by country, exports and imports by product use it (owner, 1 Jan 2027). A change over the same month a year before is always "Yearly % change".
- "BB latest figures.parquet" holds 25 key figures with the one before and a year ago; "BB headline figures.parquet" the same in one row, because a
  KPI card reads a column. A card on a one-row table shows the period when the table has a column "<figure>, period" (`kpi::period_column`).
- **"Bangladesh Bank analysis.mpbi"**: pivots, charts, a dashboard of up to 7 pages and a report (`src/bb_data/suite.rs`). A chart is made only when its figures are
  there. The project is made again at each fetch until somebody saves it in the app (`saved_at` is empty until then); after that it is the
  user's and only the data under it is renewed. It uses no new format (still 32).
- It opens by itself when nothing else is open, or when it is open without changes; otherwise a button opens it and asks about unsaved work first.
- Values are averaged, not added, in these charts and pivots: each cell has one figure, and weekly figures in a month are levels. Cut-off yields are weighted with the amount sold.
- Bar charts keep to the last 36 months, because the app draws at most 60 bars and the history only grows. Lines show all of it.

## The website
- Only `https://www.bb.org.bd`; a link anywhere else is refused. One request a second. The user agent is a plain generic name.
- File names can't be predicted (random letters since Dec 2026), so the list pages are read.
- The firewall answers a refusal with a normal page, so the content is checked, not the status. A refusal is told, never worked around.
- PDFs are kept in "Downloaded reports" and not fetched again.
- **Windows' own web access (WinHTTP)**, so the office proxy and its certificates work as in the browser. This needs `windows-sys` as a
  direct dependency; it was already in the build through other crates. Tried on a real Windows machine without a proxy: page, PDF, refusal and
  cancel all work. Not yet tried behind the office proxy. On Mac and Linux the system's `curl` is used.
- The app is otherwise offline, and Settings ▸ About says so, in MicroParquet with this one exception.

## Checked on real files
- Everything back to 2015 was fetched from the live site. Auctions: every month from January 2015, 1,986 auctions; five misprinted
  figures were left out. Other odd figures (an average price of 0 in July 2019) are the bank's own and stay as printed.
- Weekly issues from March 2026, major indicators from January 2026 (every table from August 2026, fewer before), borrowing from July 2025. Older issues
  are laid out differently and are not fetched.

## Left out
- What the Major Economic Indicators only draw as a picture (the SMME index, REER and NEER): there are no numbers in the PDF to read.
- The older layouts of the three PDF reports; of the major indicators from January to July 2026, the tables that were laid out otherwise.
- Pivot headings say "Average of Latest": the app has no names of one's own for pivot values.
- The December 2026 bank-wise remittance PDF has a new heading layout, and the "PDF publication" recipe refuses it. The fetch reads it.
- Fetching by itself on a schedule.

## Not in the prototype
The Home button and the window, built from the window guide. Pictures: `VIEWER_WRITE_SHOTS=1 cargo test --bins v6_bb_fetch`.
