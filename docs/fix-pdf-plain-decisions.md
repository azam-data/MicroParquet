# Fix: imported PDF tables showed every value as "0.00 Cr"

- Cause: a PDF import opened as a plain tab with no column formats, so each number column used the global Crore scale (value / 10,000,000). The figures are already in the publication's own unit (USD million).
- Fix: tabs opened by the PDF wizard (tidy rows, marked table, layout inspect) get a plain format (commas, 2 decimals) on their number columns: `open_in_memory_df_plain`.
- Not done: reading the unit from the PDF to label the tab; other non-BDT imports keep the global scale.
- Test: `a_pdf_table_shows_its_numbers_plain_not_in_the_global_crore_scale` (fails without the fix).
