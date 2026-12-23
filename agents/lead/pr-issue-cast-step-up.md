fix(plan): a cast digs its way up to a pour's stand one block over its feet

Part of #535

## What changed

A cast walking to a stand that lies one block over its feet now cuts the way up: `station::step_up_block` (pure, over the seen blocks, the feet, the stand and the cast's kept cells) names the first block of the step (the cell over the head, then the stand's column), and `Cast::way_block` digs it when it is in reach. Before, the approach dug only the first block of a straight way at the feet's own height, so a bot back from a lava scoop one or two under the room's floor walked at the wall until the op failed. The cast's end notes count the digs: "step ups N" in "portal lit" and in every failed-cast line. Unit tests on a hand-built site: `crates/plan/tests/cast_step_up.rs` (the cut order, other rises refused, a kept cell bars the way). `docs/problems/lean-gate.md` wall 11 and the brain note `portal-cast.md` carry the read.

## Why

Over three from-spawn arms (252 casts begun) the largest row of failed casts was a lava pour whose stand no walk reached: 20 of 52 failures in 11 bots, a median 56 ops into the cast, 15 of the 20 right after a lava refill. One read by place (race 51293060261, rs-l02-b13): the stand at (189, -53, -85), the feet at (188, -54, -87) for 600 ticks with a full lava bucket, four walks ending NoProgress.

## Evidence

From spawn on six worlds, 84 bots, until the Nether, cap 100,000 (race 51319114381, code e57ca70e):

- The path fired in 3 casts (step ups 3, 3, 1). Two lit their portal (rs-l01-b05, rs-l05-b10); the third (rs-l05-b09) went on 86 ops and ended "cast out of lava", with no lava found again before the cap.
- A lava pour with a stand no walk reaches: 1 of 71 casts begun, against 20 of 252.
- All failed casts: 6 of 71 (8%), against 96 of 535 (18%) over six arms of the same worlds without it (51187710987, 51314109941, 51204588125, 51278289723, 51269463081, 51293060261). Three of the 6 are a resumed cast reading its own lava (not this change's; read on the branch issue-cast-own-lava, not merged).

Probe 51314138616 green on e57ca70e (clippy, plan tests, brain-check). CI 51354941847 green on 0958c674 (the branch with main e713ecda merged in).

## What is not shown

Bots in the Nether: 33 of 64 kit holders in this arm, the lowest of seven arms on these worlds (38 to 48). The shortfall is before any cast begins: 19 kit holders never began one (6 to 16 in the other arms), 7 of them ended within 7,000 ticks of the kit, and this code acts only inside a cast's approach. Of the 45 bots that cast, 33 entered (73%; the other arms 76% to 87%). One arm of 84 does not tell a difference under about 10 bots; a second arm a side would.
