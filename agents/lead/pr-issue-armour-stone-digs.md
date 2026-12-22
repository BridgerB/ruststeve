feat(plan): the gate's armour row cuts stone with another pickaxe

Part of #535

## What changed

While the portal gate's armour row runs, its stairs keep the iron pickaxe out of their cuts when another tool held gets the block's drops (`portal_gate::dig_spare`, `dig::sparing_tool`, `Stairs.spare`); with only the iron pickaxe held, or a block only it mines, the dig's own choice stands. Behind `config/portal_gate.toml` armour `stone_digs = true`. The first such cut writes "portal gate: armour stone by other pickaxes", once a bot. This is the one rule kept from the side branch issue-armour-cheap; its other rules (the pieces the iron buys first, the craft grace, the provides list, ore first) are not ported and that branch stays unmerged.

## Why

The row's search for ore is tens of stairs tasks cut in stone with the fastest tool held, the iron pickaxe, and each one made again takes 3 of the row's ingots. In the three-arm race (director Dec 22 2:00 AM; stone_pickaxe snapshots of race-50796535952 lanes 3, 4 and 5, 12 lone bots an arm) the iron pickaxe broke inside the row in 4 bots of 11 on main a371bff8 (runs 51037357147, 51057100390, 51057494373), in 5 of 12 with the clock at 24,000 (runs 51017267567, 51020823148, 51029833364) and in 0 of 11 with this rule on (runs 51020807883, 51029420713, 51035807584).

## Evidence

- Probe run 51088250331 on 52485021 (before main with #540 was merged in; that merge touched only the config and a brain note): clippy on plan and world and the plan tests, with `the_armour_rows_stone_is_cut_with_another_pickaxe` (the rule on, off, the row unread or not running; stone and iron ore take the stone pickaxe, obsidian and a lone iron pickaxe do not): success.
- Full CI on the head 53ee332f: run 51094642224, success.

## Not verified

- The arm with 0 breaks inside the row had the side branch's other rules on as well, so 0 of 11 is not this rule alone. No race has run it alone; the count of "portal gate: armour stone by other pickaxes" beside the iron pickaxe's breaks inside the row in the next race that has it is the evidence.
- It has not been raced with the 24,000 clock (#540): a longer row cuts more stone, and the stone pickaxe it spends is not counted.
