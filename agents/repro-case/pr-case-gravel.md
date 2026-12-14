# feat(sim): falling blocks, in_wall, item push and ice to water

Part of #167. The sim gains the falling-block mechanics that buried #167's b13 under gravel, plus the item physics around them. Cases record drop velocities. 186-escape-noprogress is re-cut with them. A new case status, `diverges`, holds 342-stairs-lane7.

What changed in the sim (`crates/sim`):
- **Falling blocks** (`falling.rs`, `FallingBlock`): when the cell under a gravity block (gravel, sand, concrete powder, ...) comes free, the block falls 2 ticks later as an entity (gravity 0.04, drag 0.98). It lands as a block, or drops as an item where it can't. `set_and_update` schedules the falls.
- **in_wall** (`life.rs`): eyes inside a suffocating block take 1.0 damage a tick (`LivingEntity.baseTick`).
- **Item push** (`ItemEntity.tick`, `Entity.moveTowardsClosestSpace`): a drop whose box (shrunk 1e-7) overlaps a full cube the model holds is pushed toward the nearest open side. The speed comes from the item's own random. A velocity change over 0.1 sends `set_entity_motion` with the position sync.
- **Item moves** (`Entity.move`): a rising drop stops at the underside of the block above. A falling drop lands on the highest block under any part of its 0.25 footprint. Without these, stair drops rose into the rock (probe 913: 3,393 pushes in lane7) or fell into the step beside them (probe 925).
- **Ice** (`IceBlock.playerDestroy`, javap probe 49138351813): ice broken without silk touch becomes a water source when the block under it blocks motion or is a liquid, except in the Nether. Counted in `survival.ice_melted`.
- Unit tests for each: gravel landing on a drop, a drop under a ceiling, a drop over a step's edge, ice over ground and over air, in_wall damage.

Cases:
- **Drop velocities:** the cutter keeps the spawn packet's velocity for drops of blocks broken after the cut. A drop cut before that launches 0.2 up.
- **`186-escape-noprogress` re-cut** from rs-l04-b09 of race 48815558272 at 24,000 (director, Dec 13 11:50 AM), status `fails`.
  - The old cut stored no drop velocities. Its flint drop sat still in the dug cell, and on main the case passed only through that.
  - With the drop thrown as the server threw it (out south and down, as the real one went), the bot digs stairs into water at (-166, 37, -477).
  - It stops at 50,500 for no progress in escape-water. The real bot stopped at 50,580.
- **New status `diverges`:** the sim leaves the bot's path before the stop, for a parity gap named in the case's comment. The runner prints the result and asserts nothing, and the case doesn't count toward k of n.
- **`342-stairs-lane7` is `diverges`** (director, Dec 13 5:20 PM). Under this model it dies at 24,280 in a skeleton fight at 1–4 health. The real bot did not die: it stopped for no progress in stairs at 32,980.
  - It also dies with the item push off (24,280, probe 925) and with the ceiling clip off (24,360, probe 957). It does not die on main.
  - The ledgers go wrong from 15,720 in the flint hunt: gravel refills the dug cells and "redig Gravel" ends Uncollected. The first divergence is still to be found; that is my next item.

Brain: `server-model` (falling blocks, in_wall, item push, landing and ceiling, impulse sends, ice) and `incident-to-regression` (`diverges`, drop velocities).

Evidence: probe 964 (run 49184166710) on 46d72057, which is main fe95e3de plus this change.
- brain-check: 0 broken, 0 unresolved, 0 orphans. Sim tests: 16 suites ok. Workspace clippy `-D warnings`: ok.
- All 24 cases in the repo end as their files say. The new 167-descent-climb from main passes at 66,000.
- 168-arrow-jungle passes at 39,520 and 343-idle-boxed-falling passes at 52,680. Earlier versions of the model broke both, and this one fixes them.
- 186-escape-noprogress stops at 50,500, matching its bot.

CI: run 49191092474 (request 969) on 46d72057: green.

Re-judged on the model, each a cut not in the repo (`fails` asserted only in the probe):
- **#167 b13** (167-cap-rs-l05-b13, race 49023496239): stops at 71,960 for no progress, idle. The bot hit the cap at 72,000 in stairs. Not exact: 0 of 1.
- **#167 b00**: stops at 72,000 at the stage-by tick, in stairs, as its bot did.
- **#405 405-drown-escape** (rs-l00-b00 of 49109580408): passes at 35,720. The real bot drowned at 29,720. The two part on the route, before any ice: the sim digs up column -24, the real bot column -25.
- **#405 405-drown-nether** (rs-l04-b02 of 49084961329): passes at 37,820. 0 of 2 for #405.
- **#187 187-idle-gear** (rs-l00-b08 of 49109580408): passes at 71,560. The real bot was boxed in under gravel at (288,56,-390) from 49,740 and idled; the model does not bury it there. 0 of 1.

k of n: 6 of 152, unchanged: #167, #168, #186 (now through two exact cases), #188, #218, #395. This PR does not add an exact case for a new issue.

Unverified: the item push's fidelity rests on unit tests, the 186 real track (dbgitems: the drop went south at about 0.166) and the case outcomes. The model is not yet in the parity table.
