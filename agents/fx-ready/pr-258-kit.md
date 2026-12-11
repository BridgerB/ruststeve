fix: only a begun, non-climbing task counts against the Nether kit's bound (258)

What: `nether_task` counted a kit task every tick the planner was asked with the kit row on, against `KIT_TASKS` = 16, and gave the kit up past it. Now a task counts only when one is begun (an Idle choice does not), it is not a Stairs task (the kit's wood is a climb, which has its own end), and it did not begin higher than any before it (`Plan.kit_top`). Ledger notes "nether kit: a rise, not counted" and "nether kit: a stairs task, not counted". Also an idle bot now says why every 1,200 ticks ("idle: nothing chosen ..." naming the aim, the task chosen before the reserve gate, the climb flag, the reserve retry, the kit state and the pickaxe uses; "idle: waiting for retry"). New Plan fields have serde defaults so old snapshots load.

Why: on #258's prewall case (race-48256229448 snapshot-prewall-rs-l03-b03 lane-3, mountain-portal, exact) the bot is at y36 with a wooden pickaxe (38 uses), no wood, and a log 34 blocks up. The climb is stairs of about 6 steps a task, and the kit row counted each task and, at dusk, each idle tick (the choice is Idle after dark), so the kit was given up mid-climb and the planner then had nothing to choose: Idle to the cap. Fresh-planner replans did not idle (kit not yet given up), which is why the cause needed the idle notes.

Proof, same case, 8 bots an arm:
- main 48513671662: 8/8 idle at the cap at y36, 0 progress past the stop.
- rise-only 48537667012 (cap 15,600): 0/8 idle, bots climbed to y49-60.
- rise-only 48554212587 and stairs-not-counted 48571004143 (cap 31,200): 8/8 idle again at y53-60 (the pickaxe broke; at dusk 16 idle ticks gave the kit up: "8 counted" at 107,220, "given up" at 107,240).
- this head's logic 48584759506 (31d549f2, cap 31,200): 0/8 idle, 8/8 out of the rock on the surface at y69-72; "a rise, not counted" fired ~100 times; 8/8 end at the cap in "dig the table: take the table along".
- CI 48711833864 green on 7553b63d (31d549f2 plus main, the unit test and the brain note).

Unit test: `crates/plan/tests/kit_count.rs` (`plan::kit_count`: idle, rise, stairs, counted); notes: `docs/problems/nether-idle.md`, `brain/ruststeve/design/planner.md`.

Unverified: one world and one case; no bot reaches the Nether in 31,200 ticks (other walls follow); the kit is still given up once per bot after the climb; the craft-side stick reserve for the pickaxe (the director's 2:43 AM note) is not in this PR. So this is Part of #258.
