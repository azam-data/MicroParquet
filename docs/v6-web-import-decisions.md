# From web: decisions (1 Jan 2027)

The owner asked for a web importer like Power BI's in both apps: give an address, see the page's tables, pick one, import it, update it over time.

## How Power BI does it, and what was taken over
Sources: learn.microsoft.com/power-query/connectors/web/web and …/web-troubleshoot.

- Power BI loads the page, lists the tables in a Navigator with a preview, and keeps the address, so Refresh reads it again. **Same here.**
- Power BI reads pages with a browser inside it (WebView2) or as plain HTML. **Here:** plain first, then the computer's own Edge or Chrome, hidden. No browser is shipped, so the download stays small.
- Power BI always replaces the old rows. **Here** that is the first choice; keeping old rows and keeping a copy of each day are added, because rates pages show only today.
- **Left out:** sign-in pages, "table by examples", a timetable.

## Choices
- **Home only.** The button is a pill beside the other ways in (owner rule, 29 Dec).
- **An ordinary file.** The table is a Parquet file with its recipe beside it (`<Name>.web.json`, own format number 1). The project file format stays 32.
- **An update never half-works.** If the table, its columns or its types no longer fit, nothing is changed and the message says why.
- **Changed values are listed** in `<Name> changes.parquet`.
- **Figures once.** A figure in a cell that spans several rows is taken once; repeated text is filled down. Lines across the whole width (sources, notes) are left out, and the window says so.
- **A column is a number or date only when every cell is.** Dates that can be read two ways are pointed out.
- **Online only on request.** Load, Update, and Refresh of a web table go online. Nothing else does.
- **Security.** No sign-in is sent. A secure page may not pass the app on to an insecure one. 64 MB is the limit. The browser runs with an empty temporary profile that is deleted. A website's refusal is never worked around.
- **Windows** downloads with WinHTTP, so the office proxy and certificates are used.

## Not in the prototype
The v6 prototype has neither the window nor the button. Both follow the window guide and the shared parts (`window_kit`).

## Limits
Paged tables give only the rows shown. Tables inside a `.mpfull` / `.pvfull` project can't be updated there.

## Tried on
A real Windows machine without an office proxy (GitHub's, 1 Jan 2027): the plain download, a redirect, a missing address, and a script-built page through Edge. The office laptop is still to be tried.
