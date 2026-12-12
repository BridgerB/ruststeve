NOT READY. Do not merge issue-218-provision on this file.

Record of what was tried for #218 on this branch (details: docs/problems/fortress-search.md wall 35 on the branch, and agents/fx-nether/STATE.md):

- The provision gate before the descent (dd438a88): raced once (after 48964450627 vs before 48949287956, seed cold iron_kit snapshot, 8 lanes of 1 bot). Fired 8/8, the floor met 0/8. Taken out of the stocking on the director's 1:00 PM entry of Dec 12 (nothing holds the descent before the cast).
- The crown descent in the stocking's look (95ed577d): raced once (after 49023698692 vs the same before). Fired 115 times in each of 2 lanes without getting down, 0 times in 6 lanes; food at the descent no better. Dropped (6b410dad).
- What the branch still holds over main: the night's own number (`night_of`, `gate_night`), which fx-ready's issue-167-night-descent builds on, and `provision_gate` / `gate_turn` / `nether_food` with their tests, not called by the planner, kept for the stocking after the portal stands (wall 36, not built).
