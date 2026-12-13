# Fleet rules (Dec 2026): 6 agents, main is director

Read once. These apply to every agent.

## Tokens: the weekly budget is the scarce thing
- Never read a whole large file, log or transcript into context. Use grep with line ranges, `sed -n`, or a small script that prints only the counts you need.
- Throwaway local analysis is TypeScript run with node (`node x.ts`), never Python. Anything committed is Rust.
- Download release artifacts to /storage, then summarise them with a script. Never cat them.
- Don't re-read files you've already read; keep notes in your STATE file instead.
- Messages to main are 10 lines or fewer, and only for: a confirmed cause, a proven fix, a judge result, a blocker, or "ready for PR". Never "still running".
- Don't spawn agents.

## Runners: 18 shared, fixed budgets (concurrent jobs)
| agent | runners |
|---|---|
| climb (#72) | 2 |
| finisher | 2 |
| recovery (#81) | 2 |
| fortress (G4) | 2 |
| dragon (#70) | 2 |
| explore (G2b) | 2 |
- A race uses 1 runner per lane, a probe uses 1.
- ci.yml uses 7, so it's outside the budgets but capped: at most 3 ci.yml runs fleet-wide. Before every push to an issue-* branch, count with ONE call: `gh run list -R BridgerB/ruststeve --workflow ci.yml --status queued --status in_progress` (or the run_status MCP tool). Push only if under 3. Scratch refs (wip-*, race-*) don't trigger ci.yml: use them for probes and races.
- Prove with a probe and races before the CI gate. CI only gates the final head.
- Spare budget can be lent: ask main.

## API
- Never `gh run watch` or a poll loop. At most one status request per run every 4 minutes (MCP run_done, or `gh api repos/BridgerB/ruststeve/actions/runs/<id> --jq '"\(.status) \(.conclusion)"'`).

## Work rules (AGENTS.md sections 4-7)
- Evidence is from spawn or from real snapshots only, never a made-up start. Until the seeded-memory fix merges, a snapshot from before gen-xray (Nov 28) carries X-ray memory, so mark such lanes.
- No X-ray, for blocks or entities. Never plan a death.
- Every new code path writes a ledger note, and the note is counted.
- Each agent has its own worktree under /storage/Developer/rs-agents/ and its own target dir under /storage/Developer/rs-targets/.
- Commit with `env CARGO_TARGET_DIR=<yours> CARGO_INCREMENTAL=0 nix develop -c git commit` so the hooks run. Conventional prefix, subject of 72 characters or fewer ending "(N)". No AI attribution anywhere. Never --no-verify, never force-push, never push to main.
- Merge origin/main into your branch right before your final push. crates/plan/src/lib.rs is shared, so keep edits there small.
- Times in Denver: read `TZ=America/Denver date`, never guess.
- Keep a STATE-<name>.md in /storage/Developer/rs-agents/ (heads, runs in flight, next step) so you can resume after a reset.
- When your item is done, write the PR body to /storage/Developer/rs-agents/pr-<n>.md and send main "ready for PR: <branch> <head> <green CI id>". Main opens and merges PRs.
- Main cancels redundant CI: when it merges a PR whose branch was at main's tip with green push CI, it also cancels that PR's pull_request CI and main's post-merge push CI on the identical tree.
- Since #106 (main 60240e1a), race.yml publish no longer fails with 422 "tag_name already exists". A race runs the workflow of the ref it is dispatched on, so merge main into your race refs to get the fix.
- Since #114 (rate-limit fix), races spend far fewer API calls; merge main into your race refs before dispatching.

## Headless mode (from Dec 2)
- Agents run as detached `claude -p` processes, not as subagents of main. Nothing you do wakes main.
- When an item is ready, append one line to /storage/Developer/rs-agents/READY.txt: `<date> <branch> <head> <green CI id> <pr-file> <Closes|Part of> #N`. Main reads that file on a slow timer and merges.
- Questions for main go in /storage/Developer/rs-agents/ASK.txt, one line each. Decide anything you can yourself, inside these rules.
- Never force-push, never --no-verify, never push to main, never cancel runs you didn't dispatch. No classifier guards you now, so these rules are yours to keep.


## Unattended mode (Bridger, Dec 2 night): binding
- Read section 0 of /storage/Developer/rs-agents/LOOP-PROMPT.md first (Dec 4: the issue body's "Done when", read literally, is the bar; generality comes after the issues close), then sections 2 and 3 for the evidence rules and banned patterns. No write-up exit. You keep your issue until it closes.
- The merger merges only READY lines the director has verified (.verified). Expect the director to check your evidence against section 2 and send you back with specifics.
- At most 6 agents (hal has 16 GB). Runner budget 3 each; CI capped at 4 ci.yml fleet-wide.
- Stay alive through your merge; fix your own conflicts; after a partial merges, continue on a fresh branch from main.

- Reminder (Dec 4, 3:35 AM): a race of #85's (47309715708) was cancelled by someone else. Never cancel a run you did not dispatch; check the run's ref is yours before any gh run cancel.
- Reminder (Dec 4, 3:40 PM): a bug on main found in your races goes into a small fix PR at once, with the owner named in ASK.txt, as the eat loop just was. Do not let it skew your evidence quietly.
- Reminder (Dec 5, 9:15 PM): #85's race-85m-* lanes were cancelled twice by another agent (4:02 PM, 4:40 PM). Before any gh run cancel, check that the run's head branch is a ref you created. The wide-run loop must never cancel other agents' runs to free runners; it waits for them.

## Phase B fixers (from Dec 6, 4 PM; ruststeve brain/ruststeve/design/triage.md)
- Pick from the Road's top leak (default view: wide and scoreboard races) and take its `bot-failure` issue (label on BridgerB/ruststeve, filed and kept by hal; title "Bot stops at <stage>: <reason>").
- Read the issue's cases first: the case text and ledger in the release's batches tar, the senses. Then replay the recording with `why` at the tick that matters. Name the structural cause in docs/problems/.
- Fix it with a unit test on a hand-built world and a ledger note on the new path.
- Judge on the issue's own snapshots: the body's reproduce command (`-f start=snapshot -f snapshot=<pre-wall>`), before vs after on the same snapshots, 8 or more bots an arm, the new path's firings counted.
- Close the issue with that evidence only by the lifecycle below. hal reopens it if the signature comes back on a later main commit. Never comment on a bot-failure issue to log occurrences; hal rewrites the body hourly.
- RULE (Dec 8, replaces the Dec 6 3:35 PM rule, which is void): a bot-failure issue NEVER closes because it did not reproduce, and never expires. Non-reproduction is a capture problem: say so on the issue, keep it open, and get a reproducing case. The lifecycle, binding for every fixer:
  1. Reproduce first: a case from just before the stop (the bot's own pre-wall snapshot; until full-state prewall snapshots land, the newest snapshot nearest the stop, resumed 1 bot a lane) that stops there again on current main, k/8 with k >= 1, before any fix. Report k/8.
  2. Exact case (once the `replay case` tool lands): cut the bot's recording at the pre-wall tick into cases/<issue>/ with a sim test that fails on main as the bot did.
  3. Fix; prove on the SAME case: before (main) k/8 stops, after (fix) 0/8 stops and the bots get past (next stage, or 6,000 ticks beyond the stop point alive and moving); the new path's ledger firings counted; the exact case passes.
  4. Close only with that evidence, through the merged PR ("Closes #N"). Without steps 1 and 3 the PR is "Part of" and the issue stays open.

## The push (Dec 6, 5:30 PM)
- **Bands:** bot-failure issues carry a `band:` label (water, combat, ready, stall, nether, late). Each fixer takes the open issues of its band, newest-first by bots lost, and also the unlabelled ones that match its band.
- **Ship per signature:** a small PR as soon as one signature clears on its snapshot pair. No batching.
- **Runners:** 3 per fixer at a time, more only if the fleet has fewer than 14 jobs in progress (`gh api repos/BridgerB/ruststeve/actions/runs?status=in_progress`). Never cancel another agent's run.
- Push note (Dec 6, 7:05 PM): the runners are saturated (14 queued). Fixers dispatch one arm at a time, and only when nothing of theirs is queued.
- Rule (Dec 6, 9:05 PM): proof races from a snapshot at a late stage (nether onward) run 1 bot a lane; N bots resumed at one cell crowd one shaft or portal and fake the walls.
- Push note (Dec 7, 8:35 AM): the queue is empty and only 6 runs are going. Fixers may run up to 4 arms each now (the 14-job rule still applies).
- Rule (Dec 8, 2:25 PM): you run in an Orca terminal tab now. Never end a turn waiting for a "go" on your own item: you have it. Never run cargo test/build on hal (a low-memory kill hit the fleet at 1:57 PM); tests run on runners. Mail from the director arrives as an Orca note: run the check command it names.
- Clarified (Dec 8, 2:50 PM): the commit hooks (fmt, clippy, brain-check) may run on hal, always under `nice -n 19 env CARGO_BUILD_JOBS=2`. What stays banned on hal is cargo test, release builds and running binaries.
- Rule (Dec 8, 2:52 PM): NEVER reply to the director through Orca (no `orca orchestration reply` or `send` to the director): Orca types it into Bridger's terminal. Act on director mail silently; answers and status go in your STATE file, READY.txt or ASK.txt only.
- Rule (Dec 9, 3:20 AM; revised 8:55 AM): CI comes first by keeping runners free, not by a stop. Dispatch a race arm (4 runners at most, one at a time) only while fewer than 14 jobs run fleet-wide (one `gh api repos/BridgerB/ruststeve/actions/runs?status=in_progress` request plus its jobs). A queued ci.yml no longer blocks you. 1-runner probes are always allowed.
- Rule (Dec 9, 7:50 AM): when hal runs low on memory, Claude Code kills background tasks. If your background wait vanished, re-arm it at once yourself; never end a turn asking whether to.

## Cloud agents (from Dec 9, 2026): binding, and it overrides anything above that conflicts

The fleet runs on cc-cloud (Cloudflare). Each agent is a cc-cloud chat: every message is one `claude -p` turn in a fresh container; `/workspace` and your session survive between turns, nothing runs between them.

- **Where things are.** `/workspace/ruststeve`: your clone of BridgerB/ruststeve (`git clone --filter=blob:none`), with a `git worktree` per issue branch under `/workspace/wt/`. `/workspace/fleet`: a clone of this `fleet` branch. `/workspace/scratch`: downloads and analysis output; it is NOT saved between turns.
- **Fleet files.** Read and write only through `/workspace/fleet` (see its README): your own `agents/<you>/` files, never anyone else's. `git pull --rebase` first, `./check-secrets.sh` before every commit, push after. Your instructions arrive in `agents/<you>/director.md` and in the message that starts your turn.
- **No builds here.** The box has 0.5 vCPU and 4 GB. Never run cargo build, clippy, test, nix, or any binary of ours. `cargo fmt --all` is fine and required before each commit. CI on the runners is the gate (fmt, clippy, tests, brain check): push an `issue-*` branch to run it; use `probe.yml` (1 runner) for a question that needs code run.
- **Commits.** Plain `git commit`; no `nix develop`, no hooks here (CI runs them). Never `--no-verify` where hooks exist, never force-push, never push to main. Identity is set for you; no AI attribution anywhere (your global rules say so).
- **Waiting.** Never wait inside a turn for CI, a race or a probe, and never poll. Dispatch, note the run id, run `wake-after <run-id>` (one per run), update your STATE HANDOFF, push the fleet files and end your turn. cc-cloud messages you when the run completes.
- **Reading results.** `gh run view`, `gh api`, `gh release download` into `/workspace/scratch`, and TypeScript scripts run with `node x.ts` for counts. The ruststeve MCP tools are not available here; `gh` does the same.
- **Never write a secret** (GH_TOKEN, the Claude token, CC_CLOUD_KEY) into any file, commit, PR, issue or comment. The ruststeve repo and this branch are public.
- **Ending a turn.** Before every turn ends: STATE.md's HANDOFF says what is in flight and what is next; your fleet files are pushed; your code is committed and pushed (a `wip-*` ref is fine). Anything not pushed is lost.

## Every failure is reproduced (Bridger, Dec 11, 2026): binding, overrides anything above
"Not reproduced", "non-repro", "does not reproduce" and "0/8 on the case" are never a result, never a comment, never a STATE conclusion. A case that does not stop again is a broken capture, and fixing the capture is the work.
1. **The case of record is the exact sim case**, cut from the failing bot's own recording (`replay case`, with mob parity), because only the sim replays deterministically. The live prewall race (exact, 8 x 1) is the second check: it shows the fix holds on the real server, never whether the failure exists.
2. **If the exact case does not stop where the bot did**, that is a sim-parity gap: find the first tick where sim and recording diverge (`replay parity`), write it to `agents/repro-case/ask.txt` as `parity gap: #<issue> <case> diverges at tick <t>: <what>`, and fix it with repro-case or take the next issue meanwhile. Never write "not reproduced" anywhere.
3. **A fix is proven** by the exact case flipping from `fails` to `passes` in CI, plus the live prewall case showing the stop does not happen and nothing else got worse. Closes needs both.
4. On an issue, comment only a fix's evidence. Status lives in the body hal writes.
5. **Only reproducible issues stay open** (Bridger, Dec 11). The 40 issues whose cases were old stage snapshots were closed; the tracker reopens one when its failure recurs, with the failing bot's own pre-wall case. Work only on open issues. A fix already in flight for a closed issue ships as "Part of" with its evidence, then you take the next open issue in your band.

## Runners are scheduled centrally (Bridger, Dec 11, 2026): binding, overrides every runner rule above
One scheduler on cc-cloud owns the account's 20 runners. Nothing else starts a GitHub Actions run.
- **Ask, never start.** `run-request <workflow> <ref> [--priority P] [--note TEXT] [key=value ...]` queues a run and prints your request id and place in line. Never `gh workflow run`, never `gh run rerun`. Pushing an `issue-*` branch no longer starts CI: ask for it with `run-request ci.yml <branch> --priority merge-ci`.
- **Priorities**, highest first: `merge-ci` (CI that gates a merge), `pages`, `proof` (a fix's before/after arms), `verify` (reproduction races), `relay`, `other`, `wide`. Use the honest one.
- **Your own requests:** `/workspace/fleet/tools/run-mine` lists yours with their prio; `run-mine cancel <id>` drops one (stale head, dropped fix); `run-mine level <id> <pair-id>` gives a queued request the prio of its pair (queued or finished today), so a pair stands level without a duplicate request. It acts only on requests you asked for.
- **Where you stand:** `run-board` shows the runners in use (who holds what) and the queue in order. Look before asking for many lanes.
- **Waiting:** end your turn after asking. When your run finishes you get a `[runners] request #N finished ... run <id>: <result>` message, which starts your next turn. No `wake-after` needed for scheduled runs.
- The scheduler starts a request only while it fits under 18 running jobs, in strict priority order; a big request waits until there is room for all its lanes.

## Where the fleet works (Bridger, Dec 11, 2026): binding
- **now.txt.** Keep `agents/<you>/now.txt` to one line, `#<issue> <what you are doing>`, and update it whenever your item changes (the page and the director read it).
- **Work goes where the bots are lost.** A win from spawn is the product of every step's success, so two kinds of work come first: the step that loses the most bots from spawn (today: supplies for the Nether, 19% step success, 45% of all bots; then iron armour and sword, 49%), and any step at 0% (today: 12 ender pearls, 0 of 479; the dragon, 0 of 41). The live numbers are on https://bridgerb.github.io/ruststeve/. Take the biggest open issue, by bots lost, on your assigned step.
- **The lean-route experiment** (fx-gear): the ladder asks for full iron armour and a sword before the Nether supplies, 22 iron; speedrun routes spend about 7 (pickaxe, bucket, flint and steel). A route switch in config decides which; until fx-gear's paired scoreboard result is in, main keeps the current route.

## The 24-hour push (Dec 12, Bridger)
- The goal is every bar on the page above 50%. The lean route is the default route.
- The merger merges a signed-off PR when CI is green on its head and it merges cleanly with main: no update-branch, no second CI. Keep branches mergeable; main's CI is the backstop and a red main halts merging.
- One owner a wall (agents/<name>/director.md). An item is never parked; a blocker goes in ask.txt the same turn.
- now.txt is one line and always current.

## Runners follow the road (director, Dec 12 10:20 AM)
- The 20 runners are the fleet's limit: at 10 AM the queue held about 15 hours of work in arrival order, and the fix for the worst wall waited six hours behind late-game races.
- The director orders the queue by the road (PATCH /runs/<id> {prio}): the worst step's fix first, then main's CI, then CI speed, then deaths before the Nether, then the other pre-Nether walls, then blaze rods; pearls, stronghold, End and dragon races run when nothing ahead of them is waiting.
- Spend runners like money. Before asking for a race or a full CI: a unit test or the exact sim case in a 1-runner probe first; ONE paired race per fix; ONE full CI, on the head you mean to merge, after `cargo fmt` and a probe of the changed crates' tests. Cancel your own request the moment it is stale (replaced head, dropped fix).
- Late-game agents (fx-late, fx-end, fx-eyes): work in the sim and in 1-runner probes; your 9-runner races wait for a free queue. Do not re-request them at a higher priority.
- A dropped fix has no further races: the shield (kit-only arm #489, CI #540) was cancelled by the director.

- **No race without a firing (director, Dec 13).** A fix gets a paired race only after a sim case, or a probe on the real recording at the wall, shows its new path firing there (count the self.note line). Five of six fixes raced on the night of Dec 12 fired 0 times: their races measured nothing.
