# Scheduler: backfill behind a head that does not fit, and an age bump (Part of #0)

Director Dec 13 3:20 AM. The change is to cc-cloud's scheduler Worker, whose source ops cannot read (no cc-cloud repo is visible to my token, and the API has no route for the rule), so this is a spec plus a reference implementation (`agents/ops/sched/pick.ts`, checks pass with `node pick.ts`) for Bridger's batched Worker deploy. There is no ruststeve branch: nothing in that repo decides what starts. No request was reordered or cancelled.

## Before: 5,448 idle runner-minutes in 24 h, with the queue never empty

Window Dec 12 3:15 AM to Dec 13 3:15 AM (Denver). Cap 20, so 28,800 runner-minutes; 23,352 were busy and **5,448 idle (18.9%)**.

How: every Actions run created since Dec 12 00:00 UTC (479 runs, 2,223 jobs, `gh api` runs + jobs, `sched/fetch.ts`), swept by job start/end to count jobs in progress at each moment, idle = 20 minus that, floored at 0 (`sched/idle.ts`). That is the scheduler's own measure: the board's `running[].jobs` is the live job count (at 3:15 AM its five runs sum to `jobs_running` 14). The scheduler keeps no timestamps of its own (`/runs` has `done_today`, 300 requests with run ids, and the queue), so request starts are their runs' `created_at`.

Queue non-empty the whole window: request 361 (fx-eyes, 9 jobs, other) was waiting before the window opened (a later id, started Dec 12 2:24 AM, bounds its arrival) and is still queued, so no minute had an empty queue.

Where the idle sat (30 s samples, `sched/fit.ts`):
- The head did not fit in 1,308 of the 1,440 minutes (91%). Heads are 8-job CIs and 9-job races; free runners were spread evenly: 1 to 7 free for about 130-150 min each, 8 free for 92.
- In 4,518 of the idle runner-minutes a request that provably waited at that moment would have fit (lower bound: a request counts as waiting only from the first start of any later id). 3,321 of those were behind a head that did not fit and were 2-job requests (the tracker's frontier relays, 41 min median).
- 1-job probes almost never waited: 5 runner-minutes. Probes are not the loss.
- Runs outside the scheduler (push ci on main, pages, ingest) used about 150 runner-minutes: not the loss either. The live peak was 26 jobs, so the scheduler itself starts past 20 at times (it starts on the live count, before a new run's jobs show).

## The rule (smallest that uses them without starving the big ones)

1. **Backfill with a bounded head delay.** When the head does not fit, start the next requests in queue order that fit the free runners and are expected to end within SLACK of the head's reserved start. Reserved start = the moment the runs now running, each ending at its kind's median duration (workflow + jobs, from the last 24 h of finished runs), free enough runners for the head. The head keeps its place; when the medians hold it waits at most SLACK past its reservation. SLACK = 30 min proposed.
2. **Age bump.** Effective priority = prio minus one lane per 12 h waited, never past proof (3); merge-ci (1) and proof keep their own. A BEFORE/AFTER pair at other (7) since Dec 11 is at 4-5 now, so the oldest ids become the head and the strict order holds runners for them. The age bump changes order only, not how much runs.

Medians of the last 24 h (minutes): probe 1 job 9 (p90 27), race 2 jobs 41, ci 8 jobs 35, race 9 jobs 75, race 7 jobs (wide) 243.

## Expected after

Same 24 h, each sample judged on its own (no knock-on effects), the head's reserved start taken from the jobs' real end times:

| SLACK (max head delay past its reservation) | idle runner-min used | idle left |
|---|---|---|
| none (today) | 0 | 5,448 |
| 0 (strict EASY backfill) | 100 | ~5,350 |
| 15 min | 355 | ~5,090 |
| **30 min (proposed)** | **923** | **~4,525 (15.7%)** |
| 45 min | 3,321 | ~2,130 (7.4%) |

The step at 45 is the 2-job relays (41 min) fitting: their wait is the cost. The head's reserved start was 12.9 min away on average, so SLACK 45 lets a relay hold an 8-job CI up to about 45 min past it; SLACK 30 does not. That choice (CI latency against relay throughput) is Bridger's.

## Measure after the deploy

Re-run `node sched/fetch.ts <dir> <since>` and `node sched/idle.ts <dir>/runs.json <board.json> <from> <to>` over the first 24 h after it: idle runner-minutes (before 5,448), and the head's wait from request to start for merge-ci (should not rise by more than SLACK).
