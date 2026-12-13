# fix(case): a case keeps the clock's day count (176)

Part of #172 (exact cases), issue #176 (176-drown-lift: the bed taken again in the case where the real bot crafted flint_and_steel).

**What changed.** A case's `case.toml` keeps the overworld clock's day count at the cut (`Start::day`, `World::day_count`), and the case's sim clock starts at day × 24,000 + the time of day. Before, the clock started at the time of day alone, so every case ran on day 0. The plan keys a night's choices by the day count: `plan/src/bed.rs` marks a bed "given up tonight" by `World::day_count()`. A case cut on day 1 therefore lost that mark and took the bed again. A case cut before this change has no `day` and runs at day 0, as before. The brain note `incident-to-regression` says what `day` is (pin ruststeve@5770651f).

**How it was found.** 176-drown-lift (rs-l03-b06 of race 48433277383, cut 38,400) is a day-1 cut. The real bot gave its bed up on day 1 at 36,440 and crafted flint_and_steel at 38,680. In the case the same plan used the bed at 38,651. `replay parity --decide 38651` (probe 49068322096) gave the bed on the sim's world and flint_and_steel on the recording's world. With the day kept (probe 49072817694), the decide matches on both worlds and the case crafts flint_and_steel at 38,680 as the real bot did.

**Evidence.**
- Pre-CI probe 49077541560 on 6c332a5e (release): the cases test passes (`test result: ok`), with every case at its expected status (the 168-arrow cases die where they did on main, and every passing case still passes).
- CI: run 49083396726 on 6c332a5e, green (every job; the cases test as the pre-CI probe).

**Unverified / not in this PR.**
- 176-drown-lift itself is not added: it is not yet a counted case. With the day kept it follows the real bot through the craft, but at 38,700 it splits again. The case's tool reserve counts 158 pickaxe uses against the climb's 162 and holds the stairs back, and the night then keeps the bot idle. The real bot started the stairs at once and drowned by 40,940; the case lives (Passed 48,520). That gap is being chased separately (probe 720).
- The sim still never wakes a sleeper (no night skip, no stand-up); that is the next gap on #176's list.
