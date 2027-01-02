# Bangladesh Bank reports (fetch from the website)

## 1. What it does

This is in MicroParquet only.

Reads five published reports from Bangladesh Bank's website, www.bb.org.bd, and keeps each one as a table on your PC. Fetch again next month and the new figures are added to the same table. Figures the bank has revised are replaced, and the old and new values are listed. All figures also go into one master file, and a ready project with pivots, charts, a dashboard and a report is made over it.

## 2. When to use it

- Updating market yields, remittance, reserves, inflation, money and credit or government borrowing for an ALCO pack.
- Building a history of Treasury bill and bond auctions.
- Seeing which published figures the bank has changed since your last fetch.

## 3. Before you start

- The PC needs the internet. The app goes online only when you press "Fetch", or "Refresh all" in a project that uses these tables.
- Choose one folder and keep using it: the tables in it grow with every fetch.

## 4. Columns you need

None: the app makes the tables.

## 5. Step by step

1. On the Home page, choose "BB reports" (Ctrl+K: "bangladesh bank").
2. Under "Reports" leave the ones you want ticked.
3. Under "How far back" choose "Only the newest issue", a number of months, or "Everything (auctions from 2015)".
4. Under "Folder for the tables" choose the folder. It is remembered.
5. Click "Fetch". Progress and Cancel are in the status bar. The newest issues take about half a minute; everything takes about ten minutes.
6. When no other work is open, the project "Bangladesh Bank analysis" opens by itself. Otherwise click "Open" beside it.
7. Read the result of each report. "Open" beside a report shows its table alone.

Change the project as you like and save it. From then on a fetch leaves your project alone and renews only the data in it. To get a fresh one, move or rename yours and fetch again.

## 6. What you get

| File | What is in it |
| --- | --- |
| Bangladesh Bank analysis.mpbi | The ready project: dashboard pages for an overview, the external sector, money and prices, government finance, auctions, banks and markets, and any table you pick; pivots, charts and a report |
| BB master.parquet | Every figure of every report in one table. It grows with each fetch |
| BB latest figures.parquet | 25 key figures: the newest, the one before and a year ago |
| BB headline figures.parquet | The same newest figures in one row, for the cards of the dashboard |
| BB securities auctions.parquet | One row for each Treasury bill or bond auction: bids, amounts, prices, cut-off yield |
| BB remittance.parquet | Workers' remittance by month, by bank and by group of banks |
| BB weekly indicators.parquet | The 19 items of the Weekly Selected Economic Indicators |
| BB major indicators.parquet | All tables of the Major Economic Indicators |
| BB government borrowing.parquet | Net domestic borrowing of the government, and the borrowing by instrument (Annex 1 and 2) |
| BB changed figures.parquet | Figures the bank revised: old value, new value, and both issues |
| BB notes of the last fetch.txt | What was read and what was left out |
| Downloaded reports | The bank's own PDFs |

All but the auctions have one figure in each row: table, indicator, measure, period, value, unit and the issue it came from. "Mark" says if the bank printed it as provisional or revised.

## 7. Check your result

- Compare two or three figures with the PDF in "Downloaded reports".
- Look at "Left out" in the window. A figure that can't be read surely is left out and named; it is never guessed.

## 8. Worked example

On 1 January 2027 the newest issues gave these cut-off yields for the auctions of 28 December 2026.

| Security | Accepted (BDT crore) | Cut-off yield % |
| --- | ---: | ---: |
| 91 days T.Bill | 3,000.00 | 8.9602 |
| 182 days T.Bill | 2,500.00 | 8.9200 |
| 364 days T.Bill | 2,000.00 | 8.8987 |

## 9. Common messages and fixes

| Message | What to do |
| --- | --- |
| "www.bb.org.bd refused the request." | The website's protection said no. Wait some minutes and fetch again. |
| "... is printed twice, as ... and ..., and was left out." | The report gives two values for one period. Look at the PDF and decide. |
| "... are laid out differently and were not fetched." | Older issues of that report can't be read. |
| "... could not be written. Close any other program that has it open" | Close the table in Power BI or Excel and fetch again. |

## 10. Limits and assumptions

- PDF reports are read from these issues on: weekly March 2026, major indicators January 2026 (all its tables from August 2026, fewer before), borrowing July 2025.
- What the Major Economic Indicators show only as a picture, such as the REER and NEER charts, can't be read.
- Bar charts of the ready project show the last 36 months; lines and pivots show all months. Change the filter "Months back" to see more.
- Figures are kept as the bank printed them. Its pages have misprints, mostly in older auctions (an average price of 0, for example), so check an odd figure before using it.
- When the bank changes a report's layout, that table is refused until the app is updated.
- A table that is already open shows its old rows until you press Refresh. Refresh all fetches the reports of the open tables again by itself.
