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
# A queued request covers the ref (it runs the head it finds); a RUNNING run covers only its own sha, which the
# second test asks GitHub (Dec 12: main got #426 and #428 while CI ran on the commit before them, the running run
# counted as cover, and main's tip had no CI at all).
ci_covered() {
  local ref="$1" sha
  sha=$(git -C "$REPO" rev-parse "origin/$ref" 2>/dev/null) || return 1
  if curl -fsS -H "authorization: Bearer $CC_CLOUD_KEY" "$CC_CLOUD_URL/runs" | jq -e --arg b "$ref" '.queue[] | select(.ref == $b and .workflow == "ci.yml")' >/dev/null 2>&1; then return 0; fi
  [ "$(gh api "repos/$R/actions/workflows/ci.yml/runs?head_sha=$sha&per_page=30" --jq '[.workflow_runs[] | select(.conclusion == "success" or .status != "completed")] | length' 2>/dev/null || echo 0)" -gt 0 ]
}
request_ci() {
  if ci_covered "$1"; then return 0; fi
  curl -fsS -X POST -H "authorization: Bearer $CC_CLOUD_KEY" -H "content-type: application/json" \
    --data "{\"who\":\"merger\",\"workflow\":\"ci.yml\",\"ref\":\"$1\",\"priority\":\"$( [ "$1" = main ] && echo sprint || echo merge-ci )\",\"note\":\"merge $1\"}" "$CC_CLOUD_URL/runs" >>"$LOG" 2>&1 && log "$1: CI requested from the scheduler"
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
# main's last finished CI decides whether merging goes on: red halts it until a green run (or a revert) clears it.
mainci=$(gh api "repos/$R/actions/workflows/ci.yml/runs?branch=main&status=completed&per_page=5" --jq '[.workflow_runs[] | select(.conclusion == "success" or .conclusion == "failure")][0] | "\(.conclusion) \(.head_sha[0:8]) \(.id)"' 2>/dev/null)
case "$mainci" in
  # Only a red run of main's CURRENT tip halts: an older red run says nothing about a tip that fixed it.
  failure*) [ "$(echo "$mainci" | cut -d" " -f2)" = "$(git -C "$REPO" rev-parse --short=8 origin/main)" ] && { [ -f "$F/merger/HALT" ] || { echo "$mainci" >"$F/merger/HALT"; log "HALT: main's CI is red ($mainci)"; echo "$(TZ=America/Denver date '+%F %R') main CI red ($mainci): merging halted" >>"$NOTES"; }; } ;;
  success*) [ -f "$F/merger/HALT" ] && { rm -f "$F/merger/HALT"; log "main's CI is green again ($mainci): merging resumes"; } ;;
esac
ALL=$(mktemp); cat "$F/legacy/READY.txt" "$F"/agents/*/ready.txt >"$ALL" 2>/dev/null
VER=$(mktemp); cat "$F/director/verified.txt" >"$VER" 2>/dev/null
trap 'rm -f "$ALL" "$VER"' EXIT
while read -r day branch head ci prfile rest; do
  [ -z "${branch:-}" ] && continue
  key="$branch $head"
  grep -qxF "$key" "$DONE" && continue
  grep -qxF "$key" "$VER" || continue
  remote=$(git -C "$REPO" rev-parse --short=8 "origin/$branch" 2>/dev/null) || { log "$branch: no such branch"; continue; }
  # A verified head already in main with nothing of the branch ahead of main is merged, whoever merged it
  # (Dec 12: #390 was merged by hand, and the merger retried "pr create" on issue-case-idledefault every run).
  if git -C "$REPO" merge-base --is-ancestor "$head" origin/main 2>/dev/null && [ "$(git -C "$REPO" rev-list --count "origin/main..origin/$branch" 2>/dev/null)" = 0 ]; then
    log "$branch: $head is in main and nothing is ahead of main, recorded as merged"; echo "$key" >>"$DONE"; continue
  fi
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
  # Merge on green (Dec 12): CI green on the PR's head and a clean merge with main are enough. No update-branch
  # and no second CI: chasing main's tip cost 2 to 3 CI runs and hours a PR. main's own CI is the backstop.
  if [ -f "$F/merger/HALT" ]; then log "$branch: not merging, main's CI is red (merger/HALT)"; continue; fi
  if ! git -C "$REPO" merge-tree --write-tree origin/main "origin/$branch" >/dev/null 2>&1; then
    log "$branch: CONFLICTS with main; the agent must merge main"
    grep -qF "$branch conflicts with main" "$NOTES" || echo "$(TZ=America/Denver date '+%F %R') $branch conflicts with main: merge main, push, new READY line" >>"$NOTES"
    continue
  fi
  hsha=$(git -C "$REPO" rev-parse "origin/$branch")
  dsp=$(gh api "repos/$R/actions/workflows/ci.yml/runs?head_sha=$hsha&per_page=20" --jq '[.workflow_runs[] | (.conclusion // "pending")] | if index("success") then "pass" elif index("pending") then "pending" elif index("failure") then "fail" else "none" end' 2>/dev/null)
  # A head that is green work plus merges of main only is green enough (Dec 12: nine PRs waited on a second
  # CI for their own "merge main" commits). main's CI after the batch checks the combination.
  # Not for a branch that adds or changes an exact case: a case's verdict depends on main's behaviour, so only a
  # green run on the merged head counts (Dec 12: #417's 168-arrow-skeleton passed on the merge and turned main red).
  touches_cases=$(git -C "$REPO" diff --name-only "origin/main...origin/$branch" 2>/dev/null | grep -c "^cases/")
  if [ "$dsp" != pass ] && [ "$dsp" != fail ] && [ "$touches_cases" = 0 ]; then
    for g in $(gh api "repos/$R/actions/workflows/ci.yml/runs?branch=$branch&per_page=20" --jq '.workflow_runs[] | select(.conclusion == "success") | .head_sha' 2>/dev/null); do
      if git -C "$REPO" merge-base --is-ancestor "$g" "origin/$branch" 2>/dev/null && [ -z "$(git -C "$REPO" rev-list --no-merges "origin/$branch" "^$g" ^origin/main 2>/dev/null)" ]; then
        dsp=pass; log "$branch: green on ${g:0:8}, only merges of main since"; break
      fi
    done
  fi
  case "$dsp" in
    pass)
      if gh pr merge -R $R "$num" --merge --delete-branch=false >/dev/null 2>>"$LOG"; then
        log "$branch: MERGED PR #$num (green on ${hsha:0:8})"; echo "$key" >>"$DONE"; merged_any=1
        git -C "$REPO" fetch -q https://github.com/BridgerB/ruststeve "+refs/heads/*:refs/remotes/origin/*"
      else log "$branch: merge refused on PR #$num"; fi ;;
    pending) log "$branch: CI running on ${hsha:0:8}" ;;
    fail)
      log "$branch: CI FAILED on ${hsha:0:8}; the agent must fix it"
      grep -qF "$branch CI failed on ${hsha:0:8}" "$NOTES" || echo "$(TZ=America/Denver date '+%F %R') $branch CI failed on ${hsha:0:8}: fix, push, new READY line" >>"$NOTES" ;;
    *) request_ci "$branch"; log "$branch: no CI on ${hsha:0:8}, requested" ;;
  esac
done < <(awk '{for(i=1;i<=NF;i++) if($i ~ /^(issue|fix)-/){s="d"; for(j=i;j<=NF;j++) s=s" "$j; print s; next}}' "$ALL")
# A signed-off READY line whose branch the reader above does not take (only issue-* and fix-*) is said once, in
# the log and the notes (Dec 12: wip-fx173-swim sat verified since Dec 11 and nothing said why it never merged).
while read -r vb vh _; do
  [ -z "${vb:-}" ] && continue
  case "$vb" in issue-*|fix-*) continue ;; esac
  grep -qF " $vb $vh" "$ALL" || continue
  grep -qF "$vb $vh is verified but not read" "$NOTES" && continue
  log "$vb: verified READY line NOT READ: the merger takes only issue-* and fix-* branches; rename the branch and write a new READY line"
  echo "$(TZ=America/Denver date '+%F %R') $vb $vh is verified but not read: the merger takes only issue-* and fix-* branches; rename it, new READY line" >>"$NOTES"
done <"$VER"
[ "${merged_any:-0}" = 1 ] && request_main_ci
# Publish the merged list and notes on the fleet branch.
tail -n 400 "$LOG" >"$LOG.t" && mv "$LOG.t" "$LOG"
if [ -n "$(git -C "$F" status --porcelain merger)" ]; then
  git -C "$F" add merger && git -C "$F" commit -qm "merger: $(TZ=America/Denver date +%R)" || true
  # Another writer (status.sh, agents) may push the fleet branch between our pull and push: rebase and retry, so no
  # merged.txt line is lost. Git's own rejection text stays out of the log (Dec 13: a "rejected" tail read as a loss
  # when the retry had pushed). The outcome line is committed with the next run's leftovers.
  pushed=0
  for try in 1 2 3; do
    if git -C "$F" push -q 2>/dev/null; then pushed=1; break; fi
    git -C "$F" pull -q --rebase --autostash 2>/dev/null || git -C "$F" rebase --abort 2>/dev/null
    sleep $((try * 5))
  done
  [ "$pushed" = 1 ] && [ "$try" -gt 1 ] && log "fleet push went through on try $try (rebased on others' commits)"
  [ "$pushed" = 1 ] || log "fleet push FAILED after 3 tries: merged.txt kept locally, committed as leftovers next run"
fi
rc=$?
# The canary rides on the merger's 20-minute cron (Dec 13: no 'tracker-status' cron exists, and status.txt went an
# hour without a line between ops turns). After our own push, so it cannot touch merged.txt; its outcome, its output
# and its time (capped) do not change this run's exit.
timeout 300 bash "$F/tracker/status.sh" >/dev/null 2>&1 || log "tracker/status.sh failed or timed out (rc $?), committed as leftovers next run"
exit $rc
