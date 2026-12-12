<script lang="ts">
	import { base } from '$app/paths';
	import Player from '$lib/Player.svelte';
	import { clock, words } from '$lib/replay';

	let { data } = $props();
	const REPO = 'https://github.com/BridgerB/ruststeve';
	const entry = $derived(data.index.find((e) => e.run === data.run && e.bot === data.bot) ?? null);
	const reason = (title: string) => title.replace(/^Bot stops at ([a-z0-9_]+): /, (_, s: string) => `${words(s)}: `);
</script>

<svelte:head>
	<title>ruststeve: watch a bot{data.bot ? ` (${data.bot})` : ''}</title>
	<meta name="description" content="One of ruststeve's Minecraft bots, replayed from its own recording: where it went, what it saw and where it stopped." />
</svelte:head>

<main>
	<header>
		<p class="back"><a href="{base}/">← Spawn to credits</a>{#if data.view}<a href="{base}/replay">All recordings</a>{/if}</p>
		{#if data.view}
			<h1>{entry ? reason(entry.title) : `Bot ${data.bot}`}</h1>
			<p class="sub">
				{data.bot} in <a href="{REPO}/releases/tag/race-{data.run}">race {data.run}</a>{#if entry}, on the world "{entry.seed}"{/if}, replayed from
				its own recording: the world as the bot knew it, never the server's.
				{#if entry}This is the case of <a href="{REPO}/issues/{entry.issue}">issue #{entry.issue}</a>.{/if}
			</p>
		{:else}
			<h1>Watch a bot</h1>
			<p class="sub">Each open failure's bot, replayed from its own recording: where it went, what it saw and where it stopped.</p>
		{/if}
	</header>

	{#if data.error}<p class="error">{data.error}</p>{/if}

	{#if data.view}
		{#key `${data.run}-${data.bot}`}
			<Player view={data.view} start={data.at} />
		{/key}
	{:else if data.index.length}
		<table>
			<thead>
				<tr><th>Issue</th><th>Where it stops</th><th>World</th><th>Got to</th><th>Ran</th></tr>
			</thead>
			<tbody>
				{#each data.index as e}
					<tr>
						<td><a href="{REPO}/issues/{e.issue}">#{e.issue}</a></td>
						<td><a href="{base}/replay?run={e.run}&bot={e.bot}">{reason(e.title)}</a></td>
						<td>{e.seed}</td>
						<td>{words(e.reached)}</td>
						<td class="num">{clock(e.ticks)}</td>
					</tr>
				{/each}
			</tbody>
		</table>
	{:else}
		<p class="sub">No recordings here yet: a race renders one for each stuck bot, and the next build of this site picks up the open issues' cases.</p>
	{/if}
</main>

<style>
	main {
		max-width: 920px;
		margin: 0 auto;
		padding: 32px 20px 64px;
	}
	a {
		color: var(--fill);
	}
	h1 {
		font-size: 1.8rem;
		margin: 0;
		letter-spacing: -0.02em;
	}
	.back {
		margin: 0 0 8px;
		font-size: 0.9rem;
		display: flex;
		gap: 16px;
	}
	.sub {
		color: var(--quiet);
		max-width: 75ch;
		margin: 6px 0 20px;
	}
	.error {
		color: var(--bad);
	}
	table {
		width: 100%;
		border-collapse: collapse;
		background: var(--card);
		border: 1px solid var(--line);
		border-radius: 12px;
		overflow: hidden;
		font-size: 0.9rem;
	}
	th {
		text-align: left;
		color: var(--quiet);
		font-weight: 500;
		font-size: 0.8rem;
	}
	th,
	td {
		padding: 8px 12px;
		border-top: 1px solid var(--line);
	}
	.num {
		font-variant-numeric: tabular-nums;
	}
</style>
