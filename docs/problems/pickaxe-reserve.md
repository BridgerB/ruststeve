# The pickaxe reserve: the stairs cap (bot-failure #167, #169)

The signatures are "Bot stops at gear: the cap in stairs" (#169, 7 bots) and "Bot stops at ready: the cap in stairs" (#167, 16 bots), filed from the wide race 47626280828 (main d0f47a39, 8 seeds × 14 bots, from spawn, `goal=race`, cap 72,000). No snapshot before the wall was kept (a race before triage), so the judge is the issue's own reproduce command: the same seeds from spawn, before (this race) against after.

## Needs
- A bot never digs stone by hand while the wood for the next pickaxe went into something it could do without.
- Ladders (72b, `docs/problems/climb.md`) are still made, from wood beyond the pickaxes' share.
- Every time the reserve stops a ladder craft, the ledger says so.

## Risks
- Fewer ladders held: a route that would climb a wall of five takes a longer way, or digs. Ladders are used (736 laid in the race), so the reserve keeps sticks, it does not end ladders.
- The reserve is counted in sticks makeable from the pack (sticks, 2 a plank, 8 a log), the rule `ladders::sticks_makeable` already used.

## Done (world terms)
On the issue's seeds from spawn, the after arm's capped bots spend clearly fewer ticks with no pickaxe held and in stairs, no fewer bots reach each funnel stage, and the new notes "ladders: the pickaxe reserve kept" and "table carried before a leave" are counted.

## The last recorded failure (race 47626280828, main d0f47a39)
- **Where the capped bots' ticks went**: 35 capped bots (37 rows ended `Cap`, 35 with ledgers): stairs 1,028,020 ticks of their about 2.5 million. By the stairs' reason: iron search's plain stairs down 205,220; the lava hunt's own stairs down 146,120 (11 bots); stairs up toward a log 118,940 (22 bots); the strip 93,160; up toward the surface for the cast 68,260; up toward a bank 47,460.
- **Most of it was dug by hand**: the case files' onset row "no pickaxe" sums to 598,740 ticks over the 35 (24% of their time); 107 of the race's 112 bots had such a span. rs-l05-b10's lava hunt cut six stairs in 3,280 ticks a leg (`own stairs down, leg 4` to `leg 13`, ticks 40,800 to the cap), with nothing held from 39,640 on, and never asked for a pickaxe again (no pickaxe, reserve or stick note after 39,640).
- **Where the sticks went** (`item` lines of every ledger, script `nopick.ts` in the fx-stall agent's scripts): 31 spans of the race's bots began with the last pickaxe gone and lasted 2,000 ticks or more, 353,280 ticks in all; **27 of them, 348,140 ticks, came after 14 to 44 sticks had been crafted into ladders**, and 12 of the 14 that ran to the cap began with 0 or 1 sticks held. The race crafted 1,002 ladders (about 2,340 sticks) against 555 stone pickaxes (1,110 sticks).
- **Cause (structural)**: `ladders::due` kept 5 sticks (two pickaxes and a torch), but it was asked only when the row began (`Plan::ladders_wanted` returns true while `laddering` holds). The row makes six ladders, two crafts of 7 sticks, so a pack of 12 makeable began it and its second craft took the kept sticks too. Each time the ladders were laid, the row began again from what was left. Nothing kept the next pickaxe's wood.
- **A second cause, the table left placed**: rs-l06-b06, b06-b07 and b06-b11 lost the last pickaxe holding 7 to 25 sticks with no table and no planks to make one. The last table each bot put down was left where the next task went out: rs-l06-b06 placed it at (-140, 21, 221) at 27,640 for the portal row's bucket, then "stairs up toward the bank" (the scoop) began with it still there; rs-l01-b01 the same (the scoop); rs-l06-b07 "stairs up toward the surface … before the cast"; rs-l05-b00 and rs-l04-b07 the lava hunt's "own stairs down". `carry_table` ("dig the table … going out for something") is called before a mine, a gather and the rows' ends, but not before the scoop, the climb before the cast or the cast.
- **Not this file's (read, left)**: the lava hunt's own stairs boxed between water and no floor (rs-l00-b11, 91 `Boxed` in a row, relocations failing `NoPath`).

### The fix (this branch)
- `ladders::STICKS_KEPT` is 12 (six stone pickaxes: the race made about five a bot).
- `ladders::craft_fits` (a craft's 7 over the kept 12) is asked at every step of the row, in `Plan::decide`'s ladder end, not only by `due` at its start; the row ends with the note "ladders: the pickaxe reserve kept" and the table is carried as before.
- `Plan::carry_table_out`: `carry_table` before the scoop (`Act::Scoop`), the climb before the cast (`clean_flow`) and the cast (`cast_task` once the kit is made), noted "table carried before a leave" with which.
- Test: `a_table_in_reach_is_carried_before_a_leave_and_a_held_one_is_not_dug` (crates/plan/tests/iron_search.rs).
- Test: `the_ladder_row_keeps_the_sticks_of_the_next_pickaxes` (crates/plan/tests/climb.rs): 19 sticks begin the row, after one craft 12 are left and the next craft does not fit; a log in the pack lets it go on.

### The judge (race 47646224722 on e73d57f9 against 47626280828 on main d0f47a39)
Same seeds from spawn, 14 bots an arm a seed, `goal=race`, cap 72,000 (before: lanes 1, 3 and 6 of the wide race; after: lanes 0, 1, 2).

| seed | stairs cap before → after | ticks with no pickaxe | gear | stone pickaxe |
|---|---|---|---|---|
| far-stronghold | 5 → 1 | 109,500 → 80,640 | 7 → 7 | 14 → 14 |
| badlands | 2 → 1 | 178,260 → 353,420 | 1 → 1 | 7 → 8 |
| pale-garden | 5 → 5 | 162,860 → 101,280 | 6 → 8 | 13 → 13 |

- **Spans of 2,000 ticks or more with no pickaxe held** (`nopick.ts`, the three seeds): 15 spans, 178,640 ticks, 14 of them (177,000) after ladder crafts, before; 11 spans, 123,140 ticks, 8 of them (60,600) after ladders, after.
- **The new paths' notes** (the cases' "notes by kind"): "ladders: the pickaxe reserve kept" 6, "table carried before a leave" 22.
- **Badlands' ticks with no pickaxe rose, and not through the ladders** (traced bot by bot from the 28 ledgers, `nopicksink.ts`): the bots lived 539,540 ticks before and 713,680 after (five shut in at spawn ended `no-progress` near 24,000 before; this run's spawns were elsewhere, the server spreads them at random), and the share without a pickaxe went 54.4% → 61.1%. Split by span:
  - *Spawn to the first pickaxe*: 265,620 → 362,800. Its task ticks are `walk-to-log` 63,340 → 163,340, a seed short of trees. rs-l01-b07 alone is 72,000: it never held a log (89 walks `NoPath` to logs in view across sand and terracotta), and b10 and b11 never held a pickaxe either (47,880 and 39,380). None of the three made a ladder or fired a note of this change. The wood climb fired once, in b04, which had its pickaxe at 12,160.
  - *After a pickaxe was lost*: 27,920 → 73,500. The spans that followed ladder crafts went *down*, 26,280 → 23,260 (b02 5,700 and b12 17,560, both at 7 ladder sticks, both late in the run, and both after "ladders: the pickaxe reserve kept"). The rise is b06 (13,060) and b08 (37,180), who made no ladders. Each wore a wooden pickaxe out in stairs through badlands terracotta and rooted dirt, gained no cobblestone, and was left holding 2 sticks and 3 planks with no table: one plank short of a table. b08's carry of its table failed `Uncollected` at tick 32,820 (the drop rolled 1.5 blocks off and the dig's walk to it failed), and b06 never owned a table: it crafted at the table b08 had left at (-109, 63, 57). Neither fired a note of this change.
  - So the ladder rule is not starving badlands. The two walls left are badlands' own: a log in view with no route (the first pickaxe), and a wooden pickaxe worn out on terracotta with no table and a table's worth of planks short (the next one). Badlands deaths 4 → 7 (5 at stone_pickaxe, 1 at in_world, 1 at log) come with the longer runs.
- **Pale-garden's five stairs caps are other sinks**: two at the depth's tunnel at y -54 and -57 ("no exposed None in sight, at its depth"), two climbing "up under the open sky before the cast" (y 64 and 90), one in the lava hunt's own stairs at y 140 on birch leaves.

### Unverified
- The ladder reserve keeps sticks only at the craft: rs-l02-b00 and b02-b13 still put 32 and 42 sticks into ladders while logs counted 8 each, then spent the logs elsewhere and ran out. A reserve held against every wood spend (fuel, chests, shields) is the next step.
- The signatures still occur (7 stairs caps in 42), so neither #167 nor #169 closes on this.
