// Infer CPU per case from CI finish times (processor sharing on C cores), for two CI runs, then split.
const runs: Record<string, number>[][] = [
  [ // 49156000676
    {"168-arrow-stairs":3,"176-bed-night":60,"186-escape-noprogress":68,"395-nether-entry-b07":83,"395-nether-entry-b13":138},
    {"167-cap-rs-l04-b00":157,"168-arrow-bamboo":139,"168-arrow-jungle":129,"168-arrow-shielded":172,"168-arrow-skeleton":173,"168-arrow-three":24,"172-water-ladder":165,"173-surface-explore":42,"173-water-pocket":53,"176-drown-lift":167,"186-shelter-box":176,"187-idle":174,"188-table-dig":85,"218-rods-idle":183,"342-stairs-lane7":140,"342-stairs-underground":152,"342-stairs-up":38,"343-idle-boxed-falling":139},
  ],
  [ // 49160495263
    {"168-arrow-stairs":2,"176-bed-night":61,"186-escape-noprogress":69,"395-nether-entry-b07":77,"395-nether-entry-b13":134},
    {"167-cap-rs-l04-b00":160,"168-arrow-bamboo":135,"168-arrow-jungle":141,"168-arrow-shielded":172,"168-arrow-skeleton":162,"168-arrow-three":24,"172-water-ladder":161,"173-surface-explore":42,"173-water-pocket":56,"176-drown-lift":167,"186-shelter-box":172,"187-idle":170,"188-table-dig":84,"218-rods-idle":184,"342-stairs-lane7":137,"342-stairs-underground":153,"342-stairs-up":39,"343-idle-boxed-falling":131},
  ],
];
const C = 4;
const cpuOf = (fin: Record<string, number>) => { const e = Object.entries(fin).sort((a, b) => a[1] - b[1]); const o: Record<string, number> = {}; let t = 0, acc = 0, m = e.length; for (const [n, f] of e) { acc += (f - t) * Math.min(1, C / m); t = f; o[n] = acc; m--; } return o; };
const wall = (cpu: number[]) => { const c = [...cpu].sort((a, b) => a - b); let t = 0, d = 0; c.forEach((x, i) => { t += (x - d) / Math.min(C / (c.length - i), 1); d = x; }); return t; };
const est = runs.map((r) => ({ ...cpuOf(r[0]), ...cpuOf(r[1]) }));
const names = Object.keys(est[0]).sort();
const cpu: Record<string, number> = {}; for (const n of names) cpu[n] = Math.round((est[0][n] + est[1][n]) / 2);
console.log(names.map((n) => `${n} = ${cpu[n]}`).join("\n"));
// exhaustive best split containing b13
const oth = names.filter((n) => n !== "395-nether-entry-b13"); let best = Infinity, bm = 0;
for (let m = 0; m < 1 << oth.length; m++) { const a = [cpu["395-nether-entry-b13"]], b: number[] = []; oth.forEach((n, i) => ((m >> i) & 1 ? a : b).push(cpu[n])); const w = Math.max(wall(a), wall(b)); if (w < best) { best = w; bm = m; } }
const A = ["395-nether-entry-b13", ...oth.filter((_, i) => (bm >> i) & 1)];
console.log("optimum", best.toFixed(0), "A:", A.join(","));
const cur = ["168-arrow-stairs","176-bed-night","186-escape-noprogress","395-nether-entry-b07","395-nether-entry-b13"];
console.log("current split under CI-calibrated costs:", wall(cur.map((n) => cpu[n])).toFixed(0), wall(names.filter((n) => !cur.includes(n)).map((n) => cpu[n])).toFixed(0));
