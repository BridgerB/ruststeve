fix: hold the last pickaxe only at 24 uses or fewer (270)

What: `reserve::LAST_PICK_KEEP = 24`. The "last pickaxe kept" hold from f795481f now applies only when the pickaxe has 24 uses or fewer left. Before, it held a fresh 101-use pickaxe and kept the bot from tunnelling in a fortress search. Test: `fortress_search.rs` `the_last_pickaxe_is_kept_from_a_search_tunnel` (a 101-use pickaxe tunnels).

Why: #270 regression from f795481f.

Proof: probe 48385104089 green. On #270's case (race-48258574611 snapshot-prewall-rs-l02-b13 lane-2, far-fortress, exact, 8x1, cap 15,600): main 48371961254 had 6/8 stuck at x~230 for 15,000 ticks; the fix 48385110929 had 0/8 stuck (longest no-progress 6,660), and the hold fires at 23 uses. #218's case (race-48222665856 snapshot-prewall-rs-l00-b03 lane-0): the fix (48385117083, cancelled after 1 lane) and main (48385183857) stop identically at the spawner (idle, health 4.58, ~14,000 ticks no progress). The hold never fires there because the pickaxe is gone before that snapshot, so there is no regression. CI on head 59d8454b: green (run 48412749687).

Unverified: #218's Nether hold is unit-tested, not race-proven (it needs an earlier snapshot). #218's actual wall, health that never heals at the spawner, is separate and not fixed here.
