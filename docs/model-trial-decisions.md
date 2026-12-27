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
