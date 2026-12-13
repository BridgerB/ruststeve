# fix(plan): no walk onto a spawner deck more than two shooters see (#219)

Part of #219.

## What changed

- `defend::open_post_cells` (`crates/plan/src/defend.rs`) keeps only the deck cells that at most `POST_EYES` (2) shooters see, counted by `cover::eyes_on` (`crates/plan/src/cover.rs`). With no such cell the fight does not walk to its post and stays where it is, the blazes coming at it round its cover. Noted "fight post refused: N shooters or more see every cell of the deck of the spawner at …", counted in `Defend::post_refused`.
- Tests: `crates/plan/tests/post_eyes.rs` (two shooters still give a post; three give none; a shooter behind a wall is not counted).
- `docs/problems/fortress-search.md` wall 37 (the read, cause, fix, why the sim cannot judge it, the pair); `brain/ruststeve/design/combat-and-pacing.md` line.

## Why

#219's lead case (race 48972427419 lane 4 b12) rested out of sight of 8 shooters, healed to 17.2, and the fight walked it back onto the deck under the same 8: hit, alight, dead 460 ticks later. Main's spawn race 49041659963's blaze fire deaths stood on or by the deck with 4 to 6 shooters in sight, the shield raised against one.

## Evidence

Exact prewall snapshot of race 48481289227 lane 4 b13 (wreck-treasure; the same deck (-117, 63, 36) and the same back-to-the-post cycle), 8 lanes of 1 bot, cap 15,600:

| | before: main b363550c, run 49135586595 | after: 85e44c06, run 49094347707 |
|---|---|---|
| blaze deaths | 2/8 (on fire, fireball) | 0/8 |
| other deaths | 1 (skeleton arrow) | 1 (piglin, lane 2, after 7 rods, in the forest) |
| 7 rods or more | 1/8 | 2/8 |
| rods at the end (sum) | 40 | 45 |
| "fight post refused" | 0 (no such path) | 324 in 6 of 8 lanes |

The sim cannot judge this change: an exact case replays each recorded blow as the health it cost at its tick, whatever the bot does (`crates/bot/src/case.rs`).

## Unverified

- One world and one deck: a second world is the next check.
- The two arms built on different main commits (b363550c against 2726e27c); between them main changed defend for #168 (arrow sight past partial blocks), arrows not fireballs.
- 7 of 8 after bots ended at the cap hurt (health 1.3 to 7.2); off the deck the fight lasts longer (wall 10's risk).

CI: run 49139616546 (request 856) green on 1d6dca7c; merges clean with main 4f7e3f87.
READY (Dec 13 10:31 AM Denver): issue-219-post-eyes 1d6dca7c, CI 49139616546 green, merges clean with main 4f7e3f87. Part of #219.
