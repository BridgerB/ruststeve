fix(plan): the gate's hunt waits for the stone pickaxe and the day

Part of #535

## What changed

- The portal gate's food row no longer asks for a hunt before the `stone_pickaxe` stage, nor at night or with dusk near at any stage. Its stock (32 cooked) and its reach (96 blocks, "any food animal seen") are held then; the opening's own stocking (the survival table's stock and radius) is as it was before #535.
- `portal_gate::hunt_hold(rules, health, danger, stage, dark)` is the pure condition, a closed `HuntHold` (hurt, opening, dark); `Plan::gate_hunt_hold` feeds it the stage reached and the server's day clock (dusk within `DUSK_MARGIN`, or night), and `Plan::provisioning` and `Plan::hunt_radius` read it.
- Config: the food row's `opening_no_stock = true` and `dark_no_stock = true` in `config/portal_gate.toml`, each a switch back to what #535 shipped.
- Ledger: "portal gate: food animal passed: <kind> <id> at <d>" once for each animal within the row's reach the hold passes, with the reason ("before the stone pickaxe", "night or dusk") and the pieces held.
- Unit test `the_gates_hunt_waits_for_the_stone_pickaxe_and_the_day`; the brain note.

## Why

From spawn on six worlds, 84 bots an arm, cap 288,000 (the director's pair): gate ON (run 50995403111) log 64, table 57, stone_pickaxe 54, iron_kit 28, nether 16; OFF (run 50997092809) 74, 68, 61, 47, 19. ON's endings before the log: skeleton arrows 5, creeper 4, spider 2; OFF: no mob death in its top causes. The hunt all along kept a bot with bare hands out on the surface into the night. Both pairs that proved the gate began at stone_pickaxe snapshots, so the opening was never raced with it on.

## Evidence

- Probe run 51048982772 on 303e985f: clippy on plan and world, and the plan tests: success.
- The opening race: six worlds from spawn (badlands, cold, jungle, fresh-157960576455802802, fresh-109093301386231565, fresh-796884029176682253), 14 bots a world, until=stone_pickaxe, cap 30,000, 84 bots an arm:

| of 84 | log | table | stone_pickaxe | median ticks to the log | mob deaths in the report's causes |
|---|---|---|---|---|---|
| gate ON, main 2426e94d (run 51047088585) | 71 | 68 | 47 | 2,780 | before the log: parched arrows 2, husk 1; before the stone pickaxe: skeleton arrows 3, creeper 2 |
| this branch 9e9c0520 (run 51052787920) | 76 | 67 | 63 | 660 | before the log: skeleton arrow 1; before the stone pickaxe: creeper 1, spider 1 |
| gate OFF, issue-food-gate 4e10ad25 (run 51047476805) | 79 | 69 | 61 | 460 | before the log: creeper 1, drowned 1; at the table: drowned 1 |

- The bar was stone_pickaxe within 3 of OFF's count: 63 against 61. All deaths in this branch's 84 cases: 5 (skeleton arrow, zombie, spider, drowned trident, creeper).
- The fix's own line: "portal gate: food animal passed (before the stone pickaxe ...)" 2,425 times, in 84 of 84 bots.
- Full CI on the head 9e9c0520: run 51055132828, success.

## Not verified

- The dark hold fired 0 times in the opening race: every bot stops at the stone pickaxe there, and before it the opening hold is the one named. "night or dusk" is covered by the unit test only.
- The three arms are three commits: this branch holds #537 (merged while it was written) and the ON arm does not, and the OFF arm is issue-food-gate 4e10ad25 with the gate off.
- The stages after the stone pickaxe with the dark hold on: a bot under the food row's count at dusk now waits for the day to hunt at the gate's reach, so the row may take longer; the gate's own row (after the kit) already hunted by day only. The three-arm armour race was begun before this change and does not carry it.
