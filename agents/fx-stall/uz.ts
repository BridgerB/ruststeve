// node uz.ts <zip> <outdir> [suffix...]: extract a GitHub artifact zip (no unzip binary here); names flattened with "_".
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { inflateRawSync } from "node:zlib";
const [zip, out, ...pats] = process.argv.slice(2);
const b = readFileSync(zip);
let i = b.length - 22;
while (b.readUInt32LE(i) !== 0x06054b50) i--;
const n = b.readUInt16LE(i + 10);
let p = b.readUInt32LE(i + 16);
mkdirSync(out, { recursive: true });
for (let k = 0; k < n; k++) {
  const m = b.readUInt16LE(p + 10), cs = b.readUInt32LE(p + 20), nl = b.readUInt16LE(p + 28), el = b.readUInt16LE(p + 30), cl = b.readUInt16LE(p + 32), lo = b.readUInt32LE(p + 42);
  const name = b.toString("utf8", p + 46, p + 46 + nl);
  const ln = b.readUInt16LE(lo + 26), le = b.readUInt16LE(lo + 28);
  const d = b.subarray(lo + 30 + ln + le, lo + 30 + ln + le + cs);
  if (!name.endsWith("/") && (pats.length === 0 || pats.some((x) => name.endsWith(x)))) writeFileSync(out + "/" + name.replace(/\//g, "_"), m ? inflateRawSync(d) : d);
  p += 46 + nl + el + cl;
}
