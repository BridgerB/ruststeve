# site: the Road and Trends pages

A static SvelteKit site on GitHub Pages (https://bridgerb.github.io/ruststeve/road), the one part of this repository that is not Rust. Every 30 minutes `.github/workflows/pages.yml`:

1. fetches the insight export (`dashboard.json.zst` on the `insight-latest` release), main's merge list and the races running now (`scripts/fetch-data.sh`);
2. folds them into one small JSON view per filter (`scripts/build-data.ts`, about 9,000 files of ~10 KB);
3. builds the site and deploys it.

The browser fetches only the view it shows, never the export. Local: `pnpm install && scripts/fetch-data.sh work && node scripts/build-data.ts work static/data && pnpm dev`.
