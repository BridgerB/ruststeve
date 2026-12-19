// The one page's data: how far bots get from spawn toward the credits, where they stop, what is
// open about each step and who is on it. Built in the Pages workflow (scripts/build-data.ts) into
// one small JSON file; the page only draws it.

import { rankOf, type Stage } from './tracker/road.ts';

/** The road from spawn to the credits, in plain words. Each milestone is a stage of the bot's ladder. */
export const MILESTONES: { stage: Stage; name: string; detail: string; phase: string }[] = [
	{ stage: 'log', name: 'Wood', detail: 'holds a log', phase: 'Overworld' },
	{ stage: 'table', name: 'Crafting table', detail: 'holds a crafting table', phase: 'Overworld' },
	{ stage: 'stone_pickaxe', name: 'Stone pickaxe', detail: 'holds a stone pickaxe', phase: 'Overworld' },
	{ stage: 'gear', name: 'Iron pickaxe', detail: 'holds an iron pickaxe (before Dec 12: full iron armour and a sword)', phase: 'Overworld' },
	{ stage: 'ready', name: 'Supplies for the Nether', detail: 'water bucket, flint and steel, food and wood, above ground', phase: 'Overworld' },
	{ stage: 'iron_kit', name: 'Portal kit', detail: 'bucket, flint and steel and pickaxe: the kit to cast a portal', phase: 'Overworld' },
	{ stage: 'nether', name: 'In the Nether', detail: 'built and lit a portal, went through', phase: 'Nether' },
	{ stage: 'fortress', name: 'Found a fortress', detail: 'nether bricks in sight', phase: 'Nether' },
	{ stage: 'spawner', name: 'At a blaze spawner', detail: 'in the spawner room', phase: 'Nether' },
	{ stage: 'rods_7', name: '7 blaze rods', detail: 'enough for 14 blaze powder', phase: 'Nether' },
	{ stage: 'pearls_12', name: '12 ender pearls', detail: 'hunted endermen', phase: 'Pearls' },
	{ stage: 'overworld', name: 'Home with 12 eyes', detail: 'back in the overworld with eyes of ender', phase: 'Stronghold' },
	{ stage: 'stronghold', name: 'Found the stronghold', detail: 'an end portal frame in sight', phase: 'Stronghold' },
	{ stage: 'portal_room', name: 'In the portal room', detail: 'standing in the portal room', phase: 'Stronghold' },
	{ stage: 'end', name: 'In the End', detail: 'through the end portal', phase: 'The End' },
	{ stage: 'dragon_dead', name: 'Dragon killed', detail: 'the ender dragon is dead', phase: 'The End' },
	{ stage: 'win', name: 'Credits', detail: 'through the exit portal: a win', phase: 'The End' }
];

/** The milestone a stage counts toward: the first milestone at or above it on the ladder. */
export const milestoneOf = (stage: string): number => {
	const r = rankOf(stage);
	if (r < 0) return -1;
	return MILESTONES.findIndex((m) => rankOf(m.stage) >= r);
};

export type Issue = {
	number: number;
	title: string;
	/** What the bot did instead (the title after the colon). */
	reason: string;
	bots: number;
	/** The agent working on it now, if any. */
	agent: string | null;
	/** Open PRs that name it. */
	prs: number[];
};

export type Step = {
	name: string;
	detail: string;
	phase: string;
	stage: string;
	/** Bots from spawn (one life, unseen worlds) that got here, and their share of all of them. */
	reached: number;
	share: number;
	/** Of the bots from spawn that got to the step before, the ones lost on the way here. */
	lost: number;
	/** Every real bot that tried this step (relays and snapshots included): tries and the share that made it. */
	tries: number;
	pass: number | null;
	issues: Issue[];
};

/** One leg of the stage gym: bots started right before a stage, on a world the bot was not tuned on. */
export type GymLeg = {
	/** The stages, and the leg in plain words. */
	from: string;
	to: string;
	name: string;
	/** real: resumed from a real bot's snapshot. practice: a made-up kit on a fresh world, never evidence. */
	kind: 'real' | 'practice';
	tries: number;
	passed: number;
	worlds: number;
	median: number | null;
	causes: { title: string; bots: number; eg: string }[];
};

export type Progress = {
	built: string;
	store: string;
	window: string;
	/** Bots from spawn in the window (wide and scoreboard races: one life, unseen worlds). */
	bots: number;
	wins: number;
	/** The furthest milestone any bot from spawn reached, ever, and when. */
	furthest: { name: string; at: string | null; seed: string; run: string } | null;
	steps: Step[];
	/** The step that loses the most bots from spawn. */
	worst: { step: number; lost: number; share: number } | null;
	/** Nightly scoreboard (the same seeds from spawn every night): each night's share reaching key milestones. */
	trend: { nights: string[]; lines: { name: string; values: (number | null)[] }[] };
	agents: { name: string; issue: number | null; title: string; step: string }[];
	/** Every step's success multiplied: the share of bots that would win if each step went as its tries say. Null while a step has no tries. */
	projected: { rate: number | null; limit: string | null; limitPass: number | null };
	/** The stage gym's board (the fleet branch's gym/board.json): practice races, leg by leg. */
	gym: { races: number; waiting: number; legs: GymLeg[] };
};
