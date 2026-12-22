fix(plan): the gate's stock asks for no hunt at danger health

Part of #535

## What changed

One rule in the portal gate's food row, behind its own switch (`config/portal_gate.toml` food row `hurt_no_stock = true`): at or under `danger_health` (config/goals.toml `[survival]`) the row's stock (32 cooked) and its reach (96 blocks) ask for no hunt. `portal_gate::stock_hunts(rules, health, danger)` is the pure test; `Plan::provisioning` then does not take the gate's want as the stock, and `Plan::hunt_radius` does not take the gate's reach. The survival table's own hunt (hungry, at its own radius) is as it was before the gate. The path writes "portal gate: no stocking hunt hurt" once a bot.

This is the first of the two regressions #535 stated when it switched the gate on.

## Evidence

- Case `168-arrow-jungle` with the gate on (CI run 51002498761 on #535's branch): in cover at health 2.0 with a skeleton 7.1 blocks off, at food 15, "hunt Chicken 2800 (food Some(15) and nothing edible held; cut idle)" took the bot out of cover at 34,338 and 34,380, each cut by "under fire" 2 ticks later; it died at 34,400. With the gate off the bot is not hungry at food 15 and stays in cover.
- With the rule the case passes: probe run 51014250083 on 8b79af3d (clippy on plan and world, the plan tests, `CASE=168-arrow-jungle`): success. The case is marked `passes` again.
- A first try that held back only the want (00b95659) did not pass the case (probe run 51008693440): the gate's reach alone still chose the chicken. Both are held back now.
- Unit test `the_gates_stock_asks_for_no_hunt_at_danger_health`.
- Full CI on the head: see the READY line.

## Not verified

- No race counts the note yet: the three-arm armour pair on main will show how often "portal gate: no stocking hunt hurt" fires and whether food at the Nether entry moves. The rule only takes hunts away at or under danger health, where the gate already takes no walk and no wait.
- The second regression of #535, case `173-surface-explore` (the armour row takes the bot underground before it holds water; the scoop climb boxes itself at y 38), is still marked `fails` and comes next as its own PR.
