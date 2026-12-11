// The Road and Trends pages' data, one view per filter: the same folds steve ran per request,
// run once per filter by the Pages workflow (scripts/build-data.ts) and saved as small JSON files.
// The browser fetches only the one view it shows.

import type { Insight, RunRow } from './insight.ts';
import {
	denverDay,
	frontier,
	keep,
	phaseOf,
	PHASES,
	quartiles,
	road,
	wall,
	type Filter,
	type LegRow
} from './road.ts';

// ---- view keys: one file name per filter ----

/** The file a filter's view lives in, under data/<page>/. A race asked for by id has its own. */
export const viewKey = (f: Filter, extra = ''): string =>
	f.race != null
		? `race-${f.race}`
		: [f.window, f.main ? 'main' : 'any', f.real ? 'real' : 'all', f.races, f.seed ?? 'all-seeds'].join('.') + extra;

/** A race view ignores the other filters: every bot of that race. */
export const raceFilter = (race: string): Filter => ({ window: 'all', main: false, real: false, races: 'all', seed: null, race });

// ---- the Road ----

const SPARK_DAYS = 14;

// Leg conversion per Denver day over the last 14 days, per stage: [reached, entered] a day.
const sparks = (legs: LegRow[], f: Filter, now: Date) => {
	const days = Array.from({ length: SPARK_DAYS }, (_, i) =>
		denverDay(new Date(now.getTime() - (SPARK_DAYS - 1 - i) * 86_400_000).toISOString())
	);
	const index = new Map(days.map((d, i) => [d, i]));
	const inScope = keep({ ...f, window: 'all' }, now);
	const out: Record<string, [number, number][]> = {};
	for (const r of legs) {
		if (!r.at || !inScope(r)) continue;
		const i = index.get(denverDay(r.at));
		if (i == null) continue;
		const s = (out[r.stage] ??= days.map(() => [0, 0]));
		s[i][1] += 1;
		s[i][0] += r.reached;
	}
	return { days, byStage: out };
};

/** What every view shares, worked out once: the seed list, the frontier, the nightly scoreboard. */
export type Common = {
	seeds: string[];
	frontier: ReturnType<typeof frontier>;
	/** Per seed ("" for all seeds): the scoreboard nights and, per stage, each night's share. */
	board: Map<string, { labels: string[]; share: Map<string, (number | null)[]> }>;
};

export const common = (store: Insight): Common => {
	const seeds = [...new Set(store.legs.map((r) => r.seed))].filter(Boolean).sort();
	const boardOf = (legs: LegRow[]) => {
		const nights = new Map<string, { at: string | null; bots: Set<string>; got: Map<string, number> }>();
		for (const r of legs) {
			if (!r.scoreboard || r.from_rank >= 0) continue;
			const n = nights.get(r.race_run) ?? { at: r.at ?? null, bots: new Set(), got: new Map() };
			nights.set(r.race_run, n);
			n.at ??= r.at ?? null;
			n.bots.add(r.bot);
			if (r.reached === 1) n.got.set(r.stage, (n.got.get(r.stage) ?? 0) + 1);
		}
		const runs = [...nights.keys()].sort();
		const share = new Map<string, (number | null)[]>();
		for (const stage of KEY_LEGS)
			share.set(stage, runs.map((run) => { const n = nights.get(run)!; return n.bots.size ? (n.got.get(stage) ?? 0) / n.bots.size : null; }));
		return { labels: runs.map((run) => { const at = nights.get(run)!.at; return at ? denverDay(at) : run; }), share };
	};
	const board = new Map([["", boardOf(store.legs)], ...seeds.map((s) => [s, boardOf(store.legs.filter((r) => r.seed === s))] as const)]);
	return { seeds, frontier: frontier(store.legs.filter((r) => r.real)), board };
};

/** The store narrowed to one seed's rows (every view of that seed reads only those). */
export const forSeed = (store: Insight, seed: string | null): Insight =>
	seed == null ? store : { ...store, legs: store.legs.filter((r) => r.seed === seed), runs: store.runs.filter((r) => r.seed === seed) };

export const roadView = (store: Insight, c: Common, f: Filter, bySeed: boolean, now: Date) => {
	const legs = store.legs.filter(keep(f, now));
	const rows = road(legs);
	const seeds = c.seeds;
	return {
		ok: true as const,
		filter: f,
		bySeed,
		seeds,
		opened: store.opened,
		runs: new Set(legs.map((r) => `${r.race_run}/${r.bot}`)).size,
		rows,
		wall: wall(rows),
		// Furthest ever from spawn, per seed: every real run, whatever the window.
		frontier: c.frontier,
		sparks: sparks(store.legs, f, now),
		perSeed: bySeed ? seeds.map((seed) => ({ seed, rows: road(legs.filter((r) => r.seed === seed)) })) : []
	};
};

// ---- Trends ----

// The legs worth a line: the early game's milestones and each later phase's door.
const KEY_LEGS = ['log', 'stone_pickaxe', 'iron_kit', 'nether', 'rods_7', 'pearls_12', 'portal_room', 'end', 'win'];
const MAX_MERGES = 40;
const TOP_KILLERS = 6;

type Bucketer = { labels: string[]; of: (r: { at?: string | null; commit: string }) => number | null };

// Denver days from the window's first day (or the first run) to today.
const byDay = (rows: { at?: string | null }[], now: Date): Bucketer => {
	const ats = rows.map((r) => r.at).filter((a): a is string => !!a);
	if (ats.length === 0) return { labels: [], of: () => null };
	const first = ats.reduce((a, b) => (a < b ? a : b));
	const labels: string[] = [];
	for (let t = new Date(first).getTime(); ; t += 86_400_000) {
		const d = denverDay(new Date(Math.min(t, now.getTime())).toISOString());
		if (labels.at(-1) !== d) labels.push(d);
		if (t >= now.getTime()) break;
	}
	const index = new Map(labels.map((l, i) => [l, i]));
	return { labels, of: (r) => (r.at ? (index.get(denverDay(r.at)) ?? null) : null) };
};

// The merges to main that brought in a raced commit, oldest first, labelled by PR.
const byMerge = (rows: { commit: string }[], store: Insight): Bucketer => {
	const used = new Set(rows.map((r) => store.mergeOf.get(r.commit)).filter(Boolean));
	const merges = store.merges.filter((m) => used.has(m.sha)).slice(0, MAX_MERGES).reverse();
	const index = new Map(merges.map((m, i) => [m.sha, i]));
	return {
		labels: merges.map((m) => (m.pr ? `#${m.pr}` : m.sha.slice(0, 7))),
		of: (r) => index.get(store.mergeOf.get(r.commit) ?? '') ?? null
	};
};

const bucketed = <T>(rows: T[], n: number, of: (r: T) => number | null): T[][] => {
	const out: T[][] = Array.from({ length: n }, () => []);
	for (const r of rows) {
		const i = of(r);
		if (i != null) out[i].push(r);
	}
	return out;
};

const conversion = (buckets: LegRow[][], stage: string) =>
	buckets.map((b) => {
		const legs = b.filter((r) => r.stage === stage);
		return legs.length ? legs.filter((r) => r.reached === 1).length / legs.length : null;
	});

const legMedian = (buckets: LegRow[][], stage: string) =>
	buckets.map((b) => {
		const t = b
			.filter((r) => r.stage === stage && r.reached === 1 && r.leg_ticks != null)
			.map((r) => r.leg_ticks as number)
			.sort((x, y) => x - y);
		return quartiles(t)?.[1] ?? null;
	});

const killerOf = (r: RunRow) => r.killer.split(' ').at(-1) || 'unknown';

export const trendsView = (store: Insight, c: Common, f: Filter, x: 'day' | 'merge', now: Date) => {
	const inScope = keep(f, now);
	const legs = store.legs.filter(inScope);
	const runs = store.runs.filter(inScope);
	const bucket = x === 'merge' ? byMerge(runs, store) : byDay(runs, now);
	const n = bucket.labels.length;
	const legB = bucketed(legs, n, bucket.of);
	const runB = bucketed(runs, n, bucket.of);
	const keyLegs = KEY_LEGS.filter((s) => legs.some((r) => r.stage === s));

	const deaths = runs.filter((r) => r.ending === 'death');
	const killers = [...deaths.reduce((m, r) => m.set(killerOf(r), (m.get(killerOf(r)) ?? 0) + 1), new Map<string, number>())]
		.sort((a, b) => b[1] - a[1])
		.map(([k]) => k);
	const top = killers.slice(0, TOP_KILLERS);
	const causeOf = (r: RunRow) => (top.includes(killerOf(r)) ? killerOf(r) : 'other');
	const causes = killers.length > TOP_KILLERS ? [...top, 'other'] : top;

	// The scoreboard: the nightly like-for-like race, each night's share from spawn reaching a stage.
	const board = c.board.get(f.seed ?? "")!;
	const boardSeries = keyLegs.map((stage) => ({ name: stage, dashed: true, values: board.share.get(stage) ?? [] }));

	return {
		ok: true as const,
		filter: f,
		x,
		seeds: c.seeds,
		labels: bucket.labels,
		runs: runs.length,
		conversion: keyLegs.map((s) => ({ name: s, values: conversion(legB, s) })),
		median: keyLegs.map((s) => ({ name: s, values: legMedian(legB, s) })),
		perDay: [{ name: 'runs', values: runB.map((b) => b.length) }],
		deaths: causes.map((c) => ({
			name: c,
			values: runB.map((b) => (b.length ? b.filter((r) => r.ending === 'death' && causeOf(r) === c).length / b.length : 0))
		})),
		phases: PHASES.map((p) => ({
			name: p,
			values: legB.map((b) => b.filter((r) => r.reached === 0 && phaseOf(r.stage) === p).length)
		})),
		scoreboard: { labels: board.labels, series: boardSeries }
	};
};
