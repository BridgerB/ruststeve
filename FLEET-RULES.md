# Fleet rules (from Dec 17, 2026): one worker

ruststeve has one agent, `lead`, a cc-cloud chat. Its standing prompt is `agents/lead/LOOP.md`. Bridger's main session checks on it every 30 minutes and writes to `agents/lead/director.md`. The rules of the earlier multi-agent fleet are in `legacy/dec-2026/`, kept for reading only.

Running without a model:
- the merger (cc-cloud, every 20 minutes): it merges each `<branch> <head>` in `director/verified.txt` once CI is green on that head and the branch merges cleanly with main;
- the runner scheduler (cc-cloud): the account's 20 runners, with the tracker capped at 8 and lead at 12;
- hal's tracker: the sprint every 4 hours, plus the bot-failure issues.
