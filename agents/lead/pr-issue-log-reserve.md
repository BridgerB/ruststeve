feat: keep the cast's logs from the spare sticks

Part of #535

## What changed

A kept log reserve. Until the race is readied, no spare runs a craft from logs while the logs held are at or under `[survival] spare_log_reserve` (4, in `config/goals.toml`; 0 turns it off); a need still takes them. The first stocking gathers the reserve on top of `stock_logs`, 16 in all, so the wood for sticks is what it was. The rule is a pure function, `make::spare_keeps_logs`, asked in `Planner::keep`. A ledger note, once a bot, the first time the reserve changes the planner's choice: "log reserve: logs kept from the spares".

## Why

The goal rows keep a spare of 24 sticks, and a spare whose producer is a craft is always worth it, so every log of the first stocking was planks and then sticks before the kit was whole. The cast's check counts logs, found none, and the bot, by then under rock, climbed out for four logs it had gathered and crafted away. In the gate-off race 51138046838, 60 of 64 kit holders did (median 0 logs and 21 sticks held at the kit). `docs/problems/lean-gate.md` wall 8 has the count, and wall 7 the earlier try that waived the trip instead and was not proven.

## Evidence

From spawn, six worlds (badlands, cold, jungle and three fresh), 14 bots a world, until the Nether, cap 100,000. Main b2b0f1eb (race 51187710987, the portal gate off) against this branch at 32a71d53 (race 51204588125).

| arm | kit holders | Nether | kit to Nether: quartile, median, third quartile | "logs before the descent" (bots) | stairs up toward a log after the kit (bots / starts) | climb out for wood (bots) |
|---|---|---|---|---|---|---|
| main | 67 | 39 of 84 | 22,280; 33,600; 42,720 | 63 | 40 / 303 | 7 |
| reserve | 65 | 48 of 84 | 16,840; 22,720; 34,880 | 12 | 10 / 67 | 2 |

The bar was 6 more of 84 in the Nether and the kit to Nether median down: 9 more, and 10,880 ticks down. Nether by world: main 2, 8, 6, 8, 7, 8; reserve 2, 7, 11, 11, 7, 10. The reserve's note is in 14 bots.

- Full CI on the head 988dded8: run 51223473039, success. The head is the raced 32a71d53 plus the judged text in the problem file and the brain note; CI on 32a71d53 was run 51205311884, success.
- Unit test: `crates/plan/tests/wear.rs` `a_spare_does_not_craft_the_reserves_logs_away`.

## Not verified

- One pair. The opening (to the stone pickaxe) was not checked apart from the kit counts above (65 against 67 kit holders; the kit's median tick 26,900 against 30,300).
- 12 bots still went up for logs after spending the reserve on a need; 8 of them entered.
