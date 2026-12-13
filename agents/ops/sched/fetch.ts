// fetch.ts <outdir> <created-since-iso>
// Pulls every Actions run created since <since> and each run's jobs into <outdir>/runs.json.
import { writeFileSync } from "node:fs";

const [outdir, since] = process.argv.slice(2);
const repo = "BridgerB/ruststeve";
const headers = {
  authorization: `Bearer ${process.env.GH_TOKEN}`,
  accept: "application/vnd.github+json",
  "x-github-api-version": "2022-11-28",
};

async function get(path: string): Promise<any> {
  for (let attempt = 0; attempt < 4; attempt++) {
    const r = await fetch(`https://api.github.com/${path}`, { headers });
    if (r.ok) return r.json();
    console.error(`GET ${path}: ${r.status}`);
    await new Promise((res) => setTimeout(res, 2000 * (attempt + 1)));
  }
  throw new Error(`failed ${path}`);
}

const runs: any[] = [];
for (let page = 1; ; page++) {
  const d = await get(`repos/${repo}/actions/runs?created=%3E%3D${since}&per_page=100&page=${page}`);
  runs.push(...d.workflow_runs);
  console.error(`page ${page}: ${d.workflow_runs.length} (total_count ${d.total_count})`);
  if (d.workflow_runs.length < 100) break;
}

const out: any[] = [];
let i = 0;
async function worker() {
  while (i < runs.length) {
    const run = runs[i++];
    const jobs: any[] = [];
    for (let page = 1; ; page++) {
      const d = await get(`repos/${repo}/actions/runs/${run.id}/jobs?filter=all&per_page=100&page=${page}`);
      jobs.push(...d.jobs);
      if (d.jobs.length < 100) break;
    }
    out.push({
      id: run.id, name: run.name, display_title: run.display_title, event: run.event,
      branch: run.head_branch, status: run.status, conclusion: run.conclusion,
      created_at: run.created_at, updated_at: run.updated_at, run_started_at: run.run_started_at,
      jobs: jobs.map((j) => ({
        name: j.name, status: j.status, conclusion: j.conclusion,
        created_at: j.created_at, started_at: j.started_at, completed_at: j.completed_at,
        runner_name: j.runner_name, labels: j.labels,
      })),
    });
  }
}
await Promise.all([worker(), worker(), worker(), worker()]);
writeFileSync(`${outdir}/runs.json`, JSON.stringify(out));
console.error(`runs ${out.length}, jobs ${out.reduce((s, r) => s + r.jobs.length, 0)}`);
