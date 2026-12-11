import { base } from '$app/paths';
import { parseFilter } from '$lib/tracker/road';
import { viewKey, type trendsView } from '$lib/tracker/views';

// Trends: the road over time or over merges to main. One small precomputed file per filter.
export const load = async ({ url, fetch }) => {
	const f = parseFilter(url.searchParams, { main: true, window: '30d', races: 'all' });
	const x = url.searchParams.get('x') === 'merge' ? 'merge' : 'day';
	const res = await fetch(`${base}/data/trends/${viewKey(f, `.${x}`)}.json`);
	if (!res.ok) return { ok: false as const, filter: f, x, error: `no view for this filter (${res.status})` };
	return (await res.json()) as ReturnType<typeof trendsView>;
};
