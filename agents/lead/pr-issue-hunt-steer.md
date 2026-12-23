docs: the lava search counted; two replay tools for counting it

Part of #535

## What changed

No behaviour change.

- `docs/problems/lean-gate.md` wall 9: the lava hunt's level tunnels counted on the from-spawn baseline (51 bots, 2,222 tunnels, a median 29 a bot), the fixes that had no room when counted (the iron pickaxe, lava seen on the way down, a steer toward mobs, side bores, a second iron pickaxe), and the one that was built and raced, the sounding cut, which lost and is not in this branch. Then the choice before the descent: surface lava lies within 96 blocks of 25 of 36 kits, a ray from the eye reached none of it before the kit, and memory held none, so the cast-site choice had nothing seen to choose.
- `replay --bin mobs`: the feet and every entity's place at intervals while the bot is deep.
- `replay --bin lavanear`: the lava nearest a bot at intervals, seen or not, with what a probing cut would meet (the highest lava under the feet's column, the nearest lava and the nearest open lake beside the line) and a floor for the lava's height; what memory knows of it, the nearest source the planner's seen test admits and by which source, the nearest a ray reaches, and the size of the world's waiting list of sources. It reads the recorded columns for counting; the planner reads none of it.

## Why

The time budget put the descent and lava search at 40% of the kit-to-Nether ticks. Each idea for it was counted before it was built, and the count is the record of why none of them is in main.

## Evidence

- The sounding cut, from spawn on six worlds, 84 bots an arm: Nether 27 against the baseline's 39 (races 51230949685 and 51187710987); 2,983 cuts in 56 bots led to a cast's landing twice. Built on 4dc8d92c, reverted in b042f41f.
- The counts: probes 51221263705 (mobs), 51224779317, 51242549526 and 51247849667 (lavanear, the search), 51253652781, 51261158499, 51266116524 and 51272827990 (lavanear, the choice before the descent) on the baseline's recordings.
- CI on the head d3d021a4: run 51281686703, green.

## Not verified

- The search's counts are over 18 tunnel searches of two of the baseline's six worlds; the choice's over 36 kit holders of three.
