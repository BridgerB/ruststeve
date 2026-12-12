#!/usr/bin/env bash
# Gather what scripts/build-data.ts reads, into work/: the insight export, the open bot-failure
# issues, the open PRs, and the fleet branch (who works on what). All of it is public.
set -euo pipefail
R=BridgerB/ruststeve
W=${1:-work}
mkdir -p "$W"
curl -fsSL --retry 4 --retry-all-errors -o "$W/dashboard.json.zst" "https://github.com/$R/releases/download/insight-latest/dashboard.json.zst"
zstd -q -d -f "$W/dashboard.json.zst" -o "$W/dashboard.json"
gh issue list -R "$R" --label bot-failure --state open --limit 500 --json number,title,body >"$W/issues.json"
gh pr list -R "$R" --state open --limit 100 --json number,title,body >"$W/prs.json"
rm -rf "$W/fleet"; git clone -q --depth 1 --branch fleet "https://github.com/$R.git" "$W/fleet"
echo "fetched: $(stat -c %s "$W/dashboard.json") bytes of export, $(jq length "$W/issues.json") open issues, $(jq length "$W/prs.json") open PRs"
# The replay page: each open issue's case, as its race rendered it (scripts/fetch-replays.ts).
node "$(dirname "$0")/fetch-replays.ts" "$W"
