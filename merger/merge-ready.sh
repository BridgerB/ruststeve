#!/usr/bin/env bash
# No-LLM merger for the ruststeve fleet, run by cc-cloud as a shell turn of the chat "merger" every 20 minutes.
# Everything it keeps lives on the fleet branch (merger/), so the box itself holds nothing.
# Reads READY.txt lines: <date> <branch> <head> <ci-id> <pr-file> <Closes|Part of> #N
# For each line not yet done: open the PR (body from the pr-file), and merge it once
# its branch sits on main's tip with green CI and GitHub says CLEAN. A branch behind main
# gets one update-branch, and a later run merges it when its checks pass.
set -u
export PATH="/usr/local/cargo/bin:/usr/local/bin:/usr/bin:/bin:$PATH"
R=BridgerB/ruststeve
D=/workspace
REPO=$D/ruststeve
F=$D/fleet
[ -d "$REPO/.git" ] || git clone -q --filter=blob:none https://github.com/BridgerB/ruststeve "$REPO"
[ -d "$F/.git" ] || git clone -q --branch fleet --single-branch https://github.com/BridgerB/ruststeve "$F"
LOG=$F/merger/log.txt
# The fleet branch (BridgerB/ruststeve, branch fleet) holds READY lines, sign-offs and the merged list.
DONE=$F/merger/merged.txt
NOTES=$F/merger/notes.txt
UPDATED=$F/merger/updated.txt
touch "$DONE" "$NOTES" "$UPDATED" "$LOG"
# Branch CI starts only through the runner scheduler (Dec 11): the updated head needs its own run.
# A branch's ci.yml run for its current head is requested once, whoever asked: not while any ci request for
# the ref is queued or running, and not when a ci.yml run of that head sha already succeeded or is in flight
# (Dec 11: seven branches got two scheduled runs each, the merger's and the agent's, on one head).
ci_covered() {
  local ref="$1" sha
  sha=$(git -C "$REPO" rev-parse "origin/$ref" 2>/dev/null) || return 1
  if curl -fsS -H "authorization: Bearer $CC_CLOUD_KEY" "$CC_CLOUD_URL/runs" | jq -e --arg b "$ref" '(.queue[] | select(.ref == $b and .workflow == "ci.yml")), (.running[] | select(.branch == $b and .workflow == "ci"))' >/dev/null 2>&1; then return 0; fi
  [ "$(gh api "repos/$R/actions/workflows/ci.yml/runs?head_sha=$sha&per_page=30" --jq '[.workflow_runs[] | select(.conclusion == "success" or .status != "completed")] | length' 2>/dev/null || echo 0)" -gt 0 ]
}
request_ci() {
  if ci_covered "$1"; then return 0; fi
  curl -fsS -X POST -H "authorization: Bearer $CC_CLOUD_KEY" -H "content-type: application/json" \
    --data "{\"who\":\"merger\",\"workflow\":\"ci.yml\",\"ref\":\"$1\",\"priority\":\"merge-ci\",\"note\":\"merge $1\"}" "$CC_CLOUD_URL/runs" >>"$LOG" 2>&1 && log "$1: CI requested from the scheduler"
}
# main's own CI after a merge goes through the scheduler too (ci.yml no longer starts on a push to main).
request_main_ci() {
  sleep 20
  git -C "$REPO" fetch -q https://github.com/BridgerB/ruststeve "+refs/heads/*:refs/remotes/origin/*"
  request_ci main
}
log() { echo "$(TZ=America/Denver date '+%F %R') $*" >>"$LOG"; }
git -C "$REPO" fetch -q https://github.com/BridgerB/ruststeve "+refs/heads/*:refs/remotes/origin/*" || { log "fetch failed"; exit 0; }
# Leftovers from a run cut off mid-way (Dec 11: a dirty clone blocked every pull and push all day) are committed first.
git -C "$F" add merger >/dev/null 2>&1; git -C "$F" commit -qm "merger: leftovers" >/dev/null 2>&1
git -C "$F" pull -q --rebase --autostash || log "fleet pull failed"
ALL=$(mktemp); cat "$F/legacy/READY.txt" "$F"/agents/*/ready.txt >"$ALL" 2>/dev/null
VER=$(mktemp); cat "$F/director/verified.txt" >"$VER" 2>/dev/null
trap 'rm -f "$ALL" "$VER"' EXIT
while read -r day branch head ci prfile rest; do
  [ -z "${branch:-}" ] && continue
  key="$branch $head"
  grep -qxF "$key" "$DONE" && continue
  grep -qxF "$key" "$VER" || continue
  remote=$(git -C "$REPO" rev-parse --short=8 "origin/$branch" 2>/dev/null) || { log "$branch: no such branch"; continue; }
  pre=$(gh pr list -R $R --head "$branch" --state open --json number --jq '.[0].number // empty')
  if [ -z "$pre" ] && [ -n "$(gh pr list -R $R --head "$branch" --state merged --json number --jq '.[0].number // empty')" ] && ! grep -qF "$branch $head" <(tail -1 "$ALL"); then echo "$key" >>"$DONE"; continue; fi
  if ! { [ -n "$pre" ] && grep -qxF "$pre" "$UPDATED"; }; then
    case "$remote" in "$head"*|"${head:0:7}"*) ;; *)
      # A head that moved only by merging main (no new commits of the agent own) is still the verified work (Dec 11: 8 PRs sat all day on their own "merge main" commits).
      if git -C "$REPO" merge-base --is-ancestor "$head" "origin/$branch" 2>/dev/null && [ -z "$(git -C "$REPO" rev-list --no-merges "origin/$branch" "^$head" ^origin/main 2>/dev/null)" ]; then
        log "$branch: head moved by merging main only ($head -> $remote), still verified"
      else
        log "$branch: head moved ($head -> $remote), waiting for a new READY line"; continue
      fi ;; esac
  fi
  case "$prfile" in /*) body="$prfile";; *) body="$F/$prfile"; [ -f "$body" ] || body="$F/legacy/$(basename "$prfile")";; esac; [ -f "$body" ] || { log "$branch: no $prfile"; continue; }
  if grep -qiE 'co-authored|generated with|claude\.(ai|com)' "$body"; then log "$branch: attribution in $prfile, skipped"; continue; fi
  num=$(gh pr list -R $R --head "$branch" --state open --json number --jq '.[0].number // empty')
  if [ -z "$num" ]; then
    title=$(head -1 "$body" | sed 's/^#* *//')
    tmp=$(mktemp); tail -n +2 "$body" | sed '/./,$!d' >"$tmp"
    tagline="$rest"; grep -qF "$tagline" "$tmp" || printf '\n%s\n' "$tagline" >>"$tmp"
    gh pr create -R $R --base main --head "$branch" --title "$title" --body-file "$tmp" >/dev/null 2>>"$LOG" || { log "$branch: pr create failed"; rm -f "$tmp"; continue; }
    rm -f "$tmp"
    num=$(gh pr list -R $R --head "$branch" --state open --json number --jq '.[0].number // empty')
    log "$branch: opened PR #$num"
  fi
  ontip=no; git -C "$REPO" merge-base --is-ancestor origin/main "origin/$branch" && ontip=yes
  if [ "$ontip" = yes ]; then
    state=$(gh pr view -R $R "$num" --json mergeStateStatus --jq .mergeStateStatus)
    cires=$(gh api "repos/$R/actions/runs/$ci" --jq '"\(.head_sha[0:8]) \(.conclusion)"' 2>/dev/null)
    pending=$(gh pr checks -R $R "$num" 2>/dev/null | awk '$2=="fail"||$2=="pending"{print $2}' | head -1)
    if [ -n "$pending" ]; then log "$branch: PR #$num has a failing or pending check, not merging yet"; continue; fi
    if [[ "$cires" == *success ]] && [[ "$state" == CLEAN || "$state" == HAS_HOOKS ]]; then
      if gh pr merge -R $R "$num" --merge --delete-branch=false >/dev/null 2>>"$LOG"; then
        log "$branch: MERGED PR #$num"; echo "$key" >>"$DONE"; request_main_ci
        for r in $(gh run list -R $R --workflow ci.yml --limit 8 --json databaseId,headBranch,event,status --jq ".[]|select(.status!=\"completed\" and (.headBranch==\"$branch\" and .event==\"pull_request\"))|.databaseId"); do gh run cancel -R $R "$r" >/dev/null 2>&1; done
        git -C "$REPO" fetch -q https://github.com/BridgerB/ruststeve "+refs/heads/*:refs/remotes/origin/*"
      else log "$branch: merge refused (state $state)"; fi
    else
      log "$branch: on tip, waiting (ci $cires, state $state)"
    fi
  else
    if grep -qxF "$num" "$UPDATED"; then
      st=$(gh pr checks -R $R "$num" 2>/dev/null | awk '{print $2}' | sort -u | tr '\n' ' ')
      # gh pr checks shows only the PR-event runs, which skip now; the scheduler's dispatched CI on the
      # head sha is what counts (Dec 11: 4 green PRs read as "skipping" all evening).
      hsha=$(git -C "$REPO" rev-parse "origin/$branch")
      dsp=$(gh api "repos/$R/actions/workflows/ci.yml/runs?head_sha=$hsha&per_page=20" --jq '[.workflow_runs[] | select(.event == "workflow_dispatch") | (.conclusion // "pending")] | if index("success") then "pass" elif index("pending") then "pending" elif index("failure") then "fail" else "" end' 2>/dev/null)
      [ -n "$dsp" ] && st="$dsp"
      log "$branch: behind main after update, checks: $st"
      # No checks on the updated head: branch pushes no longer start CI, so ask the scheduler.
      if ! echo "$st" | grep -qE "pass|pending|fail"; then request_ci "$branch"; fi
      if echo "$st" | grep -q 'pass' && ! echo "$st" | grep -qE 'pending|fail' && gh pr merge -R $R "$num" --merge --delete-branch=false >/dev/null 2>>"$LOG"; then
        log "$branch: MERGED PR #$num"; echo "$key" >>"$DONE"; git -C "$REPO" fetch -q https://github.com/BridgerB/ruststeve "+refs/heads/*:refs/remotes/origin/*"; request_main_ci
      fi
    else
      if git -C "$REPO" merge-tree --write-tree origin/main "origin/$branch" >/dev/null 2>&1; then
        gh api -X PUT "repos/$R/pulls/$num/update-branch" >/dev/null 2>>"$LOG" && echo "$num" >>"$UPDATED" && log "$branch: behind main, update-branch on PR #$num" \
          && sleep 5 && request_ci "$branch"
      else
        log "$branch: CONFLICTS with main; the agent must merge main"; echo "$(TZ=America/Denver date '+%F %R') $branch conflicts with main: merge main, push, new READY line" >>"$NOTES"
      fi
    fi
  fi
done < <(awk '{for(i=1;i<=NF;i++) if($i ~ /^(issue|fix)-/){s="d"; for(j=i;j<=NF;j++) s=s" "$j; print s; next}}' "$ALL")
# Publish the merged list and notes on the fleet branch.
tail -n 400 "$LOG" >"$LOG.t" && mv "$LOG.t" "$LOG"
if [ -n "$(git -C "$F" status --porcelain merger)" ]; then
  git -C "$F" add merger && git -C "$F" commit -qm "merger: $(TZ=America/Denver date +%R)" || true
  git -C "$F" push -q 2>>"$LOG" || { git -C "$F" pull -q --rebase --autostash && git -C "$F" push -q; } || echo "fleet push failed"
fi
