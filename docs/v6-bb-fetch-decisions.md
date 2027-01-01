# Bangladesh Bank reports: decisions (1 Jan 2027)

The owner asked for a web scraper for Bangladesh Bank and chose all five reports he named: securities yields, remittance, Selected
Economic Indicators, Major Economic Indicators and government domestic borrowing.

## How it works
- Home ▸ "BB reports" (also Ctrl+K). The short name keeps all buttons on one row at 1920, as the owner asked. `src/bb_data/` does the work, `src/ui/v6/bb_fetch.rs` only asks and tells.
- One Parquet file per report in a folder the user picks. They are ordinary files: no change to projects or the file format (still 32).
- **The newest issue decides.** New periods are added; an older issue only fills gaps; a revised figure is replaced and listed in
  "BB changed figures.parquet". A figure printed with fewer decimals is not a revision: the longer one stays ("Decimals" keeps how it was
  printed). Money tables print whole thousands as "27,101.00" in some months, so those count as whole.
- **Nothing is guessed.** Each table is found by its headings and line names, and its sums are checked where the report has them. A table
  that moved, a figure printed twice with two values and a misprinted cell are left out and named.
- One report that fails leaves its table as it was; the others go on. If the site does not answer at all, the rest are not tried.

## The website
- Only `https://www.bb.org.bd`; a link anywhere else is refused. One request a second. The user agent is a plain generic name.
- File names can't be predicted (random letters since Dec 2026), so the list pages are read.
- The firewall answers a refusal with a normal page, so the content is checked, not the status. A refusal is told, never worked around.
- PDFs are kept in "Downloaded reports" and not fetched again.
- **Windows' own web access (WinHTTP)**, so the office proxy and its certificates work as in the browser. This needs `windows-sys` as a
  direct dependency; it was already in the build through other crates. Tried on a real Windows machine without a proxy: page, PDF, refusal and
  cancel all work. Not yet tried behind the office proxy. On Mac and Linux the system's `curl` is used.
- The app is otherwise offline, and Settings ▸ About now says so with this one exception.

## Checked on real files
- Everything back to 2015 was fetched from the live site. Auctions: every month from January 2015, 1,986 auctions; five misprinted
  figures were left out. Other odd figures (an average price of 0 in July 2019) are the bank's own and stay as printed.
- Weekly issues from March 2026, major indicators from January 2026 (most tables from August 2026), borrowing from July 2025. Older issues
  are laid out differently and are not fetched.

## Left out
- Major Economic Indicators tables 3.1, 4.3, 6.1, 6.2, 8 to 11, 12.2, 13.2 to 13.4, 14.2, 15.2 and 18; the annexes of the borrowing report.
- The older layouts of the three PDF reports.
- The December 2026 bank-wise remittance PDF has a new heading layout, and the "PDF publication" recipe refuses it. The fetch reads it.
- Fetching by itself on a schedule.

## Not in the prototype
The Home button and the window, built from the window guide. Pictures: `VIEWER_WRITE_SHOTS=1 cargo test --bins v6_bb_fetch`.
