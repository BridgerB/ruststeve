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
    /// The lowest feet height at which the row waits a night out under cover (under the open
    /// sky it waits at any height); none: only under the open sky.
    #[serde(default)]
    pub night_min_y: Option<i32>,
    /// The row waits no night out anywhere: at dusk with nothing left to do it ends
    /// (`waits_night`). false: a night is waited as `night_min_y` says.
    #[serde(default)]
    pub no_night_wait: bool,
    /// The row's stock asks for no hunt at or under danger health (`stock_hunts`).
    #[serde(default)]
    pub hurt_no_stock: bool,
    /// The row's stock and reach ask for no hunt before the stone pickaxe stage (`hunt_hold`).
    #[serde(default)]
    pub opening_no_stock: bool,
    /// The row's stock and reach ask for no hunt at night or near dusk (`hunt_hold`).
    #[serde(default)]
    pub dark_no_stock: bool,
    /// The row's stairs cut with another pickaxe while one held gets the block's drops: the iron
    /// pickaxe is kept for what needs it (`dig_spare`). false for a row that digs nothing.
    #[serde(default)]
    pub stone_digs: bool,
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
    /// "portal gate: the cook kept from a hunt" was noted (once).
    #[serde(default)]
    pub cook_kept_noted: bool,
    /// "portal gate: no stocking hunt hurt" was noted (once).
    #[serde(default)]
    pub hurt_noted: bool,
    /// "portal gate: armour stone by other pickaxes" was noted (once).
    #[serde(default)]
    pub spare_noted: bool,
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

/// The pieces the armour row counts, worn or held (config/goals.toml `gate-armour` provides).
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

/// Whether the food row's stock (its `want`, larger than the survival table's) and its reach
/// (farther than the survival table's hunt radius) may ask for a hunt at this health: not at or under danger health with the row's `hurt_no_stock` on. The
/// row's own walk and wait already stop there; the stocking hunt did not. Case 168-arrow-jungle
/// (CI run 51002498761, the gate on): in cover at health 2.0 with a skeleton 7.1 blocks off, at
/// food 15, "hunt Chicken (nothing edible held; cut idle)" took the bot out of cover twice in 42
/// ticks, each cut by "under fire", and it died at 34,400; with the gate off the chicken is
/// beyond the hunt radius (24) and the bot stays in cover. Probe run 51008693440: with the want
/// alone held back the bot still died, the survival table's own stock asking at the gate's reach.
pub fn stock_hunts(rules: &GateRules, health: Option<f32>, danger: f32) -> bool {
    let rule = rules
        .rows
        .iter()
        .any(|r| r.read && r.id == RowId::Food && r.hurt_no_stock);
    !(rule && health.is_some_and(|h| h <= danger))
}

/// Why the food row's stock and reach ask for no hunt now, the survival table's own hunt (its
/// stock, its radius) left as it was before the gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HuntHold {
    /// At or under danger health (`stock_hunts`).
    Hurt,
    /// Before the stone pickaxe stage.
    Opening,
    /// Night, or dusk near.
    Dark,
}

impl HuntHold {
    pub fn name(self) -> &'static str {
        match self {
            HuntHold::Hurt => "at or under danger health",
            HuntHold::Opening => "before the stone pickaxe",
            HuntHold::Dark => "night or dusk",
        }
    }
}

/// The hold on the food row's stocking hunt, if any. From spawn with the gate on (race
/// 50995403111, 84 bots, against 50997092809 with it off) 64 bots reached a log where 74 did
/// and 54 a stone pickaxe where 61 did; the report's endings before the log were skeleton
/// arrows 5, creeper 4, spider 2 (off: no mob death in its top causes): the hunt at reach 96
/// for 32 pieces kept a bot with bare hands out on the surface into the night. Both pairs that
/// proved the gate began at stone_pickaxe snapshots, so the hunt is held to what they proved:
/// from the stone pickaxe on, by day.
pub fn hunt_hold(
    rules: &GateRules,
    health: Option<f32>,
    danger: f32,
    stage: Option<world::stage::Stage>,
    dark: bool,
) -> Option<HuntHold> {
    let food = rules.rows.iter().find(|r| r.read && r.id == RowId::Food)?;
    if !stock_hunts(rules, health, danger) {
        return Some(HuntHold::Hurt);
    }
    if food.opening_no_stock && stage.is_none_or(|s| s < world::stage::Stage::StonePickaxe) {
        return Some(HuntHold::Opening);
    }
    (food.dark_no_stock && dark).then_some(HuntHold::Dark)
}

/// Whether a row waits a night out where the bot stands: under the open sky, or under cover no
/// lower than the row's `night_min_y` (a tree, an overhang, a shallow cut at the surface). Deep
/// under rock no night is waited: the day brings no animal there.
pub fn waits_night(rules: &GateRules, id: RowId, sky: bool, feet_y: i32) -> bool {
    let row = rules.rows.iter().find(|r| r.read && r.id == id);
    if night_wait_off(rules, id) {
        return false;
    }
    sky || row.and_then(|r| r.night_min_y).is_some_and(|y| feet_y >= y)
}

/// Whether the row waits no night at all (`no_night_wait`): a row that cannot be worked in the
/// dark ends at dusk and the race goes on, it never stands idle to dawn.
pub fn night_wait_off(rules: &GateRules, id: RowId) -> bool {
    rules
        .rows
        .iter()
        .find(|r| r.read && r.id == id)
        .is_some_and(|r| r.no_night_wait)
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

/// The tool the stairs keep out of their cuts while the armour row runs: the iron pickaxe, with
/// the row's `stone_digs` on. The row's search for ore is 35 to 44 stairs tasks a bot (5,980 to
/// 7,440 ticks in side run 50987050237), cut with the iron pickaxe (the fastest held); each one
/// made again takes 3 of the row's ingots. Three-arm race, Dec 22, 12 bots an arm: the iron
/// pickaxe broke inside the row in 4 bots of 11 without the rule, 5 of 12 with the clock at
/// 24,000, and 0 of 11 with it.
pub fn dig_spare(rules: &GateRules, row_runs: bool) -> Option<data::ItemKind> {
    (row_runs
        && rules
            .rows
            .iter()
            .any(|r| r.read && r.id == RowId::Armour && r.stone_digs))
    .then_some(data::ItemKind::IronPickaxe)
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
                    night_min_y: Some(55),
                    no_night_wait: false,
                    hurt_no_stock: true,
                    opening_no_stock: true,
                    dark_no_stock: true,
                    stone_digs: false,
                },
                Row {
                    id: RowId::Armour,
                    want: 4,
                    clock_ticks: 50,
                    read: true,
                    reach: 0,
                    cook_ticks: 0,
                    night_min_y: None,
                    no_night_wait: false,
                    hurt_no_stock: false,
                    opening_no_stock: false,
                    dark_no_stock: false,
                    stone_digs: true,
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
            crate::dig::sparing_tool(BlockKind::Obsidian, both, spare),
            None,
            "a stone pickaxe gets no drop from obsidian"
        );
        assert_eq!(
            dig_spare(&GateRules::compiled(), true),
            Some(ItemKind::IronPickaxe),
            "the file's armour row has it on"
        );
    }

    /// The food row's stocking hunt is held before the stone pickaxe and in the dark, and runs
    /// from the stone pickaxe on by day; each rule has its switch.
    #[test]
    fn the_gates_hunt_waits_for_the_stone_pickaxe_and_the_day() {
        use world::stage::Stage;
        let r = rules();
        let ok = Some(20.0);
        assert_eq!(hunt_hold(&r, ok, 6.0, None, false), Some(HuntHold::Opening));
        assert_eq!(
            hunt_hold(&r, ok, 6.0, Some(Stage::Log), false),
            Some(HuntHold::Opening)
        );
        assert_eq!(
            hunt_hold(&r, ok, 6.0, Some(Stage::Table), false),
            Some(HuntHold::Opening)
        );
        assert_eq!(
            hunt_hold(&r, ok, 6.0, Some(Stage::StonePickaxe), false),
            None
        );
        assert_eq!(hunt_hold(&r, ok, 6.0, Some(Stage::Gear), false), None);
        assert_eq!(
            hunt_hold(&r, ok, 6.0, Some(Stage::StonePickaxe), true),
            Some(HuntHold::Dark)
        );
        assert_eq!(
            hunt_hold(&r, ok, 6.0, Some(Stage::Gear), true),
            Some(HuntHold::Dark)
        );
        // Hurt is said first.
        assert_eq!(
            hunt_hold(&r, Some(2.0), 6.0, Some(Stage::Log), true),
            Some(HuntHold::Hurt)
        );
        // Each rule off: as #535 raced it.
        let mut off = rules();
        off.rows[0].opening_no_stock = false;
        assert_eq!(hunt_hold(&off, ok, 6.0, Some(Stage::Log), false), None);
        assert_eq!(
            hunt_hold(&off, ok, 6.0, Some(Stage::Log), true),
            Some(HuntHold::Dark)
        );
        off.rows[0].dark_no_stock = false;
        assert_eq!(hunt_hold(&off, ok, 6.0, Some(Stage::Log), true), None);
        // The food row not read: no hold of the gate's.
        let mut unread = rules();
        unread.rows[0].read = false;
        assert_eq!(hunt_hold(&unread, ok, 6.0, None, true), None);
        // Ships on.
        let c = GateRules::compiled();
        assert_eq!(
            hunt_hold(&c, ok, 6.0, Some(Stage::Table), false),
            Some(HuntHold::Opening)
        );
        assert_eq!(
            hunt_hold(&c, ok, 6.0, Some(Stage::IronKit), true),
            Some(HuntHold::Dark)
        );
    }

    /// The food row's stock asks for no hunt at or under danger health; over it, with no health
    /// heard, or with the rule off, it does.
    #[test]
    fn the_gates_stock_asks_for_no_hunt_at_danger_health() {
        let r = rules(); // food: hurt_no_stock
        assert!(!stock_hunts(&r, Some(2.0), 6.0));
        assert!(!stock_hunts(&r, Some(6.0), 6.0));
        assert!(stock_hunts(&r, Some(6.5), 6.0));
        assert!(stock_hunts(&r, None, 6.0));
        let mut off = rules();
        off.rows[0].hurt_no_stock = false;
        assert!(stock_hunts(&off, Some(2.0), 6.0));
        let mut unread = rules();
        unread.rows[0].read = false;
        assert!(stock_hunts(&unread, Some(2.0), 6.0));
        assert!(
            !stock_hunts(&GateRules::compiled(), Some(2.0), 6.0),
            "ships on"
        );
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
        // With no night wait a row waits nowhere, the open sky too.
        let mut off = rules();
        off.rows[0].no_night_wait = true;
        assert!(night_wait_off(&off, RowId::Food));
        assert!(!night_wait_off(&off, RowId::Armour));
        assert!(!waits_night(&off, RowId::Food, true, 70));
        assert!(!waits_night(&off, RowId::Food, false, 58));
        assert!(waits_night(&off, RowId::Armour, true, 70));
        // The file: the food row waits no night (config/portal_gate.toml no_night_wait).
        let file = GateRules::compiled();
        assert!(night_wait_off(&file, RowId::Food));
        assert!(!waits_night(&file, RowId::Food, true, 70));
        assert!(!waits_night(&file, RowId::Food, false, 34));
    }

    /// Worn or held pieces count, each kind once; the goal row provides the same four.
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
    fn the_switch_is_off_by_default_and_the_files_agree() {
        let t: toml::Value = toml::from_str(world::stage::ROUTE_TOML).unwrap();
        let on = t["switch"]["portal_gate"].as_bool().unwrap();
        assert_eq!(on, world::stage::ROUTE_PORTAL_GATE);
        assert!(
            !on,
            "portal_gate ships off since the from-spawn pair of Dec 22 (config/route.toml)"
        );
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
