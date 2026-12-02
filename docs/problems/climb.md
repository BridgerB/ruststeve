# Climbing (issue 72)

## Needs
- The bot goes up and down by ladders and vines it finds, instead of pillaring up (blocks and pickaxe uses) or digging down (a stand in the open). Later (72b): it places ladders for a planned climb and uses scaffolding as a tower it can descend.

## Risks
- A wrong ladder shape: the server checks a move against its own collision ("moved wrongly"). A ladder is a 3/16 slab against its wall; the old model took it for a full cube (the generated collision table's `Partial { top: 1.0 }`), so no route or body could enter a ladder's cell.
- A climb with no hold: let go on a ladder, a body slides at 0.15 a tick; with sneak it holds.

## Done (in world terms)
- Parity rows: up a 10-high ladder, down it, hold on it by sneaking, a vine climb (72a); a scaffolding tower up and down (72b).
- Unit tests: a route through a ladder shaft (72a); a planned climb places ladders when it holds them (72b).
- In the iron-kit race the bot leaves caves by an existing ladder or vine when one is seen: climbs counted in the ledger above zero, and cave escapes cost fewer blocks than on the previous commit.

## Measured (probes 46823358099 and 46899754293, `javap -c -p -constants` of the 26.1.2 client jar)
Every number is in `config/climb.toml` with its class and method.
- Climbable is `BlockTags.CLIMBABLE` at the feet's cell: ladder, vine, scaffolding, weeping, twisting and cave vines and their plants (`LivingEntity.onClimbable`).
- On one, before the move: the horizontal velocity clamped to ±0.15, the fall to 0.15; sneaking (not in scaffolding) holds: a fall becomes 0 (`handleOnClimbable`). After the move: pressing into something or jumping sets vy to 0.2 (in water only pressing).
- A ladder's box is the 3/16 against its wall, by `facing` (`LadderBlock`).
- Scaffolding collides as a full top only from above and not sneaking (`ScaffoldingBlock.getCollisionShape`): 72b.

## What changed (72a)
- `physics`: `Solid` is a trait with `boxes_at` (a closure still gives its one box); `Shaped` gives a ladder's thin box by facing from the surface oracle; `Surface.climb` (`Climb::Ladder(Facing)`, `Vine`, `Scaffolding`); the climb's clamp, hold and 0.2 lift in `step_fed`; a climb resets the fall. The sim's collision check uses the same ladder boxes.
- `path`: a ladder's cell is clear; with the walker's cells a climbable cell with the head clear is a node (`hangable`), `MoveKind::Climb` goes one cell up or down, and a drop may land on one.
- `walk`: up a climb waypoint, jump held; down, no key. Notes: "walk: route climbs" (cells per route), "walk: climb" (once a walk).
- Parity rows `p05-ladder-up`, `p05-ladder-down`, `p05-ladder-hold`, `p05-vine-up`.
