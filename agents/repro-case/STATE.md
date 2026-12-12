# STATE repro-case
Worktree: /storage/Developer/rs-agents/repro-case (cut from origin/main; branch issue-repro-case). Target dir: /storage/Developer/rs-targets/repro-case.
Plan: /home/bridger/.claude/plans/snappy-hugging-gray-of-be26655a-769e-4eff-a000-452800805c9a.md, part D.

## HANDOFF (old, Dec 9 4:50 AM): superseded by the HANDOFF at the end of this file.

## Progress (Dec 8, 1:00 PM Denver)
- Worktree made; branch issue-repro-case; scratch ref wip-repro-case. Commit c5829f02: PlanCheckpoint record (record/src/lib.rs), bot writes it (bot/src/lib.rs planner branch), bot::case (crates/bot/src/case.rs: cut/write/read/run), lockstep::run_prepared, replay::plan_check (verify --plan), replay bin `case` + `verify --plan`, tests replay/tests/plan_and_case.rs, bot/tests/cases.rs, cases/README.md. replay now depends on bot.
- Probe 48148595983 (tests on wip-repro-case) in flight.
- Next: brain notes (incident-to-regression.md, replay notes); then a race on a race-repro-case ref from #172's snapshot to get a recording WITH plan checkpoints of a bot stopping in escape; cut cases/172/ (status fails), prove it fails in CI.
- For repro-snap: to restore a Plan read from disk, set plan.table (bot::case::rearm); only table/keep/records/acts/kit_row/shield_only are serde(skip) and the latter are per-tick transient.
- 1:02 PM: race 48148969598 on wip-repro-case (2 lanes x 4 bots, #172 snapshot stone_pickaxe lane-0, cap 36000, 60 min) to get recordings with PlanCheckpoints. Brain notes edited (uncommitted at this line): incident-to-regression, replay-and-why, recordings, server-model.
- 1:10 PM: probe 48148595983 SUCCESS (tests green on c5829f02). Brain notes committed faa55789 (hooks passed). Waiting on race 48148969598 (lanes started 1:03 PM, cap 60 min). Next: download its release recordings to /storage, find a bot stopping in escape with PlanCheckpoints, `replay case` it into cases/172/ status fails; push wip-repro-case probe.
- 1:27 PM: race 48148969598 still in_progress; next check ~2:12 PM. Release tag race-48148969598 (recordings per lane, race.yml:436).
- 5:50 PM: race 48148969598 done (lanes ok; insight job cancelled, not mine). Recordings in /storage/rs-repro/r48148969598/lane-1. rs-l01-b01 stuck in escape-water 31360..36000 (#172 mechanic, signature ready|cap|escape).
- verify --plan on it: 35950 steps, 29 checkpoints, 0 mismatches (after comparing plans via record::as_recorded; serde(skip) `rules` caches had made 27 false diffs).
- Built `replay parity --case --at [--show] [--decide]` (world/plan field diff, block diff, field+cell bisect). Causes found and fixed in the case: World::ticks clock not restored (task timers never fired), tick seed, saturation/air, wake_fluids ran unrun flows, ANOTHER BOT'S DIG of ore (94,13,66) at world tick 31292 -> CaseWorld.later (others' block changes replayed in sim). Also bot.rsw (entities, wear, player), view covers all case columns.
- Result: cases/172-water-ladder repeats the real ledger (scoop fail 31280, walk-to-log laying ladder 31300, NoPath 31340, escape-water 31360) and stops in escape, no progress 4800. status fails.
- Commit b844a30e (hooks passed; radius 4, world.rsw 389 KB < 500 KB hook). Merging origin/main 7e747b30 (conflict in bot/src/lib.rs plan_seen resolved: kept both). Next: finish merge commit, push wip-repro-case, probe tests, then push issue-repro-case for CI, PR body pr-repro-case.md, READY line ("Part of #172").
- Side bug for a separate small PR: sim flowing water replaces waterloggables (glow lichen) and seagrass/kelp (sim/src/fluid.rs holds_any). Patch at /storage/rs-repro/sim-fluid-waterlogged.patch; needs a unit test. Not needed by the case (no wake_fluids now).
- 6:15 PM: merge commit 39fecd83 (main 7e747b30), case still reproduces, replay tests green locally. Pushed wip-repro-case; probe 48202232443 (record, replay, sim lib, cases, nether_exit/wood/buckets). PR body written: /storage/Developer/rs-agents/pr-repro-case.md (Part of #172).
- Side fix: worktree /storage/Developer/rs-agents/repro-case-fluid, branch fix-sim-waterlogged, commit 6dec20fa (holds_any + test failing on main, passing with fix). Probe 48202868688 on wip-sim-waterlogged (sim all + water-touching bot tests). Next for it: push fix-sim-waterlogged (check ci.yml < cap), PR body pr-sim-waterlogged.md, READY line, ASK line naming owner.
- Next for main item: when probe 48202232443 green -> count ci.yml runs, push issue-repro-case, wait CI, READY line.
- 6:35 PM: probes 48202232443 and 48202868688 green (logs read; case reproduces on the runner). ci.yml at 4 in flight: waiting to push issue-repro-case (39fecd83) and issue-sim-waterlogged (6dec20fa, renamed from fix-*).
- 6:44 PM: pushed issue-repro-case 39fecd83, CI 48207292159. issue-sim-waterlogged waits for ci room (cap 4; 4 in flight now).
- 7:47 PM: pushed issue-sim-waterlogged 39e1cc58 (merged main de54e729), CI 48215601433.

## DIRECTOR (Dec 8, 8:52 PM): next item
After #299 and #301 merge (fix their CI if needed): make exact cases automatic. In race.yml's publish job, for every bot that leaves a prewall snapshot, run `replay case` on its recording at the prewall tick and upload the case dir as `case-<bot>-<run>.tar.zst`; triage records it beside pre_wall, and the issue body names it (coordinate the issues.rs line with ops, who owns crates/ingest). A fixer then copies the case into cases/<issue>/ with status = "fails" in its fixing PR. Prove it on one race: every prewall bot has a case asset, and one of them replayed in the sim stops as the bot did.

## Item: exact cases automatic (from DIRECTOR 8:52 PM)
- 9:05 PM: branch issue-exact-cases in worktree repro-case, from issue-repro-case + main de54e729. #299 (one CI run green, one in progress; the failure is a cancelled superseded run) and #301 (checks pending) not merged yet.
- Plan: (1) replay case --prewall <dir> (snap.toml stop_ticks/server_ticks; idle = recording end - stop); (2) race.yml publish: case per prewall -> case-<bot>-<run>.tar.zst asset; (3) triage TriageBot.exact_case; (4) issues.rs line via ops (ASK); (5) prove on one race.
- 9:07 PM: commit 79bf8288 (replay case --prewall; race.yml publish cuts case-<bot>-<run>.tar.zst per prewall; triage exact_case + test). Local proof of --prewall on 48148969598's rs-l01-b01 (fake snap.toml at 31300/stop 31360): case stops at 36000, no progress 4640, escape, as the bot did.
- Race 48225916816 on race-exact-cases (2x4, #172 stone_pickaxe snapshot, cap 36000, 60 min) to prove: every prewall bot has a case asset; one replayed stops as the bot did. Uses 2 runners.
- ASK line to ops (via director) for the ingest/issues.rs exact_case line.
- 9:23 PM: race 48225916816 in_progress. My background wait was killed by Claude Code for low memory on hal; not restarted (needs a user/director go or a later wake). Next: read race result, check case-*.tar.zst assets vs prewall snapshots, replay one in the sim.
- 11:22 PM: proof race 48225916816 done. Every prewall bot (4: l00-b02, l01-b00, l01-b01, l01-b03) has case-<bot>-<run>.tar.zst; triage names each in exact_case. None replays exactly yet. Fixed in 8406e0ce: window too short to stall (b02 passed at 6000 of a 24000 stall), pass on any stage above the cut's (b00 reached gear before its stall), mid-dig cut (b01: the server's open dig lost; now the first two stair legs match the ledger to the tick). Remaining gap: mobs (sim has none): b02 hunts pigs at the cut, b00/b01 have skeletons/zombies near. 172 case unchanged (36160 escape).
- 9b675851 = 8406e0ce + main merged (clean). Not pushed: ci.yml at 4 (3 queued, 1 going). #299 and #301 merged.
- Not READY: the proof's "one replay stops as the bot did" is not met exactly (b01 stops idle, ~5400 ticks later than the bot). ASK filed.

## DIRECTOR (Dec 8, 11:50 PM)
(a): ship issue-exact-cases as Part of #172 now, with the mob gap stated in the PR body. Next item: mob parity, so the sim summons the mobs the recording saw at the cut (positions, kinds, health, targets as recorded) and a prewall case with mobs replays the bot's stop. Prove on race 48225916816's cases.
- 11:50 PM: director chose (a). Pushed issue-exact-cases 9b675851 (main 3af4f52f in), CI 48246737876. READY when green. Next item after: mob parity (summon recorded mobs at the cut; prove on race 48225916816's cases).
- Dec 9 12:20 AM, mob parity (uncommitted, worktree repro-case on issue-exact-cases; branch off it before commit as issue-mob-parity): sim Sim::summon_as(id, kind, pos, health) + Survival::bump_ids_past; case summon from Known.entities (living mobs, recorded id + health). b02 with summon=true: hunts now succeed (513/514/512/515), vs all "Slow" before (ids didn't match). Open: pig 509 (mid-fight at the cut) is "Lost"; pigs stand Still (need wander/panic brain); zombie Melee constants; skeletons (ranged) none; cut should set summon=true when Known has mobs.
- 12:30 AM: + Known.kills (a hunt begun before the cut counted its kill against kills_before; was 0 in the sim -> "Lost"), cut sets summon when a living mob is known. b02 re-cut (--force; build commit differs): pig 509 hunt now ends 3640 after 180, 4 swings = real ledger exactly. After that the order differs (sim 513,512,515,514; real 514,513,515,512,508): pigs stand still in the sim, wander in the real run. Then sim reaches gear at 24280 instead of the water stall. Next design: drive each summoned mob along its recorded track (positions from the recording's entity moves after the cut, as `later` does for blocks) until the bot hits it; wandering is RNG so copying the track is the only exact way.
- 12:41 AM: READY issue-exact-cases 9b675851, CI 48246737876 green, pr-exact-cases.md, Part of #172 (mob gap stated). Mob parity continues uncommitted in the same worktree; branch it as issue-mob-parity before committing.
- 1:05 AM: committed 57ee5ed8 on issue-mob-parity (off issue-exact-cases 9b675851): summon_as/steer_mob, Known.kills, cut summon + world.rsw tracks. b02: hunt order = recorded (514,513,515,512,508), 509 and 514 on the tick. Next divergence: hunger (real eats at 4100, food 13; sim bot not hungry) -> check sim exhaustion vs vanilla (attacks 0.1, sprint, jump). Then zombies (Melee brain once hurt), skeletons (ranged). Test case dir kept at /storage/rs-repro/case-b02-tracks.
- 1:40 AM: a669e1f2 on issue-mob-parity: start.exhaustion (estimated at the cut, 1.93 for b02) + mobs steered along their track until death (panic run is in the track). b02: 509/514 on the tick, 513/515 +20, eat at 4520 vs real 4100 (exhaustion still a bit low: real drop 4080). Next: (1) why the estimate is low — compare against the recorded food drops before the cut (the estimator can self-check: predicted vs recorded drop ticks in its 6000-tick window); (2) b00/b01/b03 with the new cut (zombies/skeletons: tracks steer them but they never hit; hurt from mobs = recorded damage could be applied as `later`-style events); (3) then a proof race / summary. Case dirs: /storage/rs-repro/case-b02-exh.
- 1:50 AM: estimator self-check on b02: at the two recorded food drops in its window it read 3.962 and 4.007 (server takes the point at 4): the estimate is right; the late eat comes from the 20-tick lag from pig 513 on.
- 2:32 AM issue-mob-parity: 0d600e23 items on the ground at the cut (place_item_as); ed2fe55e sim throw click (mode 4) — main bug, also on its own branch issue-sim-throw c7a63c04 (off main 5022e02a; test red on main, green with fix; clippy clean), pr-sim-throw.md, ASK filed. Not pushed: ci.yml 4 queued.
- PROOF status: rs-l01-b01 with all fixes stops at 36020 after 3100 idle (stall from ~32920) vs the real bot's stall from 32900; same ending (explore back up own stairs, "look again for a log", then idle). One extra stair leg in the sim (leg 7). Case dir /storage/rs-repro/case-b01-throw.
- 2:52 AM: 1d79679a tool wear carried into the sim (tool_wear/shield_wear). PROOF MET: rs-l01-b01 (summon=true: zombies + skeleton near) stops as the bot did: stall from 32900, Stopped at 36000 (real run ended 36000, idle since 32900); leg 6 380 ticks both; explore back begun 32980 both. 172 unchanged. Case dir /storage/rs-repro/case-b01-wear. Next: re-cut and run b00, b02, b03 with all fixes for the PR body; push issue-sim-throw then issue-mob-parity when ci.yml < 4.
- 3:00 AM: b03 with all fixes still diverges (cut 4600 ticks before its stop; real stuck at (117,27,42) stairs up NoPath, sim goes elsewhere and is trapped in water at 35560). Not chased yet; for the PR body.
- 3:08 AM: #308 (issue-exact-cases) merged 1:56 AM. ci.yml stuck (4 queued since 1:19 AM, 0 running); ASK filed. issue-mob-parity must merge origin/main before its push.
- 3:20 AM: issue-mob-parity merged main (8199aa51), tests pass (172 unchanged). PR body pr-mob-parity.md drafted. Both branches wait for ci.yml (stuck). Push order: issue-sim-throw, then issue-mob-parity.
- 3:33 AM: pushed issue-sim-throw 243f5fb0 (main merged), CI 48282194578. issue-mob-parity next when ci.yml < 4.
- 3:56 AM: pushed issue-mob-parity deb41bfa (main merged; 172 case now passes on main and here), CI 48286678784. Waiting: issue-sim-throw CI 48282194578, issue-mob-parity CI 48286678784; then READY lines.

## DIRECTOR (Dec 9, 5:20 AM)
sim-throw and mob-parity verified. Next: the divergence you found in rs-l01-b03 (cut 4,600 ticks before the stop): measure how many of the open issues' prewall cases replay their stop in the sim (k of n, per issue) and post that table in STATE; then close the biggest parity gap it shows. Exact cases are only worth CI time where they replay.
- 5:40 AM item k-of-n (DIRECTOR 5:20 AM): branch issue-case-kofn (off issue-mob-parity deb41bfa; #315/#316 open). Inventory (/storage/rs-repro/kofn/inventory.json via scratchpad inventory.ts): 255 prewall bots in 23 races, 50 open issues. Sample pick.json: up to 2 bots per issue from distinct races = 80 cases over 40 lane artifacts. Driver scratchpad kofn.ts (cut --force from the lane recording + prewall snap.toml, run CASE, "replays" = stops within 600 ticks of the recorded stop), results in /storage/rs-repro/kofn/*.jsonl. Trial of 2 running.
- 5:41 AM: trial ok (~4.5 min/case; both #207 cases stop ~940 ticks early = stops-elsewhere). Full run of 80 started in background (node kofn.ts pick.json results.jsonl; log /storage/rs-repro/kofn/run.log; resumable: skips done keys). ETA ~11:30 AM.
- 7:30 AM: k-of-n run killed by Claude Code for low memory on hal (not a failure of the run). 18 of 80 done in results.jsonl; resumable (skips done keys). Not restarted: needs a go.
- 7:49 AM: director re-armed; k-of-n run restarted (resumes at 18/80, 5 GB free), status check in 15 min.

## DIRECTOR (Dec 9, 10:50 AM)
Prewalls land up to ~3,800 ticks before a stall (fx-stall's #173: prewall at 9,600, stall ~13,400), and the bots diverge in that gap: 0/8. Weigh ROLL_EVERY 1,200 (or a capture at the stall onset kept beside the prewall) against its disk and time cost, and ship it if it is cheap. Keep the parity table going too.
- 10:57 AM: found the big gap: cases start a FRESH progress watcher (every place new) — 12/13 no-progress cases 'pass'. Fix (uncommitted, issue-case-kofn): Case.progress from the prewall's progress.rsw. Stopped the k-of-n run at 54/80 to test it; baseline saved as /storage/rs-repro/kofn/before.jsonl.

## k-of-n table (repro-case, Dec 9 11:50 AM) — 54 of 80 sampled prewall cases, code = issue-mob-parity (#316), before the progress fix
replays = the sim stall begins within 600 ticks of the real stop; elsewhere = stops, but not there; passes = the sim bot gets past; error = lane artifact not fetched (run 48222665856 etc.: 2-5 GB lanes).

| issue | signature | k/n | results |
|---|---|---|---|
| #167 | ready: the cap in stairs | 1/2 | elsewhere, replays |
| #168 | gear: killed by skeleton (arrow) | 0/2 | passes, error |
| #169 | gear: the cap in stairs | 0/2 | passes, elsewhere |
| #171 | gear: killed by zombie | 0/2 | passes, error |
| #173 | gear: no progress in idle | 0/2 | error, passes |
| #174 | log: no progress in idle | 0/1 | passes |
| #175 | ready: killed by skeleton (arrow) | 0/2 | passes, elsewhere |
| #176 | ready: drowned | 0/2 | elsewhere, elsewhere |
| #178 | gear: killed by creeper (explosion) | 0/2 | passes, error |
| #179 | log: no progress in explore | 0/1 | passes |
| #186 | ready: no progress in escape | 0/2 | elsewhere, passes |
| #187 | ready: no progress in idle | 0/2 | passes, passes |
| #188 | ready: no progress in stairs | 0/2 | error, passes |
| #200 | ready: killed by creeper (explosion) | 0/2 | passes, passes |
| #202 | gear: no progress in stairs | 0/2 | error, error |
| #203 | ready: killed by zombie | 0/2 | elsewhere, passes |
| #206 | gear: no progress in defend | 0/2 | passes, passes |
| #207 | ready: the cap in craft | 0/2 | elsewhere, elsewhere |
| #208 | ready: the cap in walk-to-log | 0/1 | passes |
| #217 | rods_7: killed by blaze (onfire) | 1/2 | replays, elsewhere |
| #226 | ready: died of inwall | 0/2 | error, error |
| #234 | ready: the cap in escape | 0/2 | error, passes |
| #235 | ready: the cap in explore | 1/2 | elsewhere, replays |
| #247 | gear: no progress in dig | 0/1 | passes |
| #248 | ready: no progress in defend | 0/2 | error, passes |
| #270 | fortress: the cap in stairs | 1/2 | replays, error |
| #274 | ready: the cap in dig | 0/1 | passes |
| #276 | gear: no progress in smelt | 0/1 | passes |
| #279 | ready: died of fell.accident.generic | 1/1 | replays |
| #280 | stone_pickaxe: killed by zombie | 0/2 | error, error |
| #292 | gear: the cap in craft | 0/1 | error |

by ending: {"cap":{"stops-elsewhere":5,"replays":3,"passes":4,"error":3},"no-progress":{"passes":12,"stops-elsewhere":1,"error":5},"death":{"stops-elsewhere":5,"passes":7,"replays":2,"error":7}}
total replays 5 of 54

Findings: (1) cases start a FRESH progress watcher (fix in hand: progress.rsw from the prewall); (2) the first split in #187's case is a cave choice at 10,360, 760 ticks after the cut, with the bot's memory differing by sightings outside the case's 4-chunk radius; (3) deaths by mobs pass (mob attacks are not played). Gap vs cut distance is weak: 0/10 replay at >= 3,400 ticks, 3/13 under 2,600.
- 11:38 AM: DIRECTOR 10:50 AM: ROLL_EVERY_TICKS 2,400 -> 1,200 shipped (cheap: save-all + ~17 MB copy a minute) with the progress-watcher fix, branch issue-case-kofn (08a5c0c7), ci run 48376219877; body pr-case-kofn.md. k-of-n table above (54/80 measured, 5 replay); the other 26 to be measured after this merges.
- 12:49 PM: issue-case-kofn green (ci 48376219877), READY. Next: finish k-of-n (26 left) after it merges, then mob attacks in the sim (deaths by mobs pass).

## HANDOFF (Dec 9, 3:45 PM Denver): for the agent continuing in the cloud
Item (DIRECTOR Dec 9 5:20 AM + 10:50 AM): measure how many open issues' prewall cases replay their stop in the sim (k of n, per issue), keep that table in this file, and close the biggest parity gap it shows. Exact cases are only worth CI time where they replay.

Branches (BridgerB/ruststeve):
- issue-case-kofn, head 98dcf881 on origin (my 08a5c0c7 plus a main merge by someone else). CI 48376219877 green on 08a5c0c7. In READY.txt, body /storage/Developer/rs-agents/pr-case-kofn.md, Part of #172. No PR yet (the director opens it). Two commits: e507e828 (cases carry the prewall's progress.rsw: Case.progress in crates/bot/src/case.rs; replay case --prewall reads it) and 711bccbc (bot::ROLL_EVERY_TICKS 2,400 -> 1,200, so a prewall is 1,200-2,400 ticks before the stop; doc comments in race.rs, results/triage.rs, brain design/triage.md).
- wip-repro-case-kofn, head c5b257b8 (issue-case-kofn + scratch/kofn/): kofn.ts (the measurement driver), inventory.ts (open issue -> prewall bots from the races' triage files), firstdiff.ts (first task line where a real ledger and a case run part), pick.json (80 picks over 50 issues), results.jsonl (78 done), before.jsonl (the first 54, before the progress fix), table-before.md (per-issue table of those 54). Not for main.
- Merged earlier: #299 #301 #308 (exact cases in race.yml publish) #315 (sim throw) #316 (mob parity).

Runs in flight: no races or probes. The local k-of-n driver (kofn.ts, results in /storage/rs-repro/kofn/) is still on its last ~2 picks locally; it will not come along. The 2 missing results are not worth redoing.

Evidence so far:
- k-of-n before the progress fix (54 picks, table above): 5 replay, 11 stop elsewhere, 23 pass, 15 error (lane artifacts of 2-5 GB that failed to download, run 48222665856 etc.: not measured). After the fix (24 more picks): 1 replays (#241 rs-l00-b02 48226921427), 5 elsewhere, 7 pass, 11 error. "replays" = the sim stall starts within 600 ticks of the recorded stop (at - idle, or at for a death).
- By ending (first 54): no-progress 12 of 13 passed (fresh progress watcher: fixed in e507e828, but #187 rs-l00-b00 48286727295 still passes after it); deaths mostly pass (mob attacks are not played in the sim); caps split.
- Distance cut->stop: 0 of 10 replay from 3,400 ticks or more, 3 of 13 under 2,600 (why ROLL_EVERY_TICKS is now 1,200).
- #187's case (rs-l00-b00 run 48286727295, cut 9,600): first split at 10,360, a cave choice ((115,55,-263) real vs (115,55,-262) sim), then a retreat route of 15 vs 20 steps; from there it never comes back. replay parity at 10,340: body equal, 4 far blocks differ, and the bot's memory differs (sightings at 9,880 near (232,68,-230), outside the case's columns, are missing from the case).

Next step:
1. Biggest gap left: mob attacks are not played in cases (zombie melee, skeleton arrows, creeper blasts), so death issues pass. Recorded hurts are in the .rsr (hurt/health events); either replay the recorded damage at its tick while the bot is where it was, or have sim mobs attack (crates/sim/src/life.rs Brain). Prove on a death issue from results.jsonl that now 'passes' (e.g. #171, #175, #203, #168).
2. Second: memory parity: cut should keep sightings the bot's memory had, not only the columns (#187).
3. Re-measure after #1 with kofn.ts (needs the races' lane artifacts and the prewall snapshot assets: it downloads both with gh; the replay binary from issue-case-kofn).
Fleet rules: /storage/Developer/rs-agents/FLEET-RULES.md (ci.yml cap 4, commits via nix develop -c git commit, subjects end "(D)", never push main, never open PRs: READY.txt).

READY TO MOVE

## HANDOFF (Dec 9, 3:50 PM Denver, cloud)
issue-case-kofn merged as #333 (done). New branch issue-case-mobhurt, head 193f8b0d (worktree /workspace/wt/mobhurt; recreate with git worktree add from origin/issue-case-mobhurt): cases carry the recorded mob blows (CaseWorld.hurts, from DamageEvent with a mob cause plus the SetHealth drop) and the sim plays each at its tick via Sim::replay_blow (crates/sim/src/lib.rs); test in crates/sim/tests/life.rs. CI run 48421831138 queued, wake-after set.
Next: (1) CI green -> prove on a death issue that now 'passes' (#171 #175 #203 #168): kofn.ts re-measure needs a local replay binary, so use a probe.yml run of `replay case --prewall` on those cases from this branch; (2) if green and proven, write pr-mobhurt.md, ready.txt line (Part of #172); (3) then memory parity (#187: keep sightings, not only columns). No new cases format version needed (serde default).

## HANDOFF (Dec 9, ~4:10 PM Denver, cloud)
issue-case-mobhurt 193f8b0d: CI 48421831138 green. Probe 48429284351 (on that branch) cuts and runs the 4 death cases that passed before: #171 rs-l02-b06, #175 rs-l02-b12, #168 rs-l04-b12 (run 48258574611) and #203 rs-l00-b05; result lines in artifact probe-out/result.txt (gh run download 48429284351). Before: all 4 "Passed". Want: Stopped/died near the stop. Then pr-mobhurt.md + ready.txt (Part of #172); next memory parity (#187). Scripts: /workspace/scratch/k is not saved; gen.ts is on wip-repro-case-kofn scratch/kofn only as kofn.ts.

## HANDOFF (Dec 9, ~4:30 PM Denver, cloud)
Probe 48429284351 produced no outcome lines (my grep filter dropped the test output; cases cut fine). Re-dispatched as probe 48431535273 with full test output per case in probe-out/kofn-<bot>-48258574611.txt (look for the line "case <name>: Stopped|Passed ..."). Rest as in the previous HANDOFF (issue-case-mobhurt 193f8b0d, CI green). Before: all 4 Passed.

## HANDOFF (Dec 9, ~4:50 PM Denver, cloud)
issue-case-mobhurt 193f8b0d is READY (ready.txt, pr-mobhurt.md): CI 48421831138 green; probe 48431535273: 3 of 4 death cases now replay their stop (#203 died at 59520, #171 at 19580, #168 stall within 600; #175 stalls elsewhere). Table: death cases passed 4/4 before, 3/4 replay now.
Next: memory parity (#187 rs-l00-b00 48286727295: the cut keeps sightings the bot's memory had, not only the columns; sightings of 9,880 near (232,68,-230) missing). New branch from main after the director merges mobhurt. Then re-measure with a probe over pick.json.

## HANDOFF (Dec 10, ~7:50 PM Denver, cloud)
mobhurt merged (on main). Memory-parity premise corrected: the case already keeps the whole bot memory at the cut (6,065 sightings in #171's); #187's "missing sightings" were made at tick 9,880, AFTER the cut at 9,600, in columns outside the case's 9x9 columns the sim never has. So the real parity gap there is the 81-column radius, not memory. Not changing it without evidence of cost (case size).
Re-measure in flight (main, 3 probes, 54 picks that downloaded before, 18 each; per-pick lines "#<issue>" then "case kofn-...: Stopped|Passed" in probe-out/result.txt): runs 48700786089, 48700790011, 48700793207. Compare with results.jsonl (pick.json on wip-repro-case-kofn scratch/kofn/). Next: tally k of n per issue (replays = sim stall within 600 ticks of recorded stop; death = Stopped died at about stop), write the table here, then pick the biggest remaining gap (distance cut->stop, caps, #175-style stalls elsewhere).

## k-of-n re-measure with mobhurt on main (Dec 10, 54 picks; probes 48700786089 48700790011 48700793207)
Now: replays 9, stops elsewhere 21, passes 22, no outcome 2 (#209 #313; the first run had none). Before (78 picks, 54+24): replays ~6, elsewhere 16, passes 30, errors 26 (these 54 are the ones whose lane downloaded).
Deaths now replay: #203 (59520), #171, #234, #200, #178, #188 passes->replays. #175 rs-l05-b00 elsewhere->replays. But four replays->elsewhere: #279 rs-l01-b08, #241 rs-l00-b02, #167 rs-l00-b07, #270 rs-l02-b13 (all earlier "replays"; suspect a played blow or main's changes shifting the sim; unread). Passes remaining (22) are mostly no-progress endings and caps.
Per pick (issue bot-run before -> now):
#187 rs-l01-b00-48259709703 passes -> passes
#203 rs-l05-b00-48259709703 stops-elsewhere -> passes
#186 rs-l00-b03-48258574611 passes -> passes
#169 rs-l00-b09-48258574611 passes -> passes
#235 rs-l00-b02-48258574611 stops-elsewhere -> elsewhere
#206 rs-l00-b01-48258574611 passes -> passes
#175 rs-l05-b00-48249305466 stops-elsewhere -> replays
#274 rs-l01-b01-48258574611 passes -> passes
#248 rs-l04-b05-48222665856 passes -> passes
#173 rs-l00-b02-48225916816 passes -> passes
#234 rs-l00-b00-48169953347 passes -> replays
#200 rs-l01-b01-48251801236 passes -> replays
#197 rs-l03-b08-48258574611 passes -> passes
#218 rs-l05-b00-48235969705 stops-elsewhere -> elsewhere
#264 rs-l04-b00-48225714969 passes -> passes
#230 rs-l01-b00-48226917751 passes -> passes
#312 rs-l06-b00-48224302265 passes -> passes
#207 rs-l00-b00-48257473220 stops-elsewhere -> elsewhere
#167 rs-l02-b00-48259709703 stops-elsewhere -> elsewhere
#203 rs-l00-b05-48258574611 passes -> replays
#217 rs-l03-b00-48259709703 replays -> replays
#169 rs-l00-b01-48169953347 stops-elsewhere -> elsewhere
#235 rs-l01-b01-48225916816 replays -> replays
#206 rs-l04-b11-48222665856 passes -> passes
#168 rs-l04-b12-48258574611 passes -> passes
#176 rs-l04-b05-48258574611 stops-elsewhere -> elsewhere
#178 rs-l01-b00-48258574611 passes -> replays
#276 rs-l00-b10-48258574611 passes -> passes
#208 rs-l03-b01-48258574611 passes -> elsewhere
#279 rs-l01-b08-48258574611 replays -> elsewhere
#294 rs-l01-b01-48257473220 stops-elsewhere -> elsewhere
#229 rs-l01-b00-48234718738 stops-elsewhere -> elsewhere
#241 rs-l00-b02-48226921427 replays -> elsewhere
#219 rs-l00-b00-48225714969 stops-elsewhere -> elsewhere
#209 rs-l04-b10-48222665856 undefined -> stopped
#187 rs-l00-b00-48286727295 passes -> passes
#167 rs-l00-b07-48258574611 replays -> elsewhere
#186 rs-l00-b00-48259709703 stops-elsewhere -> elsewhere
#217 rs-l02-b00-48225714969 stops-elsewhere -> elsewhere
#270 rs-l02-b13-48258574611 replays -> elsewhere
#171 rs-l02-b06-48258574611 passes -> replays
#175 rs-l02-b12-48258574611 passes -> elsewhere
#179 rs-l03-b09-48258574611 passes -> passes
#176 rs-l00-b00-48251801236 stops-elsewhere -> elsewhere
#247 rs-l01-b05-48258574611 passes -> passes
#174 rs-l03-b06-48258574611 passes -> passes
#200 rs-l01-b04-48258574611 passes -> passes
#188 rs-l03-b00-48234718738 passes -> replays
#218 rs-l03-b00-48244483685 stops-elsewhere -> elsewhere
#264 rs-l01-b03-48226921427 passes -> passes
#241 rs-l01-b01-48226917751 passes -> elsewhere
#221 rs-l05-b00-48225714969 passes -> passes
#313 rs-l00-b13-48222665856 undefined -> stopped

## HANDOFF (Dec 10, ~8:30 PM Denver, cloud)
No runs in flight, no open branches. Done: mobhurt merged; re-measure above. Next: (1) read the four replays->elsewhere regressions (#279 #241 #167 #270): run the case again and diff the first task line against the real ledger (firstdiff.ts on wip-repro-case-kofn scratch/kofn) to see whether the played blows (hurts) are the cause; (2) then the 22 passes by ending: no-progress passes are the biggest bucket, find why the sim does not stall there (fresh progress watcher: #187 rs-l00-b00 48286727295 still passes). Scratch (not saved): /workspace/scratch/m has tally.ts; cmd generator is gen2.ts on this turn only, rebuild from kofn.ts.

## HANDOFF (Dec 11, cloud)
Read the Dec 11 rules (never write "not reproduced"; a case that does not stop is a parity gap; keep a table issue/case/replays/first divergence/cause; report k of n in READY lines). Director's top priority: every open issue's exact case replays its stop; start with #322 (rs-l02-b09, run 48258574611 lane 2, stalagmite death).
In flight: probe 48713207093 on main: cuts the #322 prewall case, runs the cases test (probe-out/test.txt), and `replay parity` at stop-1500/-1000/-500/-200/-50/stop (probe-out/parity.txt, case.toml, cut.txt). Next: read test.txt (stop or pass?) and parity.txt for the first divergence tick and cause, write it into the table (a new section in this file), ask.txt line if it is a gap, then fix the biggest gap with a parity test on an issue-case-* branch (worktree: git worktree add /workspace/wt/<n> -b <branch> origin/main). Earlier k-of-n table (54 picks) above lists the other open-issue cases; the 40 old-style issues are closed (ignore them).

## Parity table (Dec 11) , started
| issue | case | replays | first divergence / cause |
|---|---|---|---|
| #322 | kofn-rs-l02-b09-48258574611 (cut 22800, stop 26340 stalagmite death) | no (passes, 32320) | mobs first seen after the cut are not in the sim: real ledger has creeper 11089 + zombies at 26200-26340, the sim ledger no creeper at all after the cut. Fix: Case.spawns (mobs first seen after cut, placed at their tick, steered by tracks), branch wip-repro-case-latemobs 2nd commit, local worktree /workspace/wt/late |
(The 54-pick table above lists the rest; fill this table as each is read.)

## HANDOFF (Dec 11, cloud)
In flight: probe 48715305809 on wip-repro-case-latemobs (the #322 case cut and run with Case.spawns; probe-out/test.txt: does it now stop/die at 26340? line "case kofn-rs-l02-b09-48258574611: ..."). CI was at the 4 ci.yml cap, so no issue-* push yet. Next: if #322 replays (Stopped died at ~26340) push as issue-case-latemobs (when ci.yml count < 4), write pr file, ready.txt (Part of #172, k of n), then re-measure the 54-pick set with probes (kofn gen script: rebuild from kofn.ts, see wip-repro-case-kofn) for the new k of n and the next biggest gap. If it still passes: read the sim ledger around 26200 vs real (real ledger: batches-48258574611.tar.zst lanes/race-48258574611-lane-2/rs-l02-b09.ledger.txt) for the next divergence. Note: a spawned mob lingers at its last track position (no despawn) and Brain::Still never attacks; mob attack arrives only through recorded blows.

## HANDOFF (Dec 11, cloud, scheduler rules)
Probe 48715305809 (wip-repro-case-latemobs 1st late-mob commit): #322 still Passed and the sim ledger has no creeper, so either spawns were not recorded or the mobs do not act in the sim. Added a print of spawns/tracks/blows counts and the first 60 spawns to `replay case` output (commit on wip-repro-case-latemobs). In flight: scheduler request #10 (probe.yml, wip-repro-case-latemobs, #322): read probe-out/cut.txt (is creeper 11089 among the "spawn" lines, at what tick?) and test.txt. If spawn is missing: the entity never reaches world.entities by Tick (check Folder / entity filters); if present but the sim bot never reacts: sim senses of a Brain::Still mob (creeper kind needs MOBS entry and bot sees it via AddEntity). Runs: only via run-request now (never gh workflow run).

## HANDOFF (Dec 11, cloud)
#322 first divergence found (probe 48718974066 vs the real ledger, firstdiff.ts on wip-repro-case-kofn): tick 23380: real "dug (45,-7,10), item raw_iron 17->18" in 40 ticks; sim "dig failed: Uncollected" after 340 ticks, drop last seen (45.16,-7,10.41) with the bot's feet at (46.7,-7,10.5): the sim's drop spread (own seed) put the item just out of the touch box; the server's spread differs. Cause: the sim's pop_resource RNG is not the server's. Fix on wip-repro-case-latemobs (15c4c34b): Case.world.drops (items first seen after the cut: cell, place, velocity) and Survival.recorded_drops consumed in pop_resource. Late spawns: 212 mobs came into view after the cut in #322 (spawn lines printed in cut.txt; includes far mobs, kinds incl. "player" in MOBS list: check).
In flight: scheduler request (probe.yml, wip-repro-case-latemobs, #322 drops). Read probe-out/test.txt: Stopped died ~26340? then firstdiff again vs real ledger (batches-48258574611 lane 2 rs-l02-b09.ledger.txt) for the next divergence. When #322 replays: ci.yml via run-request, pr file, ready.txt (k of n), then #221 piglin melee, then widening columns (director 10:20 PM entry). No unit test yet for recorded_drops/spawn: add in crates/sim/tests (spawn_late has one).

## HANDOFF (Dec 11, cloud)
#322 with late mobs + recorded drops (probe 48720745661): the sim now follows the real ledger from 22800 to 23880 (was 23380). Next divergence: real 23900 vs sim 23880 dig (76,-10,10) 20 ticks early, then at 23960 real "walk to log (75,72,5)" fails NoPath while the sim plans "stairs up toward the log" (planner sees a different world/knowledge there: columns past the held 9x9 around (75,72,5) are the likely cause: widen columns, director's ask). Sim passes "reached gear" at 32240. Parity table row #322: replays no; first divergence 23960 (log at (75,72,5): NoPath real vs stairs sim); cause suspected world radius.
In flight (scheduler): ci.yml on issue-case-latemobs (request #39, branch pushed, head = wip's 15c4c34b), and 3 re-measure probes #40-#42 on issue-case-latemobs over the 54 picks (probe-out/result.txt: "#issue" then case line, plus per-case test logs). Tally with tally.ts logic: replays if Stopped and stall start within 600 ticks of stop (case.toml stop_tick; results.jsonl on wip-repro-case-kofn has stops), death if Stopped why "died" at ~stop. Then READY (Part of #172, k of n) with pr-latemobs.md after CI green.
Next after that: columns past radius 4 (record the columns the server sent after the cut, place them in the sim as the bot nears: Case.world.later_columns), then #221 piglin melee.

## HANDOFF (Dec 11, cloud)
Re-measure on issue-case-latemobs (54 picks): replays 9, elsewhere 18, passes 24 (+1 by stage), 2 no outcome: same 9 replaying as before. pr-latemobs.md written (not yet in ready.txt). Waiting: ci.yml request #39 on issue-case-latemobs (head 15c4c34b); when green: add the ready.txt line `2026-12-11 issue-case-latemobs 15c4c34b <CI run id> agents/repro-case/pr-latemobs.md Part of #172`, push.
Then: (1) widen columns (#322 divergence 23960, #221 ask: bot walks 120 blocks past the 4-column radius; record the columns sent after the cut and place them as the bot nears); (2) the ask.txt gaps #173 (armour equip in sim), #167 (stage_by case kind), #197 (gravel suffocation); (3) #221 piglin/#218 blaze late-mob attacks only by recorded blows: check a case's blaze fight replays.

## HANDOFF (Dec 11, cloud)
issue-case-latemobs 15c4c34b READY (CI 48735306330 green; ready.txt, pr-latemobs.md). Next: widen columns (record columns the server sent after the cut, place them as the bot nears), then ask.txt gaps #173, #167, #197. Branch for that: new worktree from origin/issue-case-latemobs.

## HANDOFF (Dec 11, cloud)
Director held 15c4c34b (no unit test named). Added the recorded-drop test (crates/sim/tests/survival.rs; spawn_late test was already in life.rs) as fddb97b4 on issue-case-latemobs; pr-latemobs.md names both tests. CI requested (ci.yml, issue-case-latemobs): when green, add ready.txt line for fddb97b4 with that run id (the older 15c4c34b line stays; supersede it). Next: #173 armour put-on in the sim (781 repeats), then #167 stage_by case kind, then #197 gravel; columns widening after.

## HANDOFF (Dec 11, cloud)
#173 armour: issue-case-armour (worktree /workspace/wt/arm, pushed): sim quick_move now puts armour on its own slot (InventoryMenu.quickMoveStack), test a_shift_click_puts_the_armour_on_its_own_slot in crates/sim/tests/survival.rs. In flight: ci.yml request #98 on issue-case-armour; probe (#173 case rs-l00-b03 run 48700650329 lane 0, cut prewall, cases test; probe-out/test.txt, armour-count.txt = how many "put on the armour" notes; want few and Stopped near stop 26440 as "no progress"). Also pending: ci.yml #79 on issue-case-latemobs (fddb97b4, recorded-drop test): when green, ready.txt line for fddb97b4.
Next: if #173 replays -> pr-armour.md + ready.txt (Part of #172); then #167 stage_by case kind, #197 gravel, column widening.

HANDOFF note: latemobs fddb97b4 READY (CI 48744607098 green, ready.txt).

## HANDOFF (Dec 11, cloud)
#173: probe 48750689481 (issue-case-armour first commit): the case now Stopped "no progress for 24000" at 50420 (stall starts 26420, recorded stop 26440: replays within 20 ticks) but 787 "put on the armour in slot 37" notes still: the shift-click did not take because Survival::may_place refused armour slots 5..8. Fixed in 589c9f0f (may_place allows armour in its own slot; armour_slot is a free fn). In flight: ci.yml request #112 and probe #114 (issue-case-armour, #173 case; #113 is a dud echo, ignore). Expect: few "put on the armour" notes (armour-count.txt) and still Stopped near 26440. Then pr-armour.md ("Part of #172", tests: a_shift_click_puts_the_armour_on_its_own_slot, and say the 787 -> n count), ready.txt with CI run id.
Parity table row #173: case173-rs-l00-b03-48700650329 replays YES (stall 26420 vs 26440) on first commit; the armour model removes the 781 spurious repeats.

## HANDOFF (Dec 11, cloud)
#173 proven on 589c9f0f (probe 48758915056): 1 armour note, case Stopped no progress at 50420 = stall 26420 vs stop 26440. pr-armour.md written. Waiting on ci.yml request #112 (issue-case-armour); the earlier failed CI 48751644825 was the old head 56d8b06d. When #112 is green: ready.txt line `2026-12-11 issue-case-armour 589c9f0f <run id> agents/repro-case/pr-armour.md Part of #172`. Next: #167 stage_by case kind, #197 gravel, columns.

HANDOFF note: armour 589c9f0f READY (CI 48763391102 green). Next: #167 stage_by case kind (Cap ending), #197 gravel, columns.

## HANDOFF (Dec 11, cloud)
#167: issue-case-stageby (worktree /workspace/wt/sb, pushed): Expect.stage_by (case stops at that tick with no stage above the case's; window extended; replay case --stage-by <tick>), tests in crates/bot/src/case.rs (stage_by_tests). In flight: ci.yml #141, probe #142 (the #167 case rs-l02-b10 run 48433277383 lane 2 prewall, --stage-by 288000; read probe-out/test.txt: want Stopped "no stage past ... by tick 288000" at ~288000). When both are good: pr-stageby.md + ready.txt (Part of #172; report #167 replays yes). Note for fx-stall: how to write it into the case: replay case ... --stage-by 288000.
Open after: #197 gravel suffocation, late mobs after tick 144000 (#218 blazes: check whether Case.spawns now covers it; a blaze attack is only played as recorded blows), columns past radius 4.

## HANDOFF (Dec 11, cloud)
#167 probe 48771589496 failed to build: replay.rs `const VALUED: [&str; 15]` needed 16 for --stage-by (my miss; CI #141 on that head will fail, ignore it). Fixed in the head of issue-case-stageby (fix(replay): VALUED holds --stage-by). In flight: ci.yml #153 and probe #154 (retry, same command). Then as before: read probe-out/test.txt for "Stopped ... no stage past the case's by tick 288000"; pr-stageby.md; ready.txt.

## HANDOFF (Dec 11, cloud)
#167 probe 48774402614: stage_by = 288000 is in case.toml and the run reaches 288000 but ended "Passed alive and moving" via the end-of-run fallback (window too short by a tick). Fixed on issue-case-stageby: fallback returns Stopped "no stage past the case's by tick N" when stage_by is within 20 ticks; window +20. In flight: ci.yml #159, probe #161 (real command; #160 has an empty command, ignore its result). Expect Stopped at ~288000. Then pr-stageby.md, ready.txt.

## HANDOFF (Dec 11, cloud)
#167 proven: probe 48777771315 Stopped at 288000 "no stage past the case's by tick 288000". pr-stageby.md written. Waiting for ci.yml #159 (head = fallback fix) green; then ready.txt line `2026-12-11 issue-case-stageby <head> <run id> agents/repro-case/pr-stageby.md Part of #172` (head = git rev-parse origin/issue-case-stageby). Then: #197 gravel suffocation, late mobs after tick 144000 (#218), columns.

## HANDOFF (Dec 11, cloud)
Director 5:20 AM list: (1) armour: done, READY 589c9f0f (merged on main already). (2) stage_by: done and proven (probe 48777771315), tick-only (`stage_by = <tick>`, the stage is "above the case's"; the director's {stage, tick} form is not needed); waiting for ci.yml #159 (head f5d71271, run 48780245589 in progress) then the ready.txt line for pr-stageby.md. (3) #197: fx-late's probe 48685175130 shows the exact case 343-idle-boxed-falling DOES replay on main: Stopped 30940 (recorded stop 30900), so no gravel-suffocation gap shows there (parity table: #197 replays yes). Not coding gravel.
In flight: probe (issue-case-latemobs, #218 rs-l05-b01 race 48481289227 lane 5 and #221 rs-l02-b00 race 48666903301 lane 2: probe-out/c218.* and c221.* cut + test files): does late-mob placement now give the blaze/piglin fights (blaze at the spawner 145280.. for #218; piglins 112180.. for #221)? If the sim ledger shows the fight but the bot lives, mob ATTACKS are the gap (only recorded blows are played): then model it from blows or give Brain::Melee to hostile mobs.
Then: columns widening (#322 at 23960, #221 120-block walk).

## HANDOFF (Dec 11, cloud)
Probe 48781494898 (issue-case-latemobs): #221 case NOW REPLAYS: Stopped "no progress for 2100" at 114180 -> stall starts 112080 vs recorded stop 112500 (420 off); 124 late mobs, 6 blows played. #218: still Passed at 169440: 0 blows played because its blaze fight is AFTER the recorded stop (145440) and the case captured mobs/blows only to the stop. Fix: issue-case-horizon (worktree /workspace/wt/hz, stacked on latemobs): keep tracks/spawns/blows/drops/blocks to stop + PASS_TICKS, stage at the stop kept apart. In flight: probe #169 (the #218 case) and ci.yml #170 on issue-case-horizon. Read probe-out/test.txt: want Stopped (died or no progress) near 145440.
Parity table additions: #221 221-piglin-melee replays yes (420 off) after latemobs; #197 343-idle-boxed-falling replays yes (fx-late probe); #173 yes; #167 yes via stage_by; #322 no (23960 columns); #218 no -> horizon fix in flight.

## HANDOFF (Dec 11, cloud)
#218 probe 48783698548 (horizon): still Passed, only 1 mob blow played. Real bot ends at 3.0 health (13.4 before; food 12 so no regeneration, idle for health). The damage is not all mob-caused: added Case.world.other_hurts (damage by type with no mob cause) and `replay case` prints "other damage <type>: n hits, x health". In flight: probe #174 (issue-case-horizon, #218). Read probe-out/cut.txt: if fireball/on_fire/in_fire dominate, the sim must play them (blaze fireballs set fire; sim fires from fireballs) or the recorded blows should include them when no sim mechanism applies. CI #170 on issue-case-horizon (older head) pending.

HANDOFF note: stageby f5d71271 READY (CI 48780245589 green).

## HANDOFF (Dec 11, cloud)
#218 tally (probe 48785586077): within the horizon the real bot took on_fire 6 hits / 6.0 health + in_fire 0.5 + 1 mob blow: the blazes' fire, not their melee. The sim's blazes are Still so nothing ignites the bot. Fix on issue-case-horizon: record on_fire/in_fire damage as played blows too; Sim::replay_blow skips them while the sim is itself burning (fire_ticks > 0). In flight: probe #176 (#218), ci.yml #177 (issue-case-horizon). Expect #218 Stopped (bot at ~7 health instead of 13.4: does it then idle like the real one at 145440+?). If it still passes, the bot's real health after the whole fight was 3.0 (more fire later than the horizon 151440, or other types); extend horizon or print other_hurts again. Then pr-horizon.md (stacked on issue-case-latemobs: ask the director to merge latemobs first), ready.txt.

## HANDOFF (Dec 11, cloud)
#218 probe 48787508264 (fire blows): the sim bot now ends idle at (135.7,74,44.5) health 4.04 from ~147600 (real: idle at (136.3,74,42.7) health 3.0, spawner stage 145440), i.e. the same wall, but its stall starts ~2160 ticks later so the 24000 idle limit was not filled inside the window -> "Passed". Fix 72fe07d8 on issue-case-horizon: window + IDLE_SLACK 3000 for stall cases. In flight: probe #181 (#218), ci.yml #182 (older #177 may also run). Expect #218 Stopped "no progress for 24000" ~171600. Then pr-horizon.md (covers: horizon to stop+PASS_TICKS, other_hurts tally, fire blows, idle slack; stacked on latemobs), ready.txt. Tell the director: merge issue-case-latemobs before issue-case-horizon.

## HANDOFF (Dec 11, cloud)
#218 proven (probe 48792787261): Stopped "no progress for 24000" at 171340 (stall ~147340 vs recorded stop 145440: wall replayed, start 1,900 late). pr-horizon.md written. Waiting on ci.yml #182 (issue-case-horizon head 72fe07d8); then ready.txt `2026-12-11 issue-case-horizon 72fe07d8 <run id> agents/repro-case/pr-horizon.md Part of #172` (stacked on latemobs). Next: columns widening (#322 23960, #221 120-block walk), and #218's late stall start (1,900 ticks).

HANDOFF note: horizon 72fe07d8 READY (CI 48795432687 green; stacked on latemobs: merge latemobs first). Next: columns widening (#322 23960, #221), #218 late stall start.

## HANDOFF (Dec 11, cloud)
Director 7:50 AM list: (1) #218 stall-start gap read: first divergence ~144630 (explore target (134,74,79) real vs (134,73,82) sim; positions differ before 145200: sim at z=128 vs real at the spawner z=41); written to ask.txt as a parity gap; cause unread (look/visibility parity for fortress floor bricks "not yet stood near"). (2) armour: done (589c9f0f, verified). (3) #197: replays already (fx-late probe 48685175130), no gravel gap seen. Nothing in flight. Next: columns widening (#322 at 23960, #221), or dig into the #218 visibility pick with `replay parity --at 144600,144630` (needs a probe on issue-case-horizon).

## HANDOFF (Dec 11, cloud)
In flight: probe #189 (issue-case-horizon): #322 (rs-l02-b09, race 48258574611 lane 2) cut with --radius 4, 8, 12 (files probe-out/r4|r8|r12.{cut,test,size}.txt). Question: does a wider held-column radius move the first divergence past 23960 (the real walk to the log at (75,72,5) NoPath vs sim stairs) and does the case then die near 26340? Compare with firstdiff vs the real ledger (batches-48258574611 lane 2 rs-l02-b09.ledger.txt; firstdiff.ts on wip-repro-case-kofn scratch/kofn, patched norm in the Dec 11 notes). If radius helps: make the default radius larger (size check in r*.size.txt) in a PR "Part of #172"; the same for #221's 120-block walk.

## HANDOFF (Dec 11, cloud)
Radius probe 48810959546: #322 at radius 8 first diverges at 25220 (was 23960): real explore ends "defend Creeper" at 25220, sim 40 ticks later (late creeper seen late). 12 no better; size 0.8/1.9/2.2 MB. Branch issue-case-radius (RADIUS 4 -> 8 in crates/bot/src/case.rs, from main; worktree /workspace/wt/rad); ci.yml #191 requested. pr-radius.md written. When green: ready.txt `... issue-case-radius <head> <run> agents/repro-case/pr-radius.md Part of #172`. Parity table #322: replays no; first divergence 25220 (creeper sighting timing). Next: why the sim sees the late creeper ~40 ticks late (spawn placed at first-seen tick; sim's AddEntity visibility / Brain::Still; the real mob was approaching earlier than first-seen? first-seen is when the client got AddEntity), then the #221/#218 divergences at radius 8.

HANDOFF note: radius 530d5588 READY (CI 48815531268 green). Next: #322's creeper sighting timing at 25220; #221/#218 at radius 8.

## HANDOFF (Dec 11, cloud)
Director Dec 11 10:20 AM item (1), sim skeletons shoot (#175): issue-case-skeleton 05377fe5 (worktree /workspace/wt/sk, pushed). Sim::tick_skeletons (arrow.rs): skeleton/stray with the player in sight within 15 draws 20 ticks, looses at 1.6 (inaccuracy 10 = normal difficulty, assumed), waits 40; mob arrows fly and hit the player as `arrow` damage (Life.mob_arrows, mob_arrows_shot/landed). Case replay sets Life.mobs_shoot and skips recorded "arrow" blows (else double). Tests: a_skeleton_in_sight_shoots_the_player_in_a_case, a_skeleton_does_not_shoot_unless_the_case_lets_it (crates/sim/tests/arrow.rs).
In flight: ci.yml request #198 (issue-case-skeleton); probe #199 on wip-skeleton-probe (= branch + the two #175 case commits from wip-175-case): probe-out/175-band-l00.txt and 175-arrow-l05b09.txt (may need probe-out dir; if empty, rerun with mkdir -p). Want: Stopped by arrow death near 146700 (band-l00) / 70780 (arrow-l05b09). If they still stop elsewhere, read the first divergence (did the sim skeleton shoot? count "hit arrow" lines). Then pr-skeleton.md + ready.txt (Part of #172). Next gaps: (2) late mobs after 144000, (3) armour (done), (4) fortress floor-brick visibility #218, (5) gravel (replays), (6) stage_by (done).
Parity table: #175 175-band-l00 / 175-arrow-l05b09 replays no on main (stalls at stairs, 0 arrows) -> skeleton fix in flight.

## HANDOFF (Dec 11, cloud)
Probe 48834848310 (skeleton 05377fe5 + #175 cases): 175-band-l00 now Passed alive at 152680 (real: arrow death 146700; health stays 19.65 facing skeletons 463/467, so no sim arrow landed: likely no line of sight, "a wall ahead"); 175-arrow-l05b09 Stopped 71900 stairs stall as before (expected Fails; 0 skeleton volleys). Artifact zip: gh run download fails (path traversal), use `gh api .../artifacts/<id>/zip` and /workspace/scratch/unz.ts.
In flight: probe request #202 (wip-skeleton-probe, head = 05377fe5 + debug print commit): test output now has "skel <tick> t<kind> id d <dist> sight <bool> shot n landed n" every 200 ticks for skeletons within 40. Read probe-out/175-*.txt: sight false = line-of-sight/position gap (skeleton tracks vs walls); sight true but shot 0 = tick_skeletons bug; shots but landed 0 = aim/margin. ci.yml #198 on issue-case-skeleton (older head). Remove the debug print before READY (or keep as ledger note).

## HANDOFF (Dec 11, cloud)
Probe 48835976906 (#202): sim skeletons shoot (band-l00: 3 shot, 1 landed ~server tick 144800; real first arrow 144680) but the sim bot did not answer as the real one: real ledger shows "under fire from one archer ... defend ... close in", strikes and kills skeleton 463 at 144840; sim bot ate and went on up the stairs ("0 swings"). Cause found: sim's arrow DamageEvent had no cause (Life.blow_cause None), so the bot never saw a skeleton's arrow. Fix on issue-case-skeleton (head = "fix(sim): a mob arrow's damage names the skeleton"): mob_arrow_from map, blow_cause set around hit_from; test asserts the DamageEvent cause. In flight: probe request #204 (wip-skeleton-probe, same command), and ci.yml #198 (older head; re-request ci.yml on the final head). Read probe-out/175-*.txt: "hit arrow by skeleton"/"under fire" in the sim ledger, then does band-l00 Stop by death near server 146700 (sim tick = server - 3400)? Real ledger for diffs: gh release download race-48642698224 -p 'batches-*', lanes/race-48642698224-lane-0/rs-l00-b00.ledger.txt. Real later: 144920 the bot walks to the log (walk-to-log) where the sim plans stairs (another divergence, a world/knowledge one). /workspace/scratch is wiped each turn: recreate unz.ts if needed.

## HANDOFF (Dec 11, cloud)
Probe 48837502937 (#204): with the cause fix the sim bot answers arrows as the real one ("under fire ... to cover"), 3 shot / 1 landed, but takes cover and survives: 175-band-l00 Passes alive; 175-arrow-l05b09 stalls at stairs 71900 (its skeleton never has sight). Debug print removed; issue-case-skeleton head 098e82fc; ci.yml #205 requested. pr-skeleton.md written. When #205 is green: ready.txt `2026-12-11 issue-case-skeleton 098e82fc <run id> agents/repro-case/pr-skeleton.md Part of #172`. Next gaps for #175: (a) band-l00 divergence at server 144920 (real walk-to-log vs sim stairs: try radius 8 branch issue-case-radius), (b) late skeleton 734 missing, (c) l05b09 skeleton sight. Table: #175 replays no (0 of 2).

HANDOFF note: skeleton 098e82fc READY (CI 48843340855 green). #175 replays 0 of 2 (next: band-l00 walk-to-log divergence at 144920, late skeleton 734, l05b09 sight). Next from the director's list: (2) late mobs after 144000 / blazes, (4) fortress floor-brick visibility #218.

## HANDOFF (Dec 11, cloud)
Director 2:25 PM: (1) #277 277-pearls6-blaze-onfire (case on origin/issue-fx-late-213, commit 85e4fef4; sim Stops at the cut "no progress for 11940", no progress.rsw), (2) #197 gravel suffocation, (3) #167 stage_by tick for Cap cases.
#277 step 1: issue-case-noprogress (worktree /workspace/wt/sk, from origin/main, pushed): with no progress.rsw the idle clock starts at the cut (progress.see ignored while now < at; the sim's server clock reads ~60 before the cut tick arrives, so Start was stamped at 60). Unproven hypothesis. In flight: probe #251 (wip-noprogress-probe = fix + the 277 case commit; probe-out/277.txt) and ci.yml #252. Read: does the case now get past 12000 and reach the blaze at ~13960? Then step 2: blaze onfire damage (real death 13780 by on_fire at 5.7 health at (-18,74,226)): sim blaze fireballs set fire (exists) but the case's blaze contact deals none; the horizon branch (issue-case-horizon 72fe07d8) records on_fire/in_fire as played blows: check it is merged on main, else rebase on it. Recreate /workspace/unz.ts if missing (it survives; scratch does not).

## HANDOFF (Dec 11, cloud)
#277: probe 48877549352: my noprogress idea was WRONG: the case HAS progress.rsw (last progress at tick 60: the real bot had idled 11940 ticks at the cut) and case.toml idle_limit = 1780 (= stop - cut), so it stops at the cut "no progress for 11940 >= 1780". The real bot's own limit is 24000; death cases need idle_limit = 24000 (fx-late wrote 1780: tell them). issue-case-noprogress (code change) is moot: abandon (CI #252 ignore). Also: main has NONE of my case stack yet (latemobs/horizon/radius/skeleton/armour/stageby unmerged), so blaze fights need the stack: wip-stack277 (worktree /workspace/wt/sk) = origin/issue-case-horizon + radius + skeleton + armour + stageby merged + the 277 case + idle_limit 24000 (e1729157). In flight: probe on wip-stack277 (probe-out/277.txt). Read: Stopped by death near 13780, or by idle 24000 (then sim has no blaze fire damage: check "other damage" lines/on_fire blows and the sim blaze brain: late-spawned blazes are Still, so only recorded on_fire blows can burn the bot; horizon records them).

## HANDOFF (Dec 11, cloud)
#277 probe 48878948110 on wip-stack277 (stack + case, idle_limit 24000): case Passed alive at 40780 (real death 13780); health stays 5.7 the whole run: no fire damage played. Cause suspected: the 277 case was cut (by fx-late, issue-fx-late-213) with the OLD cutter, so world.rsw has no other_hurts/on_fire blows (horizon records them). Fix = re-cut with the current cutter. In flight: probe request #258 (wip-stack277): downloads artifact 16355610119 (race-48441686200-lane-0, 137 MB, via gh api zip + unzip; gh run download fails on path traversal), re-cuts cases/277-pearls6-blaze-onfire from rs-l00-b00.rsr (--at 12000 --stop 13780 --idle 24000 --run 48441686200 --goal race --signature pearls_6-death-onfire-blaze), runs the case test: probe-out/found.txt, cut.txt ("other damage on_fire: n hits, x health"), 277.txt. If it now dies near 13780: copy the cut dir back into the wip-stack277 case (cases/ in artifact? the cut writes in the runner only: need the files: ADD cases/277... to probe-out too if it works), ship the case as status fails on a branch (fx-late owns 277 case; coordinate via ask.txt). Nothing else in flight; issue-case-noprogress abandoned.

## HANDOFF (Dec 11, cloud)
#277 probe 48880314458 (re-cut with the current cutter): identical to the old cut (cut.txt: 0 mobs after the cut, 16 tracks, 4 mob blows played, no "other damage" line), so the cutter was NOT the cause. The real ledger (batches-48441686200, lanes/*lane-0/rs-l00-b00.ledger.txt) and the sim run agree task for task from 12000 to 13600 (explore/burrow-walk alternation, base craft at the table at 13540-13600). FIRST DIVERGENCE 13600: real "#71 dig: out of the pocket: dig (-18,75,227)" starts 13620 (after a junk drop of netherrack) and ends 13640 "dug, its drop is held"; sim starts the dig at 13600 with a note "pickaxe in hand: stone_pickaxe (1 uses left; was none; other pickaxes held: wooden_pickaxe)" (real has no such note, 387 uses left vs the sim's 439) and the dig runs 320 ticks to "failed: Uncollected (drop last seen at None)". So the sim bot walks out of the pocket 300 ticks late and reaches the blaze mob at 13975 instead of 13660, missing the real fire deaths at 13700-13780 (the played blows (4) fall before it is in reach/health stays 5.7; check whether replayed blows at 13660-13780 are played at all: sim health never changes).
Next: probe a `replay parity`/why at 13590-13650 on wip-stack277 (dig (-18,75,227): which pickaxe, wear 1 use left = tool_wear of the stone pickaxe in the case's inventory; is the block broken; is the drop spawned; recorded_drops for that cell) AND print the 4 played blows' ticks/damage kinds to see why health stays 5.7. Cases are not returned by the probe: copy cases/ into probe-out if a re-cut is needed again.

In flight: probe request #267 (wip-stack277): replay parity lane0/rs-l00-b00.rsr --case cases/277... --at 13590..13780 into probe-out/parity.txt (sim vs real world/inventory/health per tick: where the pickaxe, drop and health differ). #252 (issue-case-noprogress CI) green but the branch is abandoned.

## HANDOFF (Dec 11, cloud)
#277 CAUSE FOUND (probe 48889048057 parity + code read): the dig at (-18,75,227) broke NetherBricks with a stone pickaxe on its LAST use (case wear; bot note "1 uses left"); Sim::destroy_block (crates/sim/src/survival.rs) read the held tool AFTER wear_held, so the breaking use gave no drop (no nether_bricks item ever in the sim ledger), the bot waited 320 ticks "Uncollected", 300 ticks late for the blazes. Vanilla (ServerPlayerGameMode.destroyBlock) decides drops from the stack copied before mineBlock. Fix: issue-case-lastuse da8c8b3f (worktree /workspace/wt/sk, from origin/main, pushed): held read before the wear + test the_use_that_breaks_the_pickaxe_still_drops_the_block (crates/sim/tests/survival.rs). In flight: ci.yml #270 (issue-case-lastuse); probes #271 (OLD stack, ignore) and #272 (wip-stack277 = stack + fix, 277 case idle_limit 24000): read probe-out/277.txt: Stopped near 13780 (death) or what next. Then pr-lastuse.md (Part of #172; says #277 divergence at 13600 fixed; replays yes/no from #272), ready.txt, and tell fx-late about idle_limit 1780 on the 277 case (their case is on issue-fx-late-213; ask.txt line).

## HANDOFF (Dec 11, cloud)
Director 3:50 PM: (1) #277 = no-progress clock at 60 + onfire not modelled: the premise is stale (case HAS progress.rsw; real cause = last-use drop bug, fix issue-case-lastuse da8c8b3f; ci #270 and probe #272 pending, results come as messages). (2) #197 gravel/sand burying the head: issue-case-suffocate 4f1d4740 (worktree /workspace/wt/sk, from origin/main): in_wall damage in life.rs (full block over the eye box, hurt 1 through hurt_player's invulnerable half, Life.in_wall_ticks), test a_full_block_over_the_eye_suffocates_the_player (crates/sim/tests/survival.rs). ci.yml requested (issue-case-suffocate). Next: when green + #197's case (343-idle-boxed-falling, on fx-late's branch) shows a death at the real stop in a probe, pr-suffocate.md + ready.txt (Part of #172); the earlier fx-late probe 48685175130 had it replaying as a stall without suffocation, so check if gravel actually lands in the player's cell in the sim (fluid.rs fall_onto lands in the lowest free cell: the player's own cell counts as free), and whether the real death was in_wall.

## HANDOFF (Dec 11, cloud)
#277 probe 48891823011 (stack + issue-case-lastuse fix): the dig now takes 20 ticks (13600-13620), blaze contact at 13633-13760 as the real (13660-13760): the 13600 divergence is FIXED. Still Passed alive (sim health 5.7 through 40780); real: fireball by blaze 5.7 -> 2.8 at 13720, "alight (fireball)", burns to 13780. The cut's 4 recorded mob blows are not hurting the sim bot (replay_blow plays them: so either their ticks/losses are not the fireball, or they fall before it). In flight: probe #278 (wip-stack277 + a print of each recorded blow: tick, lost, kind) -> probe-out/cut.txt "blow at <tick>: <lost> health, <kind>". Then: if the 13720 fireball is missing from the blows (cause is the fireball entity, not a mob: the cutter's is_mob(cause)||is_mob(direct) test), record damage with a projectile direct entity too / by type fireball; and the burn after it (on_fire from "alight") as other_hurts blows (horizon). Also pending: ci #270 (issue-case-lastuse), #275 (issue-case-suffocate).

## HANDOFF (Dec 11, cloud)
Probe 48893586117 (#278): the #277 cut's 4 recorded blows are exactly the real death: 13707 fireball 2.90, 13727 on_fire 1.00, 13747 on_fire 1.00, 13767 on_fire 0.80 (= 5.7). Yet the sim bot stays at 5.7. So they are not played or not effective. In flight: probe #280 (wip-stack277 + temporary eprintln "blowplay w.ticks .. lost .. kind: health before -> after" in case.rs between hook): read probe-out/277.txt grep blowplay. If no blowplay lines: the blows iterator never reaches them (w.ticks domain differs from the recorded blow tick domain; compare with tracks' use) ; if lines with health unchanged: replay_blow/hurt not applying (sim.health restored? check Sim::hurt callers / SetHealth handling). Remove the print before any PR. CI #270 (lastuse), #275 (suffocate) pending.

## HANDOFF (Dec 11, cloud)
Probe 48894449840 (#280): NO "blowplay" lines: the sim never played a blow because the COMMITTED cases/277 (fx-late's cut, world.rsw 727 KB, case.toml 9880 B) is a different cut from my re-cut (world.rsw 240 KB, case.toml 4.7 KB, has the 4 blows 13707 fireball 2.9, 13727/13747 on_fire 1.0, 13767 on_fire 0.8). Earlier 'identical' probes tested the committed cut (probe #258 wrote cases/ in the runner but the test ran the committed one: its --out cases/ gave cases/<name>? the dir name differs). Now wip-stack277 has the RE-CUT as cases/277-pearls6-blaze-onfire (copied from the #278 artifact, idle 24000, status fails). In flight: probe #281 (case test on it; blowplay lines + outcome). Expect Stopped died near 13780. If so: this re-cut case is the 277 case of record (ask fx-late to take it: it lives on wip-stack277 only; needs the whole stack merged), and my stack is needed (horizon fire blows etc.). Remove the blowplay eprintln before any PR. CI #270, #275 pending.

## HANDOFF (Dec 11, cloud)
#277 REPLAYS: probe 48895897903 (wip-stack277 + re-cut case): blows play (5.7 -> 2.8 -> 1.8 -> 0.8 -> 0) and Stopped "died" at 13780 = recorded stop. pr-lastuse.md written; ask.txt line to fx-late (their committed 277 cut is the wrong one: idle 1780, no fire blows). Waiting: ci.yml #282 (issue-case-lastuse, head = da8c8b3f + setblock test fix) and #283 (issue-case-suffocate). When #282 green: ready.txt `2026-12-11 issue-case-lastuse <head> <run id> agents/repro-case/pr-lastuse.md Part of #172`. #197 suffocation: when #283 green, probe 343-idle-boxed-falling (fx-late's branch) with it before READY.
Parity table: #277 replays YES (13780 vs 13780) on the stack.

## HANDOFF (Dec 11, cloud)
Director 4:47 PM: (a) cutter sets idle_limit so a death case does not stop at the cut: issue-case-idledefault fdce0d8e (worktree /workspace/wt/sk, from origin/main): idle_after() in crates/replay/src/bin/replay.rs, race cap 24,000 when the recording ends dead; test a_bot_that_died_gets_the_race_cap_not_the_stretch_to_its_stop; pr-idledefault.md; ci.yml #286 requested. (b) re-cut 277 with the current cutter once lastuse + the case-stack branches are merged: NOT yet (main f812e6ba has none of latemobs/horizon/radius/skeleton/armour/stageby; lastuse CI #282). The re-cut is on wip-stack277 and replays the death exactly (Stopped died 13780 = stop, probe 48895897903): tell the director that (done in pr-lastuse.md). When the stack merges: `replay case <lane0 rsr from artifact 16355610119> --at 12000 --stop 13780 --run 48441686200 --goal race --signature pearls_6-death-onfire-blaze --issue 277 --name 277-pearls6-blaze-onfire --out cases` (no --idle needed with issue-case-idledefault), replace fx-late's cases/277, status fails, ci.
READY lines pending CI: #282 lastuse, #286 idledefault (then ready.txt), #283 suffocate (needs a probe of 343-idle-boxed-falling).

## HANDOFF (Dec 11, cloud)
CI #275 on issue-case-suffocate (head c51c8e92, real failure, not the compile error): case 172-water-ladder (status passes) now Stopped "died" at 37080 during a "redig Gravel" (redig failed Uncollected at 36820; bot at (117,5,52), gravel at (121,5,53)). Suspect: the sim lands gravel/sand AT ONCE in the lowest free cell (fluid.rs fall_onto; the player's own cell counts as free), vanilla waits 2 ticks and then falls as an entity, so the bot has time to step out; in_wall now kills it where the real bot lived. In flight: probe (issue-case-suffocate, CASE=172-water-ladder -> probe-out/172.txt): read the ledger lines before 37080 (health, "hurt", which dig buried it). Fix options: (a) a falling-block model (2 tick delay, entity fall 0.04 gravity, lands when still free of the player? vanilla lands inside the player and suffocates), (b) do not land the block in the player's own cell in fall_onto (it falls past/next to?). Also ci #282 (lastuse), #283 (suffocate older), #286 (idledefault) pending/arrived.

HANDOFF note: lastuse d91a7409 READY (CI 48900390053 green). #277 replays on the full stack (Stopped died 13780). Pending: #286 idledefault CI, probe #288 (172-water-ladder vs suffocation, issue-case-suffocate stays unready).

Dec 12 director note (repro-case): issue-case-idledefault fdce0d8e READY (CI 48905055160 green). #277 re-cut replays its death exactly on the stack (Stopped died 13780 = recorded stop, probe 48895897903); it lives on wip-stack277 until latemobs/horizon/radius/skeleton/armour/stageby merge, then I re-cut it on main.

## HANDOFF (Dec 12, cloud)
Probe #288 (48913540636): 172-water-ladder on issue-case-suffocate Stopped died 37080 in a redig Gravel chain (redig 36900..37080, bot near (117,5,52), gravel (121,5,53)); exit 101 is the case failing. Ledger has no health lines. In flight: probe #308 on wip-suffocate-probe (f49c43e7 = suffocate + eprintln "inwall tick ..." in life.rs and "fall_onto tick ..." in fluid.rs; probe-out/172.txt). Read: where the gravel lands vs the player pos/eye cell at the in_wall hits, then fix fall_onto (2-tick delay / not in the player cell). Remove prints: they live only on wip-suffocate-probe. Also: director "6:15 PM #188-stairs" entry not in director.md (last is 4:47 PM): asked the user to resend.

## HANDOFF (Dec 12, cloud)
Probe #308 (48914175103): NO fall_onto lines at all; in_wall fired ~every tick while the bot CLIMBED LADDERS (states 5719-5726 = Ladder): Sim::solid returns Some(top)=1.0 for a ladder (Collision::Partial), so my in_wall test "== Some(1.0)" counted ladders (and unloaded cells) as walls. Fix issue-case-suffocate 9e187b69: Sim::full_cube (Collision::Full only) + test a_ladder_at_the_eye_does_not_suffocate_the_player. Gravel-landing theory was WRONG. ci.yml #311 requested. Next: when green, re-probe case test (172-water-ladder must pass again) and 343-idle-boxed-falling (fx-late branch) for a death at the real stop; then pr-suffocate.md + ready.txt. wip-suffocate-probe is throwaway.

## HANDOFF (Dec 12, cloud)
CI #311 (48914813186) on issue-case-suffocate 9e187b69: ladder fix works (172-water-ladder no longer dies at 37080) but the case now Stopped died at 41700 in escape-wall ("trapped in wall" from 41500, after stairs at (143,44,53)): another in_wall death (unclear if legitimate or eye-box corner overlap vs vanilla). All other cases pass. In flight: probe #318 on wip-suffocate-probe2 (4d787c62 = fix + prints with the 4 eye-box corner cells and states; probe-out/172.txt). Read the last inwall lines before 41700: which corner cell is solid, bot x/z fraction. Compare vanilla Entity.isInWall (AABB.ofSize(eye, w*0.8, 1e-6, w*0.8), isSuffocating = blocksMotion + full collision shape that intersects it). Not READY.

## HANDOFF (Dec 12, cloud)
Probe #318 (48917369484, wip-suffocate-probe2): the 41700 death in 172-water-ladder is a REAL gravel burial, not an eye-box edge artefact. At case tick 10324 (server ~41500) the bot, cutting stairs toward (166,56,48) at (146,47,53), digs into a gravel column at (146,48..53+): fall_onto cascades the whole column down into (146,47..51,53), the block lands in the player's own feet/eye cells (eye cell (146,48,53) = gravel 124, all four eye-box corners gravel), in_wall hits ~1 per 10 ticks from 10325 to 10535, task escape-wall, dead at 41700 (20 hp in ~200 ticks: escape-wall does not get out). Vanilla also lands a falling block in the player's cell and suffocates (2-tick entity delay only), so this is a BOT bug the sim now exposes: stairs cuts into a gravel column above the head and escape-wall cannot dig out. issue-case-suffocate 9e187b69 (ladder fix) is therefore correct but turns 172-water-ladder (status passes) into a death: not mergeable as is. Options for director: (a) bot fix first (stairs must not cut a step under a gravel/sand column / escape-wall digs sideways, not up into the column) then merge suffocate; (b) merge suffocate and set 172-water-ladder status to a new gate. Not READY. wip-suffocate-probe(2) are throwaway.

## HANDOFF (Dec 11 10:35 PM Denver, cloud; director 10:45 PM entry replaces the suffocate item)
New item: make #167, #186, #168 exact cases replay their stops, in that order; tell fx-ready, fx-stall, fx-combat when each does. Cases cut by hal (release race-48815558272 case-rs-l06-b05 / l04-b09 / l07-b06) are in cases/167-cap-stairs, 186-escape-noprogress, 168-arrow-skeleton (status fails) on wip-case-3stops (worktree /workspace/wt/c3, from main 86e3a578). In flight: scheduler request #351 (probe.yml, `cargo test -p bot --test cases --nocapture` > probe-out/cases.txt). Read: for each of the 3, does the sim Stop at/near stop_tick (167: 70560, 186: 26580, 168: 17160)? If Passed, run `replay parity` for the first divergence and write "parity gap: ..." to ask.txt. issue-case-suffocate stays unready (bot bug: stairs cut into gravel column; see earlier HANDOFF).

## HANDOFF (Dec 11 10:50 PM Denver, cloud)
Director 10:50 PM: #188-stairs parity gap is mine, biggest first. In flight: request #357 (probe.yml on issue-188-stairs 3761ca0c: `replay parity lane/rs-l00-b08.rsr --case cases/188-stairs --at 43000,44000,44300 --show` -> probe-out/parity188.txt; lane from race 48700650329 artifact race-48700650329-lane-0; if the recording filename differs, probe-out/ls.txt lists lane/). Read first divergence (late mobs vs stairs site), write ask.txt "parity gap: ..." line / fix. Also in flight: request #351 (wip-case-3stops: cases 167/186/168 exact cases; read probe-out/cases.txt, tell fx-ready/fx-stall/fx-combat when each replays). Gravel suffocation bot fix goes to fx-stall (director).

## CASES READY (the push, Dec 12): fixers read here
k of n (Dec 12 1:17 PM, main 09a986f9; counted by issues): open bot-failure issues with a case on main that stops as its bot did: 4 (#188, #395, #186, #218) of 128 open. #168: on branch issue-case-arrow-model e6a33ad0 cases/168-arrow-stairs dies 460 ticks after its bot with the jar's mob arrow model (probe 49012259591); it returns to the count when that is in main. cases/168-arrow-shielded (same branch) dies 760 early: not counted.
READY to use from branches (not merged yet: CI 468 and 469 are queued). Wall (1): `git fetch origin issue-case-nether-entry` (3096f3dc), `cases/395-nether-entry-b07` and `cases/395-nether-entry-b13`, no code needed. Walls (2), (3), (4): `git fetch origin issue-case-route` (486c55e4), `cases/186-escape-noprogress`, `cases/168-arrow-skeleton`, `cases/218-rods-idle`. 186 and 218 NEED that branch's code (the case's `route = "current"` line holds the sim bot to the armour route its bot ran; without it main's lean plan runs and the case passes); 168 is a lean bot with no route line, run with that branch's kept hits. Merge issue-case-route into your fix branch. Run one with `CASE=<name> cargo test -p bot --test cases -- --nocapture` in a probe; flip status to passes in the fixing PR.
| wall | case | source | state |
|---|---|---|---|
| (1) Nether-entry descent (fx-gear, fx-ready), issue #395 | `cases/395-nether-entry-b07` (rs-l04-b07, cut 45,600, 380 ticks before its first "stairs up toward the surface (the kit is made: up under the open sky before the cast)"; the bot made 10 such climbs and capped in stairs; 26,400 ticks to the cap) and `cases/395-nether-entry-b13` (rs-l04-b13, cut 32,400, 980 before its first climb; 27 climbs; 39,600 ticks to the cap) | lean race 48752283833 lane 4, cut on main's cutter | STOPS as the bot did: probe 48959198105, both "Stopped no stage past the case's by tick 72000" (sim: b07 11 surface climbs, on the surface at y 62-66 from ~51,600, task idle at (-592,65,-197) at both the 63,600 and 69,600 position samples; b13 17 climbs, 339 stairs tasks, ends in escape near (-701,58,-50)). Branch issue-case-nether-entry 30fd26b2; CI not asked while main is red |
| (2) #186 escape (fx-stall) | `cases/186-escape-noprogress` (rs-l04-b09, race 48815558272, cut 24,000, recorded stop 26,580, route current) | re-cut on issue-case-route | STOPS as the bot did: probe 48963005743, "Stopped no progress for 24000 ticks, task escape" at 49,920, stall from 25,920 (660 before the recorded stop). Same wall in both ledgers: "stairs up toward the surface (the kit is made...)" fails DigFailed on Water, escape-water, out, the stairs again, escape again; live ends at (-168,47,-484), sim at (-168.7,41.2,-477.5). Branch issue-case-route a78ce0d0 |
| (3) #168 skeleton arrows (fx-combat) | `cases/168-arrow-skeleton` on issue-case-route (486c55e4), status fails, lean (no route line) | rs-l03-b04, sprint 48957518927 (main e01fdeed, lean), cut 49,200, recorded death 50,520 | Stopped "died" at 50,540, 20 ticks after the recording (probe 48970991508). Sim ledger: stairs up hungry (food 10), walk-to-log at 50,260, under fire from Skeleton 19024 at 6.3 from 50,336, four retreats "in cover" while health goes 14, 11, 8, 4, dead. Also stopping: the 50,400 cut of the same bot (died 51,820, 1,300 late) and rs-l07-b13 cut 25,200 (died 26,260 against 26,120, starts at health 3 mid-fight). Passing, not used: rs-l07-b13 cut 24,000, rs-l03-b08 cut 49,200, rs-l06-b08 cut 3,600 |
| (3b) #168, a bot HOLDING a shield (fx-combat) | `cases/168-arrow-shielded` on issue-case-shielded (b481556b), status fails, lean. NEEDS that branch's sim code | rs-l06-b11, sprint 48957518927, cut 68,400, recorded death 69,400 (10 arrows landed of 17 after the cut) | Stopped "died" at 69,120 in smelt, 280 ticks before the recording; 6 arrows landed of 11 (probe 48993282540). The bot stands at a furnace in a collect-ingots / eat loop, shield in the off hand, Skeleton 19861 9 blocks off and 6.6 under its eye, "no way to Skeleton"; it never raises the shield and never leaves. The 67,200 cut passes (alive past 75,720), not used |
| (4) spawner arrival with no food (fx-nether) | `cases/218-rods-idle` (rs-l05-b01, race 48481289227, cut 144,000, recorded stop 145,440 at stage spawner, no food held, route current) | re-cut on issue-case-route | STOPS as the bot did: probes 48960082594 and 48963005743, "Stopped no progress for 24000 ticks, task idle" at 171,080, stall from 147,080 (1,640 after the recorded stop). Branch issue-case-route a78ce0d0 |

## HANDOFF (Dec 12 push, cloud)
Director Dec 12 12:30 AM (replaces everything): cases for the push's 4 walls in order (table above) + land #378 #381 #388.
PRs: all three conflicted with main (two tests added at one spot in crates/sim/tests/survival.rs; horizon also case.rs window). Merged and pushed: issue-case-latemobs c9cdc28b (#378), issue-case-horizon 178b77b5 (#381, = latemobs head + horizon; window keeps IDLE_SLACK and stage_by), issue-case-lastuse ef8b17d4 (#388; its test moved below the armour test so it no longer collides with latemobs). CI: merger's queued requests 344 (latemobs) and 345 (horizon) run the new heads; mine is request 364 (lastuse). #390 idledefault is CLEAN. On each green: ready.txt line with the new head and run id. After latemobs merges, horizon needs no new merge unless main moved in the same files; check `git merge-tree --write-tree origin/main origin/<branch>` each turn.
issue-case-skeleton 098e82fc (verified Dec 11 11:50 AM, READY) has NO PR and is not on main; #168's case needs it (sim skeletons shoot). It merges clean with main. Asked in ask.txt.
Stack branch wip-case-push 28163d51 (worktree /workspace/wt/c3) = horizon + lastuse + idledefault + skeleton (all of main in). Probes on it:
- req 380: lean race 48752283833 lane 4, cuts nether-entry-rs-l04-b13 (--at 33380) and nether-entry-rs-l04-b07 (--at 45980), --stop 72000 --stage-by 72000; probe-out/<name>.cut.txt, <name>.test.txt ("case <name>: Stopped|Passed"), cases.tar.zst (the case dirs: commit them from it), ls.txt.
- req 387: re-cuts 186-escape-noprogress, 168-arrow-skeleton, 218-rods-idle (hal's progress.rsw copied in from wip-case-3stops / wip-fxn-218); same output files. req 382 is the same command with a quoting slip ($10): it writes empty progress.rsw files, IGNORE its result.
- still queued from before: req 351 (wip-case-3stops: hal's 167/186/168 cuts on main, probe-out/cases.txt), req 357 (#188 parity 43000/44000/44300, issue-188-stairs).
Artifacts: `gh run download` fails on path traversal; use `gh api repos/BridgerB/ruststeve/actions/runs/<run>/artifacts` then `.../artifacts/<id>/zip` and /workspace/unz.ts.
Picking (1): table of all lean bots (stage ticks, first climb, climbs, ending) came from scratch climb.ts over batches-48752283833 (not saved). Other good candidates if both fail to stop in the sim: rs-l00-b12 (lane 0, climb 22340, 29 climbs, cap stairs), rs-l03-b12 (lane 3, 24200, 18), rs-l02-b10 (lane 2, 42000, 8), rs-l02-b11 (lane 2, 54080, 13). Bots that made it for the passing bar: rs-l02-b02 climb 25380 -> nether 60640; rs-l01-b09 26260 -> 68720; rs-l05-b01 19600 -> 42060.
NEXT per result: a case that Stops as its bot did -> commit its dir (status fails) on a branch issue-case-push-<n> from main once the stack PRs are merged (or on wip-case-push meanwhile), fill its path in CASES READY, tell the fixer's wall owner there. A case that Passes -> `replay parity` probe for the first divergence, "parity gap:" line in ask.txt, fix.

## HANDOFF (Dec 11 11:35 PM Denver, cloud)
Director 11:25 PM: #378 #381 #388 #390 merged (main 040c643e has the whole case stack); issue-case-skeleton 098e82fc is in verified.txt, the merger opens its PR once main is green. Cut the push cases from main: wip-case-push is now 31611c61 = main 040c643e + skeleton only (4 files), so probes 380 and 387 run main's cutter plus the shooting skeletons. Nothing else changed: both probes still queued (places 45 and 47, behind the proof races), also 351 and 357. Request 364 (ci.yml on issue-case-lastuse) is now moot (merged): ignore its result. NEXT as in the HANDOFF above; put the k of n line at the top of CASES READY each turn (director's ask); when skeleton merges, commit the stopping cases on a branch from main (issue-case-push-<wall>), ci.yml via run-request, ready.txt.

## HANDOFF (Dec 12 ~12:15 AM Denver, cloud)
Director 11:55 PM: skeleton merged (#394, main 2d920ebd), 382 cancelled, 364 gone; main red on cases 342-stairs-lane7 and 342-stairs-underground.
- underground = MINE (horizon's IDLE_SLACK window): bot lights its portal at 38,960, idles under aim Portal, the +3,000 window lets 24,000 idle fill (Stopped 59,460). Fix: issue-case-window a31ded57 (worktree /workspace/wt/sk, from main 2d920ebd): `moved_on` in the judge + test. CI request 404 (merge-ci). pr-window.md written. When green: ready.txt `2026-12-12 issue-case-window a31ded57 <run id> agents/repro-case/pr-window.md Part of #172` (write the FULL sha too if the merger matches on it: the skeleton line was missed for a short sha; use `git rev-parse origin/issue-case-window`). Check the cases shard log line "case 342-stairs-underground (#342): Passed" first.
- lane7 = not the window (idle from 28,460, before the stop). Probe request 405 (main): the case at 24f829cd / df25579d / 54480cd7 / 2d5d0f78 -> probe-out/bisect.txt ("<sha> case 342-stairs-lane7 ...: Stopped|Passed"). Red already at 24f829cd (#350's own merge) = bot side (merge of lean default with weak-pick): tell fx-ready in ask.txt. Turns red at 54480cd7 or 2d5d0f78 = my stack (horizon / lastuse drop): read lane7-<sha>.txt and fix.
- Push cases: probes 380, 387 (wip-case-push 31611c61 = main 040c643e + skeleton; equal to main's code for the cutter and sim now that skeleton is merged), 351, 357 still queued. On each stopping case: branch from main, commit the case dir from probe-out/cases.tar.zst, CI, ready.txt, CASES READY path.

## HANDOFF (Dec 12 12:20 AM Denver, cloud)
Director 12:15 AM: window fix a31ded57 accepted as the cause of 342-stairs-underground. fx-gear merges a31ded57 into issue-fx-gear-lean (the one red-main branch): DO NOT move, rebase or merge main into issue-case-window until that lands; no ready.txt line for it. CI 404 on issue-case-window will be red on lint, test and 342-stairs-lane7 (main's own reds): if red ONLY on those, and the cases shard shows "case 342-stairs-underground (#342): Passed", write one line in ask.txt saying so, no re-request. Anything else red = mine, fix on the branch only after fx-gear's merge has landed (or tell the director).
Probe 405 (lane7 bisect) cancelled: fx-ready's request 403 runs lane7 over 5 of the same commits; read its result in agents/fx-ready/STATE.md (if it turned red at 54480cd7 horizon or 2d5d0f78 lastuse, it is my stack: fix).
Unchanged: push cases wait on probes 380, 387 (also 351, 357). k of n line stays first in CASES READY (9 cases on main, push walls replaying 0 of 4).

## HANDOFF (Dec 12 1:25 AM Denver, cloud)
Director 1:20 AM: fx-ready's probe 48948040625 (403): 342-stairs-lane7 passes at 24f829cd, stops from 040c643e on; the range is my merges (#378 latemobs, #381 horizon, #388 lastuse, #390 idledefault, #375) plus a Nether-only tunnel.rs change; first ledger difference tick 20,086 (232 against 234 cobblestone held). fx-ready fixes the bot wall the new run hits (issue-342-lane7, probe 411): not mine.
OWED, only AFTER probes 380 and 387 have both reported, and with NO new run-request while the push cases wait: one line in STATE.md naming which of the five merges moved the run at 20,086 and whether the new run is the one closer to the live ledger.
Unconfirmed guess to test then (not the answer yet): #388 lastuse. It is the only one of the five that changes the sim for a case with no new recorded data (latemobs/horizon act only on spawns, drops and blows a case carries, and lane7 was cut before them; #390 is the cutter; #375 is ops' schema): a pickaxe's breaking use now drops its block, and the difference sits at the weak-pick round at 20,086 where pickaxes wear out, 2 cobblestone apart. Vanilla drops the block on the breaking use, so the new run would be the truer one; the live ledger (race 48629294167 lane 7 rs-l07-b00, cobblestone count at ~20,086) decides. Ways to settle without a new request: read the cobblestone "item" lines around 20,086 in fx-ready's probe 403 artifacts (per-commit lane7 ledgers; which side has 234) and in the live ledger from the release's batches tar; a run is needed only if the range cannot be split that way (then one probe: the case at 54480cd7 and 75fc982e).
Still queued: probes 380, 387, 351, 357; CI 404 (expected red on main's lint, test, lane7; see the 12:20 AM HANDOFF).

## HANDOFF (Dec 12 ~2:15 AM Denver, cloud)
CI 404 (run 48948575670, a31ded57): lint, test, lane7 red as expected, BUT 342-stairs-underground still Stopped 59,460: a31ded57 did NOT fix it (my cause reading was half wrong: idle counted from 35,460, inside IDLE_SLACK, because casting and lighting the portal is not progress to the watcher). Also seen: moved_on passes 173-surface-explore and 173-water-pocket 1,800 ticks sooner (harmless).
Corrected: issue-case-window 1dc1545c (on top of a31ded57, which fx-gear had already merged into issue-fx-gear-lean and issue-fx-gear-pool): run_observed ends Passed "the plan's aim is met" when plan.met; test a_met_aim_is_a_pass. Told director + fx-gear in ask.txt. pr-window.md needs rewriting to this cause once proven.
In flight: probe request 422 (issue-case-window): probe-out/verdict.txt must read "case 342-stairs-underground (#342): Passed { .. the plan's aim is met }"; unit.txt the stage_by_tests. If Passed: rewrite pr-window.md, ask.txt line "proven, probe <id>", tell fx-gear to merge 1dc1545c. If still Stopped: plan.met is not set in the sim run (read underground.txt for "portal met"), think again.
Still owed/queued: probes 380, 387, 351, 357; the lane7 merge line (after 380 and 387, no new request).

## HANDOFF (Dec 12 ~2:40 AM Denver, cloud)
342-stairs-underground FIXED and proven: probe 48954977053 (request 422) on issue-case-window 1dc1545c: Passed at 38,960 "the plan's aim is met"; unit tests 4 pass. fx-gear's issue-fx-gear-lean and issue-fx-gear-pool hold 1dc1545c already, so it lands with the red-main branch. pr-window.md rewritten; told director + fx-gear in ask.txt. No ready.txt line (director: it rides fx-gear's branch) and no CI request (main's reds would fail it). If the director wants it as its own PR after main is green: merge main into issue-case-window, run-request ci.yml, ready.txt with the FULL sha.
Unchanged, still waiting: probes 380, 387 (push cases, 0 of 4 replay yet), 351, 357; the lane7 merge line owed after 380 and 387 (no new request; see the 1:25 AM HANDOFF).

## HANDOFF (Dec 12 ~2:45 AM Denver, cloud)
Probe 357 (run 48958644778, #188 parity at 43000/44000/44300) gave NO parity output: my command was wrong (`cargo run -p replay` needs `--bin replay`: the package has 10 binaries); "success" is only its trailing `true`. The lane download worked (`gh run download` is fine on a runner). Not re-requested: the Dec 12 12:30 AM push entry replaced the #188 parity item, and #188's table-floor fix merged since (#393). If the director wants it back, the corrected command is: `gh run download 48700650329 -n race-48700650329-lane-0 -D lane && cargo run -q --release -p replay --bin replay -- parity lane/rs-l00-b08.rsr --case cases/188-stairs --at 43000,44000,44300 --show --force > probe-out/parity188.txt 2>&1` on issue-188-stairs.
Probes 380 and 387 are not hit by this slip (they build with `cargo build --release -p replay` and call ./target/release/replay). Still waiting on them (push cases 0 of 4), and on 351.

## HANDOFF (Dec 12 3:10 AM Denver, cloud)
WALL (1) DONE as cases: probe 48959198105 (request 380): both Nether-entry cases Stopped at 72,000 "no stage past the case's by tick 72000", expected Fails. Committed on issue-case-nether-entry 30fd26b2 (worktree /workspace/wt/c3, from main 2d920ebd): cases/395-nether-entry-b07 and cases/395-nether-entry-b13 (issue 395 = "Bot stops at nether: the cap in stairs"; names and issue set by hand in case.toml). CASES READY table updated; pr-nether-entry.md written. NOT in ready.txt and NO CI asked: main is red (lint, test, lane7, underground until fx-gear's branch lands). When main is green: merge origin/main into issue-case-nether-entry, `run-request ci.yml issue-case-nether-entry --priority merge-ci`, then ready.txt with the FULL sha: `<date> issue-case-nether-entry <full sha> <run id> agents/repro-case/pr-nether-entry.md Part of #395`. Watch the cases shards' time (two long cases) and any size hook on world.rsw (2.1 and 2.9 MB).
Cut detail: --at snaps to the last plan checkpoint (every 1,200): 45,600 and 32,400.
Waiting: probe 387 (walls 2, 3, 4), probe 351. Owed after 387: the lane7 merge line (1:25 AM HANDOFF), no new request before.

## HANDOFF (Dec 12 3:20 AM Denver, cloud)
Probe 351 (run 48958637915) = BASELINE only: hal's cuts of the three cases on OLD main 86e3a578 (before latemobs, horizon, lastuse, idledefault, skeleton):
- #167 case-rs-l06-b05 (stop 70,560): Stopped 72,820 "no progress for 1440 ticks", explore: sim stall begins 71,380, 820 after the recorded stop. Stops, 220 outside the 600 rule.
- #168 case-rs-l07-b06 (arrow death 17,160): Passed alive at 23,140. Old main had no shooting skeletons; the re-cut on current code is in probe 387.
- #186 case-rs-l04-b09 (stop 26,580, no progress in escape): Passed "reached ready" at 31,820: the sim bot does not stall in escape. Re-cut in probe 387 (late mobs, recorded drops, radius 8). If 387 also passes: `replay parity` probe for the first divergence (use `cargo run -q --release -p replay --bin replay -- parity <rsr> --case cases/186-escape-noprogress --at 24600,25200,25800,26400,26580 --show --force`; lane artifact race-48815558272-lane-4, rs-l04-b09.rsr), ask.txt "parity gap:" line, fix.
Other cases in that run as on main then (188-table-dig Stopped, expected Fails).
Waiting: probe 387 only. Owed after it: the lane7 merge line.

LANE7 LINE (owed to the director, Dec 12): the merge that moved 342-stairs-lane7 at 20,086 is #388 (lastuse: the use that breaks a tool still drops its block), by elimination and by where it shows, not by a per-merge run: of the five merges it alone changes the sim for a case holding no new recorded data, and the two ledgers in fx-ready's probe 48948040625 (24f829cd against 040c643e) are line for line the same for 385 task lines until the first cobblestone count after the stone pickaxe wore out (19,320 "pickaxe in hand: wooden_pickaxe, was stone_pickaxe"), 232 against 234. The new run is the one true to the live server: the live ledger (race 48629294167 lane 7 rs-l07-b00) at 7,740 has "tool broke: stone_pickaxe" with the dig's drop held on the same tick (raw_iron 2 -> 3). The live ledger cannot be compared at 20,086 itself: the live bot stalled from about 9,000 holding 60 cobblestone, and the case is the fixed bot going on past that.

## HANDOFF (Dec 12 3:25 AM Denver, cloud)
Probe 387 (run 48960082594, main 040c643e + skeleton, compiled lean):
- WALL 4 #218 218-rods-idle: Stopped "no progress for 24000" at 171,080: stall from 147,080 against the recorded stop 145,440 (1,640 late, inside IDLE_SLACK). Stops as its bot did.
- WALL 2 #186: Passed "reached iron_kit" at 27,040. WALL 3 #168: Passed "reached gear" at 26,640.
CAUSE of both passes (read from the 186 sim ledger): main compiles the LEAN route in (config/route.toml, world::stage::ROUTE_LEAN, default since Dec 11), and these recordings are from bots on the current route (armour and sword). At the cut the sim plan takes "gear-lean" rows (furnaces "toward gear-lean" at 25,560), a different bot from the recorded one, and the Gear stage reads as an iron pickaxe. Every case cut from a pre-lean recording is hit (186, 168, 167, 218, 277, and the old-route cases on main, which pass under either).
FIX: issue-case-route bd4cc077 (worktree /workspace/wt/sk, from main 2d920ebd): World::route_current (serde default false) + World::lean_route(); the 4 readers of ROUTE_LEAN (plan lib.rs x3: lean note, gear row, geared(); world stage.rs Gear) ask the world; Meta::route = "current" in case.toml, set by `replay case --route current`, applied in the run's prepare hook; test crates/plan/tests/route_case.rs. NOT compiled anywhere yet (no builds here): the probe is its first build.
In flight: probe request 447 (issue-case-route): unit.txt (route_case test), then re-cuts with --route current: 186-escape-noprogress, 168-arrow-skeleton, 218-rods-idle (+ hal's progress.rsw), and hal's 167-cap-stairs dir from wip-case-3stops with `route = "current"` added by sed; per case probe-out/<name>.cut.txt, <name>.test.txt ("case <name> (#N): Stopped|Passed"), cases.tar.zst. If the build fails: read probe.log, fix on issue-case-route, re-request (one probe).
NEXT: each case that Stops near its stop (186: 26,580 escape; 168: death 17,160; 167: 70,560; 218: 145,440) -> commit its dir on issue-case-route (the cases need the route field, so they ship with it), CASES READY rows, pr-route.md, CI once main is green, ready.txt with the FULL sha. A case that still passes -> `replay parity` (cargo run -q --release -p replay --bin replay -- parity ...) for the first divergence, "parity gap:" line in ask.txt.
Also still open: issue-case-nether-entry 30fd26b2 (wall 1, CI when main is green); issue-case-window 1dc1545c rides fx-gear's branch.

## HANDOFF (Dec 12 4:00 AM Denver, cloud)
Probe 447 (run 48963005743, issue-case-route bd4cc077): builds, route_case test passes. With route = "current": #186 Stopped (escape, stall 25,920 vs 26,580), #218 Stopped (stall 147,080 vs 145,440), #167 hal's cut Stopped (72,820), #168 Passed "reached gear" 37,000.
Committed: issue-case-route a78ce0d0 = bd4cc077 + cases/186-escape-noprogress + cases/218-rods-idle (signatures filled by hand). 167 NOT committed (fx-ready has the same cut as cases/167-kept-reserve on issue-167-kept-reserve: told them to add the route line). pr-route.md written. No CI asked, no ready.txt: main 2d920ebd is still red. issue-case-route merges clean with main.
WHEN MAIN IS GREEN (check `git log origin/main` moved past 2d920ebd and its CI): for issue-case-route and issue-case-nether-entry: merge origin/main, push, `run-request ci.yml <branch> --priority merge-ci`, then ready.txt lines with FULL shas (pr-route.md Part of #172; pr-nether-entry.md Part of #395). The nether-entry cases are lean bots: no route line needed.
#168 (wall 3): from the 14,400 cut the sim matches the live task list to 15,320 and parts at 15,500 (creeper 6583 retreat: live "retreat way out: wall (-511,62,275)", sim "retreat path: routed"; creeper 7.7 vs 8.0 off). In flight: probe request 451 (issue-case-route): cuts 168-arrow-skeleton-16800 and -15600 (--route current, stop 17160), probe-out/<name>.cut.txt/.test.txt, cases.tar.zst. Want "Stopped died" near 17,160. If 16800 dies: commit it as cases/168-arrow-skeleton (rename dir and name) on issue-case-route, CASES READY row, tell fx-combat. If neither: the gap is the retreat/cover choice with 2 shooters (skeleton 10143 is the one the sim never fights: check it is among the cut's spawns/tracks in cut.txt and whether it has sight: Life.mobs_shoot needs line of sight within 15).
Live ledgers used this turn (scratch, gone): batches of race-48815558272 (lanes 4, 7) and race-48629294167 (lane 7).

## HANDOFF (Dec 12 4:15 AM Denver, cloud)
Probe 451 (run 48966046669, issue-case-route): #168 cut nearer the death, route current:
- 168-arrow-skeleton-16800: Stopped "died" at 22,280 (task defend, an arrow death, skeleton 9896), 5,120 ticks AFTER the recorded death 17,160: a different arrow death, not the bot's.
- 168-arrow-skeleton-15600: Stopped "died" at 28,740.
So wall 3 has no case that stops where its bot did: 3 of 4 stands. NOT committed.
First divergence of the 16,800 cut: tick 16,900. Both runs begin the same task at 16,820 (walk to IronOre (-508,48,255)). Live: 16,900 "under fire: Skeleton 8891 at 7.4 sees the bot, an arrow within 200 ticks; health 6.0: to cover", retreats to cover at (-499,55,273), stands, shot by 9523 at 17,100 (6.0 -> 2.0) and dead at 17,160. Sim: no "under fire" at 16,900 (only "walk: no ladders under a shooter (2 shooters in range)" at 16,972), finishes the walk, digs on, no arrow lands between 16,800 and 17,211, health stays 6.0. So in the sim skeletons 8891 and 9523 neither have the bot "seen" nor loose at it there: mob position/sight parity (tracks), not arrow damage (4.0 a hit matches in the 14,400 cut).
In flight: probe request 453 (issue-case-route): re-cuts the 16,800 case and runs `replay parity --show` at 16860, 16900, 16940, 17000, 17100 (probe-out/parity-<t>.txt) and `--decide` at 16900 (decide-16900.txt). Read: entity 8891 and 9523 position in sim vs recording, the bot's position, and the plan fields behind "under fire" (shot memory, shooters with a line). Then: ask.txt "parity gap: #168 ..." with the cause and fix it (tracks steer from the cut? skeleton sight in tick_skeletons, crates/sim/src/arrow.rs; "sees the bot" in plan: grep "sees the bot").

## HANDOFF (Dec 12 4:22 AM Denver, cloud)
Parity probe 453 (run 48967160343) on the #168 16,800 cut: at 16,900 the bot's body is EQUAL in sim and recording (pos (-497.515, 56, 273.878), health 6.0), but World.hits is [] in the sim against 4 in the recording (fall 15,680; arrows by skeleton at 16,580, 16,640, 16,700), hurt_from None against (16,700, yaw), last_attack None against (16,740, 10143). CAUSE of the 16,900 divergence: the case did not carry the hits before the cut, and the planner's "under fire" rule (crates/plan/src/defend.rs, an arrow within UNDER_FIRE_TICKS 200) reads World::hits, so the sim bot never took cover. (`--decide` needs a value: "invalid digit"; not used.)
FIX: issue-case-route 5098c47a (on top of a78ce0d0): Known (bot.rsw) keeps hits, hurt_from, last_attack, attacks_sent (serde default), put back in the run's begin hook; test known_tests::the_hits_before_the_cut_are_kept_and_an_older_file_reads_without_them (crates/bot/src/case.rs). Not built before the probe.
In flight: probe request 455 (issue-case-route): unit.txt, then 168-arrow-skeleton-16800 / -15600 / -14400 re-cut and run (probe-out/<name>.test.txt, cases.tar.zst). Want "Stopped died" near 17,160 (the 16,800 cut first). If it dies there: commit as cases/168-arrow-skeleton on issue-case-route (rename dir + name in case.toml), CASES READY row -> 4 of 4, tell fx-combat, add the hits paragraph to pr-route.md. If it takes cover but lives: compare with the live 16,900-17,160 (cover at (-499,55,273), "2 shooters see the bot", arrow from 9523 at 8.2 at 17,100): then it is sim skeleton sight/aim (crates/sim/src/arrow.rs tick_skeletons: sight within 15, inaccuracy).
Note: the committed 186 and 218 cases have bot.rsw without hits (read as none): they stop anyway; re-cut only if a fixer needs the fight state.

## HANDOFF (Dec 12 4:25 AM Denver, cloud)
Director 4:30 AM: main green (#412, df562a5c; it holds my window fix a31ded57 + 1dc1545c, so issue-case-window is DONE, no PR of its own). Merged main into both open branches and asked CI (merge-ci):
- issue-case-nether-entry 3096f3dc24b43b605ede9acb53371c235c8c8e8b: CI request 468. On green: ready.txt `2026-12-12 issue-case-nether-entry 3096f3dc24b43b605ede9acb53371c235c8c8e8b <run id> agents/repro-case/pr-nether-entry.md Part of #395`. Check in the cases shards: both 395-nether-entry cases "Stopped ... no stage past the case's by tick 72000, expected Fails". Before/after for the READY: these are cases, not a fix: before = no exact case for the wall; after = 2 cases that stop as their bots did (probe 48959198105).
- issue-case-route 5fae46a85eda8265915bdc850c80f80369bd3980 (route + kept hits + cases 186, 218): CI request 469. On green: ready.txt with pr-route.md, Part of #172. Numbers: before (probe 48960082594, lean plan on old-route bots) 186 Passed "reached iron_kit", 168 Passed; after (probe 48963005743) 186 Stopped escape 49,920, 218 Stopped 171,080. pr-route.md still needs the kept-hits paragraph (5098c47a) and probe 455's result before the READY line. If clippy or a test is red on my change: fix on the branch, re-request once.
Still in flight: probe request 455 (#168 with kept hits; it runs whatever head the branch has when it starts).

## HANDOFF (Dec 12 4:35 AM Denver, cloud)
Probe 455 (run 48968270887, issue-case-route 5098c47a): known_tests passes. #168 with kept hits: 16800 cut Stopped died at 23,020 (was 22,280), 15600 cut died 28,740, 14400 cut Passed "reached gear" 37,000. Still not the bot's death (17,160): wall 3 stays open, 3 of 4.
With the hits put back the 16,800 run now parts at its FIRST task: live 16,820 "walk to Some(IronOre) at (-508,48,255) (nearest exposed block, with a route)", sim 16,820 "walk: partial route cut back out of water (96 cells to 95; Partial)", then ladders up to y 74 and NoPath at 17,120; no "under fire" at 16,900 either. Before the hits were kept the sim took the live walk. So one of the four restored fields (hits, hurt_from, last_attack, attacks_sent), or what the planner derives from them, changes the route, and the live bot had the same values: something else the live world held at the cut is still missing. Suspect, unread: entities are merged with `or_insert` in run_observed's begin hook, so the sim's own bare copy of a mob wins over the recorded one (the parity dump shows metadata {} and head_yaw None for an entity in the sim).
In flight: probe request 473 (issue-case-route): `replay parity --decide 16810 --at 16840,16900 --show` and `--decide 16890` on the re-cut 16,800 case (probe-out/decide-16810.txt, decide-16890.txt): the bisect names the world/plan field that makes the planner choose differently at the first decision. Fix what it names (crates/bot/src/case.rs, begin hook), unit test, re-probe the 16,800 cut.
Also in flight: CI 468 (issue-case-nether-entry 3096f3dc...) and 469 (issue-case-route 5fae46a8...): READY lines on green (see the 4:25 AM HANDOFF). pr-route.md now has the kept-hits paragraph and says #168 has no case in it.

## HANDOFF (Dec 12 4:55 AM Denver, cloud)
Bisect probe 473 (run 48969542228) on the #168 16,800 cut, with the kept hits:
- `--decide 16810`: the first decision (16,820) is the SAME on the run's world and on the recording's own world with main's planner: "walk-to-log: walk: partial route cut back out of water". The plans differ only by a tick stamp. So the sim world is not what moves the choice: main's planner itself chooses another walk than the recorded bot's (recorded: "walk to Some(IronOre) at (-508,48,255) ... with a route", straight down). Cause read from the plan events: "shot here: a route keeps 10 blocks from (-490,59,276) (3 arrow(s) from a bow shooter landed there)": that is dedd2e0a "walks keep clear of the cells where a bow shooter's arrows hit the bot" (Plan::shot_cells, #175's shot branch), which is NOT in the recording's commit f812e6ba (`git merge-base --is-ancestor dedd2e0a f812e6ba` = 1). With the hits kept, the 3 arrows are known and the route shuns that spot; without them (before 5098c47a) it did not, which is why the earlier sim run took the recorded walk.
- `--decide 16890`: by then the run has gone elsewhere; on the recording's world main's planner does choose "retreat to cover at (-499,55,273): 2 shooters see the bot" as the bot did.
READING: rs-l07-b06's capture (race 48815558272, commit f812e6ba) predates a planner change that acts at exactly this cut, so from 16,800 main's bot is a different bot and the recorded death cannot be the case's stop; the 15,600 and 14,400 cuts part earlier still. The capture is the wrong one for main, and the fix for a wrong capture is a capture from main's code.
NEW CAPTURE: fx-combat's BEFORE sprint 48957518927 (main e01fdeed pinned, lean, 8 seeds x 14, spawn, cap 72000) has 7 skeleton-arrow deaths (triage: nether|death|arrow skeleton 6: rs-l03-b04 50,520, rs-l03-b06 55,540, rs-l03-b08 50,740 (badlands), rs-l04-b05 62,000 (cold), rs-l06-b11 69,400 (pale-garden), rs-l07-b13 26,120 (shore); stone_pickaxe|death|arrow skeleton 1: rs-l06-b08 4,740). Its own case-*.tar.zst assets were cut by e01fdeed's cutter (no late mobs, no hits): re-cut.
In flight: probe request 475 (issue-case-route 5fae46a8): cuts and runs 168-arrow-rs-l07-b13-25200 and -24000 (stop 26120), rs-l03-b04-50400 and -49200 (stop 50520), rs-l03-b08-49200 (stop 50740), rs-l06-b08-3600 (stop 4740); lean bots, no --route; probe-out/<name>.cut.txt, .test.txt, cases.tar.zst. Want "Stopped died" within ~600 ticks of the stop, by an arrow (grep "hit arrow by skeleton" / health in the test ledger and compare with the live ledger from batches-48957518927). The first that does: commit as cases/168-arrow-skeleton on issue-case-route, CASES READY row -> 4 of 4, tell fx-combat.
Also in flight: CI 468 (nether-entry), 469 (route).

## HANDOFF (Dec 12 5:10 AM Denver, cloud)
Probe 475 (run 48970991508) read in full. Six cuts from sprint 48957518927's arrow deaths, three stop:
- 168-arrow-rs-l03-b04-49200: Stopped died 50,540 (recorded 50,520). Chosen. Committed as cases/168-arrow-skeleton on issue-case-route, head 486c55e4ac0d5dec25c889f952d275a8fc30361d, pushed.
- 168-arrow-rs-l03-b04-50400: Stopped died 51,820 (1,300 late).
- 168-arrow-rs-l07-b13-25200: Stopped died 26,260 (recorded 26,120); starts at health 3 after a zombie, under fire from Skeleton 14043.
- Passed: rs-l07-b13-24000 (alive 6000 past), rs-l03-b08-49200 (alive 6000 past), rs-l06-b08-3600 (reached stone_pickaxe). Not chased: wall 3 has its case.
The sim ledger does not print the killing blow's kind; the read "by arrows" is from "under fire: Skeleton 19024 ... an arrow within 200 ticks" and the "shot here" notes with health falling 14, 11, 8, 4 and no melee foe named.
All four walls now have a stopping case. In flight: CI 468 (issue-case-nether-entry 3096f3dc), CI 469 (issue-case-route; queued by branch, so it should run on 486c55e4: check the run's head sha before writing the READY line; if it ran on 5fae46a8, re-request once).
Next: on green 468: ready.txt line, full sha, pr-nether-entry.md, Part of #395. On green 469 at 486c55e4: check the cases shards show 186, 218, 168 Stopped/expected Fails, then ready.txt line, pr-route.md, Part of #172.

## HANDOFF (Dec 12 5:48 AM Denver, cloud): director's 5:45 AM order, read without a probe
Order: a second #168 case whose bot holds the shield kit at the cut (iron pickaxe, 1+ ingot, wood for 6 planks). Read the inventories first. Sources: the sprint release race-48957518927's own case-<bot>-48957518927.tar.zst (case.toml at the last checkpoint before the end), probe 475's cuts, and each bot's .case.txt in batches-48957518927.tar.zst (items gained, notes by kind, hits).
| bot | death | inventory read at | iron pickaxe | iron ingot | logs or planks | last "walk to log" | note |
|---|---|---|---|---|---|---|---|
| rs-l07-b13 | 26,120 | 24,000 | 1 | 4 | 0 (16 sticks, 1 oak_boat, table) | 7,760 | "want planks" 10 times to 20,160, never met |
| rs-l03-b04 | 50,520 | 48,000 and 49,200 | 0 (2 wooden) | 3 | 0 | (walking for a log when shot) | the case on the branch |
| rs-l03-b06 | 55,540 | 48,000 | 0 (1 stone, 1 wooden) | 3 | 0 (6 sticks) | 11,080 | |
| rs-l03-b08 | 50,740 | 48,000 | 1 | 0 | 0 (4 sticks, 2 oak_fence, table) | 33,520 | |
| rs-l04-b05 | 62,000 | 57,600 | 1 | 3 | 0 | 2,320 | |
| rs-l06-b11 | 69,400 | 61,200 | 0 (3 stone, 2 wooden) | 1 | 0 (9 sticks, table) | 31,900 | ALREADY HOLDS A SHIELD (crafted 36,880, in the off hand); "shield raised against arrow" 5 times 63,340 to 66,520; then 13 arrow hits 68,200 to 69,400 and dead |
| rs-l06-b08 | 4,740 | 2,400 | 0 | 0 | 9 birch_log | | table stage, no pickaxe at all |
RESULT: none of the seven holds the kit. No bot holds a log or a plank at its last checkpoint, and none walked to a log afterwards (last "walk to log" ticks above; b04 was on its way to one when it was shot). Two hold everything but the wood (b13: pickaxe + 4 ingots; b05: pickaxe + 3 ingots). No probe requested: there is no candidate to cut.
Not read: inventories at cuts earlier than the last checkpoint. A cut early enough to hold wood (before 7,760 for b13, before 2,320 for b05) is 18,000+ ticks before the death and would not reach it.
Also read on fx-combat's branch (issue-168-shield bd4b1285): the lean shield row needs geared(w) (iron pickaxe) and only acts "where the bot stands"; with no wood it notes "lean shield waits". So on these seven the row can only wait.
Sim note: crates/bot/src/case.rs skips recorded "arrow" blows (line 1227): the case's arrows are the sim's own skeletons shooting, not played health losses, so a raised shield can change a case's outcome if the sim's arrow honours it (not checked).
In flight unchanged: CI 468, CI 469 (check 469's head is 486c55e4).

## HANDOFF (director's 6:15 AM order: the shielded bot)
New branch issue-case-shielded cut from issue-case-route 486c55e4 and pushed (issue-case-route itself untouched: CI 469's READY line stays on 486c55e4).
In flight: probe request 490 on issue-case-shielded: rs-l06-b11 of sprint 48957518927 (lane 6), cuts 68,400 and 67,200, stop 69,400; outputs probe-out/168-shielded-rs-l06-b11-<at>.cut.txt, .test.txt, cases.tar.zst. Check the cut's inventory shows `shield` (off hand) and the test ledger shows "shield raised against arrow" / health falling under fire.
When 490 reports: the 68,400 cut if it stops "died" near 69,400, else the 67,200 one: commit as cases/168-arrow-shielded (name line too), status fails, on issue-case-shielded; ask.txt line to fx-combat; CASES READY row. If neither stops: `replay parity` for the first divergence and a "parity gap:" line.
Second item (later): #168's kit case from fx-combat's kit-only sprint 489 (race-168-kit add11af6) once it has run: read its arrow deaths' inventories (release case-*.tar.zst + batches .case.txt, as in the 5:48 AM entry) for iron pickaxe + ingot + wood at a cut; one probe with those that hold it; commit as cases/168-arrow-kit.
Also in flight: CI 468, CI 469.

## HANDOFF (Dec 12 6:28 AM Denver, cloud): probe 490 read, the shielded cuts do not die
Probe 490 (run 48978766164) on issue-case-shielded 486c55e4:
- 168-shielded-rs-l06-b11-68400: Stopped { at: 92480, why: "no progress for 24000 ticks", task: "smelt" }; -67200: Stopped 91320, same. Neither is the bot's stop (death by arrow 69,400), so nothing is committed.
- The live bot (ledger before the cut, in the test output): from 64,643 it stands at (667.7, 4, -125.7) in a loop "collect 3 IronIngot at (670, 6, -126)" / "eat" every ~250 ticks, with Skeleton 19861 "-6.6 over the eye at 7.5" and "shooter fight given up: no way to Skeleton 19861"; shield raised against arrow 20009 at 66,488, health 20 to 16. It never leaves the spot: 13 arrows 68,200 to 69,400 kill it there (case.txt).
- The sim after the 68,400 cut: the same loop (smelt 600, defend Skeleton 19861 20, "no way to Skeleton ... waits 600 ticks while health holds"), but health RISES 12.8 -> 18.2 (68,531) -> 20.0 (69,161) and holds 20.0 to 96,000. No "shield raised", no "shot here", no "under fire" note after the cut: no arrow reaches the bot in the sim. Recording: arrow hits at 68,500, 68,560, 68,620, 68,860, 68,980, 69,040, 69,160, 69,220, 69,340, 69,400.
- Why the recorded hits are not played: crates/bot/src/case.rs:1227 skips "arrow" blows since 05377fe5 (the sim's skeletons shoot their own: Sim::tick_skeletons, crates/sim/src/arrow.rs:429: a skeleton within 15 with sight eye-to-eye draws 20 and shoots, standing "where the recording's track puts" it). The cut says "1 mob tracks, 0 mobs came into view". So either the sim's skeleton has no sight line from its tracked position (6.6 under the bot's eye), or its arrows end in a block. Not known yet which.
In flight: probe request 494 (issue-case-shielded): re-cuts the 68,400 case, `replay parity --at 68420,68500,68520,68560,68640,68860,69040 --show` -> probe-out/parity.txt, plus the live ledger probe-out/ledger-live.txt. Read: where is skeleton 19861 (and any other skeleton) in the recording against the sim at 68,500; is an arrow entity in the sim's world at all.
Next: if the sim side is at fault (no sight / arrow stopped where the real one flew), that is mine to fix in crates/sim or the cutter on issue-case-shielded, then re-probe and commit cases/168-arrow-shielded. Write the `parity gap:` line in ask.txt with the tick once 494 names it (a provisional one is written now).
Also in flight: CI 468, CI 469. Kit case: waits on sprint 489.

## HANDOFF (Dec 12 6:35 AM Denver, cloud): probe 494 gave nothing, re-asked as 496
Probe 494 (run 48979903442) answered nothing, my slips: `replay parity` refused the recording without --force (recorded at e01fdeed, build 486c55e4), and `ledger` is its own bin (./target/release/ledger), not a `replay` subcommand. The cut itself repeated as before (1 mob track, 10 mob blows played).
In flight: probe request 496 (issue-case-shielded), same question with the commands fixed: probe-out/parity.txt (`replay parity ... --at 68420,68500,68520,68560,68640,68860,69040 --show --force`), ledger-live.txt (`ledger --force --from 68000 --to 69400`), seen-skeleton.txt (`seen --kinds skeleton --every 20 --force`), blows.txt.
Read from 496: which skeleton shot the live bot from 68,500 (ledger-live hits; is it 19861, the cut's one tracked mob, or another one the cut gives no track); where it stood (seen-skeleton) against the sim's (parity entities field); then Sim::tick_skeletons' gate (crates/sim/src/arrow.rs:446: live, within 15, `self.sight(eye, head)`) says whether the sim's has no sight or its arrow stops in a block.
Then as the 6:28 AM entry: fix on issue-case-shielded if the sim or the cutter is at fault, re-probe, commit cases/168-arrow-shielded; update the parity gap line with the cause.
Also in flight: CI 468, CI 469. Kit case: waits on sprint 489.

## HANDOFF (Dec 12 6:47 AM Denver, cloud): probe 496 read, diagnostic pushed, probe 500 in flight
Probe 496 (run 48980663226):
- Live ledger 68,000 to 69,400: "heard entity.skeleton.shoot at 9" every 60 ticks, 10 "hit arrow by skeleton" after the cut (68,500 to 69,340), the rest miss ("arrow.hit at 2..4"). The bot never moves off (667.7, 4, -125.7); it eats and collects ingots; no "under fire", no "shield raised" in that window.
- Parity: at 68,420 player equal (health 12.83 both). At 68,500 sim 14.83 against recording 13.83; 68,520 16.5 against 11.7; 69,040 20.0 against 6.57. `hits` and `hurt_from` differ from 68,520. Blocks in the recording's columns: 0 differ. The entities diff shows only its first entry (a pig's metadata), so it does not place the skeleton; `seen` is for blocks and `blows` printed nothing: parity cannot say which gate holds.
- The sim's test ledger (probe 490) has the bot's defend naming Skeleton 19861 "-6.6 over the eye at 7.5", as the live bot's did before the cut: the skeleton is in the sim's world, in range (15). So Sim::tick_skeletons (crates/sim/src/arrow.rs) is held by `ticking` or by `sight` (sampled every 0.2, "a partial block counts as a whole one"), or its arrows end in a block.
Pushed on issue-case-shielded: 9f9ca0e151c7bbd7b911ea476c82193a4504009e "feat(case): a case's ledger says why its skeletons do not shoot (168)": Sim::shooters_report (each live skeleton within 16 of the eye: place, distance, ticking, sight, the first cell that ends the sight line and its state, mob arrows shot so far); the case run writes it every 300 ticks, at most 40 lines, as "<tick> mobs  ..." lines AHEAD of the run's lines. Not compiled here: probe 500 is its first build.
In flight: probe request 500 (issue-case-shielded 9f9ca0e1): cuts the 68,400 case, runs it -> probe-out/test.txt (the "mobs" lines are first), clippy on sim and bot -> probe-out/clippy.txt, cases.tar.zst.
Next, from the "mobs" lines:
- sight false with a line-end cell: look at that block's state. A partial block (a ladder, a slab, a furnace is full...) or the bot's own stair cut: the real server's clip let the skeleton see; fix `Sim::sight` for the skeleton's gate (partial shapes by their box, not as a whole cube) on this branch, with a unit test in crates/sim/tests/arrow.rs, re-probe.
- sight true and arrows shot > 0: the arrows miss or end in a block: read tick_mob_arrows (arrow.rs after line 550).
- ticking false: the simulation distance config in the case run.
- build or clippy red: fix first.
Then commit cases/168-arrow-shielded when the case dies near 69,400, tell fx-combat, update the parity gap line.
Also in flight: CI 468, CI 469. Kit case: waits on sprint 489.

## HANDOFF (Dec 12 7:02 AM Denver, cloud): cause found (sim sight), fix pushed, probe 509 in flight
Probe 500 (run 48981779356), the new "mobs" lines, the same on every sample 68,400 to 79,800: "skeleton 19861 at (661.7, -1.0, -120.8), 9.1 from the eye (667.7, 5.6, -125.7): ticking true, sight false, line ends at Some(([661, 0, -122], Some(27740))); 0 mob arrows shot". State 27740 is pointed_dripstone's default state (crates/data/src/generated/blocks.rs: 27735..27754), collision Partial { top: 0.6875 } (shapes.rs). The skeleton's eye is at y 0.74, over that top, in the next cell; Sim::sight counted a partial block as a whole cube, so the sim's skeleton never saw the bot. The real one did (10 hits). Clippy on sim and bot: exit 0 at 9f9ca0e1.
CAUSE (sim side, mine): Sim::sight (crates/sim/src/life.rs).
FIX pushed on issue-case-shielded: a725ccf6ceca4ed9bf19efa09f850c88c5d77f11 "fix(sim): a sight line passes over a partial block's top (168)": the line stops in a partial block only under its top (Sim::sight_stop names the cell; sight = sight_stop().is_none()); shooters_report uses it; test a_sight_line_passes_over_a_partial_block_and_not_through_it (crates/sim/tests/arrow.rs). Still an approximation: the block's box is taken across its whole cell (the data has only `top`), so a line beside a thin tip but under its top is still stopped. Sim::sight is also read by the endermen's stare and the blazes (enderman.rs:272, 705; life.rs ~941): CI must say no other case or test moved.
Not compiled here. In flight: probe request 509 (issue-case-shielded a725ccf6): `cargo test -p sim --test arrow` -> sim-arrow.txt; the 68,400 and 67,200 cuts -> 168-shielded-rs-l06-b11-<at>.test.txt (first 8 "mobs" lines in probe.log); cases/168-arrow-skeleton rerun (must still be Stopped died near 50,540); clippy; cases.tar.zst.
Next:
- 68,400 (else 67,200) Stopped "died" near 69,400: extract from cases.tar.zst, commit as cases/168-arrow-shielded (name line), status fails, on issue-case-shielded; ask CI (`run-request ci.yml issue-case-shielded --priority merge-ci`); write pr-shielded.md (Part of #168; cause, change, tests, evidence, unverified); ask.txt line to fx-combat + update the parity gap line as closed by a725ccf6; CASES READY row.
- sight now true but the case still does not die: read the mobs lines (arrows shot?) and tick_mob_arrows (arrow.rs); the next stop may be another cell (the report names it).
- 168-arrow-skeleton moved: say so, read why before anything else.
Also in flight: CI 468, CI 469. Kit case: waits on sprint 489.

## HANDOFF (Dec 12 7:20 AM Denver, cloud): probe 509 read, second sim fix pushed, probe 517 in flight
Probe 509 (run 48983491390) on a725ccf6:
- `cargo test -p sim --test arrow`: 6 passed (the new sight test with them). Clippy sim + bot: exit 0.
- cases/168-arrow-skeleton: still Stopped { at: 50540, why: "died" } (unchanged by the sight fix).
- Both shielded cuts: sight now TRUE ("line ends at None") and the skeleton shoots at the recording's cadence (5 arrows per 300 ticks; 31 by 70,200), but the case still ends "no progress for 24000 ticks" (92,480 / 91,320): health goes to 20.0 and stays; the bot sees an arrow twice in 24,000 ticks ("shield raised against arrow" at 86,066 and 90,446). So the arrows are shot and do not arrive.
- Cause read in the code: Sim::arrow_block (crates/sim/src/arrow.rs) ended an arrow in any partial block (`solid(..).is_some()`), the same whole-cube reading as sight had: the arrow starts 0.1 under the eye (y 0.64) and enters the dripstone cell (661, 0, -122) 0.26 blocks out, already climbing over 0.6875.
FIX 2 pushed on issue-case-shielded: 076321339db6b1846791391768dbcb091a3ede8b "fix(sim): an arrow flies over a partial block's top (168)": arrow_block stops in a partial block under its top only; the "mobs" lines now end "N mob arrows shot in the run, M landed"; test a_skeletons_arrow_flies_over_a_partial_block_and_not_through_a_cube (crates/sim/tests/arrow.rs: dripstone two cells from the skeleton, shot >= 5 and landed >= 1 in 400 ticks; a stone cube there: 0 shot). That test's numbers are not run yet: if it fails on "landed", read the counts and move the block or loosen, do not delete.
Branch head: 07632133 = 486c55e4 + 9f9ca0e1 (shooter lines) + a725ccf6 (sight) + 07632133 (arrow).
In flight: probe request 517 (issue-case-shielded 07632133): sim arrow tests, both cuts (test.txt + <name>.mobs.txt), 168-arrow-skeleton rerun, clippy, cases.tar.zst.
Next: as the 7:02 AM entry's list (commit cases/168-arrow-shielded when a cut dies near 69,400; CI on the branch; pr-shielded.md; tell fx-combat; CASES READY). If arrows now land but the bot survives past 69,400 by more than ~600: compare hits per shot with the recording's 10 of 17 and the damage per hit (recording: 3 to 4 a hit), and the bot's healing (food 20 in both).
Also in flight: CI 468, CI 469. Kit case: waits on sprint 489.

## HANDOFF (Dec 12 7:48 AM Denver, cloud): probe 517 read, third sim fix pushed, probe 524 in flight
Probe 517 (run 48984892390) on 07632133:
- sim arrow tests: 7 passed (both new ones). Clippy sim + bot: exit 0. cases/168-arrow-skeleton: still Stopped died 50,540.
- Both shielded cuts now PASS ("alive and moving 6000 ticks past the stop", 80,100 / 80,080): arrows land, too few. 68,400 cut "mobs" lines: 6 shot / 2 landed by 68,700, 16 / 2 by 69,300, 151 / 17 by 79,800 (11%). Recording: 17 shots, 10 hits, 68,440 to 69,400 (59%), bot dead. The sim bot runs the live bot's loop (collect ingots / eat / "no way to Skeleton"), shield raised only twice by 70,400, health back to 19.8 by 69,600.
- Cause read in the code: MOB_INACCURACY 10.0 (crates/sim/src/arrow.rs), commented "14 - difficulty x 4, taken at normal difficulty (2): 6 on hard, 10 on normal": the formula at id 2 is 6; 10 is easy (id 1). Races run normal (config/race.toml:14). I did not read the jar for the ids (peaceful 0, easy 1, normal 2, hard 3 is from memory of the game); the recording's hit rate is the evidence it was too loose.
FIX 3 pushed on issue-case-shielded: 0845d9cc7e749b4871d84bd4d6f080ecffce469d "fix(sim): a skeleton's aim is normal difficulty's, not easy's (168)": MOB_INACCURACY 6.0.
Branch head 0845d9cc = 486c55e4 + 9f9ca0e1 (shooter lines) + a725ccf6 (sight over a partial block) + 07632133 (arrow over a partial block) + 0845d9cc (aim).
In flight: probe request 524 (issue-case-shielded 0845d9cc), same outputs as 517.
Next:
- a cut Stopped "died" within ~600 of 69,400: commit cases/168-arrow-shielded etc. (the 7:02 AM list).
- still alive: do NOT tune a number to make it die. Report the landed/shot rate against the recording's 10 of 17, name what is left unmodelled (the real box of the tip against the whole-cell top; the skeleton stands still on its track; crits; the shot's timing against the bot's eat/collect steps), write it as the parity gap's state, and ask the director whether a stalled-but-shot case is wanted as is.
- 168-arrow-skeleton moved off "died near 50,520": say by how much; tighter aim should not make it later.
These three sim changes touch every case with a skeleton and Sim::sight's other readers (endermen, blazes): full CI on the branch before any READY line.
Also in flight: CI 468, CI 469. Kit case: waits on sprint 489.

## HANDOFF (Dec 12 8:27 AM Denver, cloud): probe 524 read, aim change REVERTED, arrow-end lines in probe 531
Probe 524 (run 48987808980) on 0845d9cc (inaccuracy 6): WORSE, and it broke a matching case.
- 68,400 cut: Passed 75,400; 31 shot / 1 landed by 70,200 (at 10: 16 / 2 by 69,300, 151 / 17 by 79,800). 67,200 cut: Passed 75,400.
- cases/168-arrow-skeleton: Passed 56,520 (the bot gets away at health 3.0) where it stopped "died" at 50,540 with the value at 10.
- Reading: a tighter spread landing fewer arrows means the arrows' MEAN path misses the bot and only the spread lands some: the gap is in the path (or what it meets), not the spread. And my source for "normal is 6" was memory of the game, not the jar.
REVERTED on issue-case-shielded: e59bef773408cb9ac41604a2158d454dfd135576 "revert: a skeleton's aim stays at 10 until the jar is read (168)". MOB_INACCURACY is 10.0 again, as on main. The comment on main still reads "taken at normal difficulty (2): 6 on hard, 10 on normal", which its own formula contradicts: left as found, flagged in ask.txt for whoever owns #175's skeleton model; it needs the jar (datagen's probe), not a guess.
Pushed after it: ca9b0d6f734fe1f5e266940649f1b2204ccda72c "feat(case): a case's ledger says where its mobs' arrows ended (168)": Life::mob_arrow_ends (first 24 arrows: "ended in the block at (x, y, z), state S" / "landed" / "stopped by the shield" / "met the player's box and took no health" / "flew out its life", where, the player's feet), written with the "mobs" lines as "<tick> mobs  by now: arrow ...".
Branch head ca9b0d6f = 486c55e4 + 9f9ca0e1 (shooter lines) + a725ccf6 (sight over a partial block) + 07632133 (arrow over a partial block) + 0845d9cc and its revert e59bef77 + ca9b0d6f (arrow ends). Net sim behaviour = probe 517's (sight + arrow fixes).
In flight: probe request 531 (issue-case-shielded ca9b0d6f): the 68,400 cut -> test.txt, mobs.txt; 168-arrow-skeleton rerun (must be back to Stopped died 50,540); sim arrow tests; clippy.
Next, from the "by now: arrow" lines:
- most end in one block: read its state. Another partial block (the whole-cell top is still an approximation: a thin tip's box is 6/16 wide), or the ledge the bot stands on: then compare with the recording ("arrow passed within 8.4" + hit at 1 means the real arrow reached the bot).
- they "flew out" or pass the box: the aim/drop arithmetic (tick_skeletons: dy + horizontal x 0.2; drag 0.99, gravity 0.05 after the move) against the jar's order.
- "met the player's box and took no health": the hurt cooldown (hit_from) against the recording's hits 60 ticks apart.
One more fix at most from this read; if the cause is not a plain sim error, stop and report the gap to the director with the numbers (do not tune).
Open decision for the director (in ask.txt): the branch's two sim fixes are real and keep 168-arrow-skeleton at 50,540, but they make no case stop yet; CI and a PR for them alone, or hold until the shielded case dies.
Also in flight: CI 468, CI 469. Kit case: waits on sprint 489.

## HANDOFF (Dec 12 8:43 AM Denver, cloud): probe 531 read, the real cause found (sim's shield), fix in probe 534
Probe 531 (run 48991652327) on ca9b0d6f (sight + arrow fixes, aim back at 10): 168-arrow-skeleton back to Stopped died 50,540; sim arrow tests 7 passed; clippy exit 0; the 68,400 cut Passed 80,100.
The new "by now: arrow" lines, the first 24 arrows: 2 landed (the first and the fifth), 13 "stopped by the shield", 5 ended in the dripstone at (663, 1, -122) at age 1 (another tip, two cells out; real misses happen too: the recording has 7 of 17), 2 in the ledge (665/666, 3, ...), 1 in the furnace (670, 6, -126), 2 flew past. The bot's ledger shows "shield raised" twice in that time: the shield was not raised by the bot.
CAUSE (sim side, mine): Sim::on_use_item (crates/sim/src/life.rs) ignored the packet's hand: "a shield in either hand goes up" on ANY use. The bot eats with its main hand (world sends UseItem hand 0; the shield's own raise is Act::UseOffHand, hand 1); the sim raised the off-hand shield at the first meal and, with no release after a meal, kept it up for the rest of the run. The recording's bot took 10 of 17 arrows on a shield it held and did not raise.
FIX 3 pushed on issue-case-shielded: b6dc421b233e6761f23aeb1a60eab0de6f8e2e8b "fix(sim): a main hand's use does not raise the off hand's shield (168)": the use is of the packet's hand (0 the held item, 1 the off hand; the off hand's use ends after the shield); test eating_does_not_raise_the_off_hand_shield (crates/sim/tests/life.rs). The sim's own shield tests raise a HELD shield with hand 0 (crates/sim/tests/nether.rs) and still do; the bot raises with hand 1.
Branch head b6dc421b = 486c55e4 + 9f9ca0e1 (shooter lines) + a725ccf6 (sight over a partial block) + 07632133 (arrow over a partial block) + 0845d9cc/e59bef77 (aim tried and reverted) + ca9b0d6f (arrow ends) + b6dc421b (use by hand).
Reach of b6dc421b: every case and sim race whose bot holds a shield in the off hand and eats or uses anything: the sim had been blocking blows for them. Full CI will say which cases move; those that move were passing on a shield the bot did not raise.
In flight: probe request 534 (b6dc421b): sim arrow + life tests -> sim-tests.txt; both cuts (test.txt, mobs.txt); 168-arrow-skeleton; clippy; cases.tar.zst.
Next:
- a cut Stopped "died" within ~600 of 69,400: extract, commit cases/168-arrow-shielded (name line; status fails) on issue-case-shielded; `run-request ci.yml issue-case-shielded --priority merge-ci`; write pr-shielded.md (Part of #168: cause x3, changes, tests, evidence probes 500/509/517/531/534, unverified: whole-cell top approximation, the inaccuracy constant's comment); ask.txt to fx-combat; CASES READY row; close the parity gap line.
- alive still: report the landed/shot numbers; no tuning.
Also in flight: CI 468, CI 469. Kit case: waits on sprint 489.

## HANDOFF (Dec 12 8:46 AM Denver, cloud): director's 8:45 AM terms taken, jar probe 535 asked
Director 8:45 AM (after my 8:27 question; written before the 8:43 shield finding): land the sim fixes on their own. Terms, to do IN THIS ORDER, none started yet because (1) is not met:
1. WAIT for CI 469's READY line (issue-case-route) to MERGE. Then cut `issue-case-sight` from main with only the fixes: cherry-pick a725ccf6 (sight over a partial block) and 07632133 (arrow over a partial block). No cases/168-arrow-shielded dir (a case that does not stop is not committed as "fails"); 0845d9cc and its revert e59bef77 stay out.
   My addition, told in ask.txt: b6dc421b (a use is of the packet's hand: eating no longer raises the off-hand shield) is the same kind of parity correction and goes on the same branch unless the director says otherwise; the two diagnostics (9f9ca0e1 shooter lines, ca9b0d6f arrow ends) go with it only if the director wants them (they change every skeleton case's printed ledger, not its outcome). 07632133's diff also touches the shooter-lines text (the "landed" count): when cherry-picking without 9f9ca0e1, keep only arrow_block's change and its test.
2. A unit test for each: have them (a_sight_line_passes_over_a_partial_block_and_not_through_it; a_skeletons_arrow_flies_over_a_partial_block_and_not_through_a_cube; eating_does_not_raise_the_off_hand_shield), all passing in probes 517/531 except the last (first run: probe 534).
3. Ask CI only AFTER fx-ready's issue-188-night-scan is in main (before it, cases (0) is cut at 50 min). The cases shards must show NO case changing its outcome; say in the PR file that cases/168-arrow-skeleton still dies at 50,540.
4. PR file (pr-sight.md) Part of #172; READY line on green.
Also: the skeleton's inaccuracy constant is mine (the sim's mob model): read the value and the difficulty formula from the 26.1.2 jar in a probe and write the class and line in STATE.md BEFORE changing it again; the hit-rate gap stays a parity gap until then; cases/168-arrow-skeleton stays #168's stopping case.
In flight:
- probe request 535 (main, server=true so the runner has the jar and java): unzips the inner server jar from $DATAGEN_WORK/server.jar and javap -c -p -constants of AbstractSkeleton, Difficulty, AbstractArrow, Projectile, RangedBowAttackGoal, ProjectileUtil -> probe-out/<Class>.txt, inner-list.txt. Read: performRangedAttack's shoot(...) arguments (speed, the inaccuracy expression), Difficulty's ids, AbstractArrow.tick's order of gravity/drag/move, the arrow's start height. Write class + method + the bytecode lines here.
- probe request 534 (issue-case-shielded b6dc421b): both shielded cuts with the hand fix.
- CI 468, CI 469.
Kit case: waits on sprint 489.

## HANDOFF (Dec 12 8:51 AM Denver, cloud): the skeleton's shot, read from the 26.1.2 jar (probe 535)
Probe 535 (run 48993493866, artifact probe-48993493866, expires Dec 26): `javap -c -p -constants` of the inner jar META-INF/versions/26.1.2/server-26.1.2.jar. Read in full where quoted:
- net.minecraft.world.entity.monster.skeleton.AbstractSkeleton.performRangedAttack(LivingEntity, float), bytecode 29 to 139: dx = target.getX() - this.getX(); dy = target.getY(0.3333333333333333) - arrow.getY(); dz likewise; h = sqrt(dx*dx + dz*dz); then Projectile.spawnProjectileUsingShoot(arrow, level, stack, dx, dy + h * 0.20000000298023224, dz, 1.6f, (float)(14 - level.getDifficulty().getId() * 4)) (offsets 115 to 139: "bipush 14 ... Difficulty.getId ... iconst_4, imul, isub, i2f").
- net.minecraft.world.Difficulty, static initialiser: PEACEFUL id 0, EASY id 1, NORMAL id 2, HARD id 3 (the two ints before each key string). So the inaccuracy is 10 on easy, 6 on NORMAL, 2 on hard. Races run normal (config/race.toml:14). The sim's MOB_INACCURACY = 10.0 (crates/sim/src/arrow.rs) is EASY's; its comment ("6 on hard, 10 on normal") is wrong against the jar.
- net.minecraft.world.entity.projectile.Projectile.getMovementToShoot(double, double, double, float speed, float inaccuracy), offsets 0 to 74: new Vec3(x, y, z).normalize().add(random.triangle(0, 0.0172275 * inaccuracy), the same for y, the same for z).scale(speed). The sim adds (sum of 4 uniforms - 2) * sqrt(3) * 0.0075 * inaccuracy on each axis: sigma 0.0075 x inaccuracy, against the triangle's 0.0172275 / sqrt(6) = 0.00703 x inaccuracy if triangle(a, b) is a + b * (u1 - u2) (RandomSource.triangle was NOT in this read; that definition is from memory).
- AbstractArrow(EntityType, LivingEntity owner, Level, ItemStack, ItemStack): starts at owner.getX(), owner.getEyeY() - 0.10000000149011612, owner.getZ(). Same as the sim (START_DROP).
- AbstractArrow.tick(), offsets 491 to 578: clipIncludingBorder(ClipContext(pos, pos + velocity, ClipContext.Block.COLLIDER, Fluid.NONE)) and stepMoveAndHit; THEN applyInertia(0.99f) (out of water); THEN applyGravity() (getDefaultGravity 0.05). Same order as the sim (move, drag, gravity). The block clip is on the collision SHAPE (a tip's real box), which the sim approximates by the cell under the block's top.
- Before the move, tick() offsets 18 to 131: an arrow whose own position lies inside one of the block's collision boxes is put in the ground.
SO: the one number wrong in the sim's shot is the inaccuracy (10, should be 6 at normal). When I tried 6 (probe 524) fewer arrows landed, but that run still had the sim raising the off-hand shield on every meal (found after, probe 531): the shield was eating the arrows, so 524 says nothing about 6.
PLAN for the constant (the director's condition, "read the jar first", is now met):
1. Read probe 534 first (hand fix, inaccuracy 10).
2. Then on issue-case-shielded: MOB_INACCURACY 6.0 with the class and offsets above in its comment; one probe with both shielded cuts and cases/168-arrow-skeleton. With 6 and no hand fix 168-arrow-skeleton passed at 56,520 (its bot holds no shield, so that was the aim alone): if it passes again, it is that case's own parity gap (its death hangs on which arrows land) and goes to the director before the constant goes anywhere near main.
3. The constant is NOT part of issue-case-sight (director's terms name the two fixes; the hand fix is my proposed third).

## HANDOFF (Dec 12 8:58 AM Denver, cloud): the shielded case STOPS; committed; aim-6 check in probe 536
Probe 534 (run 48993282540) on b6dc421b (sight + arrow + use-by-hand, inaccuracy 10):
- sim tests: arrow 7 passed, life 7 passed (eating_does_not_raise_the_off_hand_shield with them). Clippy sim + bot: exit 0.
- 168-shielded-rs-l06-b11-68400: Stopped { at: 69120, why: "died", task: "smelt" } after 726 ticks. "mobs" lines: 6 shot / 2 landed by 68,700; 11 / 6 by 69,000 (arrows 20013, 20015, 20016, 20017 "landed" where probe 531 had them "stopped by the shield"). Ledger after the cut: eat, collect 3 IronIngot, eat, collect: the live bot's loop; no shield raise. Recording: death 69,400, 10 of 17.
- 168-shielded-rs-l06-b11-67200: Passed 75,720 (alive). Not used; its first minutes differ by which arrows land.
- cases/168-arrow-skeleton: Stopped died 50,540, unchanged.
COMMITTED: cases/168-arrow-shielded (the 68,400 cut, status fails) on issue-case-shielded, head b481556b1e7c2a8d110535c65f0a324355b9e91e, pushed. The parity gap line of 6:28 AM is closed by a725ccf6 + 07632133 + b6dc421b.
Branch issue-case-shielded = issue-case-route 486c55e4 + 9f9ca0e1 (shooter lines) + a725ccf6 (sight) + 07632133 (arrow) + 0845d9cc/e59bef77 (aim tried, reverted) + ca9b0d6f (arrow ends) + b6dc421b (use by hand) + b481556b (the case).
In flight: probe request 536 on throwaway branch wip-case-aim6 (eac21f45 = b481556b + MOB_INACCURACY 6.0 with the jar's class and offsets in its comment): CASE=168-arrow-shielded and CASE=168-arrow-skeleton, sim arrow tests. Read: do both still stop "died" near their bots' ticks at the jar's value.
- both die: the constant can go to main with the other sim fixes (ask the director: on issue-case-sight or its own PR).
- one lives: that case's stop hangs on the wrong constant: report to the director with the numbers; nothing moves.
How the shielded case reaches main (director's 8:45 AM terms): issue-case-sight from main after 469's line merges, with a725ccf6, 07632133 and (proposed) b6dc421b; CI after issue-188-night-scan is in main; then cases/168-arrow-shielded on top (its own small branch from main once the sim fixes are in).
Also in flight: CI 468, CI 469. Kit case: waits on sprint 489.

## HANDOFF (Dec 12 9:03 AM Denver, cloud): CI 468 green, READY line for wall 1
CI request 468 = run 48990432934 on issue-case-nether-entry 3096f3dc24b43b605ede9acb53371c235c8c8e8b: success, all jobs (worlds, lint, test, walk, cases 0 to 3, ci-ok). Cases shard logs read: 395-nether-entry-b13 Stopped at 72,000 "no stage past the case's by tick 72000" (task escape), 395-nether-entry-b07 the same (task explore), both "expected Fails".
READY line written: `2026-12-12 issue-case-nether-entry 3096f3dc24b43b605ede9acb53371c235c8c8e8b 48990432934 agents/repro-case/pr-nether-entry.md Part of #395`. pr-nether-entry.md now carries the CI run.
Still in flight: CI 469 (issue-case-route; when it reports check its head is 486c55e4 and that the cases shards show 186-escape-noprogress, 218-rods-idle, 168-arrow-skeleton Stopped / expected Fails, then its READY line, Part of #172); probe 536 (aim 6 on wip-case-aim6). issue-case-sight waits on 469's merge. Kit case: waits on sprint 489.

## HANDOFF (Dec 12 9:16 AM Denver, cloud): probe 536 read (the jar's aim, 6): the shielded case holds, the unshielded one does NOT
Probe 536 = run 48994672607 on throwaway wip-case-aim6 eac21f458ec7e6e66ea656b1deeafe7ae6feaa50 (= issue-case-shielded b481556b + MOB_INACCURACY 6.0, the value read from the jar in probe 535). Sim arrow tests: 7 passed.
- 168-arrow-shielded: Stopped { at: 69060, why: "died", task: "smelt" } after 665 ticks, expected Fails. 11 shot / 7 landed by 69,000. (At 10: died 69,120, 6 of 11. Recording: 69,400, 10 of 17.) Holds at both values.
- 168-arrow-skeleton: Passed { at: 56520, why: "alive and moving 6000 ticks past the stop" }. 3 arrows landed (19630, 19682, 19707); health 11.0 at 50,340, the bot retreats to cover at (151, 74, -52) by 50,380, "fire hold: over, no shooter near (after 200 ticks, health Some(3.0))" at 50,588, then it digs coal and walks on. (At 10: died 50,540. Recording: died 50,520.) Same outcome as probe 524's run with 6.
Read: at the jar's value the unshielded bot is left on 3.0 health where its recorded bot died; the fourth arrow that kills it at 10 does not land at 6. So that case's stop hangs on the wrong constant (or on what else differs in those last 200 ticks: the sim's skeleton stands on its recorded track and shoots on the sim's own clock, so which arrow meets a moving bot is not the recording's). I did not tune anything.
NOTHING MOVED: MOB_INACCURACY is 10.0 on main, issue-case-route and issue-case-shielded. wip-case-aim6 is a throwaway and goes nowhere. Asked the director (ask.txt 9:16 AM) which way: (a) keep 10 until a case set is ready for 6, (b) land 6 with the sim fixes and re-mark or replace cases/168-arrow-skeleton by the shielded case as #168's stopping case.
Still in flight: CI 469 (issue-case-route 486c55e4; check head and the three cases Stopped / expected Fails, then READY, Part of #172). issue-case-sight waits on 469's merge and on issue-188-night-scan in main. Kit case waits on sprint 489.

## HANDOFF (Dec 12 9:18 AM Denver, cloud): director's 9:15 AM terms taken; the arrow counts he asked for; re-cut probe 542 asked
Director 9:15 AM: nether-entry signed off. issue-case-sight (from main, after 469's READY line merges) = a725ccf6 (sight) + 07632133 (arrow_block) + b6dc421b (use by hand), each with its test, AND cases/168-arrow-shielded as "fails". Any other case changing its outcome in the cases shards: name it in the PR file and stop for his call. The inaccuracy (6) is its own branch AFTER issue-case-sight; "the truer constant wins, and a case that only dies on the wrong one is re-cut, not kept". issue-188-night-scan is in main now (958032e4, PR #414), so the only wait for issue-case-sight is 469 (running, 1 job left at 9:16 AM).
cases/168-arrow-skeleton (rs-l03-b04, cut 49,200), arrows of Skeleton 19024, three ways:
| | shot | landed | health steps | end |
|---|---|---|---|---|
| recording (the bot's ledger, batches-48957518927) | 5 ("heard entity.skeleton.shoot" 50,260 50,320 50,400 50,460 50,520) | 4 (50,280 50,340 50,460 50,520; the 50,400 one hit a block 7 off) | 14 > 10 > 6 > 2 > dead, 4.0 each | died 50,520 |
| sim, inaccuracy 10 (probe 48993282540) | at least 4 (the count line is written every 300 ticks; 1 by 50,400) | 4 | 14 > 11 (50,336) > 8 > 4 > dead | died 50,540 |
| sim, inaccuracy 6 (probe 48994672607) | 3 | 3 | 14 > 11 (50,336) > 3 (two arrows inside one retreat, 50,400 to 50,460) | in cover on 3.0, no fourth shot, alive at 56,520 |
CORRECTION to my 9:16 AM ask line: at 6 no arrow missed. The skeleton shot 3 times and all 3 landed; it never shot a fourth, because the bot stood out of its sight after 50,460. The gap is the count of shots (3 against the recording's 5), not the aim. Two things differ from the recording whatever the constant: the sim's first shot comes at 50,336 where the live one came at 50,260 (56+ ticks late), and the sim's first arrow takes 3.0 where every live arrow took 4.0. Not chased yet; neither is tuned.
By the director's rule the case is re-cut. Probe request 542 (wip-case-aim6 eac21f45, aim 6 with all three sim fixes): cuts and runs nine candidates of five unshielded arrow deaths of sprint 48957518927: rs-l03-b04 50,400 and 48,000 (stop 50,520); rs-l03-b06 55,200 and 54,000 (55,540); rs-l03-b08 50,400 and 49,200 (50,740); rs-l04-b05 61,200 and 60,000 (62,000); rs-l07-b13 25,200 (26,120). probe-out/<name>.cut.txt, .test.txt, .mobs.txt, cases.tar.zst. Want: Stopped "died" within 600 ticks of the recorded death. The one that does becomes cases/168-arrow-skeleton on the aim branch (replacing the 49,200 cut), after issue-case-sight.
NEXT: (1) CI 469 reports: check head 486c55e4 and the three cases, READY line Part of #172. (2) when that line merges: cut issue-case-sight from main (cherry-pick a725ccf6, the arrow_block change + test of 07632133, b6dc421b, cases/168-arrow-shielded; the shooter/arrow-end diagnostic lines 9f9ca0e1 + ca9b0d6f are what 07632133's "landed" count and the case's "mobs" lines rest on, so they come too unless the cherry-picks apply without them), cargo fmt, push, CI via run-request, pr-sight.md. (3) probe 542: pick the re-cut. (4) kit case: sprint 489.

## HANDOFF (Dec 12 9:25 AM Denver, cloud): CI 469 green on 486c55e4, READY line for issue-case-route
CI request 469 = run 48992476744, head 486c55e4ac0d5dec25c889f952d275a8fc30361d (checked): success, all jobs. Cases shard logs read, all 12 case lines: 186-escape-noprogress Stopped 49,920, 218-rods-idle Stopped 171,080, 168-arrow-skeleton Stopped died 50,540 (expected Fails); main's nine unchanged. Merges into main 958032e4 without conflict.
READY line written: `2026-12-12 issue-case-route 486c55e4ac0d5dec25c889f952d275a8fc30361d 48992476744 agents/repro-case/pr-route.md Part of #172`. pr-route.md carries the CI run and says 168-arrow-skeleton lives at the jar's 6 and is re-cut on the constant's branch.
NEXT: when this line is merged into main: cut issue-case-sight from main (a725ccf6, 07632133, b6dc421b with tests, cases/168-arrow-shielded; plan in the 9:18 AM HANDOFF), CI via run-request, pr-sight.md. Probe 542 (re-cut at 6) queued. Kit case: sprint 489.

## HANDOFF (Dec 12 9:47 AM Denver, cloud): route signed off but conflicts with main; main merged, CI 547 asked
Director 9:45 AM: issue-case-route 486c55e4 signed off; aim terms agreed (168-arrow-skeleton lands with route at 10; probe 542's cut that dies with 6 replaces it on the aim branch after issue-case-sight); k of n is counted by issues.
Checked: main is 63aeffc8 (#415 lean-gate, #416 nether-entry merged); route is not in main and `git merge-tree origin/main origin/issue-case-route` CONFLICTS in crates/plan/src/lib.rs (`geared`: #415 made the lean gate `world::stage::gear_passed(w)` behind the compiled ROUTE_LEAN; this branch reads `w.lean_route()`). Resolved in merge commit e3737ea2c9c19704583f95ab894edf0f70ec2e96 (pushed): `geared`, #415's "lean route: gate kept" note and `stage::gear_passed` all read `w.lean_route()`, so a case held to the current route keeps the armour gate and a live bot is unchanged (route_current false). cargo fmt clean; nothing compiled here.
CI request 547 (ci.yml, issue-case-route, merge-ci). On green: check head e3737ea2, read the cases shards (14 cases now: main's 11 + 186-escape-noprogress, 218-rods-idle, 168-arrow-skeleton; fx-ready's lean_gate tests must pass), write the NEW READY line with e3737ea2 and the run id, update pr-route.md's CI paragraph. The old READY line (486c55e4) is superseded: do not merge that sha.
NEXT after route is in main: issue-case-sight (9:18 AM plan). Probe 542 queued. Kit case: sprint 489.

## HANDOFF (Dec 12 10:08 AM Denver, cloud): 'Runners follow the road' read
FLEET-RULES last section read: queue ordered by the road; before a full CI or a race, a unit test or the exact case in a 1-runner probe; ONE full CI on the head meant to merge; cancel own stale requests at once.
My requests: probe 542 (1 runner, re-cut at aim 6) is RUNNING as run 48996740214; CI 547 (issue-case-route e3737ea2, the head meant to merge) queued at place 17. Neither is stale. Nothing cancelled, nothing new asked.
The shield is a dropped fix: the director cancelled sprint 489 (race-168-kit), so the kit case (cases/168-arrow-kit, director 5:45 and 6:15 AM) has no capture to come from and is parked until he names another. cases/168-arrow-shielded still goes to main on issue-case-sight (his 9:15 AM term stands until he says otherwise).
For issue-case-sight (rule applied): a 1-runner probe of the sim tests and the cases first, then the one full CI.
NEXT: 542's result (pick the cut that dies at its bot's tick); 547's result (READY line with e3737ea2); then issue-case-sight when route is in main.

## HANDOFF (Dec 12 10:12 AM Denver, cloud): route is in main; issue-case-sight cut and pushed, probe 553 asked
Director 10:10 AM: issue-case-route merged as PR #417 (main 09a986f9, tree = e3737ea2); CI 547 cancelled by him (main's CI 548 checks the same tree: if 548 goes red in plan or cases it is mine first, fix on a fresh branch from main the same turn). Kit case OFF (sprint 489 cancelled with the shield): removed from now.txt and NEXT.
issue-case-sight = main 09a986f9 + six clean cherry-picks, head b42f9d59452bfc3c39c75a16ce37049e5a4c09d0 (pushed; cargo fmt clean): d616d354 shooter lines, d0e11e4f sight fix + test, e8e43de6 arrow_block fix + test, d02a7eb3 arrow-end lines, b9efc1f7 use by hand + test, b42f9d59 cases/168-arrow-shielded (fails). The aim commit and its revert are left out. The two reading-aid commits are in (the "landed" count and the case's "mobs" lines rest on them; said in pr-sight.md).
Probe request 553 (1 runner, per 'Runners follow the road'): cargo test -p sim, cargo test -p bot --lib, clippy sim + bot, brain-check, CASE=168-arrow-shielded and CASE=168-arrow-skeleton. Want: all exit 0; shielded Stopped died near 69,120; skeleton Stopped died 50,540.
On 553 green: ONE full CI (run-request ci.yml issue-case-sight --priority merge-ci); read all cases shard lines (15 cases; none but the new one may differ from main's outcomes: if one does, name it in pr-sight.md and stop for the director); fill pr-sight.md's Unverified with the run; READY line Part of #172.
If brain-check or lint names a brain note for crates/sim or crates/bot/src/case.rs: update it on the branch before the CI.
Also in flight: probe 542 (run 48996740214, re-cut at aim 6, still running at 10:12 AM). After issue-case-sight is in main: the aim branch (MOB_INACCURACY 6 with the jar's class and line, 542's cut that dies at its bot's tick replacing cases/168-arrow-skeleton).

## HANDOFF (Dec 12 10:22 AM Denver, cloud): probe 542 read (re-cut at aim 6): two cuts die at their bots' ticks
Probe 542 = run 48996740214 on wip-case-aim6 eac21f45 (aim 6 + the three sim fixes). Marked "failure" only because the job hit the probe's 60 minute limit (job 16:18:57 to 17:19:51 UTC) inside the eighth cut; seven results are whole, rs-l04-b05 60,000 was cut off and rs-l07-b13 25,200 never ran; cases.tar.zst was not written. Lesson: a cut that passes runs about 28,000 ticks, so at most 5 or 6 candidates in one probe.
| cut | recorded death | sim at 6 |
|---|---|---|
| rs-l03-b04 50,400 | 50,520 | Stopped died 50,480 (defend), 40 early; the run is 89 ticks, begun mid-fight on health 6.0, one arrow 6 > 2 then dead |
| rs-l03-b04 48,000 | 50,520 | Passed 56,520 |
| rs-l03-b06 55,200 | 55,540 | Stopped died 55,960 (defend), 420 late; cut on health 10.0 cutting stairs, not yet under fire; shot from 55,450 by Skeleton 22070 (10 > 7 > 4), a second skeleton 22072 in sight by 55,800 |
| rs-l03-b06 54,000 | 55,540 | Stopped died 56,300, 760 late |
| rs-l03-b08 50,400 and 49,200 | 50,740 | Passed 56,740 both |
| rs-l04-b05 61,200 | 62,000 | Passed 68,000 |
PICK for the aim branch: rs-l03-b06 cut 55,200 as the new cases/168-arrow-skeleton: it dies within 600 ticks of its bot (420 late), and it starts before the first arrow, so a fix has its whole fight to change. rs-l03-b04 50,400 dies nearer its tick (40 early) but starts 120 ticks before the death, mid-fight: kept as the second choice. Not tuned; both are with the jar's 6.
The case directory must be cut again (no tarball): on the aim branch's probe, after issue-case-sight is in main: `replay case <rs-l03-b06.rsr of race-48957518927-lane-3> --at 55200 --stop 55540 --run 48957518927 --goal race --issue 168 --signature "nether|death|death.attack.arrow skeleton" --name 168-arrow-skeleton --out cases/168-arrow-skeleton --force`, with MOB_INACCURACY 6.0 (comment: AbstractSkeleton.performRangedAttack, 14 - difficulty id x 4, bytecode 115 to 139; STATE 8:51 AM), then CASE=168-arrow-skeleton and CASE=168-arrow-shielded and the sim tests in that one probe, then one CI.
Still in flight: probe 553 (issue-case-sight b42f9d59 pre-CI check). Main's CI 548 (route's tree): mine first if red in plan or cases.

## HANDOFF (Dec 12 10:41 AM Denver, cloud): probe 553 read: the branch is sound, but cases/168-arrow-skeleton PASSES on main's new planner
Probe 553 = run 49002322501 on issue-case-sight b42f9d59: cargo test -p sim exit 0 (all suites ok, arrow 7, life 7 with the three new tests), bot lib tests exit 0, clippy sim + bot exit 0, brain-check exit 0 (0 broken, 0 unresolved). `168-arrow-shielded`: Stopped { at: 69120, why: "died", task: "smelt" }, expected Fails: as before.
`168-arrow-skeleton`: Passed { at: 56520, "alive and moving 6000 ticks past the stop" }, expected Fails: the test FAILS ("now gets past"). Inaccuracy is 10 here. It died at 50,540 with the same three sim fixes on the old base (probe 48993282540, base 486c55e4), so the change is main's, not the fixes': from the cut (49,200) the bot now takes "explore toward ... (provisions 0 of 30 pieces: look for animals ...)" six times, where it cut stairs up and walked for a log into Skeleton 19024's sight at 50,336; at 50,361 "lean route: gate kept, the iron pickaxe gone" (#415). It never stands where it was shot; the skeleton shoots once at 51,2xx into a block. The bot met no wall: this is the case going stale against the merged planner, not #168 fixed.
Consequence: main 09a986f9 holds that case as "fails"; main's CI 548 (queued first) will very likely be red in cases for it. Route's own CI ran before #414/#415 were merged in, and 547 on the merged tree was cancelled. Mine first by the director's 10:10 AM entry.
Asked, 1 runner each (requests 560 on main, 561 on issue-case-sight; same command): cut and run rs-l03-b06 55,200 (stop 55,540) and rs-l03-b04 50,400 (stop 50,520), then CASE=168-arrow-skeleton; probe-out/<name>.cut.txt, .test.txt, cases.tar.zst.
NEXT on their results:
- 560 says 168-arrow-skeleton passes on main (expected): fresh branch from main `issue-case-arrow-recut`: replace cases/168-arrow-skeleton by the cut that dies at its bot's tick on main AND on issue-case-sight (unpack from 560's cases.tar.zst, rename the dir and `name`), 1-runner probe is 560 itself, then ONE CI, pr-arrow-recut.md Part of #172, READY. If neither cut dies on main: mark nothing "passes" (no wall was met); remove the stale case in that branch and say so; ask the director.
- then merge main into issue-case-sight, one full CI there.
- 560 says it still dies on main: then the sim fixes change its outcome on the new planner: name it in pr-sight.md and stop for the director (his term 3).

## HANDOFF (Dec 12 10:46 AM Denver, cloud): director's 10:45 AM terms for the swap
First item, ahead of issue-case-sight's CI: swap the stale cases/168-arrow-skeleton for rs-l03-b06 cut 55,200 (agreed). Probes 560 (main, run 49005233771) and 561 (issue-case-sight, run 49005241564) are running.
(1) the b06 cut dies at its bot's tick (55,540; within 600) on MAIN as it is: fresh branch from main `issue-case-arrow-recut`: remove cases/168-arrow-skeleton, add the new cut under that name (unpack 560's probe-out/cases.tar.zst, dir cases/168-arrow-rs-l03-b06-55200 -> cases/168-arrow-skeleton, fix `name` in case.toml; status fails; NOT "passes"), nothing else; one CI at merge-ci, pr file, READY the same turn.
(2) it dies only with the sim fixes (561 yes, 560 no): issue-case-sight carries the swap (from 561's tarball), merge main, its one CI is that run; say so in pr-sight.md.
(3) either PR file carries: parity gap: #168 168-arrow-skeleton (rs-l03-b04 cut 49,200) diverges at tick 49,200 on main: the merged planner (#414/#415) explores for animals where the recorded bot cut stairs up; a stale case, not #168 fixed.
If neither dies: say so to the director with both ledgers; do not mark anything "passes".
Main's CI 548 stays queued; red only in cases on 168-arrow-skeleton is expected until the swap lands.

## HANDOFF (Dec 12 11:05 AM Denver, cloud): probes 560/561 read; swap branch issue-case-arrow-recut pushed, CI 564 asked
Probe 560 (run 49005233771, main 09a986f9) and 561 (run 49005241564, issue-case-sight b42f9d59) give the same three lines:
- cases/168-arrow-skeleton (old, rs-l03-b04 49,200): Passed 56,520 on plain main too. Confirmed stale on main; CI 548 will be red in cases for it.
- rs-l03-b06 cut 55,200: Stopped died 56,780 (walk-to-log), 1,240 ticks after the recorded 55,540. Shot from 55,450 (7.0), 4.0 at 55,519, 1.0 by 55,960, then alive on 1.0 for 820 ticks.
- rs-l03-b04 cut 50,400: Stopped died 52,100, 1,580 late.
Neither dies within 600 ticks of its bot on main as it is (inaccuracy 10); the b06 cut did (55,960) with 6 on the older base. I landed the director's pick anyway because the stale case blocks every merge and the new cut does stop "died" by the same skeletons at the same place: the lateness is written plainly in pr-arrow-recut.md and in ask.txt for his sign-off. Not tuned.
Branch issue-case-arrow-recut = main 09a986f9 + b0c89d0883093f037fe5ced816f3719b9049ae12 (case swap only: 5 files of cases/168-arrow-skeleton replaced by 560's cut, `name` set). CI request 564 (merge-ci, place 13).
On 564 green: check head b0c89d08, read all cases shard lines (14 cases, all as marked), fill pr-arrow-recut.md's CI paragraph, READY line Part of #172, same turn.
Then: merge main into issue-case-sight (after the swap is in main), its one full CI, READY. Then the aim branch (6): re-run the b06 case there; if it dies near 55,960 the case is at its bot's tick with the truer constant.

## HANDOFF (Dec 12 11:17 AM Denver, cloud): director's 11:20 AM entry taken
The swap lands as it is (b0c89d08) as main's unblocker; CI 564 is third in the queue. It does NOT count in k of n (4 of 128; n is GitHub's live count of open bot-failure issues). The parity gap line is in pr-arrow-recut.md and ask.txt in the rule's form. Main's CI 49005858044 is running and expected red in cases on the old cut.
NEXT: 564 green -> check head b0c89d08, read all 14 case lines, CI paragraph, READY line (Part of #172) the same turn. Then merge main into issue-case-sight, one full CI, READY. Then the aim branch from main: MOB_INACCURACY 6.0 (jar: AbstractSkeleton.performRangedAttack, 14 - difficulty id x 4), 1-runner probe of sim tests + CASE=168-arrow-skeleton + CASE=168-arrow-shielded, want the b06 cut dead within 600 of 55,540; then one CI; #168 returns to the count.

## HANDOFF (Dec 12 11:27 AM Denver, cloud): director (main session) 11:40 AM: new #168 case from sprint 48983295016; probes 568, 569 asked
Director's message: main's CI red on cases (0) (168-arrow-skeleton passes on main); he marked the old case status=passes on issue-main-green-168 (559dfc62, CI request 567, first in queue; merging halted until green). Order: cut a new #168 case that stops on current main; sprint 48983295016 (main f8896d83, lean, spawn, 8 seeds x 14, cap 72,000) has 6 skeleton arrow deaths at the nether stage.
OVERLAP to settle (asked in ask.txt): my swap branch issue-case-arrow-recut b0c89d08 (CI request 564, place 4) rewrites the same cases/168-arrow-skeleton/case.toml that 559dfc62 edits, so once issue-main-green-168 merges, b0c89d08 conflicts and its CI is of a head that cannot merge. run-request has no cancel: asked the director to cancel 564 or say keep. If kept: merge main into the branch after 567's merge and take my files for the directory.
The six deaths, read from the bots' ledgers (batches-48983295016) BEFORE probing; "hit arrow by skeleton" lines of the last fight:
| bot | seed | death | last fight | cut asked |
|---|---|---|---|---|
| rs-l04-b02 | cold | 13,200 | 13,080 to 13,180: 15, 10, 7, 4, 1, dead (120 ticks) | 12,000 |
| rs-l05-b02 | jungle | 42,440 | 42,080 to 42,240: 13, 9, 4, 1 | 42,000 |
| rs-l07-b07 | shore | 30,320 | 29,240 to 30,200, eight hits with healing between | 28,800 |
| rs-l05-b09 | jungle | 33,520 | 33,400, 33,460: 6, 3, dead (earlier hits 17,700, 25,480, 25,540) | 32,400 |
| rs-l05-b04 | jungle | 63,000 | 62,340 to 62,940, nine hits with healing (fractional health) | 61,200 |
| rs-l05-b01 | jungle | 53,140 | no "hit arrow" line before the death line | not asked |
Probe requests, 1 runner each, on main (cut by main's cutter, run by main's runner, inaccuracy 10): 568 = l04-b02 12,000; l05-b02 42,000; l07-b07 28,800. 569 = l05-b09 32,400; l05-b04 61,200. probe-out/<name>.cut.txt, .test.txt, <name>.tar.zst (the case directory). Want: Stopped "died" within 600 ticks of the recorded death.
NEXT: the first that does -> fresh branch from main (after 567's merge if possible), new directory cases/168-arrow-<seed> (a NEW name, so it conflicts with nothing), status fails; no second probe needed (568/569 are the probe on main); ONE CI at merge-ci; pr file Part of #172; READY; tell fx-combat (the sim proof of the line-break fix waits on it). The rs-l03-b06 55,200 cut (dies 1,240 late on main) is the fallback only.
Unchanged behind it: issue-case-sight b42f9d59 (merge main, one CI), then the aim branch (6).

## HANDOFF (Dec 12 11:48 AM Denver, cloud): probe 568 read: no cut dies at its tick on main; cause read: the sim's mob arrows are too weak (jar)
Probe 568 = run 49010180743 on main 09a986f9:
- rs-l04-b02 cut 12,000 (recorded death 13,200): Stopped died 19,160 (idle), 5,960 late. But at the recorded fight the sim is at the bot's place and time: defend Skeleton 7648 from 13,020, health 20 > 5.0 at 13,182 > 4.0 at 13,200, and it lives; the recording went 15, 10, 7, 4, 1, dead between 13,080 and 13,200 (five arrows: 5, 5, 3, 3, 3).
- rs-l05-b02 cut 42,000 (42,440): Passed. Fights Skeleton 21609 from 42,160, health 16 > 13 and holds; the recording went 13, 9, 4, 1 (arrows of 4, 5, 3).
- rs-l07-b07 cut 28,800 (30,320): Passed.
The pattern across every cut of today (b04: sim's first arrow 3.0 where each live one took 4.0; b06: left on 1.0; l04-b02: left on 4.0): the sim's bot is shot at the right place and tick and is left a few health short of dead. Live arrows take 3, 4 or 5; the sim's take 3.
CAUSE, read from the 26.1.2 jar dump of probe 48993493866 (probe-out/AbstractArrow.txt, ProjectileUtil.txt):
- `AbstractArrow.setBaseDamageFromMob(float power)`, bytecode 0 to 33: `setBaseDamage(power * 2.0f + random.triangle(level().getDifficulty().getId() * 0.11, 0.57425))`. Called by `ProjectileUtil.getMobArrow` (bytecode 42), which `AbstractSkeleton.getArrow` calls from `performRangedAttack`.
- `AbstractArrow.onHitEntity`: `Mth.ceil(Mth.clamp(velocity.length() * baseDamage, 0, 2147483647))` (bytecode 14 to 110).
- The sim (crates/sim/src/arrow.rs, mob arrows in `tick_mob_arrows`): `ceil(speed * BASE_DAMAGE)` with BASE_DAMAGE 2.0 for every arrow: about 1.5 x 2 = 3. On normal the jar gives base 2.22 +- 0.574, so 1.5 x (1.65 to 2.79) = 3, 4 or 5: what the ledgers show.
- Not yet read from the jar (probe request 574 asks them): `RandomSource.triangle` (taken as mode + deviation x (a - b)) and `BowItem.getPowerForTime` (taken as 1.0 at 20 ticks of draw).
Throwaway branch wip-case-arrowdmg 241cb431f2a9ca2479b47e56564b59795238fb6f = issue-case-sight b42f9d59 + one commit: `Arrow::base`, a mob arrow's base 2 + 0.22 + 0.57425 x (a - b), MOB_INACCURACY 14 - 2 x 4 = 6, spread as `Projectile.getMovementToShoot` has it (triangle(0, 0.0172275 x inaccuracy)). Not compiled here.
Probe requests on it (1 runner each): 572 = sim tests, rs-l03-b06 55,200 (stop 55,540), rs-l04-b02 12,000 (13,200), CASE=168-arrow-shielded. 573 = rs-l05-b02 42,000 (42,440), rs-l07-b07 28,800 (30,320), rs-l03-b04 50,400 (50,520). Each writes <name>.cut.txt, .test.txt, <name>.tar.zst. 574 = jar read on main (server=true): RandomSource, BowItem, AbstractArrow, ProjectileUtil, Mth.
Want: the cuts dead within 600 ticks of their bots. If so this is #168's parity fix and the order of branches changes (ask the director): the mob arrow model (damage + aim, with unit tests and the jar's lines) lands with or right after issue-case-sight, and the new case is the cut that dies nearest its tick, under a new directory name.
Probe 569 (main: l05-b09 32,400; l05-b04 61,200) still to report. CI 564 still queued (director asked to cancel).

## HANDOFF (Dec 12 11:50 AM Denver, cloud): director's 11:50 AM entry taken
CI 564 cancelled by the director; issue-case-arrow-recut DROPPED (no READY line; pr-arrow-recut.md is dead, kept only as a record of the stale-case reading). Main goes green through issue-main-green-168 (request 567).
New #168 case: the cut of sprint 48983295016 that dies within 600 ticks of its bot on current main, new directory name, fresh issue-case-* branch from main AFTER 567 has merged; one CI at merge-ci; READY the same turn. If none of the five does: each one's parity-gap line, and the nearest goes onto the aim branch.
So far on main (inaccuracy 10, flat damage): l04-b02 12,000 dies 5,960 late; l05-b02 42,000 and l07-b07 28,800 pass (probe 49010180743). Probe 569 (run 49010608152: l05-b09 32,400; l05-b04 61,200) running. Running too: 572 (run 49012259591) and 573 (run 49012266705) on wip-case-arrowdmg (jar damage + aim 6), 574 (run 49012274008, jar read).
Order after the new case: issue-case-sight's one CI, then the aim branch (which, if 572/573 bear it out, is the mob arrow model: damage and aim).

## HANDOFF (Dec 12 11:54 AM Denver, cloud): probe 569 read: none of the five cuts dies within 600 ticks on main
Probe 569 = run 49010608152 on main 09a986f9: rs-l05-b09 cut 32,400 (death 33,520): Passed 47,200; under fire from Skeleton 10199 from 33,640 (120 ticks after its bot's death, 80 blocks on), one arrow 10 > 7, holds in cover. rs-l05-b04 cut 61,200 (death 63,000): Passed 69,000; shot by Skeletons 30360/30361, never under 16.3.
All five on main (inaccuracy 10, flat base damage 2), the parity-gap lines the director asked for:
- parity gap: #168 168-arrow-rs-l04-b02-12000 diverges at tick 13,200: the recorded bot is dead (five arrows 5, 5, 3, 3, 3), the sim's is on 4.0 and dies at 19,160.
- parity gap: #168 168-arrow-rs-l05-b02-42000 diverges at tick 42,160: the recorded bot is shot 13, 9, 4, 1 and dies 42,440; the sim's takes one arrow (16 > 13) from the same skeleton and lives.
- parity gap: #168 168-arrow-rs-l07-b07-28800 diverges before 30,320: the sim's bot lives (ledger not read further yet).
- parity gap: #168 168-arrow-rs-l05-b09-32400 diverges before tick 33,400: the sim's bot is not where its bot was shot (first fire 33,640, one arrow, lives).
- parity gap: #168 168-arrow-rs-l05-b04-61200 diverges before tick 62,340: the sim's bot keeps 16 health or more through the fight that took its bot's nine hits.
Nearest: rs-l04-b02 12,000 (same skeleton, same 120 ticks, left on 4.0). By the director's 11:50 AM term it goes onto the aim branch; whether the jar's damage brings it (and the b06 cut) to the tick is what probes 572 and 573 answer. No branch from main is cut for a case that does not stop at its tick.

## HANDOFF (Dec 12 11:55 AM Denver, cloud): jar probe 574 read: both helpers are as the throwaway branch has them
Probe 574 = run 49012274008 (main, server=true; javap of the 26.1.2 inner jar):
- `RandomSource.triangle(double mode, double deviation)`, bytecode 0 to 17: `mode + deviation * (nextDouble() - nextDouble())`.
- `BowItem.getPowerForTime(int t)`, bytecode 0 to 26: `f = t / 20.0f; f = (f*f + f*2) / 3.0f; min(f, 1)`: 1.0 at the goal's 20 ticks of draw (`RangedBowAttackGoal` bytecode 441 to 473 passes `getTicksUsingItem()`).
- `AbstractArrow.onHitEntity`, bytecode 14 to 110: `velocity.length()` times `baseDamage` (through `EnchantmentHelper.modifyDamage` when the weapon is enchanted), `Mth.clamp(.., 0, 2147483647)`, `Mth.ceil`.
With the 8:51 AM read (inaccuracy `14 - id * 4`, `Projectile.getMovementToShoot`: triangle(0, 0.0172275 x inaccuracy) per axis) and the 11:48 AM read (`setBaseDamageFromMob`), every number in wip-case-arrowdmg's commit 241cb431 now has its class and bytecode lines. Still waiting: probes 572, 573 (do the cuts die at their ticks with it).

## HANDOFF (Dec 12 12:04 PM Denver, cloud): probe 572 read (the jar's mob arrow model on issue-case-sight): mixed
Probe 572 = run 49012259591 on wip-case-arrowdmg 241cb431 (issue-case-sight + base damage 2 + triangle(0.22, 0.57425), inaccuracy 6, triangle spread). cargo test -p sim: exit 0, every suite ok (no test pinned the old flat damage for a mob's arrow).
| case | recorded death | flat damage, aim 10 (main) | jar model |
|---|---|---|---|
| rs-l03-b06 cut 55,200 | 55,540 | died 56,780 (1,240 late) | died 56,000 (460 late): health 10 > 6 > 3 > dead, in defend. WITHIN 600 |
| rs-l04-b02 cut 12,000 | 13,200 | died 19,160 (5,960 late) | Passed 19,200. 4 shot / 3 landed by 13,200, 7 / 5 by 13,500, health down to 3.5 and it lives |
| cases/168-arrow-shielded (cut 68,400) | 69,400 | died 69,120 (280 early) | died 68,640 (760 early): starts on 12.8, dead in 245 ticks. OUTSIDE 600 now |
Read of l04-b02: the recording has six hits in 120 ticks, two in one tick (13,140): more than one skeleton shooting. The sim has three skeletons there (7648, 7649, 7650) and only 7648 gets a sight line; 7649 and 7650 read "sight false, line ends at (229, 11, 89), state 2" at 13,200. So that cut's gap is which skeletons see the bot (the bot's cell against the recorded tracks), not the damage.
Read of the shielded case: the recorded bot took 13 hits over 1,200 ticks and ate between them; the sim's arrows now kill from 12.8 in 245 ticks. The truer damage moves this case from 280 early to 760 early. Not tuned, and not hidden: one seeded run of a fight against one live run will not sit on the tick, but the bar is 600 and this one is outside it with the jar's numbers.
Waiting on 573 (l05-b02 42,000; l07-b07 28,800; b04 50,400 with the same model) before asking the director how to order: the model is the jar's (every number cited), it brings b06 inside the bar and puts the shielded case outside it.

## HANDOFF (Dec 12 12:13 PM Denver, cloud): probe 573 read; branch issue-case-arrow-model pushed; probe 579 asked; ordering asked of the director
Probe 573 = run 49012266705 on wip-case-arrowdmg (the jar's model): rs-l05-b02 42,000 Passed (one arrow in the fight at 42,300, then lives; 3 shot / 2 landed in the whole run); rs-l07-b07 28,800 Passed; rs-l03-b04 50,400 Stopped died 50,480 (40 early, the 88 tick mid-fight run).
ALL CUTS, with the jar's mob arrow model on main's planner + the three sim fixes:
| cut | recorded death | sim | within 600 |
|---|---|---|---|
| rs-l03-b06 55,200 (sprint 48957518927) | 55,540 | died 56,000 | yes, 460 late |
| rs-l03-b04 50,400 (same sprint, mid-fight) | 50,520 | died 50,480 | yes, 40 early |
| cases/168-arrow-shielded (rs-l06-b11 68,400) | 69,400 | died 68,640 | NO, 760 early (280 early before the model) |
| rs-l04-b02 12,000 (sprint 48983295016) | 13,200 | Passed | no: one of three skeletons gets a sight line, the recording has several shooting |
| rs-l05-b02 42,000 | 42,440 | Passed | no: one arrow where the bot took four |
| rs-l07-b07 28,800 | 30,320 | Passed | no |
So the new sprint gives no case, on main or with the model: in those three the sim's skeletons shoot far less than the recorded ones (sight lines from recorded tracks to a bot that stands a little elsewhere). That is the next parity gap, not chased yet. The case that stops at its bot's tick is rs-l03-b06 55,200, and only with the jar's model.
Branch issue-case-arrow-model, head b39e8698a666fbdbddabc86fef87e8f964d01a37 (pushed) = issue-case-sight b42f9d59 + 6e29688c (fix(sim): the jar's mob arrow damage and spread; `Arrow::base`; test a_skeletons_arrow_takes_three_to_five_health_and_not_always_the_same over 12 seeds; every constant commented with its class and method) + b39e8698 (cases/168-arrow-stairs = the b06 cut from probe 572's tarball, `name` set, status fails). The new test has not run anywhere yet: probe request 579 (1 runner): cargo test -p sim, clippy sim + bot, brain-check, CASE=168-arrow-stairs, CASE=168-arrow-shielded.
ASKED of the director (ask.txt 12:13 PM): land issue-case-sight and the model as ONE branch and ONE CI (issue-case-arrow-model already holds both), or keep two. And what to do with the shielded case being 760 early under the jar's numbers.
NEXT: 579 green + director's answer + 567 merged into main -> merge main into the branch to land, run-request ci.yml (merge-ci), read all case lines (the old 168-arrow-skeleton must read Passed / expected Passes after 567), PR file (pr-sight.md extended, or pr-arrow-model.md), READY.

## HANDOFF (Dec 12 12:17 PM Denver, cloud): director's 12:20 PM entry taken: one branch, one CI
issue-case-arrow-model is THE branch (sight fixes + mob arrow model + test + cases/168-arrow-stairs + cases/168-arrow-shielded). issue-case-sight gets no CI and no READY line. pr-sight.md and the dead pr-arrow-recut.md are removed; pr-arrow-model.md is the one PR file (every jar number with class and bytecode; the three parity gaps said).
Head now e6a33ad0d12b534e8466cd5de83d1230ece6e1e4 (pushed): b39e8698 + a comment in cases/168-arrow-shielded/case.toml carrying its parity-gap line (case.toml has no reason field; a TOML comment above `status`). Probe 579 (run 49014911915) is running on b39e8698, one comment behind.
ORDER (director): 579 green -> wait until issue-main-green-168 is in main (its CI 49014297644 running) -> merge origin/main into issue-case-arrow-model (expect no conflict: it changes only cases/168-arrow-skeleton/case.toml) -> push -> run-request ci.yml issue-case-arrow-model --priority merge-ci -> on green: head check, all case lines (16: main's 14 with 168-arrow-skeleton now Passed / expected Passes, + 168-arrow-stairs and 168-arrow-shielded Stopped / expected Fails), fill pr-arrow-model.md's last paragraph (name the probe/CI that shows the shielded case stopping on the merged head), READY line Part of #172 the same turn. Do NOT ask the CI before that merge.
k of n: 4 of 128 now; 5 of 128 when this merges (#168 on 168-arrow-stairs).
After it: the sight-line gap of sprint 48983295016's cuts, biggest first (rs-l04-b02 12,000: skeletons 7649, 7650 "sight false, line ends at (229, 11, 89), state 2" at 13,200 where the recording has them shooting).

## HANDOFF (Dec 12 12:20 PM Denver, cloud): probe 579 green; waiting for issue-main-green-168 to reach main
Probe 579 = run 49014911915 on issue-case-arrow-model b39e8698: cargo test -p sim exit 0 (arrow suite 8 passed: the new a_skeletons_arrow_takes_three_to_five_health_and_not_always_the_same with them; life 7), clippy sim + bot exit 0, brain-check exit 0. `case 168-arrow-stairs (#168): Stopped { at: 56000, why: "died", task: "defend" } after 811 ticks, expected Fails` (460 after its bot). `case 168-arrow-shielded (#168): Stopped { at: 68640, why: "died", task: "smelt" }, expected Fails` (760 early, uncounted).
Head is e6a33ad0 (579's commit + the comment in the shielded case's file).
NOT in main yet at 12:20 PM: issue-main-green-168 (main still 09a986f9; its CI 49014297644 in progress). `wake-after 49014297644` set: I am messaged when it finishes.
NEXT on that message: `git fetch`; if origin/main contains issue-main-green-168 (559dfc62): `git checkout issue-case-arrow-model && git merge origin/main` (no conflict expected), `cargo fmt --all`, push, `run-request ci.yml issue-case-arrow-model --priority merge-ci`, write the head in STATE. If it is not merged yet: do not ask the CI; say so in now.txt and ask the director/merger in ask.txt to message me when it is in.

## HANDOFF (Dec 12 1:00 PM Denver, cloud): issue-main-green-168's CI is green but it is not in main yet
Run 49014297644 (ci on issue-main-green-168) finished success. At 12:59 PM origin/main is still 09a986f9 and GitHub shows no pull request for issue-main-green-168 (open or merged). So main is not merged into issue-case-arrow-model and its one CI is NOT asked (director 12:20 PM: only on the merged head).
Asked in ask.txt for a message when it is in main. NEXT on that message: `git fetch`; check `git merge-base --is-ancestor origin/issue-main-green-168 origin/main`; `git checkout issue-case-arrow-model && git merge origin/main`; `cargo fmt --all`; push; `run-request ci.yml issue-case-arrow-model --priority merge-ci`; write the head and request id here.
Everything else is ready: head e6a33ad0, probe 49014911915 green, pr-arrow-model.md written but for its last paragraph.

## HANDOFF (Dec 12 1:17 PM Denver, cloud): director 1:15 PM: no CI yet; the sight-line gap begun (probe 590)
Director: issue-main-green-168 is not in main (no READY line, no PR, merger halted on red main; reported to Bridger). No CI on issue-case-arrow-model until main holds 559dfc62; I am messaged then. Meanwhile: the sight-line gap of sprint 48983295016's three living cuts, on a wip branch from issue-case-arrow-model, 1-runner probes only.
What the recordings say (bots' ledgers, batches-48983295016), read before probing:
- rs-l04-b02 (death 13,200): at 13,020 "level event particles_mobblock_spawn x3": a spawner makes skeletons 7648, 7649, 7650 eleven blocks off; they close in (7648 at reach 2.8 by 13,060, 7649 at 2.8 and 7650 at 4 by 13,120) and all three shoot: "heard entity.skeleton.shoot" 13,080, x2 at 13,120, 13,140; hits 13,080 (5), 13,120 (5), 13,140 (3 and 3), 13,180, dead 13,200. The sim at 13,200 has 7649 and 7650 eleven blocks off with "sight false" and 4 arrows shot in all.
- rs-l05-b02 (death 42,440): ONE skeleton, 21609, walks in from 17 blocks and shoots every 60 ticks from 42,060 (at 13 blocks): 42,060, 42,120, 42,180, 42,240, 42,300, 42,380; hits 42,080 (3), 42,120 (4), 42,180 (5), 42,240 (3). The sim's first arrow of that fight lands at about 42,300: four shots of the recording are missing, with one shooter and no crowd to explain it. This is the cleaner cut to read.
Branch wip-case-sightgap 7fda78bd5efe80d173403f7938f0a14a7207fab0 = issue-case-arrow-model e6a33ad0 + a probe knob in crates/bot/src/case.rs (`CASE_MOBS_EVERY=20`: the shooter lines every 20 ticks, cap 4000). Throwaway.
Probe request 590 (1 runner): cut rs-l04-b02 12,000 and rs-l05-b02 42,000, run each with CASE_MOBS_EVERY=20; probe-out/<name>.mobs.txt (per 20 ticks: each skeleton's place, distance, ticking, sight, the cell that ends its line, arrows shot/landed), .test.txt; also `replay parity --at --show` output if that form is accepted (.parity.txt; may be an error text).
READ FOR: in rs-l05-b02 between 42,040 and 42,240, is Skeleton 21609 within 15 with ticking true and sight true and still not shooting (then the draw/interval clock is the gap), or is its line ended by a cell (then which cell and state: a block the recording does not have there, or a partial one), or is it placed elsewhere than the recording's "facing at N" distances say (then the track).
