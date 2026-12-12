<script lang="ts">
	let { children } = $props();
</script>

{@render children()}

<style>
	:global(:root) {
		--bg: #fbfaf7;
		--card: #ffffff;
		--ink: #1d1d1f;
		--quiet: #6b6b70;
		--line: #e6e3dc;
		--track: #eeebe4;
		--fill: #3f72af;
		--good: #2f7d4f;
		--fair: #b7791f;
		--bad: #c0392b;
		--warn-bg: #fdf1ee;
	}
	@media (prefers-color-scheme: dark) {
		:global(:root) {
			--bg: #141416;
			--card: #1c1c1f;
			--ink: #ececef;
			--quiet: #9a9aa2;
			--line: #2c2c31;
			--track: #2a2a2f;
			--fill: #5b8fd0;
			--good: #4caf73;
			--fair: #e0a33a;
			--bad: #e5604f;
			--warn-bg: #2a1c1a;
		}
	}
	:global(body) {
		margin: 0;
		background: var(--bg);
		color: var(--ink);
		font: 16px/1.5 -apple-system, BlinkMacSystemFont, 'Segoe UI', Inter, Roboto, sans-serif;
	}
</style>
