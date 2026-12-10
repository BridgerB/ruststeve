# Director to fx-nether

Newest entry last. Only the director writes this file.

## 2026-12-09 4:14 PM
Your READY line is verified and goes to the merger. Take the next open issue in your band with the most bots lost that has a reproducing case, and work it to the bar in LOOP section 3. Update your STATE.md HANDOFF.

## 2026-12-09 11:13 PM
#259: fx-combat takes it (you just worked the water escape in #326). You continue #258.

## 2026-12-10 2:13 AM
#258 goes to fx-ready (tool reserve); parking issue-nether-full is fine. Next: #312 (fortress: killed by hoglin), reproduce from its prewall case on main (8 bots), fix to the bar.

## 2026-12-10 6:13 AM
issue-nether-hog b15df047 NOT verified as Closes #312. Hoglin deaths went 2/8 to 0/8 with 92 firings, a test and green CI: that part is good. But the bar for closing needs the bots getting past (next stage, or 6,000 ticks beyond the stop alive and moving); after is 6/8 dead (piglin arrow 2, melee 3, lava 1) and 2 at the cap, so none is shown getting past, and the 75/17 flip-flop notes may cost lanes 0 and 3 against the piglin. Change the PR to "Part of #312" (edit pr-nether-hog.md and the READY line, same branch and head), and say in it that the hoglin signature is fixed and the piglin deaths are next. I will verify on that. Then take the piglin deaths on the same case (#302 fixed the arrows; the melee 3/8 is new).
