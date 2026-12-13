import { base } from '$app/paths';
import type { Ledger, Meta, View } from '$lib/replay/types';

// One replay: three static files under static/replay-data/<id>/. The view is kept gzipped (a
// tenth the size, and under the repository's file limit) and unpacked here by the browser.
export const load = async ({ url, fetch }) => {
	const id = url.searchParams.get('bot') ?? 'rs-l00-b01';
	if (!/^[a-z0-9-]+$/.test(id)) return { ok: false as const, error: 'no such replay' };
	const dir = `${base}/replay-data/${id}`;
	const [meta, view, ledger] = await Promise.all(['meta.json', 'view.json.gz.bin', 'tasks.json'].map((f) => fetch(`${dir}/${f}`)));
	if (!meta.ok || !view.ok || !ledger.ok) return { ok: false as const, error: `no replay for ${id}` };
	return {
		ok: true as const,
		meta: (await meta.json()) as Meta,
		view: (await new Response(view.body!.pipeThrough(new DecompressionStream('gzip'))).json()) as View,
		ledger: (await ledger.json()) as Ledger
	};
};
