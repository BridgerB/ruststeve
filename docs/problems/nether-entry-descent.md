# Nether entry, phase C: from the kit to the portal (fx-gear, Part of #312)

Walls 1 and 2 (a stair over a cave floor; stairs cut into cave water) were judged and dropped on issue-fx-gear-ledge and issue-fx-gear-wetcut (this file there). This branch is on issue-167-cast-first.

## Wall 3: a lit portal left for the nether kit's wood (on cast-first)

- Seen: cast-first's AFTER race 49079393471 (issue-167-cast-first 291b7108, the lean iron_kit typecraft lane-0 snapshot, exact, 8x1): 5 of 8 in the Nether. l0 and l3 lit portals at y -54 (39,120 at (68, -54, -136); 41,680 at (53, -54, -158)) and never went in: right after the light the needs planner wanted 2 more stone pickaxes, sticks, planks and a log for `nether-kit`, no wood was held, "tool reserve: climb out for wood" and iron-search rises took them up, and neither came back (l3: 20,960 ticks of stairs toward a log to the cap). l5's descent was broken by the same wood climbs. The lava-hunt tunnel was 1,120 to 2,540 ticks in each.
- Fix (issue-fx-gear-litportal ba0d3a71): in `nether_task`'s lit-portal kit block, a kit step that is a trip (`kit_from_pack` false: not idle, a craft, a table put down or dug) is waived when a stone pickaxe of `spare_uses` (40) or more is held; noted "nether kit waived at a lit portal" (`Plan::kit_waived`).
- Sim gate (probe 49096388632): cases cut from l0 and l3's recordings mid-cast (crates/bot/tests/lit_portal/, `lit_portal.rs`) light the portal in the sim, waive the kit (l0 39,144, its step an explore; l3 42,118, stairs; 2 stone pickaxes with 40 uses or more and a table held) and walk into the portal. With cast-first's own plan crate both fail (l3: "nether kit given up (16 tasks begun for it)" at 44,788, then idle).

### Judged, not proven, and dropped (director, Dec 13 5:25 AM)

After race 49101723529 (360236f7 = cast-first af8b956a, docs only past the BEFORE's 291b7108, + the fix), the same inputs: Nether 4/8 (l6 39,800, l7 46,880, l2 47,100, l4 49,300) against the BEFORE's 5/8. "nether kit waived at a lit portal" 0 times: every bot that lit a portal went in within 480 ticks with its kit (l2 after "nether kit given up" at 46,980), and no bot lit one and left it. The four that did not get in never lit one: l0 (creeper) and l1 (spider) died at about 18,500, before any cast; l3 ended no-progress in the bow kit's string tunnel at 66,460; l5 cast 7 times and lit none. With 0 firings the race says nothing about the fix; the branch stays unmerged. The wall it fixes is real in 2 of 8 bots of one race and covered by the two recorded cases.
