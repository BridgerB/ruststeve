<script lang="ts">
	import { base } from '$app/paths';
	import { onMount } from 'svelte';
	import { colorOf, isFluid, isThin } from '$lib/replay/colors';
	import { intentOf, isHit, loadClip, shieldUpAt, sortOf, unpack, type Clip, type ClipEntity } from '$lib/replay/clip';
	import Eyes from '$lib/replay/Eyes.svelte';
	import { lastAtOrBefore } from '$lib/replay/types';

	// ---- The clip ------------------------------------------------------------------------
	let clip = $state<Clip | null>(null);
	let id = $state('');
	let error = $state('');
	let tick = $state(0);
	let playing = $state(false);
	let speed = $state(1);
	let roof = $state(false);
	let copied = $state(false);
	let behind = $state(false);

	const from = $derived(clip?.frames[0]?.t ?? 0);
	const to = $derived(clip?.frames.at(-1)?.t ?? 0);
	const side = $derived(clip ? 2 * clip.radius + 1 : 0);
	const layers = $derived(clip ? clip.below + clip.above + 1 : 0);
	const index = $derived(clip ? lastAtOrBefore(clip.frames, tick, (f) => f.t) : 0);
	const frame = $derived(clip?.frames[index] ?? null);
	const next = $derived(clip?.frames[Math.min(index + 1, (clip?.frames.length ?? 1) - 1)] ?? null);
	// How far the moment is between this frame and the next: places are drawn in between.
	const part = $derived(frame && next && next.t > frame.t ? Math.min(1, Math.max(0, (tick - frame.t) / (next.t - frame.t))) : 0);
	// A frame's cells are written only when they changed: each frame's own, carried forward.
	const cellsBy = $derived.by(() => {
		if (!clip) return [] as Uint16Array[];
		let last: Uint16Array = new Uint16Array(side * side * layers);
		return clip.frames.map((f) => (f.rle ? (last = unpack(f.rle, side * side * layers)) : last));
	});
	const centreBy = $derived.by(() => {
		if (!clip) return [] as [number, number, number][];
		let last: [number, number, number] = [0, 0, 0];
		return clip.frames.map((f) => (f.rle ? (last = f.c) : last));
	});
	const invBy = $derived.by(() => {
		if (!clip) return [] as Record<string, number>[];
		let last: Record<string, number> = {};
		return clip.frames.map((f) => (last = f.inv ?? last));
	});
	const inv = $derived(Object.entries(invBy[index] ?? {}).sort((a, b) => b[1] - a[1]));
	const lerp = (a: number, b: number) => a + (b - a) * part;
	const pos = $derived(frame && next ? ([lerp(frame.p[0], next.p[0]), lerp(frame.p[1], next.p[1]), lerp(frame.p[2], next.p[2])] as const) : ([0, 0, 0] as const));
	const entities = $derived.by(() => {
		if (!frame || !next) return [] as ClipEntity[];
		const later = new Map(next.e.map((e) => [e[0], e]));
		return frame.e.map((e) => {
			const n = later.get(e[0]);
			return n ? ([e[0], e[1], lerp(e[2], n[2]), lerp(e[3], n[3]), lerp(e[4], n[4]), e[5], e[6], e[7]] as ClipEntity) : e;
		});
	});
	const stage = $derived(clip ? (clip.stages.filter((s) => s[0] <= tick).at(-1)?.[1] ?? '-') : '-');
	const dim = $derived.by(() => {
		if (!clip) return '';
		const row = clip.track[lastAtOrBefore(clip.track, tick, (r) => r[0])];
		return (clip.dims[row?.[7] ?? 0] ?? '').replace('minecraft:', '');
	});
	const notes = $derived(clip ? clip.events.filter((e) => e[1] === 'note') : []);
	const hits = $derived(clip ? clip.events.filter(isHit) : []);
	const note = $derived(notes.length ? notes[lastAtOrBefore(notes, tick, (e) => e[0])] : null);
	const intent = $derived(intentOf(note?.[2] ?? ''));
	const acts = $derived(clip ? clip.events.filter((e) => e[1] === 'act') : []);
	// What its hands did in the last two seconds, newest first, the same act said once.
	const hands = $derived([...new Set(acts.filter((a) => a[0] <= tick && a[0] > tick - 40).map((a) => a[2]).reverse())].slice(0, 4));
	const swings = $derived(acts.filter((a) => a[2].startsWith('swing ')));
	const shieldUp = $derived(shieldUpAt(acts, tick));
	// The look, turned the short way round between two frames.
	const turn = (a: number, b: number) => a + ((((b - a) % 360) + 540) % 360 - 180) * part;
	const yaw = $derived(frame && next ? turn(frame.yaw, next.yaw) : 0);
	const pitch = $derived(frame && next ? lerp(frame.pitch, next.pitch) : 0);
	const recent = $derived.by(() => {
		if (!clip) return [];
		const end = lastAtOrBefore(clip.events, tick, (e) => e[0]);
		return clip.events.slice(Math.max(0, end - 13), end + 1).filter((e) => e[0] <= tick);
	});
	const lastFrame = $derived(clip?.frames.at(-1) ?? null);
	const ending = $derived.by(() => {
		if (!clip || !lastFrame) return '';
		// The last health the server sent is often the hit before the one that killed.
		const lastHit = hits.at(-1)?.[0] ?? -1e9;
		if (lastFrame.h <= 0 || (clip.still_from == null && lastFrame.h <= 6 && to - lastHit < 200)) {
			const by = hits.at(-1)?.[2] ?? '';
			return `It died${by ? `: ${by}` : ''}.`;
		}
		if (clip.still_from != null) return `It stopped moving at ${clock(clip.still_from)} and stood there to the end of its run (${clock(clip.run_end)}); this is how it got there.`;
		return `Its run ended at ${clock(clip.run_end)} with ${lastFrame.h} health.`;
	});
	const nearest = $derived.by(() => {
		let best: { kind: string; d: number; x: number; y: number; z: number } | null = null;
		for (const e of entities) {
			if (sortOf(e[1]) !== 'hostile') continue;
			const d = Math.hypot(e[2] - pos[0], e[3] - pos[1], e[4] - pos[2]);
			if (!best || d < best.d) best = { kind: e[1], d, x: e[2], y: e[3], z: e[4] };
		}
		return best;
	});

	const clock = (t: number) => {
		const s = Math.floor(t / 20);
		return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
	};
	const before = (t: number) => {
		const s = Math.max(0, (to - t) / 20);
		return `−${Math.floor(s / 60)}:${(s % 60).toFixed(1).padStart(4, '0')}`;
	};
	const pretty = (item: string | null) => (item ? item.replace(/([a-z])([A-Z])/g, '$1 $2').toLowerCase() : 'nothing');
	const seek = (t: number) => (tick = Math.max(from, Math.min(to, t)));
	const hitStep = (d: number) => {
		const ticks = hits.map((h) => h[0]);
		const t = d > 0 ? ticks.find((x) => x > tick + 1) : ticks.findLast((x) => x < tick - 1);
		if (t != null) seek(t);
	};
	const moment = $derived(
		clip && frame
			? `clip ${id} at tick ${Math.round(tick)} (${before(tick)} before the end): at ${pos[0].toFixed(0)}, ${pos[1].toFixed(0)}, ${pos[2].toFixed(0)} in ${dim}, health ${frame.h}, food ${frame.f}, holding ${pretty(frame.main)}${frame.off ? ` and ${pretty(frame.off)}` : ''}; doing: ${note?.[2] ?? '?'}`
			: ''
	);
	const copy = async () => {
		await navigator.clipboard.writeText(moment);
		copied = true;
		setTimeout(() => (copied = false), 1500);
	};

	onMount(() => {
		const q = new URLSearchParams(location.search);
		id = q.get('clip') ?? '';
		loadClip(id)
			.then((c) => {
				clip = c;
				const last = c.frames.at(-1)?.t ?? 0;
				// Open twenty seconds before the end: the death, or the last move, is in view at once.
				tick = Number(q.get('t')) || Math.max(c.frames[0]?.t ?? 0, last - 400);
			})
			.catch((e) => (error = String(e.message ?? e)));
		let last = performance.now();
		let raf = 0;
		const loop = (now: number) => {
			const dt = (now - last) / 1000;
			last = now;
			if (playing) {
				seek(tick + dt * 20 * speed);
				if (tick >= to) playing = false;
			}
			raf = requestAnimationFrame(loop);
		};
		raf = requestAnimationFrame(loop);
		const key = (e: KeyboardEvent) => {
			if (e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
			const step = clip?.every ?? 4;
			if (e.key === ' ') {
				if (!playing && tick >= to) seek(from);
				playing = !playing;
				e.preventDefault();
			} else if (e.key === 'ArrowRight') seek(tick + (e.shiftKey ? 100 : step));
			else if (e.key === 'ArrowLeft') seek(tick - (e.shiftKey ? 100 : step));
			else if (e.key === ']') hitStep(1);
			else if (e.key === '[') hitStep(-1);
		};
		window.addEventListener('keydown', key);
		return () => {
			cancelAnimationFrame(raf);
			window.removeEventListener('keydown', key);
		};
	});

	// ---- Drawing ---------------------------------------------------------------------------
	let iso: HTMLCanvasElement | undefined = $state();
	let map: HTMLCanvasElement | undefined = $state();
	const HW = 16, HH = 8, BH = 18;
	const ISO_W = 720, ISO_H = 520;
	const MC = 16; // a cell of the map, in pixels
	const COLOR = { hostile: '#e5604f', shot: '#ffd23f', thing: '#f0d000', animal: '#9ccf8a' } as const;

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
	// The cell at a world place, from the frame's cube: 1 (not known) outside it.
	const cellAt = (cells: Uint16Array, c: readonly number[], x: number, y: number, z: number) => {
		if (!clip) return 1;
		const ix = x - (c[0] - clip.radius), iy = y - (c[1] - clip.below), iz = z - (c[2] - clip.radius);
		if (ix < 0 || iz < 0 || iy < 0 || ix >= side || iz >= side || iy >= layers) return 1;
		return cells[(iy * side + iz) * side + ix];
	};

	// The world round the bot as cubes, cut away so the bot is never behind a wall.
	$effect(() => {
		if (!iso || !clip || !frame) return;
		const cells = cellsBy[index];
		const c = centreBy[index];
		if (!cells) return;
		const ctx = prepare(iso, ISO_W, ISO_H);
		const r = clip.radius;
		const names = clip.palette;
		const [bx, by, bz] = pos;
		const fx = Math.floor(bx), fy = Math.floor(by), fz = Math.floor(bz);
		const at = (x: number, y: number, z: number) => cellAt(cells, c, x, y, z);
		const shown = (x: number, y: number, z: number) => roof || (y <= fy + 1 && !(y >= fy && x - fx + (z - fz) > 0));
		const real = (x: number, y: number, z: number) => {
			const i = at(x, y, z);
			return i > 1 && !isFluid(names[i]) && !isThin(names[i]);
		};
		const solid = (x: number, y: number, z: number) => shown(x, y, z) && real(x, y, z);
		const CUT = 0.62;
		const ox = ISO_W / 2, oy = ISO_H / 2 + 40;
		// The screen follows the bot's exact place, so it moves smoothly between cells.
		const sx = (x: number, z: number) => ox + (x - bx - (z - bz)) * HW;
		const sy = (x: number, y: number, z: number) => oy + (x - bx + (z - bz)) * HH - (y - by) * BH;
		for (let y = c[1] - clip.below; y <= c[1] + clip.above; y++) {
			for (let d = -2 * r; d <= 2 * r; d++) {
				for (let x = c[0] - r; x <= c[0] + r; x++) {
					const z = c[2] + d - (x - c[0]);
					if (z < c[2] - r || z > c[2] + r) continue;
					const i = at(x, y, z);
					if (i < 2 || !shown(x, y, z)) continue;
					const name = names[i];
					const col = colorOf(name);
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
		const spot = (x: number, y: number, z: number) => [ox + (x - bx - (z - bz)) * HW, oy + (x - bx + (z - bz)) * HH - (y - by) * BH + HH] as const;
		const figure = (x: number, y: number, z: number, h: number, col: string, label: string) => {
			const [px, py] = spot(x, y, z);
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
		// Furthest first, so what is nearer the eye is drawn over it.
		const sorted = [...entities].sort((a, b) => a[2] + a[4] - (b[2] + b[4]));
		for (const [, kind, ex, ey, ez, vx, vy, vz] of sorted) {
			const sort = sortOf(kind);
			if (sort === 'shot') {
				// A shot is a streak along its heading, five ticks long.
				const [ax, ay] = spot(ex, ey, ez);
				const [tx2, ty2] = spot(ex - vx * 5, ey - vy * 5, ez - vz * 5);
				ctx.strokeStyle = COLOR.shot;
				ctx.lineWidth = 2.5;
				ctx.beginPath();
				ctx.moveTo(tx2, ty2 - 12);
				ctx.lineTo(ax, ay - 12);
				ctx.stroke();
				ctx.fillStyle = '#fff';
				ctx.fillRect(ax - 2, ay - 14, 4, 4);
			} else if (sort === 'thing') figure(ex, ey, ez, 0.3, COLOR.thing, '');
			else {
				const dy = Math.round(ey - by);
				const name = kind === 'player' ? 'another bot' : kind.replaceAll('_', ' ');
				// Under the bot's floor or over its head: behind rock in this view, so drawn faint.
				ctx.globalAlpha = Math.abs(dy) > 2 && !roof ? 0.55 : 1;
				figure(ex, ey, ez, sort === 'hostile' ? 1.7 : 1.0, COLOR[sort], `${name}${Math.abs(dy) > 1 ? ` ${dy > 0 ? dy + ' up' : -dy + ' down'}` : ''}`);
				ctx.globalAlpha = 1;
			}
		}
		figure(bx, by, bz, 1.8, frame.fire ? '#ff8a3d' : '#2de0ff', 'bot');
	});

	// The same moment from straight above: floors, walls at the bot's height, who is where,
	// and which way the bot faces.
	$effect(() => {
		if (!map || !clip || !frame) return;
		const cells = cellsBy[index];
		const c = centreBy[index];
		if (!cells) return;
		const W = side * MC;
		const ctx = prepare(map, W, W);
		const r = clip.radius;
		const names = clip.palette;
		const [bx, by, bz] = pos;
		const fy = Math.floor(by);
		ctx.fillStyle = '#0c0d10';
		ctx.fillRect(0, 0, W, W);
		const whole = (i: number) => i > 1 && !isFluid(names[i]) && !isThin(names[i]);
		for (let iz = 0; iz < side; iz++) {
			for (let ix = 0; ix < side; ix++) {
				const x = c[0] - r + ix, z = c[2] - r + iz;
				const feet = cellAt(cells, c, x, fy, z), head = cellAt(cells, c, x, fy + 1, z);
				const px = ix * MC, py = iz * MC;
				if (whole(feet) || whole(head)) {
					// A wall at the bot's height.
					ctx.fillStyle = colorOf(names[whole(head) ? head : feet]);
					ctx.fillRect(px, py, MC, MC);
					ctx.fillStyle = 'rgba(0,0,0,0.55)';
					ctx.fillRect(px, py, MC, MC);
					ctx.strokeStyle = 'rgba(255,255,255,0.18)';
					ctx.strokeRect(px + 0.5, py + 0.5, MC - 1, MC - 1);
					continue;
				}
				// Open at the bot's height: the floor under it, darker the further down it is.
				let drop = 0;
				let floor = 1;
				for (let y = fy - 1; y >= c[1] - clip.below; y--, drop++) {
					const i = cellAt(cells, c, x, y, z);
					if (i > 0) {
						floor = i;
						break;
					}
				}
				if (isFluid(names[feet] ?? '')) floor = feet;
				if (floor === 1) continue;
				ctx.fillStyle = colorOf(names[floor]);
				ctx.fillRect(px, py, MC, MC);
				if (drop > 0) {
					ctx.fillStyle = `rgba(0,0,0,${Math.min(0.75, 0.22 * drop)})`;
					ctx.fillRect(px, py, MC, MC);
				}
			}
		}
		const mx = (x: number) => (x - (c[0] - r)) * MC, mz = (z: number) => (z - (c[2] - r)) * MC;
		for (const [, kind, ex, ey, ez, vx, , vz] of entities) {
			const sort = sortOf(kind);
			const px = mx(ex), py = mz(ez);
			if (px < 0 || py < 0 || px > W || py > W) continue;
			if (sort === 'shot') {
				ctx.strokeStyle = COLOR.shot;
				ctx.lineWidth = 2;
				ctx.beginPath();
				ctx.moveTo(mx(ex - vx * 5), mz(ez - vz * 5));
				ctx.lineTo(px, py);
				ctx.stroke();
				continue;
			}
			ctx.fillStyle = COLOR[sort];
			ctx.strokeStyle = '#000';
			ctx.lineWidth = 1;
			ctx.beginPath();
			ctx.arc(px, py, sort === 'thing' ? 2.5 : 5, 0, Math.PI * 2);
			ctx.fill();
			ctx.stroke();
			if (sort === 'hostile') {
				// Higher or lower than the bot, said by a sign: a mob on another level is no threat yet.
				const dy = Math.round(ey - by);
				ctx.font = '10px system-ui, sans-serif';
				ctx.textAlign = 'left';
				ctx.fillStyle = '#fff';
				ctx.fillText(`${kind.replaceAll('_', ' ')}${dy ? ` ${dy > 0 ? dy + ' up' : -dy + ' down'}` : ''}`, px + 7, py + 3);
			}
		}
		// The bot, and the way it looks: yaw 0 is south (+z), 90 west (−x).
		const px = mx(bx), py = mz(bz);
		const a = (yaw * Math.PI) / 180;
		const dx = -Math.sin(a), dz = Math.cos(a);
		ctx.fillStyle = 'rgba(45,224,255,0.28)';
		ctx.beginPath();
		ctx.moveTo(px, py);
		ctx.arc(px, py, 3.2 * MC, Math.atan2(dz, dx) - 0.5, Math.atan2(dz, dx) + 0.5);
		ctx.closePath();
		ctx.fill();
		ctx.fillStyle = frame.fire ? '#ff8a3d' : '#2de0ff';
		ctx.strokeStyle = '#000';
		ctx.lineWidth = 1.5;
		ctx.beginPath();
		ctx.arc(px, py, 6, 0, Math.PI * 2);
		ctx.fill();
		ctx.stroke();
	});

	// A slice straight down through the bot, along the line to the nearest hostile mob (west to
	// east when there is none): who is above whom, and whether rock is between them.
	let cutc: HTMLCanvasElement | undefined = $state();
	const SC = 16;
	$effect(() => {
		if (!cutc || !clip || !frame) return;
		const cells = cellsBy[index];
		const c = centreBy[index];
		if (!cells) return;
		const W = side * SC, H = layers * SC;
		const ctx = prepare(cutc, W, H);
		const r = clip.radius;
		const names = clip.palette;
		const [bx, by, bz] = pos;
		let ux = 1, uz = 0;
		if (nearest) {
			const l = Math.hypot(nearest.x - bx, nearest.z - bz);
			if (l > 0.5) {
				ux = (nearest.x - bx) / l;
				uz = (nearest.z - bz) / l;
			}
		}
		ctx.fillStyle = '#0c0d10';
		ctx.fillRect(0, 0, W, H);
		const base = c[1] - clip.below;
		for (let k = -r; k <= r; k++) {
			const x = Math.floor(bx + ux * k), z = Math.floor(bz + uz * k);
			for (let iy = 0; iy < layers; iy++) {
				const i = cellAt(cells, c, x, base + iy, z);
				if (i === 0) continue;
				const px = (k + r) * SC, py = (layers - 1 - iy) * SC;
				ctx.fillStyle = i === 1 ? '#000' : colorOf(names[i]);
				ctx.globalAlpha = i === 1 ? 0.4 : isFluid(names[i]) ? 0.7 : 1;
				ctx.fillRect(px, py, SC - 1, SC - 1);
				ctx.globalAlpha = 1;
			}
		}
		const sxp = (x: number, z: number) => ((x - bx) * ux + (z - bz) * uz + r + 0.5) * SC;
		const syp = (y: number) => (layers - (y - base)) * SC;
		for (const [, kind, ex, ey, ez] of entities) {
			const sort = sortOf(kind);
			// Only what stands near the slice: within a block and a half of its plane.
			const off = Math.abs((ex - bx) * -uz + (ez - bz) * ux);
			if (off > 1.5 || sort === 'thing') continue;
			const px = sxp(ex, ez), py = syp(ey);
			ctx.fillStyle = COLOR[sort];
			ctx.strokeStyle = '#000';
			if (sort === 'shot') ctx.fillRect(px - 2, py - 2, 5, 5);
			else {
				const h = (sort === 'hostile' ? 1.8 : 1) * SC;
				ctx.fillRect(px - 4, py - h, 8, h);
				ctx.strokeRect(px - 4, py - h, 8, h);
			}
		}
		ctx.fillStyle = frame.fire ? '#ff8a3d' : '#2de0ff';
		ctx.strokeStyle = '#000';
		ctx.fillRect(sxp(bx, bz) - 4, syp(by) - 1.8 * SC, 8, 1.8 * SC);
		ctx.strokeRect(sxp(bx, bz) - 4, syp(by) - 1.8 * SC, 8, 1.8 * SC);
	});

	// ---- The five minutes as one strip: health over time, each hit marked ---------------------
	const TW = 1000, TH = 90;
	const tx = (t: number) => ((t - from) / Math.max(1, to - from)) * TW;
	const healthPath = $derived(
		clip
			? clip.frames
					.filter((_, i) => i % 5 === 0 || i === clip!.frames.length - 1)
					.map((f, i) => `${i ? 'L' : 'M'}${tx(f.t).toFixed(1)},${(8 + (TH - 16) * (1 - Math.max(0, f.h) / 20)).toFixed(1)}`)
					.join('')
			: ''
	);
	const seekFromPointer = (e: PointerEvent) => {
		const box = (e.currentTarget as SVGElement).getBoundingClientRect();
		seek(from + ((e.clientX - box.left) / box.width) * (to - from));
	};
</script>

<svelte:head><title>{clip ? `${clip.bot}: its last minutes` : 'A clip'}: ruststeve</title></svelte:head>

<main>
	<p class="back"><a href="{base}/">← Spawn → Credits</a></p>
	{#if error}
		<p>{error}</p>
	{:else if !clip || !frame}
		<p class="quiet">Loading the clip…</p>
	{:else}
		<header>
			<h1>{clip.bot}: the last {clock(to - from)} of its run</h1>
			<p>{ending}</p>
			<p class="quiet small">Reached <b>{clip.stages.at(-1)?.[1] ?? 'nothing'}</b>. Clip {id}, bot commit {clip.commit.slice(0, 8)}.</p>
		</header>

		<section class="stage">
			<div class="screen">
				{#if cellsBy[index]}
					<Eyes {clip} cells={cellsBy[index]} centre={centreBy[index]} {pos} {yaw} {pitch} {entities} {dim} fire={frame.fire} {behind} />
				{/if}
				<div class="hud">
					<b class="big">{before(tick)}</b> <span class="quiet2">before the end</span>
					{#if shieldUp}<span class="badge">SHIELD UP</span>{/if}
					{#if frame.fire}<span class="badge fire">ON FIRE</span>{/if}
				</div>
				<div class="caption">{behind ? 'From behind the bot' : 'Through the bot\'s eyes'}: drawn from what it knew, not the real game picture.</div>
			</div>
			<aside>
				<div class="intent">
					<div class="label">Trying to</div>
					<div class="doing">{intent.doing}</div>
					{#if intent.whom}<div class="whom">{intent.whom}</div>{/if}
					<div class="label top">Its own note</div>
					<div class="raw">{note?.[2] ?? '(none yet)'}</div>
					<div class="label top">Its hands, last 2 seconds</div>
					{#each hands as h}<div class="hand">{h}</div>{:else}<div class="hand quiet">nothing: no swing, no block, no item used</div>{/each}
				</div>
				<div class="wearing">
					<div>♥ <b>{frame.h}</b> / 20 · food <b>{frame.f}</b></div>
					<div>Main hand: <b>{pretty(frame.main)}</b></div>
					<div>Off hand: <b>{pretty(frame.off)}</b>{shieldUp ? ' (raised)' : ''}</div>
					<div>Armour: <b>{frame.arm.some((a) => a) ? frame.arm.filter((a) => a).map(pretty).join(', ') : 'none'}</b></div>
					{#if nearest}<div>Nearest threat: <b>{nearest.kind.replaceAll('_', ' ')}</b>, {nearest.d.toFixed(1)} away</div>{/if}
				</div>
				<label><input type="checkbox" bind:checked={behind} /> view from behind the bot</label>
			</aside>
		</section>

		<section class="stage">
			<div class="screen">
				<canvas bind:this={iso} style="width:{ISO_W}px;height:{ISO_H}px"></canvas>
				<div class="hud">
					<b class="big">{before(tick)}</b> <span class="quiet2">game time {clock(tick)} · {stage} · {dim}</span><br />
					<span class="bar"><span class="fill health" style="width:{Math.max(0, frame.h) * 5}%"></span></span> ♥ {frame.h} / 20
					<span class="bar"><span class="fill food" style="width:{Math.max(0, frame.f) * 5}%"></span></span> food {frame.f}{frame.fire ? ' · ON FIRE' : ''}<br />
					x {pos[0].toFixed(1)}, <b>y {pos[1].toFixed(1)}</b>, z {pos[2].toFixed(1)}
					{#if nearest} · nearest: <b>{nearest.kind.replaceAll('_', ' ')}</b> {nearest.d.toFixed(1)} away{/if}
				</div>
				<div class="caption">{note?.[2] ?? ''}</div>
			</div>
			<aside>
				<div>
					<div class="label">From above, at the bot's height (north is up)</div>
					<canvas class="map" bind:this={map} style="width:{side * MC}px;height:{side * MC}px"></canvas>
				</div>
				<div>
					<div class="label">Cut straight down through the bot{nearest ? `, toward the nearest ${nearest.kind.replaceAll('_', ' ')} (to the right)` : ' (west to east)'}</div>
					<canvas class="map" bind:this={cutc} style="width:{side * SC}px;height:{layers * SC}px"></canvas>
				</div>
			</aside>
		</section>

		<section class="controls">
			<button class="play" onclick={() => { if (!playing && tick >= to) seek(from); playing = !playing; }}>{playing ? 'Pause' : 'Play'}</button>
			<button onclick={() => seek(tick - 100)}>−5 s</button>
			<button onclick={() => seek(tick - clip!.every)}>◀ frame</button>
			<button onclick={() => seek(tick + clip!.every)}>frame ▶</button>
			<button onclick={() => seek(tick + 100)}>+5 s</button>
			<button onclick={() => hitStep(-1)}>◀ hit</button>
			<button onclick={() => hitStep(1)}>hit ▶</button>
			<label>speed <select bind:value={speed}>
				<option value={0.25}>¼×</option><option value={0.5}>½×</option><option value={1}>1×</option><option value={2}>2×</option><option value={4}>4×</option><option value={10}>10×</option>
			</select></label>
			<label><input type="checkbox" bind:checked={roof} /> no cutaway</label>
			<button class="copy" onclick={copy}>{copied ? 'Copied' : 'Copy this moment'}</button>
		</section>

		<section class="timeline">
			<!-- svelte-ignore a11y_no_static_element_interactions -->
			<svg viewBox="0 0 {TW} {TH}" preserveAspectRatio="none" onpointerdown={(e) => { (e.currentTarget as SVGElement).setPointerCapture(e.pointerId); seekFromPointer(e); }} onpointermove={(e) => e.buttons && seekFromPointer(e)}>
				{#each hits as h}<line x1={tx(h[0])} x2={tx(h[0])} y1="0" y2={TH} class="hit" />{/each}
				{#each swings as s}<line x1={tx(s[0])} x2={tx(s[0])} y1={TH - 14} y2={TH} class="swing" />{/each}
				{#if clip.still_from != null && clip.still_from >= from}<line x1={tx(clip.still_from)} x2={tx(clip.still_from)} y1="0" y2={TH} class="still" />{/if}
				<path d={healthPath} class="healthline" />
				<line x1={tx(tick)} x2={tx(tick)} y1="0" y2={TH} class="cursor" />
			</svg>
			<div class="axis">
				<span>{before(from)}</span>
				<span>The line is its health; each red mark is a hit it took, each short white mark a swing of its own{clip.still_from != null ? '; the yellow mark is where it last moved' : ''}. Click or drag.</span>
				<span>the end</span>
			</div>
		</section>

		<section class="lower">
			<div class="events">
				<div class="label">What happened, up to this moment (its own notes, and what the server told it)</div>
				<ol class="log">
					{#each recent as e}
						<li class:hitline={isHit(e)} class:fact={e[1] === 'fact'} class:act={e[1] === 'act'}><button onclick={() => seek(e[0])}>{before(e[0])}</button> {e[2]}</li>
					{/each}
				</ol>
			</div>
			<div class="holding">
				<div class="label">Carrying</div>
				<div class="inv">
					{#each inv as [item, count]}<span>{pretty(item)} <b>{count}</b></span>{:else}<span class="quiet">nothing</span>{/each}
				</div>
			</div>
		</section>
		<p class="quiet small">
			Blocks are the ones the bot knew of, {clip.radius} each way; everything is drawn {20 / clip.every} times a game second. Red figures are hostile mobs, green are animals, yellow streaks are arrows and fireballs, small yellow marks are dropped items. Space plays; the arrow keys step one frame (with shift, 5 seconds); [ and ] jump between hits.
		</p>
	{/if}
</main>

<style>
	main {
		max-width: 1180px;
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
	header p {
		margin: 4px 0;
	}
	.quiet {
		color: var(--quiet);
	}
	.small {
		font-size: 13px;
	}
	.label {
		font-size: 12px;
		color: var(--quiet);
		margin-bottom: 4px;
	}
	.stage {
		display: flex;
		gap: 16px;
		flex-wrap: wrap;
		align-items: flex-start;
		margin-top: 12px;
	}
	.screen {
		position: relative;
		background: #14161b;
		border-radius: 10px;
		overflow: hidden;
		max-width: 100%;
	}
	canvas {
		display: block;
		max-width: 100%;
	}
	.map {
		border-radius: 8px;
	}
	.hud {
		position: absolute;
		left: 10px;
		top: 8px;
		color: #fff;
		font-size: 13px;
		line-height: 1.6;
		text-shadow: 0 1px 2px #000;
	}
	.big {
		font-size: 20px;
	}
	.quiet2 {
		opacity: 0.75;
	}
	.bar {
		display: inline-block;
		width: 90px;
		height: 8px;
		background: rgba(255, 255, 255, 0.18);
		border-radius: 4px;
		vertical-align: middle;
		overflow: hidden;
	}
	.fill {
		display: block;
		height: 100%;
	}
	.health {
		background: #e5484d;
	}
	.food {
		background: #c98a3a;
	}
	.caption {
		position: absolute;
		left: 0;
		right: 0;
		bottom: 0;
		padding: 8px 12px;
		background: rgba(0, 0, 0, 0.62);
		color: #fff;
		font-size: 14px;
		min-height: 20px;
	}
	aside {
		flex: 1;
		min-width: 300px;
		display: flex;
		flex-direction: column;
		gap: 14px;
	}
	.wearing div {
		font-size: 14px;
		line-height: 1.6;
	}
	.controls {
		display: flex;
		gap: 8px;
		flex-wrap: wrap;
		align-items: center;
		margin: 14px 0 8px;
	}
	button {
		font: inherit;
		font-size: 13px;
		padding: 5px 10px;
		border-radius: 6px;
		border: 1px solid var(--line, #8884);
		background: transparent;
		color: inherit;
		cursor: pointer;
	}
	.play {
		min-width: 70px;
		font-weight: 600;
	}
	.copy {
		margin-left: auto;
		font-weight: 600;
	}
	.timeline svg {
		width: 100%;
		height: 90px;
		background: #14161b;
		border-radius: 8px;
		cursor: pointer;
		touch-action: none;
	}
	.hit {
		stroke: #e5484d;
		stroke-width: 2;
		opacity: 0.8;
	}
	.still {
		stroke: #ffd23f;
		stroke-width: 2;
	}
	.healthline {
		fill: none;
		stroke: #fff;
		stroke-width: 1.5;
		vector-effect: non-scaling-stroke;
	}
	.cursor {
		stroke: #2de0ff;
		stroke-width: 2;
		vector-effect: non-scaling-stroke;
	}
	.axis {
		display: flex;
		justify-content: space-between;
		font-size: 12px;
		color: var(--quiet);
		margin-top: 2px;
	}
	.lower {
		display: flex;
		gap: 24px;
		flex-wrap: wrap;
		margin-top: 16px;
	}
	.events {
		flex: 2;
		min-width: 320px;
	}
	.holding {
		flex: 1;
		min-width: 220px;
	}
	.log {
		list-style: none;
		margin: 0;
		padding: 0;
		font-size: 13px;
		line-height: 1.55;
	}
	.log li.fact {
		color: var(--quiet);
	}
	.log li.act {
		color: #2a9d8f;
		font-weight: 600;
	}
	.swing {
		stroke: #fff;
		stroke-width: 2;
	}
	.intent .doing {
		font-size: 24px;
		font-weight: 700;
		line-height: 1.2;
	}
	.intent .whom {
		font-size: 15px;
	}
	.intent .raw {
		font-size: 13px;
		font-family: ui-monospace, monospace;
	}
	.intent .hand {
		font-size: 14px;
		color: #2a9d8f;
		font-weight: 600;
	}
	.intent .hand.quiet {
		color: var(--quiet);
		font-weight: 400;
	}
	.label.top {
		margin-top: 10px;
	}
	.badge {
		margin-left: 8px;
		padding: 2px 8px;
		border-radius: 4px;
		background: #2a9d8f;
		font-weight: 700;
	}
	.badge.fire {
		background: #e5604f;
	}
	.log li.hitline {
		color: #e5484d;
		font-weight: 600;
	}
	.log button {
		padding: 0 6px;
		font-size: 12px;
		font-variant-numeric: tabular-nums;
	}
	.inv {
		display: flex;
		flex-wrap: wrap;
		gap: 4px 12px;
		font-size: 13px;
	}
</style>
