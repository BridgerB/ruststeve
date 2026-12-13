---
title: CI and the probe on the runners
description: How code runs on GitHub Actions (the ci workflow's parallel jobs, the cache rule, the env choices and why, the probe for one-off questions, the core-crate boundary check) and the Rust-on-Actions practice behind it.
type: how-to
tags: [ci, runners, github-actions, probe, caching]
aliases: [ci.yml, probe.yml, how to run code, rust-cache, nextest, workflow_dispatch, deps-boundary, xtask]
status: verified
lastUpdated: 2026-12-13
verifiedAgainst: ruststeve@4f7e3f87
sourceRefs:
  - "ruststeve:.github/workflows/ci.yml## Incremental compilation only adds overhead and cache churn on a fresh runner."
  - "ruststeve:.github/workflows/ci.yml## Only main writes the cache; branches and PRs restore it."
  - "ruststeve:.github/workflows/ci.yml#- run: cargo nextest run --locked --no-tests=pass --no-fail-fast"
  - "ruststeve:.github/workflows/ci.yml#- run: cargo run -q --locked -p brain-check -- --strict"
  - "ruststeve:.github/workflows/probe.yml## workflow_dispatch needs this file on the default branch (main); --ref picks the code to run."
  - "ruststeve:crates/xtask/src/main.rs#\"data\", \"protocol\", \"world\", \"physics\", \"memory\", \"plan\", \"sim\","
  - "ruststeve:crates/bot/tests/cases.rs#fn shards(dirs: &[PathBuf], costs: &BTreeMap<String, f64>, n: usize) -> Vec<usize> {"
  - "ruststeve:rust-toolchain.toml#channel = \"1.96.0\""
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[runners-not-the-mac]]"
  - "[[workspace-crates]]"
  - "[[relay]]"
---

# CI and the probe on the runners

The Mac never runs code ([[runners-not-the-mac]]). Two workflows are how it runs: `ci` on every push and PR, and `probe` for any one-off question.

## Key files
- `.github/workflows/ci.yml`, `.github/workflows/probe.yml`; the race is `race.yml` ([[race-and-results]]); ci.yml's `worlds` job walks the bot through 1,000 generated worlds against the server model, in release ([[server-model]]); its `walk` job runs issue 09's landing measure and the CPU budget ([[planner]])
- `rust-toolchain.toml`: the one pinned toolchain (1.96.0, rustfmt, clippy); `rustup show` on the runner installs it, so no toolchain action is needed.
- `crates/xtask`: repository automation: `deps-boundary` (CI), `commit-msg` (the git hook), `server` (a local vanilla server, [[connection]]).

## How it works
- **Triggers**: `ci` runs on pushes to `main` and `issue-*` branches, on PRs into `main`, and by hand. A newer push to the same ref cancels the older run (`concurrency`). A PR's run from an `issue-*` branch skips every job (Dec 9): the push run on the same head sha already runs them, and those pairs were a third of all ci.yml runs while the queue never emptied; READY lines and the merger read the push run. A PR from any other branch runs in full.
- **Jobs, in parallel**: `lint` (one runner, one checkout, four steps that each run even if an earlier one failed: `cargo fmt --all --check`, clippy `--workspace --all-targets --locked -- -D warnings`, `brain-check --strict` with the sibling repositories fetched at their pins from `brain/sources` and full history for `ruststeve-v1`, and `xtask deps-boundary`), `test` (`cargo nextest run --locked --no-tests=pass`, `plan` in one job and the rest of the workspace in the other, without the exact-cases binary), `cases` (the exact cases under `cases/`, `crates/bot/tests/cases.rs`, in two parallel shards by `CASE_SHARD=k/2`, a shard's cases a thread each; the split comes from each case's CPU seconds in `cases/costs.toml` (its time alone): a shard's run is modelled as its cases sharing the runner's 4 cores evenly, and the cases go longest first to the shard whose run grows least, then moves and swaps while the slowest shard gets shorter. On Dec 13 the index-modulo split ran 272 s against 120; balancing summed seconds still left 395-nether-entry-b13 (177 CPU s) at the tail of a full shard, 232 s against 166), `worlds`, `walk`, and `ci-ok`, one stable check that fails if any job did. (Folded from seven jobs on Dec 9: each job paid its own checkout, cache restore and compile.)
- **Shards** (Dec 12, 2026, for a run under 20 minutes): `test` is two jobs split by package (Dec 13: `plan`, which owns 105 of the 237 test binaries, and the rest; a `--partition` split made both jobs build every binary, 587 s of the 14-minute job on main CI 49094542128) at opt-level 1 with debug assertions kept (the one unoptimized job took 34 minutes on a loaded fleet; at opt-level 1 the whole suite ran in 378 s on one runner, probe 49055521579), and leaves the bot's `worlds` binary to the worlds job, `cases` is two shards whose cases run side by side on threads (shard 0's two cases took 31 minutes one after the other; a shard now takes as long as its slowest case, and they run in a release build, like worlds and walk: unoptimized, 14 cases took the two shards 28 and 33 minutes; in release a shard runs in about 3 minutes after a 6-minute build, with the same outcomes at the same ticks (probe 49033737408); the timeout is 30 minutes), and `walk` is two halves (the walk and kit measures, the stone measure: 23 minutes as one job) that start after `lint`. A run holds at most 7 runners at once (lint, two test, two cases, worlds, then the walk halves in lint's place), so it fits beside a race. A change that touches only `brain/`, `docs/`, `site/` or a root `*.md` runs `lint` alone (the `changes` job decides).
- **Cache**: `sccache` with the GitHub Actions backend (`RUSTC_WRAPPER=sccache`) caches every compiled crate, workspace crates included, across jobs and runs; `Swatinem/rust-cache@v2` keeps only the cargo registry (`cache-targets: false`). Only `main` writes either (`SCCACHE_GHA_RW_MODE=READ_ONLY` elsewhere, `save-if` main), so a branch never evicts `main`'s warm cache; race.yml saves its cache from main only too (Dec 9: 83 per-branch race caches held 8 GB of the 10 GB quota and evicted the useful ones).
- **Environment**: `CARGO_INCREMENTAL=0` (incremental compilation only adds overhead and cache churn on a fresh runner), `CARGO_PROFILE_DEV_DEBUG=0` and `CARGO_PROFILE_TEST_DEBUG=0` (smaller `target/`, smaller cache). `-D warnings` is passed to clippy only, never through `RUSTFLAGS`, which would change every cache key.
- **nextest** is installed as a prebuilt binary by `taiki-e/install-action@v2`; it runs tests in parallel processes and reports per test.
- **The boundary**: `xtask deps-boundary` runs `cargo tree -e normal` for each core crate that exists (`data`, `protocol`, `world`, `physics`, `memory`, `plan`, `sim`) and fails if any depends on an async runtime, an I/O library, SurrealDB, or our own `net`, `rcon`, `record`, `ingest`.

## The race's caches (issue 16, `docs/problems/race-tooling.md` wall 3)
- **The server jar** lives at `/home/runner/work/datagen-work` (`DATAGEN_WORK`, key `datagen-work-26.1.2-v2`) in every workflow. The path must be absolute with no `..`: `actions/cache` refuses to save one with relative parts ("Relative pathing '.' and '..' is not allowed"), so the first path (`workspace/../datagen-work`) was never saved by any run and every lane fetched the jar. race.yml saves it from lane 0 on a miss.
- **The race's build** is made once a commit (Dec 12, 2026): the `lanes` job builds the release binaries of xtask, bot, results, replay and rcon and keeps them in a cache keyed by the commit (`race-bin-v1-<sha>`, the directory `race-bin`); every lane, `publish` and `relay` restore it and compile nothing, and a later race of the same commit (the other arm, the next sprint) skips the build too. Before, every lane compiled the bot itself (4.7 to 6 minutes each: 361 s in lane 0 of race 48815558272) and `publish` and `relay` compiled their tools again (73 to 82 s). The dependencies' rust-cache (`shared-key: race`) is used only on a miss and saved only by main. ingest.yml keeps its binary the same way (`ingest-bin-v1-<sha>`: 82 s of build in every race's insight job before). `publish` cuts the exact cases four at a time, and `insight` runs whenever `publish` succeeded, a failed lane or not.
- **A cache is per branch**: one saved on a branch is restored there only; one saved on `main` everywhere. A new branch pays the cold start once.

## Running code on a runner (the probe)
```bash
gh workflow run probe.yml -R BridgerB/ruststeve --ref <branch> -f command='cargo nextest run -p world'
gh run list -R BridgerB/ruststeve --workflow probe.yml --limit 1     # find the run id
gh run download <run id> -R BridgerB/ruststeve                      # probe.log and probe-out/
```
The command arrives through an environment variable, never interpolated into the script. It runs under a timeout (default 60 minutes); anything written to `probe-out/` is uploaded with `probe.log`.

## A probe with the race's server (issue 15)
- `-f server=true` starts the race config's own server (the race seed, RCON on, a password for that run only) before the command; the `rcon` binary (`cargo run -q -p rcon -- "<command>" ...`) sends commands and prints each reply. First use: `locate structure minecraft:fortress` from seven points in the Nether (probe 44386934210), setup data for the `nether` start that the bot never reads.

## A probe on a recording
`replay`'s binaries read a race's recording on a runner: `why` (the world at a moment, a block slice with `--blocks x,y,z --radius 15 --ys lo,hi`), `replan` (the route or the planner's steps asked again there) and `replay verify`. The command lines are in [[replay-and-why]].

## Waiting on a run (the shared API limit)
Every `gh` call of every agent and session draws on one token's 5,000 requests an hour. On 2026-11-23 nine agents' `gh run watch` and release polls spent it in an hour and every call failed 403 until the reset. The rule: never `gh run watch`, never poll in a loop; ask once every 4 minutes or more with one request: the MCP tool `run_done`, or `gh api repos/BridgerB/ruststeve/actions/runs/<id> --jq '"\(.status) \(.conclusion)"'`. `gh api rate_limit` is free.

## Gotchas
- **`workflow_dispatch` only works for a workflow file on the default branch.** That is why the work moved to `main` ([[just-ruststeve]]). `--ref` then chooses which branch's code runs.
- A new workflow file added on a branch cannot be dispatched until it is merged into `main`; a push-triggered workflow runs from any branch that has it.
- **One target directory shared by several worktrees is a trap**: cargo takes another worktree's build of a crate as fresh when this worktree's sources are older than the artifact (a hook here compiled `results` against another worktree's `observe`), and a binary that bakes in `CARGO_MANIFEST_DIR` reads the wrong tree. `brain-check` now takes its root from the working directory; the rest is cured only by a target directory per worktree.
- `brain-check --strict` fails when a source checkout is missing, so CI cannot pass by skipping the sibling repositories; locally, missing checkouts are only counted as unchecked.
- **A cancelled insight-publish only delays rows; the next publish re-adds every release.** ingest.yml's publish job (group `insight-publish`) re-adds every `race-*` release's missing batches each run, so when races finish together and GitHub cancels the older pending publish (a group keeps one pending run by default), the race run reads "cancelled" (46214397135) but its rows land with the next publish. GitHub's concurrency `queue: max` could hold up to 100 pending runs (docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/control-workflow-concurrency); not used, since the dev shell's actionlint 1.7.12 rejects the key.

## Sources outside the repository
Practice followed here: corrode.dev, "Tips for faster Rust CI builds" (rust-cache, `CARGO_INCREMENTAL=0`, no test debug info, nextest, `--locked`); the `Swatinem/rust-cache` README (`shared-key`, `save-if`); the `taiki-e/install-action` README; GitHub's "Manually run a workflow" documentation (the default-branch rule).

## See also
- [[runners-not-the-mac]] - why code runs here.
- [[workspace-crates]] - the crates the boundary protects.
