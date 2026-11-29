# Issue 80: the clutch under the dragon's knock-back, and breath with no way out

**Status: open.** Lead lead-80. Branch `issue-80-pumpkin`. Fixed under #80 (main's decision, 4:27 PM 2026-11-28, under Bridger's delegation: the win rate is the point). The clutch range of `crates/plan/src/spikes.rs` is issue 20's file, edited only inside `// >>> end (80)` blocks (director's fence grant). Earlier clutch walls: [`end-crystals.md`](end-crystals.md) walls 31 and "Both deaths were falls after double blows" (race 45903987747).

## Needs
A bot knocked off the ground by the dragon with a water bucket held lands in its own water wherever it is flung, or writes why it could not; a bot in a breath cloud steps out of it, not into another breath hit.

## Done (world terms)
- On the recorded states of race 46194819983 lanes 1 and 3: the clutch sends its pour inside the landing's window on lane 1's fling (a unit test); on lane 3, it pours on the first ground cell the eye sees below, or writes a note saying why there was no pour (a unit test).
- Every clutch that ends without a pour writes a ledger note with the reason.
- In a paired re-run from the crystals snapshots: no `death.fell.assist` with a water bucket held and no pour sent, and End deaths no higher than 9e1cfa0's 13/22.

## Risks
- A pour aimed at a column the body never lands on wastes the bucket (race 45899557907 lane 9: "clutch pour sent … falling 1.23", upward, at an edge).
- Seen cells only (no X-ray): under the island's edge, the ground below may be a block the bot never saw exposed, so (b) can find none.
- Knock-back can fling the bot over the void (wall 31 of `end-crystals.md`), where no pour saves it.

## The last recorded failure: race 46194819983 (c0378006, crystals 46101740935 lane 1, 4 lanes)

### Lane 1 (rs-l01-b00), `death.fell.assist ender_dragon` at 1,100
- 1,020: two dragon `mob_attack` blows (2.5 each, health to 13.1) knocked the bot off (44, 71, 4) with 12.8 under its feet. "spikes: clutch begun at (44, 71, 4) (falling with 12.8 under the feet (velocity -0.02); clutch 2; health Some(15.0); held Some(CookedPorkchop), the bucket in slot Some(43))".
- 1,060 (senses): (76.3, 88.9, 56.3), over air, holding the water bucket. The blow flung the bot up and about 60 blocks away.
- No "clutch pour sent" line between 1,020 and 1,100. The bot died of the fall at 1,100, holding the water bucket (case file).
- The porkchop was in hand from eat task #8 (`make::Always::Eat`) at 660. The clutch selects the bucket itself in the tick it begins (`spikes_clutch_hold`), so the porkchop is not the cause.

### Lane 3 (rs-l03-b00), `death.fell.assist ender_dragon` at 9,420
- 8,280: an earlier clutch from (67, 77, -28) poured at (79, 45, -32), the island's underside, and was taken back.
- 9,340 to 9,380: at about y 43 under the island's edge, in a breath cloud: "in the breath, no way out (a breath 0.0 off, radius 5.0; no cell out of it loaded within 9)" (×20). Two hits of 6.0 (`indirect_magic`, health to 9.1). "recover: pressed out of the breath at [80, 45, -31] (a cloud 1.4 off (radius 3.3); no dodge cell, never a stand in it)".
- 9,380: "spikes: clutch begun at (83, 43, -31) (falling with 0.0 under the feet (velocity -0.56); clutch 4; health Some(9.400001); held Some(CookedPorkchop), the bucket in slot Some(36))". The "0.0 under the feet" means no landing was predicted.
- No pour was sent. The bot died of the fall at 9,420, holding the water bucket.

### Probe on the recordings (46199128878: `why` through both falls, block slices under them)
- **Lane 1:** at 1,020 the bot was on its pillar at (43.9, 71.0, 3.5). The two blows flung it to (49.7, 74.6, 14.3) by 1,024, then (73.6, 92.2, 51.6) by 1,050, (77.2, 77.8, 57.3) by 1,070 and (77.7, 42.2, 58.1) by 1,090. The slice round (78, 60, 59) shows end stone at y 42 out to x 72 and at y 40 out to x 69: the bot fell past the island's underside into the void. The case's y 0.00 is the void. `death.fell.assist` is the server's name for a death after a fall the dragon began, and it was the void.
- **Lane 3:** at 9,330 to 9,380 the bot stood at (79.5 to 80.5, 45.0, -31) on two end stone blocks, (79, 44, -32) and (80, 44, -32), under the island's edge. That is the ledge the 8,300 clutch poured on. Air lay below to y 25 and all round (the slice round (84, 40, -31)). The breath's recover press walked it off: (83.9, 36.3, -30.1) by 9,384, (84.7, 4.5, -29.9) by 9,404, dead at 9,420 in the void.
- **So neither clutch had ground to pour on**, as in wall 31 of `end-crystals.md`. The landing is already predicted every tick (`predict_landing`, `landing_ground`, `GROUND_SEARCH` 64), and there was none. What killed them was being flung past the edge (lane 1) and being pressed off a ledge (lane 3).

### Fixes (this branch)
- (c) Every clutch says why no pour went: `spikes::clutch_held_back` (the bucket not in hand, no landing predicted, water already there, rising, under the ground, over the reach, the last pour too recent, another act). The reason is noted on each change, as "spikes: clutch no pour yet: …", and carried into "clutch missed" and "clutch over, out of time". Tests: `a_clutch_says_why_no_pour_went` and `a_clutch_with_no_landing_notes_it_once` (lane 3's case).
- The press out of a breath never walks off a ledge: `dragon::press_out` takes a way open and floored (`dragon::floored`: a solid block within `PRESS_DROP` 3 under the feet's level at every block out to `PRESS_AHEAD`). With none, it presses crouched, and the crouch stops at the edge. The recover row notes "recover: press held at the edge at …". Test: `a_press_out_of_the_breath_never_walks_off_a_ledge` (lane 3's ledge).
- (a) and (b) need no new code: the landing is predicted every tick, and in both falls the eye had no ground below to see.
- Not fixed: being flung past the island's edge from a pillar 44 off the fountain (lane 1). The cure is where the bot stands when the dragon comes (`end-crystals.md` wall 31: "the cure is not being knocked off").

## Open question: breath hits all at 6.0
- In the whom arm (46194819983), all 18 breath hits were 6.0. The 9e1cfa0 baseline (22 runs) had 51 hits of 3.0 and 44 of 6.0.
- By the dragon's phase at the hit, in every run of both arms, 3.0 is the perched dragon's flame (`sitting-flaming`) and 6.0 is the fireball's cloud (holding, strafe, landing-approach). The whom arm took no perch-flame hit.
- Fireball-cloud hits per 10,000 End ticks: 2.50 in the whom arm (18 in 72,060), 0.82 in the baseline (44 in 535,920).
- For 15 of the 18 whom-arm hits, no breath walk ("out of the breath to", "walk backs off a breath's", "recover: pressed out of the breath") came in the 100 ticks before. That was 9 of 44 in the baseline.
- The two breath deaths:
  - Lane 0 at 31,640: in the bunker, "breath: in the bunker at [25, 58, 12], a notch down" and "dig a notch", then three hits of 6.0 in 60 ticks, the task `explore: end: stock back to the bunker` running.
  - Lane 2 at 29,880: three hits of 6.0 in 40 ticks on the walk "dragon: go [18, 60, -8] in from the edge to wait on the ring", with no breath cloud or fireball line in the ledger before them.
- Hypothesis, unconfirmed: the old pours and covers moved the bot out of clouds by accident.

## The spike-top step-off onto a column (3e883b4e, reverted by #93, restored with `lands_wide`)
- **The split race** (4 lanes an arm, crystals l1 ×2 and crystals_1 l0 ×2, cap 48,000): "in the breath, no way out" was 0 on 9e1cfa0 (A), 3 with 90c9efe2 (B), 16 on c0378006 with the whom rule off (C), and 12 on 3e883b4e alone (D). The signature came with 3e883b4e (a resume past the island never bridges; up a spike, E4's step-off first), not 90c9efe2 and not the whom rule. Main reverted it (#93).
- **The cause at the tick** (probe 46210907911, race 46205952227 lane 0, ticks 2,300 to 2,350): resumed on its climb pillar at (42, 82, 3) beside spike [42, 0]. The step-off took east, the first of `Axis::ALL`, and landed on the top of the bot's own second column (43, ≤70, 3), a block wide. There it stood at (44.23, 71.00, 3.50) with nothing solid at y 56 or above within the slice but the spike and the two columns, so no cell out of a breath within 9. West or south fell to the island.
- **The fix:** `spikes::lands_wide`. Every step-off side (the clutch-down, the drop with the clutch, the waterfall's step) is taken only onto wide ground: the first full block under it seen exposed (`cast::seen`, no X-ray), with 3 of its 4 side neighbours ground. A neighbour is ground when its top, a full block with no full block on it, lies within a step of the landing's level, so a spike's or a pillar's side is not. Two side by side with their diagonal also count (a corner). With no wide side: "spikes: step-off refused: no wide side" with the clear sides, then the dig when calm, or the wait on the top. Tests: `the_clutch_down_lands_on_the_island_never_a_pillars_top`, `wide_ground_takes_an_islands_corner_and_edge_never_a_ridge_or_a_column`, `a_column_between_a_pillar_and_the_spike_is_no_corner`, `a_step_off_with_no_wide_side_is_refused_and_said`.
- **The paired race** (issue-80-pumpkin's 5002a7bd, which also carries all of issue 80's whom rule, against main 3cc8fc5b; races 46213122402, 46213128672, 46213134705, 46213140790):
  - "no way out": 0 on both worlds, against main's 0 and 3.
  - End deaths: 1/4, against main's 3/4.
  - Wins: 0/4, against main's 1/4. Three bots capped alive at 48,000, the dragon at 178.9, 46.6 and 7.1.
  - The new code fired: 12 "step-off refused: no wide side", 1 "press held at the edge", 15 clutch-downs, 4 resumes past the island.

## The dragon dead and no exit (main 3cc8fc5b, race 46221357439 lane 0, rs-l00-b00)
- **Needs:** with the dragon dead, the bot walks into the exit portal (`Want::Exit`) and the run reaches `win`, whatever row held it at the kill.
- **Done (world terms):** every run whose ledger says "dragon dead" also says "credits" and "stage win", or writes why not.
- **What happened** (cap 72,000, crystals_1 l0 snapshot):
  - 37,940: task #58, the dragon fight, begins.
  - 38,940: "dragon dead (entity event 3)", then "dragon: go [1, 62, -2] to the exit portal".
  - 38,980: "dragon: hold waiting for the exit portal", 3.0 from the fountain.
  - 39,140: "end #58 dragon after 1200 ticks: dragon fight hands back". The task's 1,200-tick hand-back came 200 ticks after the kill, inside the wait for the portal to light.
  - Then, at 39,140, "end: up a pillar at (1, 63, -2), the crystals' task first (0 crystals alive, 3 pillars standing)".
  - From there no task started again. The ledger shows only "spikes: no crystal left" (×22), "spikes: no way yet to the water left at (-10, 65, -10)" (×21) and "end: no more walks to the bunker", to "NoProgress for 24,000 ticks". The run never reached `win`.
- **The fix arm's wins** (46221346167 lanes 0 and 1) killed the dragon 800 ticks into the dragon task, saw the portal within 200 ticks and exited inside the same task (lane 1: dead 21,360, "dragon: exit [2, 62, 1]" and "credits" at 21,560). The same hand-back would strand it too: the code is the same on both arms, and on b310d7d3 (#96 does not touch it).
- **Cause (hypothesis, from the ledger):** after the hand-back, E3's "up a pillar" row (`end.rs`: `on_pillar` or `on_spike`, then `end_spikes`) runs ahead of `dragon_task` and keeps the bot on the crystals' rows with no crystal left, so `decide`'s `Want::Exit` never runs again. Why (1, 63, -2) beside the fountain reads as a pillar (a recorded pillar's column, or `tower` taking the exit portal's bedrock as a free-standing column) is unconfirmed. A `why` at 39,140 with a block slice would show it.
- **Proposed fix (structural):** with the dragon seen dead and the run not won, the dragon task (the exit) goes ahead of E3's and E4's rows, and a hand-back with the dragon dead is never taken (a progress invariant: the exit's walk), noted when it fires.
- **The probe** (46226836243 on 3cc8fc5b, `why` at 39,120 to 39,160, a slice round (1, 63, -2)): the feet at (1.50, 63.00, -1.95 to -2.26), standing on the exit portal's bedrock rim, (1, 62, -2), by 39,160. The rim is a ring of bedrock at y 62 over a bedrock floor at y 61, with the fountain's pillar at (0, 62, 0). Its inside is air, and no end portal block is lit yet at 39,160, 220 ticks after the kill. No pillar of the bot's stands there, and the bedrock is one block over end stone, no tower. So "up a pillar" came from the recorded-pillars clause below (3 pillars standing elsewhere), not from the bedrock read as a column.
- **A candidate cause of earlier stalls, not fixed here:** `end.rs`'s "up a pillar" row (`let up = on_pillar(..) || on_spike(..) || !self.spikes.pillars.is_empty()`) is true whenever any pillar of E4's record still stands, wherever the feet are, before the kill too. Its `end_spikes` then holds the bot on the crystals' rows. Lane 0 had 3 pillars standing.
- **The fix (issue-80-exit, from main b310d7d3):** with the dragon dead and the run not won, `end_task` begins the fight first (its `Want::Exit`), ahead of every row of the End's, noted "exit: the dragon dead, the exit first". The fight never hands back on its clock then, noted "dragon fight kept past its clock: the dragon dead". A stage `dragon_dead` (between `crystals` and `win`) counts the kill in k/n.
  - Tests: `with_the_dragon_dead_the_exit_comes_before_a_pillar_standing`, `the_fight_never_hands_back_on_its_clock_with_the_dragon_dead`, and the stage order in `the_end_stages_sit_in_order`.

## Candidate wall: E4's dig-down on a 1-wide pillar top has no cell out of a breath cloud (not fixed here)
- Race 46221346167 lane 0 (rs-l00-b00, 5002a7bd, crystals_1 l0 snapshot, cap 72,000), ticks 1,580 to 1,620:
  - It pillared up to (42, 82, 3) beside spike [42, 0], struck crystal 43 at 1,500, then "spikes: down by the dig, calm" and dug at (42, 81, 3).
  - 1,580: "hold ended by a breath at (42, 81, 3)", a fireball's cloud on the pillar top.
  - 1,600 to 1,620: "in the breath, no way out" ×5, two hits of 6.0 (health 20 to 8). "charge: dig at [43, 80, 4] failed: Gone", off the edge; the clutch caught it at (43, 59, 5) ("poured late"), then "recover: health 8.0 under 10".
- No step-off fired (0 "clutch down from", 0 "step-off refused"), and neither `lands_wide`, whom nor `press_out` played a part. The stand is 1 wide by design, so no cell is out of a cloud within 9.
- It won (dragon dead at 37,560), at the cost of 12 health and a recover. The time lost is not separable from the files.
- Not this PR's. A candidate for issue 20's pillar work: a dig-down that sees a fireball coming takes the clutch's drop instead of the next block.
