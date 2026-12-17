# S3: values read from a sentence of a PDF (decisions)

Scope: the owner's point 3 of 16 Dec 2026, second half. A value is sometimes printed only in a sentence ("the
foreign exchange reserves of September 2026 were sufficient to pay the import cost of goods and services for 4.8
months"). Its name is typed or taken from the sentence; its period is taken from the sentence or from another line of
the same page (the page heading "Major Economic Indicators: Monthly Update (October 2026)"). Builds on S2 (PR 68). Both
editions.

## How it is used
- In "Mark a table", choose **Values from sentences** (next to "A table"). The page's sentences that hold a number
  are listed where the page picture was.
- Click a sentence. It is shown word by word. "A click on a word marks" sets what a click does:
  - **The value**: the number to read.
  - **The name** / **The period**: the first click marks one word, a click on a later word extends it to there.
  - **A word that changes**: a word that may read differently in the next issue ("eased" or "rose"). Numbers and
    months are treated that way already.
- With no name marked, type the name. With no period marked, click the line of the page that names it: only lines
  with a month and year are offered, each shown with the period it gives ("... (October 2026) -> October 2026").
- **Add this value**. Several values, from any pages, make one recipe; it can sit beside marked tables in the same
  recipe ("+ Add another table"). Import once or save, as with tables.

## What is saved and how a later issue is read
- `PdfTableRecipe::sentences` (`#[serde(default)]`, left out when empty, so old recipes load and save as before). Each
  `SentencePick` holds a pattern of the sentence round the marked words: up to five fixed words before the first mark,
  everything between the marks, and up to two after the last (stopping at a comma). Inside the pattern a word with a
  digit or a month, or one the user marked as changing, matches any one word; other words must read the same (case
  and the punctuation round them ignored).
- Each issue's text is read page by page, line by line, top to bottom and left to right, and the pattern is looked for
  everywhere. It must be found **as many times as when it was picked** (usually once), or the recipe is refused,
  naming the sentence; the pick keeps which of them it was.
- A name or period marked in the sentence is read up to the next fixed word (at most 12 words), so a fixed word must
  follow it; refused when it is picked otherwise.
- A period from another line: the line on the same page that holds the fixed words of the clicked line (its words
  without numbers and months), nearest above the sentence, and on it the first "Month Year", "Day Month Year",
  "Mon-YY" or "Month'YY". Not found: refused, in words.
- Anchor words (how a file is matched to the recipe): the first value's run of fixed words as printed. One anchor,
  because values can be on different pages and a file is matched by one page that holds every anchor; each value is
  then found on its own.
- `period_date` (S2) is filled for these rows too.

## Refused when the value is picked
Not a number; no name typed or marked; no period marked or line clicked; marked parts that share words; a name or
period longer than 12 words; fewer than three fixed words round the marks; a sentence that does not read back from
the same file; a period line with no month on it.

## Not done here
- Marking on the page picture itself (the words of the sentence are clicked in a list, which needs no new hit testing).
- A period from another page (the heading of page 1, say). The period line must be on the value's page.
- A sentence split by a page break, or by text of a chart beside it, is not one sentence.

## Checked
- `tests/s3_pdf_sentences.rs` on Major Economic Indicators: Monthly Update, October 2026 (tests/fixtures/pdf/10.Oct2026.pdf):
  page 33, reserves 4.8 months for "September 2026" (name typed, period in the sentence); page 4, "headline inflation"
  8.27 for "October 2026" (name in the sentence, "eased slightly" may change, period from the page heading). pdftotext
  prints the same sentences. Also: a later issue with other numbers, months and verb reads 4.6 and 8.10 for the new
  months; a missing sentence is refused; picks without a name or period are refused; periods found in lines.
- `src/ui/s3_tests.rs`: the same two values clicked in the app at 1536 x 864 at 125 %, saved, imported into one tab
  (with `period_date` 2026-09-30 and 2026-10-31), and matched and ticked when the file is opened again.
  `S3_WRITE_SHOTS=1` writes light and dark pictures to `target/s3-shots/`.
- Stub proof: without the check on how many times a sentence is found, `s3_a_sentence_found_another_number_of_times_is_refused` fails.
