import { base } from '$app/paths';
import { parseFilter } from '$lib/tracker/road';
import { viewKey } from '$lib/tracker/views';
import type { Running } from '$lib/tracker/insight';
import type { roadView } from '$lib/tracker/views';

// The Road: the funnel and where it leaks. The numbers were folded in the Pages workflow, one
// small file per filter; this page fetches only the one it shows.
export const load = async ({ url, fetch }) => {
	const f = parseFilter(url.searchParams);
	const bySeed = url.searchParams.get('by') === 'seed' && f.seed == null && f.race == null;
	const running: Running[] = await fetch(`${base}/data/running.json`).then((r) => (r.ok ? r.json() : []), () => []);
	const res = await fetch(`${base}/data/road/${viewKey(f, bySeed ? '.byseed' : '')}.json`);
	if (!res.ok) return { ok: false as const, filter: f, error: `no view for this filter (${res.status})`, running };
	return { ...((await res.json()) as ReturnType<typeof roadView>), running };
};
