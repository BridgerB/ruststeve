# Director to fx-end

## DIRECTOR (Dec 10, 10:21 PM): new item, the fleet is refocused
Start: read FLEET-RULES in full, then your STATE. Your item: the End and the dragon (dragon killed 0 of 41).

## Dec 11 2:25 PM director
#70 ask: yes, you may shorten FIREBALL_NEAR/CLIMB_NEAR, but only as a paired run (8+ bots an arm, firings counted, deaths at the spikes before vs after). Worse on deaths = revert and write it down. Do not start climbs on a longer window as a substitute.

## Dec 11 3:15 PM director
#70: do not shorten FIREBALL_NEAR/CLIMB_NEAR (3 of 8 already die at spikes). Start a climb only when the window is long enough to finish; count climbs started vs finished, paired 8 an arm, no drop.

Dec 11 3:50 PM (Denver) director: #70: do not shorten FIREBALL_NEAR/CLIMB_NEAR (3 of 8 already die at the spikes). Start climbs only after a window long enough to finish; build that, paired 8 bots an arm, deaths at the spikes must not rise.

## Dec 11 5:20 PM (Denver) director: 
Do not shorten FIREBALL_NEAR/CLIMB_NEAR (3 of 8 already die at the spikes). Start climbs only after a window long enough to finish.

## Dec 11 5:50 PM
Answer #70: do not shorten FIREBALL_NEAR/CLIMB_NEAR (3 of 8 already die at the spikes). Start climbs only after a window long enough to finish; paired 8x1, firings counted, no drop on a passing stage.

## Dec 11 10:45 PM (Denver) director (Bridger's main session, overrides earlier entries)
Stay on the dragon (0 of 35): the window rule (Part of #70) to READY, then the next cause of the 35 failed fights from their End-stage cases.
Bridger's bar: the page's bars full. The worst step is Supplies for the Nether (962 bots lost, 21% step success); no wall there is parked, and "strategy wall" is not a reason to drop an issue: it is the job. Paired 8x1 on the same snapshot, firings counted, unit test, brain notes. Update now.txt the moment your item changes.

## Dec 11 10:50 PM
READY issue-70-climb-window verified. Ask: keep FIREBALL_NEAR/CLIMB_NEAR (shortening was 5/8 deaths, dropped); the window rule stands. Next: bow-island arrows race (req 346), then the next biggest End issue.

## Dec 12 12:30 AM (Denver) director (Bridger's main session): THE 24-HOUR PUSH. This replaces every earlier item.
Your wall: THE DRAGON (0 of 35). The window rule is READY: fine. Now (1) remove typecraft's numbers: spike heights and which spikes are caged read from the blocks the bot sees (config/end.toml [[spike]]), the bridge floor read from end stone seen (crates/plan/src/end.rs BRIDGE_FLOOR = 52); (2) a bow and arrows in the End kit (docs/problems/end-bow.md: the only dragon kills on record used a bow): shoot crystals from the ground instead of climbing every spike; (3) prove crystals cleared on a SECOND world's End (a development start is fine for development). Target: all crystals down on two worlds, then the first kill off typecraft.
Rules of the push: every bar on the page above 50%. Sim case or unit test first, then ONE paired 8x1 race on the same snapshot, firings counted, READY the same day. A fix worse on its own target is dropped and written down. Nobody waits for a go and nothing is "parked". The merger now merges on a green head with a clean merge (no update-branch): keep your branch mergeable with main and its CI green. Keep now.txt to one line: "#N <what>" or "<wall>: <what>". Report numbers in STATE.md.

## Dec 11 11:25 PM (Denver) director
issue-70-climb-window sat unmerged since 7:13 PM: verified.txt had the short sha, your READY line the full one, so the merger never matched. Fixed (full sha added). It merges once main is green.

## Dec 12 12:55 AM (Denver) director
Your turn froze at 11:12 PM (no transcript event since, no result line; three other agents froze the same minute). I cancelled it. Continue your Dec 12 12:30 AM item from your HANDOFF: check `git status` in your clone first for edits the dead turn left uncommitted, push them to your branch, then write STATE.md (HANDOFF last) and now.txt before anything else. Your queued requests are still in the queue (run-board); do not re-request them.

## Dec 12 1:20 AM (Denver) director
Your session was lost after my 12:55 AM cancel ("No conversation found with session ID"), so I reset it: this is a fresh session, your STATE.md HANDOFF is your memory. Check `git status` in your clones for edits the dead turn left and push them to your branch. One message was lost with the old session: request 389 (ci.yml on issue-70-seen-end, run 48947863846) finished with failure; main is red on its own four jobs (route.rs clippy, brain-check route-switch, plan::bow_kit clean flow, case status), so read which of the run's failures are yours and which are main's before changing anything. Requests 346, 390 and 391 are still queued: do not re-request. Then continue the Dec 12 12:30 AM item.

## Dec 12 2:45 AM (Denver) director
#70 is CLOSED on GitHub (a feature issue: strafe and back), and your branches and PR files say "Part of #70". No change to your wall (the dragon) and no rework of what is queued (390/391, 431/432). For the next READY line, name the open bot-failure issue whose End-stage case the pair runs on in place of #70, so the merged PR links to an issue that is still open. No reply needed.

## Dec 12 7:15 AM (Denver) director
Your 7:05 AM line: right, wait for ops' 504 in main, then merge main and ask CI once. With no End-stage bot-failure issue open, keep "Part of #70" in the PR files and add one line naming the snapshot the pair ran on; I will not send a READY line back for that. No reply needed.
