---
title: The craft task
description: How the bot crafts in window 0 or at a crafting table (plan::craft) - clojurecraft's settle, place, verify and take stages as a state, one click per round trip, the 3 s missed-click rule with a resync, the result checked before it is taken, and the click budget as its progress invariant.
type: reference
tags: [plan, craft, window, clicks]
aliases: [Craft, Stage, CraftFailure, StaleWindow, WrongResult, TooManyClicks, Missing, layout, Act::Resync, resync click, put_down]
status: verified
lastUpdated: 2026-12-08
verifiedAgainst: ruststeve@6b7f9491 clojurecraft@be85a92
sourceRefs:
  - "ruststeve:crates/plan/src/craft.rs#fn stages(&mut self, w: &World, tick: u64) -> (Option<Act>, CraftStatus) {"
  - "ruststeve:crates/plan/src/craft.rs#pub fn layout(r: &Recipe, side: usize) -> Vec<(i16, &'static [ItemKind])> {"
  - "ruststeve:crates/plan/src/craft.rs#pub const CLICK_PATIENCE_TICKS: u64 = 60;"
  - "ruststeve:crates/world/src/lib.rs#    Resync,"
  - "clojurecraft:src/clojurecraft/window.clj#way to learn the cursor after a lost click, since click forgets it as it sends."
related:
  - "[[ruststeve/design/_moc|Design]]"
  - "[[wire-container-click]]"
  - "[[cc-window-clicks]]"
  - "[[goal-table-and-needs]]"
---

# The craft task

Issue 10c. `plan::craft::Craft` makes one run of a recipe, a 2x2 one in window 0 and a 3x3 one at a crafting table (below), from what the server says the window holds ([[wire-container-click]]).

## Key files
- `crates/plan/src/craft.rs`: `Craft`, `Stage`, `layout`.
- `crates/world/src/lib.rs`: `Act::Click`, `Act::Resync`, the pending click.

## How it works
- **One click per round trip**: a click is sent only when no click is pending; the world clears the pending click when its window's state id moves. A click that would change nothing is never sent (it draws no reply).
- **Settle**: the cursor put down (on a same-item stack with room, else an empty slot in 9-44), then every grid slot shift-clicked out.
- **Place**: `layout` lays the recipe at the grid's top left (a shaped pattern by its rows, a shapeless one in the slots from 1 on). For the next empty cell: pick up a stack that fits it, right-click one item in, and put the cursor back when it holds what no cell still wants. The grid is never cleared here.
- **Verify**: slot 0 must hold exactly the recipe's result and count; 20 ticks without it fail `WrongResult` (the planner settles and chooses again).
- **Take**: shift-click slot 0; done when the inventory outside the grid holds more of the result.
- **A missed click**: unanswered for 60 ticks (3 s) → `Act::Resync` (a click on slot -1 with a state id the server never has, which draws the whole window) and back to Settle; the third miss fails `StaleWindow`.
- **Another task's window open** (docs/problems/full-pack.md wall 4, #207): a 2x2 craft clicks window 0's slot numbers, but a click goes to the window open. Race 48044024988's rs-l05-b13 had a smelt's furnace up (menu 14, 39 slots) and its plank craft's click to slot 44 went there, never answered: twelve `StaleWindow` to "stuck". `Plan::step` now closes any window open before a 2x2 craft (`Craft::in_window0`) steps, even with a click in flight (the close drops it), noted `craft: a window left open closed`. Test: `crates/plan/tests/craft_window.rs`.
- **The progress invariant**: 40 clicks at most for one run (`TooManyClicks`); a planks craft takes 3, sticks 5, a table 7.

## At a crafting table (issue 11b)
`Craft::at_table`: walk within reach of the remembered table (`Approach`), open it with `use_item_on` on the face toward the bot and wait for its window (`Open`, 40 ticks, three tries, else `Unopened`), then the same stages on the table's window (grid 1-9, the inventory 10-45, [[table-window]]); the craft closes the window as it ends, done or failed. A window that closes under it is opened again.

The window counts as open only once its content has come (`container_set_content` sets its size): `open_screen` alone is an empty window, and the plan steps on a timer between packets, so a step can fall between the two. Read as open, every store slot looked empty and the craft failed `Missing` with every ingredient held (wall 12's press, race 47493236587 lane 0: 135 such failures in 7 of 14 bots). The steps waited are counted (`content_waits`) and written on the craft's end line ("waited N steps for the window's content"); test `a_table_window_without_its_content_is_waited_for`.

## Evidence
- The sim measure's first run failed 2,376 crafts `TooManyClicks`: leftover planks went back to Settle, which emptied the grid, and the craft began again. Place now puts the cursor down itself.
- Parity rows `craft:planks|sticks|table` match real on a runner ([[parity-table]]); `the_bot_makes_the_kit_from_nothing`.

## See also
- [[cc-window-clicks]] - clojurecraft's rules this follows.
