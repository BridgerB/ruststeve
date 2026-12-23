//! The needs planner (brain/ruststeve/design/goal-table-and-needs.md): a port of the part of
//! clojurecraft's `make.clj` that wood and the 2x2 grid need. A goal row says what it provides;
//! when the inventory does not hold it, the planner walks back through producer rows (the goal
//! table's own, gather a log, and one generated row per 2x2 recipe) to the first row whose needs
//! are all met, and that row is the act. It is re-derived from the inventory every tick, so no
//! progress is stored: a consumed or lost item is planned for again. Needs are netted against one
//! working inventory, so two needs never count the same item twice.
//!
//! Issue 11b adds block needs (`block:crafting_table`: a remembered table near, else a row that
//! places one; 3x3 recipes need it) and `holds` (a tool a row keeps rather than spends, resolved
//! once). Not ported yet: spares, fuel and smelting: their issues bring them.

use std::collections::BTreeMap;

use data::ItemKind;
use data::types::{Recipe, Shape};

/// Item needs the planner may chain before it is stuck (clojurecraft's `max-depth`).
pub const MAX_DEPTH: usize = 12;

/// Held items by kind.
pub type Counts = BTreeMap<ItemKind, i32>;

/// A counted need's items: one item, a tag's, or a recipe ingredient's set, sorted by name (the
/// order `consume` takes them in, clojurecraft's `recipe/consume`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub struct Need {
    /// `item:stick`, `tag:logs`, `block:crafting_table`, or the set's items joined by `|`.
    pub key: String,
    pub items: Vec<ItemKind>,
    /// A `block:<name>` need: such a block remembered near (its count is not counted).
    pub block: Option<data::BlockKind>,
    /// `fuel:ticks` (issue 13b): fuel that burns its count of game ticks.
    #[serde(default)]
    pub fuel: bool,
}

impl Need {
    fn sorted(mut items: Vec<ItemKind>) -> Vec<ItemKind> {
        items.sort_by_key(|k| k.name().unwrap_or_default());
        items.dedup();
        items
    }

    /// `item:<name>` or `tag:<item tag>`.
    pub fn parse(s: &str) -> Option<Need> {
        let (kind, name) = s.split_once(':')?;
        let items = match kind {
            "item" => vec![ItemKind::from_name(name)?],
            "tag" => data::generated::tags::item_tag(name)?.to_vec(),
            "block" => {
                return Some(Need {
                    key: s.to_owned(),
                    items: Vec::new(),
                    block: Some(data::BlockKind::from_name(name)?),
                    fuel: false,
                });
            }
            "fuel" if name == "ticks" => {
                return Some(Need {
                    key: s.to_owned(),
                    items: Vec::new(),
                    block: None,
                    fuel: true,
                });
            }
            _ => return None,
        };
        Some(Need {
            key: s.to_owned(),
            items: Self::sorted(items),
            block: None,
            fuel: false,
        })
    }

    /// A recipe ingredient's set, named as clojurecraft's `need-key` names it: the shortest tag
    /// with exactly that set, the one item, or the set itself.
    fn of_set(set: &[ItemKind]) -> Need {
        let items = Self::sorted(set.to_vec());
        let tag = data::generated::tags::ITEM_TAGS
            .iter()
            .filter(|(_, t)| Self::sorted(t.to_vec()) == items)
            .min_by_key(|(n, _)| (n.len(), *n))
            .map(|(n, _)| format!("tag:{n}"));
        let key = match (tag, items.as_slice()) {
            (Some(t), _) => t,
            (None, [one]) => format!("item:{}", one.name().unwrap_or_default()),
            (None, many) => many
                .iter()
                .map(|k| k.name().unwrap_or_default())
                .collect::<Vec<_>>()
                .join("|"),
        };
        Need {
            key,
            items,
            block: None,
            fuel: false,
        }
    }

    /// How many of these items the counts hold (`recipe/have`).
    pub fn have(&self, counts: &Counts) -> i32 {
        self.items
            .iter()
            .map(|k| counts.get(k).copied().unwrap_or(0))
            .sum()
    }

    /// The counts with `n` of these items taken, in name order (`recipe/consume`).
    fn consume(&self, counts: &Counts, mut n: i32) -> Counts {
        let mut c = counts.clone();
        for k in &self.items {
            if n == 0 {
                break;
            }
            let held = c.get(k).copied().unwrap_or(0);
            let take = n.min(held);
            if take > 0 {
                c.insert(*k, held - take);
            }
            n -= take;
        }
        c
    }
}

/// What a producer row does when its needs are met.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Act {
    /// Dig a log seen with an exposed face.
    Gather,
    /// Put a held block down near the player (`place-table`).
    Place(data::BlockKind),
    /// Dig an exposed block of these kinds with the held tool, or cut stairs down to find one,
    /// down to the feet height `depth` (unbounded when absent).
    #[serde(skip)]
    Mine {
        blocks: &'static [data::BlockKind],
        depth: Option<i32>,
    },
    /// One run of a 2x2 recipe in window 0.
    #[serde(skip)]
    Craft(&'static Recipe),
    /// A furnace recipe, a batch at a furnace near (issue 13b).
    #[serde(skip)]
    Smelt(&'static data::types::Smelt),
    /// Put a held block down and dig it again until it drops what the row provides (flint from
    /// gravel, issue 13b).
    Redig(data::BlockKind),
    /// Fill a held bucket at a surface water source (issue 14b, clojurecraft's `:scoop`).
    Scoop,
}

/// A row of the goal table, or a generated producer row.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub needs: Vec<(Need, i32)>,
    pub provides: Vec<(Need, i32)>,
    /// What the row keeps rather than spends (a tool): resolved once, never consumed.
    pub holds: Vec<(Need, i32)>,
    /// One more of each it keeps than it holds, made when that can be started now (issue 13b,
    /// clojurecraft's `:goal/spares`).
    pub spares: Vec<(Need, i32)>,
    /// Materials a goal takes whenever one is exposed near, up to these counts (issue 13b).
    pub wants: Vec<(Need, i32)>,
    pub act: Option<Act>,
}

/// One row of `config/goals.toml` as written.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GoalRow {
    pub id: String,
    pub priority: u32,
    /// The `--goal` name that puts this row in play (`table`).
    #[serde(default)]
    pub until: Option<String>,
    #[serde(default)]
    pub doc: String,
    /// `[["item:stick", 4], ["item:crafting_table", 1]]`, in the order they are planned.
    #[serde(default)]
    pub needs: Vec<(String, i32)>,
    pub provides: Vec<(String, i32)>,
    /// `gather`, `place` or `mine` for a producer the table itself carries.
    #[serde(default)]
    pub act: Option<String>,
    /// What a row keeps rather than spends (`[["item:wooden_pickaxe", 1]]`).
    #[serde(default)]
    pub holds: Vec<(String, i32)>,
    /// The block a `place` row puts down, or the blocks a `mine` row digs.
    #[serde(default)]
    pub blocks: Vec<String>,
    /// Spares kept beside what it holds (issue 13b).
    #[serde(default)]
    pub spares: Vec<(String, i32)>,
    /// Materials a goal takes whenever one is exposed near, up to these counts, whatever it is
    /// planning (issue 13b: gravel passed on the way, then searched for at the end).
    #[serde(default)]
    pub wants: Vec<(String, i32)>,
    /// The lowest feet height a `mine` row cuts stairs to (issue 13b, clojurecraft's
    /// `:goal/depth`).
    #[serde(default)]
    pub depth: Option<i32>,
}

/// `config/goals.toml`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Goals {
    pub goal: Vec<GoalRow>,
    /// The always-rows (issue 12b): checked every tick ahead of every goal, in order.
    #[serde(default)]
    pub always: Vec<AlwaysRow>,
    /// The eat and hunt rows' numbers (issue 12c).
    #[serde(default)]
    pub survival: Survival,
    // >>> pearls (P3, issue 18f): the hunt's numbers.
    #[serde(default)]
    pub pearls: crate::pearls::PearlRules,
    // <<< pearls
    // >>> barter (82): `[barter]`, the barter's numbers.
    #[serde(default)]
    pub barter: crate::barter::BarterRules,
    // <<< barter
    // >>> base (P5, issue 18d): `[base]`, the forest base's numbers.
    #[serde(default)]
    pub base: crate::base::Base,
    // <<< base
    // >>> overland and stronghold (Q4, issue 19e/f): `[overland]` and `[stronghold]`.
    #[serde(default)]
    pub overland: crate::overland::OverlandRules,
    #[serde(default)]
    pub stronghold: crate::stronghold::StrongholdRules,
    // <<< overland and stronghold
    // >>> home (Q2, issue 19d): `[home]`, the way home's numbers.
    #[serde(default)]
    pub home: crate::home::HomeRules,
    // <<< home
    // >>> Q6 (issue 19): `[portal_way]`, the last leg's numbers.
    #[serde(default)]
    pub portal_way: crate::portal_way::WayRules,
    // <<< Q6
    // >>> Q11 (issue 19): `[fortress_way]`, the fortress stretch's numbers.
    #[serde(default)]
    pub fortress_way: crate::fortress_way::FortressRules,
    // <<< Q11
    // >>> G4: `[fortress_search]` and `[tool_reserve]`.
    #[serde(default)]
    pub fortress_search: crate::fortress_search::SearchRules,
    #[serde(default)]
    pub tool_reserve: crate::reserve::ReserveRules,
    // <<< G4
    // >>> boats (73c): `[boats]`.
    #[serde(default)]
    pub boats: crate::boat_leg::BoatRules,
    // <<< boats (73c)
    // >>> eyes (Q3, issue 19c): `[eyes]`, the throws' numbers.
    #[serde(default)]
    pub eyes: crate::eyes::EyeRules,
    // <<< eyes
    // >>> E2 (issue 20c/20d): `[end_kit]`, the End kit's and the portal's numbers.
    #[serde(default)]
    pub end_kit: crate::end_portal::EndKitRules,
    // <<< E2
}

/// `[survival]` in `config/goals.toml` (clojurecraft's eat.clj and forage.clj).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Survival {
    /// Food under this is hunger to answer (`hungry-below`).
    pub hungry_below: i32,
    /// Food the bot never eats, by item name (`unsafe`).
    pub unsafe_foods: Vec<String>,
    /// Hunger points of safe food held before the portal is entered (issue 16a: the Nether has
    /// little to eat and healing between blaze fights needs food); 0 for none.
    #[serde(default)]
    pub food_reserve: i32,
    /// Hunger points of safe food a meal only for saturation leaves in the pack (#218): with the
    /// food bar at 18 or over health already comes back, and a meal there is a boost, not a need.
    #[serde(default)]
    pub heal_eat_floor: i32,
    /// Blocks from the feet an animal is hunted within (`hunt-radius`) ...
    pub hunt_radius: f64,
    /// ... and within this when starving: food at or under `starving_below`.
    pub starving_below: i32,
    pub starving_radius: f64,
    /// A tool with fewer uses left is worn: no spare (clojurecraft's `window/spare-uses`).
    #[serde(default = "spare_uses")]
    pub spare_uses: i32,
    /// Digs held under this (pickaxes' uses left, and those the held wood and stone make) and a
    /// spare that needs a gather is worth it from anywhere (clojurecraft's `travel-reserve-digs`).
    #[serde(default = "travel_reserve_digs")]
    pub travel_reserve_digs: i32,
    /// Items dropped when the main inventory is nearly full, each with how many to keep (blaze
    /// wall 13: 700 blocks of stone filled every slot, and digs and scoops failed).
    #[serde(default)]
    pub junk: Vec<(String, i32)>,
    /// Logs the race holds before it first goes underground, and again before the cast.
    #[serde(default)]
    pub stock_logs: i32,
    /// Ticks the race looks for animals on the surface to fill the food reserve, each time.
    #[serde(default)]
    pub provision_ticks: u64,
    /// Hunger points of safe food a portal is entered with; under it the race looks for animals
    /// first, under the open sky only (overworld-leg wall 3). 0: the whole `food_reserve`.
    #[serde(default)]
    pub portal_food: i32,
    /// Stairs dig a fallen block out of the feet's own cell before a stair's cells.
    #[serde(default)]
    pub stairs_feet_dig: bool,
    /// An escape closes a window the cut task left open, on a tick it sends nothing else.
    #[serde(default)]
    pub escape_closes_window: bool,
    /// Logs a spare never crafts away before the race is readied, and gathered on top of
    /// `stock_logs` at the first stocking (docs/problems/lean-gate.md wall 8). 0: none kept.
    #[serde(default)]
    pub spare_log_reserve: i32,
    /// Hunts of one animal the water escape may cut in a row before the animal is refused. 0:
    /// never refused for it.
    #[serde(default)]
    pub hunt_water_cuts: u32,
    /// Dry level tunnels cut after a boxed dig down near a water cut, before the stair is tried
    /// again; with it the dig down also takes a floor of cobblestone. 0: off.
    #[serde(default)]
    pub boxed_tunnels: u32,
    /// A craft in the hands closes a window left open before it clicks.
    #[serde(default)]
    pub craft_closes_window: bool,
    /// Pieces of meat (raw that cooks, or safe to eat) the race holds before it goes down, hunted
    /// on the stocking clock and then cooked (overworld-leg wall 4). 0: the reserve in points.
    #[serde(default)]
    pub meat_stock: i32,
    /// Iron ingots held when the cook phase ends, smelted from held raw iron while its furnace
    /// stands (the Nether kit's shields take one each; overworld-leg wall 4). 0: none.
    #[serde(default)]
    pub kit_ingots: i32,
    /// Shields crafted at the cook's table from the ingots held, before the descent (the blaze
    /// fight's shield; overworld-leg wall 8). 0: none.
    #[serde(default)]
    pub kit_shields: i32,
    /// Iron pickaxes with `spare_uses` left held under this and the cook site crafts one from the
    /// iron held beyond `kit_ingots` (three ingots and two sticks at its table; issue 83
    /// lava-portal wall 2). 0: none.
    #[serde(default)]
    pub kit_iron_pickaxe: i32,
    /// Stone pickaxes with `spare_uses` left held under this and the race makes more from what
    /// it holds, before the next task (overworld-leg wall 2). 0: never.
    #[serde(default)]
    pub spare_pickaxes: i32,
    /// A hostile mob this near is answered (`defend`, issue 12d) ...
    #[serde(default = "defend_radius")]
    pub defend_radius: f64,
    /// ... but never fought at or under this health (the next two hits and a margin) ...
    #[serde(default = "danger_health")]
    pub danger_health: f32,
    /// ... nor these kinds, by entity name: backed away from.
    #[serde(default)]
    pub never_fight: Vec<String>,
    /// Mobs that shoot, by entity name, answered within `ranged_radius` (issue 13b: skeleton
    /// arrows were the top killer underground, from beyond `defend_radius`).
    #[serde(default)]
    pub ranged: Vec<String>,
    /// Mobs left alone until one of their kind hits the bot, by entity name (issue 15: a zombified
    /// piglin struck angers its whole group).
    #[serde(default)]
    pub neutral: Vec<String>,
    /// A shooter beyond `defend_radius` is gone after only at this health or more (issue 16).
    #[serde(default)]
    pub engage_health: f32,
    #[serde(default = "ranged_radius")]
    pub ranged_radius: f64,
    /// A fight with a shooter that lands nothing for this many ticks is given up.
    #[serde(default = "shooter_patience")]
    pub shooter_patience: u64,
    /// A fight with a shooter backs off to cover at or under this health (0: the danger line).
    #[serde(default)]
    pub shooter_retreat_health: f32,
    /// Blocks one defend under fire may place on a shooter's line where the bot stands
    /// (`cover::wall_block`, docs/problems/under-fire.md wall 9). 0: none, the walk to cover.
    #[serde(default)]
    pub fire_wall_blocks: u32,
    /// The parts of a shooter's fight, each switched here so a model run can judge it alone:
    /// stepping off a shooter in touch, stepping out of a fireball's line, striking on the way
    /// down from a jump.
    #[serde(default = "yes")]
    pub shooter_keep_off: bool,
    #[serde(default = "yes")]
    pub shooter_dodge: bool,
    #[serde(default = "yes")]
    pub shooter_crit: bool,
    /// A `never_fight` kind is backed away from within this (a creeper's fuse starts at 3).
    #[serde(default = "flee_radius")]
    pub flee_radius: f64,
    /// A retreat from a `never_fight` kind holds until past this, and work within it of where
    /// the mob was waits a while (a creeper follows from 16).
    #[serde(default = "flee_clear")]
    pub flee_clear: f64,
    // >>> strafe (70): wall L1, the retreat loop (`retreat_loop`).
    /// Collects of a batch made with the same foe within `flee_radius` of the furnace; the
    /// next is held while that foe stays within `flee_clear` of it.
    #[serde(default = "retreat_returns")]
    pub retreat_returns: u32,
    /// Steps a route away from a foe must run on past its end (`path::Goal::AwayOpen`).
    #[serde(default = "away_run")]
    pub away_run: u32,
    /// A retreat's route in use is left for away steps only within this of a never-fought foe
    /// (`defend::NEVER_CLOSE` is the line without a route).
    #[serde(default = "route_held_within")]
    pub route_held_within: f64,
    /// A retreat's way out of a pocket (`retreat_out`): tries a retreat, ticks a try, the
    /// creeper's pace bound (blocks a tick) and its fuse range.
    #[serde(default = "way_out_tries")]
    pub way_out_tries: u32,
    #[serde(default = "way_out_ticks")]
    pub way_out_ticks: u64,
    #[serde(default = "creeper_pace")]
    pub creeper_pace: f64,
    #[serde(default = "fuse_range")]
    pub fuse_range: f64,
    /// Wall L6: a retreat from a fought kind held back this many ticks with no gain of
    /// `retreat_stall_gain` (the foe's distance or the feet) and no blow either way ends.
    #[serde(default = "retreat_stall_ticks")]
    pub retreat_stall_ticks: u64,
    #[serde(default = "retreat_stall_gain")]
    pub retreat_stall_gain: f64,
    // <<< strafe (70)
    /// #178: a retreat from a never-fought kind with no gain and no closing for this many ticks,
    /// the foe past `standoff_min`, ends; the foe is then held while it stays out.
    #[serde(default = "standoff_ticks")]
    pub standoff_ticks: u64,
    #[serde(default = "standoff_min")]
    pub standoff_min: f64,
    /// Issue 17 (docs/problems/endermen-leave.md): under this health, with a ticking blaze or
    /// ghast seeing the bot, it rests in cover before the next leg of travel (0: never).
    #[serde(default)]
    pub travel_health: f32,
    /// Pickaxe uses (summed over the held pickaxes) a leg of travel never spends below: kept for
    /// issue 18's burrow and for getting out of trouble. Read by the heading too.
    #[serde(default)]
    pub pickaxe_reserve: i32,
    /// Ticks the bot waits in a warped forest for an enderman to spawn before it goes on.
    #[serde(default)]
    pub forest_wait_ticks: u64,
    /// Issue 18c: points (x, z) the travel's heading runs to in turn, the last in the warped
    /// forest, until a forest is known from blocks seen (known geography: Bridger, 2026-11-24).
    #[serde(default)]
    pub travel_way: Vec<[i32; 2]>,
    /// Ticks the bot waits in its nook in a soul sand valley before it goes on.
    #[serde(default)]
    pub valley_wait_ticks: u64,
    // >>> 76 (volley)
    /// Issue 76 (crate::volley): shooters the melee loop cannot reach are shot with the bow.
    #[serde(default)]
    pub bow_shoot: bool,
    /// Issue 76 (bow-mobs wall 21): a seen shooter the melee leaves for the bot's health is shot
    /// back, and the bot's own hurt does not bar that draw.
    #[serde(default)]
    pub bow_answer: bool,
    /// No answer to a shooter nearer than this (bow-mobs wall 21, approach 3).
    #[serde(default)]
    pub bow_answer_min: f64,
    /// A bow with fewer uses left is never drawn (it breaks on the release).
    #[serde(default = "bow_min_uses")]
    pub bow_min_uses: i32,
    /// Misses on one foe before it is left alone a while.
    #[serde(default = "volley_misses")]
    pub volley_misses: u32,
    /// No shot at a mob farther than this.
    #[serde(default = "volley_max_range")]
    pub volley_max_range: f64,
    /// Arrows and bows within this of the feet are picked up after a fight.
    #[serde(default = "volley_pick_radius")]
    pub volley_pick_radius: f64,
    /// Kinds shot with the bow and never fought in melee (a ghast): not in `ranged`, which the
    /// melee defend chases, and skipped by `defend::foe_except`'s near branch, so not even one
    /// within `defend_radius` is a melee foe.
    #[serde(default)]
    pub shot_only: Vec<String>,
    /// No shot at a `shot_only` mob farther than this.
    #[serde(default = "shot_only_max_range")]
    pub shot_only_max_range: f64,
    // <<< 76
}

// >>> 76 (volley)
fn bow_min_uses() -> i32 {
    2
}

fn volley_misses() -> u32 {
    4
}

fn volley_max_range() -> f64 {
    24.0
}

fn volley_pick_radius() -> f64 {
    12.0
}

fn shot_only_max_range() -> f64 {
    40.0
}
// <<< 76

fn flee_radius() -> f64 {
    8.0
}

fn flee_clear() -> f64 {
    20.0
}

// >>> strafe (70)
/// One return, then the hold: config/goals.toml `retreat_returns` says why.
fn retreat_returns() -> u32 {
    1
}

/// Three steps of run: config/goals.toml `away_run` says why.
fn away_run() -> u32 {
    3
}

/// Inside a creeper's fuse range by 1.5: config/goals.toml `route_held_within` says why.
fn route_held_within() -> f64 {
    4.5
}

/// config/goals.toml `way_out_tries`, `way_out_ticks`, `creeper_pace` and `fuse_range` say why.
fn way_out_tries() -> u32 {
    4
}

fn way_out_ticks() -> u64 {
    60
}

fn creeper_pace() -> f64 {
    0.215859
}

fn fuse_range() -> f64 {
    3.0
}

/// config/goals.toml `retreat_stall_ticks` and `retreat_stall_gain` say why.
fn retreat_stall_ticks() -> u64 {
    600
}

fn retreat_stall_gain() -> f64 {
    1.0
}

/// config/goals.toml `standoff_ticks` and `standoff_min` say why (#178).
fn standoff_ticks() -> u64 {
    1200
}

fn standoff_min() -> f64 {
    6.0
}
// <<< strafe (70)

fn yes() -> bool {
    true
}

fn ranged_radius() -> f64 {
    16.0
}

/// With no key: the fight's own `NO_HIT_TICKS`.
fn shooter_patience() -> u64 {
    200
}

fn defend_radius() -> f64 {
    4.0
}

fn danger_health() -> f32 {
    8.0
}

fn spare_uses() -> i32 {
    40
}

fn travel_reserve_digs() -> i32 {
    131
}

impl Default for Survival {
    fn default() -> Self {
        Self {
            hungry_below: 14,
            unsafe_foods: Vec::new(),
            food_reserve: 0,
            heal_eat_floor: 0,
            hunt_radius: 24.0,
            starving_below: 6,
            starving_radius: 48.0,
            defend_radius: defend_radius(),
            spare_uses: spare_uses(),
            travel_reserve_digs: travel_reserve_digs(),
            junk: Vec::new(),
            stock_logs: 0,
            provision_ticks: 0,
            portal_food: 0,
            stairs_feet_dig: false,
            escape_closes_window: false,
            spare_log_reserve: 0,
            hunt_water_cuts: 0,
            boxed_tunnels: 0,
            craft_closes_window: false,
            meat_stock: 0,
            kit_ingots: 0,
            kit_shields: 0,
            kit_iron_pickaxe: 0,
            spare_pickaxes: 0,
            danger_health: danger_health(),
            never_fight: Vec::new(),
            ranged: Vec::new(),
            neutral: Vec::new(),
            engage_health: 0.0,
            ranged_radius: ranged_radius(),
            shooter_patience: shooter_patience(),
            shooter_retreat_health: 0.0,
            fire_wall_blocks: 0,
            shooter_keep_off: true,
            shooter_dodge: true,
            shooter_crit: true,
            flee_radius: flee_radius(),
            flee_clear: flee_clear(),
            retreat_returns: retreat_returns(),     // strafe (70)
            away_run: away_run(),                   // strafe (70)
            route_held_within: route_held_within(), // strafe (70)
            way_out_tries: way_out_tries(),         // strafe (70)
            way_out_ticks: way_out_ticks(),         // strafe (70)
            creeper_pace: creeper_pace(),           // strafe (70)
            fuse_range: fuse_range(),               // strafe (70)
            retreat_stall_ticks: retreat_stall_ticks(), // strafe (70): wall L6
            retreat_stall_gain: retreat_stall_gain(), // strafe (70): wall L6
            standoff_ticks: standoff_ticks(),       // #178
            standoff_min: standoff_min(),           // #178
            travel_health: 0.0,
            pickaxe_reserve: 0,
            forest_wait_ticks: 0,
            travel_way: Vec::new(),
            valley_wait_ticks: 0,
            // >>> 76 (volley)
            bow_shoot: false,
            bow_answer: false,
            bow_answer_min: 0.0,
            bow_min_uses: bow_min_uses(),
            volley_misses: volley_misses(),
            volley_max_range: volley_max_range(),
            volley_pick_radius: volley_pick_radius(),
            shot_only: Vec::new(),
            shot_only_max_range: shot_only_max_range(),
            // <<< 76
        }
    }
}

/// What an always-row answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Always {
    Escape(crate::escape::TrapKind),
    /// A hostile mob near (issue 12d).
    Defend,
    /// Hungry with something edible held (issue 12c).
    Eat,
    /// Hungry with nothing edible held: kill an animal for its meat (issue 12c).
    Hunt,
}

/// The survival numbers, read.
#[derive(Clone, Debug, PartialEq)]
pub struct SurvivalRules {
    pub hungry_below: i32,
    pub unsafe_foods: Vec<data::ItemKind>,
    pub food_reserve: i32,
    pub heal_eat_floor: i32,
    pub hunt_radius: f64,
    pub starving_below: i32,
    pub starving_radius: f64,
    pub defend_radius: f64,
    pub danger_health: f32,
    pub spare_uses: i32,
    pub travel_reserve_digs: i32,
    pub never_fight: Vec<data::EntityKind>,
    pub ranged: Vec<data::EntityKind>,
    /// Fought only after one of their kind hits the bot (`defend::provoked`).
    pub neutral: Vec<data::EntityKind>,
    pub engage_health: f32,
    pub ranged_radius: f64,
    pub shooter_patience: u64,
    pub shooter_retreat_health: f32,
    pub fire_wall_blocks: u32,
    pub shooter_keep_off: bool,
    pub shooter_dodge: bool,
    pub shooter_crit: bool,
    pub flee_radius: f64,
    pub flee_clear: f64,
    pub retreat_returns: u32,     // strafe (70): wall L1
    pub away_run: u32,            // strafe (70): wall L3
    pub route_held_within: f64,   // strafe (70): wall L3's flip
    pub way_out_tries: u32,       // strafe (70): wall L3's way out
    pub way_out_ticks: u64,       // strafe (70)
    pub creeper_pace: f64,        // strafe (70)
    pub fuse_range: f64,          // strafe (70)
    pub retreat_stall_ticks: u64, // strafe (70): wall L6
    pub retreat_stall_gain: f64,  // strafe (70): wall L6
    pub standoff_ticks: u64,      // #178: a never-fought foe's standoff
    pub standoff_min: f64,        // #178
    /// Issue 17: the travel health, the pickaxe reserve and the forest wait (config/goals.toml).
    pub travel_health: f32,
    pub pickaxe_reserve: i32,
    pub forest_wait_ticks: u64,
    pub valley_wait_ticks: u64,
    /// Issue 18c: the travel's points (x, z), in order.
    pub travel_way: Vec<[i32; 2]>,
    /// Kinds dropped when the main inventory is nearly full, each with how many to keep.
    pub junk: Vec<(data::ItemKind, i32)>,
    pub stock_logs: i32,
    pub provision_ticks: u64,
    pub portal_food: i32,
    pub stairs_feet_dig: bool,
    pub escape_closes_window: bool,
    /// Logs kept from the spares until the race is readied (lean-gate wall 8). 0: none.
    pub spare_log_reserve: i32,
    pub hunt_water_cuts: u32,
    pub boxed_tunnels: u32,
    pub craft_closes_window: bool,
    pub meat_stock: i32,
    pub kit_ingots: i32,
    pub kit_shields: i32,
    pub kit_iron_pickaxe: i32,
    pub spare_pickaxes: i32,
    // >>> 76 (volley)
    pub bow_shoot: bool,
    pub bow_answer: bool,
    pub bow_answer_min: f64,
    pub bow_min_uses: i32,
    pub volley_misses: u32,
    pub volley_max_range: f64,
    pub volley_pick_radius: f64,
    pub shot_only: Vec<data::EntityKind>,
    pub shot_only_max_range: f64,
    // <<< 76
    /// The blaze rods the race holds out for at the spawner (`RODS_WANTED`, set by the planner
    /// each tick to `rods_wanted`: two more while the brewing is wanted). Not read from a file:
    /// a blaze is fought until this many are held, the count the spawner task stays for (wall
    /// 17: at 7 the blazes were left alone while the task stayed for 9, up to 5,600 ticks).
    pub rods_wanted: i32,
}

/// An always-row of `config/goals.toml` (clojurecraft's `:goal/always?` rows): a trap it
/// answers, ahead of whatever task runs.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AlwaysRow {
    pub id: String,
    pub priority: u32,
    #[serde(default)]
    pub doc: String,
    /// `water`, `lava` or `fire` for an escape row ...
    #[serde(default)]
    pub trap: Option<String>,
    /// ... or `eat` or `hunt`.
    #[serde(default)]
    pub act: Option<String>,
}

fn row_of(g: &GoalRow) -> Result<Row, String> {
    let need = |(s, n): &(String, i32)| {
        Need::parse(s)
            .map(|k| (k, *n))
            .ok_or_else(|| format!("goal {}: no need {s}", g.id))
    };
    let blocks: Vec<data::BlockKind> = g
        .blocks
        .iter()
        .map(|b| {
            data::BlockKind::from_name(b).ok_or_else(|| format!("goal {}: no block {b}", g.id))
        })
        .collect::<Result<_, _>>()?;
    let act = match (g.act.as_deref(), blocks.first()) {
        (None, _) => None,
        (Some("gather"), _) => Some(Act::Gather),
        (Some("place"), Some(b)) => Some(Act::Place(*b)),
        (Some("mine"), Some(_)) => Some(Act::Mine {
            blocks: Box::leak(blocks.clone().into_boxed_slice()),
            depth: g.depth,
        }),
        (Some("redig"), Some(b)) => Some(Act::Redig(*b)),
        (Some("scoop"), _) => Some(Act::Scoop),
        (Some(other), _) => return Err(format!("goal {}: no act {other} (or no blocks)", g.id)),
    };
    Ok(Row {
        id: g.id.clone(),
        needs: g.needs.iter().map(need).collect::<Result<_, _>>()?,
        provides: g.provides.iter().map(need).collect::<Result<_, _>>()?,
        holds: g.holds.iter().map(need).collect::<Result<_, _>>()?,
        spares: g.spares.iter().map(need).collect::<Result<_, _>>()?,
        wants: g.wants.iter().map(need).collect::<Result<_, _>>()?,
        act,
    })
}

/// A recipe's ingredient sets and how many of each one craft uses (`recipe/needs`), in the order
/// they first appear.
fn recipe_needs(r: &Recipe) -> Vec<(Need, i32)> {
    let sets: Vec<&[ItemKind]> = match r.shape {
        Shape::Shaped { cells, .. } => cells.iter().flatten().copied().collect(),
        Shape::Shapeless { ingredients } => ingredients.to_vec(),
    };
    let mut out: Vec<(Need, i32)> = Vec::new();
    for s in sets {
        let n = Need::of_set(s);
        match out.iter_mut().find(|(k, _)| k.items == n.items) {
            Some((_, c)) => *c += 1,
            None => out.push((n, 1)),
        }
    }
    out
}

/// Whether a recipe fits the 2x2 grid (`recipe/fits?` with size 2).
pub fn fits_grid(r: &Recipe) -> bool {
    match r.shape {
        Shape::Shaped { width, height, .. } => width <= 2 && height <= 2,
        Shape::Shapeless { ingredients } => ingredients.len() <= 4,
    }
}

/// The goal table with its producers: the table's acting rows, then one row per 2x2 recipe.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub goals: Vec<(u32, Option<String>, Row)>,
    pub producers: Vec<Row>,
    /// The always-rows, by priority then as written (issue 12b).
    pub always: Vec<(String, Always)>,
    pub survival: SurvivalRules,
    // >>> pearls
    pub pearls: crate::pearls::PearlRules,
    // <<< pearls
    // >>> barter (82)
    pub barter: crate::barter::BarterRules,
    // <<< barter
    // >>> base
    pub base: crate::base::Base,
    // <<< base
    // >>> overland and stronghold (Q4)
    pub overland: crate::overland::OverlandRules,
    pub stronghold: crate::stronghold::StrongholdRules,
    // <<< overland and stronghold
    // >>> home
    pub home: crate::home::HomeRules,
    // <<< home
    // >>> Q6
    pub portal_way: crate::portal_way::WayRules,
    // <<< Q6
    // >>> Q11
    pub fortress_way: crate::fortress_way::FortressRules,
    // <<< Q11
    // >>> G4
    pub fortress_search: crate::fortress_search::SearchRules,
    pub tool_reserve: crate::reserve::ReserveRules,
    // <<< G4
    pub boats: crate::boat_leg::BoatRules, // boats (73c)
    // >>> eyes
    pub eyes: crate::eyes::EyeRules,
    // <<< eyes
    // >>> E2
    pub end_kit: crate::end_portal::EndKitRules,
    // <<< E2
}

impl Table {
    pub fn new(g: &Goals) -> Result<Self, String> {
        let mut goals = Vec::new();
        let mut producers = Vec::new();
        for row in &g.goal {
            let r = row_of(row)?;
            if r.act.is_some() {
                producers.push(r);
            } else {
                goals.push((row.priority, row.until.clone(), r));
            }
        }
        goals.sort_by_key(|(p, _, _)| *p);
        producers.extend(data::generated::recipes::RECIPES.iter().map(|r| {
            // A recipe that does not fit the 2x2 grid needs a crafting table near,
            // after its ingredients (clojurecraft's `craft-row`).
            let mut needs = recipe_needs(r);
            if !fits_grid(r) {
                needs.push((
                    Need {
                        key: "block:crafting_table".to_owned(),
                        items: Vec::new(),
                        block: Some(data::BlockKind::CraftingTable),
                        fuel: false,
                    },
                    1,
                ));
            }
            Row {
                id: format!("craft:{}", r.id),
                needs,
                provides: vec![(
                    Need {
                        key: format!("item:{}", r.result.name().unwrap_or_default()),
                        items: vec![r.result],
                        block: None,
                        fuel: false,
                    },
                    i32::from(r.count),
                )],
                holds: Vec::new(),
                spares: Vec::new(),
                wants: Vec::new(),
                act: Some(Act::Craft(r)),
            }
        }));
        // One producer per furnace recipe (clojurecraft's `smelt-row`): its input, then the fuel
        // to cook it (after the input, so the input is never counted as its own fuel), then a
        // furnace near.
        producers.extend(data::generated::recipes::SMELTING.iter().map(|r| Row {
            id: format!("smelt:{}", r.id),
            needs: vec![
                (Need::of_set(r.input), 1),
                (
                    Need {
                        key: "fuel:ticks".to_owned(),
                        items: Vec::new(),
                        block: None,
                        fuel: true,
                    },
                    i32::try_from(r.ticks).unwrap_or(i32::MAX),
                ),
                (
                    Need {
                        key: "block:furnace".to_owned(),
                        items: Vec::new(),
                        block: Some(data::BlockKind::Furnace),
                        fuel: false,
                    },
                    1,
                ),
            ],
            provides: vec![(
                Need {
                    key: format!("item:{}", r.result.name().unwrap_or_default()),
                    items: vec![r.result],
                    block: None,
                    fuel: false,
                },
                i32::from(r.count),
            )],
            holds: Vec::new(),
            spares: Vec::new(),
            wants: Vec::new(),
            act: Some(Act::Smelt(r)),
        }));
        let mut rows: Vec<&AlwaysRow> = g.always.iter().collect();
        rows.sort_by_key(|r| r.priority);
        let always = rows
            .iter()
            .map(|r| {
                let a = match (r.trap.as_deref(), r.act.as_deref()) {
                    (Some(t), None) => crate::escape::TrapKind::parse(t).map(Always::Escape),
                    (None, Some("eat")) => Some(Always::Eat),
                    (None, Some("defend")) => Some(Always::Defend),
                    (None, Some("hunt")) => Some(Always::Hunt),
                    _ => None,
                };
                a.map(|a| (r.id.clone(), a)).ok_or_else(|| {
                    format!("always {}: needs one trap or act defend/eat/hunt", r.id)
                })
            })
            .collect::<Result<_, _>>()?;
        let junk = g
            .survival
            .junk
            .iter()
            .map(|(n, keep)| {
                data::ItemKind::from_name(n)
                    .map(|k| (k, *keep))
                    .ok_or_else(|| format!("survival: no junk item {n}"))
            })
            .collect::<Result<_, _>>()?;
        let unsafe_foods = g
            .survival
            .unsafe_foods
            .iter()
            .map(|n| data::ItemKind::from_name(n).ok_or_else(|| format!("survival: no item {n}")))
            .collect::<Result<_, _>>()?;
        let entity = |n: &String| {
            data::generated::entities::ENTITY_NAMES
                .iter()
                .position(|e| e == n)
                .and_then(|i| u32::try_from(i).ok())
                .map(data::EntityKind::from_id)
                .ok_or_else(|| format!("survival: no entity {n}"))
        };
        let ranged = g
            .survival
            .ranged
            .iter()
            .map(entity)
            .collect::<Result<_, _>>()?;
        let neutral = g
            .survival
            .neutral
            .iter()
            .map(entity)
            .collect::<Result<_, _>>()?;
        let never_fight = g
            .survival
            .never_fight
            .iter()
            .map(|n| {
                data::generated::entities::ENTITY_NAMES
                    .iter()
                    .position(|e| e == n)
                    .and_then(|i| u32::try_from(i).ok())
                    .map(data::EntityKind::from_id)
                    .ok_or_else(|| format!("survival: no entity {n}"))
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            goals,
            producers,
            always,
            // >>> pearls
            pearls: g.pearls.clone(),
            // <<< pearls
            // >>> barter (82)
            barter: g.barter.clone(),
            // <<< barter
            survival: SurvivalRules {
                hungry_below: g.survival.hungry_below,
                food_reserve: g.survival.food_reserve,
                heal_eat_floor: g.survival.heal_eat_floor,
                unsafe_foods,
                hunt_radius: g.survival.hunt_radius,
                starving_below: g.survival.starving_below,
                starving_radius: g.survival.starving_radius,
                defend_radius: g.survival.defend_radius,
                danger_health: g.survival.danger_health,
                spare_uses: g.survival.spare_uses,
                travel_reserve_digs: g.survival.travel_reserve_digs,
                junk,
                stock_logs: g.survival.stock_logs,
                provision_ticks: g.survival.provision_ticks,
                portal_food: g.survival.portal_food,
                stairs_feet_dig: g.survival.stairs_feet_dig,
                escape_closes_window: g.survival.escape_closes_window,
                spare_log_reserve: g.survival.spare_log_reserve,
                hunt_water_cuts: g.survival.hunt_water_cuts,
                boxed_tunnels: g.survival.boxed_tunnels,
                craft_closes_window: g.survival.craft_closes_window,
                meat_stock: g.survival.meat_stock,
                kit_ingots: g.survival.kit_ingots,
                kit_shields: g.survival.kit_shields,
                kit_iron_pickaxe: g.survival.kit_iron_pickaxe,
                spare_pickaxes: g.survival.spare_pickaxes,
                never_fight,
                ranged,
                neutral,
                engage_health: g.survival.engage_health,
                ranged_radius: g.survival.ranged_radius,
                shooter_patience: g.survival.shooter_patience,
                shooter_retreat_health: g.survival.shooter_retreat_health,
                fire_wall_blocks: g.survival.fire_wall_blocks,
                shooter_keep_off: g.survival.shooter_keep_off,
                shooter_dodge: g.survival.shooter_dodge,
                shooter_crit: g.survival.shooter_crit,
                flee_radius: g.survival.flee_radius,
                flee_clear: g.survival.flee_clear,
                retreat_returns: g.survival.retreat_returns, // strafe (70)
                away_run: g.survival.away_run,               // strafe (70)
                route_held_within: g.survival.route_held_within, // strafe (70)
                way_out_tries: g.survival.way_out_tries,     // strafe (70)
                way_out_ticks: g.survival.way_out_ticks,     // strafe (70)
                creeper_pace: g.survival.creeper_pace,       // strafe (70)
                fuse_range: g.survival.fuse_range,           // strafe (70)
                retreat_stall_ticks: g.survival.retreat_stall_ticks, // strafe (70): wall L6
                retreat_stall_gain: g.survival.retreat_stall_gain, // strafe (70): wall L6
                standoff_ticks: g.survival.standoff_ticks,   // #178
                standoff_min: g.survival.standoff_min,       // #178
                travel_health: g.survival.travel_health,
                pickaxe_reserve: g.survival.pickaxe_reserve,
                forest_wait_ticks: g.survival.forest_wait_ticks,
                travel_way: g.survival.travel_way.clone(),
                valley_wait_ticks: g.survival.valley_wait_ticks,
                // >>> 76 (volley)
                bow_shoot: g.survival.bow_shoot,
                bow_answer: g.survival.bow_answer,
                bow_answer_min: g.survival.bow_answer_min,
                bow_min_uses: g.survival.bow_min_uses,
                volley_misses: g.survival.volley_misses,
                volley_max_range: g.survival.volley_max_range,
                volley_pick_radius: g.survival.volley_pick_radius,
                shot_only: g
                    .survival
                    .shot_only
                    .iter()
                    .map(entity)
                    .collect::<Result<_, _>>()?,
                shot_only_max_range: g.survival.shot_only_max_range,
                // <<< 76
                rods_wanted: crate::RODS_WANTED,
            },
            base: g.base.clone(),
            // >>> overland and stronghold (Q4)
            overland: g.overland.clone(),
            stronghold: g.stronghold.clone(),
            // <<< overland and stronghold
            // >>> home
            home: g.home.clone(),
            // <<< home
            // >>> Q6
            portal_way: g.portal_way.clone(),
            // <<< Q6
            // >>> Q11
            fortress_way: g.fortress_way.clone(),
            // <<< Q11
            // >>> G4
            fortress_search: g.fortress_search.clone(),
            tool_reserve: g.tool_reserve.clone(),
            boats: g.boats.clone(), // boats (73c)
            // <<< G4
            // >>> eyes
            eyes: g.eyes.clone(),
            // <<< eyes
            // >>> E2
            end_kit: g.end_kit.clone(),
            // <<< E2
        })
    }

    /// The goal row a `--goal` name puts in play.
    pub fn until(&self, name: &str) -> Option<&Row> {
        self.goals
            .iter()
            .find(|(_, u, _)| u.as_deref() == Some(name))
            .map(|(_, _, r)| r)
    }
}

/// What the planner decided for a goal.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice<'a> {
    /// The goal's provides are held.
    Done,
    /// Act on this producer row (its needs are met).
    Act(&'a Row),
    /// No producer can be done.
    Stuck,
}

/// One run's yield (the first thing it provides).
fn yield_of(row: &Row) -> i32 {
    row.provides.first().map_or(1, |(_, n)| *n)
}

/// clojurecraft's `producer-order`: the producer whose own needs the working counts cover most
/// first, then one that needs no table (all here fit the grid), then the larger yield. Ties keep
/// the producers' order (the table's rows, then the recipes in the generated order).
fn producer_order(counts: &Counts, row: &Row) -> (i32, i32) {
    let covered: i32 = row.needs.iter().map(|(k, _)| k.have(counts)).sum();
    (-covered, -yield_of(row))
}

struct Planner<'a> {
    table: &'a Table,
    /// Whether a block of a kind is remembered near (`make/near`): the world, read by the shell.
    near: &'a dyn Fn(data::BlockKind) -> bool,
    /// Whether a gather can be started now (a log with a way to it): the world, read by the
    /// shell; a spare is made by a gather only then (clojurecraft's `spare-worth?`).
    gather_now: bool,
    /// Worn tools held (fewer than `spare_uses` uses left): no spare, so a spare is counted
    /// without them (clojurecraft's `without-worn`; blaze wall 7).
    worn: Counts,
    /// Digs held are under the travel reserve: a spare's gather is worth it from anywhere, while
    /// the bot can still dig to the trees (clojurecraft's `tunnel-budget?`; blaze wall 7).
    low_on_digs: bool,
    /// Logs no spare crafts away (`spare_keeps_logs`). 0: none kept.
    log_reserve: i32,
}

/// The kept log reserve (docs/problems/lean-gate.md wall 8): is `row` a craft from logs that a
/// spare may not run, the logs held being at or under `reserve`? A need still takes them. The
/// 24-stick spare turned every log of the first stocking into sticks (race 51138046838: 64 kit
/// holders held a median 0 logs and 21 sticks at the kit), so the cast's log check sent 60 of
/// them back up for wood.
pub fn spare_keeps_logs(row: &Row, counts: &Counts, reserve: i32) -> bool {
    if reserve <= 0 || !matches!(row.act, Some(Act::Craft(_))) {
        return false;
    }
    let logs = data::generated::tags::item_tag("logs").unwrap_or(&[]);
    let from_logs = row
        .needs
        .iter()
        .any(|(k, _)| !k.items.is_empty() && k.items.iter().all(|i| logs.contains(i)));
    let held: i32 = logs
        .iter()
        .map(|k| counts.get(k).copied().unwrap_or(0))
        .sum();
    from_logs && held <= reserve
}

/// What fuel burns, in the order the smelt burns it: the `coals` tag then the `planks` tag,
/// each by name, each only where the game burns it (clojurecraft's `smelt/burn-order`).
pub fn burn_order() -> Vec<ItemKind> {
    ["coals", "planks"]
        .iter()
        .flat_map(|t| {
            let mut v: Vec<ItemKind> = data::generated::tags::item_tag(t)
                .unwrap_or(&[])
                .iter()
                .copied()
                .filter(|k| data::generated::fuel::fuel_ticks(*k).is_some())
                .collect();
            v.sort_by_key(|k| k.name().unwrap_or_default());
            v
        })
        .collect()
}

/// Sticks kept for tool handles; sticks over this burn, last (ruststeve, not clojurecraft: its
/// 24-stick spare turned the kit's logs into sticks before any smelt, leaving bots with raw iron,
/// no coal, no planks and twenty sticks: docs/problems/iron-kit.md wall 12). Two: one
/// pickaxe's handle (a reserve of 8 kept a bot with 7 sticks from its last smelt: wall 20).
pub const STICK_RESERVE: i32 = 2;

fn burn_ticks(item: ItemKind) -> i32 {
    data::generated::fuel::fuel_ticks(item)
        .and_then(|t| i32::try_from(t).ok())
        .unwrap_or(0)
}

/// `burn`: the counts with the fuel that burns `ticks` taken out in burn order, whole items
/// only, and the ticks it could not cover.
fn burn(counts: &Counts, ticks: i32) -> (Counts, i32) {
    let mut c = counts.clone();
    let mut left = ticks;
    for k in burn_order() {
        if left <= 0 {
            break;
        }
        let held = c.get(&k).copied().unwrap_or(0);
        if held <= 0 {
            continue;
        }
        let b = burn_ticks(k).max(1);
        let take = held.min((left + b - 1) / b);
        c.insert(k, held - take);
        left -= take * b;
    }
    let sticks = c.get(&ItemKind::Stick).copied().unwrap_or(0);
    if left > 0 && sticks > STICK_RESERVE {
        let b = burn_ticks(ItemKind::Stick).max(1);
        let take = (sticks - STICK_RESERVE).min((left + b - 1) / b);
        c.insert(ItemKind::Stick, sticks - take);
        left -= take * b;
    }
    (c, left.max(0))
}

/// Planks a log crafts into, and logs never counted as fuel (the sticks and table a new pickaxe
/// needs) (clojurecraft's `planks-per-log`, `log-reserve`).
const PLANKS_PER_LOG: i32 = 4;
const LOG_RESERVE: i32 = 1;

/// `wood-covers?`: do the logs held, but the reserve, make the planks that burn `ticks`?
fn wood_covers(counts: &Counts, ticks: i32) -> bool {
    let plank = burn_ticks(ItemKind::OakPlanks).max(1);
    let planks = (ticks + plank - 1) / plank;
    let logs: i32 = data::generated::tags::item_tag("logs")
        .unwrap_or(&[])
        .iter()
        .map(|k| counts.get(k).copied().unwrap_or(0))
        .sum();
    logs - LOG_RESERVE >= (planks + PLANKS_PER_LOG - 1) / PLANKS_PER_LOG
}

type Resolved<'a> = (Counts, Option<Result<&'a Row, ()>>);

impl<'a> Planner<'a> {
    /// `resolve-row`: try to get `times` runs of a row done: `None` when its needs are met (act
    /// on it), `Some(Ok(row))` a producer further down to act on, `Some(Err(()))` stuck.
    /// What a row holds, resolved once and handed back unconsumed (`resolve-holds`), then its
    /// spares (`resolve-spares`): one more than it holds, counted without worn tools, planned
    /// only when the producer is worth it now (never a mine; a gather only with a log to start
    /// on, or when low on digs). `None` when the row keeps all it should.
    fn keep(
        &self,
        counts: &Counts,
        row: &'a Row,
        path: &[Vec<ItemKind>],
        short: &mut Vec<Short>,
    ) -> Option<Result<&'a Row, ()>> {
        for (k, n) in &row.holds {
            if let (_, Some(r)) = self.resolve_need(counts.clone(), k, *n, path, short) {
                return Some(r);
            }
        }
        for (k, n) in &row.spares {
            let held = row
                .holds
                .iter()
                .find(|(h, _)| h.key == k.key)
                .map_or(0, |(_, m)| *m);
            let unworn = without(counts, &self.worn);
            let mark = short.len();
            if let (_, Some(Ok(r))) = self.resolve_need(unworn, k, n + held, path, short) {
                let worth = match r.act {
                    Some(Act::Mine { .. } | Act::Scoop) => false,
                    Some(Act::Gather) => self.gather_now || self.low_on_digs,
                    Some(Act::Place(_) | Act::Craft(_) | Act::Smelt(_) | Act::Redig(_)) | None => {
                        true
                    }
                };
                if worth && !spare_keeps_logs(r, counts, self.log_reserve) {
                    return Some(Ok(r));
                }
            }
            // A spare not planned is no want.
            short.truncate(mark);
        }
        None
    }

    fn resolve_row(
        &self,
        counts: Counts,
        row: &'a Row,
        times: i32,
        path: &[Vec<ItemKind>],
        short: &mut Vec<Short>,
    ) -> Resolved<'a> {
        let mark = short.len();
        if let Some(r) = self.keep(&counts, row, path, short) {
            if r.is_err() {
                short.truncate(mark);
            }
            return (counts, Some(r));
        }
        let mut c = counts.clone();
        for (k, n) in &row.needs {
            let (c2, a) = self.resolve_need(c, k, n * times, path, short);
            match a {
                Some(Err(())) => {
                    short.truncate(mark);
                    return (counts, Some(Err(())));
                }
                Some(Ok(r)) => return (c2, Some(Ok(r))),
                None => c = c2,
            }
        }
        (c, Some(Ok(row)))
    }

    /// `craft-now`: a craft asked for n > 1 runs that would first send the bot elsewhere, but one
    /// run of which can be made from what is held: craft that now.
    fn craft_now(
        &self,
        counts: &Counts,
        row: &'a Row,
        n: i32,
        action: &'a Row,
        path: &[Vec<ItemKind>],
    ) -> Option<(Counts, &'a Row)> {
        if !matches!(row.act, Some(Act::Craft(_))) || n <= 1 || std::ptr::eq(action, row) {
            return None;
        }
        // Its wants are those of the first run, which the caller takes instead of n runs'.
        let mut once = Vec::new();
        match self.resolve_row(counts.clone(), row, 1, path, &mut once) {
            (c, Some(Ok(a))) if std::ptr::eq(a, row) => Some((c, a)),
            _ => None,
        }
    }

    /// `first-resolved`: the first of the rows that can be done its number of times.
    fn first_resolved(
        &self,
        counts: Counts,
        rows: &[&'a Row],
        missing: i32,
        path: &[Vec<ItemKind>],
        short: &mut Vec<Short>,
    ) -> Resolved<'a> {
        let mark = short.len();
        for row in rows {
            let n = (missing + yield_of(row) - 1) / yield_of(row).max(1);
            if let (c, Some(Ok(a))) = self.resolve_row(counts.clone(), row, n, path, short) {
                if let Some((c1, a1)) = self.craft_now(&counts, row, n, a, path) {
                    // One run is made from what is held: nothing under it is short.
                    short.truncate(mark);
                    return (c1, Some(Ok(a1)));
                }
                return (c, Some(Ok(a)));
            }
            // A producer skipped: its wants are not the plan's.
            short.truncate(mark);
        }
        (counts, Some(Err(())))
    }

    /// `resolve-fuel-need`: met when the fuel held burns n ticks (taken out as the smelt burns
    /// it); else the rest is planned from coal, then planks, planks first when the logs held
    /// cover them (`wood-covers?`).
    fn resolve_fuel(
        &self,
        counts: Counts,
        n: i32,
        path: &[Vec<ItemKind>],
        short: &mut Vec<Short>,
    ) -> Resolved<'a> {
        let (c, left) = burn(&counts, n);
        if left <= 0 {
            return (c, None);
        }
        let mark = short.len();
        short.push(Short {
            key: "fuel:ticks".to_owned(),
            items: Vec::new(),
            n: left,
        });
        let coal = (Need::parse("item:coal"), burn_ticks(ItemKind::Coal));
        let planks = (Need::parse("tag:planks"), burn_ticks(ItemKind::OakPlanks));
        let sources = if wood_covers(&c, left) {
            [planks, coal]
        } else {
            [coal, planks]
        };
        for (k, b) in sources {
            let Some(k) = k else { continue };
            let b = b.max(1);
            let source = short.len();
            match self.resolve_need(c.clone(), &k, (left + b - 1) / b, path, short) {
                (_, Some(Err(()))) => short.truncate(source),
                done => return done,
            }
        }
        short.truncate(mark);
        (counts, Some(Err(())))
    }

    /// `resolve-item-need`: met (`None`, the items consumed) when the counts hold n; else what is
    /// held is consumed and the producers of the rest tried in `producer_order`.
    fn resolve_need(
        &self,
        counts: Counts,
        k: &Need,
        n: i32,
        path: &[Vec<ItemKind>],
        short: &mut Vec<Short>,
    ) -> Resolved<'a> {
        if k.fuel {
            return self.resolve_fuel(counts, n, path, short);
        }
        if let Some(b) = k.block {
            // `resolve-block-need`: met when one is remembered near, else the first producer that
            // provides it and can be done once.
            if (self.near)(b) {
                return (counts, None);
            }
            let rows: Vec<&'a Row> = self
                .table
                .producers
                .iter()
                .filter(|r| r.provides.iter().any(|(p, _)| p.block == Some(b)))
                .collect();
            return self.first_resolved(counts, &rows, 1, path, short);
        }
        let h = k.have(&counts);
        if h >= n {
            return (k.consume(&counts, n), None);
        }
        let cycle = path
            .iter()
            .any(|above| above.iter().any(|i| k.items.contains(i)));
        if path.len() > MAX_DEPTH || cycle {
            return (counts, Some(Err(())));
        }
        let counts = k.consume(&counts, h);
        let mut rows: Vec<&'a Row> = Vec::new();
        for item in &k.items {
            for r in &self.table.producers {
                let provides = r.provides.iter().any(|(p, _)| p.items.contains(item));
                if provides && !rows.iter().any(|x| std::ptr::eq(*x, r)) {
                    rows.push(r);
                }
            }
        }
        rows.sort_by_key(|r| producer_order(&counts, r));
        let mut deeper = path.to_vec();
        deeper.push(k.items.clone());
        let mark = short.len();
        short.push(Short {
            key: k.key.clone(),
            items: k.items.clone(),
            n: n - h,
        });
        let r = self.first_resolved(counts, &rows, n - h, &deeper, short);
        if matches!(r.1, Some(Err(()))) {
            short.truncate(mark);
        }
        r
    }
}

/// The act for a goal from what is held: re-derived each tick, nothing stored.
pub fn make<'a>(
    table: &'a Table,
    counts: &Counts,
    near: &'a dyn Fn(data::BlockKind) -> bool,
    goal: &'a Row,
) -> Choice<'a> {
    make_with(table, counts, near, false, goal)
}

/// `make`, told whether a gather can be started now (for spares, issue 13b).
pub fn make_with<'a>(
    table: &'a Table,
    counts: &Counts,
    near: &'a dyn Fn(data::BlockKind) -> bool,
    gather_now: bool,
    goal: &'a Row,
) -> Choice<'a> {
    make_with_wear(table, counts, near, gather_now, &Wear::default(), goal)
}

/// What the held tools have left, for the needs planner (blaze wall 7).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wear {
    /// Tools held with fewer than `spare_uses` uses left, by item.
    pub worn: Counts,
    /// The digs held are under `travel_reserve_digs`.
    pub low_on_digs: bool,
    /// Logs no spare crafts away (`spare_keeps_logs`). 0: none kept.
    pub log_reserve: i32,
}

/// `counts` less the worn tools: what a spare is counted from.
pub fn without(counts: &Counts, worn: &Counts) -> Counts {
    let mut c = counts.clone();
    for (k, n) in worn {
        if let Some(v) = c.get_mut(k) {
            *v = (*v - n).max(0);
        }
    }
    c
}

/// `make_with`, knowing the held tools' wear.
pub fn make_with_wear<'a>(
    table: &'a Table,
    counts: &Counts,
    near: &'a dyn Fn(data::BlockKind) -> bool,
    gather_now: bool,
    wear: &Wear,
    goal: &'a Row,
) -> Choice<'a> {
    make_traced(table, counts, near, gather_now, wear, goal).0
}

/// An item need the plan meets by a producer, not from what is held (issue 77, the ledger's
/// `want` line): its key, its items (none for fuel), and how many are short.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Short {
    pub key: String,
    pub items: Vec<ItemKind>,
    pub n: i32,
}

/// `make_with_wear`, with the needs short on the way to the choice: every item need the chosen
/// path meets from a producer, outermost first. A producer skipped, a spare not planned and a
/// branch that failed leave none. A stuck choice keeps those of the last need tried.
pub fn make_traced<'a>(
    table: &'a Table,
    counts: &Counts,
    near: &'a dyn Fn(data::BlockKind) -> bool,
    gather_now: bool,
    wear: &Wear,
    goal: &'a Row,
) -> (Choice<'a>, Vec<Short>) {
    let p = Planner {
        table,
        near,
        gather_now,
        worn: wear.worn.clone(),
        low_on_digs: wear.low_on_digs,
        log_reserve: wear.log_reserve,
    };
    let mut short = Vec::new();
    let mut c = counts.clone();
    for (k, n) in goal.provides.iter().chain(&goal.needs) {
        match p.resolve_need(c, k, *n, &[], &mut short) {
            (_, Some(Ok(row))) => return (Choice::Act(row), short),
            (_, Some(Err(()))) => return (Choice::Stuck, short),
            (c2, None) => c = c2,
        }
    }
    (Choice::Done, short)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Table {
        let g = Goals {
            goal: vec![
                GoalRow {
                    id: "kit".to_owned(),
                    priority: 2,
                    until: Some("table".to_owned()),
                    doc: String::new(),
                    needs: Vec::new(),
                    provides: vec![
                        ("item:stick".to_owned(), 4),
                        ("item:crafting_table".to_owned(), 1),
                    ],
                    act: None,
                    holds: Vec::new(),
                    blocks: Vec::new(),
                    spares: Vec::new(),
                    wants: Vec::new(),
                    depth: None,
                },
                GoalRow {
                    id: "gather".to_owned(),
                    priority: 10,
                    until: None,
                    doc: String::new(),
                    needs: Vec::new(),
                    provides: vec![("tag:logs".to_owned(), 1)],
                    act: Some("gather".to_owned()),
                    holds: Vec::new(),
                    blocks: Vec::new(),
                    spares: Vec::new(),
                    wants: Vec::new(),
                    depth: None,
                },
            ],
            always: Vec::new(),
            survival: Survival::default(),
            pearls: crate::pearls::PearlRules::default(),
            // >>> barter (82)
            barter: crate::barter::BarterRules::default(),
            // <<< barter
            base: crate::base::Base::default(),
            overland: crate::overland::OverlandRules::default(),
            stronghold: crate::stronghold::StrongholdRules::default(),
            home: crate::home::HomeRules::default(),
            portal_way: crate::portal_way::WayRules::default(),
            fortress_way: crate::fortress_way::FortressRules::default(),
            fortress_search: crate::fortress_search::SearchRules::default(),
            tool_reserve: crate::reserve::ReserveRules::default(),
            boats: crate::boat_leg::BoatRules::default(),
            eyes: crate::eyes::EyeRules::default(),
            end_kit: crate::end_portal::EndKitRules::default(),
        };
        Table::new(&g).unwrap()
    }

    fn choice(held: &[(ItemKind, i32)]) -> String {
        let t = table();
        let goal = t.until("table").unwrap();
        let counts: Counts = held.iter().copied().collect();
        match make(&t, &counts, &|_| false, goal) {
            Choice::Done => "done".to_owned(),
            Choice::Act(r) => r.id.clone(),
            Choice::Stuck => "stuck".to_owned(),
        }
    }

    #[test]
    fn the_kit_from_nothing_gathers() {
        assert_eq!(choice(&[]), "gather");
    }

    #[test]
    fn a_log_becomes_planks_then_sticks_then_a_table() {
        assert_eq!(choice(&[(ItemKind::OakLog, 1)]), "craft:oak_planks");
        assert_eq!(choice(&[(ItemKind::OakPlanks, 4)]), "craft:stick");
        // Sticks first: with two planks left and four sticks held, the table wants four planks.
        assert_eq!(
            choice(&[(ItemKind::OakPlanks, 2), (ItemKind::Stick, 4)]),
            "gather"
        );
        assert_eq!(
            choice(&[
                (ItemKind::OakPlanks, 2),
                (ItemKind::Stick, 4),
                (ItemKind::OakLog, 1)
            ]),
            "craft:oak_planks"
        );
        assert_eq!(
            choice(&[(ItemKind::OakPlanks, 6), (ItemKind::Stick, 4)]),
            "craft:crafting_table"
        );
        assert_eq!(
            choice(&[(ItemKind::Stick, 4), (ItemKind::CraftingTable, 1)]),
            "done"
        );
    }
}
