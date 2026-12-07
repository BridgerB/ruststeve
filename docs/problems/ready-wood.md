# The lava hunt goes down with no pickaxe makings (bot-failure #167)

The signature is "Bot stops at ready: the cap in stairs" (#167, 18 bots in the wide races 47626280828 and 47668462141). Its top reason, "no exposed None in sight, at its depth", is the lava hunt's last line in `Plan::cast_task`: with no site and no lava target, `mine(w, &[], Some(LAVA_DEPTH))` tunnels level at the lava sea's feet height (y -54). The `None` is the empty block list of that call, not a lost target kind. `docs/problems/pickaxe-reserve.md` (fx-stall, PR #184) is the same signature's ladder and table-carry side; this file is the hunt's.

## Needs
- The hunt never begins or goes on down its own stairs without the makings of further pickaxes, when wood is in sight.
- The makings count only what the bot can use at the sea: a table placed on the surface makes nothing 118 stairs down.
- Every wood step the hunt takes writes a ledger line, and the lines are counted.

## Risks
- A walk to a far log (up to 48 blocks on the plane) costs time on a bot that had enough. The gate opens only under three stone pickaxes' digs (393).
- A treeless place: no log in sight, the gate writes nothing and the hunt goes on as before.
- A log routed but not reachable to dig: the walk ends, the log is refused a while, at most 16 walks a run.

## Done (world terms)
From the issue's own snapshot (`race-47668462141/snapshot-gear-47668462141-race-47668462141-lane-2.tar.zst`, seed typecraft), the after arm's bots do not end in the stairs at the lava sea with no pickaxe, against the before arm on the same snapshot, 8 or more bots an arm, and "lava hunt: wood walk to" / "lava hunt: wood dug at" are counted in their ledgers.

## The last recorded failure (race 47668462141, main 584c3496, lane 2, seed typecraft)
- **rs-l02-b00** (cap at 288,000): its last stone pickaxe broke at 119,060 on the hunt's own stairs at y 23; from there to the cap (169,000 ticks) it held no pickaxe (`picks 0` in every senses row) and tunnelled deepslate at y -54 by hand, six cells in 4,260 ticks (355 ticks a cell), 70 legs west in a straight line. At 114,540 the spares row had said "spare pickaxes not makeable (1 of 4)": 9 sticks, 1 plank, no table. Its table was left on the surface at (-216, 64, -704) at 106,660, where the bed's "a lone bed carried for the night" dig was begun in place of the owed "dig the table" (noted twice, never begun).
- **rs-l02-b12** (no-progress at 267,800): no pickaxe from 140,540, 11 sticks held; its table was placed at (-150, 16, 93) for the portal row's bucket craft at 130,440 and never dug again.
- **rs-l02-b03** (cap at 288,000): no pickaxe from 87,240, a table held but its sticks spent to 1; it held a lava bucket and dug at the depth by hand to the cap.
- In the two wide races, 15 of the 57 bots stopped at gear held no pickaxe for their last 10,000 ticks or more (script `cases.ts` over the batches: `picks 0` to the end of the senses).
- **Cause (structural)**: the hunt's descent counts no pickaxe reserve. `spares_wanted` makes spares only from the pack ("a trip for wood is never made for a spare"), the tool reserve (`reserve.rs`) only when the makings are held, and the travel reserve (`travel_reserve_digs`) is read only by the needs planner's gather, which the race's cast path never asks. Nothing between them sends the bot for wood before 118 stairs down.
- **Not this file's (read, left)**: rs-l02-b07 held a pickaxe (76 uses) and ended no-progress shuttling in its own level tunnel at y -54 between x -313 and -290 for 24,000 ticks, each "cut 6 stairs" in 40 to 60 ticks over open cells.

### The fix (this branch)
- `crates/plan/src/hunt_wood.rs`: `hunt_dig_budget` (pickaxes' uses, and 131 a stone pickaxe the held wood and stone make, a table's 8 sticks' worth kept back when none is held) and `Plan::hunt_wood`: in the overworld with no site, under `HUNT_DIGS` (393), a log seen within 48 blocks on the plane is walked to and dug, more while one is near, up to a pickaxe over the mark; at most 16 walks a run. Called in `cast_task` before the hunt's target and stairs. Notes: "lava hunt: wood walk to", "lava hunt: wood dug at", "lava hunt: wood held", "lava hunt: no more wood near", "lava hunt: no walk to the wood at", "lava hunt: wood walks spent".
- Tests (`crates/plan/tests/hunt_wood.rs`): the budget keeps a table back; short of digs with a log in sight the planner walks to it before any stairs; with the digs held, or no log in sight, nothing changes.
