# The local-model trial

Part of the plan "Making the app usable by AI agents": can a small model turn a plain request into the app's written commands? It changes nothing in either app. The code is an example behind the feature `model_trial`, which no app build turns on.

**To run it:** open a notebook in Google Colab with a T4 graphics card and choose Run all. Both save to Google Drive as they go, and carry on from there if the session ends.

- `train_4b.ipynb` trains Qwen3.5-4B, writes it out as one file and tests it (3 to 4 hours).
- `train_2b_2_kaggle.ipynb` trains Qwen3.5-2B on Kaggle, round 2 (about 8 hours, in one saved run; nothing from round 1 is needed).
- `train_4b_2_kaggle.ipynb` trains Qwen3.5-4B on Kaggle, round 2 (about 10 hours, in one saved run).
- `model_trial.ipynb` tests untrained models (about 1 hour). It is pinned to the version of 27 December 2026, before the unseen requests.

## What it does

- `tables.rs` makes the small tables of the requests from formulas. All data is made up.
- `tasks.rs` holds 150 requests and a right answer to each. The first 100 are those of the first run (27 December 2026); the 50 after them were added for the second, so the score on them shows whether the changes help in general. 10 requests are ones the model should ask about, not carry out.
- `unseen.rs` holds 100 more, on five other tables. **Nothing is ever tuned to them:** don't write a training example, a rule or a change to the app from what a model gets wrong there. If one has to be used that way, move it out and write a new one.
- `forgive.rs` reads commands the way a small model tends to write them (`:` for `=`, a number for its text, one name for a list of one) and writes them as the app wants them. What could mean two things is left for the app to refuse.
- `guard.rs` refuses mistakes the app itself takes today: a plain average of an interest rate, a ratio of measures that do not exist and, in the `checked` way of running, a filter on a value the column does not have and interest from a percent rate not divided by 100.
- `chat.rs` gives the model three tools: look up a command, submit commands, ask the person. An error goes back to the model with the command's guide; it may submit 3 times.
- `world.rs` reads and runs the commands with the app's own reader, page commands and engine.
- `grade.rs` compares what the commands did, not how they are written: the rows, or the settings of the pivot, chart, card or measure. An answer with the right numbers under another name is counted on its own. "Wrong, and the app took it" is the number to watch, as nothing would stop such an answer but the person looking at it.
- `lessons.rs` turns the made-up requests of `training/make.py` into training conversations. The app runs every answer first. One that fails, does nothing, disagrees with its second way of doing the same, or is a request of the trial is dropped (`dropped.txt` says why).
- `training/` makes the requests (`say.py` the wording, `tables.py` and `pool.py` 420 made-up projects, `steps.py` and `pages.py` the kinds of request, `make.py` all together) and trains the model (`train.py`).

`model_trial check` proves the trial itself: every right answer runs and is graded right, and none passes for another request.

## Limits

- 100 unseen requests give a rough figure: 90 right means the true share is somewhere around 83% to 94%.
- The requests and the training examples were written by the same author (Claude). Real people word things in more ways, so the first real use will show new misses.
- Dashboards beyond KPI cards, Reports, Slides, Python steps and SQL over several tables are not tried.
- Speed on Colab says nothing about the Mac mini. That is measured on the Mac later.
