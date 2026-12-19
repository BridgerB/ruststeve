// Build the page's data: static/data/progress-<window>.json, a few KB each, from the insight export,
// the open bot-failure issues, the open PRs and the fleet branch (who works on what). Runs in the
// Pages workflow after scripts/fetch-data.sh; the browser never sees the export.
//
// node scripts/build-data.ts <work dir> <out dir>
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fromExport, type Export } from '../src/lib/tracker/insight.ts';
import { denverDay, rankOf } from '../src/lib/tracker/road.ts';
import { MILESTONES, milestoneOf, type GymLeg, type Issue, type Progress, type Step } from '../src/lib/progress.ts';

const [work = 'work', out = 'static/data'] = process.argv.slice(2);
const read = (f: string) => (existsSync(`${work}/${f}`) ? readFileSync(`${work}/${f}`, 'utf8') : '');
const now = new Date();
const store = fromExport(JSON.parse(read('dashboard.json')) as Export, [], new Map(), now.toISOString());

// ---- who works on what (the fleet branch) and which PRs name which issue ----
const fleet = `${work}/fleet/agents`;
const agentIssue = new Map<string, number>();
if (existsSync(fleet))
	for (const name of readdirSync(fleet)) {
		if (name === 'pilot' || name === 'director' || existsSync(`${fleet}/${name}/paused`)) continue;
		const nowTxt = existsSync(`${fleet}/${name}/now.txt`) ? readFileSync(`${fleet}/${name}/now.txt`, 'utf8') : '';
		const state = existsSync(`${fleet}/${name}/STATE.md`) ? readFileSync(`${fleet}/${name}/STATE.md`, 'utf8') : '';
		const at = state.lastIndexOf('## HANDOFF');
		const handoff = state.slice(at >= 0 ? at : Math.max(0, state.length - 3000));
		const m = /#(\d{2,4})/.exec(nowTxt) ?? /#(\d{2,4})/.exec(handoff);
		if (m) agentIssue.set(name, Number(m[1]));
	}
const prs = (JSON.parse(read('prs.json') || '[]') as { number: number; title: string; body: string }[]).map((p) => ({
	number: p.number,
	refs: [...`${p.title}\n${p.body}`.matchAll(/(?:Closes|Part of|Fixes)\s+#(\d+)/gi)].map((m) => Number(m[1]))
}));

// ---- the stage gym's board (hal's tracker writes gym/board.json on the fleet branch) ----
const plain = (stage: string) => MILESTONES.find((m) => m.stage === stage)?.name ?? stage.replaceAll('_', ' ');
const gymRaw = existsSync(`${work}/fleet/gym/board.json`)
	? (JSON.parse(readFileSync(`${work}/fleet/gym/board.json`, 'utf8')) as { races: number; waiting: number; legs: Omit<GymLeg, 'name'>[] })
	: { races: 0, waiting: 0, legs: [] };
const gym = { ...gymRaw, legs: gymRaw.legs.map((l) => ({ ...l, name: `${plain(l.from)} → ${plain(l.to)}` })) };

type RawIssue = { number: number; title: string; body: string };
const rawIssues = JSON.parse(read('issues.json') || '[]') as RawIssue[];
const issuesByStep = new Map<number, Issue[]>();
const titleOf = new Map<number, string>();
for (const i of rawIssues) {
	titleOf.set(i.number, i.title);
	const t = /^Bot stops at ([a-z0-9_]+): (.*)$/.exec(i.title);
	if (!t) continue;
	const step = milestoneOf(t[1]);
	if (step < 0) continue;
	const issue: Issue = {
		number: i.number,
		title: i.title,
		reason: t[2],
		// The body opens "**3 bots** stopped here ...".
		bots: Number(/(\d+) bots?\W* stopped here/.exec(i.body)?.[1] ?? 0),
		agent: [...agentIssue].find(([, n]) => n === i.number)?.[0] ?? null,
		prs: prs.filter((p) => p.refs.includes(i.number)).map((p) => p.number)
	};
	issuesByStep.set(step, [...(issuesByStep.get(step) ?? []), issue]);
}

// ---- the numbers ----
const fromSpawn = (r: { from_rank: number; real: boolean; wide?: boolean; scoreboard: boolean }) =>
	r.from_rank < 0 && r.real && (r.wide === true || r.scoreboard);
/** The highest milestone a stage has passed (-1: not even wood). */
const milestoneReached = (stage: string | null) => {
	const r = rankOf(stage ?? '');
	let best = -1;
	MILESTONES.forEach((m, i) => {
		if (r >= rankOf(m.stage)) best = i;
	});
	return best;
};

const build = (window: string, days: number | null): Progress => {
	const cut = days == null ? '' : new Date(now.getTime() - days * 86_400_000).toISOString();
	const inWindow = (at: string | null | undefined) => days == null || (at != null && at >= cut);
	const runs = store.runs.filter((r) => fromSpawn(r) && inWindow(r.at));
	const legs = store.legs.filter((r) => r.real && inWindow(r.at) && rankOf(r.stage) > 0);
	const reached = MILESTONES.map((_, i) => runs.filter((r) => milestoneReached(r.stage_reached) >= i).length);

	// Per leg (a stage the bot set out for): tries and successes, every real bot, any start.
	const leg = new Map<string, { tries: number; made: number }>();
	for (const r of legs) {
		const e = leg.get(r.stage) ?? { tries: 0, made: 0 };
		e.tries += 1;
		e.made += r.reached;
		leg.set(r.stage, e);
	}

	const steps: Step[] = MILESTONES.map((m, i) => {
		const lo = i === 0 ? rankOf('in_world') : rankOf(MILESTONES[i - 1].stage);
		const between = [...leg].filter(([s]) => rankOf(s) > lo && rankOf(s) <= rankOf(m.stage)).sort((a, b) => rankOf(a[0]) - rankOf(b[0]));
		const pass = between.length ? between.reduce((p, [, e]) => p * (e.tries ? e.made / e.tries : 1), 1) : null;
		return {
			name: m.name,
			detail: m.detail,
			phase: m.phase,
			stage: m.stage,
			reached: reached[i],
			share: runs.length ? reached[i] / runs.length : 0,
			lost: (i === 0 ? runs.length : reached[i - 1]) - reached[i],
			tries: between[0]?.[1].tries ?? 0,
			pass,
			// The ones being worked on first, then the biggest.
			issues: (issuesByStep.get(i) ?? []).sort(
				(a, b) => Number(!!(b.agent || b.prs.length)) - Number(!!(a.agent || a.prs.length)) || b.bots - a.bots
			)
		};
	});
	const worstI = steps.reduce((w, s, i) => (s.lost > steps[w].lost ? i : w), 0);

	// The furthest any bot from spawn has ever got.
	const all = store.runs.filter(fromSpawn);
	const top = all.reduce<(typeof all)[number] | null>(
		(b, r) => (!b || milestoneReached(r.stage_reached) > milestoneReached(b.stage_reached) ? r : b),
		null
	);

	// The nightly scoreboard: the same seeds from spawn every night, the cleanest like-for-like line.
	const nights = new Map<string, { at: string; bots: typeof runs }>();
	for (const r of store.runs.filter((x) => x.scoreboard && x.from_rank < 0 && x.real)) {
		const n = nights.get(r.race_run) ?? { at: r.at ?? '', bots: [] };
		n.bots.push(r);
		if (r.at && (!n.at || r.at < n.at)) n.at = r.at;
		nights.set(r.race_run, n);
	}
	const order = [...nights.values()].filter((n) => n.at).sort((a, b) => a.at.localeCompare(b.at)).slice(-30);
	const TREND = ['gear', 'ready', 'iron_kit', 'nether', 'fortress', 'rods_7'];

	return {
		built: now.toISOString(),
		store: store.store,
		window,
		bots: runs.length,
		wins: reached[MILESTONES.length - 1],
		furthest: top
			? { name: MILESTONES[milestoneReached(top.stage_reached)]?.name ?? 'nothing yet', at: top.at, seed: top.seed, run: top.race_run }
			: null,
		steps,
		worst: steps[worstI].lost > 0 ? { step: worstI, lost: steps[worstI].lost, share: runs.length ? steps[worstI].lost / runs.length : 0 } : null,
		trend: {
			// A point per scoreboard race (4 sprints a day from Dec 12): the label is the Denver day and hour.
			nights: order.map((n) => `${denverDay(n.at)} ${new Date(n.at).toLocaleString('en-US', { timeZone: 'America/Denver', hour: 'numeric', hour12: true }).replace(' ', '').toLowerCase()}`),
			lines: TREND.map((stage) => {
				const i = MILESTONES.findIndex((m) => m.stage === stage);
				return {
					name: MILESTONES[i].name,
					values: order.map((n) => (n.bots.length ? n.bots.filter((r) => milestoneReached(r.stage_reached) >= i).length / n.bots.length : null))
				};
			})
		},
		projected: (() => {
			const blind = steps.find((s) => s.pass == null);
			if (blind) return { rate: null, limit: blind.name, limitPass: null };
			const low = steps.reduce((a, b) => ((b.pass ?? 1) < (a.pass ?? 1) ? b : a));
			return { rate: steps.reduce((x, s) => x * (s.pass ?? 0), 1), limit: low.name, limitPass: low.pass };
		})(),
		gym,
		agents: [...agentIssue].sort().map(([name, n]) => {
			const t = titleOf.get(n) ?? '';
			const s = /^Bot stops at ([a-z0-9_]+):/.exec(t);
			return { name, issue: n, title: t, step: s ? (MILESTONES[milestoneOf(s[1])]?.name ?? '') : '' };
		})
	};
};

mkdirSync(out, { recursive: true });
for (const [w, d] of [['7d', 7], ['30d', 30], ['all', null]] as const) {
	const p = build(w, d);
	writeFileSync(`${out}/progress-${w}.json`, JSON.stringify(p));
	console.log(`${w}: ${p.bots} bots from spawn, ${p.steps.reduce((s, x) => s + x.issues.length, 0)} issues placed, ${p.agents.length} agents`);
}
