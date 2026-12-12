# site: spawn to credits

One page, https://bridgerb.github.io/ruststeve/: how far the bots get from spawn toward the credits, where they stop, the open issues of each step and what each agent works on. A static SvelteKit site, the one part of this repository that is not Rust. Every 30 minutes `.github/workflows/pages.yml`:

1. fetches the insight export (`dashboard.json.zst` on the `insight-latest` release), the open bot-failure issues, the open PRs and the fleet branch (`scripts/fetch-data.sh`);
2. folds them into `static/data/progress-<window>.json`, about 13 KB each (`scripts/build-data.ts`);
3. builds the site and deploys it.

The browser fetches only the view it shows, never the export. Local: `pnpm install && scripts/fetch-data.sh work && node scripts/build-data.ts work static/data && pnpm dev`.

A second page, `/replay?run=<race run>&bot=<bot>`, plays one stuck bot from its own recording (a map cut at its head, a section, its path, mobs, inventory and health): the lead case of each open bot-failure issue, where its race published a view (`view-<bot>-<run>.json.zst`, the replay crate's `view` binary; `scripts/fetch-replays.ts`).
