# Water escapes on the ready leg (fx-gear): #234, #186

**Needs.** A bot shut in water on the way from `gear` to `ready` comes out onto dry footing and goes on. fx-gear took this while the water band had no agent (fx-water idle from Dec 6, 10 PM).

**Done, in world terms.** On #234's own gear snapshot (`race-47778094173/snapshot-gear-47778094173-race-47778094173-lane-0.tar.zst`, typecraft), before vs after, 8 bots an arm: no run ends in an escape held to the cap or to no-progress.

**The record** (scoreboard race 47778094173, main 2bebb32c): of 59 geared bots short of `ready`, about 10 spent 14,000 to 22,500 ticks in escapes. Two shapes, one start: stairs up toward the surface or a bank cut into a lake from under it ("its stairs cut into water", about 130 times in the race), and the bot was held in the pit it had cut:

- one escape held to the end: rs-l00-b08 17,260 ticks, rs-l01-b08 14,540, rs-l04-b09 15,640, rs-l06-b09 22,100, rs-l07-b05 22,500 (no-progress);
- escapes cut by the 1,200-tick task cap and begun again, 15 to 18 times: rs-l02-b01, rs-l02-b13, rs-l04-b08, rs-l04-b12, rs-l05-b08.

## Wall 1: a lake's seagrass taken for dry banks

`why` at 50000 on rs-l07-b05 (probe 47811050176): the feet at (-489, 56, 419) in water two cells high, cobblestone sealed over at (-489, 58, 419), the lake from y 58 up, its floor dirt and gravel with seagrass and tall seagrass. The trail: target (-487, 59, 420), no nearer in 40, refused; target (-484, 59, 419), refused; and so on, the refused list cleared at `MAX_REFUSED` and begun again, for 22,500 ticks with the body still.

Cause: seagrass, tall seagrass and kelp have no collision, so `path::classify` calls them `Clear`, and `Cells::standable` took a seagrass cell on the lake floor, water over it, for a dry bank. `escape::is_water` did not count them either, so the water's top (`surface`) and the notch's "wet" test read a seagrass column as air. Every bank the search offered was under the lake.

**Fix (fx-gear-escape).** `escape::is_water` counts seagrass, tall seagrass and kelp as water (as `stairs::fluid` does); `Escape::footing` takes no cell with water or a water plant at the feet or the head. Each search whose old pick was a water plant nearer than the bank now chosen is counted in the escape's report ("N seagrass banks passed over") and the first noted ("escape: seagrass is no bank"). Test: `crates/plan/tests/water_escape.rs` `seagrass_under_water_is_no_bank`.

**Unverified.** With the phantom banks gone, a pocket under a lake may still have no dry bank in reach; the escape then tries a notch, a far bank, or swims on. Whether that frees rs-l07-b05's shape is what the judge says.

**Judge.** #234's snapshot pair above: escape-ended runs, ticks in escapes a bot, the plant-bank count, ready k/n.
