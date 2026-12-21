//! Wall G4 (docs/problems/fortress-search.md): the tool reserve. In any dimension, a digging
//! task chosen with no pickaxe left and the makings of a stone one held (three of
//! `#stone_tool_materials`, two sticks' worth of wood, a table held or at hand) makes the
//! pickaxe first: the table is placed beside the feet, the crafts made, and the table dug again.
//! Race 46818615337's fourteen Nether bots dug netherrack by hand for 62,820 to 67,100 ticks of
//! about 70,000 (113 ticks a tunnel cell against 20 with a pickaxe) with a table, 54 cobblestone
//! and 5 sticks in the pack. Called from `Plan::step`'s choice (`reserve_gate`); every rule notes
//! when it fires.

use world::World;

use crate::{Plan, Task};

/// `[tool_reserve]` in `config/goals.toml`; the defaults are the config's (a test holds them
/// equal).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ReserveRules {
    /// Tasks a round may begin (a table placed, the crafts, the table dug) before it ends.
    pub tasks: u32,
    /// Ticks after a round that ended with no pickaxe before the next may begin.
    pub retry_ticks: u64,
    /// The climb reserve (fx-ready, #167): the feet height a climb out is counted up to, and
    /// the digs a rise costs.
    pub climb_to: i32,
    pub climb_digs: i32,
    /// fx-stall (#342, lane 7): the uses under which a wooden pickaxe held alone is replaced
    /// by a stone one before a digging task, when the stone one is makeable.
    pub weak_uses: i32,
    /// fx-stall (#342): uses added to the climb's cost, so the reserve holds a leg's digs before
    /// the pickaxes are short, not after (lane 7: held at y -10 with 197 uses for a 222-use
    /// climb, dry at y 22 on the way up; a six-step leg burns about 18 uses).
    pub climb_margin: i32,
    /// fx-ready (#167, docs/problems/lean-gate.md wall 6): on cast first's descent the climb
    /// reserve holds only under the digs a cast takes, not a climb back to `climb_to`.
    pub cast_digs: i32,
    /// full-spill: with no main slot free a round still runs, each craft dropping one stack of
    /// the least needed junk for its result. Off: a full pack ends the round before it begins.
    pub full_spill: bool,
    /// search-digs: on the stronghold search (arrived at the fix, or a room known) the climb
    /// reserve holds only under this many uses, not a climb back to `climb_to`. 0: off.
    pub search_digs: i32,
    /// climb-not-wait: a rising staircase the climb reserve would hold goes on when the wood
    /// choice taken in its place only waits (`climb_goes_on`). Off: the hold as before.
    pub climb_not_wait: bool,
}

/// climb-not-wait: whether the climb reserve lets its held task through: the switch set, the
/// task held a staircase up, and the wood choice in its place a wait. The reserve holds a dig so
/// that the bot climbs; a climb swapped for a wait is the hold against its own aim (race
/// 50783191345 lane 1: no pickaxe at y 39, 24 under a log, every stairs up of the climb home
/// swapped for the night's wait, each counted a stall, every heading refused, 19,400 ticks still).
pub fn climb_goes_on(on: bool, rising: bool, wood_waits: bool) -> bool {
    on && rising && wood_waits
}

/// full-spill: the kind a full pack drops a stack of for a pickaxe round's crafts: the keep
/// rule's least needed junk, never the round's own makings (sticks, planks, logs, a table), and
/// a pickaxe's stone only while three stay after a whole stack is gone.
pub fn spill_kind(least: Option<data::ItemKind>, held: i32) -> Option<data::ItemKind> {
    let k = least?;
    let tagged = |tag: &str| {
        data::generated::tags::item_tag(tag)
            .unwrap_or(&[])
            .contains(&k)
    };
    if matches!(k, data::ItemKind::Stick | data::ItemKind::CraftingTable)
        || tagged("planks")
        || tagged("logs")
        || tagged("pickaxes")
    {
        return None;
    }
    let stone = matches!(
        k,
        data::ItemKind::Cobblestone | data::ItemKind::CobbledDeepslate | data::ItemKind::Blackstone
    );
    if stone && held - data::generated::item_props::max_stack(k) < 3 {
        return None;
    }
    Some(k)
}

/// search-digs: whether the stronghold search digs on where the climb reserve would hold it: the
/// search in hand, the switch set, and its uses still held. The search ends at the portal, not
/// back on the surface.
pub fn search_digs_on(searching: bool, uses: i32, floor: i32) -> bool {
    floor > 0 && searching && uses >= floor
}

impl Default for ReserveRules {
    fn default() -> Self {
        Self {
            tasks: 8,
            retry_ticks: 2400,
            climb_to: 64,
            climb_digs: 3,
            weak_uses: 100,
            climb_margin: 36,
            cast_digs: 131,
            full_spill: false,
            search_digs: 0,
            climb_not_wait: false,
        }
    }
}

/// The round in hand.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ReserveState {
    /// A round is running: its tasks begun, and the pickaxes made in the run.
    pub picking: bool,
    pub tasks: u32,
    pub retry_at: u64,
    pub made: u32,
    /// A pickaxe made with the table still down: dug at the next task that may wait.
    pub owed_table: bool,
    /// The fortress search's wood for pickaxes (`Plan::search_wood`): gathering now, and the
    /// walks made in the run.
    pub wood_gathering: bool,
    pub wood_walks: u32,
    /// fx-ready (#167): the lava hunt's wood (`Plan::hunt_wood`): gathering now, and the walks
    /// made in the run.
    pub hunt_wood: bool,
    pub hunt_wood_walks: u32,
    /// fx-ready (#167): the lava hunt gone dry (`Plan::hunt_dry`): no pickaxe and none makeable,
    /// the times it began in the run, where the hunt's own stairs began (the walk back's end),
    /// and the walk back's nearest distance and the hops that came no nearer.
    pub hunt_dry: bool,
    pub hunt_dry_count: u32,
    pub own_top: Option<crate::path::Cell>,
    pub dry_best: Option<(f64, u32)>,
    /// fx-ready (#167): the climb reserve holds (`Plan::climb_reserve`), and the times it began.
    pub climbing: bool,
    pub climbs: u32,
    /// fx-ready (#167, ready-wood.md wall 9): climb-reserve checks that found a table remembered
    /// near but none at hand (`Plan::pickaxe_in_reach`), and whether this climb has said so.
    #[serde(default)]
    pub far_tables: u32,
    #[serde(default)]
    pub far_said: bool,
    /// fx-ready (#218): search tunnels in the Nether held for the last pickaxe
    /// (`Plan::last_pickaxe_kept`), and whether this spell has said so.
    #[serde(default)]
    pub last_kept: u32,
    #[serde(default)]
    pub last_said: bool,
    /// fx-stall (#342): rounds begun to replace a worn wooden pickaxe (`Plan::weak_pick`).
    #[serde(default)]
    pub weak_rounds: u32,
    /// fx-ready (#167, wall 6): when "cast first: no climb out for wood" / "cast first: no wood
    /// trip from below" were last said (once a `retry_ticks` each), and the times they held.
    #[serde(default)]
    pub descent_climb_said: Option<u64>,
    #[serde(default)]
    pub descent_climbs_kept: u32,
    /// search-digs: digs let on by the stronghold search where the climb reserve would hold.
    #[serde(default)]
    pub search_climbs_kept: u32,
    /// climb-not-wait: rising staircases let on where the wood choice only waited, and when it
    /// was last said.
    #[serde(default)]
    pub climbs_let: u32,
    #[serde(default)]
    pub climb_let_said: Option<u64>,
    #[serde(default)]
    pub descent_wood_said: Option<u64>,
    #[serde(default)]
    pub descent_wood_kept: u32,
}

/// Whether a chosen task digs (the tasks a pickaxe speeds).
pub fn digs(t: &Task) -> bool {
    match t {
        Task::Stairs(_) | Task::Dig(_) | Task::Redig(_) => true,
        Task::Idle
        | Task::ToLog(_)
        | Task::Explore(_)
        | Task::Craft(_)
        | Task::Place(_)
        | Task::Smelt(_)
        | Task::Stash(_)
        | Task::Fetch(_)
        | Task::Scoop(_)
        | Task::Cast(_)
        | Task::Enter(_)
        | Task::Escape(_)
        | Task::Swim(_, _)
        | Task::Boat(_)
        | Task::Defend(_)
        | Task::Eat(_)
        | Task::Hunt(_)
        | Task::Throw(_)
        | Task::Dragon(_)
        | Task::Brew(_)
        | Task::Give(_) => false,
    }
}

impl Plan {
    /// The chosen task, or the reserve's step before it: a round runs while no pickaxe is held
    /// and the makings are; the table is taken back once one is.
    pub fn reserve_gate(&mut self, w: &World, chosen: Task, tick: u64) -> Task {
        let rules = self
            .table
            .as_ref()
            .map(|t| t.tool_reserve.clone())
            .unwrap_or_default();
        if let Some(t) = self.climb_reserve(w, &chosen, &rules, tick) {
            return t;
        }
        let weak = self.weak_pick(w, &chosen, &rules, tick);
        if crate::holds_pickaxe(w) && !weak {
            if self.reserve.picking {
                self.reserve.picking = false;
                self.reserve.tasks = 0;
                self.reserve.made += 1;
                self.reserve.owed_table = true;
                self.note(
                    tick,
                    "tool reserve: stone pickaxe made".to_owned(),
                    format!("{} made this run; the table taken back", self.reserve.made),
                );
            }
            // The table is dug only in place of a task that may wait (never a defence).
            if self.reserve.owed_table
                && (digs(&chosen) || matches!(chosen, Task::Idle | Task::Explore(_)))
            {
                self.reserve.owed_table = false;
                return self.carry_table(w, tick).unwrap_or(chosen);
            }
            return chosen;
        }
        // Only a digging task waits for the round, or a walk while one runs (the table placed would
        // be left behind); a defence, a meal, an escape never does.
        let waits = digs(&chosen)
            || (self.reserve.picking && matches!(chosen, Task::Idle | Task::Explore(_)));
        if !waits {
            return chosen;
        }
        // A full pack: no round (wall 10: a craft into one failed twelve times running), unless
        // full-spill is on and the keep rule has a stack to drop for each craft's result. Race
        // 50695237505: 49 "a stone one made first" rounds in 5 bots made no pickaxe, each pack
        // full; lane 5 dug its stairs by hand from y 41, lane 2 stood 18,000 ticks.
        let full = (9i16..=44).all(|s| w.inventory.slots.contains_key(&s));
        let least = if full && rules.full_spill {
            self.table
                .as_ref()
                .and_then(|t| crate::junk_slot(&w.inventory.slots, &t.survival.junk))
                .map(|(_, k)| k)
        } else {
            None
        };
        let spill = spill_kind(least, least.map_or(0, |k| crate::craft::count(w, k)));
        if tick < self.reserve.retry_at {
            return chosen;
        }
        if full && spill.is_none() {
            // Said, and the round put off a retry, so a full pack with nothing to drop is in the
            // ledger (race 50706821464 lane 1: 4 rounds with the switch on and no line).
            if rules.full_spill {
                self.reserve.retry_at = tick + rules.retry_ticks;
                self.note(
                    tick,
                    "tool reserve: a full pack, nothing to drop".to_owned(),
                    format!(
                        "no main slot free; the least needed junk is {least:?}: none, or the \
                         round's own makings; again in {} ticks",
                        rules.retry_ticks
                    ),
                );
            }
            return chosen;
        }
        let table_cell = self.at_hand(w, data::BlockKind::CraftingTable, tick);
        if !crate::pickaxe_makeable(w, table_cell.is_some()) {
            if self.reserve.picking {
                self.reserve_end(rules.retry_ticks, "no makings left", tick);
            }
            return chosen;
        }
        if self.reserve.tasks >= rules.tasks {
            let why = format!("{} tasks begun this round", self.reserve.tasks);
            self.reserve_end(rules.retry_ticks, &why, tick);
            return self.carry_table(w, tick).unwrap_or(chosen);
        }
        if !self.reserve.picking {
            self.reserve.picking = true;
            self.note(
                tick,
                "tool reserve: no pickaxe, one made from the pack".to_owned(),
                format!(
                    "before a {} task; {} cobblestone, {} blackstone, {} sticks, {} tables held",
                    chosen.name(),
                    crate::craft::count(w, data::ItemKind::Cobblestone)
                        + crate::craft::count(w, data::ItemKind::CobbledDeepslate),
                    crate::craft::count(w, data::ItemKind::Blackstone),
                    crate::craft::count(w, data::ItemKind::Stick),
                    crate::craft::count(w, data::ItemKind::CraftingTable)
                ),
            );
        }
        let Some(table) = self.table.clone() else {
            return chosen;
        };
        let Some(goal) = table.until("stone-pickaxe") else {
            self.reserve_end(rules.retry_ticks, "no stone-pickaxe row", tick);
            return chosen;
        };
        let mut counts = crate::held(w);
        counts.insert(data::ItemKind::StonePickaxe, 0);
        let near_table = table_cell.is_some();
        let near = move |b: data::BlockKind| b == data::BlockKind::CraftingTable && near_table;
        let wear = crate::make::Wear::default();
        let (choice, _) = crate::make::make_traced(&table, &counts, &near, false, &wear, goal);
        let task = match choice {
            crate::make::Choice::Act(row) => match row.act {
                Some(crate::make::Act::Craft(r)) if !crate::make::fits_grid(r) => {
                    table_cell.map(|t| {
                        Task::Craft(crate::craft::Craft::at_table(r, t, tick).spilling(spill))
                    })
                }
                Some(crate::make::Act::Craft(r)) => Some(Task::Craft(
                    crate::craft::Craft::new(r, tick).spilling(spill),
                )),
                Some(crate::make::Act::Place(b)) => {
                    crate::place::Place::new(b, tick).map(Task::Place)
                }
                Some(_) | None => None,
            },
            crate::make::Choice::Done | crate::make::Choice::Stuck => None,
        };
        match task {
            Some(t) => {
                self.reserve.tasks += 1;
                self.note(
                    tick,
                    format!("tool reserve step {}", self.reserve.tasks),
                    match &t {
                        Task::Place(_) => "the table placed beside the feet".to_owned(),
                        _ => "a craft toward a stone pickaxe".to_owned(),
                    },
                );
                if let Some(k) = spill {
                    self.note(
                        tick,
                        "tool reserve: a full pack, a stack dropped for the craft".to_owned(),
                        format!(
                            "no main slot free; a stack of {k:?} goes if the result has no slot"
                        ),
                    );
                }
                t
            }
            None => {
                self.reserve_end(
                    rules.retry_ticks,
                    "the row's next step is no craft here",
                    tick,
                );
                self.carry_table(w, tick).unwrap_or(chosen)
            }
        }
    }

    fn reserve_end(&mut self, retry: u64, why: &str, tick: u64) {
        self.reserve.picking = false;
        self.reserve.tasks = 0;
        self.reserve.retry_at = tick + retry;
        self.note(
            tick,
            "tool reserve: no pickaxe made".to_owned(),
            format!("{why}; again in {retry} ticks"),
        );
    }
}

/// fx-ready (#270, #218): the uses the last pickaxe keeps in the Nether (`last_pickaxe_kept`):
/// above them a search tunnel is cut. Race 48371961254 (#270's case, f795481f on main) held
/// its one pickaxe back at 101 uses left, 6 of 8 lanes then walked 15,000 ticks in a 5-block
/// patch of basalt deltas, ~108 explore walks failing NoPath. A tunnel home of a few dozen
/// blocks of netherrack, or the cut out of a pocket, fits in these.
pub const LAST_PICK_KEEP: i32 = 24;

/// Pickaxes held of any kind (wooden on), each counted once.
pub fn pickaxes_any(w: &World) -> i32 {
    let picks = data::generated::tags::item_tag("pickaxes").unwrap_or(&[]);
    picks.iter().map(|k| crate::craft::count(w, *k)).sum()
}

/// The uses left on every pickaxe held.
pub fn pick_uses(w: &World) -> i32 {
    let picks = data::generated::tags::item_tag("pickaxes").unwrap_or(&[]);
    w.inventory
        .slots
        .iter()
        .filter(|(slot, (k, _))| **slot >= 1 && picks.contains(k))
        .filter_map(|(slot, _)| w.inventory.uses_left(*slot))
        .sum()
}

impl Plan {
    /// fx-stall (#342, lane 7 of race 48629294167): a digging task chosen in the overworld with
    /// only wooden pickaxes held, fewer than `weak_uses` uses on them, and a stone pickaxe
    /// makeable (table, three cobblestone, two sticks' worth of wood held or at hand): the
    /// reserve's round makes the stone pickaxe first, as with no pickaxe. The lane dug its own
    /// stairs down from y 19 to y -23 on a wooden pickaxe of 54 uses with a table, 18 sticks and
    /// cobblestone in the pack (a stone pickaxe made only at y -22, 131 uses against the 261 the
    /// climb needed), and ended dry on the way up. Noted once a round, counted in
    /// `reserve.weak_rounds`.
    pub(crate) fn weak_pick(
        &mut self,
        w: &World,
        chosen: &Task,
        rules: &ReserveRules,
        tick: u64,
    ) -> bool {
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        if !overworld || !digs(chosen) {
            return false;
        }
        let picks = data::generated::tags::item_tag("pickaxes").unwrap_or(&[]);
        let wooden = crate::craft::count(w, data::ItemKind::WoodenPickaxe);
        let weak = wooden >= 1
            && pickaxes_any(w) == wooden
            && pick_uses(w) < rules.weak_uses
            && !picks.is_empty();
        // A round that ended with none made waits out its retry, as the no-pickaxe round does.
        if !weak
            || (!self.reserve.picking && tick < self.reserve.retry_at)
            || !self.pickaxe_in_reach(w, tick)
        {
            return false;
        }
        if !self.reserve.picking {
            self.reserve.weak_rounds += 1;
            self.note(
                tick,
                "tool reserve: a worn wooden pickaxe, a stone one made first".to_owned(),
                format!(
                    "{} uses left on the wooden pickaxe (under {}), before a {} task; {} in the run",
                    pick_uses(w),
                    rules.weak_uses,
                    chosen.name(),
                    self.reserve.weak_rounds
                ),
            );
        }
        true
    }

    /// fx-ready (#218): in the Nether, the last pickaxe held (no spare), worn to `LAST_PICK_KEEP`
    /// uses or fewer, with no makings of another
    /// in reach is kept: a blind search tunnel (`explore_tunnel`) is not cut with it, and the
    /// search walks instead. Race 48222665856's rs-l00-b03 broke four stone pickaxes and its
    /// wooden one on search tunnels from 58,020 to 66,720 with no stick or plank held, reached
    /// the spawner by walks at 133,960, and had none to tunnel home with. Said once a spell,
    /// counted in `reserve.last_kept`.
    pub(crate) fn last_pickaxe_kept(&mut self, w: &World, tick: u64) -> bool {
        let keep = world::stage::in_nether(w)
            && pickaxes_any(w) == 1
            && pick_uses(w) <= LAST_PICK_KEEP
            && !self.pickaxe_in_reach(w, tick);
        if !keep {
            self.reserve.last_said = false;
            return false;
        }
        self.reserve.last_kept += 1;
        if !self.reserve.last_said {
            self.reserve.last_said = true;
            self.note(
                tick,
                "tool reserve: the last pickaxe kept".to_owned(),
                format!(
                    "{} uses left on the one pickaxe held, no spare and no makings of another \
                     ({} sticks' worth of wood): no search tunnel, a walk instead; {} in the run",
                    pick_uses(w),
                    crate::fortress_search::wood_sticks(w),
                    self.reserve.last_kept
                ),
            );
        }
        true
    }

    /// fx-ready (#167, ready-wood.md wall 9): the makings of a stone pickaxe the reserve's round
    /// can craft: a table at hand (`TABLE_AT_HAND`, as `reserve_gate` asks), held, or made from
    /// the wood held. A table only remembered within `TABLE_SEARCH` is not: race 48222665856's
    /// rs-l02-b03 had its climb out ended 41 times by a table 58 off it could not reach (the
    /// round found no makings, the craft there failed Unopened), and went back down, its last
    /// pickaxe broken at y -5. Said once a climb, counted in `reserve.far_tables`.
    pub(crate) fn pickaxe_in_reach(&mut self, w: &World, tick: u64) -> bool {
        let at_hand = self
            .at_hand(w, data::BlockKind::CraftingTable, tick)
            .is_some();
        let makeable = crate::pickaxe_makeable(w, at_hand);
        if !makeable && self.pickaxe_at_hand(w, tick) {
            self.reserve.far_tables += 1;
            if !self.reserve.far_said {
                self.reserve.far_said = true;
                let far = self.near_block(w, data::BlockKind::CraftingTable, tick);
                self.note(
                    tick,
                    "tool reserve: the table is out of reach".to_owned(),
                    format!(
                        "a table remembered at {far:?}, none within reach: the makings held are no \
                         pickaxe here; {} in the run",
                        self.reserve.far_tables
                    ),
                );
            }
        }
        makeable
    }

    /// fx-ready (#167, docs/problems/lean-gate.md wall 6): the race is on cast first's descent:
    /// the cast's kit whole and the second stocking skipped (`readied` with cast first on the lean
    /// route), in the overworld, no portal lit yet.
    pub fn cast_descent(&self, w: &World) -> bool {
        self.aim == crate::Aim::Race
            && self.readied
            && self.cast_first
            && w.lean_route()
            && self.portal.is_none()
            && w.dimension
                .as_ref()
                .is_some_and(|d| d.name == "minecraft:overworld")
    }

    /// The climb reserve (fx-ready, #167; docs/problems/ready-wood.md wall 3). In the overworld
    /// under rock with no pickaxe makeable, a digging task is held once the pickaxes' uses left
    /// are fewer than the climb up to `climb_to` costs (`climb_digs` a rise): the wood choice
    /// (`Plan::choose`: a log walked to, an explore, stairs up toward the sky or a log) is taken
    /// instead while a pickaxe still cuts it, until the feet are under the open sky or the
    /// makings of a pickaxe are held. Race 47924060462's rs-l00-b02 spent its 203 uses on coal
    /// tunnels at y 23, then cut "stairs up toward the log" to y 75 with its last wooden pickaxe
    /// gone at y 57; race 47819125662's 84 bots spent 20% of their rows digging with none.
    /// Every start and end is noted; `reserve.climbs` counts the starts.
    pub(crate) fn climb_reserve(
        &mut self,
        w: &World,
        chosen: &Task,
        rules: &ReserveRules,
        tick: u64,
    ) -> Option<Task> {
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let body = w.body?;
        let feet = crate::path::feet_cell(body.pos);
        let sky = world::stage::open_sky(w);
        let uses = pick_uses(w);
        if self.reserve.climbing {
            let makeable = self.pickaxe_in_reach(w, tick);
            if !overworld || sky || makeable {
                self.reserve.climbing = false;
                self.reserve.far_said = false;
                self.note(
                    tick,
                    "tool reserve: climb out ended".to_owned(),
                    format!(
                        "at {feet:?}: {}; {uses} uses left",
                        if sky {
                            "under the open sky"
                        } else if makeable {
                            "a pickaxe's makings held"
                        } else {
                            "out of the overworld"
                        }
                    ),
                );
                return None;
            }
        } else {
            let need = rules.climb_digs * (rules.climb_to - feet.1).max(0) + rules.climb_margin;
            if !overworld || sky || !digs(chosen) || uses >= need || self.pickaxe_in_reach(w, tick)
            {
                return None;
            }
            // fx-ready (#167, docs/problems/lean-gate.md wall 6): on cast first's descent the bot
            // is not coming back up: it casts where it finds lava and goes in. While the uses
            // held cover a cast's digs the climb for wood is not begun.
            if self.cast_descent(w) && uses >= rules.cast_digs {
                self.reserve.descent_climbs_kept += 1;
                if self
                    .reserve
                    .descent_climb_said
                    .is_none_or(|t| tick >= t + rules.retry_ticks)
                {
                    self.reserve.descent_climb_said = Some(tick);
                    self.note(
                        tick,
                        "cast first: no climb out for wood".to_owned(),
                        format!(
                            "{uses} pickaxe uses left at {feet:?}, {need} to climb to y {}, a cast's {}: \
                             the descent goes on; {} held so far",
                            rules.climb_to, rules.cast_digs, self.reserve.descent_climbs_kept
                        ),
                    );
                }
                return None;
            }
            // search-digs: the same on the stronghold search. Race 50708597840 (jungle): lane 1
            // held 180 uses at y 10 against 198 "to climb to y 64" and its search cut nothing
            // from (92, 10, -1639) for 5,000 ticks, then climbed to y 69; lane 0 at y -39 was
            // held back with 339 uses against 345.
            let searching =
                overworld && (self.stronghold.at_fix.is_some() || self.stronghold.room.is_some());
            if search_digs_on(searching, uses, rules.search_digs) {
                self.reserve.search_climbs_kept += 1;
                if self
                    .reserve
                    .descent_climb_said
                    .is_none_or(|t| tick >= t + rules.retry_ticks)
                {
                    self.reserve.descent_climb_said = Some(tick);
                    self.note(
                        tick,
                        "stronghold search: no climb out for wood".to_owned(),
                        format!(
                            "{uses} pickaxe uses left at {feet:?}, {need} to climb to y {}, the search's {}: \
                             the search goes on; {} held so far",
                            rules.climb_to, rules.search_digs, self.reserve.search_climbs_kept
                        ),
                    );
                }
                return None;
            }
            self.reserve.climbing = true;
            self.reserve.climbs += 1;
            self.note(
                tick,
                "tool reserve: climb out for wood".to_owned(),
                format!(
                    "{uses} pickaxe uses left at {feet:?}, {need} to climb to y {}; no pickaxe \
                     makeable; {} held back; {} in the run; wood {} sticks' worth ({} sticks, {} \
                     planks)",
                    rules.climb_to,
                    chosen.name(),
                    self.reserve.climbs,
                    crate::fortress_search::wood_sticks(w),
                    crate::craft::count(w, data::ItemKind::Stick),
                    crate::base::planks_held(w)
                ),
            );
        }
        if !digs(chosen) {
            return None;
        }
        let t = self.choose(w, body.pos, tick);
        // #188: a wood choice that waits (the night's bare wait sets no retry) was asked again
        // at every tick, the whole choice before it and the night's scans with it. Case
        // 188-table-dig idled so from 90,400 to its stop ("idle: nothing chosen ... climbing
        // true") and ran 14,599 ticks in 37 minutes of CI. The wait is `RETRY_TICKS` long, as
        // the wood choice's own waits are.
        let rising = matches!(chosen, Task::Stairs(s) if s.up);
        if climb_goes_on(rules.climb_not_wait, rising, matches!(t, Task::Idle)) {
            self.reserve.climbs_let += 1;
            if self
                .reserve
                .climb_let_said
                .is_none_or(|at| tick >= at + rules.retry_ticks)
            {
                self.reserve.climb_let_said = Some(tick);
                self.note(
                    tick,
                    "tool reserve: the stairs up go on".to_owned(),
                    format!(
                        "{uses} pickaxe uses left at {feet:?}, none makeable, and the wood choice \
                         only waits: the climb is not held for a wait; {} in the run",
                        self.reserve.climbs_let
                    ),
                );
            }
            return None;
        }
        if matches!(t, Task::Idle) && self.retry_at <= tick {
            self.retry_at = tick + crate::RETRY_TICKS;
        }
        Some(t)
    }
}
