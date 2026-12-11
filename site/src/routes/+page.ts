import { base } from '$app/paths';
import type { Progress } from '$lib/progress';

// One small precomputed file per time window (scripts/build-data.ts).
export const load = async ({ url, fetch }) => {
	const window = url.searchParams.get('w') === 'all' ? 'all' : '7d';
	const res = await fetch(`${base}/data/progress-${window}.json`);
	if (!res.ok) return { ok: false as const, window, error: `no data yet (${res.status})` };
	return { ok: true as const, window, p: (await res.json()) as Progress };
};
