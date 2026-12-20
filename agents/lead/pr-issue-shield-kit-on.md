## The Nether kit's two switches on

`config/shield.toml [kit] press_free` and `table_stays` go from off to on. The code merged off in #514; this PR only turns it on and updates the test that pinned the shipped file.

### Evidence

Paired on the Dec 19 1 PM sprint's (50533496081) `iron_kit` snapshots, three worlds (lanes 2, 3 and 4: jungle and two fresh seeds), 1 bot a lane, until `nether`, cap 72,000, 8 bots an arm.

| arm | runs | in the Nether | with a shield | kits given up |
| --- | --- | --- | --- | --- |
| on (`issue-shield-table-stays-on`) | 50564894003, 50590023461, 50598302969 | 5 of 8 | 4 | 0 |
| off (main c689f060) | 50575782616, 50592349159, 50598475434 | 4 of 8 | 0 | 3 |

The three kits given up in the off arm ended on the causes the switches name: the table placed for the shield and taken up again, and stone presses counted against the kit's 16 tasks.

### Unverified

- 8 bots an arm is a sign, not a rate; the next sprint from spawn is the count that matters (the 1 PM sprint had 0 of 41 bots enter the Nether with a shield).
- Entries are about level (5 against 4): the switches change what the bot carries in, not whether it gets in. The bots that ended in `iron_kit` at the cap did so deep on stairs and casts for the portal, in both arms.
- Whether a shield carried in changes nether > fortress or spawner > rods_7 is not measured here.
