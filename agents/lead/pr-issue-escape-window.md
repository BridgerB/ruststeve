fix(plan): an escape closes a window the cut task left open

Part of #535

## What changed

On a tick an escape sends nothing else, with no click in flight, the planner closes a window left open and writes "escape: a window left open closed" with the window's id and menu (`escape::stray_window`, at the escape's step in `Plan::always`). Behind `config/goals.toml` `[survival]` `escape_closes_window = true`. This is the defend's close (#171), the place's (#195), the stairs' (#342), the eat's and the craft's (#539), for an escape.

## Why

Every tool hold waits while a window is open, so a dig the escape begins sits in its first stage, and while its dig is running nothing else in the escape runs. Arm E's run 51096476077 rs-l00-b00 (gear, in the armour row) was cut from a smelt while standing in a pool one block deep in a lush cave: 15 water escapes from 22,020, each "target (-208, 22, -147) ... no nearer in 40; refused", "notch before another bank at (-209, 21, -147)", "dig (-209, 21, -147)", then nothing for 1,200 ticks until "escape stalled (no progress for 1200 ticks; choose again)", to the no-progress stop at 38,980. Probe run 51127608607 (why at 36,000 on the recording) prints "window Some(Window { id: 17, menu: 14" with the furnace's slots: the window was open the whole time.

A second bot of the same arm did the same: run 51106112871 rs-l01-b00 (gear, in the armour row): "place Furnace (gate-armour needs one near)" and a smelt at 9,720, "escape-water (trapped in water; cut smelt)" at 10,240, then 16 "escape stalled" with a dig last in each trail, to the no-progress stop at 33,700. Two of arm E's 12 bots were lost inside the armour row this way.

## Evidence

- Probe run 51132400540 on 6518402e: clippy on plan and world and the plan tests, with `crates/plan/tests/escape_window.rs` (a window left open is named on a quiet tick; not with the switch off, while the escape acts, or with no window; the file has it on): success.
- Full CI on the head 6518402e: run 51135015439, success.

## Not verified

- No race has fired "escape: a window left open closed"; its count beside the "NoProgress escape" endings in the next race that has it is the evidence.
- Three other bots ended "NoProgress escape" in my races today. Arm D's (run 51085590677 rs-l03-b00) is a different shape, not answered here: no dig, far banks refused in turn "no nearer in 40" with the feet at one place (46.39 under the lift's height 46.40). The two in arms A to C are unread.
- The unit tests cover the rule; the planner's lines at the escape's step have none of their own.
