import { base } from '$app/paths';
import type { ReplayIndex, View } from '$lib/replay';

// `?run=<race run>&bot=<bot>` plays that bot's recording; with neither, the page lists the
// recordings it has (the lead case of each open bot-failure issue, scripts/fetch-replays.ts).
export const load = async ({ url, fetch }) => {
	const run = url.searchParams.get('run') ?? '';
	const bot = url.searchParams.get('bot') ?? '';
	const at = Number(url.searchParams.get('t') ?? '');
	const listed = await fetch(`${base}/data/replay/index.json`);
	const index = listed.ok ? ((await listed.json()) as ReplayIndex) : [];
	if (!/^\d+$/.test(run) || !/^[a-z0-9-]+$/.test(bot)) return { index, run: '', bot: '', view: null, error: '', at: null };
	const res = await fetch(`${base}/data/replay/${run}-${bot}.json`);
	if (!res.ok) return { index, run, bot, view: null, error: `no recording of ${bot} in race ${run} here (${res.status})`, at: null };
	return { index, run, bot, view: (await res.json()) as View, error: '', at: Number.isFinite(at) && at > 0 ? at : null };
};
