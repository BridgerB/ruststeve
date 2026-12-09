// First task line where a case's sim ledger and the real ledger part: node firstdiff.ts <real ledger> <case log> <from tick>
import { readFileSync } from "node:fs";
const [real, sim, from] = process.argv.slice(2);
const norm = (s: string) => s.replace(/#\d+ /, "").replace(/ after \d+( ticks)?:/, ":").replace(/\s+/g, " ").trim();
const pick = (text: string) =>
  text.split("\n").map((l) => l.match(/^\s+(\d+) (start|end)\s+(.*)$/)).filter((m) => m && Number(m[1]) >= Number(from))
    .map((m) => ({ t: Number(m![1]), s: norm(`${m![2]} ${m![3]}`).slice(0, 110) }));
const a = pick(readFileSync(real, "utf8"));
const b = pick(readFileSync(sim, "utf8"));
for (let i = 0; i < Math.min(a.length, b.length); i++) {
  if (a[i].s !== b[i].s) {
    for (let k = Math.max(0, i - 2); k < Math.min(i + 4, a.length, b.length); k++) {
      console.log(`real ${a[k].t} ${a[k].s}\nsim  ${b[k].t} ${b[k].s}\n`);
    }
    process.exit(0);
  }
}
console.log("no difference in", Math.min(a.length, b.length), "lines");
