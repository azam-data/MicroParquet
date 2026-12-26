# The local-model trial

Session 1 of the plan "Making the app usable by AI agents": can a small model that nobody has trained turn a plain request into the app's written commands? It changes nothing in either app. The code is an example behind the feature `model_trial`, which no app build turns on.

**To run it:** open `model_trial.ipynb` in Google Colab with a T4 graphics card and choose Run all. It takes about 1 to 2 hours, saves every answer to Google Drive as it goes, and carries on from there if the session ends.

## What it does

- `tables.rs` makes five small tables from formulas. All data is made up.
- `tasks.rs` holds 100 requests and a right answer to each: 63 about rows and columns, 31 about the Model, Measures, Pivots, Visuals and KPIs, and 6 the model should not carry out but ask about.
- `chat.rs` gives the model three tools: look up a command, submit commands, ask the person. An error goes back to the model with the command's guide; it may submit 3 times.
- `world.rs` reads and runs the commands with the app's own reader, page commands and engine.
- `grade.rs` compares what the commands did, not how they are written: the rows, or the settings of the pivot, chart, card or measure. "Wrong, and the app took it" is the number to watch, as nothing would stop such an answer but the person looking at it.

`model_trial check <folder>` proves the trial itself: every right answer runs and is graded right, and none passes for another request.

## Limits

- 100 requests give a rough figure: 90 right out of 100 means the true share is somewhere around 83% to 95%.
- Dashboards beyond KPI cards, Reports, Slides, Python steps and SQL over several tables are not tried.
- Speed on Colab says nothing about the Mac mini. That is measured on the Mac later.
