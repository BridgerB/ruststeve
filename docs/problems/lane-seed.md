# Generality A: a per-lane planner seed

The code is `crates/plan/src/lane_seed.rs`. The rule is in [`brain/ruststeve/design/determinism-rules.md`](../../brain/ruststeve/design/determinism-rules.md) under "The lane seed". The problem comes from lava-portal wall 3 on `issue-83-lava-portal`.

## Needs
Lanes resumed from one snapshot played the same game. On far-fortress `gear` (race 46144128199) the two lanes matched to tick 18,700 and stood in one cell at 16,800. The bot's tick seed came from the clock and went onto every tick, but nothing in `crates/plan` read it. The planner was deterministic given the world, and race.yml restores one world into every lane. So k lanes gave k correlated samples, not k runs.

## Done (world terms)
- Every bot of a race gets a seed fixed by its run, lane and index (`lane_seed::derive`). A rerun breaks its ties alike, and two lanes break them apart.
- The planner reads the seed only to choose among options it holds equal, never for a threshold, a count or a safety rule. Today that is the explore heading's first quarter and the side a quarter turn goes. Each run notes the draw once: "tie broken by the lane seed: explore heading starts at H, turns of T".
- On one recorded world, the same seed gives the same tasks, and two seeds give different tasks only where a tie was broken.

## Risks
- **Fixtures fitted to heading 0.** Every bot began at heading 0, so a hand-built fixture could pass only on that heading. Two did: `crates/bot/tests/planner.rs` (the plains log 30 blocks out) and `crates/bot/tests/tunnel.rs` (the walls in the rock). They failed on CI 46160303999 and probe 46161667574. They hold `Draw::DEFAULTS` because they test the code behind the tie, not the tie.
- **One world per snapshot still holds.** The seed makes lanes of one snapshot diverge, but they still begin in one cave. A fix still needs several snapshots and worlds.
- **Two lanes can draw alike.** Four quarters and two turn sides make eight starts, so two lanes share one start with probability 1/8. The note says which start each lane drew.

## Evidence
- **Determinism and divergence, server noise removed** (probe 46168615833 on 3023bcf6). `replan --steps 1200 --seed` stepped a new planner open loop on race 46144128199 lane 0's recording. That is wall 3's own run and world. It ran at four moments, twice with seed A (0x32868efd893718d5, heading 270, turns of 270) and once with seed B (0x40c16988c1d1cc70, heading 180, turns of 90):

  | at | A vs A | A vs B |
  |---|---|---|
  | 40 (bucket crafts) | identical | only the seed note differs |
  | 2,000 (the water fetch) | identical | the first explore at tick 2,047 goes toward (-22, -5, -2) on A and (26, -5, 46) on B; each takes the other's target as its next quarter at 2,341; every other line the same |
  | 9,600 (stairs to the surface) | identical | only the seed note differs |
  | 12,000 (stairs to the surface) | identical | only the seed note differs |

  The seed changes a choice only where the planner met a tie. Where the next task has its own target (a craft, stairs toward a bank or the sky), nothing changes.
- **A real race** (race 46165440466, f4203426, far-fortress `gear` from race-46127598383 lane 2, 2 lanes x 1 bot, cap 24,000):
  - lane 0 drew heading 270, turns of 270;
  - lane 1 drew heading 180, turns of 90.

  The task sequences match to tick 1,060. They split at 1,180, when lane 1 defended against a zombie, which is server noise. The first choice the seed steered is at 1,440, lane 1's relocate "explore toward (52, 22, 22)" on its seeded heading. By 4,800 the lanes stood about 70 blocks apart: (25, 57, 23) on stairs to the sky, against (-36, 10, 35) on a second relocate. Wall 3's lanes had stood in one cell at 16,800.
  - The ends:
    - lane 0 cut its own stairs down toward a pool of ten at (-24, -18, 122) from 11,100 and died to a skeleton's arrow while retreating to cover (`death.attack.arrow`);
    - lane 1 ran to the cap relocating, its last task at 16,680 an explore toward (-12, 23, 84) in dripstone caves.

    Neither passed `gear`; this race measured divergence, not progress.

## Not done
- Other ties (equal-cost targets) still break by coordinate order. Each new use is a new `lane_seed::Use` variant with its own note.
- The sim (`lockstep`) passes its own tick seeds, so sim runs now break ties by them too. Sim numbers count only after the parity table.
