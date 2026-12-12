<script lang="ts">
	// One bot's recording, played: a map from above cut at the bot's head, a section through it,
	// and what it held, as the `view` binary rendered them (crates/replay/src/bin/view.rs).
	import { onMount } from 'svelte';
	import {
		AIR,
		UNLOADED,
		cellAt,
		clock,
		colorOf,
		columnsAt,
		cubeOf,
		entityClass,
		indexAt,
		isLiquid,
		isThin,
		oreOf,
		words,
		type View
	} from './replay';

	let { view, start = null }: { view: View; start?: number | null } = $props();

	// One recording a player: the page mounts a new one for another bot ({#key} in routes/replay).
	// svelte-ignore state_referenced_locally
	const track = view.track;
	// svelte-ignore state_referenced_locally
	const frames = view.frames;
	const t0 = track[0]?.[0] ?? 0;
	const t1 = track.at(-1)?.[0] ?? 0;
	// The page opens two minutes before the end: a stuck bot's last minutes are the ones to watch.
	const LAST = 2400;
	const clamp = (x: number) => Math.min(t1, Math.max(t0, x));

	// svelte-ignore state_referenced_locally
	let t = $state(clamp(start ?? t1 - LAST));
	let playing = $state(false);
	let speed = $state(4);

	// ---- where the bot is at t ----
	const ti = $derived(indexAt(track, (i) => track[i][0], t));
	const fi = $derived(indexAt(frames, (i) => frames[i].t, t));
	const here = $derived.by(() => {
		const a = track[ti];
		const b = track[Math.min(ti + 1, track.length - 1)];
		// A jump (a death, a portal) is never drawn as a glide.
		const far = Math.abs(b[1] - a[1]) + Math.abs(b[2] - a[2]) + Math.abs(b[3] - a[3]) > 30 || a[7] !== b[7];
		const k = b[0] > a[0] && !far ? Math.min(1, Math.max(0, (t - a[0]) / (b[0] - a[0]))) : 0;
		const mix = (i: number) => a[i] + (b[i] - a[i]) * k;
		return { x: mix(1), y: mix(2), z: mix(3), yaw: a[4], health: a[5], food: a[6], dim: view.dims[a[7]] ?? '' };
	});
	const stage = $derived(view.stages.filter(([at]) => at <= t).at(-1)?.[1] ?? null);
	const inv = $derived.by(() => {
		for (let i = fi; i >= 0; i--) {
			const held = frames[i]?.inv;
			if (held) return Object.entries(held).sort((a, b) => a[0].localeCompare(b[0]));
		}
		return [];
	});
	const near = $derived.by(() => {
		const f = frames[fi];
		if (!f) return [];
		const [cx, cy, cz] = f.c;
		return f.e
			.map(([kind, x, y, z]) => ({ kind, x, y, z, d: Math.hypot(x - cx - 0.5, y - cy, z - cz - 0.5) }))
			.sort((a, b) => a.d - b.d);
	});

	// ---- the map: each column as the bot would meet it, from the last two minutes of frames ----
	const name = (i: number) => view.palette[i] ?? 'unknown';
	const cube = $derived(frames[fi] ? cubeOf(view, frames[fi]) : null);
	const columns = $derived(columnsAt(view, fi));

	// ---- drawing ----
	const VIEW = 27; // cells across the map
	const CELL = 20; // CSS pixels a cell
	const SIZE = VIEW * CELL;
	const SCELL = 20;
	let mapEl: HTMLCanvasElement | undefined = $state();
	let sideEl: HTMLCanvasElement | undefined = $state();

	const shade = (hex: string, k: number) => {
		const n = parseInt(hex.slice(1, 7), 16);
		const ch = (s: number) => Math.round(Math.min(255, ((n >> s) & 255) * k));
		return `rgb(${ch(16)},${ch(8)},${ch(0)})`;
	};
	const ENTITY = { hostile: '#ff4d3d', player: '#ffffff', thing: '#f2d14b', animal: '#7fd67f' } as const;

	const prepare = (el: HTMLCanvasElement, w: number, h: number) => {
		const dpr = window.devicePixelRatio || 1;
		if (el.width !== Math.round(w * dpr) || el.height !== Math.round(h * dpr)) {
			el.width = Math.round(w * dpr);
			el.height = Math.round(h * dpr);
		}
		const g = el.getContext('2d');
		if (!g) return null;
		g.setTransform(dpr, 0, 0, dpr, 0, 0);
		g.clearRect(0, 0, w, h);
		return g;
	};

	const drawMap = () => {
		if (!mapEl) return;
		const g = prepare(mapEl, SIZE, SIZE);
		if (!g) return;
		const { x: px, z: pz } = here;
		g.fillStyle = '#15151a';
		g.fillRect(0, 0, SIZE, SIZE);
		const sx = (x: number) => (x - px) * CELL + SIZE / 2;
		const sz = (z: number) => (z - pz) * CELL + SIZE / 2;
		const half = Math.ceil(VIEW / 2) + 1;
		g.font = '10px ui-monospace, monospace';
		g.textAlign = 'center';
		g.textBaseline = 'middle';
		for (let z = Math.floor(pz) - half; z <= Math.floor(pz) + half; z++)
			for (let x = Math.floor(px) - half; x <= Math.floor(px) + half; x++) {
				const col = columns.get(`${x},${z}`);
				if (!col) continue;
				const X = Math.round(sx(x)), Z = Math.round(sz(z));
				const w = Math.round(sx(x + 1)) - X, h = Math.round(sz(z + 1)) - Z;
				// Seen a while ago: fainter.
				g.globalAlpha = col.age === 0 ? 1 : Math.max(0.35, 0.8 - col.age * 0.02);
				const depth = col.kind === 'floor' || col.kind === 'liquid' ? Math.max(0.4, 1 - 0.13 * col.drop) : 1;
				g.fillStyle = col.kind === 'pit' ? col.color : shade(col.color, col.kind === 'wall' ? 0.62 : col.kind === 'step' ? 0.85 : depth);
				g.fillRect(X, Z, w, h);
				if (col.kind === 'wall' || col.kind === 'step') {
					// A block in the way: a full wall is edged dark, a one-block step light.
					g.strokeStyle = col.kind === 'wall' ? 'rgba(0,0,0,0.7)' : 'rgba(255,255,255,0.45)';
					g.lineWidth = 2;
					g.strokeRect(X + 1, Z + 1, w - 2, h - 2);
				}
				if (col.dot) {
					g.fillStyle = col.dot;
					g.fillRect(X + w / 2 - 3, Z + h / 2 - 3, 6, 6);
				} else if (col.thin) {
					g.fillStyle = 'rgba(255,255,255,0.35)';
					g.fillRect(X + w / 2 - 1, Z + h / 2 - 1, 3, 3);
				} else if (col.kind === 'pit' || col.drop >= 2) {
					g.fillStyle = 'rgba(255,255,255,0.75)';
					g.fillText(col.kind === 'pit' ? '↓' : `${col.drop}`, X + w / 2, Z + h / 2 + 1);
				}
			}
		g.globalAlpha = 1;

		// The last minute's path.
		g.beginPath();
		let pen = false;
		for (let i = Math.max(0, ti - 60); i <= ti; i++) {
			const r = track[i];
			const jump = i > 0 && (r[7] !== track[i - 1][7] || Math.abs(r[1] - track[i - 1][1]) + Math.abs(r[3] - track[i - 1][3]) > 30);
			if (!pen || jump) g.moveTo(sx(r[1]), sz(r[3]));
			else g.lineTo(sx(r[1]), sz(r[3]));
			pen = true;
		}
		if (pen) g.lineTo(SIZE / 2, SIZE / 2);
		g.strokeStyle = 'rgba(255,255,255,0.8)';
		g.lineWidth = 1.5;
		g.stroke();

		// Mobs and dropped items, as the last frame saw them.
		for (const e of frames[fi]?.e ?? []) {
			const cls = entityClass(e[0]);
			const X = sx(e[1]), Z = sz(e[3]);
			g.fillStyle = ENTITY[cls];
			g.strokeStyle = '#000';
			g.lineWidth = 1;
			if (cls === 'thing') {
				g.fillRect(X - 3, Z - 3, 6, 6);
				g.strokeRect(X - 3, Z - 3, 6, 6);
				continue;
			}
			g.beginPath();
			g.arc(X, Z, 6, 0, Math.PI * 2);
			g.fill();
			g.stroke();
			g.fillStyle = '#000';
			g.fillText(e[0][0], X, Z + 1);
		}

		// The bot: an arrow the way it faces (yaw 0 is south, 90 west).
		const a = (here.yaw * Math.PI) / 180;
		const dx = -Math.sin(a), dz = Math.cos(a);
		const c = SIZE / 2;
		g.beginPath();
		g.moveTo(c + dx * 9, c + dz * 9);
		g.lineTo(c - dx * 6 - dz * 6, c - dz * 6 + dx * 6);
		g.lineTo(c - dx * 6 + dz * 6, c - dz * 6 - dx * 6);
		g.closePath();
		g.fillStyle = '#35c7ff';
		g.strokeStyle = '#000';
		g.lineWidth = 1.5;
		g.fill();
		g.stroke();

		g.fillStyle = 'rgba(255,255,255,0.7)';
		g.fillText('N', SIZE / 2, 9);
	};

	const drawSide = () => {
		if (!sideEl || !cube) return;
		const w = cube.side * SCELL, h = cube.height * SCELL;
		const g = prepare(sideEl, w, h);
		if (!g) return;
		g.fillStyle = '#15151a';
		g.fillRect(0, 0, w, h);
		// The row of cells the bot stands in, looked at from the south: west is left, up is up.
		const z = Math.floor(here.z);
		const top = cube.y0 + cube.height;
		for (let y = cube.y0; y < top; y++)
			for (let x = cube.x0; x < cube.x0 + cube.side; x++) {
				const i = cellAt(cube, x, y, z);
				if (i === AIR) continue;
				const X = (x - cube.x0) * SCELL, Y = (top - 1 - y) * SCELL;
				if (i === UNLOADED) {
					g.fillStyle = '#2a2a30';
					g.fillRect(X, Y, SCELL, SCELL);
					continue;
				}
				const n = name(i);
				const ore = oreOf(n);
				g.globalAlpha = isThin(n) ? 0.45 : 1;
				g.fillStyle = shade(ore?.stone ?? colorOf(n), 0.9);
				g.fillRect(X, Y, SCELL, SCELL);
				g.globalAlpha = 1;
				if (ore) {
					g.fillStyle = ore.dot;
					g.fillRect(X + SCELL / 2 - 3, Y + SCELL / 2 - 3, 6, 6);
				}
			}
		// The bot: 0.6 wide, 1.8 tall, feet at its y.
		const bx = (here.x - cube.x0) * SCELL, by = (top - here.y) * SCELL;
		g.fillStyle = '#35c7ff';
		g.strokeStyle = '#000';
		g.lineWidth = 1.5;
		g.fillRect(bx - 0.3 * SCELL, by - 1.8 * SCELL, 0.6 * SCELL, 1.8 * SCELL);
		g.strokeRect(bx - 0.3 * SCELL, by - 1.8 * SCELL, 0.6 * SCELL, 1.8 * SCELL);
	};

	$effect(() => {
		drawMap();
		drawSide();
	});

	// ---- playing ----
	onMount(() => {
		let last = 0;
		let raf = requestAnimationFrame(function tick(now) {
			if (playing && last) {
				// 20 server ticks a second.
				t = clamp(t + ((now - last) / 50) * speed);
				if (t >= t1) playing = false;
			}
			last = now;
			raf = requestAnimationFrame(tick);
		});
		return () => cancelAnimationFrame(raf);
	});
	const jump = (by: number) => (t = clamp(t + by));
	const toggle = () => {
		if (!playing && t >= t1) t = t0;
		playing = !playing;
	};
	const key = (e: KeyboardEvent) => {
		if (e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
		if (e.key === ' ') {
			e.preventDefault();
			toggle();
		} else if (e.key === 'ArrowLeft') jump(e.shiftKey ? -1200 : -100);
		else if (e.key === 'ArrowRight') jump(e.shiftKey ? 1200 : 100);
	};

	// The health line over the whole recording, for the bar under the slider.
	const span = Math.max(1, t1 - t0);
	const healthLine = (() => {
		const step = Math.max(1, Math.floor(track.length / 600));
		const pts: string[] = [];
		for (let i = 0; i < track.length; i += step) {
			const hp = track[i][5];
			if (hp < 0) continue;
			pts.push(`${(((track[i][0] - t0) / span) * 1000).toFixed(1)},${(20 - Math.min(20, hp)).toFixed(1)}`);
		}
		return pts.join(' ');
	})();
	const num = (x: number) => (x < 0 ? '–' : `${x}`);
</script>

<svelte:window onkeydown={key} />

<div class="player">
	<div class="stage">
		<canvas bind:this={mapEl} class="map" style="aspect-ratio: 1" aria-label="The blocks round the bot, from above"></canvas>
		<p class="legend">
			From above, cut at the bot's head: a dark-edged cell is a wall, a light-edged one a block to step onto, a number how far the floor
			drops. Fainter cells were seen up to two minutes ago.
			<span class="key"><i style="background: #ff4d3d"></i>hostile</span>
			<span class="key"><i style="background: #7fd67f"></i>animal</span>
			<span class="key"><i style="background: #f2d14b; border-radius: 0"></i>item</span>
		</p>
		{#if cube}
			<canvas bind:this={sideEl} class="side" style="aspect-ratio: {cube.side} / {cube.height}" aria-label="A section through the bot, west to east"></canvas>
			<p class="legend">A section through the bot's row, west on the left: what is over its head and under its feet.</p>
		{/if}
	</div>

	<aside>
		<div class="clock">{clock(t - t0)} <span>of {clock(t1 - t0)}</span></div>
		<dl>
			<dt>Reached</dt>
			<dd>{stage ? words(stage) : 'nothing yet'}</dd>
			<dt>At</dt>
			<dd>{Math.floor(here.x)}, {Math.floor(here.y)}, {Math.floor(here.z)} <span class="quiet">{here.dim.replace('minecraft:', '')}</span></dd>
			<dt>Health</dt>
			<dd class:low={here.health >= 0 && here.health <= 8}>{num(here.health)} / 20</dd>
			<dt>Food</dt>
			<dd class:low={here.food >= 0 && here.food <= 6}>{num(here.food)} / 20</dd>
		</dl>

		<h3>Near it</h3>
		{#if near.length}
			<ul class="near">
				{#each near.slice(0, 8) as e}
					<li><i style="background: {ENTITY[entityClass(e.kind)]}"></i>{words(e.kind)} <span class="quiet">{e.d.toFixed(0)} m</span></li>
				{/each}
			</ul>
		{:else}
			<p class="quiet">nothing within 16 blocks</p>
		{/if}

		<h3>Holding</h3>
		{#if inv.length}
			<ul class="inv">
				{#each inv as [item, count]}
					<li>{words(item)}{#if count > 1}<b>{count}</b>{/if}</li>
				{/each}
			</ul>
		{:else}
			<p class="quiet">nothing</p>
		{/if}
	</aside>

	<div class="controls">
		<div class="bar">
			<div class="marks">
				{#each view.stages as [at, s]}
					<button class="mark" style="left: {((at - t0) / span) * 100}%" title="{words(s)} at {clock(at - t0)}" onclick={() => (t = clamp(at))} aria-label="Go to {words(s)}"></button>
				{/each}
			</div>
			<svg viewBox="0 0 1000 20" preserveAspectRatio="none" class="health" aria-hidden="true">
				<polyline points={healthLine} fill="none" stroke="var(--bad)" stroke-width="1.5" vector-effect="non-scaling-stroke" />
			</svg>
			<input type="range" min={t0} max={t1} step="20" bind:value={t} aria-label="Time in the recording" />
		</div>
		<div class="buttons">
			<button onclick={() => jump(-1200)} title="Back a minute (shift ←)">−1 min</button>
			<button onclick={() => jump(-100)} title="Back 5 seconds (←)">−5 s</button>
			<button class="play" onclick={toggle} title="Space">{playing ? 'Pause' : 'Play'}</button>
			<button onclick={() => jump(100)} title="On 5 seconds (→)">+5 s</button>
			<button onclick={() => jump(1200)} title="On a minute (shift →)">+1 min</button>
			<label>
				speed
				<select bind:value={speed}>
					{#each [1, 4, 16, 60] as s}<option value={s}>{s}×</option>{/each}
				</select>
			</label>
			<button onclick={() => (t = clamp(t1 - LAST))}>Last 2 minutes</button>
			<span class="quiet">tick {Math.round(t)}</span>
		</div>
		<p class="legend">The red line is its health; the marks are the stages it reached. The blocks, mobs and items update every {view.every / 20} seconds, the bot every second.</p>
	</div>
</div>

<style>
	.player {
		display: grid;
		grid-template-columns: minmax(0, 540px) minmax(200px, 1fr);
		gap: 16px 24px;
		align-items: start;
	}
	canvas {
		width: 100%;
		height: auto;
		display: block;
		border-radius: 10px;
		border: 1px solid var(--line);
		background: #15151a;
	}
	.side {
		margin-top: 12px;
		max-width: 340px;
	}
	.legend {
		font-size: 0.8rem;
		color: var(--quiet);
		margin: 6px 0 0;
	}
	.key {
		white-space: nowrap;
		margin-left: 6px;
	}
	i {
		display: inline-block;
		width: 9px;
		height: 9px;
		border-radius: 50%;
		margin-right: 5px;
		border: 1px solid rgba(0, 0, 0, 0.5);
	}
	aside {
		background: var(--card);
		border: 1px solid var(--line);
		border-radius: 12px;
		padding: 14px 16px;
	}
	.clock {
		font-size: 1.8rem;
		font-weight: 700;
		font-variant-numeric: tabular-nums;
	}
	.clock span,
	.quiet {
		color: var(--quiet);
		font-size: 0.85rem;
		font-weight: 400;
	}
	dl {
		display: grid;
		grid-template-columns: auto 1fr;
		gap: 2px 12px;
		margin: 8px 0 0;
		font-size: 0.9rem;
	}
	dt {
		color: var(--quiet);
	}
	dd {
		margin: 0;
		font-variant-numeric: tabular-nums;
	}
	.low {
		color: var(--bad);
		font-weight: 700;
	}
	h3 {
		font-size: 0.75rem;
		text-transform: uppercase;
		letter-spacing: 0.08em;
		color: var(--quiet);
		margin: 16px 0 6px;
	}
	ul {
		list-style: none;
		padding: 0;
		margin: 0;
		font-size: 0.85rem;
	}
	.inv {
		display: flex;
		flex-wrap: wrap;
		gap: 4px;
	}
	.inv li {
		border: 1px solid var(--line);
		border-radius: 6px;
		padding: 1px 7px;
	}
	.inv b {
		margin-left: 5px;
	}
	.controls {
		grid-column: 1 / -1;
	}
	.bar {
		position: relative;
	}
	.marks {
		position: relative;
		height: 12px;
	}
	.mark {
		position: absolute;
		top: 0;
		width: 8px;
		height: 12px;
		margin-left: -4px;
		padding: 0;
		border: 0;
		border-radius: 2px;
		background: var(--good);
		cursor: pointer;
	}
	.health {
		display: block;
		width: 100%;
		height: 22px;
		background: var(--track);
		border-radius: 4px;
	}
	input[type='range'] {
		width: 100%;
		margin: 6px 0 0;
	}
	.buttons {
		display: flex;
		flex-wrap: wrap;
		gap: 6px;
		align-items: center;
		margin-top: 8px;
		font-size: 0.9rem;
	}
	button:not(.mark),
	select {
		font: inherit;
		color: var(--ink);
		background: var(--card);
		border: 1px solid var(--line);
		border-radius: 8px;
		padding: 4px 10px;
		cursor: pointer;
	}
	button.play {
		background: var(--ink);
		color: var(--bg);
		border-color: var(--ink);
		min-width: 72px;
		font-weight: 600;
	}
	@media (max-width: 720px) {
		.player {
			grid-template-columns: 1fr;
		}
	}
</style>
