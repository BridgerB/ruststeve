// fit.ts <runs.json> <board.json> <window-start-iso> <window-end-iso>
// Idle runner-minutes that a queued request provably waiting at that moment could have filled.
// Arrival of request N is unknown; it is no later than the start of any request with a larger id
// (ids are given in arrival order), so N surely waited over [min start(id >= N), start(N)).
// Starts are the scheduler's runs' created_at; still-queued requests wait to the window end.
// Busy = jobs in progress on GitHub (what the scheduler counts, board.running[].jobs is live).
import { readFileSync } from "node:fs";

const [runsPath, boardPath, ws, we, slackMin] = process.argv.slice(2);
const SLACK = Number(slackMin ?? 0) * 60000;
const runs: any[] = JSON.parse(readFileSync(runsPath, "utf8"));
const board = JSON.parse(readFileSync(boardPath, "utf8"));
const W0 = Date.parse(ws), W1 = Date.parse(we), CAP = board.cap, STEP = 30_000;

const runById = new Map(runs.map((r) => [r.id, r]));
type Req = { id: number; jobs: number; prio: number; start: number; dur?: number; wf: string };
const reqs: Req[] = [];
for (const d of board.done_today) {
  const r = runById.get(d.run);
  if (!r) continue;
  const s = Date.parse(r.created_at);
  const ends = r.jobs.map((j: any) => (j.completed_at ? Date.parse(j.completed_at) : W1));
  reqs.push({ id: d.id, jobs: d.jobs, prio: d.prio, start: s, dur: Math.max(s, ...ends) - s, wf: d.workflow });
}
for (const q of board.queue) reqs.push({ id: q.id, jobs: q.jobs, prio: q.prio, start: Infinity, wf: q.workflow });
reqs.sort((a, b) => a.id - b.id);
const arriveBy = new Map<number, number>();
let m = Infinity;
for (let k = reqs.length - 1; k >= 0; k--) { m = Math.min(m, reqs[k].start); arriveBy.set(reqs[k].id, m); }

const jobs: [number, number][] = [];
for (const r of runs) for (const j of r.jobs) {
  if (!j.started_at) continue;
  const s = Date.parse(j.started_at), e = j.completed_at ? Date.parse(j.completed_at) : W1;
  if (e - s >= 1000) jobs.push([s, e]);
}

// expected duration of a request = median of its kind (workflow, jobs) over the done runs
const kindMed = new Map<string, number>();
{
  const by = new Map<string, number[]>();
  for (const r of reqs) if (r.dur != null) { const k = `${r.wf} ${r.jobs}`; (by.get(k) ?? by.set(k, []).get(k)!).push(r.dur); }
  for (const [k, v] of by) { const so = [...v].sort((a, b) => a - b); kindMed.set(k, so[Math.floor(so.length / 2)]); }
}
const expDur = (r: Req) => kindMed.get(`${r.wf} ${r.jobs}`) ?? 60 * 60000;
let fillEasy = 0, fillOne = 0, fillTwo = 0, blockedSteps = 0, headShadowSum = 0, headSteps = 0;
let idle = 0, fillable = 0, fillableSmall = 0, steps = 0, emptyQueueSteps = 0;
for (let t = W0; t < W1; t += STEP) {
  const busy = jobs.reduce((n, [s, e]) => n + (s <= t && t < e ? 1 : 0), 0);
  const free = Math.max(0, CAP - busy);
  const waiting = reqs.filter((r) => arriveBy.get(r.id)! <= t && t < r.start);
  if (waiting.length === 0) emptyQueueSteps++;
  idle += free;
  // greedy: smallest requests first into the free runners
  let left = free;
  for (const r of [...waiting].sort((a, b) => a.jobs - b.jobs)) if (r.jobs <= left) left -= r.jobs;
  fillable += free - left;
  let leftS = free;
  for (const r of [...waiting].filter((r) => r.jobs <= 2).sort((a, b) => a.jobs - b.jobs)) if (r.jobs <= leftS) leftS -= r.jobs;
  fillableSmall += free - leftS;
  // EASY: head = first waiting by (prio, id); its reserved start = first moment the jobs running now
  // (their real end times) have ended enough for the head to fit. Backfill only what is expected to end by then.
  const order = [...waiting].sort((a, b) => a.prio - b.prio || a.id - b.id);
  if (order.length && order[0].jobs > free) {
    const h = order[0];
    const ends = jobs.filter(([s, e]) => s <= t && t < e).map(([, e]) => e).sort((a, b) => a - b);
    const need = h.jobs - free; // jobs that must end
    const shadow = need <= ends.length ? ends[need - 1] : W1;
    let l = free;
    for (const r of order.slice(1).sort((a, b) => a.jobs - b.jobs)) if (r.jobs <= l && t + expDur(r) <= shadow + SLACK) l -= r.jobs;
    fillEasy += free - l;
    let l1 = free, l2 = free;
    for (const r of order.slice(1)) { if (r.jobs === 1 && l1 >= 1) l1--; }
    for (const r of order.slice(1).sort((a, b) => a.jobs - b.jobs)) if (r.jobs <= 2 && r.jobs <= l2) l2 -= r.jobs;
    fillOne += free - l1; fillTwo += free - l2;
    if (free - l2 > 0) blockedSteps++;
    headShadowSum += shadow - t; headSteps++;
  } // head fits: strict order starts it within 2 min; not a backfill gain
  steps++;
}
const toMin = (x: number) => Math.round((x * STEP) / 60000);
console.log({
  window_min: (W1 - W0) / 60000, sampled_every_s: STEP / 1000,
  minutes_with_no_provably_waiting_request: toMin(emptyQueueSteps),
  idle_runner_min: toMin(idle),
  idle_a_waiting_request_fit_runner_min: toMin(fillable),
  idle_a_waiting_1or2_job_request_fit_runner_min: toMin(fillableSmall),
  idle_filled_by_easy_backfill_est_runner_min: toMin(fillEasy),
  head_not_fitting_min: toMin(headSteps), mean_head_shadow_min: +(headShadowSum / Math.max(1, headSteps) / 60000).toFixed(1),
  min_head_blocks_a_fitting_1or2_job_request: toMin(blockedSteps),
  behind_blocked_head_1job_fill_runner_min: toMin(fillOne), behind_blocked_head_1or2job_fill_runner_min: toMin(fillTwo),
});

// median duration by workflow and jobs, for the shadow-time rule
const by = new Map<string, number[]>();
for (const r of reqs) if (r.dur != null) { const k = `${r.wf} ${r.jobs}j`; (by.get(k) ?? by.set(k, []).get(k)!).push(r.dur / 60000); }
const med = (a: number[]) => { const s = [...a].sort((x, y) => x - y); return s[Math.floor(s.length / 2)]; };
console.log([...by].filter(([, v]) => v.length >= 3).map(([k, v]) => `${k}: n=${v.length} median ${med(v).toFixed(0)} min`).join("\n"));
const pd = reqs.filter((r) => r.wf === "probe.yml" && r.dur != null).map((r) => r.dur! / 60000).sort((a, b) => a - b);
const q = (p: number) => pd[Math.min(pd.length - 1, Math.floor(p * pd.length))].toFixed(0);
console.log(`probe.yml duration min: p50 ${q(0.5)} p75 ${q(0.75)} p90 ${q(0.9)} p99 ${q(0.99)} n=${pd.length}`);
