// Inventory of prewall cases per open issue: races' triage files -> bots whose pre-wall
// snapshot is their own prewall -> issue by title. Writes inventory.json and prints a summary.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync, mkdirSync } from "node:fs";

const repo = "BridgerB/ruststeve";
const dir = "/storage/rs-repro/kofn/triage";
mkdirSync(dir, { recursive: true });
const gh = (args: string[]) => execFileSync("gh", args, { encoding: "utf8", maxBuffer: 64 << 20 });

const issues: { number: number; title: string }[] = JSON.parse(
  gh(["issue", "list", "-R", repo, "--state", "open", "-L", "300", "--label", "bot-failure", "--json", "number,title"]),
);
const byTitle = new Map(issues.map((i) => [i.title, i.number]));

const releases: { tagName: string; createdAt: string }[] = JSON.parse(
  gh(["release", "list", "-R", repo, "-L", "200", "--json", "tagName,createdAt"]),
);
const since = process.argv[2] ?? "2026-12-06T00:00:00Z";
type Row = { issue: number | null; title: string; run: string; bot: string; lane: number; snapshot: string; task: string };
const rows: Row[] = [];
for (const r of releases) {
  if (!r.tagName.startsWith("race-") || r.createdAt < since) continue;
  const run = r.tagName.slice(5);
  const file = `${dir}/triage-${run}.toml`;
  if (!existsSync(file)) {
    try {
      gh(["release", "download", r.tagName, "-R", repo, "-p", "triage-*", "-D", dir, "--clobber"]);
    } catch {
      continue;
    }
  }
  if (!existsSync(file)) continue;
  let title = "";
  let cur: Partial<Row> | null = null;
  const flush = () => {
    if (cur && cur.snapshot?.includes("snapshot-prewall-")) {
      rows.push({ issue: byTitle.get(title) ?? null, title, run, bot: cur.bot!, lane: cur.lane!, snapshot: cur.snapshot, task: cur.task ?? "" });
    }
    cur = null;
  };
  for (const line of readFileSync(file, "utf8").split("\n")) {
    if (line === "[[signature]]") { flush(); continue; }
    if (line === "[[signature.cases]]") { flush(); cur = {}; continue; }
    const m = line.match(/^(\w+) = (.*)$/);
    if (!m) continue;
    const [, k, raw] = m;
    const v = raw.startsWith('"') ? JSON.parse(raw) : raw;
    if (cur === null && k === "title") title = v;
    else if (cur) (cur as Record<string, unknown>)[k] = k === "lane" ? Number(v) : v;
  }
  flush();
}
writeFileSync("/storage/rs-repro/kofn/inventory.json", JSON.stringify(rows, null, 1));
const per = new Map<string, number>();
for (const r of rows) {
  const k = r.issue ? `#${r.issue} ${r.title}` : `(no open issue) ${r.title}`;
  per.set(k, (per.get(k) ?? 0) + 1);
}
console.log(`${rows.length} prewall bots in ${new Set(rows.map((r) => r.run)).size} races`);
for (const [k, n] of [...per].sort((a, b) => b[1] - a[1])) console.log(`${n}\t${k}`);
