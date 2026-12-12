// The files of one replay (static/replay/<id>/): `view.json` from `replay`'s `view` binary,
// `tasks.json` from the bot's ledger, `meta.json` written by hand for the page's heading.
export type Frame = {
	t: number;
	c: [number, number, number];
	rle: number[];
	e: [string, number, number, number][];
	inv?: Record<string, number>;
};
export type View = {
	commit: string;
	every: number;
	radius: number;
	below: number;
	above: number;
	palette: string[];
	dims: string[];
	stages: [number, string][];
	// [ticks, x, y, z, yaw, health, food, dimension index]
	track: [number, number, number, number, number, number, number, number][];
	frames: Frame[];
};
// [start tick, id, name, reason, end tick or null, outcome]
export type Task = [number, number, string, string, number | null, string];
export type Ledger = { tasks: Task[]; log: [number, string][] };
export type Meta = {
	bot: string;
	race: string;
	seed: string;
	commit: string;
	issue: number | null;
	issueTitle: string;
	headline: string;
	story: string[];
	jumps: { label: string; tick: number }[];
};

// The last index of `rows` whose tick (`at(row)`) is at or before `tick`; 0 when none is.
export const lastAtOrBefore = <T,>(rows: T[], tick: number, at: (r: T) => number): number => {
	let lo = 0;
	let hi = rows.length - 1;
	while (lo < hi) {
		const mid = (lo + hi + 1) >> 1;
		if (at(rows[mid]) <= tick) lo = mid;
		else hi = mid - 1;
	}
	return lo;
};

// A frame's run-length cells, unpacked: palette indexes, y up, then z, then x.
export const cellsOf = (f: Frame, size: number): Uint16Array => {
	const out = new Uint16Array(size);
	let o = 0;
	for (let i = 0; i + 1 < f.rle.length; i += 2) {
		out.fill(f.rle[i], o, o + f.rle[i + 1]);
		o += f.rle[i + 1];
	}
	return out;
};
