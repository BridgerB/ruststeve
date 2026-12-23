// A clip: the last minutes of one bot's run, written by `replay`'s `clip` binary
// (crates/replay/src/bin/clip.rs) and kept gzipped on the repository's `clips` branch.

// [id, kind, x, y, z, vx, vy, vz]
export type ClipEntity = [number, string, number, number, number, number, number, number];
export type ClipFrame = {
	t: number;
	p: [number, number, number];
	yaw: number;
	pitch: number;
	h: number;
	f: number;
	fire: boolean;
	main: string | null;
	off: string | null;
	arm: (string | null)[];
	c: [number, number, number];
	e: ClipEntity[];
	rle?: number[];
	inv?: Record<string, number>;
};
export type ClipEvent = [number, 'note' | 'fact' | 'act', string];
export type Clip = {
	clip: number;
	bot: string;
	commit: string;
	from: number;
	to: number;
	run_end: number;
	still_from: number | null;
	every: number;
	radius: number;
	below: number;
	above: number;
	palette: string[];
	dims: string[];
	stages: [number, string][];
	// [ticks, x, y, z, yaw, health, food, dimension index]
	track: [number, number, number, number, number, number, number, number][];
	events: ClipEvent[];
	frames: ClipFrame[];
};

// Where clips are read from: a data-only branch, so a new clip needs no site build.
export const CLIPS = 'https://raw.githubusercontent.com/BridgerB/ruststeve/clips';

export const loadClip = async (id: string): Promise<Clip> => {
	if (!/^[a-z0-9-]+$/.test(id)) throw new Error('no such clip');
	const res = await fetch(`${CLIPS}/${id}.json.gz`);
	if (!res.ok || !res.body) throw new Error(`no clip ${id} (${res.status})`);
	// raw.githubusercontent serves the file as it is: unpack it here.
	return (await new Response(res.body.pipeThrough(new DecompressionStream('gzip'))).json()) as Clip;
};

// A frame's run-length cells, unpacked: palette indexes, y up, then z, then x.
export const unpack = (rle: number[], size: number): Uint16Array => {
	const out = new Uint16Array(size);
	let o = 0;
	for (let i = 0; i + 1 < rle.length; i += 2) {
		out.fill(rle[i], o, o + rle[i + 1]);
		o += rle[i + 1];
	}
	return out;
};

// Mobs that hurt: drawn red. Everything else alive is drawn grey-green; things are small marks.
const HOSTILE = new Set([
	'zombie', 'husk', 'drowned', 'zombie_villager', 'skeleton', 'stray', 'bogged', 'parched', 'creeper', 'spider',
	'cave_spider', 'enderman', 'witch', 'pillager', 'vindicator', 'evoker', 'ravager', 'phantom', 'slime', 'silverfish',
	'warden', 'piglin', 'piglin_brute', 'hoglin', 'zoglin', 'zombified_piglin', 'magma_cube', 'ghast', 'blaze',
	'wither_skeleton', 'endermite', 'shulker', 'guardian', 'elder_guardian', 'ender_dragon', 'breeze', 'creaking'
]);
const SHOT = new Set(['arrow', 'spectral_arrow', 'trident', 'small_fireball', 'fireball', 'dragon_fireball', 'shulker_bullet', 'wind_charge', 'potion', 'splash_potion']);
const THING = new Set(['item', 'experience_orb', 'falling_block', 'tnt', 'boat', 'oak_boat', 'minecart', 'item_frame', 'painting', 'eye_of_ender', 'ender_pearl', 'end_crystal', 'area_effect_cloud', 'marker', 'text_display', 'block_display', 'item_display', 'interaction', 'lightning_bolt', 'fishing_bobber']);
export type Sort = 'hostile' | 'shot' | 'thing' | 'animal';
export const sortOf = (kind: string): Sort => (HOSTILE.has(kind) ? 'hostile' : SHOT.has(kind) ? 'shot' : THING.has(kind) ? 'thing' : 'animal');

// An event that is the bot being hurt.
export const isHit = (e: ClipEvent) => e[1] === 'fact' && e[2].startsWith('hit ');

// What the bot is trying to do, in a person's words, from its planner's note. A note reads
// "what (why)"; the last bracket is often the task's name. The first rule that fits wins.
const TASKS: Record<string, string> = {
	defend: 'Defending itself', eat: 'Eating', stairs: 'Digging stairs', dig: 'Digging', 'walk-to-log': 'Going to a tree', explore: 'Looking around for something',
	hunt: 'Hunting an animal for food', craft: 'Crafting', smelt: 'Smelting', escape: 'Getting itself out of trouble', cast: 'Building its portal', idle: 'Standing idle: nothing chosen',
	place: 'Placing blocks', scoop: 'Filling a bucket', swim: 'Swimming', sleep: 'Sleeping', walk: 'Walking somewhere', tunnel: 'Tunnelling', bridge: 'Bridging', shelter: 'Sheltering for the night'
};
const RULES: [RegExp, string][] = [
	[/wall placed|line closed|fire wall/, 'Putting a block between itself and the shooter'],
	[/dig.?in|seal|pocket|shelter|hut/, 'Sealing itself in'],
	[/shield/, 'Using its shield'],
	[/retreat|back(ing)? off|flee|run(ning)? (away|from)|standoff/, 'Running away'],
	[/in cover|to cover|cover at|fire hold/, 'Getting behind cover'],
	[/close.?in|strike|blow|fight|attack|swing|crit/, 'Attacking'],
	[/escape.?water|trapped in water|drown|air/, 'Trying not to drown'],
	[/escape.?wall|trapped in wall|in_wall/, 'Digging itself out of a wall'],
	[/lava/, 'Dealing with lava'],
	[/eat|meal|hungry/, 'Eating'],
	[/hunt|animal|meat/, 'Hunting an animal for food'],
	[/stairs? (up|down)|staircase/, 'Digging stairs'],
	[/smelt|furnace|cook/, 'Smelting'],
	[/craft/, 'Crafting'],
	[/log|tree|wood/, 'Getting wood'],
	[/iron|ore|strip/, 'Looking for iron'],
	[/portal|cast|obsidian/, 'Building its portal'],
	[/explor|look(ing)? (for|around)|search/, 'Looking around for something'],
	[/idle|wait|retry/, 'Waiting: nothing it can do was chosen']
];
export const intentOf = (note: string): { doing: string; whom: string } => {
	const text = note.toLowerCase();
	const task = /\(([a-z-]+)\)\s*$/.exec(text)?.[1] ?? '';
	// "Skeleton 2537 at 12.0": the mob the note is about, and how far it is.
	const mob = /([A-Z][A-Za-z]+) \d+ at ([\d.]+)/.exec(note);
	const whom = mob ? `${mob[1].replace(/([a-z])([A-Z])/g, '$1 $2').toLowerCase()}, ${mob[2]} blocks away` : '';
	const rule = RULES.find(([re]) => re.test(text));
	return { doing: rule?.[1] ?? TASKS[task] ?? (task ? `Task: ${task}` : 'Unclear from its notes'), whom };
};
// Whether the off hand's shield is up at a moment: raised by the last "use off hand Shield" and
// not let go since.
export const shieldUpAt = (acts: ClipEvent[], tick: number): boolean => {
	let up = false;
	for (const a of acts) {
		if (a[0] > tick) break;
		if (a[2].startsWith('use off hand Shield')) up = true;
		else if (a[2] === 'stop using') up = false;
	}
	return up;
};
