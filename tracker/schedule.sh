#!/usr/bin/env bash
# No-LLM dispatcher for the two standing races, called by status.sh every cycle (and runnable alone).
# Idempotent: it asks the runner scheduler for a race only when none good exists, so a missed cycle, a cancelled or
# failed run, or a dead cron is caught up at the next call. Races go only through run-request (who = $CC_CHAT).
#  - sprint (Dec 12, the 24-hour push; it is also the nightly scoreboard): the first eight seeds, 14 bots each from
#    spawn, cap 72000, on main, scoreboard=true, whenever the newest good one was asked for more than 5.5 h ago (so
#    one at least every 6 h, four points a day on the page's chart; a day can no longer be skipped).
#  - wide: a wide race from spawn whenever the newest good one started more than 5.5 h ago (one at least every 6 h).
# Good = queued, running, success, or a failure that ran 40 minutes or more: a lane that lost a bot to the harness
# fails the run, but its publish still releases the batches (race 48815558272). A quick failure (the pre-flight,
# a cancel) is retried: at most 3 in 6 h, then an ALERT line.
# minutes: the pre-flight wants cap/1200 + 20 (72000 -> 80, 288000 -> 260); hal's tracker passed 100 and 350.
set -u
# Dec 17: off. hal's tracker-loop.sh owns the 4-hour sprint (4 fixed + 4 fresh worlds); the wide race is paused.
exit 0
export PATH="/usr/local/cargo/bin:/usr/local/bin:/usr/bin:/bin:$PATH"
R=BridgerB/ruststeve
export TZ=America/Denver
log() { echo "$(date '+%F %R') schedule: $*"; }
# hal's tracker asks for both every 6 h; this script is the backstop and asks only when one is 30 minutes late
# (Dec 12: at 5.5 h it asked for sprint 499 eighteen minutes before hal's own started, a second 9-job race).
LATE=23400
SEEDS8=typecraft,far-stronghold,far-fortress,badlands,cold,jungle,pale-garden,shore
queue=$(curl -fsS -H "authorization: Bearer $CC_CLOUD_KEY" "$CC_CLOUD_URL/runs" 2>/dev/null) || { log "scheduler unreachable"; exit 0; }
runs=$(gh api "repos/$R/actions/workflows/race.yml/runs?branch=main&per_page=100" --jq '[.workflow_runs[]|{id,t:(.created_at|fromdateiso8601),u:(.updated_at|fromdateiso8601),c:.conclusion,n:.display_title}]' 2>/dev/null) || { log "github unreachable"; exit 0; }
# queued <regex>: requests waiting whose note matches, whoever asked (hal's tracker notes its wide "wide" and its
# sprint "scoreboard <date>-<n>", this script "tracker: wide" and "tracker: sprint ...": both count, or two get asked).
queued() { echo "$queue" | jq --arg p "$1" '[.queue[]?|select((.note//"")|test($p))]|length'; }
now=$(date +%s)
GOOD='(.c==null or .c=="success" or (.c=="failure" and (.u-.t)>=2400))'
# newest <jq filter on a run>: seconds since the newest good run that matches was created.
newest() { echo "$runs" | jq --argjson now "$now" --arg seeds "$SEEDS8" "[.[]|select(($1) and $GOOD)|.t]|max // 0|\$now-."; }
# quick <jq filter>: runs that match, made in the last 6 h, that are not good (pre-flight refusals, cancels).
quick() { echo "$runs" | jq --argjson now "$now" --arg seeds "$SEEDS8" "[.[]|select(($1) and (\$now-.t)<21600 and ($GOOD|not))]|length"; }

SB='(.n|contains("cap 72000") and contains("seed "+$seeds))'
age=$(newest "$SB")
bad=$(quick "$SB")
q=$(queued "^tracker: sprint|^scoreboard ")
if [ "$age" -lt $LATE ]; then log "sprint ok (newest good $((age/60)) min ago)"
elif [ "$q" -ge 1 ]; then log "sprint queued"
elif [ "$bad" -ge 3 ]; then log "ALERT sprint failed fast $bad times in 6 h, not retrying"
else
  out=$(run-request race.yml main --priority verify --jobs 9 --note "tracker: sprint $(date '+%F %R')" lanes=1 bots=14 start=spawn cap=72000 minutes=100 goal=race hold=false scoreboard=true seed="$SEEDS8" 2>&1)
  log "sprint requested (newest good $((age/60)) min ago, quick failures $bad): $out"
fi

W='(.n|contains(", wide"))'
age=$(newest "$W")
bad=$(quick "$W")
q=$(queued "^(tracker: )?wide$")
if [ "$age" -lt $LATE ]; then log "wide ok (newest good $((age/60)) min ago)"
elif [ "$q" -ge 1 ]; then log "wide queued"
elif [ "$bad" -ge 3 ]; then log "ALERT wide failed fast $bad times in 6 h, not retrying"
else
  f1=fresh-$(od -An -N8 -tu8 /dev/urandom | tr -d ' ')
  f2=fresh-$(od -An -N8 -tu8 /dev/urandom | tr -d ' ')
  out=$(run-request race.yml main --priority relay --jobs 7 --note "tracker: wide" lanes=1 bots=14 start=spawn cap=288000 minutes=350 goal=race hold=false wide=true seed="$f1,$f2,near-wreck,mountain-portal,wreck-treasure,beached-wreck" 2>&1)
  log "wide requested (newest good $((age/60)) min ago): $out"
fi
