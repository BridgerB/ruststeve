// A colour for every block name, good enough to tell stone from ore from water at a glance.
// Exact names first, then patterns, then a muted colour made from the name.
const EXACT: Record<string, string> = {
	stone: '#8a8a8a',
	cobblestone: '#7a7a7a',
	deepslate: '#4d4d52',
	cobbled_deepslate: '#56565c',
	tuff: '#6e6f66',
	granite: '#9a6b58',
	diorite: '#bdbdbd',
	andesite: '#8c8f8c',
	dirt: '#7a5536',
	coarse_dirt: '#6b4a30',
	grass_block: '#5d9a3c',
	podzol: '#6a4a25',
	gravel: '#857f7c',
	sand: '#dccf9c',
	red_sand: '#b5622a',
	sandstone: '#d6c890',
	clay: '#a0a6b3',
	bedrock: '#2b2b2b',
	water: '#3f76e4',
	lava: '#f2761b',
	obsidian: '#1c1429',
	netherrack: '#6f2f2f',
	nether_bricks: '#2f171c',
	soul_sand: '#4f3d30',
	soul_soil: '#4b392e',
	basalt: '#4c4c50',
	blackstone: '#2c282e',
	magma_block: '#9a4a1a',
	glowstone: '#d9b25f',
	end_stone: '#dcdc9f',
	crafting_table: '#b07a3e',
	furnace: '#5e5e5e',
	chest: '#a8742a',
	torch: '#ffd75e',
	snow: '#f3f7f7',
	snow_block: '#f3f7f7',
	ice: '#9fc0f5',
	packed_ice: '#8fb0ea',
	dripstone_block: '#86634f',
	pointed_dripstone: '#86634f',
	calcite: '#dfe0dc',
	smooth_basalt: '#48484c',
	amethyst_block: '#8561c0',
	moss_block: '#5a6f2c',
	mud: '#3c3a3e',
	spawner: '#1b2a3a',
	nether_portal: '#8a3ff0',
	fire: '#ff9a2e',
	cobweb: '#e4e9ec',
	rail: '#8d7b5a'
};

const PATTERNS: [RegExp, string][] = [
	[/coal_ore$/, '#3a3a3a'],
	[/iron_ore$|^raw_iron_block$/, '#d8a47f'],
	[/copper_ore$|^raw_copper_block$/, '#c6764f'],
	[/gold_ore$|^raw_gold_block$/, '#f2d24a'],
	[/redstone_ore$/, '#d32f2f'],
	[/lapis_ore$/, '#2f55c8'],
	[/diamond_ore$/, '#5fe0d8'],
	[/emerald_ore$/, '#2fc062'],
	[/quartz_ore$/, '#d9cfc4'],
	[/_log$|_wood$|_stem$|_hyphae$/, '#6b5232'],
	[/_planks$|_stairs$|_slab$|_fence|_door$|_trapdoor$/, '#a8823f'],
	[/_leaves$/, '#3f7a2a'],
	[/terracotta$/, '#a05a3a'],
	[/concrete|wool$/, '#b9b9b9'],
	[/grass$|fern$|bush$|^vine$|kelp|seagrass|lily|flower|dandelion|poppy|tulip|orchid|allium|azure|daisy|sugar_cane|bamboo|cactus|moss_carpet|sapling/, '#63a343'],
	[/glass/, '#c8e6ee'],
	[/bricks/, '#77706a'],
	[/nylium/, '#7a2f3f']
];

const cache = new Map<string, string>();

export const colorOf = (name: string): string => {
	const hit = cache.get(name);
	if (hit) return hit;
	let c = EXACT[name] ?? PATTERNS.find(([re]) => re.test(name))?.[1];
	if (!c) {
		let h = 0;
		for (const ch of name) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
		c = `hsl(${h % 360} 22% 52%)`;
	}
	cache.set(name, c);
	return c;
};

// Blocks drawn see-through, so what is behind them still shows.
export const isFluid = (name: string) => name === 'water' || name === 'lava';
// Blocks that fill no cell: drawn as a small mark on the floor, not a cube.
export const isThin = (name: string) =>
	/torch|grass$|fern$|flower|dandelion|poppy|sapling|rail|cobweb|pointed_dripstone|fire|vine|seagrass|kelp|snow$|carpet|button|sign|ladder|mushroom$|dead_bush|sugar_cane/.test(name) && !/grass_block/.test(name);
