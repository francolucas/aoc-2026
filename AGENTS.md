# AGENTS.md — Advent of Code 2026

Instructions for AI coding agents working on this repository in fresh sessions (e.g., starting Day 10+ in a new chat to keep context small and cost flat).

## Core Ground Rules

1. **Zero Web Searches (Strict):** Never use web search (`google_search`) to look up Advent of Code solutions, hints, or discussions. Derive every algorithm and optimization 100% from first principles using only the official puzzle description.
2. **Maximum Runtime Efficiency:** Solutions are written in **zero-dependency Rust** (`edition = "2024"`, `[profile.release]` with `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`). Always aim for asymptotically optimal, cache-friendly, low-allocation algorithms (microsecond to low-millisecond runtimes).
3. **Conceptual Communication Only:** Do **not** walk through code line-by-line or show code snippets in explanations. Explain the algorithmic idea, mathematical reductions, complexity, and performance conceptually, and keep responses concise.
4. **No Transcripts or Secrets in Git:**
   - Never commit conversation logs or transcripts to the repository.
   - Never commit personal puzzle inputs (`inputs/` is in `.gitignore`).
   - Never commit the Advent of Code session cookie.

## Advent of Code Session & Automation

The user has authorized **autonomous fetching and answer submission** on `adventofcode.com`:

- **Session cookie location:** `/home/antigravity/.aoc_session` (stored outside the repo with `0600` permissions via `umask 077`).
- **Important for fresh chats:** Each new conversation runs in a fresh VM, so `/home/antigravity/.aoc_session` will not carry over from previous chats. Check if it exists first; if missing or expired, ask the user once for their `session` cookie (or puzzle input), save it outside the repo at `/home/antigravity/.aoc_session` (`chmod 600`), and never echo it in stdout or git.
- **Endpoints (include a descriptive `User-Agent`, e.g. `-A "github.com/francolucas/aoc-2026"`):**
  - Puzzle description: `GET https://adventofcode.com/2026/day/<D>`
  - Puzzle input (save to `inputs/dayXX.txt`): `GET https://adventofcode.com/2026/day/<D>/input`
  - Submit answer: `POST https://adventofcode.com/2026/day/<D>/answer` with form body `level=<1|2>&answer=<ANSWER>`

## Daily Workflow

When the user asks to solve Day `X` (zero-padded `XX` for filenames):

1. **Record start time** (for `README.md` active solve time tracking).
2. **Fetch Part 1 & Input:** Pull `/2026/day/<X>` and save `/2026/day/<X>/input` to `inputs/dayXX.txt`.
3. **Design & Implement Part 1:**
   - Derive an optimal Rust solution in `src/bin/dayXX.rs`.
   - Accept an optional input file path as CLI argument 1 (falling back to `stdin`), measure solve time with `std::time::Instant`, and print answers cleanly.
   - Add unit tests covering **all official examples** (plus edge cases).
   - Run `cargo test --release --bin dayXX` and execute on `inputs/dayXX.txt`.
   - Independently cross-check the puzzle-input answer (e.g., via a quick brute-force/reference Python check when feasible) before submitting.
4. **Submit Part 1 & Fetch Part 2:**
   - Submit `level=1` to `adventofcode.com` and confirm the gold star.
   - Re-fetch `/2026/day/<X>` to read Part 2.
5. **Design, Implement & Verify Part 2:**
   - Extend `src/bin/dayXX.rs` so a single `solve(&input)` computes **both Part 1 and Part 2** together and prints:
     ```text
     Part 1: <ans1>
     Part 2: <ans2>
     Total time: <elapsed>
     ```
   - Add Part 2 official example tests, verify `cargo test --release --bin dayXX` passes with **zero compiler warnings**, and cross-check the real-input Part 2 answer independently.
   - Submit `level=2` and confirm Day `X` is complete.
6. **Benchmark, Update `README.md`, Commit & Push:**
   - Run `./target/release/dayXX inputs/dayXX.txt` directly to measure the combined release runtime cleanly.
   - Update `README.md` with the new day's metrics and updated totals (see below).
   - Verify `git status` only contains `src/bin/dayXX.rs` and `README.md`.
   - Commit directly to `main` with message `"Day X: <Puzzle Title> (Parts 1 & 2) + update README"` and push to `origin main`.
   - Reply to the user with a concise conceptual summary of Parts 1 & 2, answers, runtime, active time, and estimated cost.

## Updating `README.md`

Append a row for the completed day to the table in `README.md`, recalculate the **Total** row so every column sums accurately, and refresh **Key Takeaways** as appropriate:

- **Active Solve Time:** Wall-clock time from starting the day (fetching the problem) until Part 2 is verified and submitted, excluding any idle waiting time between user messages (includes Rust release LTO compile time).
- **Solution Runtime (P1 + P2):** Combined runtime reported by `./target/release/dayXX inputs/dayXX.txt`.
- **Steps / Tools:**
  - `Steps`: exact count of LLM inference passes for that day (from problem fetch through Part 2 submission).
  - `Tools`: exact count of tool calls executed for that day.
- **Est. Cost:** Estimated from steps, session prefix size (note: fresh single-day sessions have a much smaller cached prefix than multi-day sessions!), new input volume, and output + thinking token volume using the official paid-tier pricing listed in `README.md` (**Gemini 4 Neon — High thinking**: `$3.00 / 1M` uncached input, `$0.15 / 1M` implicit context caching, `$15.00 / 1M` output including thinking tokens). If the user switches models or thinking settings, note the change in `README.md`.

## Repository Layout

```text
Cargo.toml          # Zero-dependency Rust crate (edition 2024, LTO release profile)
Cargo.lock
AGENTS.md           # Agent workflow and conventions (this file)
README.md           # Approach overview and per-day time, cost, and performance table
src/bin/dayXX.rs    # Self-contained solution + unit tests for Day XX (Parts 1 & 2)
inputs/dayXX.txt    # Gitignored personal puzzle inputs (never committed)
```
