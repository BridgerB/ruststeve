# The ruststeve fleet's shared files

This orphan branch, `fleet`, holds the working state of the ruststeve agent fleet: each agent's notes, its READY and ASK lines, the director's instructions and the sign-off lists. It has no code and shares no history with `main`. CI never runs on it: `ci.yml` and every other workflow trigger only on `main` and `issue-*`.

**This branch is public.** Never write a token, key, password or private address here. `./check-secrets.sh` refuses secret-like strings; run it before every commit (the prek hook runs it where hooks are installed).

## Layout: one writer per file

Every file has exactly one writer, so `git pull --rebase` never conflicts.

| Path | Written by | What |
|---|---|---|
| `FLEET-RULES.md` | Bridger's main session | the rules every agent follows |
| `agents/<name>/STATE.md` | that agent | its notes; the HANDOFF section at the end is its memory across restarts |
| `agents/<name>/ready.txt` | that agent | one line per finished item: `<date> <branch> <head> <green CI run> agents/<name>/<pr-file> <Closes|Part of> #N` |
| `agents/<name>/pr-*.md` | that agent | PR bodies its READY lines name |
| `agents/<name>/ask.txt` | that agent | one line per question only the director can answer |
| `agents/<name>/director.md` | Bridger's main session | instructions to that agent, newest last |
| `director/verified.txt` | lead | `<branch> <head>` lines the merger may merge |
| `merger/merged.txt` | the merger | `<branch> <head>` lines already merged |
| `legacy/` | nobody | READY and ASK history from before Dec 9 |

## How an agent uses it

```sh
cd /workspace/fleet && git pull --rebase -q      # before reading anything
# ... edit only your own files under agents/<name>/ ...
./check-secrets.sh && git add -A agents/<name> && git commit -qm "<name>: <what>" && git push -q
```

A push that is rejected means someone else pushed first: `git pull --rebase` and push again.
