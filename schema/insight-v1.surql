-- The insight store's schema, v1 (brain/ruststeve/design/insight-store.md): the whole contract
-- between ruststeve and steve. steve opens the store read-only and follows this file; changes
-- are accretion only (add tables, fields and views; never rename or repurpose one), posted on
-- the issue that makes them.
--
-- Built by `ingest` (crates/ingest, surrealdb = 4.0.1, SurrealKV, versioned) from race batch
-- and case files. Published as the release asset `insight.surrealkv.tar.zst` on the fixed tag
-- `insight-latest`. Open it with @surrealdb/node 3.2.0 (@surrealdb/node-native 4.x) at
-- `surrealkv://<unpacked dir>?versioned=true`, namespace `ruststeve`, database `insight`.
--
-- Ids are stable: a run is run:[<race run id>, <bot name>], the same pair the live snapshot
-- stream carries, so a live bot links to its row.

-- The schema's own version, one row: meta:schema.
DEFINE TABLE IF NOT EXISTS meta SCHEMALESS;

-- A commit that raced.
DEFINE TABLE IF NOT EXISTS commit SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS sha ON commit TYPE string;
DEFINE FIELD IF NOT EXISTS short ON commit TYPE string;

-- The stage ladder, lowest rank first (world::Stage).
DEFINE TABLE IF NOT EXISTS stage SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS name ON stage TYPE string;
DEFINE FIELD IF NOT EXISTS rank ON stage TYPE int;

-- A checkpoint start (config/starts.toml), by name.
DEFINE TABLE IF NOT EXISTS start SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS name ON start TYPE string;

-- One lane of one race: batch:[<race run id>, <lane>].
DEFINE TABLE IF NOT EXISTS batch SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS race_run ON batch TYPE string;
DEFINE FIELD IF NOT EXISTS commit ON batch TYPE string;
DEFINE FIELD IF NOT EXISTS lane ON batch TYPE int;
DEFINE FIELD IF NOT EXISTS start ON batch TYPE string;
DEFINE FIELD IF NOT EXISTS source ON batch TYPE string;              -- "real" | "sim"
DEFINE FIELD IF NOT EXISTS config_hash ON batch TYPE string;
DEFINE FIELD IF NOT EXISTS bots ON batch TYPE int;
DEFINE FIELD IF NOT EXISTS server ON batch TYPE string;
DEFINE FIELD IF NOT EXISTS server_tick_rate ON batch TYPE float;
DEFINE FIELD IF NOT EXISTS runs ON batch TYPE int;
DEFINE FIELD IF NOT EXISTS cases ON batch TYPE int;
DEFINE FIELD IF NOT EXISTS recordings ON batch TYPE int;
DEFINE FIELD IF NOT EXISTS coverage ON batch TYPE float;             -- cases / runs
DEFINE FIELD IF NOT EXISTS events_dropped ON batch TYPE int;
DEFINE FIELD IF NOT EXISTS unknown_packets ON batch TYPE int;
DEFINE FIELD IF NOT EXISTS artifact ON batch TYPE string;            -- the lane's workflow artifact name

-- One bot's run, with its whole case: run:[<race run id>, <bot>].
DEFINE TABLE IF NOT EXISTS run SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS race_run ON run TYPE string;
DEFINE FIELD IF NOT EXISTS bot ON run TYPE string;
DEFINE FIELD IF NOT EXISTS commit ON run TYPE string;
DEFINE FIELD IF NOT EXISTS lane ON run TYPE int;
DEFINE FIELD IF NOT EXISTS start ON run TYPE string;
DEFINE FIELD IF NOT EXISTS source ON run TYPE string;
DEFINE FIELD IF NOT EXISTS stage_reached ON run TYPE option<string>;  -- a stage name, none if none
DEFINE FIELD IF NOT EXISTS stage_rank ON run TYPE int;               -- -1 when none
DEFINE FIELD IF NOT EXISTS ending ON run TYPE string;                -- death|cap|kicked|lost|error|cut
DEFINE FIELD IF NOT EXISTS counted ON run TYPE bool;                 -- false for cut
DEFINE FIELD IF NOT EXISTS killer ON run TYPE string;                -- signature's second part; "" if none
DEFINE FIELD IF NOT EXISTS doing ON run TYPE string;
DEFINE FIELD IF NOT EXISTS why ON run TYPE string;
DEFINE FIELD IF NOT EXISTS server_ticks ON run TYPE int;
DEFINE FIELD IF NOT EXISTS wall_ms ON run TYPE int;
DEFINE FIELD IF NOT EXISTS recording ON run TYPE option<string>;
DEFINE FIELD IF NOT EXISTS replay ON run TYPE string;
-- The case file as written (results::Case), every field by name.
DEFINE FIELD IF NOT EXISTS case ON run TYPE object FLEXIBLE;

-- Graph relations.
DEFINE TABLE IF NOT EXISTS ran TYPE RELATION FROM commit TO run;
DEFINE TABLE IF NOT EXISTS reached TYPE RELATION FROM run TO stage;
DEFINE TABLE IF NOT EXISTS played TYPE RELATION FROM run TO start;
DEFINE TABLE IF NOT EXISTS in_batch TYPE RELATION FROM run TO batch;

-- One row per counted run and stage: did the run reach it? The k/n view folds these.
-- attempt:[<race run id>, <bot>, <stage name>].
DEFINE TABLE IF NOT EXISTS attempt SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS commit ON attempt TYPE string;
DEFINE FIELD IF NOT EXISTS start ON attempt TYPE string;
DEFINE FIELD IF NOT EXISTS source ON attempt TYPE string;
DEFINE FIELD IF NOT EXISTS stage ON attempt TYPE string;
DEFINE FIELD IF NOT EXISTS rank ON attempt TYPE int;
DEFINE FIELD IF NOT EXISTS reached ON attempt TYPE int;              -- 1 or 0

-- Views, kept current as batches arrive.
-- k/n per stage, per commit, start and source (real and sim apart).
DEFINE TABLE IF NOT EXISTS kn AS
    SELECT commit, start, source, stage, rank, math::sum(reached) AS k, count() AS n
    FROM attempt GROUP BY commit, start, source, stage, rank;
-- Deaths by killer and stage reached, per commit.
DEFINE TABLE IF NOT EXISTS deaths AS
    SELECT commit, stage_reached, killer, count() AS n
    FROM run WHERE ending = "death" GROUP BY commit, stage_reached, killer;
-- Endings by signature, per commit and start: what the batch ranks.
DEFINE TABLE IF NOT EXISTS endings AS
    SELECT commit, start, ending, killer, doing, why, count() AS n
    FROM run GROUP BY commit, start, ending, killer, doing, why;

-- Issue 69 (accreted): one row per snapshot, its seed and its world's clock, so per-seed time
-- across commits is a query. seed_stage:[<race run id>, <bot>, <stage name>], from the
-- `seed-rows*.toml` files `results seeds --rows` writes (a stage snapshot's level.dat Data.Time).
DEFINE TABLE IF NOT EXISTS seed_stage SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS seed ON seed_stage TYPE string;              -- config/seeds.toml's name
DEFINE FIELD IF NOT EXISTS stage ON seed_stage TYPE string;
DEFINE FIELD IF NOT EXISTS rank ON seed_stage TYPE int;
DEFINE FIELD IF NOT EXISTS ticks ON seed_stage TYPE int;               -- game ticks since the world was made
DEFINE FIELD IF NOT EXISTS commit ON seed_stage TYPE string;
DEFINE FIELD IF NOT EXISTS race_run ON seed_stage TYPE string;
DEFINE FIELD IF NOT EXISTS lane ON seed_stage TYPE int;
DEFINE FIELD IF NOT EXISTS bot ON seed_stage TYPE string;
-- The least ticks to each stage, per seed and commit: the trend across commits.
DEFINE TABLE IF NOT EXISTS seed_best AS
    SELECT seed, stage, rank, commit, math::min(ticks) AS ticks, count() AS n
    FROM seed_stage GROUP BY seed, stage, rank, commit;
-- Issue 69 (accreted): where a seed's bots stopped and why, per seed and race run:
-- seed_stall:[<seed>, <race run id>]. Reasons are `<signature> x<n>`, most first.
DEFINE TABLE IF NOT EXISTS seed_stall SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS seed ON seed_stall TYPE string;
DEFINE FIELD IF NOT EXISTS stage ON seed_stall TYPE string;            -- the furthest stage reached
DEFINE FIELD IF NOT EXISTS rank ON seed_stall TYPE int;
DEFINE FIELD IF NOT EXISTS k ON seed_stall TYPE int;                   -- counted runs that reached it
DEFINE FIELD IF NOT EXISTS n ON seed_stall TYPE int;                   -- counted runs of the seed
DEFINE FIELD IF NOT EXISTS reasons ON seed_stall TYPE array<string>;
DEFINE FIELD IF NOT EXISTS bot ON seed_stall TYPE string;              -- the first to reach it
DEFINE FIELD IF NOT EXISTS race_run ON seed_stall TYPE string;
DEFINE FIELD IF NOT EXISTS lane ON seed_stall TYPE int;
DEFINE FIELD IF NOT EXISTS last_task ON seed_stall TYPE string;        -- its ledger's last task

-- The tracker (accreted, Dec 2026; brain/ruststeve/design/tracker.md): where runs get, how long
-- each leg takes and where they stop. Every field below is optional, so a store written before
-- it still reads; `ingest add` re-adds a batch written by an older ingest (batch.ingest < 2).
-- The ingest accretion that wrote a batch: none for 1, then 2.
DEFINE FIELD IF NOT EXISTS ingest ON batch TYPE option<int>;
-- Whether the commit is an ancestor of origin/main, decided at ingest (`add --main <file>`).
DEFINE FIELD IF NOT EXISTS on_main ON commit TYPE option<bool>;
-- The race's own inputs (race.yml's race-inputs-<id>.toml) and the lane's (lanes.toml).
DEFINE FIELD IF NOT EXISTS seed ON run TYPE option<string>;            -- config/seeds.toml's name
DEFINE FIELD IF NOT EXISTS snapshot ON run TYPE option<string>;        -- "" when none
DEFINE FIELD IF NOT EXISTS from_stage ON run TYPE option<string>;      -- "spawn", or the snapshot's stage
DEFINE FIELD IF NOT EXISTS from_rank ON run TYPE option<int>;          -- -1 for spawn
DEFINE FIELD IF NOT EXISTS goal ON run TYPE option<string>;
DEFINE FIELD IF NOT EXISTS cap ON run TYPE option<int>;
DEFINE FIELD IF NOT EXISTS at ON run TYPE option<string>;              -- the race's publish, UTC RFC 3339
DEFINE FIELD IF NOT EXISTS on_main ON run TYPE option<bool>;
DEFINE FIELD IF NOT EXISTS scoreboard ON run TYPE option<bool>;        -- the nightly like-for-like race
DEFINE FIELD IF NOT EXISTS real ON run TYPE option<bool>;              -- real source from spawn or a real snapshot
-- attempt gains the tick the stage was first reached (Row.stage_ticks) and the run's start stage.
DEFINE FIELD IF NOT EXISTS tick ON attempt TYPE option<int>;
DEFINE FIELD IF NOT EXISTS from_stage ON attempt TYPE option<string>;

-- One row per counted run and leg it entered: leg_try:[<race run id>, <bot>, <stage name>].
-- A run enters the leg to a stage once it holds the stage before it (from spawn, or held at its
-- snapshot's start); it leaves by reaching the stage (reached 1) or by ending on it (stopped 1:
-- a death, the cap, no-progress, a kick or an error alike). A snapshot start enters only the
-- legs after its snapshot's stage, so relay and frontier races feed the road without counting
-- as runs from spawn.
DEFINE TABLE IF NOT EXISTS leg_try SCHEMAFULL;
DEFINE FIELD IF NOT EXISTS race_run ON leg_try TYPE string;
DEFINE FIELD IF NOT EXISTS bot ON leg_try TYPE string;
DEFINE FIELD IF NOT EXISTS commit ON leg_try TYPE string;
DEFINE FIELD IF NOT EXISTS lane ON leg_try TYPE int;
DEFINE FIELD IF NOT EXISTS seed ON leg_try TYPE string;
DEFINE FIELD IF NOT EXISTS start ON leg_try TYPE string;
DEFINE FIELD IF NOT EXISTS source ON leg_try TYPE string;
DEFINE FIELD IF NOT EXISTS real ON leg_try TYPE bool;
DEFINE FIELD IF NOT EXISTS on_main ON leg_try TYPE bool;
DEFINE FIELD IF NOT EXISTS scoreboard ON leg_try TYPE bool;
DEFINE FIELD IF NOT EXISTS at ON leg_try TYPE option<string>;
DEFINE FIELD IF NOT EXISTS from_stage ON leg_try TYPE string;
DEFINE FIELD IF NOT EXISTS from_rank ON leg_try TYPE int;
DEFINE FIELD IF NOT EXISTS prev ON leg_try TYPE string;                -- the stage before, "spawn" for in_world
DEFINE FIELD IF NOT EXISTS stage ON leg_try TYPE string;
DEFINE FIELD IF NOT EXISTS rank ON leg_try TYPE int;
DEFINE FIELD IF NOT EXISTS reached ON leg_try TYPE int;                -- 1 or 0
DEFINE FIELD IF NOT EXISTS stopped ON leg_try TYPE int;                -- 1 - reached
DEFINE FIELD IF NOT EXISTS tick ON leg_try TYPE option<int>;           -- session tick it was reached
DEFINE FIELD IF NOT EXISTS leg_ticks ON leg_try TYPE option<int>;      -- tick minus the stage before's
DEFINE FIELD IF NOT EXISTS ending ON leg_try TYPE string;              -- the run's
DEFINE FIELD IF NOT EXISTS killer ON leg_try TYPE string;
DEFINE FIELD IF NOT EXISTS doing ON leg_try TYPE string;
DEFINE FIELD IF NOT EXISTS why ON leg_try TYPE string;
-- Per commit, seed, main or not and stage: the runs that entered the leg and those that reached
-- its stage (the leg's conversion is reached / entered).
DEFINE TABLE IF NOT EXISTS leg AS
    SELECT commit, seed, on_main, stage, rank, count() AS entered, math::sum(reached) AS reached
    FROM leg_try GROUP BY commit, seed, on_main, stage, rank;
-- The endings that stopped on each leg, by ending, killer and signature.
DEFINE TABLE IF NOT EXISTS leg_stop AS
    SELECT commit, seed, on_main, stage, rank, ending, killer, doing, why, count() AS n
    FROM leg_try WHERE stopped = 1 GROUP BY commit, seed, on_main, stage, rank, ending, killer, doing, why;
-- Lookups by commit (the on_main update) and by stage (the road's reads).
DEFINE INDEX IF NOT EXISTS run_commit ON run FIELDS commit;
DEFINE INDEX IF NOT EXISTS leg_try_commit ON leg_try FIELDS commit;
DEFINE INDEX IF NOT EXISTS leg_try_at ON leg_try FIELDS at;
-- Phase B (ingest 3): the wide runs hal dispatches (race-inputs' `wide`), the race's goal on
-- each leg (the Road's default view: wide and scoreboard races), and each run's stop signature
-- (results::triage): the task its ledger saw begin last, the key `<toward>|<ending>|<reason>`
-- and its title, "Bot stops at <stage>: <reason>". `doing` is that task from ingest 3 on.
DEFINE FIELD IF NOT EXISTS wide ON run TYPE option<bool>;
DEFINE FIELD IF NOT EXISTS task_end ON run TYPE option<string>;
DEFINE FIELD IF NOT EXISTS sig ON run TYPE option<string>;
DEFINE FIELD IF NOT EXISTS sig_title ON run TYPE option<string>;
DEFINE FIELD IF NOT EXISTS wide ON leg_try TYPE option<bool>;
DEFINE FIELD IF NOT EXISTS goal ON leg_try TYPE option<string>;
-- The stopped bot's snapshot from before its wall and its own stuck snapshot, from the race's
-- triage-<id>.toml: `race-<id>/<asset>`, `spawn`, or "" when none was kept.
DEFINE FIELD IF NOT EXISTS pre_wall ON run TYPE option<string>;
DEFINE FIELD IF NOT EXISTS stuck_snap ON run TYPE option<string>;
-- The exact case cut at the prewall tick (ops, Dec 9): `race-<id>/case-<bot>-<id>.tar.zst`, absent when none.
-- ingest runs this file on every open, so a published store picks the field up by re-definition.
DEFINE FIELD IF NOT EXISTS exact_case ON run TYPE option<string>;
-- Phase B's frontier relays (ops, Dec 6): hal's loop resumes each seed's furthest real snapshot
-- and races on (race-inputs' `frontier`). They file the late-game bot-failure issues; the Road
-- tells them apart from the wide runs from spawn by this flag.
DEFINE FIELD IF NOT EXISTS frontier ON run TYPE option<bool>;
DEFINE FIELD IF NOT EXISTS frontier ON leg_try TYPE option<bool>;
