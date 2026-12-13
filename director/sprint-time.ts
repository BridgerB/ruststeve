import { readFileSync, readdirSync } from "node:fs";
const dir = process.argv[2];
const lanes = readdirSync(dir).map((l) => `${dir}/${l}`);
const groups: Record<string, Map<string, number>> = { missed: new Map(), entered: new Map() };
const counts: Record<string, number> = { missed: 0, entered: 0 };
for (const lane of lanes) for (const f of readdirSync(lane).filter((x) => x.endsWith(".case.txt"))) {
  const cas = readFileSync(`${lane}/${f}`, "utf8");
  const stage = /^stage reached: (\S+)/m.exec(cas)?.[1];
  const kit = Number(/^ +(\d+) iron_kit$/m.exec(cas)?.[1] ?? NaN);
  if (!Number.isFinite(kit)) continue;
  const g = stage === "iron_kit" ? "missed" : ["nether", "fortress", "spawner", "ready", "rods_7"].includes(stage ?? "") ? "entered" : null;
  if (!g) continue;
  const nether = Number(/^ +(\d+) nether$/m.exec(cas)?.[1] ?? 72000);
  counts[g]++;
  const led = readFileSync(`${lane}/${f.replace(".case.txt", ".ledger.txt")}`, "utf8");
  const starts = new Map<string, { t: number; k: string }>();
  for (const line of led.split("\n")) {
    let m = /^\s*(\d+) start #(\d+) ([a-z-]+): (.{0,28})/.exec(line);
    if (m) { starts.set(m[2], { t: +m[1], k: `${m[3]}: ${m[4].replace(/[\d(),-]+.*$/, "").trim()}` }); continue; }
    m = /^\s*(\d+) end #(\d+) /.exec(line);
    if (m && starts.has(m[2])) {
      const s = starts.get(m[2])!; const a = Math.max(s.t, kit), b = Math.min(+m[1], nether);
      if (b > a) groups[g].set(s.k, (groups[g].get(s.k) ?? 0) + (b - a));
    }
  }
}
for (const g of ["missed", "entered"]) {
  const tot = [...groups[g].values()].reduce((x, y) => x + y, 0);
  console.log(`== ${g}: ${counts[g]} bots, ticks after the kit (to the Nether or the end) per bot: ${Math.round(tot / counts[g])}`);
  for (const [k, v] of [...groups[g]].sort((a, b) => b[1] - a[1]).slice(0, 14)) console.log(`${String(Math.round(v / counts[g])).padStart(6)} ${(100 * v / tot).toFixed(0).padStart(3)}%  ${k}`);
}
