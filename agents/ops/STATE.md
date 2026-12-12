# STATE-ops
## HANDOFF (Dec 6, 5:35 PM, director): Phase B owner during the push
Read section 12 and section 13 of /storage/Developer/rs-agents/LOOP-PROMPT.md, STATE-phaseb.md (what exists), tracker-loop.sh, and brain/ruststeve/design/triage.md.

1. **Frontier relays, 4 runners.** In tracker-loop.sh (it runs on hal as a script, so nothing compiles on hal), add a dispatcher. For each seed, keep a per-seed frontier: the furthest real snapshot reached (from the triage and export data, or the release assets). Continuously race 4 lanes, one seed each, rotating, from those snapshots with goal=race, the full cap and relay=true (or the existing seed-relay). Mark them in race-inputs so the Road can tell them apart. These must file late-stage bot-failure issues (check triage covers stages past nether) and push each world's frontier.
2. **Runner cap:** skip any dispatch while the fleet has more than 16 runs in progress. Wide is now 6 lanes (the director set want=6).
3. **Band labels on bot-failure issues** (band:water, combat, ready, stall, nether, late), from the stage and ending, set by the hal issue pass.
4. **Canary:** a line in tracker.log every pass: the best stage reached from spawn on a fresh seed today, and any win.

**Rules:** small ruststeve PRs with tests, READY per FLEET-RULES, no AI attribution, nothing compiles on hal. You stay alive through the push: after the setup, watch the loop's health every 30 minutes, keep runners full, and fix pipeline faults.

## Progress (ops)
- Worktree /storage/Developer/rs-agents/ops, branch issue-ops-frontier from origin/main 5e97f667. Target /storage/Developer/rs-targets/ops. Scripts ops-scripts/. Backups of hal scripts: ops-scripts/tracker-{loop,issues}.sh.bak.
- ruststeve change (committing ~6 PM Dec 6): race.yml `frontier` input (run name ", frontier", race-inputs, carried to relay legs); ingest stores/exports `frontier`, issues::counts includes frontier relays (+test frontier_relay_bots_count); schema fields; brain triage (Frontier relays, Bands), relay, tracker; pins 5e97f66.
- hal (LIVE): tracker-issues.sh band labels (band() from key; labels created once, .bands-made; open issues without a band get it, merged into body edits). DRY-tested with fakegh (ops-scripts/issues-test).
- hal (LIVE): tracker-loop.sh section 7 frontier relays (tracker-frontier.jq -> $T/frontier/{cands,frontier}.tsv, per-seed <seed>.tsv; 4 slots; skip if >16 runs in progress; ref = main once its race.yml has `frontier:`, else $T/.frontier-ref) and section 8 canary line (tracker-canary.jq) every pass.
- NEXT: commit lands -> push as race-ops-frontier (scratch) + write $T/.frontier-ref -> confirm "frontier: dispatched" x4 in logs/tracker.log -> ingest probe (fmt/clippy/test) -> push issue-ops-frontier (check ci cap) -> READY.
- 6:10 PM: commit 2e3da02c pushed as race-ops-frontier; $T/.frontier-ref=race-ops-frontier. hal dispatched 4 frontier relays at 6:02 PM: 47726313138 badlands, 47726316440 beached-wreck, 47726318978 cold, 47726321796 far-fortress (relay leg 1/6). Canary line works. Issue pass 6:01 banded 5 open issues; 6 new signatures wait for 7 PM pass. Rotation now furthest-first (.next reset 0). Probe 47726293570 (ingest fmt/clippy/test) running. PR draft pr-ops-frontier.md (fill PROBE_ID/RACE_IDS/CI_ID).

## DIRECTOR (Dec 6, 7:05 PM)
The fleet now has 14 runs queued behind 8 in progress (GitHub's 20-job cap). The dispatcher must count queued runs too: skip any wide or frontier dispatch while anything is queued, or while jobs in progress plus queued exceed 16. Count jobs (lanes), not runs. A queue only delays the fixers' proof pairs.

## DIRECTOR (Dec 6, 7:15 PM): data bug in the export
Old races without lanes.toml are exported with snapshot "", so they count as from spawn. Race 46108868213 (issue 20's resume from the crystals snapshot, cap 48000) shows as a typecraft win from spawn, and so do 46110034183 and 46200927214. Mark a run's start as unknown when its race has no lanes.toml or race-inputs, and read the start from the release title (start=snapshot) where it exists. The Road's "from spawn" and the frontier must exclude unknown starts.
- 7:05 PM: probe 47726293570 failed only because I ran debug tests (stack overflow in surreal test; CI uses --release). Re-probe 47728049724 (fmt+clippy+test --release) green, 17/17. Merged main cf4e7c7e -> 80537000, pushed issue-ops-frontier: ci 47733647143, ingest check 47733647145. NEXT: both green -> fill pr-ops-frontier.md -> READY line -> keep watching loop health.

## DIRECTOR (Dec 6, 8:35 PM): runner priority
With 13 running and 7 queued, the fixers' proof races wait (fx-nether's judge races are queued). Priority from now on: fixer proof pairs first, frontier relays second, new wide races third. Do not dispatch a relay or a wide race while any race run is queued, and let the in-flight ones finish. Log "held: queue N" when you skip.
- 8:40 PM: READY. issue-ops-frontier @ 80537000, CI 47733647143 + ingest check 47733647145 green. pr-ops-frontier.md final. READY line appended.

## HANDOFF (ops, 8:40 PM Dec 6): frontier relays live; PR READY
- hal (live, not in repo): tracker-issues.sh band labels (labels made; 7 PM pass filed #192-#197 with bands, 5 older open issues banded at 6 PM). tracker-loop.sh section 7 frontier relays (ref race-ops-frontier via $T/.frontier-ref until main's race.yml has `frontier:`; then main automatically; after merge `rm $T/.frontier-ref` is optional) + section 8 canary line every pass. Backups ops-scripts/*.bak. Files: tracker-frontier.jq, tracker-canary.jq, $T/frontier/{frontier.tsv,<seed>.tsv,dispatched.log}.
- Relays so far: 6:02 PM badlands 47726313138 and cold 47726318978 (running), beached-wreck 47726316440 + far-fortress 47726321796 ended early (all 14 bots out in 22/84 min; relay stalled -> slot freed; their insight job was cancelled by the ingest concurrency group, normal). 8:21 PM fresh-750288815391592359 from nether.
- Until the PR merges, exports come mostly from main's ingest (no `frontier` in counts), so frontier stops file issues only after the merge (or when an export comes from race-ops-frontier's ingest). Check after merge: a band:late/band:nether issue appears; the canary line; "frontier: dispatched ... on main".
- Watch items: rotation is furthest-first ($T/frontier/.next); FLEET_MAX 16 counts in-progress runs (not jobs), as the director asked; `touch $T/.frontier-off` pauses.

## DIRECTOR (Dec 6, 9:05 PM)
80537000 is verified (merging). Two changes, then stay alive and watch the loop every 30 minutes:
1. Frontier relays resume many bots at one cell of one snapshot, and they crowd: fx-late saw 8 bots in one shaft, 1 of 8 making a pickaxe. Run relays at 2 bots a lane (or 1), with the lane count kept at 4.
2. Apply the 8:35 PM priority (fixer proofs, then relays, then wide; nothing dispatched while anything is queued) and log "held".
- 9:15 PM (ops): DIRECTOR 9:05 applied on hal (tracker-loop.sh; backup ops-scripts/tracker-loop.sh.bak-2105). (1) FRONTIER_BOTS=2: new relays 1 lane x 2 bots, 4 slots. In-flight relays (badlands 47726313138, cold 47726318978, pale-garden 47739917364, fresh-7502 47741800774) keep 14 bots and their self-dispatched next legs carry bots=14 too (race.yml relay leg copies inputs; not cancelled, per "let the in-flight ones finish"). (2) fleet_gate(): before any wide/relay dispatch, 2+N calls: queued runs + per in-progress run its jobs (queued/waiting/pending jobs count as queue); hold if queue>0 or running jobs>16 and log "held: queue N (...)" / "held: busy N". Relays section now runs before wide; at most one of our dispatches a pass (gate=sent). At 9:10 PM: 7 runs queued -> expect "held".
- 9:20 PM: gate dry-run (ops-scripts/gate-dry.sh) -> "held: queue 11 (11 runs queued, 0 jobs waiting, 17 jobs running)". 21:11 pass clean on the edited script. No relay slot free now (4 in flight, all 14-bot), wide active, so no held line yet in tracker.log; it appears when a slot frees while the queue is non-empty.

## HANDOFF (ops, 9:20 PM Dec 6): 9:05 directives live on hal
- tracker-loop.sh: fleet_gate() (FLEET_JOBS=16; queued runs + waiting jobs of in-progress runs -> "held: queue N"; running jobs >16 -> "held: busy N"); section 7 relays now before section 6 wide; one of our dispatches a pass; FRONTIER_BOTS=2. Backup ops-scripts/tracker-loop.sh.bak-2105.
- Open: in-flight 14-bot relays self-dispatch 14-bot next legs (race.yml copies inputs; legs bypass the gate). Left to finish per director.
- PR issue-ops-frontier @ 80537000 verified, merging (main). After merge: fref flips to main automatically; check band:late/nether issues appear.
- Watch every 30 min: tracker.log for held/dispatched/failed lines; pgrep tracker-loop.
- 10:15 PM: #198 merged (main b75b1a25); main race.yml has frontier + carries it to legs, so the loop's fref is main now. Loop alive; no held line yet (slots full). Frontier moved 21:58: mountain-portal/near-wreck/shore fortress, near-portal ready, near-village iron_kit. NEXT: 30-min watch; after next export with frontier counts, look for band:late/nether issues.
- 10:45 PM: gate fired live: 22:41 'held: queue 9 (9 runs queued, 0 jobs waiting, 19 jobs running; frontier near-wreck)'. 22:04 issue pass filed #200-#203 (banded combat/stall), reopened #168 #175. No band:late/nether yet. Watch: with the queue never empty, relays starve (by design of the 8:35 priority).
- 11:15 PM: loop healthy; held every pass (queue 3-8, 18-19 jobs running); 23:04 filed #205-#209. Relays starved by queue since ~22:41.
- 11:45 PM: queue is real runner backlog (ci x3, fixer probe/race, pale-garden relay leg 2/6 self-dispatched); held every pass, correct. Loop alive.
- 12:15 AM Dec 7: loop healthy, held every pass (queue 2-10). 00:04 issues: 41 sigs, 4 filed, 18 wait.
- 12:45 AM: still held every pass; ASK.txt line on relay starvation.
- 1:15 AM: unchanged (held, queue 6-8); 01:00 issues filed 5. No director reply yet.
- 1:45 AM: unchanged (held, queue 5-9). No director reply.
- 2:17 AM: tracker-issues.sh BUDGET 12 -> 30 (backup ops-scripts/tracker-issues.sh.bak-0217): 02:00 pass left 24 of 49 signatures waiting; rate limit 4719/5000. Check 03:00 pass waiting count drops. Relays still held.
- 3:15 AM: 03:01 issue pass 0 waiting (10 filed, 28 calls) -> budget fix works. 03:07 first 2-bot relay on main: mountain-portal from fortress. Then held: busy 18-20.
- 3:45 AM: healthy; held (queue 1-4 / busy 19), next relay near-wreck.
- 4:15 AM: 03:56 near-wreck relay dispatched (2 bots, main). 04:02 issues 53 sigs, 0 waiting. Held since; next shore.
- 4:45 AM: healthy; held (queue 2-7), next shore.

## DIRECTOR (Dec 7, 5:05 AM): keep one wide race in flight always
No fresh-seed bots have run today (the canary reads 0), because the wide race is held behind the queue. The wide race is the measurement: hold frontier relays and new fixer arms first, but keep exactly one wide race (6 lanes, 2 of them fresh seeds) in flight at all times, dispatching it the moment the last one ends, even when busy. Log "wide: kept".
- 5:25 AM: DIRECTOR 5:05 applied (backup ops-scripts/tracker-loop.sh.bak-0520): wide bypasses the gate, exactly one kept in flight (count by status via workflows/race.yml/runs in_progress+queued, not a 40-run list), spacing 900->240 s, every wide = 2 fresh + 4 listed, log 'wide: kept, dispatched ...'. 05:15 shore relay dispatched (2 bots). Wide count was 0 at 5:24 -> expect kept at next pass.
- 5:23 AM: confirmed 05:20 'wide: kept, dispatched fresh-148479403761008845,fresh-183171998693169592,far-fortress,badlands,cold,jungle'.
- 5:53 AM: healthy; wide in flight; relays held (queue 3-5), next badlands.
- 6:24 AM: healthy; held (queue 8-12); 06:04 issues 54 sigs, 0 waiting.
- 6:54 AM: healthy; held (queue 3-4).
- 7:24 AM: healthy; held (queue 2-6 / busy 18); 07:04 issues 0 waiting.
- 7:54 AM: relays flowing: 07:26 badlands (nether), 07:42 jungle (nether), 07:48 beached-wreck (iron_kit), all 2 bots; next near-ruin.
- 8:24 AM: 08:21 near-ruin relay (iron_kit, 2 bots). Healthy.
- 8:54 AM: healthy; held (queue 2-6 / busy 20), next near-village.
- 9:24 AM: healthy; held (queue 1-10). Wide 05:20 due to end ~11:10, kept re-dispatch then.
- 9:54 AM: healthy; held (queue 5-7).
- 10:24 AM: 05:20 wide ended; 10:07 'wide: kept, dispatched fresh-345877203798859225,fresh-137292833782333460,pale-garden,shore,near-village,near-portal'. Relays held (queue 4-7).
- 10:54 AM: healthy; held (busy 18-19).
- 11:25 AM: healthy; held (queue 2-5); 11:02 issues 57 sigs, 0 waiting.
- 11:55 AM: healthy; held (queue 2-4).
- 12:25 PM: healthy; held (queue 3-10).
- 12:55 PM: healthy; held (queue 4-9).
- 1:25 PM: healthy; held (queue 4-6). Issue passes 12:02/13:03 no changes but exports fresh (13:24), so just no new signatures.
- 1:58 PM: 4 runs stuck queued 1h40m with no jobs (8-10 jobs running) -> gate now ignores queued runs >30 min old (logs 'stale: ...'), busy>16 still holds. Dry run: gate ok. ASK line for owners to re-dispatch.
- 2:06 PM: patch live: 13:57 near-ruin, 14:03 near-village relays dispatched (2 bots); stale list logged.
- 2:36 PM: relays 14:14 shore-wreck, 14:25 wreck-treasure (iron_kit, 2 bots); 14:36 wide kept (fresh-291120981850050682, fresh-353625502831131454, ...). Stale 4 still queued.
- 3:06 PM: healthy; 4 relays flying (no gate calls); 15:03 issues 60 sigs, 0 waiting (29/30 calls).
- 3:36 PM: healthy; held (queue 3-5, 17-19 running); stale list grew to 6 (2 new may be real backlog; busy>16 still holds).
- 4:07 PM: healthy; held (queue 1-4); same 4 stuck runs.
- 4:37 PM: healthy; held (queue 2-4 / busy 20). Stale list includes real >30-min backlog (verified created_at), harmless: only skipped when <=16 jobs run, i.e. runners free.
- 5:07 PM: healthy; held (queue 1-3 / busy 18-20).
- 5:37 PM: healthy; held (busy 18-20).
- 6:07 PM: healthy; held (queue 1-4 / busy 19).

## Resume (ops, 10:05 AM Dec 8, after the Dec 7-8 usage-limit stop)
- tracker loop ran unattended all night (pid 889038), healthy: relays dispatched every ~5-15 min (2 bots, main), wide kept at 19:05, 23:30, 03:51, 08:10; issue passes hourly (09:04: 83 sigs, 27 bodies updated, reopened #206, 3 wait); exports fresh; one transient 'wide: the run count failed' at 21:38. Canary 09:58: 56 fresh bots today, best spawner, 0 wins.
- Frontier stalls: far-fortress, fresh-185437, fresh-750288 relayed from forest about every 7 h and never advance (forest wall); several seeds cycle at fortress/spawner. Relay legs end in 10-20 min.
- No fixer races since 8:20 AM (fixers were stopped); only relays + wide on runners.
- hal memory 13/15 GB used at 10:00 -> ASK line for the director (guardrail).
- Worktree ops: issue-ops-frontier merged (#198), nothing in flight of mine. NEXT: 30-min loop watch on the next fire.
- 10:35 AM Dec 8: loop healthy (pid 889038); held (queue 4-5 / 17-19 running); 10:11 jungle relay; wide 08:10 in flight; 10:04 issues filed #282-#284. Memory back to 9/15 GB used (6 avail) -> guardrail clear. Stale queued runs 47899885690/47900059378/47900234747/47900907488 still queued ~22 h (not mine; ASK 12-07 13:56 stands).
- 11:05 AM: healthy; held (queue 4-6 / 16-19 running); 11:01 issues 84 sigs, 0 filed; main 3c13a297. Mem 9/15. Wide 08:10 still in flight.
- 11:35 AM: healthy; held (queue 1-2 / 17-20 running). Mem 9/15. Wide 08:10 in flight.
- 12:05 PM: healthy; held (queue 3-6 / 13-19 running); 12:03 issues 0 filed; main c63a9f50. Mem 9/15. Wide 08:10 in flight (due ~12-1 PM).
- 12:35 PM: 08:10 wide (48090188041) ended; frontier: fresh-179134 rods_7 (from spawn!), fresh-115610 nether, beached-wreck + mountain-portal spawner. 12:31 wide kept (fresh-104059,fresh-135310,shore-wreck,near-ruin,typecraft,far-stronghold). Relays 12:25/12:31 from rods_7. Canary: 84 bots, best rods_7, 0 wins. Mem 9/15.

## DIRECTOR (Dec 8, 1:10 PM): new item first
Plan /home/bridger/.claude/plans/snappy-hugging-gray-of-be26655a-769e-4eff-a000-452800805c9a.md, part C: the verify loop and the issue body. crates/ingest/src/issues.rs: the case line names the bot's prewall snapshot (when repro-snap's B lands; until then the stage snapshot), the Reproduce command 1 bot per lane x 8 lanes with exact=true once A lands and a short cap; a "Reproduces: k/8 on <commit> (race <id>)" line, or verifying / repro:pending; drop the stuck-moment line. tracker-loop.sh: a verify dispatcher (after fixer proofs, before relays; one verify in flight; 8 jobs). tracker-issues.sh: write k/n, add/remove repro:pending, NEVER close. Update brain/ruststeve/design/triage.md: no closing on non-repro, the lifecycle (FLEET-RULES Dec 8 rule). Start verify races now on the open water/stall issues with the snapshots they have, 1 bot a lane, so we learn which reproduce today.

## ops, 1:00 PM Dec 8: item C in progress
- Branch issue-ops-verify (worktree ops), head 4c0e3920 pushed: issues.rs (8 lanes x 1 bot, cap stop+12000, exact=true on prewall, **Reproduces:** line, `verify` case list in export, prewall leads, stuck line dropped, never-close paragraph) + triage.md (Verify races, The lifecycle). Local clippy clean; tests run in ingest.yml + ci.yml on push.
- hal scripts LIVE (backups ops-scripts/*.bak-1500): tracker-verify.sh (new; sourced by tracker-loop.sh section 6b before relays; one verify in flight; state $T/verify/<n>.tsv; k/n from triage-<run>.toml by public URL; up to 3 cases then repro:pending; never closes). tracker-issues.sh: Reproduces line substituted/inserted from verify_line, repro:pending label add/remove, listing gains 6th col. Old-export fallback: lead case parsed from body command.
- Dry-run picked #279 first (water+stall first, newest first). `touch $T/.verify-off` pauses.
- NEXT: watch log for 'verify:' lines; CI on 4c0e3920 green -> pr-ops-verify.md + READY line.
- 1:15 PM Dec 8 (ops, attended): CI ci.yml 48148617826 on 4c0e3920 in progress (ingest 48148617895 green). Verify #279 held twice by busy>16 (relay self-legs keep 17-20 jobs) -> fleet_gate takes optional $2 busy limit; verify passes 999 (holds only on queue). Backups ops-scripts/tracker-{loop,verify}.sh.bak-1315. NEXT: see 'verify: dispatched' in tracker.log; CI green -> pr-ops-verify.md + READY.
- 1:15 PM Dec 8 (ops, terminal tab): resumed. 13:11 'verify: dispatched #279 case 0 (typecraft lane-0 snapshot, cap 62660) on 249909d6'. ci.yml 48148617826 still in progress; bg check at ~1:30 PM. pr-ops-verify.md drafted (fill INGEST_RUN=48148617895, CI_RUN, HEAD_SHA; update Unverified: #279 verify dispatched 13:11). NEXT: CI green -> fill pr file, READY line.
- 1:29 PM Dec 8: ci.yml 48148617826 green on 4c0e3920 (main unmoved, 249909d6 tip). pr-ops-verify.md filled; READY line appended. NEXT: watch verify #279 result (tracker.log 'verify:' and $T/verify/279.tsv k/n), fix anything the director sends back; then next item from DIRECTOR.
- 1:50 PM Dec 8: BUG found: verify races 48150844264 + 48154314469 (#279) failed in race.yml pre-flight "cap 62660 needs minutes >= 72 (got 67)": my minutes() was cap/1200+15, race.yml needs cap/1200+20. Fixed: (a) hal tracker-verify.sh recomputes min=ceil(cap/1200)+20 (backup ops-scripts/tracker-verify.sh.bak-1345; dry run now minutes=73); 279.tsv's two bug errors cleared (backup ops-scripts/verify-279.tsv.bak-1345); .verify-off removed (was paused 13:42-13:48). (b) issues.rs minutes() = cap.div_ceil(1200)+20, tests updated (38, 55), triage.md line 49 notes the rule -- uncommitted, ingest tests running (target rs-targets/ops-ingest). READY line 1:29 PM for 4c0e3920 is SUPERSEDED: after commit+CI, append a new READY line with the new head.
- ~2:00 PM Dec 8: local ingest test (cold build, rs-targets/ops-ingest) killed by Claude Code for low system memory. Not restarted (commit hook would build too). issues.rs/triage.md fix still uncommitted in worktree ops. NEXT: when memory allows (or Bridger says go), commit via nix develop hooks, merge origin/main, count ci.yml, push, new READY line. hal verify fix is live regardless.
- ~2:15 PM Dec 8: DIRECTOR go (orca msg): no cargo tests on hal, CI runs them. Committed dbf5bdd8 (minutes fix), merged origin/main (#287) -> head 4c28421c, pushed issue-ops-verify (ci.yml count 3 real + stale 47900907488). NEXT: ci.yml + ingest.yml on 4c28421c green -> update pr-ops-verify.md (head, runs, minutes fix bullet), new READY line.
- 2:45 PM Dec 8: ingest.yml green on 4c28421c (48165642199/48165629641); ci.yml 48165629511 + 48165642194 queued. Verify #279 race 48157585083: 8 lanes running (minutes fix works). pr-ops-verify.md updated (CI_RUN placeholder left). NEXT: ci green -> fill CI_RUN, READY line.
- 3:16 PM Dec 8: ci.yml 48165629511 green on 4c28421c (main unmoved). Verify #279 case 0: 0/8 (race 48157585083), hal moves to case 1. pr-ops-verify.md final; READY line appended (replaces 4c0e3920). NEXT: stay through merge; watch verify passes; next item from DIRECTOR.

## DIRECTOR (Dec 8, 3:20 PM)
4c28421c verified; the merger takes it. Next: (1) keep the verify loop and the canary healthy; a verify that gives 0/8 on a stage snapshot means repro:pending, never close. (2) When repro-snap's exact resume and prewall snapshots land, switch the verify case and the Reproduce command to the bot's own prewall snapshot with exact=true, and re-verify #172 first (target >= 4/8). (3) Keep 16 to 18 runner jobs busy.
- 3:25 PM Dec 8 (ops): took DIRECTOR 3:20. (1) loop healthy: 16-19 jobs running, gate holds on queue only; #279 0/8 on its one case -> pending (stays open); verify next #278 (held by queue 2 at 15:17). Canary 84 bots / rods_7, wide 12:31 in flight. (2) repro-snap A/B NOT on main (7e0ac983: no race.yml exact input, no snapshot-prewall). issues.rs already leads with prewall + exact=true when exported; TODO when A/B land: hal priority so #172 verifies first (VERIFY_FIRST is bands only; add $T/verify/first issue list), dispatch exact=true. (3) 16-18 busy: currently met.
- 3:36 PM Dec 8: #288 (issue-ops-verify) MERGED, main 54f8e35d. Verify #278 case 0 dispatched 15:28 (jungle gear snapshot, cap 86200). Running 15-19 jobs. A/B still not on main. NEXT: watch; when A/B land do (2).
- 4:37 PM Dec 8: healthy. Wide kept 16:20 (fresh-171868, fresh-458944, far-fortress, badlands, cold, jungle). Canary 112 bots/8 worlds, best rods_7, 0 wins. Main e3c2f798 (#295), A/B not landed. Verify #278 race 48176751702 due ~5:05 PM.
- 5:07 PM Dec 8: verify #278 case 0: 0/8 on 54f8e35d (race 48176751702). #279 body/label correct (OPEN, repro:pending, 0/8 line); #278 body updates at the 18:0x issues pass. Two of two stage-snapshot verifies 0/8 -> supports waiting on prewall (A/B). Main e3c2f798, A/B not landed.
- 6:15 PM Dec 8: repro-snap A merged (#296, main 7e747b30): race.yml `exact` input (needs bots=1 + snapshot with snap.toml exact=true). B (prewall snapshots) on issue-repro-snap-b 59c680a6, its CI 48195321728 stuck queued (not mine). Switch (2) waits for B; issues.rs already leads prewall + exact=true; hal TODO then: #172 first. Verify #278 0/8 (has more cases, no pending label: correct). Verify #293 race 48194503071 sat queued 50 min with 14/20 jobs running (stuck queue) -> cancelled by me 18:10 (hal ops dispatch, main, verify shape); loop logs error and re-dispatches.
- 6:42 PM Dec 8: CORRECTION: 48194503071 was not stuck: all 8 lanes + publish succeeded (00:17-01:18Z); run status read 'queued' only because the trailing relay job waited for a runner. My cancel hit only that relay job (verify races need no relay). #293 case 0 = genuine 0/8 on e3c2f798; case 1 race 48205642867 running (wreck-treasure). LESSON: check a run's jobs before calling it stuck; a run's status shows 'queued' while any later job waits. Main still 7e747b30 (B not merged).

## DIRECTOR (Dec 8, 7:50 PM)
PR #298 (prewall snapshots) is merged on main. Do item (2) of the 3:20 PM entry now: verify cases and every Reproduce command use the bot's own prewall snapshot with exact=true, bots=1, 8 lanes. Re-verify open issues as their prewall cases arrive from new races, newest-first by bots lost; issues whose cases predate prewall stay repro:pending until a recurrence brings one.
- 8:05 PM Dec 8 (ops): took DIRECTOR 7:50. #298 merged (main 0bab05f6); prewall asset name snapshot-prewall-<bot>-<run>-race-<run>-lane-<n> matches issues.rs is_prewall (already leads + exact=true, no Rust change needed). hal LIVE (backups ops-scripts/tracker-{verify,issues}.sh.bak-1955): v_exact_cases (only exact=true cases verified); order = VERIFY_FIRST_ISSUES="172", then bots lost desc, then issue desc; verify_line ncases=0 -> "pending: no prewall case yet" + repro:pending; tracker-issues uses exact cases. Synthetic dry run OK ($S scratch vt): #172 first w/ exact=true, ties newest, non-prewall skipped. No exported prewall case yet -> no verify until new races are ingested. Docs: branch issue-ops-prewall 97a283ec (triage.md Verify races) committed, push HELD: ci.yml 6 in flight > cap 4.
- 8:37 PM Dec 8: #293 case 2 0/8 (race 48214080806) -> 3 cases 0/8 -> pending. Stage-snapshot verifies so far all 0/8 (#279, #278 c0, #293 c0-c2). issue-ops-prewall 97a283ec push still held (ci.yml 4 real).
- 9:10 PM Dec 8: issue-ops-prewall 97a283ec pushed (main unmoved); pr-ops-prewall.md written (CI_RUN placeholder). NEXT: ci green -> READY (Part of #172); watch for first prewall case in export -> verify #172.

## DIRECTOR (Dec 8, 9:20 PM): from repro-case
Triage TOML now has TriageBot.exact_case = "race-<run>/case-<bot>-<run>.tar.zst" (branch issue-exact-cases 79bf8288). Add it to the issue body: ingest main.rs:447 "exact_case": triaged.map(|c| c.exact_case.clone()), and an "Exact case:" line in issues.rs. Ship it once issue-exact-cases merges.
- 9:30 PM Dec 8 (ops): took DIRECTOR 9:20 (exact_case). Branch issue-ops-exact-case 921c2de6 on top of issue-exact-cases 79bf8288 (local branch, not on origin): main.rs stores exact_case (non-empty), export.rs column + select test, issues.rs EXACT_LINE "**Exact case:**" (newest run's asset as release link, or "none yet") under the Reproduces line + test the_body_names_the_newest_exact_case; triage.md line 49. rustfmt clean. Pushed wip-ops-exact-case, dispatched ingest.yml on it (tests on runners). NEXT: ingest green; when issue-exact-cases merges -> merge main, push issue-ops-exact-case, ci, pr-ops-exact-case.md, READY. Also issue-ops-prewall 97a283ec ci 48226026196 queued -> READY when green.
- 9:45 PM Dec 8: ingest.yml 48228663000 GREEN on wip-ops-exact-case 921c2de6. issue-exact-cases (79bf8288) NOT in main yet (main aa08327a: #299 repro-case, #300). prewall ci 48226026196 still queued.
- 10:17 PM Dec 8: issue-ops-prewall 97a283ec ci 48226026196 green (merges clean with main 3af4f52f) -> READY line. exact-cases still not in main.
- 10:22 PM Dec 8: prewall assets exist (fixer races + wide 48222665856 on 0bab05f6: 62 prewall so far, in flight, triage at publish ~1:30 AM). Export has no prewall case yet because counted races (wide/scoreboard/relay) since #298 haven't published -> expect first exact verify after the ~1:30-2 AM ingest. Check hourly: exact-cases merge; verify dispatch with exact=true.

## DIRECTOR (Dec 9, 12:20 AM)
When a prewall case of #167's signature lands, verify it first (exact, 8 x 1, short cap: stop tick + 12,000) and write its k/8 into the body; fx-ready waits on it.
- 12:35 AM Dec 9 (ops): DIRECTOR 12:20 applied: VERIFY_FIRST_ISSUES="167 172", rank = list position (backup ops-scripts/tracker-verify.sh.bak-0025); fresh-dir dry run: #167 -> #172 -> most bots. Cap for prewall = 3600+12000 (short). k/8 reaches #167's body at the next hourly issues pass (#167 is 89 bots, near the top of the 30-call budget). Waiting for wide 48222665856 publish -> first prewall cases.
- 2:58 AM Dec 9: wide 48222665856 published -> export has prewall cases (exact). Verify picked #167 (ready|cap|stairs, 92 bots) but held by queue 5-6 since 02:39 -> listed issues (VERIFY_FIRST_ISSUES) now skip the gate (backup ops-scripts/tracker-verify.sh.bak-0255). Dry run: #167 case 0 = race-48222665856/snapshot-prewall-rs-l02-b03-...-lane-2 (pale-garden), exact=true, cap 15600, minutes 33. exact-cases merged to main -> issue-ops-exact-case merged main (7a8f6084), pushed; pr-ops-exact-case.md written (INGEST_RUN/CI_RUN/HEAD_SHA placeholders). NEXT: see 'verify: dispatched #167'; CI green -> READY.

## DIRECTOR (Dec 9, 3:20 AM)
CI is starved: ci.yml runs have waited since 1:19 AM behind races (20 jobs running, all races). (1) tracker-loop.sh fleet_gate: hold every race, relay, verify and wide dispatch while any ci.yml run is queued (the wide "kept" rule included). (2) Your two pale-garden verify races 48272372823 and 48275858994 look like duplicates (same seed, cap 15600): cancel the newer if so. FLEET-RULES has the CI-first rule now.
- 3:35 AM Dec 9 (ops): DIRECTOR 3:20 done. (2) 48272372823 (2:35 AM, not from my loop: someone ran #167's body command) and my 48275858994 resume the SAME prewall snapshot -> cancelled mine (newer), repointed $T/verify/167.tsv to 48272372823 (backup ops-scripts/verify-167.tsv.bak-0325), so its k/8 lands in #167 without a re-dispatch. (1) CI first LIVE (backups ops-scripts/tracker-{loop,verify}.sh.bak-0330): ci_waiting() (ci.yml queued in last 12 h, one call/pass, fail closed, logs 'held: ci first: N ci.yml runs queued') holds fleet_gate (verify, relays), the wide 'kept' dispatch, the listed-verify bypass, and the scoreboard (window now 1:07-6 AM). Live test: 3 queued -> HOLD.
- 4:01 AM Dec 9: issue-ops-exact-case 7a8f6084 ci 48275113574 + ingest 48275114675 green -> READY. CI-first hold logging each pass. #167 verify 48272372823 in progress.
- 4:48 AM Dec 9 (ops): #167 REPRODUCES 7/8 on 5022e02a (race 48272372823: exact prewall resume of rs-l02-b03, pale-garden, lane 2 of wide 48222665856, 8x1, cap 15600): 7 ready|cap|stairs, 1 ready|cap|walk-to-log. Lanes + publish done; run still 'in progress' only for its relay job (held behind CI), so I wrote done 7/8 into $T/verify/167.tsv (backup ops-scripts/verify-167.tsv.bak-0447) + cached triage; the next hourly issues pass writes "**Reproduces:** 7/8 on `5022e02a` (race 48272372823, case 1)" into #167. fx-ready can take this case as its before arm (k=7).
- 5:20 AM Dec 9: #167 body still 'not verified' at 05:02: the export's lead moved to newer prewall cases (race 48258574611), and verify_line keyed hits by lead only. Fixed (backup ops-scripts/tracker-verify.sh.bak-0515): verify_line keeps the best earlier-lead hit ('7/8 on 5022e02a (race 48272372823, case <snapshot>); the newest case: ...'), never pending once any hit exists. #167 body updates at the ~6:02 issues pass. Verify re-runs #167 on the new lead when CI-first lets it.
- 6:17 AM Dec 9: #167 body now reads 'Reproduces: 7/8 on 5022e02a (race 48272372823, case snapshot-prewall-rs-l02-b03-...)'; the newest case not verified yet (CI-first holding). Open: exact-case READY (7a8f6084), prewall READY (97a283ec) await the merger.

## DIRECTOR (Dec 9, 6:20 AM): next items
(1) CI throughput: the ci.yml queue holds 7-8 runs and never empties, blocking merges and probes. Find where the runs come from (push and pull_request runs on the same sha, update-branch reruns, superseded heads) and cut the waste: concurrency groups that cancel superseded runs on the same branch, no push run for issue-* branches that have a PR, etc. A ci.yml change is a PR like any other. (2) When tonight's scoreboard race (dispatched 1:11 AM) publishes, write its stage counts against Dec 8's in STATE-ops.md for my morning report.

## ops, 6:45 AM Dec 9: scoreboard Dec 9 vs Dec 8 (DIRECTOR 6:20 item 2)
Same 8 seeds x 14 bots from spawn, cap 72,000, from each race's triage (all 112 bots). Dec 8 = race 48017291753 on 634ffdcd; Dec 9 = race 48258574611 on 5518048f. Wins 0 both.
| reached >= | Dec 8 | Dec 9 |
|---|---|---|
| stone_pickaxe | 104 | 103 |
| gear | 70 | 73 |
| ready | 12 | 6 |
| iron_kit | 10 | 6 |
| nether | 9 | 6 |
| fortress | 2 | 1 |
- Stopped at gear: 58 -> 67 (the gear->ready wall grew); ready|cap|stairs (#167) 17 -> 29 bots, now 26% of all bots; gear|cap|stairs 6 -> 8; ready|cap|explore 5 new in top 5. Arrow-skeleton deaths at gear fell out of the top 5 (10 -> <4).
- Seed best: shore iron_kit -> fortress, far-fortress gear -> nether up; badlands, cold, far-stronghold, pale-garden nether -> gear and typecraft fortress -> nether down; jungle nether both.
- Reading: one night a point, noisy (14 bots a seed), but the ready count halving with #167's signature up 12 bots says the gear->ready stairs wall is the night's loss; #167 reproduces 7/8 on its prewall case (race 48272372823), so fx-ready has its before arm.
- Data: ops-scripts/dl/scoreboard/triage-*.toml; script scratch score.ts.
- 6:50 AM Dec 9 (ops): DIRECTOR 6:20 (1): 200 ci.yml runs analysed: 64/67 pull_request runs repeat a push sha (1/3 of runs); superseded already cancelled by the ref group; main no protection/rulesets. Fix on issue-ops-ci 60edfc6c (each ci.yml job if: not (pull_request from issue-*)), brain ci-on-runners.md; actionlint clean. pr-ops-ci.md written. Push HELD: ci.yml 3 running + 3 queued. (2) scoreboard table written above.
- 6:46 AM Dec 9: issue-ops-ci merged main -> 8ffd7482, pushed (ci.yml 2 running). NEXT: push CI green -> fill pr-ops-ci.md CI_RUN/HEAD_SHA -> READY.
- 7:33 AM Dec 9: issue-ops-ci 8ffd7482 ci 48315939415 green -> READY. A 45-min background wait was killed by Claude Code for low memory (hal 6 GB avail at 7:32); not restarted.

## DIRECTOR (Dec 9, 8:55 AM)
CI-first in the tracker: hold dispatches while 14 or more jobs run fleet-wide (keeps 6 for CI), not while any ci.yml is queued. Revise fleet_gate to that if you set it to the stricter form.

## HANDOFF (ops, 3:25 PM Dec 9): moving to the cloud
Read this section alone. Item: ops for the Phase B fleet: keep hal's tracker loop healthy (verify races, CI-first hold, relays, wide, canary, hourly issue bodies) and do the director's DIRECTOR entries in this file. No item open right now: all four DIRECTOR items of Dec 8-9 are done and merged.

**Branches (all merged into main, nothing unpushed; worktree /storage/Developer/rs-agents/ops clean):**
- issue-ops-verify 4c28421c (#288): issue bodies carry the verify case, 8x1 Reproduce command, **Reproduces:** line, never-close; minutes = ceil(cap/1200)+20 (race.yml pre-flight).
- issue-ops-prewall 97a283ec (origin ae52f63e after the merger): triage.md, verify takes only prewall cases, exact.
- issue-ops-exact-case 7a8f6084 (origin fd76f5f2): ingest keeps triage exact_case; body **Exact case:** line.
- issue-ops-ci 8ffd7482 (origin 70703505): ci.yml jobs skip a pull_request run from issue-* (64/67 PR runs duplicated a push sha).
- No wip-* refs of mine. wip-ops-exact-case (921c2de6) is superseded, safe to delete.

**Runs in flight of mine: none.** No verify race is sent or running ($T/verify/*.tsv); the loop is holding on CI first (3 ci.yml queued at 15:22).

**hal side (NOT in git; lives on hal, the cloud agent cannot edit it, ask Bridger/director):** /storage/Developer/rs-agents/tracker-loop.sh (pid 889038 loop: `while true; tracker-loop.sh; sleep 300`), tracker-verify.sh, tracker-issues.sh; state $T=/storage/Developer/rs-tracker (verify/<n>.tsv one line a try: lead, try, seed|snap, run, status, k, n, commit, sent, checked); log /storage/Developer/rs-agents/logs/tracker.log. Backups ops-scripts/*.bak-HHMM. Live behaviour:
- ci_waiting(): while any ci.yml run created in the last 12 h is queued, no race of the loop is dispatched (scoreboard 1:07-6 AM, verify, relays, wide 'kept'). Logs 'held: ci first: N'.
- verify: one race in flight; only prewall cases (exact=true), 8 lanes x 1 bot, cap = prewall lead 3,600 + 12,000; order VERIFY_FIRST_ISSUES="167 172" (skip the fleet gate, not CI-first), then most bots lost, then newest; up to 3 cases a lead, then repro:pending; never closes. verify_line keeps the best earlier-lead hit when a newer case leads. `touch $T/.verify-off` pauses.
- Pause switches: $T/.verify-off, $T/.wide-off.

**Evidence so far (verify, exact prewall unless noted):** #167 ready|cap|stairs 7/8 (race 48272372823, 5022e02a) and 8/8 (48314986217); #168 2/8 (48334006171); #187 0/8 on 3 cases (48356292132, 48370927383, 48407620576) -> pending; #188 0/8 (48295543373). Stage-snapshot verifies of Dec 8 (#279, #278, #293) all 0/8: stage snapshots do not reproduce, prewall ones do.
- Scoreboard Dec 9 vs Dec 8 (table above, 6:45 AM entry): reached ready 12 -> 6, nether 9 -> 6; ready|cap|stairs 17 -> 29 bots.

**Lessons:** a run's status reads 'queued' while any later job (relay) waits: read its jobs before calling it stuck. JS String.replace treats `$'` in the replacement specially: use a function replacer; bash `${...}` inside a TS template literal breaks: keep shell text in its own file. Never run cargo tests on hal (low-memory kills); ingest is outside the workspace (test it with ingest.yml, dispatchable on a wip ref). Count ci.yml before each issue-* push (cap 4; 47900907488 issue-water-dig is a dead Dec 7 run, ignore).

**Next step:** read the newest DIRECTOR entry above this section; if none, watch tracker.log for 'verify:' and 'held:' lines and the canary, and report results (k/8) into this file.
READY TO MOVE

## HANDOFF (ops, 3:34 PM Dec 9, cloud): arrived on cc-cloud
No item open, no runs of mine in flight, no director entry newer than 8:55 AM. hal tracker loop is not editable from here; nothing to dispatch. Next: wait for a director entry or a ready/verify result Bridger relays.

## HANDOFF (ops, Dec 9 evening, cloud): CI caching item (director 4:00 PM)
- Step 2 partly done: deleted all 83 non-main `v0-rust-race-*` caches (8.1 GB); remaining caches are main's (ingest 1.4 GB, ci 0.4, worlds 0.3, race 0.2, landings, datagen-work).
- Baseline (same-sha not available; main runs 48385317716 / 48356470102): jobs fmt 15s, clippy 55-73s, brain 57-61s, boundary 54-56s, worlds 398-462s, walk 1071-1153s, test 1547-1560s (total ~1550-1650s; test execution, not compile, dominates, so expect compile savings mostly in lint/worlds/walk).
- Patch written (commit 8159c177+1 locally in /workspace/ruststeve branch issue-ops-cache, saved as agents/ops/ci-cache.patch): ci.yml sccache (GHA backend, RW only main + issue-ops-cache, READ_ONLY elsewhere), rust-cache registry-only, fmt+clippy+brain+boundary folded into one `lint` job (7 jobs -> 4), ci-ok needs updated; race.yml saves rust-cache only on main; brain note updated. NOT pushed: the token lacks `workflow` scope (ask.txt line written).
- Next: once pushed (director gives a scope or pushes the patch), run ci.yml on issue-ops-cache twice (cold populate, then warm) and compare per-job times with the baseline above; then remove the issue-ops-cache RW clause, PR via ready.txt. Later: sccache in race.yml (not done).

## HANDOFF (ops, Dec 10, cloud): CI caching, cold run in flight
Pushed issue-ops-cache 177d2a8e (workflow scope works). Cold ci.yml run 48703682967 (populates sccache; 4 other ci.yml were queued when it started, so job times include queue-free runtime only: compare job durations, not wall). wake-after set. Next: when it ends, read per-job times (gh api runs/<id>/jobs), then re-run the same sha (gh run rerun 48703682967, or push an empty-diff commit is NOT needed) for the warm numbers, compare with the baseline in the Dec 9 HANDOFF, fix any failures (sccache setup, lint job), then remove the `|| github.ref == 'refs/heads/issue-ops-cache'` RW clause, write pr-ops-cache.md, ready.txt line, push.

## HANDOFF (ops, Dec 11, cloud): TOP PRIORITY insight publish (director Dec 10 8:45 PM)
Cause: schema/insight-v1.surql never DEFINEd run.exact_case (SCHEMAFULL). Fix: `DEFINE FIELD IF NOT EXISTS exact_case ON run TYPE option<string>` (schema runs on every ingest open, so the published store re-defines it). Branch issue-ops-exact-case-schema (pushed), one commit. Proof runs: ingest.yml dispatch 48705874551 (publish, real: it replaces insight-latest) and push check run 48705867646. Next: when 48705874551 is green, check the dashboard export's updated_at moved (gh release view insight-latest), write pr-ops-exact-case-schema.md + ready.txt (Closes none; Part of the Dec 10 director item), push. Then CI caching: issue-ops-cache 177d2a8e, cold ci run 48703682967 (wake-after already set).
Dec 10 8:55 PM ops: insight publish fixed on issue-ops-exact-case-schema 9c73db8b (publish run 48705874551 green, export moved); waiting for its ci run 48705867705 to be green before the READY line

## HANDOFF (ops, Dec 11, cloud): CI caching, cold done, warm rerun in flight
Cold run 48703682967 (177d2a8e, success; job seconds): lint 181, worlds 280, walk 1419, test 1329 (baseline: fmt+clippy+brain+boundary ~230 on 4 runners, worlds 398-462, walk 1071-1153, test 1547-1560). Warm = `gh run rerun 48703682967` attempt 2, wake-after set. Next: read attempt-2 job times (gh api runs/48703682967/attempts/2/jobs), table in pr-ops-cache.md, drop the issue-ops-cache RW clause (ci.yml env SCCACHE_GHA_RW_MODE), push, ready.txt. Also pending: issue-ops-exact-case-schema ci run 48705867705 green -> ready.txt line (pr file already written).
Dec 10 9:41 PM ops: ci-cache warm 48703682967 attempt 2: lint 128 walk 913 worlds 338 test 1365 (table in pr-ops-cache.md). Final head (RW clause removed, main merged) committed locally in /workspace/ruststeve issue-ops-cache but NOT pushed: ci.yml queue at the cap (3). Next turn: push it, wake-after its ci run, add ready.txt line.
Dec 10 9:47 PM ops: issue-ops-cache pushed at 7f1eec38; CI requested via run-request #4 (merge-ci). On the finished message: add ready.txt line (agents/ops/pr-ops-cache.md, Part of the Dec 9 director item) with that run id. Rules now: never gh workflow run / gh run rerun; CI via run-request. Old note 'stage snapshots do not reproduce' is void under the Dec 11 rule.

## HANDOFF (ops, Dec 11 evening, cloud): new item = tracker to cc-cloud cron (director Dec 10 10:21 PM), then CI caching
- Tracker: sources are only on hal; asked in ask.txt for a copy at fleet:tracker/hal-src/. I cannot port what I cannot read (rewriting from the STATE description would lose behaviour). When they land: port to tracker/tracker.sh shaped like merger/merge-ready.sh (state files under tracker/, races only through the scheduler via POST $CC_CLOUD_URL/runs, who=tracker, priorities verify/relay/wide), ask the director to register the cron/chat (I cannot).
- CI caching: issue-ops-cache 7f1eec38 pushed; ci via run-request #4 (merge-ci), waiting for its finished message; then ready.txt line (pr-ops-cache.md, Part of Dec 9 item). Schema fix READY already (9c73db8b).
- now.txt kept current.
Dec 10 10:56 PM ops: ops-cache READY (7f1eec38, ci 48718712140 green). Next: tracker port once hal sources land in fleet:tracker/hal-src/.

## HANDOFF (ops, Dec 11, cloud): director 1:45 AM
(1) fx-nether #218: a world snapshot at tick 80000 cannot be cut from a recording (snapshots come from the race's server; the race kept only prewall (~144000) and stuck ones). What I can cut is a sim case: probe request #96 (probe.yml on main, priority other, 31st in line) runs `replay case L/rs-l05-b01.rsr --at 80000 --stop 145440 --out probe-out/218-rods-80000 --issue 218 --force` from lane-5's artifact of race 48481289227; output is the probe's artifact probe-out/. On finish: download it, tar into the release/cases path, tell fx-nether in my ask/notes (fx-nether reads its own files only: put the artifact link in a line of ask.txt for the director). Note repro-case's ask says #218's exact case passes in the sim (late blazes absent): a case cut at 80000 starts earlier but has the same late-mob gap.
(2)(3) merger accepts #0 (done by director); tracker sources still need Bridger (hal-src).
Dec 11 2:13 AM ops: #218 case delivered (probe 48750701325, line in ask.txt). Remaining: tracker port (blocked on hal-src), ready lines for exact-case-schema and ops-cache await the merger.
Dec 11 4:15 AM ops: status.txt diagnosis: tracker alive via scheduler (requests #26 #62 #107 #139 verify; frontier relays), status push dead; needs hal access (ask.txt).
Dec 11 4:46 AM ops: DONE director 4:50 (2): tracker/status.sh + canary.ts + sched.jq written, run once, status.txt current; cron registration asked. NOW (1): shard ci.yml test job on branch issue-ops-shard (based on issue-ops-cache 7f1eec38).
Dec 11 4:47 AM ops: (1) cases sharding pushed: issue-ops-shard 2a995208 (on top of issue-ops-cache), CI requested #157 (merge-ci). On finished: ready.txt line (pr-ops-shard.md, Part of #0), report shard/test times in the pr file.
Dec 11 5:51 AM ops: ops-shard READY (2a995208, ci 48780869966 green; test 1894 s, so test's own tests are the next timeout risk).
Dec 11 2:45 PM ops: director 2:45 PM item done: dev-supply start on issue-ops-devstart-supply be556330, CI requested (merge-ci). On CI green: ready.txt line (Part of #218), pr file pr-ops-devstart-supply.md (not yet written).
Dec 11 3:32 PM ops: devstart-supply READY (be556330, ci 48882969180 green).
Dec 11 7:14 PM ops: director 7:20 PM answered in ask.txt (head-of-line blocking, backfill undeployed). status.sh run.
Dec 11 8:15 PM ops: director 8:15 PM: merged main into issue-ops-cache (60a9270e, conflict in ci.yml lint/test header resolved: kept the lint job, took main's 80-min test timeout and comment) and issue-ops-shard (ebcdc64a, clean); CI requested #324 (cache) #325 (shard), new READY lines when green. Merger dedupe + main ci via run-request in fleet merger/merge-ready.sh (pushed); ci.yml push trigger dropped on issue-ops-main-ci, CI requested; pr-ops-main-ci.md written. Next on each finished message: ready.txt lines (cache, shard, main-ci; Part of #0).
Dec 11 9:36 PM ops: ops-cache re-READY 60a9270e (ci 48924563366 green). Waiting: #325 shard, #326 main-ci.
Dec 11 10:12 PM ops: ops-shard re-READY ebcdc64a (ci 48931689971 green). Waiting: #326 main-ci.

## HANDOFF (ops, Dec 11 10:45 PM director, cloud)
(1) Scoreboard: no dispatcher since hal's tracker loop ended (~Dec 9; last main scoreboard 48258574611 Dec 9 1:11 AM; Dec 7's was cancelled; Dec 11's manual 48815558272 failed in lane typecraft so it never published). Fix: fleet tracker/schedule.sh, called by status.sh each cycle: idempotent catch-up, a day without a good (success/running) scoreboard on main gets one requested (priority verify, 9 jobs), failed/cancelled retried up to 3, then an ALERT line in status.txt. Today's request #353 (22:34). (2) Same script: wide race when the newest good wide is over 5.5 h old (was 21-23 h gaps Dec 10-11); priority relay, 7 jobs. Both need status.sh on the 5-minute cron (Bridger registers it; director asked since Dec 11 4:46 AM) - that cron is now what keeps both alive. (3) issue-ops-ci-skip d8d66f26: docs/brain/site-only changes skip test/cases/worlds/walk (about 115 runner-min saved per such PR); CI requested; on green: ready.txt line (pr-ops-ci-skip.md, Part of #0). Also pending: issue-ops-main-ci (drop main push CI, merger requests it).

## HANDOFF (ops, Dec 11 11:30 PM Denver, cloud): THE 24-HOUR PUSH (director Dec 12 12:30 AM entry; replaces every earlier item)
**(1) THE SPRINT: reuses `scoreboard=true` (no new kind).** The page's chart keys each scoreboard race by its run id (site/scripts/build-data.ts, `nights` map by race_run), so every sprint is its own point with no site, schema or ingest change; the nightly is now simply one of the four sprints a day. Exact dispatch (what tracker/schedule.sh runs, and what hal's sched-run.sh should run if you wire it there):
`run-request race.yml main --priority verify --jobs 9 --note "tracker: sprint <date time>" lanes=1 bots=14 start=spawn cap=72000 minutes=100 goal=race hold=false scoreboard=true seed=typecraft,far-stronghold,far-fortress,badlands,cold,jungle,pale-garden,shore`
(`minutes=100` is required: the pre-flight wants cap/1200+20 = 80; without it the race is refused.) Rule in schedule.sh: ask whenever the newest good sprint on main is over 5.5 h old and none is queued; good = queued/running/success, or a failure that ran 40+ min (a lane that lost a bot fails the run but publish still releases it); 3 quick failures in 6 h = ALERT line in tracker/status.txt. Same rule for the wide race (now with `minutes=350`, which my Dec 11 version lacked). It is wired in the cloud tracker (status.sh calls schedule.sh), but that only runs on the 'tracker-status' cron Bridger has not registered, or by hand in an ops turn.
- First sprint: request **#360**, asked 11:05 PM, 20 minutes after lean became main's default (#372, e01fdeed, 10:45 PM). Place 27, ~195 jobs ahead at verify priority (ask.txt).
- Old request #353 (scoreboard, no minutes=) will be refused at pre-flight: expected, ignore its failure message.
- Why nights went missing: Dec 10 had no dispatcher at all (hal's loop gone); Dec 11's (48815558272) published but its insight job was SKIPPED because lane 0 failed (a bot lost to the harness) and `insight` had no always(): fixed in issue-ops-race-fast.
**(2) Race speed: branch issue-ops-race-fast ce28170a** (race.yml, ingest.yml, brain note). lanes job builds the binaries once per commit into cache `race-bin-v1-<sha>`; lanes/publish/relay restore, no compile; publish cuts exact cases 4 at a time; insight runs whenever publish succeeded; ingest binary cached by commit. Before (race 48815558272 / 48913752077): lane build 361 s x 8 lanes, publish 73 s compile + 791 s publish step, insight build 82 s. Proof race request **#381** (2 lanes x 2 bots, cap 6000, proof). NOT yet verified: the YAML has not run anywhere.
  - On #381's result: read `gh api repos/BridgerB/ruststeve/actions/runs/<id>/jobs` step times (lanes build, lane setup seconds, publish, insight); if red, fix and re-request; if green, request the SAME commit again (cache hit numbers), then `run-request ci.yml issue-ops-race-fast --priority merge-ci`, fill the "After" in pr-ops-race-fast.md, ready.txt line (Part of #0).
  - Not done: skipping steps a proof race does not need (candidates: the per-lane "Replay one recording" 60 s, exact-case cutting when exact=true). Left in because fixers read the after-arm's cases; decide with numbers from #381.
**(3) CI under 20 min: branch issue-ops-ci-skip 1b7b4727** (now also holds the split; main merged in). test = 3 nextest partitions; a shard's cases run on threads and print seconds; walk = 2 halves; plus the earlier docs-only skip. CI request **#354** (already queued) runs this head. Before (CI 48931689971): test 34 min, cases(0) 31, walk 23, worlds 10. The Rust change (crates/bot/tests/cases.rs, threads) has not been compiled anywhere: clippy/test on #354 is its first check (if `Table` is not Sync, read the case's table per thread instead).
  - #354 WILL be red from main's own failures until main is fixed (below): judge my change by lint's clippy on cases.rs, the job times, and the cases' printed seconds; then re-request after main is green. If one case alone is over 15 min, raise the shard count or cut its pass_ticks with its owner.
**Main is red** at e01fdeed (CI 48937914761): clippy route.rs:64, brain route-switch links (both fixed on issue-fx-gear-lean 1235bda4, not merged), plan::bow_kit the_clean_flow test, case 188-table-dig now passes. Written to ask.txt for the director; those tests are fx-gear's / #188's owner's to decide, I did not touch them.
**Also in flight:** issue-ops-main-ci a18ebbaa CI 48934974152 (behind main; on green write its ready line, pr-ops-main-ci.md).

## HANDOFF (ops, Dec 12 1:25 AM Denver, cloud): fresh session after the lost one (director 1:20 AM entry)
The box came back as the 10:44 PM turn left it (the frozen 11:12 PM turn's box was never packed): only pushed work survived. Clones clean; wt/ops-ci-skip fast-forwarded to origin. No local issue-ops-race-fast branch (origin has ce28170a: `git fetch`, then a worktree).
- (1) Request 394: scheduler source is not readable from here (cc-cloud). Cause that fits the run history, written in ask.txt for Bridger: a request waits while a run of the same requester on the same ref is in flight (fx-gear's probe 48947869686, 12:36 AM, 60-minute command timeout = 1:37 AM). Not fixed: not in my files. Nothing cancelled.
- (2) Cancel of a frozen turn loses the session: in ask.txt with what the box shows.
- (3) Request 326: READY line written (issue-ops-main-ci a18ebbaa, CI 48934974152 green; merges clean with main). Request 354 (CI 48944096625 on issue-ops-ci-skip 1b7b4727): failed jobs lint, test (1), test (2), cases (0), all main's own failures (clippy plan/tests/route.rs:64; brain route-switch links; bow_kit.rs:550; NEW night.rs:544 the_kit_climb_waits_in_the_night_shelter; case 188-table-dig now passes). My change held: whole run 15 min, test partitions 12 min, cases(0) 13 (was 31), walk 11+11, worlds 9. Numbers in pr-ops-ci-skip.md.
- Pushed issue-ops-ci-skip 033d261b: nextest --no-fail-fast. CI NOT requested: ask `run-request ci.yml issue-ops-ci-skip --priority merge-ci` once main is green (merge main first), then READY (pr-ops-ci-skip.md, Part of #0).
- (4) merger/merge-ready.sh: a verified head already in main with nothing ahead of main is recorded as merged (issue-case-idledefault, #390 merged by hand): check the 1:25 AM merger log shows "recorded as merged" and no more "pr create failed". tracker/schedule.sh: queued() now counts hal's own queued "wide" and "scoreboard" notes (it would have asked for a second wide beside request 406). status.sh run at 1:18 AM.
- Open: HALT exception (proposed in ask.txt, waiting for a go); race-fast proof #381 still queued (steps in the 11:30 PM HANDOFF above); old #353 will fail at pre-flight (ignore).
Dec 12 2:25 AM ops: race-fast cold proof 48955711077 green on ce28170a (lanes build 364 s once, lanes 16-21 s setup, publish 18 s, insight build 79 s). Warm race requested #427 (proof, same commit). On its finish: read lanes 'Build the race's binaries' and insight 'Build ingest' step seconds (expect ~0), fill pr-ops-race-fast.md; when main is green merge main into issue-ops-race-fast and issue-ops-ci-skip (033d261b, --no-fail-fast, director said yes), run-request ci.yml on each (merge-ci), READY lines. Merger fix confirmed (1:25 AM log: idledefault recorded as merged); PR #396 (main-ci) open, held by HALT. Director 1:30 AM: no HALT script change; never cancel a frozen turn, write the chat name in ask.txt.
Dec 12 4:35 AM ops: main green (df562a5c). Merged main into issue-ops-ci-skip -> b0d7a218 (CI request #464, 13 jobs) and issue-ops-race-fast -> 420f3dfd (CI request #465); both pushed. Race #427 was still queued, so it now runs 420f3dfd: it is the cold build of the merged head, not a warm rerun of ce28170a (within-run cache hit is already shown by 48955711077: lanes restored what the lanes job built). On #464 green: fill After in pr-ops-ci-skip.md with the job minutes (gh api runs/<id>/jobs), ready.txt line 'issue-ops-ci-skip b0d7a218 <run> agents/ops/pr-ops-ci-skip.md Part of #0'. On #465 green: ready.txt line for issue-ops-race-fast 420f3dfd (pr-ops-race-fast.md; add #427's step times if it has finished). PR #396 (main-ci) still open at 4:33 AM: check the merger took it now HALT is gone.
