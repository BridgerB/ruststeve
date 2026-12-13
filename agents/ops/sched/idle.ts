// idle.ts <runs.json> <board.json> <window-start-iso> <window-end-iso>
// Runner-minutes idle in the window, from job start/end times, plus the scheduler's reserved view.
import { readFileSync } from "node:fs";

const [runsPath, boardPath, ws, we] = process.argv.slice(2);
const runs: any[] = JSON.parse(readFileSync(runsPath, "utf8"));
const board = JSON.parse(readFileSync(boardPath, "utf8"));
const W0 = Date.parse(ws), W1 = Date.parse(we);
const CAP = board.cap;

// labels seen
const labels = new Map<string, number>();
for (const r of runs) for (const j of r.jobs) {
  const k = JSON.stringify(j.labels); labels.set(k, (labels.get(k) ?? 0) + 1);
}
console.log("job labels:", Object.fromEntries(labels));

// Actual: intervals of jobs that held a runner (started, and either completed or still running).
type Iv = [number, number, number]; // start, end, weight
const actual: Iv[] = [];
for (const r of runs) for (const j of r.jobs) {
  if (!j.started_at) continue;
  const s = Date.parse(j.started_at);
  const e = j.completed_at ? Date.parse(j.completed_at) : W1;
  if (e - s < 1000) continue; // skipped jobs
  actual.push([s, e, 1]);
}

// Scheduler view: each request it started reserves `jobs` from its run's creation to the run's end.
const byRun = new Map<number, any>();
for (const r of runs) byRun.set(r.id, r);
const reqOfRun = new Map<number, any>();
for (const d of board.done_today) reqOfRun.set(d.run, d);
const reserved: Iv[] = [];
for (const r of runs) {
  const req = reqOfRun.get(r.id);
  const running = board.running.find((x: any) => x.run === r.id);
  const jobs = req?.jobs ?? running?.jobs;
  if (jobs == null) continue;
  const s = Date.parse(r.created_at);
  const ends = r.jobs.map((j: any) => j.completed_at ? Date.parse(j.completed_at) : W1);
  const e = r.status === "completed" ? Math.max(Date.parse(r.created_at), ...ends) : W1;
  reserved.push([s, e, jobs]);
}
const outside = runs.filter((r) => !reqOfRun.has(r.id) && !board.running.some((x: any) => x.run === r.id));

function sweep(ivs: Iv[]) {
  const ev: [number, number][] = [];
  for (const [s, e, w] of ivs) {
    const a = Math.max(s, W0), b = Math.min(e, W1);
    if (b <= a) continue;
    ev.push([a, w], [b, -w]);
  }
  ev.sort((x, y) => x[0] - y[0] || x[1] - y[1]);
  let busy = 0, t = W0, idleMs = 0, busyMs = 0, peak = 0;
  const hist = new Map<number, number>(); // free runners -> minutes
  for (const [time, d] of ev) {
    const dt = time - t;
    const free = Math.max(0, CAP - busy);
    idleMs += free * dt; busyMs += Math.min(busy, CAP) * dt;
    hist.set(free, (hist.get(free) ?? 0) + dt / 60000);
    busy += d; t = time; peak = Math.max(peak, busy);
  }
  const free = Math.max(0, CAP - busy);
  idleMs += free * (W1 - t);
  hist.set(free, (hist.get(free) ?? 0) + (W1 - t) / 60000);
  const total = CAP * (W1 - W0) / 60000;
  return {
    idle_runner_min: Math.round(idleMs / 60000), busy_runner_min: Math.round(busyMs / 60000),
    capacity_runner_min: Math.round(total), idle_pct: +(100 * idleMs / 60000 / total).toFixed(1), peak,
    minutes_by_free: Object.fromEntries([...hist].sort((a, b) => a[0] - b[0]).map(([k, v]) => [k, Math.round(v)])),
  };
}

console.log("window", new Date(W0).toISOString(), "to", new Date(W1).toISOString(), "cap", CAP);
console.log("runs", runs.length, "scheduler-started (done_today+running)", reserved.length, "outside the scheduler", outside.length);
console.log("ACTUAL (job start/end):", sweep(actual));
console.log("RESERVED (scheduler view, request jobs over run life):", sweep(reserved));

// Queue non-empty: lower bound. A request id N arrived no later than any later id's start, so it
// certainly waited from min(start of ids >= N) to its own start; still-queued ids wait to W1.
const starts = new Map<number, number>();
for (const d of board.done_today) { const r = byRun.get(d.run); if (r) starts.set(d.id, Date.parse(r.created_at)); }
for (const q of board.queue) starts.set(q.id, Infinity);
const ids = [...starts.keys()].sort((a, b) => a - b);
let sufMin = Infinity; const arriveBy = new Map<number, number>();
for (let k = ids.length - 1; k >= 0; k--) { sufMin = Math.min(sufMin, starts.get(ids[k])!); arriveBy.set(ids[k], sufMin); }
const oldestQueued = Math.min(...board.queue.map((q: any) => q.id));
console.log("oldest still-queued request", oldestQueued, "arrived no later than",
  new Date(arriveBy.get(oldestQueued)!).toISOString());
console.log("outside-the-scheduler runs in window:", outside.filter((r) => Date.parse(r.created_at) >= W0)
  .map((r) => `${r.id} ${r.event} ${r.name} [${r.branch}] ${r.created_at}`));
