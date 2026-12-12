// The replay page's data: one bot's recording as the `view` binary of the replay crate rendered it
// (crates/replay/src/bin/view.rs). The race's publish step writes one for every stuck bot, as
// view-<bot>-<run>.json.zst on the race's release; the Pages workflow copies the lead case of each
// open bot-failure issue into static/data/replay/ (scripts/fetch-data.sh).

/** `[ticks, x, y, z, yaw, health, food, dimension]`, a row every second (20 server ticks). */
export type TrackRow = [number, number, number, number, number, number, number, number];

export type Frame = {
	/** Server ticks. */
	t: number;
	/** The bot's feet cell: the cube's centre column, `below` layers from its bottom. */
	c: [number, number, number];
	/** `[palette index, count, ...]`: y up from `c.y - below`, then z, then x. */
	rle: number[];
	/** Entities within 16 blocks: `[kind, x, y, z]`. */
	e: [string, number, number, number][];
	/** Item totals, only on a frame where they changed. */
	inv?: Record<string, number>;
};

export type View = {
	commit: string;
	every: number;
	radius: number;
	below: number;
	above: number;
	/** Block names: 0 is air, 1 is a cell the bot had not loaded. */
	palette: string[];
	dims: string[];
	stages: [number, string][];
	track: TrackRow[];
	frames: Frame[];
};

/** A recording the site holds: the bot of an open bot-failure issue's case (static/data/replay/index.json). */
export type ReplayEntry = {
	issue: number;
	title: string;
	run: string;
	bot: string;
	seed: string;
	/** The last stage the bot reached and the ticks it ran, as the issue says them. */
	reached: string;
	ticks: number;
};
export type ReplayIndex = ReplayEntry[];

export const AIR = 0;
export const UNLOADED = 1;

/** A frame's cube, one palette index a cell. */
export type Cube = { cells: Uint16Array; side: number; height: number; x0: number; y0: number; z0: number };

export const cubeOf = (v: View, f: Frame): Cube => {
	const side = 2 * v.radius + 1;
	const height = v.below + v.above + 1;
	const cells = new Uint16Array(side * side * height);
	let at = 0;
	for (let i = 0; i + 1 < f.rle.length && at < cells.length; i += 2) {
		const end = Math.min(cells.length, at + f.rle[i + 1]);
		cells.fill(f.rle[i], at, end);
		at = end;
	}
	// A cube cut short reads as not loaded, never as air.
	if (at < cells.length) cells.fill(UNLOADED, at);
	return { cells, side, height, x0: f.c[0] - v.radius, y0: f.c[1] - v.below, z0: f.c[2] - v.radius };
};

/** The palette index at a world cell, or `UNLOADED` outside the cube. */
export const cellAt = (c: Cube, x: number, y: number, z: number): number => {
	const dx = x - c.x0, dy = y - c.y0, dz = z - c.z0;
	if (dx < 0 || dz < 0 || dy < 0 || dx >= c.side || dz >= c.side || dy >= c.height) return UNLOADED;
	return c.cells[(dy * c.side + dz) * c.side + dx];
};

/** The last index whose ticks are at or before `t` (0 when `t` is before the first). */
export const indexAt = (rows: { length: number }, ticksOf: (i: number) => number, t: number): number => {
	let lo = 0, hi = rows.length - 1;
	while (lo < hi) {
		const mid = (lo + hi + 1) >> 1;
		if (ticksOf(mid) <= t) lo = mid;
		else hi = mid - 1;
	}
	return lo;
};

// Blocks a body walks through: drawn as the floor under them with a mark, never as a wall.
const THIN = /(^|_)(grass|fern|bush|flower|dandelion|poppy|cornflower|bluet|tulip|orchid|allium|daisy|litter|sapling|torch|lichen|vine|vines|ladder|rail|button|lever|sign|carpet|snow|mushroom|roots|sprouts|fire|portal|sugar_cane|wheat|seagrass|kelp|petals|redstone_wire|tripwire|string|cobweb|dead_bush|lily_pad|pressure_plate|banner|fungus)$/;
export const isThin = (name: string): boolean =>
	THIN.test(name) && name !== 'grass_block' && !name.endsWith('mushroom_block') && name !== 'snow_block';
export const isLiquid = (name: string): boolean => name === 'water' || name === 'lava' || name === 'bubble_column';

// A colour a block: the common ones by name, then by the word they end in, then grey.
const EXACT: Record<string, string> = {
	'?': '#00000000',
	grass_block: '#6a9b4c',
	dirt: '#8a6243',
	coarse_dirt: '#7a573b',
	podzol: '#6b4a2b',
	mud: '#3d3a3e',
	stone: '#8b8b8b',
	cobblestone: '#7a7a7a',
	granite: '#a06f5b',
	diorite: '#c3c3c6',
	andesite: '#8d908f',
	tuff: '#6d6e66',
	deepslate: '#505053',
	cobbled_deepslate: '#4a4a4e',
	gravel: '#8a8380',
	sand: '#dbd3a0',
	red_sand: '#bf6a2a',
	sandstone: '#d6cd94',
	clay: '#a0a6b2',
	water: '#3f76e4',
	lava: '#e8641a',
	obsidian: '#1b1528',
	crying_obsidian: '#2c1050',
	bedrock: '#333333',
	netherrack: '#723232',
	nether_bricks: '#2e171b',
	soul_sand: '#51402f',
	soul_soil: '#4c3a2e',
	basalt: '#4b4b4f',
	blackstone: '#2c282e',
	magma_block: '#8f3f1c',
	glowstone: '#c9a45c',
	end_stone: '#dcdea4',
	crafting_table: '#a9713a',
	furnace: '#5f5f5f',
	chest: '#a8742a',
	ladder: '#9c7a45',
	torch: '#ffd34d',
	nether_portal: '#8a3fd1',
	end_portal: '#10182a',
	end_portal_frame: '#5a7a66',
	fire: '#ff9a1f',
	spawner: '#23364a',
	snow: '#f2f6f6',
	snow_block: '#f2f6f6',
	ice: '#9dbcf5',
	packed_ice: '#8cb0f0',
	terracotta: '#985e43',
	bee_nest: '#c79a3c',
	glow_lichen: '#70837a'
};
const ORES: [string, string][] = [
	['coal', '#2b2b2b'],
	['iron', '#d8af93'],
	['copper', '#e0734d'],
	['gold', '#f5d23d'],
	['redstone', '#e01f1f'],
	['lapis', '#2a52c4'],
	['diamond', '#4de0d6'],
	['emerald', '#17c24f'],
	['quartz', '#e8e1d6']
];
const BY_END: [RegExp, string][] = [
	[/_leaves$/, '#3f7a35'],
	[/_(log|wood|stem|hyphae)$/, '#6b5133'],
	[/_planks$/, '#b08d57'],
	[/terracotta$/, '#985e43'],
	[/_(stairs|slab|wall|bricks)$/, '#77777b'],
	[/(grass|fern|bush|litter)$/, '#7fae58'],
	[/(dandelion|poppy|cornflower|bluet|tulip|orchid|allium|daisy|petals)$/, '#d8c84a']
];

export const colorOf = (name: string): string => {
	const exact = EXACT[name];
	if (exact) return exact;
	if (name.endsWith('_ore')) return ORES.find(([o]) => name.includes(o))?.[1] ?? '#9a9a9a';
	return BY_END.find(([re]) => re.test(name))?.[1] ?? '#9a8f9c';
};

/** An ore's own colour, so the page can dot it on its stone; null for anything else. */
export const oreOf = (name: string): { stone: string; dot: string } | null => {
	if (!name.endsWith('_ore')) return null;
	const stone = name.startsWith('deepslate_') ? EXACT.deepslate : name.startsWith('nether_') ? EXACT.netherrack : EXACT.stone;
	return { stone, dot: colorOf(name) };
};

const HOSTILE = new Set([
	'Zombie', 'Skeleton', 'Creeper', 'Spider', 'CaveSpider', 'Enderman', 'Witch', 'Drowned', 'Husk', 'Stray', 'Bogged', 'Slime',
	'Phantom', 'Pillager', 'Vindicator', 'Blaze', 'Ghast', 'MagmaCube', 'WitherSkeleton', 'Piglin', 'PiglinBrute', 'Hoglin',
	'ZombifiedPiglin', 'ZombieVillager', 'Silverfish', 'Endermite', 'EnderDragon', 'Shulker', 'Guardian', 'Ravager', 'Evoker',
	'Vex', 'Zoglin', 'Breeze', 'Creaking'
]);
const THINGS = new Set(['Item', 'Arrow', 'ExperienceOrb', 'FallingBlock', 'EnderPearl', 'EyeOfEnder', 'Tnt', 'SmallFireball', 'Fireball']);
export type EntityClass = 'hostile' | 'player' | 'thing' | 'animal';
export const entityClass = (kind: string): EntityClass =>
	HOSTILE.has(kind) ? 'hostile' : kind === 'Player' ? 'player' : THINGS.has(kind) ? 'thing' : 'animal';

/** "CookedBeef" and "iron_kit" as words. */
export const words = (s: string): string =>
	s
		.replace(/_/g, ' ')
		.replace(/([a-z0-9])([A-Z])/g, '$1 $2')
		.toLowerCase();

/** Server ticks as game time from the recording's start: "12:34". */
export const clock = (ticks: number): string => {
	const s = Math.floor(ticks / 20);
	return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
};

/** A column of the map, as the bot would meet it at its own level. */
export type Col = {
	/** wall: a block at its head; step: one at its feet only; floor and liquid: under it; pit: nothing within reach. */
	kind: 'wall' | 'step' | 'floor' | 'liquid' | 'pit';
	color: string;
	/** Blocks down from the bot's floor to this column's top (0: level with it). */
	drop: number;
	/** An ore's colour, dotted on its stone. */
	dot: string | null;
	/** Something thin stands at its feet (grass, a torch, a ladder). */
	thin: boolean;
	/** Frames since it was seen (0: the frame shown). */
	age: number;
};

/** Frames the map keeps: two minutes at a frame every 100 ticks. */
const KEPT = 24;

const columnOf = (v: View, c: Cube, x: number, z: number, cy: number, age: number): Col | null => {
	const name = (i: number) => v.palette[i] ?? 'unknown';
	const solid = (i: number) => i !== AIR && i !== UNLOADED && !isThin(name(i)) && !isLiquid(name(i));
	const feet = cellAt(c, x, cy, z);
	const head = cellAt(c, x, cy + 1, z);
	if (feet === UNLOADED && head === UNLOADED) return null;
	const thin = feet !== AIR && feet !== UNLOADED && isThin(name(feet));
	const block = (i: number, kind: Col['kind'], drop: number): Col => {
		const ore = oreOf(name(i));
		return { kind, color: ore?.stone ?? colorOf(name(i)), drop, dot: ore?.dot ?? null, thin, age };
	};
	if (solid(head)) return block(head, 'wall', 0);
	if (solid(feet)) return block(feet, 'step', 0);
	if (isLiquid(name(feet))) return block(feet, 'liquid', 0);
	if (isLiquid(name(head))) return block(head, 'liquid', 0);
	for (let y = cy - 1; y >= c.y0; y--) {
		const i = cellAt(c, x, y, z);
		if (i === AIR || (i !== UNLOADED && isThin(name(i)))) continue;
		if (i === UNLOADED) return null;
		return block(i, isLiquid(name(i)) ? 'liquid' : 'floor', cy - 1 - y);
	}
	return { kind: 'pit', color: '#08080a', drop: v.below, dot: null, thin, age };
};

/** The map at a frame, keyed "x,z": that frame's columns over those of the two minutes before it. */
export const columnsAt = (v: View, fi: number): Map<string, Col> => {
	const out = new Map<string, Col>();
	const now = v.frames[fi];
	if (!now) return out;
	for (let i = Math.max(0, fi - KEPT + 1); i <= fi; i++) {
		const f = v.frames[i];
		// Older frames only where the bot was near this level: another floor of a cave is not this one.
		if (i !== fi && Math.abs(f.c[1] - now.c[1]) > 3) continue;
		const c = cubeOf(v, f);
		for (let z = c.z0; z < c.z0 + c.side; z++)
			for (let x = c.x0; x < c.x0 + c.side; x++) {
				const col = columnOf(v, c, x, z, f.c[1], fi - i);
				if (col) out.set(`${x},${z}`, col);
			}
	}
	return out;
};
