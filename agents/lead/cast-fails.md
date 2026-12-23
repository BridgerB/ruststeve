# Failed casts by op and reason

Dec 23 3:37 AM. Three from-spawn arms on the same six worlds, 252 ledgers: the reserve arm 51204588125, the main arm 51278289723, the cast-retry arm 51293060261 as far as it had run at 3:30 AM. Tool: /workspace/tools/cast-fails.ts <roots> [rows].

```
ledgers 252; casts begun 252 in 155 bots; lit 102; failed 52 in 30 bots
op	kind	reason (first try)	count	bots	ops done (median)	failures in bots that later entered
:pour :lava	Op	walk to the stand failed NoProgress	13	7	56	2
:pour :water	Exposed	no failed try	11	10	0	2
:dig :room	Exposed	no failed try	6	6	8	3
:pour :lava	Op	no walk to the stand and no block of a way to dig	4	3	0	0
:dig :room	Op	walk to the stand failed NoProgress	3	3	6	1
:pour :lava	Op	walk to the stand failed NoPath	3	3	76	2
:place :floor	Churned	no failed try	2	2	174	0
:pour :lava	Exposed	no failed try	1	1	86	0
:place :floor	Op	a placed block not shown	1	1	23	1
:pour :lava	Op	scoop failed NoSight	1	1	67	0
:pour :lava	NoRefill	scoop failed NoWay	1	1	0	1
:dig :room	Op	way dig failed DropUnreachable	1	1	46	0
:dig :landing	Op	walk to the stand failed NoProgress	1	1	0	1
:pour :water	NoRefill	no failed try	1	1	1	1
:dig :over	Op	walk to the stand failed NoProgress	1	1	37	1
:pour :lava	Op	way dig failed Uncollected	1	1	76	1
:place :floor	Op	no failed try	1	1	24	0
```

The top row with its two neighbours (a lava pour whose stand no walk reaches: NoProgress 13, NoPath 3, "no walk to the stand and no block of a way to dig" 4) is 20 of the 52 failures, in 11 bots, a median 56 ops into the cast. In 15 of the 20 the cast's own refill trail ends with a lava refill just before (a scoop routed, a station missed, a tunnel down toward the lava); the other 5 are the same cast resumed and failing again at once (0 ops, 800 ticks).

One read by place (cast-retry arm, rs-l02-b13, senses rows): the pour's stand is (189, -53, -85); the scoop before it was at (188, -55, -89); from tick 44,960 to the failure at 45,580 the feet stay at (188, -54, -87) with a full lava bucket: one block under the stand and two off, in the cut the scoop made, and four walks to the stand end NoProgress.

So this is not a frame that could be refused before the cast starts: the stand was walked to and poured from for the earlier cells. It is the way BACK from a refill: the scoop's stand lies one or two under the room's floor, and the cast's approach digs only the first block of a straight way at the feet's height (wall 22), never a step up.

## Row three: a room dig that reads a breach (6 casts), one read by its blocks

Dec 23 about 5:28 AM. Reserve arm, rs-l05-b06, cast #423 at (149, -54, 145) facing south, failed "Exposed" at tick 38,620, 11 ops in, at the room dig (149, -54, 146). Probe 51330387268 (`why` at tick 38,600, blocks round the cell):

- It is a fresh cast, not a resume, and it had poured nothing (lava bucket full, water bucket full): not the own-lava case of row two.
- The room's first cells are cut: air at (150..152, -54, 146) and (149..152, -54, 147). East of them is an open cave at feet height, (153..155, -54, 146..152), over a lava sea at y -55 and -56 whose edge runs diagonally: (155, -55, 145), (154, -55, 146), (153, -55, 147), (153, -55, 148), (152, -55, 149) and on east and south.
- So the lava is the world's, at the height of the room's floor, one to three cells east of the cut. The site was chosen with it unseen (`footprint_ok` refuses a footprint cell only when lava is SEEN in it or a seen source shares a face); cutting the room opened the view onto the cave and the cast then saw lava in its footprint and stopped. That is the rule working. Not read: which footprint cell it was (the end line does not name it).

What this row is, then: a site whose footprint overlaps a lava sea the bot had not seen. No check before the cast can know it without X-ray. Two smaller things could be done: (a) the Exposed end line names the lava cell, so the next read needs no probe; (b) lava seen in a FLOOR cell of the plan (one below the feet, which the plan covers with a placed block anyway) is covered instead of failing the cast. (b) is 6 casts of 252 at most, and 3 of the 6 bots entered the Nether anyway: not worth an arm before the blaze leg. (a) goes in with the next cast change.
