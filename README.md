# Advent of Code 2026

High-performance, zero-dependency **Rust** solutions for [Advent of Code 2026](https://adventofcode.com/2026).

## Approach

These solutions are built collaboratively with **Antigravity**, powered by **Gemini 4 Neon** with **High thinking** enabled (silent chain-of-thought reasoning). Rather than walking through boilerplate code, our workflow focuses on conceptual algorithm design and raw runtime performance: for each puzzle, the model derives an asymptotically optimal, cache- and hardware-friendly approach (such as telescoping identities, bit-parallel bitboards, or Manhattan coordinate transforms), implements it in zero-dependency Rust (`edition = "2024"`, `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`), verifies it against every official example plus an independent reference script, and submits once confirmed. On Days 1–3, puzzle inputs and Part 2 prompts were supplied manually; starting on Day 4, inputs and answer submissions were automated directly using an Advent of Code session cookie (stored outside the repository; personal inputs in `inputs/` are gitignored).

## Time, Cost, and Performance Analysis

- **Active Solve Time:** Exact wall-clock time spent analyzing, implementing, compiling, testing, and verifying both parts of each day (starting once the problem is fetched, discarding all waiting time between user turns). Includes Rust release LTO compilation time (~10–12 s per build).
- **Solution Runtime:** Combined execution time for **both Part 1 and Part 2** on the actual puzzle input, measured on the final `--release` binary.
- **Model & Pricing Used for Cost Estimates:** **Gemini 4 Neon (High thinking)** paid-tier rates:
  - Input: **$3.00 / 1M tokens**
  - Implicit context caching: **$0.15 / 1M tokens** (95% discount on repeated conversation prefix)
  - Output (including thinking tokens): **$15.00 / 1M tokens**
- **Activity & Est. Cost:** Exact LLM inference steps and tool calls from fetching the problem through verified solution. Because exact per-turn token counters are not exposed inside the sandbox, dollar figures are estimates derived from each day's step count, growing cached conversation prefix, new input volume, and output + thinking token volume.

| Day | Puzzle | Core Technique | Active Solve Time | Solution Runtime (P1 + P2) | Steps / Tools | Est. Cost* |
| :-: | :--- | :--- | --: | --: | :-: | --: |
| 01 | Dusty Shed | Single-pass byte parsing, L1 direct-indexed frequency table + `FxHashMap` fallback, linear top-3/bottom-3 scan | 3m 34s | 18.7 µs | 11 / 8 | ~$0.20 |
| 02 | Fulminating Farmland | Telescoping cycle-wrap identity (P1) + closed-form greedy wrap formula with 6-bit mask (P2), `O(N)` time / `O(1)` space | 3m 02s | 1.8 µs | 9 / 6 | ~$0.19 |
| 03 | Foggy Forest | Adaptive solver: row × column 64-bit bitboard intersection for sparse grids, shifted bitboard planes + `POPCNT` for dense grids | 9m 03s† | 1.56 ms | 12 / 9 | ~$0.39 |
| 04 | Perilous Pier | Per-color 64-bit bitmask conflict sieve with memoized distance cache (single-word & multi-word paths) | 4m 18s | 709 µs | 14 / 11 | ~$0.37 |
| 05 | Rhythmic Factory | Allocation-free integer button ops + single level-tracked BFS over 10,000 states using a 1.25 KB stack bitset | 2m 35s | 719 µs | 8 / 8 | ~$0.27 |
| 06 | Obscured Airfield | Two-corner Manhattan BFS coordinate reconstruction + `D4` symmetry anchor matching | 3m 15s | 312 µs | 10 / 10 | ~$0.32 |
| 07 | Lava Flows | Weighted Union-Find (`PotentialDsu`) offset contraction + dynamic Markowitz sparse Gaussian elimination mod `2^61 - 1` | 6m 20s | 1.41 ms | 17 / 17 | ~$0.56 |
| **Total** | **Days 1–7 (14 ★)** | | **32m 07s** | **4.73 ms** | **81 / 69** | **~$2.30** |

*\*Cost figures are estimates computed from the official Gemini 4 Neon paid-tier pricing above (exact token telemetry is not exposed inside the sandbox).*  
*†Includes an extra ~2m 20s optimization pass that reduced Day 3's combined runtime from 3.27 ms down to 1.35–1.56 ms (~2.4× speedup).*

### Key Takeaways

- **Blazing total runtime:** All 7 days (14 puzzles) execute in **4.73 ms combined**, with five of the seven days running in under **1 millisecond**.
- **Cost breakdown:** Roughly **~\$0.33/day** (**~\$0.16/star**) across Days 1–7. Thanks to the 95% implicit caching discount (\$0.15/1M), **output + thinking tokens (\$15.00/1M)** remain the main cost driver, though prefix caching starts growing noticeably by Day 7 inside a single long session.
- **Autonomous speed:** Fully autonomous days without extra debugging/optimization passes (Days 5–6) completed in **2m 35s–3m 15s** of active time (including ~20 s of Rust LTO compilation); Day 7's coupled underdetermined linear system took **6m 20s** end-to-end.

## Running Solutions

```bash
# Run unit tests (official examples + edge cases)
cargo test --release

# Run a specific day against an input file
cargo run --release --bin day01 -- path/to/input.txt
```
