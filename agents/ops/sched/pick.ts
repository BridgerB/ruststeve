// pick.ts: the scheduler's start decision with backfill and an age bump (reference for the
// cc-cloud Worker; ops cannot reach its source). Pure: no I/O, no clock. Run `node pick.ts` for the checks.
//
// Today (as observed): strict order by (prio, id); nothing starts while the head does not fit.
// Proposed, two rules:
//  1. AGE BUMP: a request's effective prio drops one lane per AGE_STEP waited, never below PROOF_FLOOR
//     (it never passes merge-ci; a request already at or under the floor keeps its own prio).
//  2. BACKFILL: when the head does not fit, start the next requests in order that fit the free
//     runners AND are expected to end no later than SLACK after the head's reserved start.
//     Reserved start = when the runs now running, ending at their kind's median, free enough for the head.
//     The head keeps its place; it waits at most SLACK past its reservation if the medians hold.

export type Req = { id: number; jobs: number; prio: number; kind: string; requestedAt: number };
export type Running = { jobs: number; kind: string; startedAt: number };
export type Opts = { slackMs: number; ageStepMs: number; proofFloor: number; defaultMs: number };
export const DEFAULTS: Opts = { slackMs: 30 * 60_000, ageStepMs: 12 * 3_600_000, proofFloor: 3, defaultMs: 60 * 60_000 };

export function effectivePrio(r: Req, now: number, o: Opts = DEFAULTS): number {
  if (r.prio <= o.proofFloor) return r.prio;
  return Math.max(o.proofFloor, r.prio - Math.floor((now - r.requestedAt) / o.ageStepMs));
}

// medianMs: expected duration of a kind (workflow + jobs), e.g. the median of its last 24 h of finished runs.
export function pick(cap: number, running: Running[], queue: Req[], medianMs: Map<string, number>, now: number,
  o: Opts = DEFAULTS): Req[] {
  const dur = (kind: string) => medianMs.get(kind) ?? o.defaultMs;
  const order = [...queue].sort((a, b) => effectivePrio(a, now, o) - effectivePrio(b, now, o) || a.id - b.id);
  let free = cap - running.reduce((n, r) => n + r.jobs, 0);
  const start: Req[] = [];
  let i = 0;
  for (; i < order.length && order[i].jobs <= free; i++) { start.push(order[i]); free -= order[i].jobs; }
  if (i === order.length) return start;
  const head = order[i];
  // the head's reserved start: running runs (and what we just started) end at their medians
  const ends = [...running, ...start.map((r) => ({ jobs: r.jobs, kind: r.kind, startedAt: now }))]
    .map((r) => ({ jobs: r.jobs, at: Math.max(now, r.startedAt + dur(r.kind)) }))
    .sort((a, b) => a.at - b.at);
  let f = free, reserved = Infinity;
  for (const e of ends) { f += e.jobs; if (f >= head.jobs) { reserved = e.at; break; } }
  for (const r of order.slice(i + 1)) {
    if (r.jobs <= free && now + dur(r.kind) <= reserved + o.slackMs) { start.push(r); free -= r.jobs; }
  }
  return start;
}

// checks
if (import.meta.url === `file://${process.argv[1]}`) {
  const H = 3_600_000, M = 60_000, now = 100 * H;
  const med = new Map([["ci.yml 8", 35 * M], ["probe.yml 1", 9 * M], ["race.yml 2", 41 * M], ["race.yml 9", 75 * M]]);
  const ok = (c: boolean, s: string) => { console.log(`${c ? "ok  " : "FAIL"} ${s}`); if (!c) process.exitCode = 1; };
  // board of Dec 13 3:13 AM: 14 busy, head ci 8 jobs, 2-job relays and a probe behind it
  const running: Running[] = [{ jobs: 8, kind: "ci.yml 8", startedAt: now - 30 * M }, { jobs: 6, kind: "race.yml 9", startedAt: now - 20 * M }];
  const q: Req[] = [
    { id: 756, jobs: 8, prio: 1, kind: "ci.yml 8", requestedAt: now - 1 * H },
    { id: 758, jobs: 8, prio: 1, kind: "ci.yml 8", requestedAt: now - 1 * H },
    { id: 656, jobs: 2, prio: 5, kind: "race.yml 2", requestedAt: now - 3 * H },
    { id: 770, jobs: 1, prio: 7, kind: "probe.yml 1", requestedAt: now - 10 * M },
  ];
  const s = pick(20, running, q, med, now).map((r) => r.id);
  // head 756 reserved when the ci (8) ends at +5 min; probe ends +9 (<= 5+30), relay +41 (> 35): probe only
  ok(JSON.stringify(s) === "[770]", `backfill starts the probe, holds the relay: ${JSON.stringify(s)}`);
  ok(JSON.stringify(pick(20, running, q, med, now, { ...DEFAULTS, slackMs: 45 * M }).map((r) => r.id)) === "[656,770]", "slack 45 min admits the relay");
  ok(pick(20, running, q, med, now, { ...DEFAULTS, slackMs: -Infinity }).length === 0, "no backfill = today's strict order");
  const old: Req = { id: 361, jobs: 9, prio: 7, kind: "race.yml 9", requestedAt: now - 36 * H };
  ok(effectivePrio(old, now) === 4, "a pair waiting 36 h rises from other (7) to 4");
  ok(effectivePrio({ ...old, requestedAt: now - 200 * H }, now) === 3, "never past proof (3)");
  ok(effectivePrio({ ...old, prio: 1 }, now) === 1, "merge-ci keeps 1");
  const free = pick(20, [], q, med, now).map((r) => r.id);
  ok(JSON.stringify(free) === "[756,758,656,770]", `free fleet: strict order unchanged ${JSON.stringify(free)}`);
}
