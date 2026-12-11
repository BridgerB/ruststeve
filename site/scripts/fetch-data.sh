#!/usr/bin/env bash
# Gather what scripts/build-data.ts reads, into work/: the insight export, main's merges and the
# races running now. Everything is public: the export is a release asset of BridgerB/ruststeve.
set -euo pipefail
R=BridgerB/ruststeve
W=${1:-work}
mkdir -p "$W"
url() { echo "https://github.com/$R/releases/download/$1/$2"; }

# 1. The insight export (a few hundred KB compressed; never shipped to the browser).
curl -fsSL --retry 4 --retry-all-errors -o "$W/dashboard.json.zst" "$(url insight-latest dashboard.json.zst)"
zstd -q -d -f "$W/dashboard.json.zst" -o "$W/dashboard.json"

# 2. Main's first-parent merges for Trends' merge axis, and which merge brought in each commit.
git clone -q --bare --filter=blob:none "https://github.com/$R.git" "$W/ruststeve.git"
git -C "$W/ruststeve.git" log --first-parent --format='%H%x09%cI%x09%s' -n 400 main >"$W/merges.tsv"
: >"$W/commit-merge.tsv"
while IFS=$'\t' read -r m _ _; do
  if git -C "$W/ruststeve.git" rev-parse -q --verify "$m^2" >/dev/null; then
    git -C "$W/ruststeve.git" rev-list "$m^1..$m" | sed "s/\$/\t$m/" >>"$W/commit-merge.tsv"
  else
    printf '%s\t%s\n' "$m" "$m" >>"$W/commit-merge.tsv"
  fi
done <"$W/merges.tsv"

# 3. Running now: each in-progress race's lanes' progress lines.
now=$(date -u +%Y-%m-%dT%H:%M:%SZ)
{
  echo "["
  sep=""
  for id in $(gh run list -R "$R" --workflow race.yml --status in_progress --limit 20 --json databaseId --jq '.[].databaseId' || true); do
    tag="race-$id"
    lanes=$(curl -fsSL "$(url "$tag" lanes.toml)" 2>/dev/null | grep -c '^\[\[lane\]\]' || true)
    for ((n = 0; n < ${lanes:-0}; n++)); do
      text=$(curl -fsSL "$(url "$tag" "progress-lane-$n.txt")" 2>/dev/null) || continue
      printf '%s{"tag":"%s","lane":%d,"updated":"%s","text":%s}\n' "$sep" "$tag" "$n" "$now" "$(printf '%s' "$text" | jq -Rs .)"
      sep=","
    done
  done
  echo "]"
} >"$W/running.json"
echo "fetched: $(stat -c %s "$W/dashboard.json") bytes of export, $(wc -l <"$W/merges.tsv") merges, $(jq length "$W/running.json") running lanes"
