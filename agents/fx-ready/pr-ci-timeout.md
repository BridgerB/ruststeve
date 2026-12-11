ci: the test job gets 80 minutes (Part of #187)

What: `.github/workflows/ci.yml`, the `test` job's `timeout-minutes` goes from 50 to 80, with a comment saying why.

Why: `bot::cases` runs every exact case in the lockstep sim and now takes about 41 to 43 minutes on a loaded fleet (CI 48736950707: 2,453 s with five cases). CI runs 48744905801 and 48763712722 on issue-187-idle had every other job green and were cancelled when `test` hit 50 minutes. Splitting `bot::cases` is ops' item; this only keeps CI from cancelling meanwhile.

Proof: CI 48783390610 green on this branch.

Unverified: nothing runs longer than 80 minutes yet; the split by ops makes the margin moot.
