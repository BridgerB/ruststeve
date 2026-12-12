// Fetch the replay page's recordings into <work>/replay/: for each open bot-failure issue, the
// first of its cases whose race published a view (view-<bot>-<run>.json.zst on the race's release,
// written by race.yml's publish step with the replay crate's `view` binary), unpacked to
// <run>-<bot>.json, and index.json listing them. A race from before the view has none: the issue
// is then left out, never an error. Runs at the end of scripts/fetch-data.sh.
//
// node scripts/fetch-replays.ts <work dir>
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { zstdDecompressSync } from 'node:zlib';
import type { ReplayEntry } from '../src/lib/replay.ts';

const [work = 'work'] = process.argv.slice(2);
const REPO = 'BridgerB/ruststeve';
// The site's size is bounded: this many recordings, none bigger than this unpacked (a game hour is about 2 MB).
const MOST = 60;
const BIGGEST = 12_000_000;

type RawIssue = { number: number; title: string; body: string };
const issues = (existsSync(`${work}/issues.json`) ? JSON.parse(readFileSync(`${work}/issues.json`, 'utf8')) : []) as RawIssue[];
// A case line of an issue's body (hal writes it): "- [race-N](url) `bot` on <seed>, reached <stage>, <n> ticks; ...".
const CASE = /^- \[race-(\d+)\]\([^)]*\) `([a-z0-9-]+)` on (\S+), reached ([a-z0-9_]+), (\d+) ticks/gm;

mkdirSync(`${work}/replay`, { recursive: true });
const index: ReplayEntry[] = [];
let missing = 0;
for (const issue of issues) {
	if (index.length >= MOST) break;
	let got = false;
	for (const m of issue.body.matchAll(CASE)) {
		const [, run, bot, seed, reached, ticks] = m;
		const url = `https://github.com/${REPO}/releases/download/race-${run}/view-${bot}-${run}.json.zst`;
		try {
			const res = await fetch(url);
			if (!res.ok) continue;
			const json = zstdDecompressSync(Buffer.from(await res.arrayBuffer()), { maxOutputLength: BIGGEST });
			// Only what parses as a view is served.
			const view = JSON.parse(json.toString('utf8')) as { track?: unknown[]; frames?: unknown[] };
			if (!Array.isArray(view.track) || !Array.isArray(view.frames) || view.track.length === 0) continue;
			writeFileSync(`${work}/replay/${run}-${bot}.json`, json);
			index.push({ issue: issue.number, title: issue.title, run, bot, seed, reached, ticks: Number(ticks) });
			got = true;
			break;
		} catch (e) {
			console.log(`#${issue.number} ${bot} in race ${run}: ${e instanceof Error ? e.message : e}`);
		}
	}
	if (!got) missing += 1;
}
writeFileSync(`${work}/replay/index.json`, JSON.stringify(index));
console.log(`replays: ${index.length} recordings of ${issues.length} open issues, ${missing} with no view published yet`);
