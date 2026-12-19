The fortress search drops a travel target that was set in another dimension. Behind a switch, off (`config/route.toml [switch] travel_target_by_dimension = false`), so nothing changes for a bot on main.

Why: `travel.target` is one cell with no dimension. An overworld tunnel (the "spider for string" walk, among others) leaves its target behind, and the fortress search in the Nether takes a held target before it looks for one of its own (code from Dec 3, 7ea701c6). The bot then walks the Nether toward an overworld cell. In the 9 PM sprint of Dec 18 (run 50441731016) 10 of 39 Nether bots searched for the fortress with a target carried over from the overworld and 1 of the 10 reached one; in the 1 PM sprint (run 50389769705) it was 2 of 37.

What changed:
- `config/route.toml [switch] travel_target_by_dimension` and `world::stage::ROUTE_TRAVEL_BY_DIMENSION`.
- `plan::tunnel::Travel.dimension`: the dimension the target was set in, written where the target is set.
- `plan::tunnel::target_held` (new, pure): a target holds when the switch is off, when it carries no dimension, or when its dimension is the one the bot stands in.
- The fortress search asks it before it takes a held target and writes the ledger note "travel target dropped: <cell>" with the dimension it was set in.
- `crates/plan/tests/travel.rs`: three tests (same dimension held, another dimension dropped, the switch ships off).

Evidence (switch on, on a copy branch; from spawn on the jungle seed, 14 bots, cap 96,000, until fortress):
- Run 50467358763: 9 bots reached the Nether. "travel target dropped" fired in 2 of them (rs-l00-b02 at tick 67,660 for (-167, 38, -174); rs-l00-b12 at 41,140 for (165, -51, -179), both set in the overworld) and both went on to the fortress.
- No bot of the 9 searched with a carried-over target (the sprints: 10 of 39 and 2 of 37).
- nether > fortress 5 of 9 inside the cap; two more were still searching at the cap. The same lane in the two sprints was 8 of 9 and 1 of 8.
- Probe 50466840163 (clippy on plan, the travel tests) green. CI: run 50479207735 green on 1de06759.

Unverified:
- One lane, one world, 2 firings: it shows the path fires and does no harm, not a rate. The stage count is inside the noise of 9 bots.
- No paired off arm was run for this change; the cause is counted from the two sprints' batches.
- Targets set in the Nether and carried to the overworld are dropped by the same rule only in the fortress search; no other reader of `travel.target` asks it.
- No brain note is updated in this PR.
