# The local-model trial

Session 1 of the plan "Making the app usable by AI agents": can a small model that nobody has trained turn a plain request into the app's written commands? It changes nothing in either app. The code is an example behind the feature `model_trial`, which no app build turns on.

**To run it:** open `model_trial.ipynb` in Google Colab with a T4 graphics card and choose Run all. It takes about 1 hour, saves every answer to Google Drive as it goes, and carries on from there if the session ends.

## What it does

- `tables.rs` makes five small tables from formulas. All data is made up.
- `tasks.rs` holds 150 requests and a right answer to each. The first 100 are those of the first run (27 December 2026); the 50 after them were added for the second, so the score on them shows whether the changes help in general. 10 requests are ones the model should ask about, not carry out.
- `forgive.rs` reads commands the way a small model tends to write them (`:` for `=`, a number for its text, one name for a list of one) and writes them as the app wants them. What could mean two things is left for the app to refuse.
- `guard.rs` refuses two mistakes the app itself takes today: a plain average of an interest rate, and a ratio of measures that do not exist.
- `chat.rs` gives the model three tools: look up a command, submit commands, ask the person. An error goes back to the model with the command's guide; it may submit 3 times.
- `world.rs` reads and runs the commands with the app's own reader, page commands and engine.
- `grade.rs` compares what the commands did, not how they are written: the rows, or the settings of the pivot, chart, card or measure. An answer with the right numbers under another name is counted on its own. "Wrong, and the app took it" is the number to watch, as nothing would stop such an answer but the person looking at it.

`model_trial check` proves the trial itself: every right answer runs and is graded right, and none passes for another request.

## Limits

- 150 requests give a rough figure: 135 right means the true share is somewhere around 84% to 94%.
- Dashboards beyond KPI cards, Reports, Slides, Python steps and SQL over several tables are not tried.
- Speed on Colab says nothing about the Mac mini. That is measured on the Mac later.
