//! The portal step's gate (config/route.toml [switch] `portal_gate`, on since Dec 22; director
//! Dec 21). The bot walks into the Nether with 0 to 3 pieces of food and every leg after is a
//! survival test it is not equipped for. The gate is a table of rows (config/portal_gate.toml),
//! read in order: each names what the bot holds before it steps in, how many, and a clock past
//! which it goes on without the rest. The first row is food; the second is armour, made on its
//! own step where the kit's iron is. A pure step decides; the planner notes each start, each row met and each clock
//! running out.

use serde::Deserialize;

/// The rules, compiled in (an edit needs a rebuild).
pub const PORTAL_GATE_TOML: &str = include_str!("../../../config/portal_gate.toml");

/// The rows the gate knows (a closed set; config/portal_gate.toml `id`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowId {
    /// Cooked food pieces held.
    Food,
    /// Iron armour pieces worn.
    Armour,
}

impl RowId {
    /// The row's name in the table and in ledger notes.
    pub fn name(self) -> &'static str {
        match self {
            RowId::Food => "food",
            RowId::Armour => "armour",
        }
    }
}

/// One row of config/portal_gate.toml: each number with its source there.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Row {
    /// Which row.
    pub id: RowId,
    /// How many the bot holds before the row is met.
    pub want: u32,
    /// Ticks the row may run from the first tick it is chosen.
    pub clock_ticks: u64,
    /// false: a table entry the step skips.
    pub read: bool,
    /// Blocks from the feet within which the row's things are gone after on every overworld
    /// step before the gate (for food: the hunt's radius); 0 when the row has none.
    #[serde(default)]
    pub reach: u32,
    /// Ticks past the clock the row may still cook what it holds raw; 0 when it cooks nothing.
    #[serde(default)]
    pub cook_ticks: u64,
    /// The row mines all its ore before it smelts any: one batch over the furnaces at hand, not
    /// one walk to a furnace a piece. false for a row with no ore.
    #[serde(default)]
    pub ore_first: bool,
    /// Ticks of the clock kept for that smelt and the crafts: with no more left the ore held is
    /// smelted as it is.
    #[serde(default)]
    pub smelt_reserve_ticks: u64,
    /// The lowest feet height at which the row waits a night out under cover (under the open
    /// sky it waits at any height); none: only under the open sky.
    #[serde(default)]
    pub night_min_y: Option<i32>,
    /// The row's stairs cut with another pickaxe while one held gets the block's drops: the iron
    /// pickaxe is kept for what needs it (`dig_spare`). false for a row that digs nothing.
    #[serde(default)]
    pub stone_digs: bool,
    /// The row makes first the pieces the iron held buys (`afford_order`), and at its clock
    /// goes on while a piece is bought by the ingots held (`past_clock`).
    #[serde(default)]
    pub afford_first: bool,
    /// Ticks past the clock the row may still craft from the ingots held.
    #[serde(default)]
    pub craft_grace_ticks: u64,
    /// What the row provides, in order, in place of its goal row's own list (`row_provides`);
    /// empty: the goal row's.
    #[serde(default)]
    pub provides: Vec<(String, i32)>,
}

/// config/portal_gate.toml: the rows in the order they are read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct GateRules {
    /// The rows, first first.
    #[serde(rename = "row")]
    pub rows: Vec<Row>,
}

impl GateRules {
    /// Parses config/portal_gate.toml's text.
    pub fn parse(text: &str) -> Result<Self, String> {
        toml::from_str::<Self>(text).map_err(|e| e.to_string())
    }

    /// The compiled-in rules; a file that does not parse is no rows (the gate never holds the
    /// bot), and the unit test below holds that it parses.
    pub fn compiled() -> Self {
        Self::parse(PORTAL_GATE_TOML).unwrap_or_default()
    }

    /// How many a read row wants; 0 for a row not in the table or not read.
    pub fn want(&self, id: RowId) -> u32 {
        self.rows
            .iter()
            .find(|r| r.read && r.id == id)
            .map_or(0, |r| r.want)
    }

    /// Whether a row whose clock ran out still cooks: raw pieces held and its cook allowance
    /// (`cook_ticks` past the clock) not spent. `spent` is the ticks since the row began.
    pub fn cooks_past_clock(&self, id: RowId, raw: u32, spent: u64) -> bool {
        self.rows
            .iter()
            .find(|r| r.read && r.id == id)
            .is_some_and(|r| raw > 0 && spent < r.clock_ticks + r.cook_ticks)
    }

    /// A read row's reach in blocks; 0 for a row not in the table or not read.
    pub fn reach(&self, id: RowId) -> u32 {
        self.rows
            .iter()
            .find(|r| r.read && r.id == id)
            .map_or(0, |r| r.reach)
    }
}

/// What the step reads of one row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowState {
    /// How many of the row's things the bot holds (worn, for armour).
    pub held: u32,
    /// The first tick the row was chosen, kept once set: a row whose clock ran out stays over.
    pub since: Option<u64>,
}

/// What the plan keeps of the gate between ticks (recorded with the plan).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
pub struct GateState {
    /// The first tick the food row was chosen.
    #[serde(default)]
    pub food_since: Option<u64>,
    /// The first tick the armour row was chosen.
    #[serde(default)]
    pub armour_since: Option<u64>,
    /// The gate's end (met, or a clock out) was noted: it holds the bot no more.
    #[serde(default)]
    pub ended: bool,
    /// The tick the food row began waiting a night out; its clock does not run while it waits.
    #[serde(default)]
    pub paused_at: Option<u64>,
    /// The food row has waited a night: it waits one, and a second dusk ends it.
    #[serde(default)]
    pub night_waited: bool,
    /// "cooks past the clock" was noted (once).
    #[serde(default)]
    pub cook_noted: bool,
    /// The armour row's end (met, its clock out, or the portal step begun) was noted.
    #[serde(default)]
    pub armour_ended: bool,
    /// "portal gate: armour ore first" was noted: the row held its raw iron back at least once.
    #[serde(default)]
    pub ore_noted: bool,
    /// The end of that (the ore whole, or the clock's reserve reached) was noted.
    #[serde(default)]
    pub ore_end_noted: bool,
    /// "portal gate: the cook kept from a hunt" was noted (once).
    #[serde(default)]
    pub cook_kept_noted: bool,
    /// "portal gate: armour stone by other pickaxes" was noted (once).
    #[serde(default)]
    pub spare_noted: bool,
    /// "portal gate: armour by what the iron buys" was noted (once).
    #[serde(default)]
    pub afford_noted: bool,
    /// "portal gate: armour past the clock" was noted (once).
    #[serde(default)]
    pub grace_noted: bool,
    /// "portal gate: armour by the gate's list" was noted (once).
    #[serde(default)]
    pub list_noted: bool,
}

impl GateState {
    /// The food row's first tick as the step reads it at `tick`: later by the night waited so
    /// far, so the clock stands still through the wait.
    pub fn food_since_at(&self, tick: u64) -> Option<u64> {
        match (self.food_since, self.paused_at) {
            (Some(s), Some(p)) => Some(s + tick.saturating_sub(p)),
            (s, _) => s,
        }
    }

    /// The night's wait begins (once: a wait running is left as it is).
    pub fn pause(&mut self, tick: u64) {
        if self.paused_at.is_none() {
            self.paused_at = Some(tick);
            self.night_waited = true;
        }
    }

    /// Day came: the wait's ticks are taken off the clock for good.
    pub fn resume(&mut self, tick: u64) {
        self.food_since = self.food_since_at(tick);
        self.paused_at = None;
    }
}

/// What the step reads of the plan and the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateView {
    /// The switch (config/route.toml `portal_gate`).
    pub on: bool,
    /// In the overworld.
    pub overworld: bool,
    /// The portal step begins: the cast's kit is whole and the descent to the cast has not
    /// begun. 35 of the 38 Nether entrants of sprint 50796535952 stood at y 60 or higher then
    /// (lead JOURNAL Dec 21 12:50 PM); at the lit portal they are under rock, where no animal
    /// lives.
    pub at_portal: bool,
    /// The food row.
    pub food: RowState,
    /// The armour row.
    pub armour: RowState,
}

impl GateView {
    /// The state of a row.
    pub fn row(&self, id: RowId) -> RowState {
        match id {
            RowId::Food => self.food,
            RowId::Armour => self.armour,
        }
    }
}

/// The step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateStep {
    /// The gate does not hold the bot: the switch off, not the portal step, or every read row
    /// met.
    Off,
    /// This row runs: the first read row not met whose clock has not run out.
    Make(RowId),
    /// No row runs and this row's clock ran out (the first such): the bot goes in without the
    /// rest.
    Over(RowId),
}

/// The armour row's goal row in config/goals.toml.
pub const ARMOUR_ROW: &str = "gate-armour";

/// The pieces the armour row counts, worn or held (config/goals.toml `gate-armour` provides,
/// after its iron pickaxe, which the row's want does not count).
pub const ARMOUR_PIECES: [data::ItemKind; 4] = [
    data::ItemKind::IronHelmet,
    data::ItemKind::IronChestplate,
    data::ItemKind::IronLeggings,
    data::ItemKind::IronBoots,
];

/// Pieces of `ARMOUR_PIECES` worn or held (window 0's armour slots count as held).
pub fn armour_held(w: &world::World) -> u32 {
    let n = ARMOUR_PIECES
        .iter()
        .filter(|k| crate::craft::count(w, **k) > 0)
        .count();
    u32::try_from(n).unwrap_or(0)
}

/// Whether a hunt may cut the task running, as the gate reads it: never a cook of food while the
/// gate's food row runs. `smelting` is the result of the smelt running, if one is. Pair race
/// 50962490503's rs-l03-b00 held 32 raw porkchops at food 14: each cook was cut within 20 ticks
/// by a hunt ("nothing edible held"), 14 hunts in the row, and the row ended on its clock and
/// its cook allowance with 0 cooked and 32 raw.
pub fn hunt_cuts_cook(gate_runs: bool, smelting: Option<data::ItemKind>) -> bool {
    !(gate_runs && smelting.is_some_and(|k| crate::shield::COOKED.contains(&k)))
}

/// Whether a row waits a night out where the bot stands: under the open sky, or under cover no
/// lower than the row's `night_min_y` (a tree, an overhang, a shallow cut at the surface). Deep
/// under rock no night is waited: the day brings no animal there.
pub fn waits_night(rules: &GateRules, id: RowId, sky: bool, feet_y: i32) -> bool {
    sky || rules
        .rows
        .iter()
        .find(|r| r.read && r.id == id)
        .and_then(|r| r.night_min_y)
        .is_some_and(|y| feet_y >= y)
}

/// Ingots each of `ARMOUR_PIECES` takes, in its order (the crafting recipes: helmet 5,
/// chestplate 8, leggings 7, boots 4).
pub const ARMOUR_INGOTS: [i32; 4] = [5, 8, 7, 4];

/// Ingots the pieces neither worn nor held take, and three more with no iron pickaxe held (the
/// goal row makes one again first).
pub fn ingots_short(w: &world::World) -> i32 {
    let pieces: i32 = ARMOUR_PIECES
        .iter()
        .zip(ARMOUR_INGOTS)
        .filter(|(k, _)| crate::craft::count(w, **k) == 0)
        .map(|(_, n)| n)
        .sum();
    let pickaxe = if crate::craft::count(w, data::ItemKind::IronPickaxe) == 0 {
        crate::IRON_PICKAXE_INGOTS
    } else {
        0
    };
    pieces + pickaxe
}

fn armour_rule(rules: &GateRules) -> Option<&Row> {
    rules.rows.iter().find(|r| r.read && r.id == RowId::Armour)
}

/// The tool the stairs keep out of their cuts while the armour row runs: the iron pickaxe, with
/// the row's `stone_digs` on. Side firing run 50987050237: the row's search for ore is 35 to 44
/// stairs tasks a bot (5,980 to 7,440 ticks), cut with the iron pickaxe (the fastest held), which
/// broke 1, 2, 1 and 2 times in the four rows; each one made again took 3 of the 5 to 14 ingots
/// the row had.
pub fn dig_spare(rules: &GateRules, row_runs: bool) -> Option<data::ItemKind> {
    (row_runs && armour_rule(rules).is_some_and(|r| r.stone_digs))
        .then_some(data::ItemKind::IronPickaxe)
}

/// The armour row's provides as the gate's table lists them (config/portal_gate.toml armour
/// `provides`), in place of the goal row's own; `None` with the list empty, the row not read, or
/// a name in it that is no item.
pub fn row_provides(rules: &GateRules) -> Option<Vec<(crate::make::Need, i32)>> {
    let list = &armour_rule(rules)?.provides;
    if list.is_empty() {
        return None;
    }
    list.iter()
        .map(|(key, n)| crate::make::Need::parse(key).map(|need| (need, *n)))
        .collect()
}

/// The ingots a thing the armour row provides takes: a piece's recipe, the iron pickaxe's
/// three, 0 for anything else.
pub fn piece_ingots(k: data::ItemKind) -> i32 {
    if k == data::ItemKind::IronPickaxe {
        return crate::IRON_PICKAXE_INGOTS;
    }
    ARMOUR_PIECES
        .iter()
        .zip(ARMOUR_INGOTS)
        .find(|(p, _)| **p == k)
        .map_or(0, |(_, n)| n)
}

/// Whether `ingots` buy a piece of armour neither worn nor held in `counts`.
pub fn buys_piece(counts: &crate::make::Counts, ingots: i32) -> bool {
    ARMOUR_PIECES
        .iter()
        .zip(ARMOUR_INGOTS)
        .any(|(k, n)| counts.get(k).copied().unwrap_or(0) == 0 && n <= ingots)
}

/// The armour row's provides with those the iron held buys first, each in the table's order;
/// `None` with the rule off or the order unchanged. `iron` is the ingots held and the raw iron
/// the planner may smelt. A provide already held goes with the rest (the planner skips it). Side
/// firing run 50987050237: rs-l00-b00 held 4 ingots at its clock, a pair of boots, and made
/// nothing, the chestplate (8) being first.
pub fn afford_order(
    rules: &GateRules,
    provides: &[(crate::make::Need, i32)],
    counts: &crate::make::Counts,
    iron: i32,
) -> Option<Vec<(crate::make::Need, i32)>> {
    if !armour_rule(rules).is_some_and(|r| r.afford_first) {
        return None;
    }
    let mut left = iron;
    let mut first = Vec::new();
    let mut rest = Vec::new();
    for (need, n) in provides {
        let held: i32 = need
            .items
            .iter()
            .map(|k| counts.get(k).copied().unwrap_or(0))
            .sum();
        let cost = need.items.first().map_or(0, |k| piece_ingots(*k));
        if held >= *n {
            rest.push((need.clone(), *n));
        } else if cost <= left {
            left -= cost;
            first.push((need.clone(), *n));
        } else {
            rest.push((need.clone(), *n));
        }
    }
    first.extend(rest);
    (first.as_slice() != provides).then_some(first)
}

/// Whether the armour row goes on past its clock: the rule on, a piece bought by the ingots
/// held, and the grace not spent. Side firing run 50987050237: rs-l03-b00's one smelt ended 80
/// ticks past the clock with 11 ingots, and the row ended with no piece made.
pub fn past_clock(rules: &GateRules, buys: bool, spent: u64) -> bool {
    armour_rule(rules).is_some_and(|r| {
        r.afford_first && buys && spent < r.clock_ticks.saturating_add(r.craft_grace_ticks)
    })
}

/// What the armour row does with the raw iron it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ore {
    /// The needs planner's own order: the rule off, or no raw iron held.
    Planner,
    /// Mine on: the raw iron held is kept from the planner, so its next step is more ore.
    MineOn,
    /// The ore and ingots held cover every piece still short: smelt it all in one batch.
    Whole,
    /// The clock has only its smelt reserve left: smelt what is held.
    ClockShort,
}

/// The armour row's ore step (config/portal_gate.toml `ore_first`). The needs planner makes
/// one piece at a time, so it walked to a furnace and stood there once a piece: 2,840 to 5,420
/// ticks of smelt tasks in the row's 12,000 in race 50944623920, in batches of 4 to 10 that the
/// fan (plan::fan) is too short of fuel or too small to split. `short` is the ingots the missing
/// pieces take, `spent` the ticks since the row began.
pub fn ore_step(rules: &GateRules, short: i32, ingots: i32, raw: i32, spent: u64) -> Ore {
    let Some(row) = rules
        .rows
        .iter()
        .find(|r| r.read && r.id == RowId::Armour && r.ore_first)
    else {
        return Ore::Planner;
    };
    if raw <= 0 {
        return Ore::Planner;
    }
    if ingots.saturating_add(raw) >= short {
        return Ore::Whole;
    }
    if spent.saturating_add(row.smelt_reserve_ticks) >= row.clock_ticks {
        return Ore::ClockShort;
    }
    Ore::MineOn
}

/// One row's own step, for a row made away from the portal step: the armour is made where the
/// kit's iron is mined, with the furnace already burning (director Dec 21 6:10 PM), long before
/// the food row's place under the open sky. `on` is the row's place and time as the planner
/// reads them. Off for a row not read, not on, or met; else as `step` reads one row.
pub fn row_step(on: bool, id: RowId, s: RowState, tick: u64, rules: &GateRules) -> GateStep {
    let Some(row) = rules.rows.iter().find(|r| r.read && r.id == id) else {
        return GateStep::Off;
    };
    if !on || s.held >= row.want {
        return GateStep::Off;
    }
    match s.since {
        Some(t) if tick.saturating_sub(t) >= row.clock_ticks => GateStep::Over(id),
        Some(_) | None => GateStep::Make(id),
    }
}

/// The pure step: the rows in order, time as the tick.
pub fn step(v: &GateView, tick: u64, rules: &GateRules) -> GateStep {
    if !v.on || !v.overworld || !v.at_portal {
        return GateStep::Off;
    }
    let mut over = None;
    for row in rules.rows.iter().filter(|r| r.read) {
        let s = v.row(row.id);
        if s.held >= row.want {
            continue;
        }
        match s.since {
            Some(t) if tick.saturating_sub(t) >= row.clock_ticks => {
                over = over.or(Some(row.id));
            }
            Some(_) | None => return GateStep::Make(row.id),
        }
    }
    match over {
        Some(id) => GateStep::Over(id),
        None => GateStep::Off,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules() -> GateRules {
        GateRules {
            rows: vec![
                Row {
                    id: RowId::Food,
                    want: 32,
                    clock_ticks: 100,
                    read: true,
                    reach: 48,
                    cook_ticks: 30,
                    ore_first: false,
                    smelt_reserve_ticks: 0,
                    night_min_y: Some(55),
                    stone_digs: false,
                    afford_first: false,
                    craft_grace_ticks: 0,
                    provides: Vec::new(),
                },
                Row {
                    id: RowId::Armour,
                    want: 4,
                    clock_ticks: 50,
                    read: true,
                    reach: 0,
                    cook_ticks: 0,
                    ore_first: true,
                    smelt_reserve_ticks: 20,
                    night_min_y: None,
                    stone_digs: true,
                    afford_first: true,
                    craft_grace_ticks: 10,
                    provides: vec![
                        ("item:furnace".to_owned(), 2),
                        ("item:iron_chestplate".to_owned(), 1),
                        ("item:iron_pickaxe".to_owned(), 1),
                    ],
                },
            ],
        }
    }

    fn view() -> GateView {
        GateView {
            on: true,
            overworld: true,
            at_portal: true,
            food: RowState::default(),
            armour: RowState::default(),
        }
    }

    /// The armour row's own step: off until its place and time, made until four pieces or its
    /// clock, and off for good for a row the table does not read.
    #[test]
    fn the_armour_row_runs_on_its_own_from_its_place_until_met_or_its_clock() {
        let r = rules();
        let none = RowState::default();
        assert_eq!(row_step(false, RowId::Armour, none, 5, &r), GateStep::Off);
        assert_eq!(
            row_step(true, RowId::Armour, none, 5, &r),
            GateStep::Make(RowId::Armour)
        );
        let begun = RowState {
            held: 3,
            since: Some(5),
        };
        assert_eq!(
            row_step(true, RowId::Armour, begun, 54, &r),
            GateStep::Make(RowId::Armour)
        );
        assert_eq!(
            row_step(true, RowId::Armour, begun, 55, &r),
            GateStep::Over(RowId::Armour)
        );
        let met = RowState {
            held: 4,
            since: Some(5),
        };
        assert_eq!(row_step(true, RowId::Armour, met, 500, &r), GateStep::Off);
        let mut unread = rules();
        unread.rows[1].read = false;
        assert_eq!(
            row_step(true, RowId::Armour, none, 5, &unread),
            GateStep::Off
        );
    }

    /// A hunt does not cut a cook of food while the gate runs; any other smelt, and any cook
    /// with the gate off or ended, it may.
    #[test]
    fn a_hunt_does_not_cut_the_gates_cook() {
        use data::ItemKind::{CookedPorkchop, IronIngot};
        assert!(!hunt_cuts_cook(true, Some(CookedPorkchop)));
        assert!(hunt_cuts_cook(true, Some(IronIngot)));
        assert!(hunt_cuts_cook(true, None));
        assert!(hunt_cuts_cook(false, Some(CookedPorkchop)));
    }

    /// A night is waited under the open sky at any height, and under cover from the row's
    /// height up; a row with no height waits only under the sky.
    #[test]
    fn a_night_is_waited_under_the_sky_or_under_cover_near_the_surface() {
        let r = rules(); // food: night_min_y 55; armour: none
        assert!(waits_night(&r, RowId::Food, true, 10));
        assert!(waits_night(&r, RowId::Food, false, 58));
        assert!(waits_night(&r, RowId::Food, false, 55));
        assert!(!waits_night(&r, RowId::Food, false, 54));
        assert!(!waits_night(&r, RowId::Food, false, 34));
        assert!(!waits_night(&r, RowId::Armour, false, 70));
        assert!(waits_night(&r, RowId::Armour, true, 70));
        let file = GateRules::compiled();
        assert!(waits_night(&file, RowId::Food, false, 58));
        assert!(!waits_night(&file, RowId::Food, false, 34));
    }

    /// Ore first: the raw iron is held back until it and the ingots cover the missing pieces or
    /// the clock has only its reserve left; a row without the rule is the planner's.
    #[test]
    fn the_armour_row_mines_all_its_ore_before_it_smelts() {
        let r = rules(); // armour: clock 50, reserve 20
        assert_eq!(ore_step(&r, 24, 0, 0, 5), Ore::Planner, "no raw iron held");
        assert_eq!(ore_step(&r, 24, 3, 9, 5), Ore::MineOn);
        assert_eq!(ore_step(&r, 24, 3, 20, 5), Ore::MineOn);
        assert_eq!(ore_step(&r, 24, 3, 21, 5), Ore::Whole);
        assert_eq!(ore_step(&r, 4, 0, 9, 5), Ore::Whole, "the boots alone");
        assert_eq!(ore_step(&r, 24, 3, 9, 29), Ore::MineOn);
        assert_eq!(ore_step(&r, 24, 3, 9, 30), Ore::ClockShort);
        let mut off = rules();
        off.rows[1].ore_first = false;
        assert_eq!(ore_step(&off, 24, 3, 9, 5), Ore::Planner);
        let mut unread = rules();
        unread.rows[1].read = false;
        assert_eq!(ore_step(&unread, 24, 3, 9, 5), Ore::Planner);
        // The pieces' ingots are the recipes' and sum to the goal row's want.
        assert_eq!(ARMOUR_INGOTS.iter().sum::<i32>(), 24);
        let mut w = world::World::new();
        assert_eq!(ingots_short(&w), 27, "the pieces and a pickaxe made again");
        w.inventory
            .slots
            .insert(36, (data::ItemKind::IronPickaxe, 1));
        assert_eq!(ingots_short(&w), 24);
        w.inventory.slots.insert(5, (data::ItemKind::IronHelmet, 1));
        w.inventory.slots.insert(20, (data::ItemKind::IronBoots, 1));
        assert_eq!(ingots_short(&w), 15);
        // The file: the rule ships off, with a reserve inside the clock.
        let file = GateRules::compiled();
        let armour = file.rows.iter().find(|x| x.id == RowId::Armour).unwrap();
        assert!(!armour.ore_first, "ore_first ships off");
        assert!(armour.smelt_reserve_ticks > 0 && armour.smelt_reserve_ticks < armour.clock_ticks);
    }

    /// The row's stairs keep the iron pickaxe out of their cuts while another pickaxe held
    /// gets the block's drops; with only the iron one held the dig's own choice stands.
    #[test]
    fn the_armour_rows_stone_is_cut_with_another_pickaxe() {
        use data::{BlockKind, ItemKind};
        let r = rules();
        assert_eq!(dig_spare(&r, true), Some(ItemKind::IronPickaxe));
        assert_eq!(dig_spare(&r, false), None, "the row not running");
        let mut off = rules();
        off.rows[1].stone_digs = false;
        assert_eq!(dig_spare(&off, true), None);
        let mut unread = rules();
        unread.rows[1].read = false;
        assert_eq!(dig_spare(&unread, true), None);
        let both = [ItemKind::IronPickaxe, ItemKind::StonePickaxe];
        let spare = ItemKind::IronPickaxe;
        assert_eq!(
            crate::dig::sparing_tool(BlockKind::Stone, both, spare),
            Some(ItemKind::StonePickaxe)
        );
        assert_eq!(
            crate::dig::sparing_tool(BlockKind::IronOre, both, spare),
            Some(ItemKind::StonePickaxe),
            "iron ore needs only stone"
        );
        assert_eq!(
            crate::dig::sparing_tool(BlockKind::Stone, [ItemKind::IronPickaxe], spare),
            None
        );
        assert_eq!(
            crate::dig::sparing_tool(
                BlockKind::Obsidian,
                [ItemKind::IronPickaxe, ItemKind::StonePickaxe],
                spare
            ),
            None,
            "a stone pickaxe gets no drop from obsidian"
        );
        assert!(!GateRules::compiled().rows.iter().any(|x| x.stone_digs));
    }

    /// The pieces the iron held buys come first, in the table's order; at the clock the row
    /// goes on only while the ingots held buy a piece, and only for its grace.
    #[test]
    fn the_armour_row_makes_what_its_iron_buys() {
        use data::ItemKind;
        let r = rules(); // armour: clock 50, grace 10
        let provides: Vec<(crate::make::Need, i32)> = [
            "item:iron_chestplate",
            "item:iron_leggings",
            "item:iron_boots",
            "item:iron_helmet",
            "item:iron_pickaxe",
        ]
        .iter()
        .map(|s| (crate::make::Need::parse(s).unwrap(), 1))
        .collect();
        let keys = |v: Option<Vec<(crate::make::Need, i32)>>| {
            v.map(|v| v.iter().map(|(n, _)| n.key.clone()).collect::<Vec<_>>())
        };
        let mut counts = crate::make::Counts::new();
        counts.insert(ItemKind::IronPickaxe, 1);
        // 4 ingots: the boots, before the chestplate they do not buy.
        assert_eq!(
            keys(afford_order(&r, &provides, &counts, 4)),
            Some(
                [
                    "item:iron_boots",
                    "item:iron_chestplate",
                    "item:iron_leggings",
                    "item:iron_helmet",
                    "item:iron_pickaxe"
                ]
                .map(str::to_owned)
                .to_vec()
            )
        );
        // 14 ingots: the chestplate, then the boots (leggings take 7 of the 6 left).
        assert_eq!(
            keys(afford_order(&r, &provides, &counts, 14))
                .map(|k| k.into_iter().take(2).collect::<Vec<_>>()),
            Some(
                ["item:iron_chestplate", "item:iron_boots"]
                    .map(str::to_owned)
                    .to_vec()
            )
        );
        // Nothing bought, or all of it: the table's order.
        assert_eq!(afford_order(&r, &provides, &counts, 3), None);
        assert_eq!(afford_order(&r, &provides, &counts, 24), None);
        let mut off = rules();
        off.rows[1].afford_first = false;
        assert_eq!(afford_order(&off, &provides, &counts, 4), None);
        assert_eq!(piece_ingots(ItemKind::IronChestplate), 8);
        assert_eq!(piece_ingots(ItemKind::IronPickaxe), 3);
        assert_eq!(piece_ingots(ItemKind::Cobblestone), 0);
        assert!(!buys_piece(&counts, 3));
        assert!(buys_piece(&counts, 4));
        counts.insert(ItemKind::IronBoots, 1);
        assert!(!buys_piece(&counts, 4), "the boots are held");
        assert!(buys_piece(&counts, 5));
        assert!(past_clock(&r, true, 50));
        assert!(past_clock(&r, true, 59));
        assert!(!past_clock(&r, true, 60), "the grace is spent");
        assert!(!past_clock(&r, false, 50), "no piece bought");
        assert!(!past_clock(&off, true, 50));
        assert!(!GateRules::compiled().rows.iter().any(|x| x.afford_first));
    }

    /// The gate's own list of provides replaces the goal row's, in its order; empty, unread or
    /// with a name that is no item, the goal row's stands. The file ships it empty.
    #[test]
    fn the_armour_rows_provides_come_from_the_gates_list() {
        let r = rules();
        let keys: Vec<(String, i32)> = row_provides(&r)
            .unwrap()
            .into_iter()
            .map(|(need, n)| (need.key, n))
            .collect();
        assert_eq!(
            keys,
            [
                ("item:furnace".to_owned(), 2),
                ("item:iron_chestplate".to_owned(), 1),
                ("item:iron_pickaxe".to_owned(), 1)
            ]
        );
        let mut empty = rules();
        empty.rows[1].provides.clear();
        assert_eq!(row_provides(&empty), None);
        let mut unread = rules();
        unread.rows[1].read = false;
        assert_eq!(row_provides(&unread), None);
        let mut bad = rules();
        bad.rows[1]
            .provides
            .push(("item:no_such_thing".to_owned(), 1));
        assert_eq!(row_provides(&bad), None);
        assert_eq!(row_provides(&GateRules::compiled()), None, "ships empty");
        assert_eq!(
            piece_ingots(data::ItemKind::Furnace),
            0,
            "no iron: never held back"
        );
    }

    /// Worn or held pieces count, each kind once; the goal row provides the same four (the
    /// order raced and merged).
    #[test]
    fn armour_pieces_worn_or_held_count_and_the_goal_row_provides_them() {
        let mut w = world::World::new();
        assert_eq!(armour_held(&w), 0);
        w.inventory.slots.insert(5, (data::ItemKind::IronHelmet, 1));
        w.inventory.slots.insert(20, (data::ItemKind::IronBoots, 1));
        w.inventory.slots.insert(21, (data::ItemKind::IronBoots, 1));
        assert_eq!(armour_held(&w), 2);
        let t: toml::Value = toml::from_str(include_str!("../../../config/goals.toml")).unwrap();
        let row = t["goal"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"].as_str() == Some(ARMOUR_ROW))
            .unwrap();
        assert_eq!(row["until"].as_str(), Some(ARMOUR_ROW));
        let provides: Vec<&str> = row["provides"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p[0].as_str().unwrap())
            .collect();
        assert_eq!(
            provides,
            [
                "item:iron_helmet",
                "item:iron_chestplate",
                "item:iron_leggings",
                "item:iron_boots"
            ]
        );
    }

    #[test]
    fn the_compiled_rules_parse_food_first_and_armour_read() {
        let r = GateRules::parse(PORTAL_GATE_TOML).unwrap();
        assert_eq!(r, GateRules::compiled());
        let ids: Vec<(RowId, bool)> = r.rows.iter().map(|x| (x.id, x.read)).collect();
        assert_eq!(ids, [(RowId::Food, true), (RowId::Armour, true)]);
        assert_eq!(r.rows[0].want, 32);
        assert_eq!(r.want(RowId::Food), 32);
        assert_eq!(r.want(RowId::Armour), 4, "the four iron pieces");
        assert!(
            r.reach(RowId::Food) > 24,
            "farther than goals.toml hunt_radius"
        );
        assert_eq!(r.reach(RowId::Armour), 0);
        assert!(r.rows.iter().all(|x| x.clock_ticks > 0 && x.want > 0));
        // With the file's rows a fed bot is through the portal step, whatever it wears: the
        // armour is made on its own step (`row_step`), and here its row is fed as met.
        let fed = GateView {
            food: RowState {
                held: 32,
                since: Some(0),
            },
            armour: RowState {
                held: u32::MAX,
                since: None,
            },
            ..view()
        };
        assert_eq!(step(&fed, 10, &r), GateStep::Off);
        assert_eq!(step(&view(), 10, &r), GateStep::Make(RowId::Food));
    }

    #[test]
    fn the_switch_is_on_by_default_and_the_files_agree() {
        let t: toml::Value = toml::from_str(world::stage::ROUTE_TOML).unwrap();
        let on = t["switch"]["portal_gate"].as_bool().unwrap();
        assert_eq!(on, world::stage::ROUTE_PORTAL_GATE);
        assert!(on, "portal_gate ships on since the pair of Dec 21 and 22");
    }

    #[test]
    fn a_row_runs_until_met_or_its_clock() {
        let r = rules();
        assert_eq!(step(&view(), 5, &r), GateStep::Make(RowId::Food));
        let at = |held, tick| {
            let v = GateView {
                food: RowState {
                    held,
                    since: Some(5),
                },
                armour: RowState {
                    held: 4,
                    since: None,
                },
                ..view()
            };
            step(&v, tick, &r)
        };
        assert_eq!(at(31, 104), GateStep::Make(RowId::Food));
        assert_eq!(at(31, 105), GateStep::Over(RowId::Food));
        assert_eq!(at(32, 50), GateStep::Off);
        // Met after its clock is met, not over.
        assert_eq!(at(40, 500), GateStep::Off);
    }

    #[test]
    fn rows_run_in_order_and_a_row_over_does_not_hold_the_next() {
        let r = rules();
        // Food met: armour's turn.
        let fed = GateView {
            food: RowState {
                held: 32,
                since: Some(5),
            },
            ..view()
        };
        assert_eq!(step(&fed, 60, &r), GateStep::Make(RowId::Armour));
        // Food's clock ran out: armour still runs, and when it ends the step names food.
        let short = GateView {
            food: RowState {
                held: 3,
                since: Some(5),
            },
            armour: RowState {
                held: 1,
                since: Some(200),
            },
            ..view()
        };
        assert_eq!(step(&short, 249, &r), GateStep::Make(RowId::Armour));
        assert_eq!(step(&short, 250, &r), GateStep::Over(RowId::Food));
        let worn = GateView {
            armour: RowState {
                held: 4,
                since: Some(200),
            },
            ..short
        };
        assert_eq!(step(&worn, 220, &r), GateStep::Over(RowId::Food));
    }

    #[test]
    fn a_night_waited_does_not_run_the_food_rows_clock() {
        let r = rules();
        let mut s = GateState {
            food_since: Some(10),
            ..GateState::default()
        };
        let at = |s: &GateState, tick| {
            let v = GateView {
                food: RowState {
                    held: 3,
                    since: s.food_since_at(tick),
                },
                armour: RowState {
                    held: 4,
                    since: None,
                },
                ..view()
            };
            step(&v, tick, &r)
        };
        // 60 ticks of the clock's 100 spent, then a night of 1,000.
        s.pause(70);
        s.pause(500);
        assert_eq!(s.paused_at, Some(70));
        assert!(s.night_waited);
        assert_eq!(at(&s, 1070), GateStep::Make(RowId::Food));
        s.resume(1070);
        assert_eq!(s.food_since, Some(1010));
        assert_eq!(s.paused_at, None);
        assert_eq!(at(&s, 1109), GateStep::Make(RowId::Food));
        assert_eq!(at(&s, 1110), GateStep::Over(RowId::Food));
        // No wait: nothing moves.
        s.resume(2000);
        assert_eq!(s.food_since, Some(1010));
    }

    #[test]
    fn a_row_over_its_clock_cooks_what_it_holds_for_its_allowance() {
        let r = rules();
        // The food row: clock 100, cook allowance 30.
        assert!(r.cooks_past_clock(RowId::Food, 8, 100));
        assert!(r.cooks_past_clock(RowId::Food, 1, 129));
        assert!(
            !r.cooks_past_clock(RowId::Food, 8, 130),
            "the allowance spent"
        );
        assert!(!r.cooks_past_clock(RowId::Food, 0, 100), "nothing raw");
        assert!(!r.cooks_past_clock(RowId::Armour, 8, 50), "no allowance");
        let file = GateRules::compiled();
        assert!(file.cooks_past_clock(RowId::Food, 1, file.rows[0].clock_ticks));
    }

    #[test]
    fn a_row_not_read_is_skipped() {
        let mut r = rules();
        r.rows[1].read = false;
        let fed = GateView {
            food: RowState {
                held: 32,
                since: None,
            },
            ..view()
        };
        assert_eq!(step(&fed, 5, &r), GateStep::Off);
        r.rows[0].read = false;
        assert_eq!(step(&view(), 5, &r), GateStep::Off);
    }

    #[test]
    fn the_gate_is_off_with_the_switch_off_away_from_the_portal_step_or_with_no_rows() {
        let r = rules();
        for v in [
            GateView {
                on: false,
                ..view()
            },
            GateView {
                overworld: false,
                ..view()
            },
            GateView {
                at_portal: false,
                ..view()
            },
        ] {
            assert_eq!(step(&v, 5, &r), GateStep::Off, "{v:?}");
        }
        assert_eq!(step(&view(), 5, &GateRules::default()), GateStep::Off);
    }
}
