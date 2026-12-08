//! The keep rule (issue 77, brain/ruststeve/design/keep-rule.md): what a full pack drops first,
//! as data. `config/keep.toml` has one row per item and context. Each row lists the stages
//! that need the item and how many. `Keep::rank` ranks a kind's count by that need, least
//! needed first, and the drop rule (`Plan::equip`) drops the least needed stack it may. The
//! rows are the old goals.toml junk lists, counts and gates unchanged (the tests below hold
//! them equal). The table is compiled in (commit-pinned) and parsed into `Plan::keep` at
//! construction. This module also writes the ledger's `want` line, for a craft or a smelt that
//! fails for want of an item.

use std::cmp::Ordering;
use std::sync::Arc;

use data::ItemKind;
use world::World;
use world::stage::Stage;

use crate::{Plan, Task, craft, smelt};

/// The table, compiled in: an edit needs a rebuild (unlike goals.toml, read by the shell).
pub const KEEP_TOML: &str = include_str!("../../../config/keep.toml");

/// Where a row applies: the old drop gates (`Plan::equip`), in their find-first order. A
/// kind's first context in this order that holds and has a row is the one that counts.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Context {
    /// The [survival] junk list: everywhere but in the overland hut.
    Always,
    /// The [stronghold] junk list: the overworld with the stronghold the aim.
    StrongholdAim,
    /// The [fortress_way] junk list (Q11): the Nether's home leg once the tunnel has begun.
    FortressTunnel,
    /// The Q8 list: the Nether's home leg, the top-up over and the tunnel not begun.
    HomeLeg,
    /// fx-nether (fortress-search.md wall 22): the Nether before the home leg, where no row named
    /// netherrack and the far-stronghold bots' packs filled with 1,024 of it.
    NetherOut,
}

impl Context {
    /// Every context, in the find-first order.
    pub const ALL: [Context; 5] = [
        Context::Always,
        Context::StrongholdAim,
        Context::FortressTunnel,
        Context::HomeLeg,
        Context::NetherOut,
    ];

    /// The name keep.toml and the ledger use.
    pub fn name(self) -> &'static str {
        match self {
            Context::Always => "always",
            Context::StrongholdAim => "stronghold_aim",
            Context::FortressTunnel => "fortress_tunnel",
            Context::HomeLeg => "home_leg",
            Context::NetherOut => "nether_out",
        }
    }
}

/// How much a kind's count is needed, ordered least needed first: surplus, then needed by a
/// later stage, then needed by a nearer one (a larger count breaks a tie), then a kind with no
/// row in the contexts that hold (never dropped).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rank {
    /// No stage still counting needs it, or more is held than the largest need.
    Surplus,
    /// Held within its count: `stage` is the nearest stage still counting that needs it, `by`
    /// how many that stage needs.
    Needed { stage: Stage, by: i32 },
    /// No row for it in the contexts that hold: never dropped.
    Unlisted,
}

impl Rank {
    /// Sort key: least needed first (a nearer stage is more needed, so it sorts later).
    fn key(self) -> (u8, std::cmp::Reverse<Stage>, i32) {
        match self {
            Rank::Surplus => (0, std::cmp::Reverse(Stage::Win), 0),
            Rank::Needed { stage, by } => (1, std::cmp::Reverse(stage), by),
            Rank::Unlisted => (2, std::cmp::Reverse(Stage::Win), 0),
        }
    }

    /// The rank as the drop line writes it.
    pub fn text(self) -> String {
        match self {
            Rank::Surplus => "surplus".to_owned(),
            Rank::Needed { stage, by } => format!("needed: {by} by {}", stage.name()),
            Rank::Unlisted => "unlisted".to_owned(),
        }
    }
}

impl PartialOrd for Rank {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Rank {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key().cmp(&other.key())
    }
}

/// One row: a kind, where it applies, and the stages that need it with their counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: ItemKind,
    pub when: Vec<Context>,
    pub needs: Vec<(Stage, i32)>,
    /// Counts a stage uses while it runs (a leg's bridges and seals, for a stash), read only by
    /// `need_in`: the drop rule never sees them.
    pub during: Vec<(Stage, i32)>,
}

impl Row {
    /// The needs still counting with `reached` the run's stage: a need counts until the run
    /// passes its stage (none reached yet: every need counts).
    fn counting(&self, reached: Option<Stage>) -> impl Iterator<Item = (Stage, i32)> + '_ {
        self.needs
            .iter()
            .copied()
            .filter(move |(s, _)| reached.is_none_or(|r| r <= *s))
    }

    /// The count kept: the largest need still counting, 0 with none.
    pub fn kept(&self, reached: Option<Stage>) -> i32 {
        self.counting(reached)
            .map(|(_, n)| n)
            .max()
            .unwrap_or(0)
            .max(0)
    }
}

/// The keep table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keep {
    pub rows: Vec<Row>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RawKeep {
    #[serde(default)]
    item: Vec<RawRow>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRow {
    name: String,
    #[serde(default = "always")]
    when: Vec<Context>,
    #[serde(default)]
    needs: Vec<(String, i32)>,
    #[serde(default)]
    during: Vec<(String, i32)>,
}

fn always() -> Vec<Context> {
    vec![Context::Always]
}

impl Keep {
    /// The table from keep.toml's text. An unknown item or stage name is an error, not a
    /// skipped row.
    pub fn parse(text: &str) -> Result<Keep, String> {
        let raw: RawKeep = toml::from_str(text).map_err(|e| e.to_string())?;
        let rows = raw
            .item
            .into_iter()
            .map(|r| {
                let kind = ItemKind::from_name(&r.name)
                    .ok_or_else(|| format!("keep.toml: no item {}", r.name))?;
                let stages = |l: &[(String, i32)]| {
                    l.iter()
                        .map(|(s, n)| {
                            Stage::from_name(s)
                                .map(|st| (st, *n))
                                .ok_or_else(|| format!("keep.toml: {}: no stage {s}", r.name))
                        })
                        .collect::<Result<Vec<_>, String>>()
                };
                Ok(Row {
                    kind,
                    when: r.when.clone(),
                    needs: stages(&r.needs)?,
                    during: stages(&r.during)?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Keep { rows })
    }

    /// The row that counts for `kind` where the contexts `ctx` hold: the first context in
    /// `Context::ALL` order that holds and has a row for it.
    pub fn row(&self, kind: ItemKind, ctx: &[Context]) -> Option<&Row> {
        Context::ALL
            .iter()
            .filter(|c| ctx.contains(c))
            .find_map(|c| {
                self.rows
                    .iter()
                    .find(|r| r.kind == kind && r.when.contains(c))
            })
    }

    /// How much `held` of `kind` is needed with `reached` the run's stage and `ctx` the
    /// contexts that hold. A pure function of the table and the counts.
    pub fn rank(&self, kind: ItemKind, held: i32, reached: Option<Stage>, ctx: &[Context]) -> Rank {
        let Some(row) = self.row(kind, ctx) else {
            return Rank::Unlisted;
        };
        let kept = row.kept(reached);
        if kept == 0 || held > kept {
            return Rank::Surplus;
        }
        row.counting(reached)
            .filter(|(_, n)| *n > 0)
            .min_by_key(|(s, _)| *s)
            .map_or(Rank::Surplus, |(stage, by)| Rank::Needed { stage, by })
    }

    /// How many of `kind` a span of stages needs (a leg, for a stash: 77-stash): the largest
    /// count any of its rows, in any context, names in `needs` or `during` for a stage in
    /// `stages`. The largest, not the sum: a count is what is held by its stage, as in
    /// `Row::kept`, so two stages naming 64 need 64. 0 with no row or no stage in the span.
    /// `during` is read here only: the drop rule (`rank`, `junk`) never sees it.
    pub fn need_in(&self, kind: ItemKind, stages: &[Stage]) -> i32 {
        self.rows
            .iter()
            .filter(|r| r.kind == kind)
            .flat_map(|r| r.needs.iter().chain(r.during.iter()))
            .filter(|(s, _)| stages.contains(s))
            .map(|(_, n)| *n)
            .max()
            .unwrap_or(0)
            .max(0)
    }

    /// The droppable kinds with the count each keeps, as the old junk lists had them: every
    /// kind with a row where `ctx` holds, its first row's count.
    pub fn junk(&self, reached: Option<Stage>, ctx: &[Context]) -> Vec<(ItemKind, i32)> {
        let mut out: Vec<(ItemKind, i32)> = Vec::new();
        for c in Context::ALL.iter().filter(|c| ctx.contains(c)) {
            for r in self.rows.iter().filter(|r| r.when.contains(c)) {
                if !out.iter().any(|(k, _)| *k == r.kind) {
                    out.push((r.kind, r.kept(reached)));
                }
            }
        }
        out
    }
}

/// The table as the planner holds it: the compiled-in one, or why it could not be read (the
/// drop rule then falls back to the goals.toml junk lists, noted once).
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    pub table: Result<Arc<Keep>, String>,
}

impl Loaded {
    /// The compiled-in keep.toml.
    pub fn compiled() -> Loaded {
        Loaded {
            table: Keep::parse(KEEP_TOML).map(Arc::new),
        }
    }
}

impl Default for Loaded {
    fn default() -> Self {
        Loaded::compiled()
    }
}

/// Main slots taken by a kind with no row at all (never dropped): `(kind, slots)` for kinds in
/// `UNLISTED_SLOTS` slots or more, most first, then by kind. A full pack names them in the
/// ledger, so a by-product the table has never met is seen (race 48044024988 rs-l03-b02: 248
/// clay balls and seven terracotta kinds held a pack full to "stuck" with nothing to drop).
/// Not named: kinds that stack to 1 (spare tools and armour are held on purpose) and furnaces
/// (the stone press's store, up to `PRESS_STACKS` slots): race 48121177454 named only those, 40
/// times, once the by-products had rows.
pub fn unlisted(
    keep: &Keep,
    slots: &std::collections::BTreeMap<i16, (ItemKind, i32)>,
) -> Vec<(ItemKind, i32)> {
    let mut out: Vec<(ItemKind, i32)> = Vec::new();
    for (k, _) in slots
        .iter()
        .filter(|(s, _)| (9..=44).contains(*s))
        .map(|(_, v)| v)
    {
        if keep.rows.iter().any(|r| r.kind == *k)
            || *k == ItemKind::Furnace
            || data::generated::item_props::max_stack(*k) <= 1
        {
            continue;
        }
        match out.iter_mut().find(|(o, _)| o == k) {
            Some((_, n)) => *n += 1,
            None => out.push((*k, 1)),
        }
    }
    out.retain(|(_, n)| *n >= UNLISTED_SLOTS);
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    out
}

/// Two slots of one kind: more than a tool or a single stack's leftovers.
pub const UNLISTED_SLOTS: i32 = 2;

/// The main slot (9 to 44) to drop with its kind and rank, from the stacks whose drop still
/// leaves their kind's keep held (`junk`): the least needed by `rank` of what the drop leaves,
/// then the lowest slot. None with no such stack.
pub fn least_needed(
    slots: &std::collections::BTreeMap<i16, (ItemKind, i32)>,
    junk: &[(ItemKind, i32)],
    rank: &dyn Fn(ItemKind, i32) -> Rank,
) -> Option<(i16, ItemKind, Rank)> {
    let main = |s: &i16| (9..=44).contains(s);
    slots
        .iter()
        .filter(|(s, _)| main(s))
        .filter_map(|(s, (k, n))| {
            let keep = junk.iter().find(|(j, _)| j == k)?.1;
            let total: i32 = slots
                .iter()
                .filter(|(s2, (k2, _))| main(s2) && k2 == k)
                .map(|(_, (_, n2))| n2)
                .sum();
            let left = total - n;
            (left >= keep).then(|| (*s, *k, rank(*k, left)))
        })
        .min_by(|a, b| a.2.cmp(&b.2).then(a.0.cmp(&b.0)))
}

/// The sub-planners whose `make` calls write want lines, each tagged in the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sub {
    /// The forest base's rows (`plan::base`).
    Base,
    /// The eyes craft (`plan::eyes`).
    Eyes,
    /// The End's kit (`plan::end_portal`).
    EndPortal,
    /// The stronghold's stone pickaxes (`plan::stronghold`).
    Stronghold,
}

impl Sub {
    pub const ALL: [Sub; 4] = [Sub::Base, Sub::Eyes, Sub::EndPortal, Sub::Stronghold];

    /// The tag a want line carries.
    pub fn name(self) -> &'static str {
        match self {
            Sub::Base => "base",
            Sub::Eyes => "eyes",
            Sub::EndPortal => "end_portal",
            Sub::Stronghold => "stronghold",
        }
    }
}

/// One episode step of the want lines: `state` is the goal last written for and the keys written.
/// A key joining the short set is a line (what, why); one still short is none; one gone leaves
/// the set, so its return is a line again; a new goal starts afresh. `tag` ends each line.
fn episode(
    state: &mut (String, Vec<String>),
    goal: &str,
    short: &[crate::make::Short],
    tag: &str,
) -> Vec<(String, String)> {
    if state.0 != goal {
        *state = (goal.to_owned(), Vec::new());
    }
    state.1.retain(|k| short.iter().any(|s| s.key == *k));
    let mut out = Vec::new();
    for s in short {
        if state.1.contains(&s.key) {
            continue;
        }
        state.1.push(s.key.clone());
        let kinds = if s.items.is_empty() {
            "fuel".to_owned()
        } else {
            kinds_text(&s.items)
        };
        out.push((
            format!("want {kinds} {} for goal {goal}{tag}", s.n),
            format!("the needs planner makes {} rather than holds it", s.key),
        ));
    }
    out
}

/// Kinds as a want line names them: one, or every kind the recipe's cell takes, joined by `|`.
fn kinds_text(set: &[ItemKind]) -> String {
    set.iter()
        .map(|k| format!("{k:?}"))
        .collect::<Vec<_>>()
        .join("|")
}

/// What a craft is short of: for each ingredient set of its layout, the cells that take it,
/// less what is held of it (the inventory, the cursor and the grid). Only the short ones.
pub fn craft_short(
    w: &World,
    recipe: &data::types::Recipe,
    table: bool,
) -> Vec<(&'static [ItemKind], i32)> {
    let side = if table { 3 } else { 2 };
    let mut sets: Vec<(&'static [ItemKind], i32)> = Vec::new();
    for (_, set) in craft::layout(recipe, side) {
        match sets.iter_mut().find(|(s, _)| *s == set) {
            Some((_, n)) => *n += 1,
            None => sets.push((set, 1)),
        }
    }
    let held = crate::held(w);
    // A table's grid is in its window's slots 1 to 9; window 0's grid (1 to 4) is in `held`.
    let grid = |k: ItemKind| -> i32 {
        if !table {
            return 0;
        }
        w.window.as_ref().map_or(0, |win| {
            (1i16..=9)
                .filter_map(|s| win.slots.get(&s))
                .filter(|(gk, _)| *gk == k)
                .map(|(_, n)| *n)
                .sum()
        })
    };
    sets.into_iter()
        .filter_map(|(set, need)| {
            let have: i32 = set
                .iter()
                .map(|k| held.get(k).copied().unwrap_or(0) + grid(*k))
                .sum();
            (have < need).then_some((set, need - have))
        })
        .collect()
}

impl Plan {
    /// The contexts that hold now: the old drop gates of `Plan::equip`, unchanged.
    pub(crate) fn keep_contexts(&self, w: &World) -> Vec<Context> {
        // Q4: the Nether's leftovers go in the overworld while the stronghold is the aim (race
        // 45695074789 lane 0's full pack took no cobblestone from nine stair legs, and lane 1's
        // crafts failed on a full pack).
        let stronghold_aim = self.aim == crate::Aim::Race
            && w.dimension
                .as_ref()
                .is_some_and(|d| d.name == crate::stronghold::OVERWORLD)
            && (craft::count(w, ItemKind::EnderEye) > 0 || self.stronghold.room.is_some());
        // Q11 (issue 19): the fortress stretch's tunnel fills the pack (race 45766983995: every
        // wooden pickaxe craft failed on a full pack) (`crate::fortress_way`).
        let nether_home = self.ender.phase == crate::endermen::EnderPhase::Home
            && w.dimension
                .as_ref()
                .is_some_and(|d| d.name == crate::home::NETHER);
        let fortress_tunnel = nether_home && self.ender.home.fortress.begun;
        // Q8 (issue 19): the same leftovers on the whole trip home in the Nether, the top-up over
        // (the coordinator, 2026-11-26: Q11's race 45766983995 filled every pack before its
        // tunnel), basalt kept to 64 for the guard and the bridges (the deltas' restock digs it).
        let home_leg =
            nether_home && self.ender.home.top_up_over && !self.ender.home.fortress.begun;
        // fx-nether (fortress-search.md wall 22): the way out in the Nether had no gate, so the
        // tunnels' netherrack filled the pack and the tool reserve waited for a slot (races
        // 47725301764, 47739532034, 47739319311: every bot 35,000 ticks with no pickaxe).
        let nether_out = self.ender.phase != crate::endermen::EnderPhase::Home
            && w.dimension
                .as_ref()
                .is_some_and(|d| d.name == crate::home::NETHER);
        [
            // The [survival] list came with the goal table: a planner without one dropped none.
            (Context::Always, self.table.is_some()),
            (Context::StrongholdAim, stronghold_aim),
            (Context::FortressTunnel, fortress_tunnel),
            (Context::HomeLeg, home_leg),
            (Context::NetherOut, nether_out),
        ]
        .into_iter()
        .filter_map(|(c, on)| on.then_some(c))
        .collect()
    }

    /// The rank the drop rules order by: the keep table's for the stage reached and the
    /// contexts that hold, or one rank for all (the old order) when the table is unreadable.
    pub(crate) fn keep_rank(&self, w: &World) -> impl Fn(ItemKind, i32) -> Rank + use<> {
        let table = self.keep.table.clone().ok();
        let reached = w.stage_reached;
        let ctx = self.keep_contexts(w);
        move |kind, held| {
            table
                .as_ref()
                .map_or(Rank::Surplus, |k| k.rank(kind, held, reached, &ctx))
        }
    }

    /// The old junk lists as `Plan::equip` composed them before the keep table, for the
    /// contexts `ctx` (survival, then the leg's list; Q8 is the fortress list with netherrack and
    /// basalt at home's kept counts). Only the fallback for a keep table that could not be read.
    pub(crate) fn junk_lists(&self, ctx: &[Context]) -> Vec<(ItemKind, i32)> {
        let mut junk = self
            .table
            .as_ref()
            .map(|t| t.survival.junk.clone())
            .unwrap_or_default();
        if ctx.contains(&Context::StrongholdAim) {
            junk.extend(self.stronghold_rules().junk_kinds());
        }
        if ctx.contains(&Context::FortressTunnel) || ctx.contains(&Context::NetherOut) {
            junk.extend(self.fortress_rules().junk_kinds());
        }
        if ctx.contains(&Context::HomeLeg) {
            junk.extend(
                self.fortress_rules()
                    .junk_kinds()
                    .into_iter()
                    .map(|(k, n)| {
                        if k == ItemKind::Basalt {
                            (k, crate::home::BASALT_KEPT)
                        } else if k == ItemKind::Netherrack {
                            (k, crate::home::NETHERRACK_KEPT)
                        } else {
                            (k, n)
                        }
                    }),
            );
        }
        junk
    }

    /// The ledger's `want` lines for the needs planner (`make::make_traced`): one for each item
    /// need its chosen path meets from a producer, not from what is held (`want <kinds> <n> for
    /// goal <id>`, or `want fuel <ticks> ...`). One line an episode: a key is written when it
    /// joins the short set, not again while it stays short, again if it leaves and comes back;
    /// a new goal starts afresh.
    pub(crate) fn goal_wants(&mut self, goal: &str, short: &[crate::make::Short], tick: u64) {
        let lines = episode(&mut self.keep_wants, goal, short, "");
        for (what, why) in lines {
            self.note(tick, what, why);
        }
    }

    /// A sub-planner's `make` call with its want lines: `traced` is `make::make_traced`'s answer,
    /// and the choice is handed back. Lines read `want <kinds> <n> for goal <id> (<sub>)`, once an
    /// episode with each sub's own memory (`Plan::keep_sub_wants`), so one sub's goal never
    /// resets another's.
    pub(crate) fn traced_want<'a>(
        &mut self,
        sub: Sub,
        goal: &str,
        tick: u64,
        traced: (crate::make::Choice<'a>, Vec<crate::make::Short>),
    ) -> crate::make::Choice<'a> {
        let (choice, short) = traced;
        let state = self
            .keep_sub_wants
            .entry(sub.name().to_owned())
            .or_default();
        let lines = episode(state, goal, &short, &format!(" ({})", sub.name()));
        for (what, why) in lines {
            self.note(tick, what, why);
        }
        choice
    }

    /// The ledger's `want` lines for a craft that failed `Missing`: one for each ingredient it is
    /// short of (`want <kinds> <n> for craft <recipe>`), or one note when nothing is short (a
    /// full pack or a stale grid made the failure, not a want).
    pub(crate) fn craft_want(&mut self, w: &World, f: craft::CraftFailure, tick: u64) {
        let missing = match f {
            craft::CraftFailure::Missing => true,
            craft::CraftFailure::StaleWindow
            | craft::CraftFailure::WrongResult
            | craft::CraftFailure::TooManyClicks
            | craft::CraftFailure::Unopened => false,
        };
        let Task::Craft(c) = &self.task else {
            return;
        };
        if !missing {
            return;
        }
        let (id, table) = (c.recipe.clone(), c.table.is_some());
        let Some(recipe) = data::generated::recipes::RECIPES
            .iter()
            .find(|r| r.id == id)
        else {
            return;
        };
        let short = craft_short(w, recipe, table);
        if short.is_empty() {
            self.note(
                tick,
                format!("craft {id} missing with every ingredient held"),
                "no want: the failure was the pack or the grid".to_owned(),
            );
            return;
        }
        for (set, n) in short {
            self.note(
                tick,
                format!("want {} {n} for craft {id}", kinds_text(set)),
                "the craft failed Missing".to_owned(),
            );
        }
    }

    /// The ledger's `want` lines for a smelt that failed `Missing`: its input short of the batch
    /// (`want <kind> <n> for smelt <result>`), or no fuel held (`want fuel 1 ...`), or one note
    /// when neither is short.
    pub(crate) fn smelt_want(&mut self, w: &World, f: smelt::SmeltFailure, tick: u64) {
        let missing = match f {
            smelt::SmeltFailure::Missing => true,
            smelt::SmeltFailure::Unopened
            | smelt::SmeltFailure::Occupied
            | smelt::SmeltFailure::StaleWindow
            | smelt::SmeltFailure::TooManyClicks
            | smelt::SmeltFailure::Slow => false,
        };
        let Task::Smelt(sm) = &self.task else {
            return;
        };
        if !missing {
            return;
        }
        let (input, result, count) = (sm.input, sm.result, sm.count);
        // What the furnace's input slot already holds counts toward the batch.
        let loaded = w
            .window
            .as_ref()
            .and_then(|win| win.slots.get(&smelt::INPUT).copied())
            .filter(|(k, _)| *k == input)
            .map_or(0, |(_, n)| n);
        let short_in = count - crate::held(w).get(&input).copied().unwrap_or(0) - loaded;
        let no_fuel = smelt::fuels_held(w).is_empty();
        let mut wanted = false;
        if short_in > 0 {
            wanted = true;
            self.note(
                tick,
                format!("want {input:?} {short_in} for smelt {result:?}"),
                "the smelt failed Missing".to_owned(),
            );
        }
        if no_fuel {
            wanted = true;
            self.note(
                tick,
                format!("want fuel 1 for smelt {result:?}"),
                "the smelt failed Missing: no fuel held".to_owned(),
            );
        }
        if !wanted {
            self.note(
                tick,
                format!("smelt {result:?} missing with input and fuel held"),
                "no want: the failure was the pack or a slot".to_owned(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use data::ItemKind::{
        Andesite, Basalt, Bucket, Cobblestone, Dirt, Feather, Granite, Gravel, Netherrack,
        SoulSoil, String as Str,
    };
    use std::collections::BTreeMap;

    fn table() -> Keep {
        Keep::parse(KEEP_TOML).unwrap()
    }

    fn full_of_buckets() -> BTreeMap<i16, (ItemKind, i32)> {
        (9i16..=44).map(|s| (s, (Bucket, 1))).collect()
    }

    /// The committed keep.toml parses, every name an item and every stage a stage.
    #[test]
    fn the_committed_table_parses() {
        let k = Keep::parse(KEEP_TOML);
        assert!(k.is_ok(), "{k:?}");
        assert!(table().rows.len() > 40);
    }

    /// Race 48044024988 rs-l03-b02's pack: the badlands' clay and terracotta have rows now (so
    /// the rule drops them), and a kind with none in two slots or more is named.
    #[test]
    fn the_badlands_by_products_have_rows_and_unlisted_kinds_are_named() {
        let t = table();
        for n in [
            "clay_ball",
            "terracotta",
            "red_terracotta",
            "moss_block",
            "rooted_dirt",
        ] {
            let k = ItemKind::from_name(n).unwrap();
            assert!(t.rows.iter().any(|r| r.kind == k), "{n} has no row");
            assert_eq!(
                t.junk(None, &[Context::Always])
                    .iter()
                    .find(|(j, _)| *j == k),
                Some(&(k, 0))
            );
        }
        let lodestone = ItemKind::from_name("lodestone").unwrap();
        let mut slots: BTreeMap<i16, (ItemKind, i32)> = BTreeMap::new();
        slots.insert(9, (lodestone, 64));
        slots.insert(10, (lodestone, 64));
        slots.insert(11, (Bucket, 1));
        slots.insert(12, (ItemKind::from_name("clay_ball").unwrap(), 64));
        slots.insert(13, (ItemKind::from_name("clay_ball").unwrap(), 64));
        slots.insert(1, (lodestone, 64)); // the craft grid is not the pack
        // Held on purpose, never named: spare pickaxes and the press's furnaces.
        slots.insert(14, (ItemKind::StonePickaxe, 1));
        slots.insert(15, (ItemKind::StonePickaxe, 1));
        slots.insert(16, (ItemKind::Furnace, 64));
        slots.insert(17, (ItemKind::Furnace, 30));
        assert_eq!(unlisted(&t, &slots), vec![(lodestone, 2)]);
    }

    /// An unknown stage is an error, never a row skipped.
    #[test]
    fn an_unknown_stage_or_item_is_an_error() {
        assert!(Keep::parse("[[item]]\nname = \"string\"\nneeds = [[\"bow\", 3]]").is_err());
        assert!(Keep::parse("[[item]]\nname = \"no_such_item\"").is_err());
    }

    /// The issue's test: a full pack drops cobblestone before string. Both have two stacks, and
    /// each drop would leave its keep, but string's need (the bow line) is nearer.
    #[test]
    fn a_full_inventory_drops_cobblestone_before_string() {
        let k = table();
        let ctx = [Context::Always];
        let reached = Some(Stage::Nether);
        let junk = k.junk(reached, &ctx);
        let mut slots = full_of_buckets();
        slots.insert(9, (Str, 8));
        slots.insert(10, (Str, 8));
        slots.insert(11, (Cobblestone, 64));
        slots.insert(12, (Cobblestone, 64));
        let rank = |kind: ItemKind, held: i32| k.rank(kind, held, reached, &ctx);
        let (slot, kind, r) = least_needed(&slots, &junk, &rank).unwrap();
        assert_eq!((slot, kind), (11, Cobblestone));
        assert_eq!(
            r,
            Rank::Needed {
                stage: Stage::Win,
                by: 64
            }
        );
        // With the cobblestone gone to its keep, string is next: its drop still leaves 8.
        slots.remove(&11);
        slots.insert(11, (Bucket, 1));
        let (slot, kind, _) = least_needed(&slots, &junk, &rank).unwrap();
        assert_eq!((slot, kind), (9, Str));
        // Pure junk (needed by nothing) goes before either.
        slots.insert(44, (Andesite, 3));
        let (slot, kind, r) = least_needed(&slots, &junk, &rank).unwrap();
        assert_eq!((slot, kind, r), (44, Andesite, Rank::Surplus));
    }

    /// #239: the pearls_6 relay pack (296 clay balls and a lush cave's moss, 0 free slots) drops
    /// all of them as surplus, and the cobblestone's keep stays.
    #[test]
    fn a_lush_cave_pack_drops_clay_and_moss() {
        let k = table();
        let ctx = [Context::Always];
        let reached = Some(Stage::Nether);
        let junk = k.junk(reached, &ctx);
        let mut slots = full_of_buckets();
        slots.insert(9, (Cobblestone, 64));
        slots.insert(10, (ItemKind::MossBlock, 20));
        slots.insert(11, (ItemKind::ClayBall, 16));
        slots.insert(12, (ItemKind::ClayBall, 16));
        slots.insert(13, (ItemKind::Azalea, 2));
        slots.insert(14, (ItemKind::MossCarpet, 1));
        let rank = |kind: ItemKind, held: i32| k.rank(kind, held, reached, &ctx);
        let mut dropped = Vec::new();
        while let Some((slot, kind, r)) = least_needed(&slots, &junk, &rank) {
            assert_eq!(r, Rank::Surplus, "{kind:?} in slot {slot}");
            slots.remove(&slot);
            dropped.push(kind);
        }
        assert_eq!(
            dropped,
            [
                ItemKind::MossBlock,
                ItemKind::ClayBall,
                ItemKind::ClayBall,
                ItemKind::Azalea,
                ItemKind::MossCarpet,
            ]
        );
        assert_eq!(slots.get(&9), Some(&(Cobblestone, 64)));
    }

    /// Ranks are ordered least needed first.
    #[test]
    fn ranks_order_least_needed_first() {
        let far = Rank::Needed {
            stage: Stage::Win,
            by: 64,
        };
        let near = Rank::Needed {
            stage: Stage::BowArmed,
            by: 8,
        };
        assert!(Rank::Surplus < far && far < near && near < Rank::Unlisted);
        let k = table();
        let ctx = [Context::Always];
        assert_eq!(k.rank(Cobblestone, 65, None, &ctx), Rank::Surplus);
        assert_eq!(k.rank(Cobblestone, 64, None, &ctx), far);
        assert_eq!(k.rank(Andesite, 5, None, &ctx), Rank::Surplus);
        assert_eq!(k.rank(Netherrack, 500, None, &ctx), Rank::Unlisted);
        assert_eq!(k.rank(Bucket, 1, None, &ctx), Rank::Unlisted);
        // Past the bow line, string's nearest need is the end's.
        assert_eq!(
            k.rank(Str, 8, Some(Stage::End), &ctx),
            Rank::Needed {
                stage: Stage::Win,
                by: 8
            }
        );
    }

    /// fx-nether (fortress-search.md wall 22): on the way out in the Nether netherrack keeps 128,
    /// basalt 64, and the leftovers are surplus; the home leg's counts still win there.
    #[test]
    fn the_nether_out_keeps_128_netherrack() {
        let k = table();
        let count = |ctx: &[Context], kind| {
            k.junk(None, ctx)
                .iter()
                .find(|(j, _)| *j == kind)
                .map(|(_, n)| *n)
        };
        let out = [Context::Always, Context::NetherOut];
        assert_eq!(count(&out, Netherrack), Some(128));
        assert_eq!(count(&out, Basalt), Some(64));
        assert_eq!(count(&out, SoulSoil), Some(0));
        assert_eq!(count(&out, Cobblestone), Some(64), "survival's row first");
        assert_eq!(k.rank(Netherrack, 1024, None, &out), Rank::Surplus);
        assert_eq!(
            count(
                &[Context::Always, Context::HomeLeg, Context::NetherOut],
                Netherrack
            ),
            Some(192)
        );
    }

    /// The gates are the old ones: the Nether's leftovers drop only where their list did, and
    /// netherrack keeps each list's count.
    #[test]
    fn the_contexts_keep_the_old_gates() {
        let k = table();
        let count = |ctx: &[Context], kind| {
            k.junk(None, ctx)
                .iter()
                .find(|(j, _)| *j == kind)
                .map(|(_, n)| *n)
        };
        assert_eq!(count(&[Context::Always], SoulSoil), None);
        assert_eq!(count(&[Context::Always], Netherrack), None);
        assert_eq!(
            count(&[Context::Always, Context::StrongholdAim], Netherrack),
            Some(64)
        );
        assert_eq!(
            count(&[Context::Always, Context::FortressTunnel], Netherrack),
            Some(128)
        );
        assert_eq!(
            count(&[Context::Always, Context::HomeLeg], Netherrack),
            Some(192)
        );
        assert_eq!(
            count(&[Context::Always, Context::HomeLeg], Basalt),
            Some(64)
        );
        assert_eq!(
            count(&[Context::Always, Context::FortressTunnel], Basalt),
            Some(0)
        );
        // Gravel: survival's 16 first, as the old find-first order had it.
        assert_eq!(
            count(&[Context::Always, Context::FortressTunnel], Gravel),
            Some(16)
        );
        assert_eq!(count(&[Context::Always], Feather), Some(16));
        // The same full pack in the Nether drops soul soil only on the home leg.
        let mut slots = full_of_buckets();
        slots.insert(20, (SoulSoil, 40));
        for (ctx, want) in [
            (vec![Context::Always], None),
            (vec![Context::Always, Context::HomeLeg], Some(20)),
            (vec![Context::Always, Context::FortressTunnel], Some(20)),
        ] {
            let junk = k.junk(None, &ctx);
            let rank = |kind: ItemKind, held: i32| k.rank(kind, held, None, &ctx);
            assert_eq!(
                least_needed(&slots, &junk, &rank).map(|(s, _, _)| s),
                want,
                "{ctx:?}"
            );
        }
    }

    /// The forest base's drop (`base::drop_slot_by`) keeps its gate and orders by rank: with
    /// string listed before cobblestone, cobblestone (needed later, by the end) goes first;
    /// one rank for all is the old list order.
    #[test]
    fn the_base_drops_cobblestone_before_string() {
        let k = table();
        let ctx = [Context::Always];
        let mut w = World::new();
        w.inventory.slots = full_of_buckets();
        w.inventory.slots.insert(9, (Str, 8));
        w.inventory.slots.insert(10, (Cobblestone, 64));
        let base = crate::base::Base {
            drop: vec!["string".to_owned(), "cobblestone".to_owned()],
            ..crate::base::Base::default()
        };
        let rank = |kind: ItemKind, held: i32| k.rank(kind, held, Some(Stage::Nether), &ctx);
        assert_eq!(
            crate::base::drop_slot_by(&w, &base, &rank).map(|(s, k, _)| (s, k)),
            Some((10, Cobblestone))
        );
        assert_eq!(
            crate::base::drop_slot(&w, &base),
            Some((9, Str)),
            "the old order"
        );
        // A kind not in the base's list never goes, whatever its rank.
        let only = crate::base::Base {
            drop: vec!["string".to_owned()],
            ..crate::base::Base::default()
        };
        assert_eq!(
            crate::base::drop_slot_by(&w, &only, &rank).map(|(s, k, _)| (s, k)),
            Some((9, Str))
        );
    }

    /// The base's drop passes over a held-back kind (race 47752643988 lane 0: granite and tuff
    /// dropped by the base and the junk drop in turn, each picked up again): cobblestone held
    /// back, string goes; both held back, nothing goes.
    #[test]
    fn the_base_drop_passes_over_held_back_junk() {
        let k = table();
        let ctx = [Context::Always];
        let mut w = World::new();
        w.inventory.slots = full_of_buckets();
        w.inventory.slots.insert(9, (Str, 8));
        w.inventory.slots.insert(10, (Cobblestone, 64));
        let base = crate::base::Base {
            drop: vec!["string".to_owned(), "cobblestone".to_owned()],
            ..crate::base::Base::default()
        };
        let rank = |kind: ItemKind, held: i32| k.rank(kind, held, Some(Stage::Nether), &ctx);
        let drop = |held: &[ItemKind]| {
            crate::base::drop_slot_held(&w, &base, &rank, held).map(|(s, k, _)| (s, k))
        };
        assert_eq!(drop(&[]), Some((10, Cobblestone)));
        assert_eq!(drop(&[Cobblestone]), Some((9, Str)));
        assert_eq!(drop(&[Cobblestone, Str]), None);
    }

    /// A kind dropped a second time within `REPICKUP_TICKS`, by either drop, is held back
    /// (race 47752643988 lane 0: granite dropped every 20 ticks for 24,000 ticks); a drop after
    /// the window is not.
    #[test]
    fn a_kind_dropped_again_soon_is_held_back() {
        let mut p = Plan::new(crate::Aim::Race);
        p.junk_dropped(Granite, 0, 1000);
        assert!(p.junk_back(1000).is_empty());
        p.junk_dropped(Granite, 0, 1020);
        assert_eq!(p.junk_back(1020), vec![Granite]);
        p.junk_dropped(Dirt, 0, 1000);
        p.junk_dropped(Dirt, 0, 1000 + crate::REPICKUP_TICKS + 1);
        assert_eq!(p.junk_back(1300), vec![Granite]);
        assert!(
            p.junk_back(1020 + crate::stronghold::JUNK_BACK_TICKS)
                .is_empty()
        );
    }

    /// A kept item on the cursor takes a held-back junk stack's slot (race 47789545520 lane 0:
    /// a stone pickaxe on the cursor over a full pack of held-back junk for 19,000 ticks); held
    /// junk on the cursor is not swapped in for it.
    #[test]
    fn a_pickaxe_on_the_cursor_takes_a_held_back_junk_slot() {
        let mut p = Plan::with_table(crate::Aim::Race, Arc::new(goals_table()));
        let mut w = World::new();
        w.inventory.slots = full_of_buckets();
        for s in 9..=12 {
            w.inventory.slots.insert(s, (Granite, 64));
        }
        w.inventory.carried = Some((data::ItemKind::StonePickaxe, 1));
        p.stronghold.junk_held = vec![(Granite, 10_000)];
        p.equip(&w, 100);
        let acts = p.take_acts();
        assert!(
            acts.iter().any(|a| matches!(
                a,
                world::Act::Click { slot, button: 0, mode: 0 } if (9..=12).contains(slot)
            )),
            "{acts:?} {:?}",
            p.events.iter().map(|e| &e.what).collect::<Vec<_>>()
        );
        assert!(
            p.events.iter().any(|e| e
                .what
                .starts_with("cursor: a held-back Granite's slot taken")),
            "{:?}",
            p.events.iter().map(|e| &e.what).collect::<Vec<_>>()
        );
        // Held-back granite on the cursor itself goes out (race 47807579593 lane 2: held-back
        // red mushrooms on the cursor through two nights).
        let mut p = Plan::with_table(crate::Aim::Race, Arc::new(goals_table()));
        w.inventory.carried = Some((Granite, 8));
        p.stronghold.junk_held = vec![(Granite, 10_000)];
        p.equip(&w, 100);
        assert!(
            p.events
                .iter()
                .any(|e| e.what.starts_with("drop Granite from the cursor")),
            "{:?}",
            p.events.iter().map(|e| &e.what).collect::<Vec<_>>()
        );
    }

    /// A stack on the cursor is put down even while a task acts every tick: twice the wait, the
    /// put-down goes ahead of the task's acts (race 47818249291 lane 1: a stone pickaxe on the
    /// cursor from 6,120 under a dig that never finished).
    #[test]
    fn the_cursor_is_put_down_ahead_of_a_digs_acts() {
        let mut p = Plan::new(crate::Aim::Race);
        let mut w = World::new();
        w.inventory.carried = Some((data::ItemKind::StonePickaxe, 1));
        let dig = world::Act::Swing;
        let mut put = None;
        for t in (0..=400).step_by(20) {
            w.session.server_ticks = t;
            p.acts.push(dig);
            p.cursor_watch(&w);
            let acts = p.take_acts();
            if let Some(world::Act::Click {
                slot,
                button: 0,
                mode: 0,
            }) = acts.first()
            {
                put = Some((t, *slot));
                break;
            }
        }
        assert!(put.is_some(), "never put down");
        let Some((t, slot)) = put else {
            return;
        };
        assert!(t >= 2 * crate::CURSOR_STUCK_TICKS, "{t}");
        assert!((9..=44).contains(&slot), "{slot}");
        assert!(
            p.events
                .iter()
                .any(|e| e.why.contains("ahead of the task's acts")),
            "{:?}",
            p.events.iter().map(|e| &e.what).collect::<Vec<_>>()
        );
    }

    /// The way home's free slot passes over held-back kinds too (race 47789545520 lane 1: 1,157
    /// netherrack and other drops picked up again): the next biggest Nether stack, or none.
    #[test]
    fn the_way_homes_free_slot_passes_over_held_back_junk() {
        let mut w = World::new();
        w.inventory.slots = full_of_buckets();
        w.inventory.slots.insert(9, (Netherrack, 64));
        w.inventory.slots.insert(10, (Basalt, 32));
        assert_eq!(crate::base::home_free_slot(&w), Some((9, Netherrack)));
        assert_eq!(
            crate::base::home_free_slot_except(&w, &[Netherrack]),
            Some((10, Basalt))
        );
        assert_eq!(
            crate::base::home_free_slot_except(&w, &[Netherrack, Basalt]),
            None
        );
    }

    fn goals_table() -> crate::make::Table {
        let goals: crate::make::Goals =
            toml::from_str(include_str!("../../../config/goals.toml")).unwrap();
        crate::make::Table::new(&goals).unwrap()
    }

    /// The needs planner's path names what it makes rather than holds: from nothing, the kit's
    /// sticks; with the kit held, nothing.
    #[test]
    fn the_needs_planners_path_names_its_wants() {
        let t = goals_table();
        let kit = t.until("table").unwrap();
        let near = |_: data::BlockKind| false;
        let none = crate::make::Counts::new();
        let (_, short) =
            crate::make::make_traced(&t, &none, &near, true, &crate::make::Wear::default(), kit);
        assert!(
            short.iter().any(|s| s.key == "item:stick" && s.n == 4),
            "{short:?}"
        );
        let mut held = crate::make::Counts::new();
        held.insert(ItemKind::Stick, 4);
        held.insert(ItemKind::CraftingTable, 1);
        let (choice, short) =
            crate::make::make_traced(&t, &held, &near, true, &crate::make::Wear::default(), kit);
        assert_eq!(choice, crate::make::Choice::Done);
        assert!(short.is_empty(), "{short:?}");
    }

    /// One want line an episode: a key short again on the next tick writes nothing; one that
    /// left and came back writes again; a new goal starts afresh.
    #[test]
    fn a_want_is_written_once_an_episode() {
        let mut p = Plan::new(crate::Aim::Race);
        let stick = crate::make::Short {
            key: "item:stick".to_owned(),
            items: vec![ItemKind::Stick],
            n: 4,
        };
        let wants = |p: &Plan| {
            p.events
                .iter()
                .filter(|e| e.what.starts_with("want "))
                .count()
        };
        p.goal_wants("kit", std::slice::from_ref(&stick), 1);
        p.goal_wants("kit", std::slice::from_ref(&stick), 2);
        assert_eq!(wants(&p), 1);
        assert_eq!(
            p.events.last().map(|e| e.what.as_str()),
            Some("want Stick 4 for goal kit")
        );
        p.goal_wants("kit", &[], 3);
        p.goal_wants("kit", std::slice::from_ref(&stick), 4);
        assert_eq!(wants(&p), 2);
        p.goal_wants("iron", std::slice::from_ref(&stick), 5);
        assert_eq!(wants(&p), 3);
    }

    /// A leg's need: the largest count its rows name in the span, `during` included, across
    /// every context; the drop rule never sees `during` (77-stash's cases).
    #[test]
    fn a_legs_need_is_the_largest_count_in_its_span() {
        let k = table();
        let span = |r: std::ops::RangeInclusive<Stage>| -> Vec<Stage> {
            Stage::ALL.into_iter().filter(|s| r.contains(s)).collect()
        };
        let leg = span(Stage::Nether..=Stage::Pearls12);
        let after = span(Stage::Overworld..=Stage::Win);
        assert_eq!(k.need_in(Cobblestone, &leg), 64);
        // The leg's bow and arrows are made from what is held (bow-mobs wall 20).
        assert_eq!(k.need_in(Feather, &leg), 16);
        assert_eq!(k.need_in(Str, &leg), 8);
        assert_eq!(k.need_in(Feather, &after), 16);
        assert_eq!(k.need_in(Str, &after), 8);
        assert_eq!(k.need_in(Gravel, &leg), 16);
        assert_eq!(k.need_in(Bucket, &after), 0, "no row");
        // Every context: netherrack's home-leg row names 192 by win.
        assert_eq!(k.need_in(Netherrack, &after), 192);
        let two = Keep::parse(
            "[[item]]\nname = \"dirt\"\nneeds = [[\"win\", 8]]\nduring = [[\"nether\", 32], [\"spawner\", 48]]\n",
        )
        .unwrap();
        assert_eq!(two.need_in(ItemKind::Dirt, &leg), 48, "the largest");
        // `during` moves no count the drop rule keeps, and no rank.
        let ctx = [Context::Always];
        assert_eq!(
            two.junk(Some(Stage::Nether), &ctx),
            vec![(ItemKind::Dirt, 8)]
        );
        assert_eq!(
            two.rank(ItemKind::Dirt, 8, Some(Stage::Nether), &ctx),
            Rank::Needed {
                stage: Stage::Win,
                by: 8
            }
        );
    }

    /// A sub-planner's want line: tagged with its source, once an episode, its memory its own.
    fn a_subs_want_fires_once_an_episode(sub: Sub) {
        let mut p = Plan::new(crate::Aim::Race);
        let stick = crate::make::Short {
            key: "item:stick".to_owned(),
            items: vec![ItemKind::Stick],
            n: 4,
        };
        let tagged = format!("want Stick 4 for goal kit ({})", sub.name());
        let count = |p: &Plan| p.events.iter().filter(|e| e.what == tagged).count();
        let traced = |short: &[crate::make::Short]| (crate::make::Choice::Stuck, short.to_vec());
        let one = std::slice::from_ref(&stick);
        assert_eq!(
            p.traced_want(sub, "kit", 1, traced(one)),
            crate::make::Choice::Stuck
        );
        p.traced_want(sub, "kit", 2, traced(one));
        assert_eq!(count(&p), 1, "once while it stays short");
        // The main planner and the other subs keep their own memory.
        p.goal_wants("other", one, 3);
        for other in Sub::ALL.into_iter().filter(|o| *o != sub) {
            p.traced_want(other, "other", 3, traced(one));
        }
        p.traced_want(sub, "kit", 4, traced(one));
        assert_eq!(count(&p), 1, "another source's goal resets nothing");
        p.traced_want(sub, "kit", 5, traced(&[]));
        p.traced_want(sub, "kit", 6, traced(one));
        assert_eq!(count(&p), 2, "gone and back is a new episode");
    }

    #[test]
    fn the_bases_want_fires_once_an_episode() {
        a_subs_want_fires_once_an_episode(Sub::Base);
    }

    #[test]
    fn the_eyes_want_fires_once_an_episode() {
        a_subs_want_fires_once_an_episode(Sub::Eyes);
    }

    #[test]
    fn the_end_portals_want_fires_once_an_episode() {
        a_subs_want_fires_once_an_episode(Sub::EndPortal);
    }

    #[test]
    fn the_strongholds_want_fires_once_an_episode() {
        a_subs_want_fires_once_an_episode(Sub::Stronghold);
    }

    #[derive(serde::Deserialize)]
    struct Lists {
        survival: List,
        stronghold: List,
        fortress_way: List,
    }

    #[derive(serde::Deserialize)]
    struct List {
        junk: Vec<(String, i32)>,
    }

    type Junk = Vec<(ItemKind, i32)>;

    fn kinds(l: &[(String, i32)]) -> Junk {
        l.iter()
            .map(|(n, c)| (ItemKind::from_name(n).unwrap(), *c))
            .collect()
    }

    /// No regression: for every context and stage, keep.toml's counts are the goals.toml junk
    /// lists' as `Plan::equip` composed them (survival, then the leg's list; Q8 the fortress list
    /// with netherrack and basalt at home's kept counts), find-first.
    #[test]
    fn the_rows_are_the_old_junk_lists() {
        let text = include_str!("../../../config/goals.toml");
        let lists: Lists = toml::from_str(text).unwrap();
        let survival = kinds(&lists.survival.junk);
        let stronghold = kinds(&lists.stronghold.junk);
        let fortress = kinds(&lists.fortress_way.junk);
        let q8: Vec<(ItemKind, i32)> = fortress
            .iter()
            .map(|(k, n)| match k {
                Basalt => (*k, crate::home::BASALT_KEPT),
                Netherrack => (*k, crate::home::NETHERRACK_KEPT),
                _ => (*k, *n),
            })
            .collect();
        let k = table();
        let cases: [(Vec<Context>, Junk); 4] = [
            (vec![Context::Always], survival.clone()),
            (
                vec![Context::Always, Context::StrongholdAim],
                [survival.clone(), stronghold].concat(),
            ),
            (
                vec![Context::Always, Context::FortressTunnel],
                [survival.clone(), fortress].concat(),
            ),
            (
                vec![Context::Always, Context::HomeLeg],
                [survival, q8].concat(),
            ),
        ];
        let first = |l: &[(ItemKind, i32)], kind: ItemKind| {
            l.iter().find(|(j, _)| *j == kind).map(|(_, n)| *n)
        };
        for (ctx, old) in &cases {
            for reached in std::iter::once(None).chain(Stage::ALL.into_iter().map(Some)) {
                let new = k.junk(reached, ctx);
                for (kind, _) in old.iter().chain(new.iter()) {
                    assert_eq!(
                        first(&new, *kind),
                        first(old, *kind),
                        "{kind:?} in {ctx:?} at {reached:?}"
                    );
                }
            }
        }
    }
}
