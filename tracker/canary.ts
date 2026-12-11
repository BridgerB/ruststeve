// usage: node canary.ts <dashboard.json> <YYYY-MM-DD Denver day>; prints the insight and canary lines.
import { readFileSync } from "node:fs";
const ORDER = ["in_world","log","table","stone_pickaxe","gear","ready","iron_kit","nether","fortress","spawner","rods_7","endermen","forest","pearls_6","pearls_9","pearls_12","overworld","stronghold","portal_room","armed","bow_armed","end","island","crystals_5","crystals_1","crystals","dragon_dead","win"];
const d = JSON.parse(readFileSync(process.argv[2], "utf8"));
const day = process.argv[3];
const f: string[] = d.runs.fields;
const ix = (n: string) => f.indexOf(n);
const denver = (iso: string) => new Date(iso).toLocaleDateString("en-CA", { timeZone: "America/Denver" });
const rows = d.runs.rows as unknown[][];
const newest = rows.map((r) => String(r[ix("at")])).sort().at(-1);
console.log(`insight: ${d.store}, newest run ${newest}`);
const today = rows.filter((r) => denver(String(r[ix("at")])) === day);
const fresh = today.filter((r) => Number(r[ix("from_rank")]) === -1 && String(r[ix("seed")]).startsWith("fresh-"));
const best = new Map<string, { n: number; seed: string; run: string }>();
let top = "", topRank = -1, topSeed = "", topRun = "";
for (const r of fresh) {
  const st = String(r[ix("stage_reached")]), k = ORDER.indexOf(st);
  if (k > topRank) { topRank = k; top = st; topSeed = String(r[ix("seed")]); topRun = String(r[ix("race_run")]); }
}
const isWin = (r: unknown[]) => ["win", "dragon_dead"].includes(String(r[ix("stage_reached")]));
const fromSpawn = today.filter((r) => Number(r[ix("from_rank")]) === -1);
const wins = today.filter(isWin).length;
const winSpawn = fromSpawn.filter(isWin).length;
const winFresh = fresh.filter(isWin).length;
const nBest = fresh.filter((r) => String(r[ix("stage_reached")]) === top).length;
console.log(`canary: fresh seeds from spawn today: ${fresh.length} bots, ${new Set(fresh.map((r) => r[ix("seed")])).size} worlds, best ${top || "none"} (${nBest} bots, ${topSeed}, race-${topRun}); wins today: ${wins} (from spawn ${winSpawn}, on unseen worlds ${winFresh})`);
