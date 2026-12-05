# Issue 80: carved pumpkin, and endermen angry at whom

**Status: open.** Lead lead-80. Branch `issue-80-pumpkin` (from `stack` 201dfcfe). Plan: https://github.com/BridgerB/ruststeve/issues/80#issuecomment-7241447566. Gaze rules: [`end-gaze.md`](end-gaze.md).

## Needs
No enderman angered by the bot's look on the stronghold and End legs, and no water poured or cover taken against an enderman that is not after the bot, with no rise in End deaths and the win rate no lower than on 9e1cfa0.

## Done (world terms)
- A parity row: a bot wearing a carved pumpkin looks an enderman in the eye and it stays neutral, on the real server and in the model.
- A real bot from `armed` finds a pumpkin (seen with an exposed face), carves it with shears and wears it from the way down through the End.
- From several crystals snapshots (wall 3 of `lava-portal.md`: lanes of one snapshot are correlated), pours and covers against endermen near zero where the enderman is not the bot's, End deaths and win rate no worse than 9e1cfa0's pooled crystals races, with the spread per snapshot.

## Risks
- A pumpkin patch is rare (to be measured: `patch_pumpkin` rarity); the kit may find none in its clock.
- The `armed` pack holds 7 raw iron (sword 2, boots 4): the shears' 2 ingots come ahead of the boots, a data choice.
- The pumpkin takes the helmet's head slot (armour 2).
- Skipping cover from an enderman judged not the bot's could cost a life if the judgement is wrong.

## Wall 1: in the End, the dragon angers the endermen, not the bot's look
- Race 46108868213 (9e1cfa0, 15 lanes from the crystals frontier, race 46101740935 lane 1, typecraft): win 6/15; "end: water poured at" 238 times in 14 runs, "end: covered from an angry" 142 in 13, "end: the hold from enderman" 60 in 13; `gaze near 0 (stares 0)` on 14 lanes (one near miss on lane 11).
- Every one of the 546 first "enderman#N angry at" lines (41 more are the same enderman again) in the 15 ledgers comes with "enderman#N hit: health" in the same tick or within 40 ticks, none without. They are hit 30 to 50 blocks from the bot, two at once, 5 then 3 (lane 0, ticks 2100 to 2120: endermen 197 and 198 at 50 blocks, 40 to 35 to 32): the dragon's breath or its wings, not the bot.
- So a pumpkin cannot drop these pours: it covers only the stare, and the End has none by discipline already.
- Cause, measured (probes 46160185304, 46160754145; `brain/game/mc-pumpkin.md`): `EnderMan`'s target goals are the stare (`EndermanLookForPlayerGoal`), `HurtByTargetGoal` (no alert), endermites and the anger reset. Any hurt whose entity is a living one makes the hurter the target, and all the dragon's damage is the dragon's: the wings' knock-back 5 (not while it sits), head and neck 10, the breath cloud 6 a dose every 20 ticks. `EnderMan.setTarget` raises `DATA_CREEPY` (17) for any target, so the bot's "angry" means "has a target", never whom. An enderman on the dragon turns on the bot only by a stare or a new hurt from the bot; the target drops once the dragon is unseen 60 ticks or beyond 64. The 3 of "5 then 3" is not explained (a re-hit inside the 10-tick immunity deals only the excess; unverified).

- Fix (`plan::endermen::whose`, the director's choice): an angry enderman is the bot's only when the bot struck it, it hit the bot, its stared-at flag was seen, the pearl hunt provoked it, or no hurt was seen (in doubt, the bot's); one whose latest hurt was the dragon's is "on the dragon", and the water, hold, cover, single and dragon-first rows skip it with a note ("enderman on the dragon: pour|hold|cover skipped"). At or under the danger health every angry enderman within 16 is the bot's ("enderman N treated as at the bot: health H at or under danger"). Judging by its moves (`[end_kit] whom_behaviour`) is off: on, it called 678 of the 782 the bot's, since the dragon perches where the bot fights.
- Replays (`replay --bin whom`, probes 46168008619 and 46170213774) of the 22 baseline lanes and race 46063334187 lane 7 (wall 46): no enderman ever hit the bot in the baseline; with `whom_behaviour` off 26 of the 782 are ever the bot's; wall 46's 7 hits were all held at the bot before they landed, by the strike (809 twice), the stare (856 twice, 780 once) and the danger guard (856 twice), none on the dragon.

## Wall 2: a pumpkin is about 100 blocks off in the one world measured
- `patch_pumpkin`: one chunk in 300, 96 tries within 7 across and 3 up, only air over grass, plain pumpkins (jar, 80-measure).
- `replay --bin seen` over all 16 lanes of the five bow-line races (one `armed` snapshot, typecraft): a 16-pumpkin patch at x 1671 to 1680, z -13 to -20, seen exposed at tick 220, 101 to 108 blocks from the start; a second 241 to 250 off, seen only by lanes that wandered east. None within 96. Other worlds will vary a lot; the kit's radius is 150 (`[end_kit] pumpkin_radius`) and it gives up cleanly.

## Wall 3: from `armed`, one iron short of the shears
- Race 46164460791 (1cfc4e99, 2 lanes from `armed`, race 45882199358 lane 0, typecraft, cap 30,000): both lanes ran the kit's pumpkin phase after the bow's clock ran out ("bow over, pumpkin next (gave up: 18050 ticks of 18000"), saw the patch at (1680, 64, -21) 68 and 102 blocks off, and gave it up at once: "pumpkin given up: 1 iron held, the shears want 2". The `armed` pack already holds the iron boots, 1 ingot and no raw iron, so `[end_kit] shears_first` acts too late for any race from `armed`.
- Both reached `end` (24,620 and 24,760) and died by the dragon's breath on the way to the island at about 27,140 (lane 0 "charge: no dodge from", lane 1 "recover: health 9.0 under 10"), with no enderman hit on either; not this issue's code as far as the ledgers show (hypothesis).
- In the recordings (`replay --bin seen --kinds iron_ore,deepslate_iron_ore`, probe 46169966124) one exposed ore lay in the mine search's reach of the armed spawn, (1616, 64, -117), 21 off.
- Fix: the end-kit row may mine the shears' iron, only an ore already in the existing mine search's reach (`Plan::mine`, `exposed_near`; no new scan), `[end_kit] shears_mine_tries` = 2; with no iron held or in reach the pumpkin is given up at once, before any step of the shears' chain ("pumpkin given up: no iron ore in reach for the shears"). Before `armed`, `shears_first` makes the shears ahead of the boots (with 7 raw iron the boots go unmade).
- Risk: `mine-iron` (config/goals.toml) keeps a spare stone pickaxe and 24 sticks beside the row's three pickaxes, so an armed pack (3 pickaxes, 18 sticks) crafts sticks and a wooden then a stone pickaxe before the mine (unit tests, probes 46185274416, 46185778771); its cost is unmeasured in a race.
- Race 46221362912 (5002a7bd, the armed pair, cap 72,000): the mine found no ore in reach for either bot ("pumpkin given up: no iron ore in reach for the shears (1 iron held)" at 1,080 and 960), and later "1 iron held, the shears want 2". Neither wore a pumpkin or reached the End.
- Main's option 1 (2026-11-28): no shears detour unless 2 iron are held already. In the Row phase, with fewer, the pumpkin is given up at once, "pumpkin given up: N iron held, no shears detour (2 wanted)". The ore mine stays only for a pack that already holds 2. Pumpkin wear stays unraced: #80 stays open until a pumpkin pair runs from a real snapshot holding 2 iron or shears.

## Wall 4: `pumpkin = false` left a worn pumpkin on
- PR #125's off arms (races 46991116248, 47002688908, from the wearer's island snapshot) ran with the pumpkin on the head: `Plan::pumpkin_head` returned at once when the switch was off, so a pumpkin already worn in the snapshot stayed worn, and `dragon_helmet` takes it off only in `Task::Dragon` (it never ran). No off arm from a wearer's snapshot was ever undisguised.
- Fix (issue 80c, 1d210224): with `[end_kit] pumpkin = false`, a worn pumpkin is shift-clicked off the head on `equip`'s clock, noted "pumpkin off: the switch is off", and the helmet goes on next (`unworn_armour_kept` with `helmet_off` false). Test `the_switch_off_takes_a_worn_pumpkin_off`.
- That fix still ran only inside `equip`, which in the End runs only through `nether_task`; the End's own steps (`spikes_step`, `end_step`, ...) return before it. Race 47459206963 (off arm, crystals_5 of race-46977586034) wrote no armour or drop note in 40,000 ticks and kept the pumpkin on; race 47451106158's off lane took it off at tick 100 but put the helmet on only at 4,160. Fix 13f6a537: `Plan::pumpkin_switch_off` runs from `Plan::step` every tick (and from `equip`), the pumpkin off and then the iron helmet on ("helmet on: the switch is off"), only for a bot holding a carved pumpkin with the switch off. Off lanes raced before 13f6a537 count only where their ledger shows "pumpkin off: the switch is off".
