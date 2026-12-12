#!/usr/bin/env bash
# No-LLM dispatcher for the two standing races, called by status.sh every cycle (and runnable alone).
# Idempotent: it asks the runner scheduler for a race only when none good exists, so a missed cycle, a cancelled or
# failed run, or a dead cron is caught up at the next call. Races go only through run-request (who = $CC_CHAT).
#  - scoreboard: once per Denver day, from 1:07 AM; the first eight seeds, 14 bots each from spawn, cap 72000.
#    A failed or cancelled run does not count; it is re-requested (at most 3 tries a day, then an ALERT line).
#  - wide: a wide race from spawn whenever the newest good one started more than 5.5 h ago (one at least every 6 h).
set -u
export PATH="/usr/local/cargo/bin:/usr/local/bin:/usr/bin:/bin:$PATH"
R=BridgerB/ruststeve
export TZ=America/Denver
log() { echo "$(date '+%F %R') schedule: $*"; }
SEEDS8=typecraft,far-stronghold,far-fortress,badlands,cold,jungle,pale-garden,shore
queue=$(curl -fsS -H "authorization: Bearer $CC_CLOUD_KEY" "$CC_CLOUD_URL/runs" 2>/dev/null) || { log "scheduler unreachable"; exit 0; }
runs=$(gh api "repos/$R/actions/workflows/race.yml/runs?branch=main&per_page=100" --jq '[.workflow_runs[]|{id,t:.created_at,c:.conclusion,n:.display_title}]' 2>/dev/null) || { log "github unreachable"; exit 0; }
queued() { echo "$queue" | jq --arg p "$1" '[.queue[]?|select((.note//"")|startswith($p))]|length'; }
day=$(date +%F)
hour=$(date +%H%M)
since=$(date -d "$day 00:00" +%s)
if [ "$hour" -ge 0107 ]; then
  sb='select((.t|fromdateiso8601)>=$since and (.n|contains("cap 72000") and contains("seed "+$seeds))'
  good=$(echo "$runs" | jq --argjson since "$since" --arg seeds "$SEEDS8" "[.[]|$sb and (.c==null or .c==\"success\"))]|length")
  bad=$(echo "$runs" | jq --argjson since "$since" --arg seeds "$SEEDS8" "[.[]|$sb and (.c==\"failure\" or .c==\"cancelled\"))]|length")
  q=$(queued "tracker: scoreboard $day")
  if [ "$good" -ge 1 ]; then log "scoreboard $day ok"
  elif [ "$q" -ge 1 ]; then log "scoreboard $day queued"
  elif [ "$bad" -ge 3 ]; then log "ALERT scoreboard $day failed $bad times, not retrying"
  else
    out=$(run-request race.yml main --priority verify --jobs 9 --note "tracker: scoreboard $day" lanes=1 bots=14 start=spawn cap=72000 goal=race hold=false scoreboard=true seed="$SEEDS8" 2>&1)
    log "scoreboard $day requested (earlier failures $bad): $out"
  fi
fi
latest=$(echo "$runs" | jq '[.[]|select((.n|contains(", wide")) and (.c==null or .c=="success"))|.t|fromdateiso8601]|max // 0')
age=$(( $(date +%s) - latest ))
q=$(queued "tracker: wide")
if [ "$age" -lt 19800 ]; then log "wide ok (newest good $((age/60)) min ago)"
elif [ "$q" -ge 1 ]; then log "wide queued"
else
  f1=fresh-$(od -An -N8 -tu8 /dev/urandom | tr -d ' ')
  f2=fresh-$(od -An -N8 -tu8 /dev/urandom | tr -d ' ')
  out=$(run-request race.yml main --priority relay --jobs 7 --note "tracker: wide" lanes=1 bots=14 start=spawn cap=288000 goal=race hold=false wide=true seed="$f1,$f2,near-wreck,mountain-portal,wreck-treasure,beached-wreck" 2>&1)
  log "wide requested (newest good $((age/60)) min ago): $out"
fi
