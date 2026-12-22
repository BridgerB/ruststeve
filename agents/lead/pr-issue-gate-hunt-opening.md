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
- The opening race on this branch (six worlds from spawn, 14 bots a world, until=stone_pickaxe, cap 30,000) against the director's ON (main 2426e94d, run 51047088585) and OFF (issue-food-gate 4e10ad25, run 51047476805): PENDING, the counts go here.
- Full CI on the head: see the READY line.

## Not verified

- The stages after the stone pickaxe with the dark hold on: a bot under the food row's count at dusk now waits for the day to hunt at the gate's reach, so the row may take longer; the gate's own row (after the kit) already hunted by day only. The three-arm armour race was begun before this change and does not carry it.
