# Local-model trial: decisions (26 Dec 2026)

Session 1 of the local-model plan. No change to either app. How it works and how to run it: `tools/model_trial/README.md`.

- **On Google Colab, not the Mac mini.** The owner is away from the Mac until about 3 January. The free T4 card can run all three models. Speed and memory on the Mac are left for later.
- **The grader is Rust, built from the app's library,** so the app's own reader, page commands and engine judge every answer. It is an example behind the feature `model_trial`; no app build, test run or release includes it.
- **Results are compared, not wording.** Any commands that give the same rows, or the same pivot, chart, card or measure, are right. A setting that only changes the look is not held against the model.
- **The model gets what the finished feature would give it:** a one-line list of commands, a look-up, and the app's errors with the guide of the command it tried. Three tries, then it stops.
- **A little randomness (0.6), with a fixed seed.** With none, Qwen3.5-4B repeated itself without end on the first request.
- **Fixed versions:** llama.cpp 9923 and exact model files, checked by SHA-256.
- **Models:** Qwen3.5-4B, MiniCPM5-2B and Qwen3.5-9B, all 4-bit (Q4_K_M).
