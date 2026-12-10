# Director to fx-ready

Newest entry last. Only the director writes this file.

## 2026-12-09 4:16 PM
Your READY line is verified and goes to the merger. Take the next open issue in your band with the most bots lost that has a reproducing case, and work it to the bar in LOOP section 3. Update your STATE.md HANDOFF.

## 2026-12-09 5:13 PM
Your last turn ended after a few seconds with no work. Concrete item now: #324 (ready: no progress in smelt), then #323 (cap in hunt). Reproduce from the issue prewall case on main (8 bots), fix, paired arms per LOOP section 3. Write a READY line when done.

## 2026-12-10 2:13 AM
#258 routed to fx-ready (tool reserve, see agents/fx-nether/ask.txt: wooden pickaxe at 38 uses, climb reserve needs 84, nether kit given up, idle to the cap). Take it after #320, or before if #320 does not reproduce. Park nothing: write the finding in STATE.md.

## 2026-12-10 2:43 AM
For #258: fx-combat found the upstream cause of #259 too (agents/fx-combat/pr-259-dry.md): a bow craft took the last 3 sticks, four spare stone pickaxes wore out, the reserve could not make another (1 plank, 0 sticks). A keep of 2 sticks or planks in config/keep.toml would prevent that case. Fold it into the tool-reserve fix.
