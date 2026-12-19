<script lang="ts">
	import { base } from '$app/paths';
	import type { Step } from '$lib/progress';

	let { data } = $props();
	const REPO = 'https://github.com/BridgerB/ruststeve';

	const pct = (x: number | null, digits = 0) => (x == null ? '–' : `${(100 * x).toFixed(x > 0 && x < 0.01 ? 1 : digits)}%`);
	const n = (x: number) => x.toLocaleString('en-US');
	const denver = (iso: string | null) =>
		iso
			? new Date(iso).toLocaleString('en-US', { timeZone: 'America/Denver', month: 'short', day: 'numeric', hour: 'numeric', minute: '2-digit' })
			: '';
	const day = (iso: string | null) => (iso ? new Date(iso).toLocaleDateString('en-US', { timeZone: 'America/Denver', month: 'short', day: 'numeric' }) : '');
	// A step's own success rate, as a colour: where the bot is good and where it is not.
	const grade = (x: number | null) => (x == null ? 'none' : x >= 0.8 ? 'good' : x >= 0.4 ? 'fair' : 'bad');
	const issueSearch = (s: Step) => `${REPO}/issues?q=${encodeURIComponent(`is:issue is:open label:bot-failure "Bot stops at ${s.stage}"`)}`;

	const phases = $derived.by(() => {
		if (!data.ok) return [];
		const out: { phase: string; steps: { s: Step; i: number }[] }[] = [];
		data.p.steps.forEach((s, i) => {
			if (out.at(-1)?.phase !== s.phase) out.push({ phase: s.phase, steps: [] });
			out.at(-1)!.steps.push({ s, i });
		});
		return out;
	});

	// The nightly chart: x per night, y 0-100%.
	const W = 760, H = 240, L = 40, R = 230, T = 14, B = 28;
	// End labels, nudged apart so none overlap (16 px at least).
	const labelYs = (ys: number[]) => {
		const order = ys.map((y, i) => ({ y, i })).sort((a, b) => a.y - b.y);
		for (let k = 1; k < order.length; k++) order[k].y = Math.max(order[k].y, order[k - 1].y + 16);
		// Then from the bottom up: none below the plot, each still 16 px above the next.
		for (let k = order.length - 1; k >= 0; k--) order[k].y = Math.min(order[k].y, k === order.length - 1 ? H - B : order[k + 1].y - 16);
		const out: number[] = [];
		for (const o of order) out[o.i] = o.y;
		return out;
	};
	const COLORS = ['#2f7d4f', '#3f72af', '#1a8a8a', '#8a5cc2', '#c77d1a', '#c0392b'];
	const ends = $derived(
		data.ok ? labelYs(data.p.trend.lines.map((l) => Y([...l.values].reverse().find((x) => x != null) ?? 0))) : []
	);
	const X = (i: number, len: number) => L + (len <= 1 ? (W - L - R) / 2 : (i * (W - L - R)) / (len - 1));
	const Y = (v: number) => T + (1 - v) * (H - T - B);
</script>

<svelte:head>
	<title>ruststeve: spawn to credits</title>
	<meta name="description" content="How far ruststeve's Minecraft bots get from spawn toward the credits, where they stop, and what is being fixed." />
</svelte:head>

<main>
	<header>
		<h1>Spawn <span class="arrow">→</span> Credits</h1>
		<p class="sub">
			How far <a href={REPO}>ruststeve</a>'s Minecraft bots get on their own, from a fresh spawn on a world they have never seen, in one life.
		</p>
		<nav class="window">
			<a href="{base}/" class:on={data.window === '7d'}>Last 7 days</a>
			<a href="{base}/?w=all" class:on={data.window === 'all'}>All time</a>
		</nav>
	</header>

	{#if !data.ok}
		<p class="error">{data.error}</p>
	{:else}
		{@const p = data.p}
		<section class="tiles">
			<div class="tile">
				<div class="big">{p.wins}</div>
				<div class="label">wins from spawn</div>
			</div>
			<div class="tile">
				<div class="big small">{p.furthest?.name ?? 'nothing yet'}</div>
				<div class="label">furthest any bot has got{p.furthest?.at ? `, ${day(p.furthest.at)}` : ''}</div>
			</div>
			<div class="tile">
				<div class="big">{p.projected.rate == null ? '–' : pct(p.projected.rate, p.projected.rate < 0.1 ? 1 : 0)}</div>
				<div class="label">
					projected win rate: every step's success multiplied{#if p.projected.limit}; held down by {p.projected.limit}{#if p.projected.limitPass != null}
							at {pct(p.projected.limitPass)}{:else} (no tries yet){/if}{/if}
				</div>
			</div>
			{#if p.worst}
				<div class="tile warn">
					<div class="big small">{p.steps[p.worst.step].name}</div>
					<div class="label">the biggest loss: {pct(p.worst.share)} of all bots stop on the way here</div>
				</div>
			{/if}
		</section>

		<a class="watch" href="{base}/replay">
			<b>Watch one stuck bot</b>
			<span>It had its portal kit after 77 minutes, needed only water, and spent its last 23,000 ticks boxed in on one block in a cave, every stair refused for want of a floor (sprint of Dec 18, 5 AM). Scrub through and see where it went wrong.</span>
		</a>

		<section>
			<h2>How far {n(p.bots)} bots got</h2>
			<p class="note">
				The bar is the share of all bots that got this far from spawn. "Step success" is how often a bot that starts the step
				finishes it, counting every bot that tried (including late-game practice runs that start part way), so it shows how good the bot
				is at each step even where few get that far from spawn.
			</p>

			{#each phases as ph}
				<h3>{ph.phase}</h3>
				<ol class="ladder">
					{#each ph.steps as { s, i }}
						<li class="step" class:worst={p.worst?.step === i} class:none={s.reached === 0}>
							<div class="what">
								<div class="name">{s.name}</div>
								<div class="detail">{s.detail}</div>
							</div>
							<div class="barwrap" title="{n(s.reached)} of {n(p.bots)} bots">
								<div class="bar"><div class="fill" style="width: {Math.max(s.share * 100, s.reached ? 0.6 : 0)}%"></div></div>
								<span class="val">{pct(s.share)}<span class="count">{n(s.reached)} bots</span></span>
							</div>
							<div class="numbers">
								{#if s.lost > 0}<div class="lost">−{n(s.lost)} lost here</div>{/if}
								<div class="pass {grade(s.pass)}" title="{n(s.tries)} tries">
									step success {pct(s.pass)}{#if s.tries > 0 && s.tries < 50}<span class="few"> ({s.tries} tries)</span>{/if}
								</div>
							</div>
							{#if s.issues.length}
								<div class="issues">
									{#each s.issues.slice(0, 4) as iss}
										<a class="issue" class:working={iss.agent || iss.prs.length} href="{REPO}/issues/{iss.number}">
											<span class="num">#{iss.number}</span>
											<span class="why">{iss.reason}</span>
											<span class="bots">{iss.bots} bots</span>
											{#if iss.agent}<span class="who">{iss.agent} on it</span>{/if}
											{#if iss.prs.length}<span class="who">fix in PR #{iss.prs[0]}</span>{/if}
										</a>
									{/each}
									{#if s.issues.length > 4}
										<a class="more" href={issueSearch(s)}>+{s.issues.length - 4} more open issues</a>
									{/if}
								</div>
							{/if}
						</li>
					{/each}
				</ol>
			{/each}
		</section>

		{#if p.trend.nights.length}
			<section>
				<h2>Sprint by sprint, the same 8 worlds</h2>
				<p class="note">Four times a day the same 8 worlds are raced from spawn, 14 bots each, for one game hour: the fairest view of whether the bot is getting better. From Dec 12 the bot takes the lean route (no armour before the Nether).</p>
				<svg viewBox="0 0 {W} {H}" class="chart" role="img" aria-label="Share of bots reaching each milestone, night by night">
					{#each [0, 0.25, 0.5, 0.75, 1] as g}
						<line x1={L} x2={W - R} y1={Y(g)} y2={Y(g)} class="grid" />
						<text x={L - 6} y={Y(g) + 4} class="axis" text-anchor="end">{g * 100}%</text>
					{/each}
					{#each p.trend.nights as night, i}
						<text x={X(i, p.trend.nights.length)} y={H - 8} class="axis" text-anchor="middle">{night.slice(5)}</text>
					{/each}
					{#each p.trend.lines as line, k}
						{@const pts = line.values.map((v, i) => (v == null ? null : [X(i, line.values.length), Y(v)] as const)).filter((x) => x != null)}
						<polyline points={pts.map((q) => q.join(',')).join(' ')} fill="none" stroke={COLORS[k]} stroke-width="2.5" />
						{#each pts as q}<circle cx={q[0]} cy={q[1]} r="3" fill={COLORS[k]} />{/each}
						{#if pts.length}
							<text x={pts.at(-1)![0] + 10} y={ends[k] + 4} fill={COLORS[k]} class="line-label">{line.name} {pct(line.values.at(-1) ?? null)}</text>
						{/if}
					{/each}
				</svg>
			</section>
		{/if}

		{#if p.gym.legs.length}
			<section>
				<h2>Practice, step by step</h2>
				<p class="note">
					Bots started right before each step, on worlds the bot was never tuned on, in short races, so the late game gets tries
					without waiting for a bot to walk there from spawn. "Real" resumes a real bot's snapshot. "Practice" is a made-up kit on a
					fresh world: it shows what breaks, and never counts as a result. {p.gym.races} races read, {p.gym.waiting} running.
				</p>
				<table class="agents">
					<tbody>
						{#each p.gym.legs as g}
							<tr>
								<td class="agent">{g.name}</td>
								<td>
									<b>{g.passed} of {g.tries}</b> passed ({pct(g.tries ? g.passed / g.tries : null)}) on {g.worlds}
									{g.worlds === 1 ? 'world' : 'worlds'}{#if g.causes.length}: {g.causes
											.map((c) => `${c.title.replace(/^Bot stops at [a-z0-9_]+: /, '')} (${c.bots})`)
											.join(', ')}{/if}
								</td>
								<td class="where">{g.kind}</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</section>
		{/if}

		<section>
			<h2>What the agents are working on</h2>
			<table class="agents">
				<tbody>
					{#each p.agents as a}
						<tr>
							<td class="agent">{a.name}</td>
							<td>
								{#if a.issue}<a href="{REPO}/issues/{a.issue}">#{a.issue}</a>{/if}
								{a.title ? a.title.replace(/^Bot stops at [a-z0-9_]+: /, '') : '(closed issue)'}
							</td>
							<td class="where">{a.step}</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</section>

		<footer>
			Updated {denver(p.built)} Denver time, from the race results of {p.store}. Counted: bots that started from spawn in the wide and
			nightly races, which run on fresh random worlds and a fixed set. <a href="{REPO}/issues?q=is%3Aissue+is%3Aopen+label%3Abot-failure">All open bot-failure issues</a>.
		</footer>
	{/if}
</main>

<style>
	.watch {
		display: block;
		margin: 16px 0 0;
		padding: 12px 16px;
		border: 1px solid var(--fill);
		border-radius: 10px;
		background: var(--card);
		text-decoration: none;
		color: var(--ink);
	}
	.watch b {
		color: var(--fill);
		margin-right: 8px;
	}
	main {
		max-width: 920px;
		margin: 0 auto;
		padding: 32px 20px 64px;
	}
	a {
		color: var(--fill);
	}
	h1 {
		font-size: 2.4rem;
		margin: 0;
		letter-spacing: -0.02em;
	}
	.arrow {
		color: var(--quiet);
	}
	h2 {
		font-size: 1.35rem;
		margin: 40px 0 6px;
	}
	h3 {
		font-size: 0.8rem;
		text-transform: uppercase;
		letter-spacing: 0.08em;
		color: var(--quiet);
		margin: 22px 0 8px;
	}
	.sub,
	.note,
	footer {
		color: var(--quiet);
	}
	.note {
		font-size: 0.9rem;
		margin: 0 0 8px;
		max-width: 70ch;
	}
	.window {
		display: flex;
		gap: 6px;
		margin-top: 12px;
	}
	.window a {
		padding: 4px 12px;
		border-radius: 999px;
		border: 1px solid var(--line);
		text-decoration: none;
		color: var(--quiet);
		font-size: 0.9rem;
	}
	.window a.on {
		background: var(--ink);
		color: var(--bg);
		border-color: var(--ink);
	}
	.tiles {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
		gap: 12px;
		margin-top: 24px;
	}
	.tile {
		background: var(--card);
		border: 1px solid var(--line);
		border-radius: 12px;
		padding: 16px;
	}
	.tile.warn {
		background: var(--warn-bg);
		border-color: var(--bad);
	}
	.big {
		font-size: 2.2rem;
		font-weight: 700;
		line-height: 1.1;
	}
	.big.small {
		font-size: 1.3rem;
	}
	.label {
		color: var(--quiet);
		font-size: 0.9rem;
		margin-top: 4px;
	}
	.ladder {
		list-style: none;
		padding: 0;
		margin: 0;
		display: grid;
		gap: 8px;
	}
	.step {
		display: grid;
		grid-template-columns: 210px 1fr 170px;
		gap: 6px 16px;
		align-items: center;
		background: var(--card);
		border: 1px solid var(--line);
		border-radius: 10px;
		padding: 10px 14px;
	}
	.step.worst {
		border: 2px solid var(--bad);
	}
	.step.none {
		opacity: 0.55;
	}
	.name {
		font-weight: 650;
	}
	.detail {
		font-size: 0.8rem;
		color: var(--quiet);
	}
	.bar {
		position: relative;
		height: 16px;
		background: var(--track);
		border-radius: 6px;
		overflow: hidden;
	}
	.fill {
		position: absolute;
		inset: 0 auto 0 0;
		background: var(--fill);
		border-radius: 6px;
	}
	.barwrap {
		display: grid;
		grid-template-columns: 1fr 84px;
		gap: 12px;
		align-items: center;
	}
	.val {
		font-weight: 700;
		font-size: 1.05rem;
		line-height: 1.15;
	}
	.count {
		display: block;
		font-weight: 400;
		font-size: 0.75rem;
		color: var(--quiet);
	}
	.numbers {
		font-size: 0.85rem;
		text-align: right;
	}
	.lost {
		color: var(--bad);
		font-weight: 600;
	}
	.pass.good {
		color: var(--good);
	}
	.pass.fair {
		color: var(--fair);
	}
	.pass.bad {
		color: var(--bad);
	}
	.pass.none,
	.few {
		color: var(--quiet);
	}
	.issues {
		grid-column: 1 / -1;
		display: flex;
		flex-wrap: wrap;
		gap: 6px;
	}
	.issue,
	.more {
		display: inline-flex;
		gap: 6px;
		align-items: baseline;
		font-size: 0.8rem;
		padding: 3px 9px;
		border-radius: 999px;
		border: 1px solid var(--line);
		text-decoration: none;
		color: var(--ink);
	}
	.issue.working {
		border-color: var(--good);
	}
	.num {
		color: var(--quiet);
	}
	.bots {
		color: var(--quiet);
	}
	.who {
		color: var(--good);
		font-weight: 600;
	}
	.more {
		color: var(--fill);
	}
	.chart {
		width: 100%;
		height: auto;
		background: var(--card);
		border: 1px solid var(--line);
		border-radius: 12px;
	}
	.grid {
		stroke: var(--line);
	}
	.axis {
		fill: var(--quiet);
		font-size: 11px;
	}
	.line-label {
		font-size: 12px;
		font-weight: 600;
	}
	.agents {
		width: 100%;
		border-collapse: collapse;
		background: var(--card);
		border: 1px solid var(--line);
		border-radius: 12px;
		overflow: hidden;
	}
	.agents td {
		padding: 8px 12px;
		border-top: 1px solid var(--line);
		font-size: 0.9rem;
	}
	.agent {
		font-weight: 600;
		white-space: nowrap;
	}
	.where {
		color: var(--quiet);
		white-space: nowrap;
	}
	footer {
		font-size: 0.8rem;
		margin-top: 40px;
	}
	.error {
		color: var(--bad);
	}
	@media (max-width: 640px) {
		.step {
			grid-template-columns: 1fr;
		}
		.numbers {
			text-align: left;
			display: flex;
			gap: 12px;
		}
	}
</style>
