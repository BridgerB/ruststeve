// k of n: for each picked prewall bot, cut its exact case from its lane's recording and run it
// in the sim; record whether it stops where the bot stopped. One case at a time (memory).
// Usage: node kofn.ts <pick.json> <results.jsonl>
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, readFileSync, appendFileSync, mkdirSync, rmSync, readdirSync } from "node:fs";

const repo = "BridgerB/ruststeve";
const wt = "/storage/Developer/rs-agents/repro-case";
const root = "/storage/rs-repro/kofn";
const env = { ...process.env, CARGO_TARGET_DIR: "/storage/rs-targets/repro-case" };
const [pickFile, outFile] = process.argv.slice(2);
type Pick = { issue: number; title: string; run: string; bot: string; lane: number; snapshot: string };
const picks: Pick[] = JSON.parse(readFileSync(pickFile, "utf8"));
const done = new Set(
  existsSync(outFile)
    ? readFileSync(outFile, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l)).map((r) => `${r.run}/${r.bot}`)
    : [],
);
const log = (s: string) => console.log(`${new Date().toISOString()} ${s}`);
const record = (r: Record<string, unknown>) => appendFileSync(outFile, JSON.stringify(r) + "\n");

for (const p of picks) {
  const key = `${p.run}/${p.bot}`;
  if (done.has(key)) continue;
  const base = { issue: p.issue, title: p.title, run: p.run, bot: p.bot };
  try {
    // The bot's recording: its lane's artifact, kept for the other bots of the lane.
    const laneDir = `${root}/r${p.run}/lane-${p.lane}`;
    const rsr = `${laneDir}/${p.bot}.rsr`;
    if (!existsSync(rsr)) {
      mkdirSync(laneDir, { recursive: true });
      execFileSync("gh", ["run", "download", p.run, "-R", repo, "-n", `race-${p.run}-lane-${p.lane}`, "-D", laneDir], { stdio: "ignore" });
    }
    if (!existsSync(rsr)) {
      record({ ...base, result: "no-recording" });
      continue;
    }
    // Its prewall's snap.toml only.
    const asset = p.snapshot.split("/").pop()!;
    const pw = `${root}/r${p.run}/pw`;
    const snapDir = `${pw}/prewall-${p.bot}`;
    if (!existsSync(`${snapDir}/progress.rsw`)) {
      mkdirSync(pw, { recursive: true });
      execFileSync("gh", ["release", "download", `race-${p.run}`, "-R", repo, "-p", asset, "-D", pw, "--clobber"], { stdio: "ignore" });
      execFileSync("tar", ["--zstd", "-xf", `${pw}/${asset}`, "-C", pw, `prewall-${p.bot}/snap.toml`, `prewall-${p.bot}/progress.rsw`]);
      rmSync(`${pw}/${asset}`);
    }
    const name = `kofn-${p.bot}-${p.run}`;
    const caseDir = `${wt}/cases/${name}`;
    rmSync(caseDir, { recursive: true, force: true });
    const cut = spawnSync(
      "nix",
      [
        "develop", "-c", "/storage/rs-targets/repro-case/release/replay", "case", rsr, "--prewall", snapDir,
        "--run", p.run, "--name", name, "--out", caseDir, "--force",
      ],
      { cwd: wt, env, encoding: "utf8", timeout: 900_000 },
    );
    if (cut.status !== 0) {
      record({ ...base, result: "cut-failed", why: (cut.stderr || cut.stdout).trim().split("\n").pop() });
      continue;
    }
    const meta = readFileSync(`${caseDir}/case.toml`, "utf8");
    const num = (k: string) => Number(meta.match(new RegExp(`^${k} = (\\d+)`, "m"))?.[1] ?? NaN);
    const [at, stop, idle] = [num("at"), num("stop_tick"), num("idle_limit")];
    const summon = /^summon = true/m.test(meta);
    const run = spawnSync(
      "nix",
      ["develop", "-c", "cargo", "test", "--release", "-q", "-p", "bot", "--test", "cases", "--", "--nocapture"],
      { cwd: wt, env: { ...env, CASE: name }, encoding: "utf8", timeout: 3_600_000 },
    );
    const line = (run.stdout + run.stderr).split("\n").find((l) => l.startsWith(`case ${name}:`)) ?? "";
    rmSync(caseDir, { recursive: true, force: true });
    const stopped = line.match(/Stopped \{ at: (\d+), why: "([^"]*)", task: "([^"]*)"/);
    const passed = line.match(/Passed \{ at: (\d+), why: "([^"]*)"/);
    let result = "no-outcome";
    let start: number | null = null;
    if (stopped) {
      const simAt = Number(stopped[1]);
      const why = stopped[2];
      const quiet = why.match(/no progress for (\d+)/);
      start = quiet ? simAt - Number(quiet[1]) : simAt;
      result = Math.abs(start - stop) <= 600 ? "replays" : "stops-elsewhere";
    } else if (passed) {
      result = "passes";
    }
    record({ ...base, at, stop, idle, summon, result, start, outcome: line.replace(`case ${name}: `, "").slice(0, 200) });
    log(`${key} #${p.issue}: ${result} ${line.slice(0, 140)}`);
  } catch (e) {
    record({ ...base, result: "error", why: String(e).slice(0, 300) });
  }
}
// The lane artifacts take ~300 MB each; leave them for re-runs, list what is kept.
log(`done; lanes kept: ${readdirSync(root).filter((d) => d.startsWith("r")).length} races`);
