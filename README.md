# Advent of Code 2026

High-performance, zero-dependency **Rust** solutions for [Advent of Code 2026](https://adventofcode.com/2026).

## Approach

These solutions are built collaboratively with **Antigravity**, powered by **Gemini 4 Neon** with **High thinking** enabled (silent chain-of-thought reasoning) and guided by [`AGENTS.md`](AGENTS.md). Each day is solved in its own fresh chat session with zero web searches — every algorithm is derived from first principles directly from the official puzzle description. Rather than walking through boilerplate code, the workflow focuses on conceptual algorithm design and raw runtime performance: for each puzzle, the model derives an asymptotically optimal, cache- and hardware-friendly approach (such as telescoping identities, bit-parallel bitboards, or Manhattan coordinate transforms), implements it in zero-dependency Rust (`edition = "2024"`, `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`), verifies it against every official example plus an independent reference script, and handles input fetching and answer submission automatically using an Advent of Code session cookie (stored outside the repository; personal inputs in `inputs/` are gitignored).

## Time, Cost, and Performance Analysis

- **Active Solve Time:** Exact wall-clock time spent analyzing, implementing, compiling, testing, and verifying both parts of each day (starting once the problem is fetched, discarding all waiting time between user turns). Includes Rust release LTO compilation time (~10–12 s per build).
- **Solution Runtime:** Combined execution time for **both Part 1 and Part 2** on the actual puzzle input, measured on the final `--release` binary.
- **Model & Pricing Used for Cost Estimates:** **Gemini 4 Neon (High thinking)** paid-tier rates:
  - Input: **$3.00 / 1M tokens**
  - Implicit context caching: **$0.15 / 1M tokens** (95% discount on repeated conversation prefix)
  - Output (including thinking tokens): **$15.00 / 1M tokens**
- **Steps / Tools:**
  - **Steps** = exact number of LLM inference passes (each user message or tool result triggers a new thinking/generation pass that re-reads the cached conversation prefix + new context, which drives cached-input cost).
  - **Tools** = exact number of tool invocations executed from fetching the problem through verified solution (reading puzzle pages/inputs, writing or editing Rust files, running `cargo test`/verification scripts, and submitting answers). Steps and tools differ when a single step issues multiple parallel tool calls or replies directly without calling a tool.
- **Est. Cost:** Because exact per-turn token counters are not exposed inside the sandbox, dollar figures are estimates derived from each day's step count, fresh-session cached prefix (~9k base + that day's context), new input volume, and output + thinking token volume.

| Day | Puzzle | Core Technique | Active Solve Time | Solution Runtime (P1 + P2) | Steps / Tools | Est. Cost* |
| :-: | :--- | :--- | --: | --: | :-: | --: |
| 01 | Dusty Shed | Single-pass byte parsing, L1 direct-indexed frequency table + `FxHashMap` fallback, linear top-3/bottom-3 scan | 3m 34s | 18.7 µs | 11 / 8 | ~$0.22 |
| 02 | Fulminating Farmland | Telescoping cycle-wrap identity (P1) + closed-form greedy wrap formula with 6-bit mask (P2), `O(N)` time / `O(1)` space | 3m 02s | 1.8 µs | 9 / 6 | ~$0.20 |
| 03 | Foggy Forest | Adaptive solver: row × column 64-bit bitboard intersection for sparse grids, shifted bitboard planes + `POPCNT` for dense grids | 9m 03s† | 1.56 ms | 12 / 9 | ~$0.38 |
| 04 | Perilous Pier | Per-color 64-bit bitmask conflict sieve with memoized distance cache (single-word & multi-word paths) | 4m 18s | 709 µs | 14 / 11 | ~$0.32 |
| 05 | Rhythmic Factory | Allocation-free integer button ops + single level-tracked BFS over 10,000 states using a 1.25 KB stack bitset | 2m 35s | 719 µs | 8 / 8 | ~$0.23 |
| 06 | Obscured Airfield | Two-corner Manhattan BFS coordinate reconstruction + `D4` symmetry anchor matching | 3m 15s | 312 µs | 10 / 10 | ~$0.25 |
| 07 | Lava Flows | Weighted Union-Find (`PotentialDsu`) offset contraction + dynamic Markowitz sparse Gaussian elimination mod `2^61 - 1` | 6m 20s | 1.41 ms | 17 / 17 | ~$0.39 |
| 08 | Word Pass | Exact `O(length · log log pos)` backward square-root recurrence using `u128::isqrt`, `O(1)` memory (handles position `10^14` directly) | 2m 45s | 6.9 µs | 7 / 7 | ~$0.15 |
| 09 | Peaceful Parlor | Sentinel-bordered `O(H · W)` event-driven degree-2 bitmask propagation (P1) + `O(1)` open-chain endpoint no-subloop propagation (P2), zero backtracking | 4m 46s | 2.52 ms | 13 / 13 | ~$0.29 |
| 10 | Icy Expanse | Single-pass goal-rooted tree BFS (P1) + Dial's bucketed A* with exact pairwise PDB, branchless flat-arena lazy Tree-SCS heuristic, and open-addressed `StateMap` (P2) | 8m 15s‡ | 5.35 ms | 18 / 22 | ~$0.42 |
| 11 | Sprawling Warehouse | Single-pass byte-parsed interpreter (P1) + non-branching `O(N²)` backward prefix-count recurrence with per-step `Δ` constants and `O(1)` bounding-box / full-density short-circuits (P2) | 5m 25s | 43.9 µs | 14 / 17 | ~$0.30 |
| 12 | Unfathomable Workshop | Boundary-port midpoint induction + super-node acyclicity contraction into sparse linear-rule DP with Dijkstra fallback (P1) + 24★ finale (P2) | 5m 44s | 1.57 ms | 21 / 25 | ~$0.35 |
| **Total** | **Days 1–12 (24 ★)** | | **59m 02s** | **14.22 ms** | **154 / 153** | **~$3.50** |

*\*Cost figures are estimates computed from the official Gemini 4 Neon paid-tier pricing above (exact token telemetry is not exposed inside the sandbox).*  
*†Includes an extra ~2m 20s optimization pass that reduced Day 3's combined runtime from 3.27 ms down to 1.35–1.56 ms (~2.4× speedup).*  
*‡Includes an extra ~2m 53s optimization pass (branchless lazy Tree-SCS flat arena, `StateMap` g-scores, and single-pass parsing) that reduced Day 10's combined runtime from 10.85 ms down to 5.22–5.35 ms (~2× speedup).*

### Key Takeaways

- **Blazing total runtime:** All 12 days (24 ★) execute in **14.22 ms combined**, with seven of the twelve days running in under **1 millisecond**.
- **Cost breakdown:** Roughly **~\$0.29/day** (**~\$0.15/star**) across all 12 days (**~\$3.50 total**). Keeping each day in a fresh chat session keeps cached input tiny (~10% of spend), with **output + thinking tokens (\$15.00/1M)** accounting for ~65% of total cost.
- **Solve speed:** Complete Advent of Code 2026 solved in **59m 02s** of total active time (~4m 55s/day average, including ~20–24 s of Rust LTO compilation per day), with most days finishing in **2m 35s–5m 44s**.

## Running Solutions

```bash
# Run unit tests (official examples + edge cases)
cargo test --release

# Run a specific day against an input file
cargo run --release --bin day01 -- path/to/input.txt
```
