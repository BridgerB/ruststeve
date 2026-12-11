// Build every Road and Trends view the pages can ask for, as small JSON files, from ruststeve's
// insight export. Runs in the Pages workflow; the browser never downloads the export itself.
//
// node scripts/build-data.ts <work dir> <out dir>
//   <work dir>: dashboard.json, merges.tsv, commit-merge.tsv, running.json (made by the workflow)
//   <out dir>:  static/data (road/<key>.json, trends/<key>.<x>.json, running.json, meta.json)
import { mkdirSync, readFileSync, writeFileSync, existsSync } from 'node:fs';
import { fromExport, type Export, type Merge } from '../src/lib/tracker/insight.ts';
import { RACES, WINDOWS, type Filter } from '../src/lib/tracker/road.ts';
import { common, forSeed, raceFilter, roadView, trendsView, viewKey } from '../src/lib/tracker/views.ts';

const [work = 'work', out = 'static/data'] = process.argv.slice(2);
const text = (f: string) => (existsSync(`${work}/${f}`) ? readFileSync(`${work}/${f}`, 'utf8') : '');

const merges: Merge[] = text('merges.tsv')
	.split('\n')
	.filter(Boolean)
	.map((l) => {
		const [sha, at, subject = ''] = l.split('\t');
		return { sha, at, pr: /#(\d+)/.exec(subject)?.[1] ?? null, subject };
	});
const mergeOf = new Map(
	text('commit-merge.tsv')
		.split('\n')
		.filter(Boolean)
		.map((l) => l.split('\t') as [string, string])
);
const now = new Date();
const store = fromExport(JSON.parse(text('dashboard.json')) as Export, merges, mergeOf, now.toISOString());

mkdirSync(`${out}/road`, { recursive: true });
mkdirSync(`${out}/trends`, { recursive: true });
let files = 0;
let bytes = 0;
const write = (path: string, v: unknown) => {
	const s = JSON.stringify(v);
	writeFileSync(`${out}/${path}`, s);
	files += 1;
	bytes += s.length;
};

const c = common(store);
const seeds = [null, ...c.seeds];
const subs = new Map(seeds.map((s) => [s, forSeed(store, s)] as const));
for (const window of Object.keys(WINDOWS) as Filter['window'][])
	for (const main of [false, true])
		for (const real of [false, true])
			for (const races of RACES)
				for (const seed of seeds) {
					const sub = subs.get(seed)!;
					const f: Filter = { window, main, real, races, seed, race: null };
					write(`road/${viewKey(f)}.json`, roadView(sub, c, f, false, now));
					if (seed == null) write(`road/${viewKey(f, '.byseed')}.json`, roadView(sub, c, f, true, now));
					for (const x of ['day', 'merge'] as const) write(`trends/${viewKey(f, `.${x}`)}.json`, trendsView(sub, c, f, x, now));
				}

// One view per race of the last 30 days, for links to a single race.
const since = new Date(now.getTime() - 30 * 86_400_000).toISOString();
const races = [...new Set(store.legs.filter((r) => r.at && r.at >= since).map((r) => r.race_run))];
const legsOf = Map.groupBy(store.legs, (r) => r.race_run);
const runsOf = Map.groupBy(store.runs, (r) => r.race_run);
for (const race of races) {
	const f = raceFilter(race);
	const sub = { ...store, legs: legsOf.get(race) ?? [], runs: runsOf.get(race) ?? [] };
	write(`road/${viewKey(f)}.json`, roadView(sub, c, f, false, now));
	write(`trends/${viewKey(f, '.day')}.json`, trendsView(sub, c, f, 'day', now));
}

writeFileSync(`${out}/running.json`, text('running.json') || '[]');
writeFileSync(`${out}/meta.json`, JSON.stringify({ built: now.toISOString(), store: store.store, files, races: races.length }));
console.log(`${files} views, ${(bytes / 1e6).toFixed(1)} MB in all, ${(bytes / files / 1e3).toFixed(1)} KB each on average; ${races.length} race views`);
