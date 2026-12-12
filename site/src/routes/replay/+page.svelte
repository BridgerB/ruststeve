<script lang="ts">
	import { base } from '$app/paths';
	import { onMount } from 'svelte';
	import { colorOf, isFluid, isThin } from '$lib/replay/colors';
	import { cellsOf, lastAtOrBefore, type Task } from '$lib/replay/types';

	let { data } = $props();
	const REPO = 'https://github.com/BridgerB/ruststeve';

	// ---- The moment being watched -------------------------------------------------------
	const view = $derived(data.ok ? data.view : null);
	const ledger = $derived(data.ok ? data.ledger : null);
	const firstTick = $derived(view?.track[0]?.[0] ?? 0);
	const lastTick = $derived(view?.track.at(-1)?.[0] ?? 0);
	let tick = $state(0);
	let playing = $state(false);
	let speed = $state(60);
	let roof = $state(false);

	const trackAt = $derived(view ? view.track[lastAtOrBefore(view.track, tick, (r) => r[0])] : null);
	const frameIndex = $derived(view ? lastAtOrBefore(view.frames, tick, (f) => f.t) : 0);
	const frame = $derived(view?.frames[frameIndex] ?? null);
	const side = $derived(view ? 2 * view.radius + 1 : 0);
	const layers = $derived(view ? view.below + view.above + 1 : 0);
	const cells = $derived(frame && view ? cellsOf(frame, side * side * layers) : null);
	// The inventory is written only when it changes: carry the last one forward.
	const invByFrame = $derived.by(() => {
		if (!view) return [];
		let last: Record<string, number> = {};
		return view.frames.map((f) => (last = f.inv ?? last));
	});
	const inv = $derived(Object.entries(invByFrame[frameIndex] ?? {}).sort((a, b) => a[0].localeCompare(b[0])));
	const stage = $derived(view ? (view.stages.filter((s) => s[0] <= tick).at(-1)?.[1] ?? '-') : '-');
	const taskIndex = $derived(ledger ? lastAtOrBefore(ledger.tasks, tick, (t) => t[0]) : 0);
	const task = $derived<Task | null>(ledger?.tasks[taskIndex] ?? null);
	const recent = $derived.by(() => {
		if (!ledger) return [];
		const end = lastAtOrBefore(ledger.log, tick, (l) => l[0]);
		return ledger.log.slice(Math.max(0, end - 9), end + 1).filter((l) => l[0] <= tick);
	});

	const clock = (t: number) => {
		const s = Math.floor(t / 20);
		return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
	};
	const n = (x: number) => x.toLocaleString('en-US');
	const seek = (t: number) => (tick = Math.max(firstTick, Math.min(lastTick, Math.round(t))));
	const stepTask = (d: number) => {
		if (!ledger) return;
		const i = Math.max(0, Math.min(ledger.tasks.length - 1, taskIndex + d));
		seek(ledger.tasks[i][0]);
	};

	// ---- Playing ------------------------------------------------------------------------
	onMount(() => {
		tick = Number(new URLSearchParams(location.search).get('t')) || (data.ok ? (data.meta.jumps[0]?.tick ?? firstTick) : 0);
		let last = performance.now();
		let raf = 0;
		const loop = (now: number) => {
			const dt = (now - last) / 1000;
			last = now;
			// 20 ticks are a second of the game: `speed` times that.
			if (playing) {
				seek(tick + dt * 20 * speed);
				if (tick >= lastTick) playing = false;
			}
			raf = requestAnimationFrame(loop);
		};
		raf = requestAnimationFrame(loop);
		const key = (e: KeyboardEvent) => {
			if (e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
			if (e.key === ' ') {
				playing = !playing;
				e.preventDefault();
			} else if (e.key === 'ArrowRight') seek(tick + (e.shiftKey ? 1200 : 100));
			else if (e.key === 'ArrowLeft') seek(tick - (e.shiftKey ? 1200 : 100));
		};
		window.addEventListener('keydown', key);
		return () => {
			cancelAnimationFrame(raf);
			window.removeEventListener('keydown', key);
		};
	});

	// ---- The world round the bot, drawn as cubes ------------------------------------------
	let iso: HTMLCanvasElement | undefined = $state();
	let cut: HTMLCanvasElement | undefined = $state();
	const HW = 18; // half a cube's width on screen
	const HH = 9; // half its top's height
	const BH = 20; // its side's height
	const ISO_W = 680;
	const ISO_H = 500;

	const poly = (ctx: CanvasRenderingContext2D, pts: number[], fill: string, shade: number, alpha = 1) => {
		ctx.beginPath();
		ctx.moveTo(pts[0], pts[1]);
		for (let i = 2; i < pts.length; i += 2) ctx.lineTo(pts[i], pts[i + 1]);
		ctx.closePath();
		ctx.globalAlpha = alpha;
		ctx.fillStyle = fill;
		ctx.fill();
		if (shade > 0) {
			ctx.fillStyle = `rgba(0,0,0,${shade})`;
			ctx.fill();
		}
		ctx.globalAlpha = 1;
	};

	const prepare = (canvas: HTMLCanvasElement, w: number, h: number) => {
		const dpr = window.devicePixelRatio || 1;
		if (canvas.width !== w * dpr) {
			canvas.width = w * dpr;
			canvas.height = h * dpr;
		}
		const ctx = canvas.getContext('2d')!;
		ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
		ctx.clearRect(0, 0, w, h);
		return ctx;
	};

	$effect(() => {
		if (!iso || !view || !frame || !cells || !trackAt) return;
		const ctx = prepare(iso, ISO_W, ISO_H);
		const r = view.radius;
		const [cx, cy, cz] = frame.c;
		const [, bx, by, bz] = trackAt;
		// The bot's own cell: the cut is made round it, so it is never behind a wall.
		const fx = Math.floor(bx), fy = Math.floor(by), fz = Math.floor(bz);
		const names = view.palette;
		const at = (x: number, y: number, z: number) => {
			const ix = x - (cx - r), iy = y - (cy - view.below), iz = z - (cz - r);
			if (ix < 0 || iz < 0 || iy < 0 || ix >= side || iz >= side || iy >= layers) return 1;
			return cells[(iy * side + iz) * side + ix];
		};
		// Shown: not over the bot's head, and not between the bot and the eye.
		const shown = (x: number, y: number, z: number) => roof || (y <= fy + 1 && !(y >= fy && x - fx + (z - fz) > 0));
		// A cell that holds a whole block, drawn or not.
		const real = (x: number, y: number, z: number) => {
			const i = at(x, y, z);
			return i > 1 && !isFluid(names[i]) && !isThin(names[i]);
		};
		const solid = (x: number, y: number, z: number) => shown(x, y, z) && real(x, y, z);
		// A face the cutaway opened (rock sliced through) is drawn dark, so the open air the
		// bot can really move in stands out from it.
		const CUT = 0.62;
		const ox = ISO_W / 2;
		const oy = ISO_H / 2 + 40;
		const sx = (x: number, z: number) => ox + (x - fx - 0.5 - (z - fz - 0.5)) * HW;
		const sy = (x: number, y: number, z: number) => oy + (x - fx - 0.5 + (z - fz - 0.5)) * HH - (y - fy) * BH;

		for (let y = cy - view.below; y <= cy + view.above; y++) {
			for (let d = -2 * r; d <= 2 * r; d++) {
				for (let x = cx - r; x <= cx + r; x++) {
					const z = cz + d - (x - cx);
					if (z < cz - r || z > cz + r) continue;
					const i = at(x, y, z);
					if (i < 2 || !shown(x, y, z)) continue;
					const name = names[i];
					const col = colorOf(name);
					// The cube's corners on screen: its top's four, then the three below.
					const tx = sx(x, z), ty = sy(x, y + 1, z);
					const top = [tx, ty, tx + HW, ty + HH, tx, ty + 2 * HH, tx - HW, ty + HH];
					if (isThin(name)) {
						ctx.fillStyle = col;
						ctx.fillRect(tx - 3, ty + 2 * HH + BH - HH - 8, 6, 8);
						continue;
					}
					if (isFluid(name)) {
						if (at(x, y + 1, z) !== i) poly(ctx, top.map((v, k) => (k % 2 ? v + 3 : v)), col, 0, 0.6);
						continue;
					}
					if (!solid(x, y + 1, z)) poly(ctx, top, col, real(x, y + 1, z) ? CUT : 0);
					if (!solid(x, y, z + 1)) poly(ctx, [tx - HW, ty + HH, tx, ty + 2 * HH, tx, ty + 2 * HH + BH, tx - HW, ty + HH + BH], col, real(x, y, z + 1) ? CUT + 0.1 : 0.22);
					if (!solid(x + 1, y, z)) poly(ctx, [tx, ty + 2 * HH, tx + HW, ty + HH, tx + HW, ty + HH + BH, tx, ty + 2 * HH + BH], col, real(x + 1, y, z) ? CUT + 0.18 : 0.42);
				}
			}
		}
		// A standing figure at an exact place: the bot (bright) and what is near it.
		const figure = (x: number, y: number, z: number, h: number, col: string, label: string) => {
			const px = ox + (x - fx - 0.5 - (z - fz - 0.5)) * HW;
			const py = oy + (x - fx - 0.5 + (z - fz - 0.5)) * HH - (y - fy) * BH + HH;
			ctx.fillStyle = col;
			ctx.strokeStyle = '#000';
			ctx.lineWidth = 1.5;
			ctx.beginPath();
			ctx.roundRect(px - 6, py - h * BH, 12, h * BH, 3);
			ctx.fill();
			ctx.stroke();
			if (label) {
				ctx.font = '11px system-ui, sans-serif';
				ctx.textAlign = 'center';
				ctx.lineWidth = 3;
				ctx.strokeStyle = 'rgba(0,0,0,0.75)';
				ctx.strokeText(label, px, py - h * BH - 5);
				ctx.fillStyle = '#fff';
				ctx.fillText(label, px, py - h * BH - 5);
			}
		};
		for (const [kind, ex, ey, ez] of frame.e) {
			if (kind === 'Item' || kind === 'ExperienceOrb') {
				figure(ex, ey, ez, 0.3, '#f0d000', '');
				continue;
			}
			figure(ex, ey, ez, 1.6, '#e5604f', kind);
		}
		figure(bx, by, bz, 1.8, '#2de0ff', 'bot');
	});

	// ---- A cut straight through the bot, seen from the south: x across, height up ----------
	const CELL = 16;
	$effect(() => {
		if (!cut || !view || !frame || !cells || !trackAt) return;
		const ctx = prepare(cut, side * CELL, layers * CELL);
		const r = view.radius;
		const [cx, cy, cz] = frame.c;
		const [, bx, by, bz] = trackAt;
		const z = Math.max(cz - r, Math.min(cz + r, Math.floor(bz)));
		for (let iy = 0; iy < layers; iy++) {
			for (let ix = 0; ix < side; ix++) {
				const i = cells[(iy * side + (z - (cz - r))) * side + ix];
				const px = ix * CELL, py = (layers - 1 - iy) * CELL;
				if (i === 0) continue;
				ctx.fillStyle = i === 1 ? '#000' : colorOf(view.palette[i]);
				ctx.globalAlpha = i === 1 ? 0.35 : 1;
				ctx.fillRect(px, py, CELL - 1, CELL - 1);
				ctx.globalAlpha = 1;
			}
		}
		ctx.fillStyle = '#2de0ff';
		ctx.strokeStyle = '#000';
		const px = (bx - (cx - r)) * CELL, py = (layers - (by - (cy - view.below))) * CELL;
		ctx.fillRect(px - 3, py - 1.8 * CELL, 6, 1.8 * CELL);
		ctx.strokeRect(px - 3, py - 1.8 * CELL, 6, 1.8 * CELL);
	});

	// ---- The whole run as one line: height against time ------------------------------------
	const TW = 1000, TH = 170, TB = 22;
	const yRange = $derived.by(() => {
		if (!view) return [0, 1];
		let lo = Infinity, hi = -Infinity;
		for (const r of view.track) {
			if (r[2] < lo) lo = r[2];
			if (r[2] > hi) hi = r[2];
		}
		return [Math.floor(lo) - 2, Math.ceil(hi) + 2];
	});
	const tx = (t: number) => ((t - firstTick) / Math.max(1, lastTick - firstTick)) * TW;
	const ty = (y: number) => (TH - TB) * (1 - (y - yRange[0]) / (yRange[1] - yRange[0]));
	const heightPath = $derived(view ? view.track.filter((_, i) => i % 3 === 0).map((r, i) => `${i ? 'L' : 'M'}${tx(r[0]).toFixed(1)},${ty(r[2]).toFixed(1)}`).join('') : '');
	const TASK_COLORS: Record<string, string> = {
		stairs: '#b7791f', dig: '#8a8a8a', smelt: '#e0562b', craft: '#a8823f', 'walk-to-log': '#4caf73', explore: '#3f72af',
		hunt: '#c0392b', escape: '#3f76e4', defend: '#e5604f', eat: '#d6a0c8', place: '#7b6fd0', swim: '#3fa3e4', scoop: '#f2761b'
	};
	const taskColor = (name: string) => TASK_COLORS[name] ?? '#777';
	// Tasks drawn as a strip under the line: those too short to see are left out.
	const bands = $derived(ledger ? ledger.tasks.filter((t) => (t[4] ?? t[0]) - t[0] >= 40) : []);
	const byTask = $derived.by(() => {
		if (!ledger) return [];
		const sum = new Map<string, number>();
		for (const t of ledger.tasks) sum.set(t[2], (sum.get(t[2]) ?? 0) + ((t[4] ?? t[0]) - t[0]));
		return [...sum.entries()].sort((a, b) => b[1] - a[1]).slice(0, 8);
	});
	const seekFromPointer = (e: PointerEvent) => {
		const box = (e.currentTarget as SVGElement).getBoundingClientRect();
		seek(firstTick + ((e.clientX - box.left) / box.width) * (lastTick - firstTick));
	};
</script>

<svelte:head><title>Watch a bot: ruststeve</title></svelte:head>

<main>
	<p class="back"><a href="{base}/">← Spawn → Credits</a></p>
	{#if !data.ok}
		<p>{data.error}</p>
	{:else if view && ledger && trackAt}
		<header>
			<h1>{data.meta.headline}</h1>
			<p class="quiet">
				{data.meta.bot} on world <b>{data.meta.seed}</b>, race {data.meta.race}, commit {data.meta.commit.slice(0, 8)}.
				{#if data.meta.issue}<a href="{REPO}/issues/{data.meta.issue}">#{data.meta.issue} {data.meta.issueTitle}</a>{/if}
			</p>
			<ul class="story">
				{#each data.meta.story as line}<li>{line}</li>{/each}
			</ul>
		</header>

		<section class="stage">
			<div class="screen">
				<canvas bind:this={iso} style="width:{ISO_W}px;height:{ISO_H}px"></canvas>
				<div class="hud">
					<b>{clock(tick)}</b> · tick {n(tick)} · {stage}<br />
					♥ {trackAt[5] < 0 ? '?' : trackAt[5]} / 20 · food {trackAt[6] < 0 ? '?' : trackAt[6]} / 20<br />
					x {trackAt[1].toFixed(0)}, <b>y {trackAt[2].toFixed(0)}</b>, z {trackAt[3].toFixed(0)} · {(view.dims[trackAt[7]] ?? '').replace('minecraft:', '')}
				</div>
			</div>
			<aside>
				<div class="now">
					<div class="label">Doing now</div>
					{#if task}
						<div class="task"><span class="dot" style="background:{taskColor(task[2])}"></span><b>{task[2]}</b> <span class="quiet">#{task[1]}, {clock((task[4] ?? task[0]) - task[0])} long</span></div>
						<p>{task[3]}</p>
						{#if task[5] && task[4] != null && task[4] <= tick}<p class="quiet">Ended: {task[5]}</p>{/if}
					{/if}
					<div class="row">
						<button onclick={() => stepTask(-1)}>← task</button>
						<button onclick={() => stepTask(1)}>task →</button>
					</div>
				</div>
				<div>
					<div class="label">Side cut through the bot (west to east)</div>
					<canvas class="cut" bind:this={cut} style="width:{side * CELL}px;height:{layers * CELL}px"></canvas>
				</div>
				<div>
					<div class="label">Holding</div>
					<div class="inv">
						{#each inv as [item, count]}<span>{item} <b>{count}</b></span>{:else}<span class="quiet">nothing</span>{/each}
					</div>
				</div>
			</aside>
		</section>

		<section class="controls">
			<button class="play" onclick={() => (playing = !playing)}>{playing ? 'Pause' : 'Play'}</button>
			<button onclick={() => seek(tick - 1200)}>−1 min</button>
			<button onclick={() => seek(tick - 100)}>−5 s</button>
			<button onclick={() => seek(tick + 100)}>+5 s</button>
			<button onclick={() => seek(tick + 1200)}>+1 min</button>
			<label>speed <select bind:value={speed}>
				<option value={10}>10×</option><option value={60}>60×</option><option value={200}>200×</option><option value={600}>600×</option>
			</select></label>
			<label><input type="checkbox" bind:checked={roof} /> show everything (no cutaway)</label>
			<span class="jumps">
				{#each data.meta.jumps as j}<button onclick={() => seek(j.tick)}>{j.label}</button>{/each}
			</span>
		</section>

		<section class="timeline">
			<div class="label">The whole run: the bot's height over time. Click or drag to move. The strip under it is the task it was on.</div>
			<!-- svelte-ignore a11y_no_static_element_interactions -->
			<svg viewBox="0 0 {TW} {TH}" preserveAspectRatio="none" onpointerdown={(e) => { (e.currentTarget as SVGElement).setPointerCapture(e.pointerId); seekFromPointer(e); }} onpointermove={(e) => e.buttons && seekFromPointer(e)}>
				{#if yRange[0] < 63 && yRange[1] > 63}<line x1="0" x2={TW} y1={ty(63)} y2={ty(63)} class="sea" />{/if}
				{#if yRange[0] < 0 && yRange[1] > 0}<line x1="0" x2={TW} y1={ty(0)} y2={ty(0)} class="zero" />{/if}
				<path d={heightPath} class="height" />
				{#each bands as t}
					<rect x={tx(t[0])} y={TH - TB + 4} width={Math.max(0.6, tx(t[4] ?? t[0]) - tx(t[0]))} height={TB - 4} fill={taskColor(t[2])} />
				{/each}
				{#each view.stages as s}
					<line x1={tx(s[0])} x2={tx(s[0])} y1="0" y2={TH - TB} class="stageline" />
				{/each}
				<line x1={tx(tick)} x2={tx(tick)} y1="0" y2={TH} class="cursor" />
			</svg>
			<div class="axis">
				<span>sea level is the dashed line (y 63); y {yRange[0]} to {yRange[1]}</span>
				<span>{clock(lastTick)} in all</span>
			</div>
			<div class="legend">
				{#each view.stages as s}<button onclick={() => seek(s[0])}>{s[1]} <span class="quiet">{clock(s[0])}</span></button>{/each}
			</div>
			<div class="legend">
				{#each byTask as [name, ticks]}<span><span class="dot" style="background:{taskColor(name)}"></span>{name} <span class="quiet">{clock(ticks)}</span></span>{/each}
			</div>
		</section>

		<section>
			<div class="label">What its ledger says, up to this moment</div>
			<ol class="log">
				{#each recent as [t, text]}<li><button onclick={() => seek(t)}>{clock(t)}</button> {text}</li>{/each}
			</ol>
		</section>
		<p class="quiet small">Blocks are the ones the bot knew of, 8 each way, redrawn every 5 seconds of the game; the bot's place every second. Space plays, the arrow keys step 5 seconds (with shift, a minute). Red figures are mobs, yellow marks are dropped items.</p>
	{/if}
</main>

<style>
	main {
		max-width: 1040px;
		margin: 0 auto;
		padding: 24px 20px 64px;
	}
	.back {
		margin: 0 0 8px;
	}
	a {
		color: var(--fill);
	}
	h1 {
		font-size: 24px;
		line-height: 1.25;
		margin: 0 0 6px;
	}
	.quiet {
		color: var(--quiet);
	}
	.small {
		font-size: 13px;
	}
	.story {
		margin: 8px 0 16px;
		padding-left: 20px;
	}
	.stage {
		display: flex;
		gap: 16px;
		flex-wrap: wrap;
		align-items: flex-start;
	}
	.screen {
		position: relative;
		background: #14161b;
		border-radius: 10px;
		overflow: hidden;
		max-width: 100%;
	}
	.screen canvas {
		display: block;
		max-width: 100%;
	}
	.hud {
		position: absolute;
		left: 10px;
		top: 8px;
		color: #fff;
		font-size: 13px;
		line-height: 1.45;
		text-shadow: 0 1px 2px #000;
	}
	aside {
		flex: 1;
		min-width: 250px;
		display: flex;
		flex-direction: column;
		gap: 14px;
	}
	.label {
		font-size: 12px;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--quiet);
		margin-bottom: 4px;
	}
	.now {
		background: var(--card);
		border: 1px solid var(--line);
		border-radius: 10px;
		padding: 10px 12px;
	}
	.now p {
		margin: 4px 0;
		font-size: 14px;
	}
	.task {
		font-size: 17px;
	}
	.dot {
		display: inline-block;
		width: 10px;
		height: 10px;
		border-radius: 50%;
		margin-right: 5px;
	}
	.cut {
		background: #9cc4ee;
		border-radius: 6px;
		display: block;
		max-width: 100%;
	}
	.inv {
		display: flex;
		flex-wrap: wrap;
		gap: 4px;
		font-size: 12.5px;
	}
	.inv span {
		background: var(--track);
		border-radius: 5px;
		padding: 1px 6px;
	}
	.row {
		display: flex;
		gap: 6px;
		margin-top: 6px;
	}
	button {
		font: inherit;
		font-size: 13px;
		background: var(--card);
		color: var(--ink);
		border: 1px solid var(--line);
		border-radius: 6px;
		padding: 3px 9px;
		cursor: pointer;
	}
	button.play {
		background: var(--fill);
		color: #fff;
		border-color: var(--fill);
		min-width: 68px;
		font-weight: 600;
	}
	.controls {
		display: flex;
		flex-wrap: wrap;
		gap: 6px 8px;
		align-items: center;
		margin: 14px 0;
		font-size: 13px;
	}
	.jumps {
		display: flex;
		flex-wrap: wrap;
		gap: 6px;
	}
	.timeline svg {
		width: 100%;
		height: 170px;
		background: var(--card);
		border: 1px solid var(--line);
		border-radius: 8px;
		cursor: crosshair;
		touch-action: none;
	}
	.height {
		fill: none;
		stroke: var(--fill);
		stroke-width: 1.5;
		vector-effect: non-scaling-stroke;
	}
	.sea {
		stroke: var(--quiet);
		stroke-dasharray: 4 4;
		vector-effect: non-scaling-stroke;
	}
	.zero {
		stroke: var(--line);
		vector-effect: non-scaling-stroke;
	}
	.stageline {
		stroke: var(--good);
		vector-effect: non-scaling-stroke;
	}
	.cursor {
		stroke: var(--bad);
		stroke-width: 2;
		vector-effect: non-scaling-stroke;
	}
	.axis {
		display: flex;
		justify-content: space-between;
		font-size: 12px;
		color: var(--quiet);
	}
	.legend {
		display: flex;
		flex-wrap: wrap;
		gap: 6px 12px;
		margin-top: 8px;
		font-size: 13px;
	}
	.log {
		list-style: none;
		margin: 0;
		padding: 0;
		font: 12.5px/1.55 ui-monospace, SFMono-Regular, Menlo, monospace;
	}
	.log li {
		overflow-wrap: anywhere;
	}
	.log button {
		font-size: 11.5px;
		padding: 0 5px;
		margin-right: 4px;
	}
</style>
