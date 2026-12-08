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
}

impl Default for ReserveRules {
    fn default() -> Self {
        Self {
            tasks: 8,
            retry_ticks: 2400,
            climb_to: 64,
            climb_digs: 3,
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
    /// fx-ready (#167): the fewest pickaxe uses seen in the climb (a rise above it is a new
    /// pickaxe), whether this climb was held on under the open sky, and the climbs that were.
    pub climb_low: i32,
    pub climb_sky: bool,
    pub climb_sky_holds: u32,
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
        if crate::holds_pickaxe(w) {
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
        if tick < self.reserve.retry_at || (9i16..=44).all(|s| w.inventory.slots.contains_key(&s)) {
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
                    table_cell.map(|t| Task::Craft(crate::craft::Craft::at_table(r, t, tick)))
                }
                Some(crate::make::Act::Craft(r)) => {
                    Some(Task::Craft(crate::craft::Craft::new(r, tick)))
                }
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
    /// The climb reserve (fx-ready, #167; docs/problems/ready-wood.md wall 3). In the overworld
    /// under rock with no pickaxe makeable, a digging task is held once the pickaxes' uses left
    /// are fewer than the climb up to `climb_to` costs (`climb_digs` a rise): the wood choice
    /// (`Plan::choose`: a log walked to, an explore, stairs up toward the sky or a log) is taken
    /// instead while a pickaxe still cuts it, until the makings of a pickaxe are held, a pickaxe
    /// comes to hand, or the bot leaves the overworld; out under the open sky it is held on
    /// (noted once a climb), never ended there short of uses. Race 47924060462's rs-l00-b02 spent its 203 uses on coal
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
            let makeable = self.pickaxe_at_hand(w, tick);
            let found = uses > self.reserve.climb_low;
            self.reserve.climb_low = self.reserve.climb_low.min(uses);
            if !overworld || makeable || found {
                self.reserve.climbing = false;
                self.note(
                    tick,
                    "tool reserve: climb out ended".to_owned(),
                    format!(
                        "at {feet:?}: {}; {uses} uses left{}",
                        if makeable {
                            "a pickaxe's makings held"
                        } else if found {
                            "a pickaxe come to hand"
                        } else {
                            "out of the overworld"
                        },
                        if sky { ", under the open sky" } else { "" }
                    ),
                );
                return None;
            }
            // Out under the sky still short: the climb is held on, so the bot is not taken down
            // again by the next dig with the same few uses (race 47932816346's rs-l01-b02 left
            // the climb at y 64 with 71 uses and was at y 44 with 27 a thousand ticks later).
            if sky && !self.reserve.climb_sky && digs(chosen) {
                self.reserve.climb_sky = true;
                self.reserve.climb_sky_holds += 1;
                self.note(
                    tick,
                    "tool reserve: climb out held under the sky".to_owned(),
                    format!(
                        "at {feet:?}: {uses} uses left, no pickaxe makeable; {} held back until \
                         the makings are; {} in the run",
                        chosen.name(),
                        self.reserve.climb_sky_holds
                    ),
                );
            }
        } else {
            let need = rules.climb_digs * (rules.climb_to - feet.1).max(0);
            if !overworld || sky || !digs(chosen) || uses >= need || self.pickaxe_at_hand(w, tick) {
                return None;
            }
            self.reserve.climbing = true;
            self.reserve.climbs += 1;
            self.reserve.climb_low = uses;
            self.reserve.climb_sky = false;
            self.note(
                tick,
                "tool reserve: climb out for wood".to_owned(),
                format!(
                    "{uses} pickaxe uses left at {feet:?}, {need} to climb to y {}; no pickaxe \
                     makeable; {} held back; {} in the run",
                    rules.climb_to,
                    chosen.name(),
                    self.reserve.climbs
                ),
            );
        }
        if !digs(chosen) {
            return None;
        }
        Some(self.choose(w, body.pos, tick))
    }
}
