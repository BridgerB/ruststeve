#!/usr/bin/env bash
# No-LLM status writer for the ruststeve fleet, run by cc-cloud as a shell turn (every 5 minutes), like merger/merge-ready.sh.
# Appends scheduler, insight and canary lines to tracker/status.txt on the fleet branch (last 400 lines kept) and pushes.
set -u
export PATH="/usr/local/cargo/bin:/usr/local/bin:/usr/bin:/bin:$PATH"
R=BridgerB/ruststeve
F=/workspace/fleet
S=/workspace/scratch/status
[ -d "$F/.git" ] || git clone -q --branch fleet --single-branch https://github.com/$R "$F"
mkdir -p "$S"
git -C "$F" pull -q --rebase --autostash || exit 0
OUT=$F/tracker/status.txt
now() { TZ=America/Denver date '+%F %R'; }
NEW=$S/new.txt
: >"$NEW"
board=$(curl -fsS -H "authorization: Bearer $CC_CLOUD_KEY" "$CC_CLOUD_URL/runs" 2>/dev/null)
if [ -n "$board" ]; then
  echo "$(now) $(echo "$board" | jq -r -f "$F/tracker/sched.jq")" >>"$NEW"
else
  echo "$(now) scheduler: unreachable" >>"$NEW"
fi
if gh release download insight-latest -R $R -p dashboard.json.zst -D "$S" --clobber >/dev/null 2>&1 && zstd -dqf "$S/dashboard.json.zst" -o "$S/dash.json"; then
  TODAY=$(TZ=America/Denver date +%F)
  node "$F/tracker/canary.ts" "$S/dash.json" "$TODAY" 2>>"$S/err.txt" | while read -r l; do echo "$(now) $l" >>"$NEW"; done
else
  echo "$(now) insight: export not downloadable" >>"$NEW"
fi
bash "$F/tracker/schedule.sh" 2>>"$S/err.txt" >>"$NEW"
{ [ -f "$OUT" ] && grep -v '^# tracker status' "$OUT"; cat "$NEW"; } | tail -n 400 >"$S/body.txt"
{ echo "# tracker status, $(now) Denver"; cat "$S/body.txt"; } >"$OUT"
git -C "$F" add tracker/status.txt
git -C "$F" commit -qm "tracker: status" && { git -C "$F" push -q || { git -C "$F" pull -q --rebase --autostash && git -C "$F" push -q; }; }
exit 0
