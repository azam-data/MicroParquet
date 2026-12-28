# Local-model trial: decisions (26 Dec 2026)

Session 1 of the local-model plan. No change to either app. How it works and how to run it: `tools/model_trial/README.md`.

- **On Google Colab, not the Mac mini.** The owner is away from the Mac until about 3 January. The free T4 card can run all three models. Speed and memory on the Mac are left for later.
- **The grader is Rust, built from the app's library,** so the app's own reader, page commands and engine judge every answer. It is an example behind the feature `model_trial`; no app build, test run or release includes it.
- **Results are compared, not wording.** Any commands that give the same rows, or the same pivot, chart, card or measure, are right. A setting that only changes the look is not held against the model.
- **The model gets what the finished feature would give it:** a one-line list of commands, a look-up, and the app's errors with the guide of the command it tried. Three tries, then it stops.
- **A little randomness (0.6), with a fixed seed.** With none, Qwen3.5-4B repeated itself without end on the first request.
- **Fixed versions:** llama.cpp 9923 and exact model files, checked by SHA-256.
- **Models:** Qwen3.5-4B, MiniCPM5-2B and Qwen3.5-9B, all 4-bit (Q4_K_M).

## First run (27 Dec 2026, Colab T4)

Right out of 100: Qwen3.5-9B 71, Qwen3.5-4B 64, MiniCPM5-2B 45. Wrong but taken by the app: 25, 26 and 35. The owner chose to improve the app's side and run again before any training.

## Second run

- **MiniCPM5-2B is left out:** too far behind.
- **The commands are read more kindly** (`forgive.rs`), only where they can mean one thing.
- **A plain average of an interest rate is refused** (`guard.rs`), as the owner's rule asks. The app itself still takes it in commands: to decide when the feature is built.
- **The instructions are longer:** when to ask, how to leave rows out, which command makes a named total, and ten short examples on a table that is not in the trial.
- **Right numbers under another name are counted apart,** neither right nor wrong.
- **50 new requests**, scored apart from the old 100. The kinder reader and the instructions were written from the misses in the old 100, so only the new 50 show what a new request would get.
- **Three corrections to the trial:** the answer to request 52 used a HAVING filter that the app's SQL got wrong; Amount_Text in the Import table was read as a number, so there was nothing to turn into one; a pivot with nothing across the top is no longer marked wrong for its right-hand total setting.

## Training, round 1

The second run gave 73% for both the 4B and the 9B. The owner chose to train the 4B, in rounds, until it is dependable.

- **"Dependable" is taken as** about 90% right on requests the model has never seen, and no more than about 3% wrong but taken by the app. This line is a proposal, not the owner's.
- **100 new test requests on other tables** (`unseen.rs`) judge every round. They are never trained on, and nothing is tuned to them. The untrained 4B answers the same 100 for comparison.
- **The examples are made by code, not by another model:** 6,000 requests on 96 made-up projects, with the kinds of request and faults seen in runs 1 and 2 (totals as a table, rates weighted by balance, asking when a fact is missing). The app runs every answer before it is used; about 1% are dropped. For about 640 a second way of doing the same must give the same rows; the others rest on the template being right.
- **One way of working is taught:** look up all the commands at once, submit, stop. About 1 in 18 examples shows a mistake and the app's error, so that the model learns to correct itself. The mistake itself is not taught.
- **Shorter instructions for the trained model.** The examples carry the rest, and each request is read faster. The untrained model keeps the long ones.
- **LoRA (rank 16) with plain transformers and peft, own loop.** It could be tried here without a graphics card; Unsloth could not. The model's own weights stay in fp16, as the T4 has no bf16: over two examples the 4B's largest value was 122, far from fp16's limit of 65,504. If the card still gives broken numbers the script says so and uses bf16.
- **Trained by the clock:** the script measures its speed and takes as many examples as fit in 2.5 hours, since a free session ends after about 4 hours 20 minutes.
- **The finished file is made like the untrained one** (Q4_K_M, with the same published table of which weights matter), so the two compare fairly.
- **Tried here before it was handed over:** the whole notebook ran on Qwen3.5-0.8B without a graphics card, with a stop and a restart. The real 4B was exported here untrained and matched the published file weight for weight (0.9999). Not tried: the T4 itself, its speed and its memory (worked out as about 11 of 15 GB).
- **Two faults found that way:** the training text listed the tools in another order than llama-server does, and a newer file writer made files that llama.cpp 9923 can't open. The writer is now one of the same time (llama-cpp-python 0.3.34).

## Training the 2B

The owner asked whether a smaller Qwen3.5-2B can do the same job, and runs it on Kaggle.

**Round 1 (28 Dec 2026, Kaggle T4):** the 4B's examples and tests. Unseen 75 of 100 right and 15 wrong but taken by the app; earlier 137 of 150. Below the line.

**What went wrong,** read from the misses in the earlier 150 and the scores by kind of request: mostly the right command on the wrong column (closed accounts looked for in Segment, term deposits in Side), and longer requests with a part left out or changed. The model was shown only the first four rows, so it often could not know which column holds a value: "CLS" is in none of them. The made-up examples taught the same guess.

**Round 2:**

- **The model is told what the columns hold:** the values of a text column with up to 14 different ones, and the first and last day of a date column. The finished feature should do the same. The way without it stays for models trained before (`short`).
- **More different examples, not more of the same.** 420 projects in place of 96, most of them put together from a pool of about 100 columns (`pool.py`) in a shuffled order. More long requests (28% in place of 13%), said in more ways, such as "for the closed ones only, ...". More requests to ask about, among them a figure for which one of the two columns is missing.
- **A filter value the column does not have can be refused** (`guard.rs`), with the column that does have it. About 7% of the examples show such an error or a wrong name, and the way out.
- **Trained from the original model, not from round 1:** nothing of round 1 has to be found and added, and what it learned by heart does not come along. It takes about 7 hours of training in place of 2.5, well within Kaggle's 12 for one run.
- **Tested three ways:** as in round 1; with less chance in its words (temperature 0.1); and with the refusal of unknown filter values as well. Which way to use is chosen on the earlier 150, not on the unseen 100.
- **The unseen 100 stay unseen.** Their report was opened once, and four of their misses were read by accident. No example or rule was made from them, and the new columns were checked against the names in their tables.

## Round 2 of the 4B

**Round 1 (29 Dec 2026, Colab T4):** unseen 90 of 100 right and 5 wrong but taken by the app; earlier 140 of 150 and 6. It reaches 90% right but not the 3% line for wrong answers.

- **The examples of the 2B's round 2, with more of what the earlier 150 showed to be too rare:** interest from a rate in percent, also as a total by group (a rate not divided by 100 makes interest 100 times too big; about 1 in 140 examples had it, now about 1 in 40), the banking commands (twice as many, with a column that says asset or liability), name cleaning, and names that read like part of the request ("ACT only").
- **Interest without the division by 100 is refused** in the `checked` way of running (`guard.rs`), as a balance times a rate held in percent.
- **On Kaggle, from the original model:** 8 hours of training is about 4,400 examples, against 1,560 in round 1, and fits one run of 12 hours. Going on from round 1 would mean bringing files over from the owner's Google Drive, and that model learned from instructions without the columns' values.
- **To be run only if round 2 of the 2B shows that the new examples help.**
