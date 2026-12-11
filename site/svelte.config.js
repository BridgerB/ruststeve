import adapter from '@sveltejs/adapter-static';

// A static site for GitHub Pages: every page renders in the browser from small precomputed
// JSON views (static/data/, written by scripts/build-data.ts in the Pages workflow).
export default {
	kit: {
		adapter: adapter({ fallback: '404.html' }),
		paths: { base: process.env.BASE_PATH ?? '' }
	}
};
