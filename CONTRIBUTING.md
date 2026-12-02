# Contributing to Pivotry & MicroParquet

Thank you for your interest in contributing. Both **Pivotry** (the general BI edition) and **MicroParquet** (the banking edition) are built from this single repository.

## Core project rules

1. **Nothing leaves the machine.** Never add network calls, telemetry, remote font/script loading, or cloud dependencies. All exports (HTML, PDF, PPTX, Excel) must work 100% offline.
2. **Fail loudly.** Unreadable numbers, ambiguous dates, duplicate lookup keys, and invalid formulas must report an explicit error or warning—never silently coerce to zero.
3. **Both editions must stay green.** Every change to shared code must pass tests for both MicroParquet (default `banking` feature) and Pivotry (`--no-default-features`).

## Developer Certificate of Origin (DCO)

We use the [Developer Certificate of Origin 1.1](https://developercertificate.org/) instead of a CLA. By adding a `Signed-off-by` line to every commit (`git commit -s`), you certify that you have the right to submit the contribution under the project's MIT licence:

```text
Signed-off-by: Your Name <you@example.com>
```

## Local verification before opening a pull request

Run one `cargo` command at a time:

```bash
# 1. MicroParquet (default features)
cargo test --lib --test review --test phase3

# 2. Pivotry (general BI edition, no banking feature)
cargo test --no-default-features --lib --test phase3

# 3. Release binary guard check
cargo check --release --no-default-features --bin pivotry

# 4. Clippy
cargo clippy --all-features
```

## Data and privacy in tests

Use only synthetic sample data in tests and documentation—never commit real customer, company, or bank data.

## Code of conduct

Participation is governed by [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).
