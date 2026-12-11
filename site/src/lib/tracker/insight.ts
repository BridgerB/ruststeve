// ruststeve's insight export (ruststeve crates/ingest/src/export.rs, dashboard.json on the
// insight-latest release) as records. Only the Pages workflow reads the export (scripts/build-data.ts);
// the browser never sees it, only the small views built from it.

import type { LegRow } from './road.ts';

export type RunRow = {
	race_run: string;
	bot: string;
	commit: string;
	seed: string;
	at: string | null;
	on_main: boolean;
	real: boolean;
	scoreboard: boolean;
	wide: boolean;
	ending: string;
	killer: string;
	stage_reached: string | null;
	from_rank: number;
};

export type Merge = { sha: string; at: string; pr: string | null; subject: string };

export type Running = { tag: string; lane: number; text: string; updated: string };

export type Insight = {
	/** The store the export was made from (the ingest run and its time). */
	store: string;
	/** When these views were built. */
	opened: string;
	legs: LegRow[];
	runs: RunRow[];
	/** First-parent merges on main, newest first. */
	merges: Merge[];
	/** A commit -> the first-parent commit of main that brought it in. */
	mergeOf: Map<string, string>;
};

/** The export versions this reader knows (export.rs VERSION). */
export const VERSION = 1;

type Columns = { fields: string[]; rows: unknown[][] };
export type Export = { version: number; store: string; legs: Columns; runs: Columns };

const str = (v: unknown) => (typeof v === 'string' ? v : '');
const num = (v: unknown) => (typeof v === 'number' ? v : v == null ? null : Number(v));
const records = (t: Columns): Record<string, unknown>[] =>
	t.rows.map((row) => Object.fromEntries(t.fields.map((f, i) => [f, row[i]])));

export const fromExport = (e: Export, merges: Merge[], mergeOf: Map<string, string>, opened: string): Insight => {
	if (e.version !== VERSION) throw new Error(`export version ${e.version}, this reader knows ${VERSION}`);
	return {
		store: e.store,
		opened,
		legs: records(e.legs).map((r) => ({
			race_run: str(r.race_run),
			bot: str(r.bot),
			commit: str(r.commit),
			seed: str(r.seed),
			stage: str(r.stage),
			from_rank: num(r.from_rank) ?? -1,
			reached: num(r.reached) ?? 0,
			tick: num(r.tick),
			leg_ticks: num(r.leg_ticks),
			ending: str(r.ending),
			killer: str(r.killer),
			doing: str(r.doing),
			why: str(r.why),
			at: typeof r.at === 'string' ? r.at : null,
			on_main: r.on_main === true,
			real: r.real === true,
			scoreboard: r.scoreboard === true,
			wide: r.wide === true,
			goal: typeof r.goal === 'string' ? r.goal : null
		})),
		runs: records(e.runs).map((r) => ({
			race_run: str(r.race_run),
			bot: str(r.bot),
			commit: str(r.commit),
			seed: str(r.seed),
			at: typeof r.at === 'string' ? r.at : null,
			on_main: r.on_main === true,
			real: r.real === true,
			scoreboard: r.scoreboard === true,
			wide: r.wide === true,
			ending: str(r.ending),
			killer: str(r.killer),
			stage_reached: typeof r.stage_reached === 'string' ? r.stage_reached : null,
			from_rank: num(r.from_rank) ?? -1
		})),
		merges,
		mergeOf
	};
};
