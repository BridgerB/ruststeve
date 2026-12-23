<script lang="ts">
	// The clip's moment as the bot saw it: the blocks it knew of drawn as cubes, from its own
	// eyes along its own look, or from over its shoulder. Drawn from the clip's data, not from
	// the game: flat colours, boxes for mobs.
	import { onMount } from 'svelte';
	import * as THREE from 'three';
	import { colorOf, isFluid, isThin } from '$lib/replay/colors';
	import { sortOf, type Clip, type ClipEntity } from '$lib/replay/clip';

	type Props = {
		clip: Clip;
		cells: Uint16Array;
		centre: readonly [number, number, number];
		pos: readonly [number, number, number];
		yaw: number;
		pitch: number;
		entities: ClipEntity[];
		dim: string;
		fire: boolean;
		behind: boolean;
		width?: number;
		height?: number;
	};
	let { clip, cells, centre, pos, yaw, pitch, entities, dim, fire, behind, width = 760, height = 470 }: Props = $props();

	let canvas: HTMLCanvasElement | undefined = $state();
	let labels: HTMLCanvasElement | undefined = $state();
	let renderer: THREE.WebGLRenderer | null = null;
	const scene = new THREE.Scene();
	const camera = new THREE.PerspectiveCamera(75, width / height, 0.05, 200);
	const world = new THREE.Group();
	const mobs = new THREE.Group();
	scene.add(world, mobs, new THREE.AmbientLight(0xffffff, 1.5));
	const sun = new THREE.DirectionalLight(0xffffff, 1.6);
	sun.position.set(0.4, 1, 0.25);
	scene.add(sun);
	const box = new THREE.BoxGeometry(1, 1, 1);
	// Every cube's faces carry a darker rim, so a wall of one stone still reads as blocks.
	const rim = (() => {
		const c = document.createElement('canvas');
		c.width = c.height = 32;
		const g = c.getContext('2d')!;
		g.fillStyle = '#fff';
		g.fillRect(0, 0, 32, 32);
		g.strokeStyle = 'rgba(0,0,0,0.45)';
		g.lineWidth = 3;
		g.strokeRect(0, 0, 32, 32);
		const tex = new THREE.CanvasTexture(c);
		tex.colorSpace = THREE.SRGBColorSpace;
		return tex;
	})();
	// Whether the cell at a place is a whole block (or not known): what the eye cannot be in.
	const blocked = (x: number, y: number, z: number) => {
		const r = clip.radius;
		const side = 2 * r + 1;
		const ix = Math.floor(x) - (centre[0] - r), iy = Math.floor(y) - (centre[1] - clip.below), iz = Math.floor(z) - (centre[2] - r);
		if (ix < 0 || iy < 0 || iz < 0 || ix >= side || iz >= side || iy > clip.below + clip.above) return false;
		const i = cells[(iy * side + iz) * side + ix];
		return i === 1 || (i > 1 && !isFluid(clip.palette[i]) && !isThin(clip.palette[i]));
	};
	const COLOR = { hostile: 0xe5604f, shot: 0xffd23f, thing: 0xf0d000, animal: 0x9ccf8a } as const;
	// Width and height of a mob's box, by kind; anything else hostile is a person's size.
	const SIZE: Record<string, [number, number]> = {
		spider: [1.4, 0.9], cave_spider: [0.7, 0.5], creeper: [0.6, 1.7], enderman: [0.6, 2.9], ghast: [4, 4], slime: [1, 1],
		magma_cube: [1, 1], hoglin: [1.4, 1.4], blaze: [0.6, 1.8], phantom: [0.9, 0.5], bat: [0.5, 0.9], chicken: [0.4, 0.7],
		cow: [0.9, 1.4], pig: [0.9, 0.9], sheep: [0.9, 1.3], silverfish: [0.4, 0.3], wither_skeleton: [0.7, 2.4], warden: [0.9, 2.9]
	};

	// The cubes are built again only when the cells change: about once a game second.
	let built: Uint16Array | null = null;
	const build = () => {
		if (built === cells) return;
		built = cells;
		for (const m of [...world.children]) {
			world.remove(m);
			(m as THREE.InstancedMesh).dispose();
		}
		const r = clip.radius;
		const side = 2 * r + 1;
		const layers = clip.below + clip.above + 1;
		const names = clip.palette;
		const at = (ix: number, iy: number, iz: number) => (ix < 0 || iy < 0 || iz < 0 || ix >= side || iz >= side || iy >= layers ? -1 : cells[(iy * side + iz) * side + ix]);
		// A cell one can see through: air, a fluid, a plant, or the cube's edge.
		const clear = (i: number) => i <= 0 || isFluid(names[i]) || isThin(names[i]);
		const solid: [number, number, number, THREE.Color][] = [];
		const fluid: [number, number, number, THREE.Color][] = [];
		const thin: [number, number, number, THREE.Color][] = [];
		for (let iy = 0; iy < layers; iy++)
			for (let iz = 0; iz < side; iz++)
				for (let ix = 0; ix < side; ix++) {
					const i = at(ix, iy, iz);
					if (i <= 0) continue;
					const open = clear(at(ix + 1, iy, iz)) || clear(at(ix - 1, iy, iz)) || clear(at(ix, iy + 1, iz)) || clear(at(ix, iy - 1, iz)) || clear(at(ix, iy, iz + 1)) || clear(at(ix, iy, iz - 1));
					if (!open) continue;
					const x = centre[0] - r + ix + 0.5, y = centre[1] - clip.below + iy + 0.5, z = centre[2] - r + iz + 0.5;
					// Not known to the bot: drawn as dark rock, so it never sees through its own walls.
					const col = new THREE.Color(i === 1 ? '#22252b' : colorOf(names[i]));
					(i > 1 && isFluid(names[i]) ? fluid : i > 1 && isThin(names[i]) ? thin : solid).push([x, y, z, col]);
				}
		const mesh = (cubes: [number, number, number, THREE.Color][], material: THREE.Material, scale: number) => {
			if (!cubes.length) return;
			const m = new THREE.InstancedMesh(box, material, cubes.length);
			const t = new THREE.Matrix4();
			cubes.forEach(([x, y, z, col], k) => {
				t.makeScale(scale, scale, scale).setPosition(x, y - (1 - scale) / 2, z);
				m.setMatrixAt(k, t);
				m.setColorAt(k, col);
			});
			m.instanceMatrix.needsUpdate = true;
			if (m.instanceColor) m.instanceColor.needsUpdate = true;
			world.add(m);
		};
		mesh(solid, new THREE.MeshLambertMaterial({ map: rim }), 1);
		mesh(fluid, new THREE.MeshLambertMaterial({ transparent: true, opacity: 0.55, depthWrite: false }), 1);
		mesh(thin, new THREE.MeshLambertMaterial(), 0.35);
	};

	const draw = () => {
		if (!renderer || !labels) return;
		build();
		// Under a roof the far side of the known blocks is dark, not sky.
		// Below y 58 in the overworld is taken as under ground: the open side of a cave is not sky.
		let roofed = !dim.includes("nether") && !dim.includes("end") && pos[1] < 58;
		for (let y = pos[1] + 2; y <= centre[1] + clip.above; y++) roofed ||= blocked(pos[0], y, pos[2]);
		const sky = dim.includes('nether') ? 0x3a1210 : dim.includes('end') ? 0x120c1e : roofed ? 0x0b0c10 : 0x8fb8ee;
		scene.background = new THREE.Color(sky);
		scene.fog = new THREE.Fog(sky, clip.radius * 0.7, clip.radius * 1.25);
		// The game's look: yaw 0 faces south (+z), 90 west (−x); pitch 90 is straight down.
		const yr = (yaw * Math.PI) / 180, pr = (pitch * Math.PI) / 180;
		const dir = new THREE.Vector3(-Math.sin(yr) * Math.cos(pr), -Math.sin(pr), Math.cos(yr) * Math.cos(pr));
		const eye = new THREE.Vector3(pos[0], pos[1] + 1.62, pos[2]);
		if (behind) {
			// Back from the bot along its look, and up, as far as the rock behind it allows.
			let back = 0;
			for (let d = 0.5; d <= 4.5; d += 0.5) {
				if (blocked(eye.x - dir.x * d, eye.y - dir.y * d + d * 0.35, eye.z - dir.z * d)) break;
				back = d;
			}
			camera.position.copy(eye).addScaledVector(dir, -back).add(new THREE.Vector3(0, back * 0.35, 0));
		} else camera.position.copy(eye);
		camera.lookAt(eye.clone().addScaledVector(dir, 8));

		for (const m of [...mobs.children]) mobs.remove(m);
		const figure = (x: number, y: number, z: number, w: number, h: number, colour: number) => {
			const m = new THREE.Mesh(box, new THREE.MeshLambertMaterial({ color: colour }));
			m.scale.set(w, h, w);
			m.position.set(x, y + h / 2, z);
			mobs.add(m);
			return m;
		};
		const named: { at: THREE.Vector3; text: string; hostile: boolean }[] = [];
		for (const [, kind, ex, ey, ez, vx, vy, vz] of entities) {
			const sort = sortOf(kind);
			if (sort === 'shot') {
				// A shot is a rod along its heading.
				const m = figure(ex, ey, ez, 0.12, 0.12, COLOR.shot);
				const v = new THREE.Vector3(vx, vy, vz);
				if (v.lengthSq() > 1e-4) {
					m.scale.set(0.12, 0.12, 1.4);
					m.lookAt(new THREE.Vector3(ex, ey + 0.06, ez).add(v));
				}
				named.push({ at: new THREE.Vector3(ex, ey + 0.4, ez), text: kind.replaceAll('_', ' '), hostile: true });
				continue;
			}
			if (sort === 'thing') {
				figure(ex, ey, ez, 0.25, 0.25, COLOR.thing);
				continue;
			}
			const [w, h] = SIZE[kind] ?? (sort === 'hostile' || kind === 'player' ? [0.6, 1.9] : [0.7, 1.0]);
			figure(ex, ey, ez, w, h, kind === 'player' ? 0x6ad1e3 : COLOR[sort]);
			const d = Math.hypot(ex - pos[0], ey - pos[1], ez - pos[2]);
			named.push({ at: new THREE.Vector3(ex, ey + h + 0.3, ez), text: `${kind === 'player' ? 'another bot' : kind.replaceAll('_', ' ')} ${d.toFixed(0)}`, hostile: sort === 'hostile' });
		}
		if (behind) figure(pos[0], pos[1], pos[2], 0.6, 1.8, fire ? 0xff8a3d : 0x2de0ff);
		renderer.render(scene, camera);

		// Names over what is in view, and a mark at the middle of the bot's own look.
		const dpr = window.devicePixelRatio || 1;
		if (labels.width !== width * dpr) {
			labels.width = width * dpr;
			labels.height = height * dpr;
		}
		const ctx = labels.getContext('2d')!;
		ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
		ctx.clearRect(0, 0, width, height);
		ctx.font = '12px system-ui, sans-serif';
		ctx.textAlign = 'center';
		for (const n of named) {
			const p = n.at.clone().project(camera);
			if (p.z > 1 || p.z < -1 || Math.abs(p.x) > 1.05 || Math.abs(p.y) > 1.05) continue;
			const sx = ((p.x + 1) / 2) * width, sy = ((1 - p.y) / 2) * height;
			ctx.lineWidth = 3;
			ctx.strokeStyle = 'rgba(0,0,0,0.8)';
			ctx.strokeText(n.text, sx, sy);
			ctx.fillStyle = n.hostile ? '#ffb3a8' : '#fff';
			ctx.fillText(n.text, sx, sy);
		}
		if (!behind) {
			ctx.strokeStyle = 'rgba(255,255,255,0.85)';
			ctx.lineWidth = 1.5;
			ctx.beginPath();
			ctx.moveTo(width / 2 - 7, height / 2);
			ctx.lineTo(width / 2 + 7, height / 2);
			ctx.moveTo(width / 2, height / 2 - 7);
			ctx.lineTo(width / 2, height / 2 + 7);
			ctx.stroke();
		}
	};

	onMount(() => {
		renderer = new THREE.WebGLRenderer({ canvas: canvas!, antialias: true, preserveDrawingBuffer: true });
		renderer.setPixelRatio(window.devicePixelRatio || 1);
		renderer.setSize(width, height, false);
		draw();
		return () => {
			renderer?.dispose();
			renderer = null;
		};
	});
	$effect(() => {
		// Every input is read here so the picture follows the moment.
		void [cells, centre, pos, yaw, pitch, entities, dim, fire, behind];
		draw();
	});
</script>

<div class="eyes" style="width:{width}px;height:{height}px">
	<canvas bind:this={canvas} style="width:{width}px;height:{height}px"></canvas>
	<canvas class="labels" bind:this={labels} style="width:{width}px;height:{height}px"></canvas>
</div>

<style>
	.eyes {
		position: relative;
		max-width: 100%;
	}
	canvas {
		display: block;
		max-width: 100%;
	}
	.labels {
		position: absolute;
		left: 0;
		top: 0;
		pointer-events: none;
	}
</style>
