# feat(config): the portal gate ON, food and armour rows read

Branch `issue-portal-gate-on`, head 433da1eb, into `main` (611582ca is its ancestor). The director's call of Dec 22, 12:30 AM: the gate ships ON with both rows read.

## What changed

- `config/route.toml` `portal_gate = true` and `config/portal_gate.toml` armour `read = true`: the raced behaviour of the pair's ON arm (d71cc4f8 = the armour row of d7eaa956 and the night wait of c7cbba07, with the switches on).
- The armour row itself (d7eaa956, dc33a580, c7cbba07, 0eaf333b; raced, not yet in main): `portal_gate::row_step` runs the row on its own from the lean gate on, where the kit's iron is mined, by the goal row `gate-armour` (`config/goals.toml`: helmet, chestplate, leggings, boots; 24 raw iron and 4 coal wanted), under a clock of 12,000 ticks; notes "portal gate: armour begun", "armour met", "armour over". The food row waits a night only where the day can bring an animal.
- Two food-row fixes written after the pair and NOT raced (unit-tested only):
  - 5fd8576b: the night is waited under the open sky at any height, or under cover from `night_min_y` (55) up (`portal_gate::waits_night`). As raced, any cover at dusk ended the row at once: pair race 50958237018's rs-l02-b00 stood under cover at y 58 and its row ended at 0 ticks with 5 of 32 pieces.
  - 8839952c: while the gate runs, a hunt does not cut a smelt of food (`portal_gate::hunt_cuts_cook`; note "portal gate: the cook kept from a hunt"). Pair race 50962490503's rs-l03-b00 held 32 raw porkchops at food 14 and each cook was cut within 20 ticks, the row over with 0 cooked.
- The tests that pinned the defaults now say on and read (`the_switch_is_on_by_default_and_the_files_agree`, `the_compiled_rules_parse_food_first_and_armour_read`).
- `docs/problems/portal-gate.md`; brain `food-and-hunting`.
- Ten planner tests of other branches (`cast_first`, `food`, `remake`, `scoop_climb`) pin `portal_gate` off: they asserted what comes after the gate's rows.
- Four recorded cases move with the gate on (see "Cases" below): two now pass, two stop again and are marked `fails`.
- NOT in this PR: the cheaper armour row (`issue-armour-cheap`: stone pickaxes for the row's stone, the pieces the iron buys first, the pickaxe last, two furnaces). It goes on top after its own firing runs.

## Evidence

CI: ci.yml run 51002498761 on a43dcee7 was RED (ten planner tests that assumed the gate off, four cases moved); request 2285 on 433da1eb (the run id is in `ready.txt` once it is green).

The pair: food + armour ON (`issue-armour-row-on` d71cc4f8) against OFF (`issue-armour-row` 0eaf333b), stone_pickaxe snapshots of race-50796535952 lanes 3, 4, 5, 4 lone bots a world an arm, `until=rods_7`, cap 140000. Two sets of six races: mine (ON 50958237018, 50962490503, 50966082839; OFF 50959436446, 50964889066, 50969020375) and the director's (ON 50972300501, 50974960075, 50982490385; OFF 50972311543, 50979440128, 50985201661). The totals are the director's count of both sets:

| | food + armour ON | OFF |
|---|---|---|
| in the Nether | 15 of 22 | 11 of 24 |
| fortress | 12 | 5 |
| spawner | 5 | 2 |
| rods_7 | 1 (run 50982490385), and 5 rods once | 0 |

My set alone (12 an arm, one bot an arm lost to the harness): Nether 7 against 4, fortress 6 against 1, spawner 1 against 0, rods_7 0 against 0.

The bot with 7 rods (run 50982490385, rs-l02-b00, lane 5 world): helmet, chestplate and leggings (the armour row over on its clock with 3 of 4), 33 cooked pieces and two shields on entry at tick 64,080, the fortress at 70,820, the spawner at 101,980, rods 1 to 7 from 102,800 to 111,920; 80 fireballs blocked by the shield, 10 that hit, lowest health 3.9, one shield lost.

What the pair says about each row:

- Food: the lane 3 world's three ON entrants (run 50958237018) held 30, 5 and 32 cooked pieces; the 5 is the dusk ending fixed by 5fd8576b. The one OFF entrant there held 4.
- Armour, as raced, is weak: in my set the row began in 11 bots and ended on its clock in all 11 (1 piece in 6, 2 in 5; 12,001 to 15,259 ticks). Its cost is the search for ore (a strip at y 11 to 13, 6,000 to 7,400 ticks a row), and the kit's iron pickaxe breaks in the search in both arms.

A from-spawn pair is running (84 bots an arm, six worlds; ON 50995403111 on d71cc4f8, OFF 50997092809 on main 611582ca) and lands about 5 AM Denver time: not in this body.

## Cases: two regressions this PR ships with

With the gate on, CI's recorded cases moved (run 51002498761):

- Now pass, flipped to `passes`: `186-escape-noprogress`, `168-arrow-three`.
- STOP AGAIN, marked `fails` with the ledger's lines in each case.toml, not fixed here:
  - `168-arrow-jungle`: died at 34,400. In cover at health 2.0 with a skeleton 7.1 blocks off, the stocking hunt ("hunt Chicken (food 15 and nothing edible held)") took the bot out of cover twice. With the gate on the stocking hunt runs to 32 pieces at any food level and has no health floor. The fix is small (no stocking hunt at or under `danger_health`) and is not in this PR because the director asked for the raced behaviour plus two fixes only.
  - `173-surface-explore`: no progress for 4,800 ticks under rock at (135, 38, 312), "no water to scoop" with every way up refused. The gate's rows took the bot another way from the case's start into that pocket; I have not read why the climb fails there.

## Unverified

- The two food-row fixes in a race: their notes ("food waits the night" with the feet height under cover, "the cook kept from a hunt") are counted only on the side branch's firing runs, which stop at the Nether, not in a pair.
- The head 433da1eb itself has not raced: the raced ON head is d71cc4f8, which lacks the two fixes.
- From spawn: the pair above starts at stone_pickaxe snapshots of three worlds.
- No planner-level test of the gate's branches; the pure steps and the rules are unit-tested.
