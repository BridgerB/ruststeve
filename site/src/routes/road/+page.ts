import { redirect } from '@sveltejs/kit';
import { base } from '$app/paths';

// The old Road and Trends pages are now the one page.
export const load = () => redirect(307, `${base}/`);
