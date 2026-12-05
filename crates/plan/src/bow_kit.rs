//! The pre-Nether bow kit (issue 76, docs/problems/bow-mobs.md walls 1 and 4): no `fortress`
//! snapshot held a bow, arrows, string or feathers (probe 46171938966), and the bow kit was made
//! only in the end kit, after the Nether. So the race's second surface phase (`Plan::clean_flow`,
//! the kit held, under the open sky) makes a bow and arrows before the bot counts as `ready`.
//!
//! String is the bottleneck (wall 4: in races 46185738159 and 46185740825 no bot made a bow; 8
//! ended the kit after 12 walks with 0 string, 4 ended it at dusk). So string comes from four
//! sources, each counted:
//! - **pickup**: string lying within `pick_radius` (a spider killed by the defend, a hunt or the
//!   kit) is picked up from anywhere before the Nether (`Plan::bow_kit_string_step`, called when
//!   the race chooses its next task), only on a found route, with no hostile near and the health
//!   over `danger_health`;
//! - **day hunt**: a spider or cave spider seen within `radius`, over `danger_health`;
//! - **night hunt**: by night a spider is hunted only with the iron armour worn, the health over
//!   `danger_health` and no never-fought kind (a creeper) within `flee_radius`; when a guard
//!   fails, or no spider is in reach, the night is sat out in a hut (`Plan::hut_step`, E8's hut),
//!   left by a dug wall cell when a spider shows with the guards good again, or at dawn;
//! - **cobweb**: a cobweb seen with a face to the air (`exposed_near`, the shared no X-ray
//!   helper) is cut with a sword held (1 string; by hand nothing drops, wall 5).
//!
//! The rest by day: what can be made is made first, through the end kit's row
//! (`end_portal::bow_row`, `Plan::kit_row_step`); feathers and flint lying are picked up; a chicken
//! seen is hunted for feathers; gravel seen exposed is cut for flint; with nothing in sight,
//! explore walks look further, up to `walks`.
//!
//! It ends (a note each time, with what is held, the ticks spent and the string by source): the
//! bow and `arrows` held; the bow and fewer arrows once nothing more is in reach; the clock; no
//! string source in sight for `string_wait` ticks; no hut for a night; or no more walks. A bot
//! resumed from a `ready` snapshot runs it too: the planner's state is not kept.

use data::{BlockKind, EntityKind, ItemKind};
use world::World;

use crate::end_portal::{self, RowStep};
use crate::path::{self, Cell, Goal};
use crate::walk::{Arrive, Walk};
use crate::{Aim, Plan, Task, craft};

/// The goal table's text: `[bow_kit]` is read from it (compiled in, no I/O).
pub const GOALS_TOML: &str = include_str!("../../../config/goals.toml");

/// The kit's numbers, `[bow_kit]` in config/goals.toml (each row's source is commented there).
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BowKitRules {
    pub on: bool,
    pub arrows: i32,
    pub ticks: u64,
    pub night_wait: u64,
    pub night_hunt: bool,
    pub string_wait: u64,
    pub huts: u32,
    pub radius: f64,
    pub pick_radius: f64,
    pub walks: u32,
    pub webs: u32,
    pub gravel_digs: u32,
    /// Expected string from one cobweb cut and one spider killed (wall 4b: the source is chosen
    /// by expected yield, from the jar's loot tables).
    pub web_yield: f64,
    pub spider_yield: f64,
    /// A cave spider this near a seen spawner counts as the spawner's (wall 4b).
    pub spawner_near: f64,
    /// After the give-up clock by day: the longest wait for dusk, and the night hunt's budget
    /// (wall 4c).
    pub dusk_wait: u64,
    pub night_budget: u64,
    /// Ticks the stairs take per block climbed, for the night wait's climb (wall 4c).
    pub climb_block_ticks: u64,
    // >>> string (4d): string taken off-task.
    /// A seen spider in the dark this near is hunted during any task (`Plan::string_hunt`).
    pub string_reach: f64,
    // <<< string
    // >>> spiders (76, wall 9): string taken before the iron armour.
    /// Without the iron armour worn, a lone seen spider (never a cave spider: poison) is taken
    /// off-task only with the health at or over this, a weapon whose fight leaves it over
    /// danger, and no other hostile seen within `string_crowd`. 0 keeps the armour a guard.
    pub string_health: f64,
    pub string_crowd: f64,
    /// A spider's hit and the ticks between its hits (`spider_fight_cost`).
    pub spider_hit: f64,
    pub spider_hit_ticks: f64,
    /// A seen spider with no walk to it is tunnelled toward (`Plan::string_tunnel`): at most
    /// this many stretches a run, and `string_tunnel_tries` a spider (wall 10).
    pub string_tunnels: u32,
    pub string_tunnel_tries: u32,
    /// Wall 13: ticks "no bow on the way" holds before the bow is tried again, and the reach of a
    /// remembered table walked to for it.
    pub bow_retry: u64,
    pub bow_table_reach: f64,
    /// Wall 16: string hunts of one spider before it is left alone.
    pub string_hunt_tries: u32,
    /// Wall 17: no string hunt or tunnel toward a place with this many hostiles heard within
    /// `string_crowd` of it in the last `HEARD_CROWD_TICKS` (`heard_crowd`). 0 is off.
    pub string_heard_crowd: usize,
    /// Wall 18 (the readiness stock): an ended kit is begun again once before ready when this
    /// much string is held, or a bow short of `arrows`, with `ready_bow_ticks` for its clock
    /// (`Plan::bow_kit_reopen`). 0 is off.
    pub ready_string: i32,
    pub ready_bow_ticks: u64,
    // <<< spiders
    /// Acts begun at most to make a stone sword by a seen cobweb (wall 5).
    pub web_sword_acts: u32,
    /// Acts begun at most to make arrows on the way with a bow held (wall 7).
    pub arrow_acts: u32,
    // >>> supply (76, walls 24 to 26): the bow and arrows into the readiness stock.
    /// Wall 24: no string hunt or tunnel cuts a running craft. Wall 25: arrow acts are spent only
    /// with a table at hand (or wood for one), a remembered one walked to, and the acts begun
    /// again after `bow_retry`. Wall 26: a bow or arrows lying from a kill are picked up with no
    /// bow held. Off: as before the walls.
    pub supply: bool,
    // <<< supply
}

impl Default for BowKitRules {
    /// Off: a table without `[bow_kit]` makes no bow before the Nether.
    fn default() -> Self {
        Self {
            on: false,
            arrows: 16,
            ticks: 0,
            night_wait: 0,
            night_hunt: false,
            string_wait: 0,
            huts: 0,
            radius: 48.0,
            pick_radius: 24.0,
            walks: 0,
            webs: 0,
            gravel_digs: 0,
            web_yield: 1.0,
            spider_yield: 1.0,
            spawner_near: 8.0,
            dusk_wait: 0,
            night_budget: 0,
            climb_block_ticks: 90,
            string_reach: 0.0,
            string_health: 0.0,
            string_crowd: 16.0,
            spider_hit: 2.0,
            spider_hit_ticks: 20.0,
            string_tunnels: 0,
            string_tunnel_tries: 0,
            bow_retry: u64::MAX,
            string_hunt_tries: 3,
            string_heard_crowd: 0,
            ready_string: 0,
            ready_bow_ticks: 0,
            bow_table_reach: 0.0,
            web_sword_acts: 0,
            arrow_acts: 0,
            supply: false,
        }
    }
}

#[derive(serde::Deserialize)]
struct File {
    #[serde(default)]
    bow_kit: BowKitRules,
}

/// `[bow_kit]` from the goal table's text; off when absent or unreadable.
pub fn parse(text: &str) -> Result<BowKitRules, String> {
    toml::from_str::<File>(text)
        .map(|f| f.bow_kit)
        .map_err(|e| e.to_string())
}

/// Where a string came from (wall 4): the task begun last before the string held went up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Source {
    /// String lying, walked to (a kill's drop).
    Pickup,
    /// A cobweb cut.
    Cobweb,
    /// A spider hunted by day.
    DayHunt,
    /// A spider hunted by night.
    NightHunt,
}

/// String gained, by source; `other` is string gained with no kit task begun before it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BySource {
    pub pickup: u32,
    pub cobweb: u32,
    pub day_hunt: u32,
    pub night_hunt: u32,
    pub other: u32,
}

impl BySource {
    pub fn text(&self) -> String {
        format!(
            "string by source: pickup {}, cobweb {}, day hunt {}, night hunt {}, other {}",
            self.pickup, self.cobweb, self.day_hunt, self.night_hunt, self.other
        )
    }
}

/// The kit's state across ticks (`Plan::bow_kit`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BowKitState {
    /// The tick the kit began, and the tick it ended (with why).
    pub begun: Option<u64>,
    pub ended: Option<u64>,
    pub why: Option<String>,
    /// The night's start while the kit sits one out (`night_hunt` off).
    pub night_since: Option<u64>,
    /// Explore walks, cobwebs and gravel tried.
    pub walks: u32,
    pub webs: u32,
    pub gravel_digs: u32,
    /// The last "row over" said, so it is noted once.
    pub row_said: Option<String>,
    /// The last tick a string source was in sight (the give-up clock, `string_wait`).
    pub string_seen_at: Option<u64>,
    /// The tick the kit's last hut was begun, and the huts begun.
    pub hut_at: Option<u64>,
    pub huts: u32,
    /// The string held at the last look, the source of the last task begun, and the gains.
    pub last_string: Option<i32>,
    pub last_source: Option<Source>,
    pub by_source: BySource,
    /// Times the pre-Nether string pickup (`bow_kit_string_step`) began a walk.
    pub pickups: u32,
    /// Night hunts begun.
    pub night_hunts: u32,
    /// The kit is waiting under ground with nothing in sight (noted once a pause, wall 4b).
    pub paused: bool,
    /// String sources chosen by rank (wall 4b), each noted with its expected yield.
    pub picks: u32,
    /// The tick the give-up clock ran out by day and the kit began waiting for the night, and
    /// the tick that night's hunt began (wall 4c).
    pub night_from: Option<u64>,
    pub night_begun: Option<u64>,
    /// Under ground with no hut when the dark came: the climb refused until dawn (wall 4c).
    pub night_up_refused: bool,
    /// The dark seen since the refusal: the next light is the dawn that ends the kit.
    pub refused_dark: bool,
    /// The feet height last seen under the open sky (kept for the record; the climb's eta reads
    /// the column as seen, `column_up`), and whether the night wait's climb from under ground was
    /// begun (noted once).
    pub sky_y: Option<i32>,
    pub climb_noted: bool,
    /// The last dig the night wait held back (noted once a cell, wall 4c fault 1).
    pub held_dig: Option<Cell>,
    // >>> string (4d, docs/problems/bow-mobs.md): seen spiders, retargets, holding ground.
    /// The prey of the kit's last hunt, and the hunts begun after one ended without it.
    pub hunted: Option<(i32, EntityKind)>,
    pub retargets: u32,
    /// Holding ground by night (noted once a stand), the stands begun, and the hut last left
    /// to hold ground (its `hut_at`), with the huts left.
    pub holding: bool,
    pub holds: u32,
    pub left_hut: Option<u64>,
    pub hut_exits: u32,
    /// Explore walks asked for and not found (race 46834676968: twelve failed asks ended three
    /// kits "no more walks" by day, about 1,500 ticks in, with no walk made).
    pub walk_fails: u32,
    /// Spiders hunted off-task (`Plan::string_hunt`), and whether the day's wait handed the
    /// run back (noted once).
    pub off_task: u32,
    pub day_free: bool,
    // <<< string
    /// Cobwebs seen with no sword held (noted once a cell), the acts begun toward a stone sword
    /// by one, and why no sword is made there (noted once a reason), wall 5.
    pub web_bare: Vec<Cell>,
    pub web_sword_acts: u32,
    pub web_sword_said: Option<String>,
    /// Arrow-making acts begun on the way with a bow held (wall 7).
    pub arrow_acts: u32,
    /// Spiders in string reach refused by the unarmoured guard (noted once each), and spiders
    /// taken off-task without the iron armour (wall 9).
    pub string_refused: Vec<i32>,
    pub unarmoured: u32,
    /// Tunnel stretches begun toward seen spiders with no walk to them, the stretches by spider,
    /// and the start tick of the last one (its `Stairs::started`), wall 10.
    pub tunnels: u32,
    pub tunnel_tries: Vec<(i32, u32)>,
    pub tunnel_at: Option<u64>,
    /// Spiders in string reach passed by a gate (not dark, unseen, the armour's guards), noted
    /// once each (wall 11).
    pub string_passed: Vec<i32>,
    /// When "no bow on the way" was last said, and the walks begun to a table for the bow (wall
    /// 13).
    pub bow_over_at: Option<u64>,
    pub table_walks: u32,
    /// Wall 15: a spider heard and none seen (its sound's tick, place, distance), set by
    /// `string_chance`; the newest sound tick acted on; the tunnels begun toward heard spiders.
    pub heard: Option<(u64, [f64; 3], f64)>,
    pub heard_used: Option<u64>,
    pub heard_tunnels: u32,
    /// String hunts begun by spider (wall 16).
    pub hunt_tries: Vec<(i32, u32)>,
    /// String hunts and tunnels refused for a crowd heard about them (wall 17).
    pub crowd_refused: u32,
    /// The kit begun again before ready with string held (wall 18), once a run.
    pub reopened: bool,
    // >>> supply (76, walls 24 to 26)
    /// Wall 24: the craft start ticks a string hunt waited for (noted once each).
    pub craft_waits: Vec<u64>,
    /// Wall 25: the tick the arrow acts ran out (they begin again after `bow_retry`), the times
    /// they began again, the arrow crafts held for a table (noted once a wait), and the walks
    /// begun to a remembered table for arrows.
    pub arrows_over_at: Option<u64>,
    pub arrows_again: u32,
    pub arrow_table_wait: bool,
    pub arrow_table_walks: u32,
    /// Wall 26: bows and arrows lying walked to with no bow held.
    pub drop_picks: u32,
    /// Wall 27: the tick the night at the ready gate took the kit up (once a run).
    pub ready_night: Option<u64>,
    // <<< supply
    #[serde(skip)]
    pub rules: Option<BowKitRules>,
}

impl BowKitState {
    /// The ticks the kit spent on the overworld: from its start to its end (or `now`).
    pub fn spent(&self, now: u64) -> u64 {
        self.begun
            .map_or(0, |b| self.ended.unwrap_or(now).saturating_sub(b))
    }

    /// The string held now: a rise since the last look is credited to the last source.
    pub fn credit(&mut self, string: i32) {
        if let Some(last) = self.last_string
            && string > last
        {
            let gain = u32::try_from(string - last).unwrap_or(0);
            let b = &mut self.by_source;
            match self.last_source {
                Some(Source::Pickup) => b.pickup += gain,
                Some(Source::Cobweb) => b.cobweb += gain,
                Some(Source::DayHunt) => b.day_hunt += gain,
                Some(Source::NightHunt) => b.night_hunt += gain,
                None => b.other += gain,
            }
        }
        self.last_string = Some(string);
    }
}

/// What the kit still wants, from what is held. Pure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wants {
    pub string: bool,
    pub feathers: bool,
    pub flint: bool,
}

/// Held: the bow, arrows, string, feathers, flint, gravel.
pub fn wants(
    r: &BowKitRules,
    bow: bool,
    arrows: i32,
    string: i32,
    feathers: i32,
    flint: i32,
    gravel: i32,
) -> Wants {
    // One flint, one stick and one feather make 4 arrows (the arrow recipe).
    let sets = ((r.arrows - arrows).max(0) + 3) / 4;
    Wants {
        string: !bow && string < 3,
        feathers: feathers < sets,
        flint: sets > 0 && feathers > 0 && flint + gravel == 0,
    }
}

impl Wants {
    pub fn any(self) -> bool {
        self.string || self.feathers || self.flint
    }

    const STRING: Wants = Wants {
        string: true,
        feathers: false,
        flint: false,
    };
}

/// A kind of string source, in the order the kit takes them (wall 4b): cobwebs first (a sure
/// string each, no fight; the win line's string came from the stronghold's), then cave spiders
/// by a seen spawner (it keeps making them), then any other spider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StringClass {
    Cobweb,
    SpawnerCaveSpider,
    Spider,
}

/// One string source seen, with its expected yield (`rank_string`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StringPick {
    pub class: StringClass,
    /// The string expected from this source and its kind seen with it: a cobweb counts every
    /// web seen, a spawner's cave spider every cave spider by that spawner; capped at the need.
    pub expected: f64,
    pub dist: f64,
    /// The cobweb's cell, or the spider's feet cell.
    pub cell: Cell,
    /// The spider's entity id; `None` for a cobweb.
    pub id: Option<i32>,
    pub kind: Option<EntityKind>,
}

/// The string sources seen, best first (wall 4b): by class (`StringClass`), then the larger
/// expected yield, then the nearer, then the cell. Pure: only what is passed in, which the caller
/// takes from what was seen (cobwebs and spawners with a face to the air: no X-ray).
/// `webs`: exposed cobwebs not refused, with their distance; `spawners`: exposed spawners;
/// `spiders`: (id, kind, position, distance) of live spiders and cave spiders not refused.
pub fn rank_string(
    r: &BowKitRules,
    need: i32,
    webs: &[(Cell, f64)],
    spawners: &[Cell],
    spiders: &[(i32, EntityKind, [f64; 3], f64)],
) -> Vec<StringPick> {
    let need = f64::from(need.max(0));
    let cap = |x: f64| x.min(need);
    let web_all = cap(r.web_yield * webs.len() as f64);
    let by_spawner = |p: [f64; 3]| {
        spawners.iter().copied().find(|s| {
            let c = [
                f64::from(s.0) + 0.5,
                f64::from(s.1) + 0.5,
                f64::from(s.2) + 0.5,
            ];
            dist(c, p) <= r.spawner_near
        })
    };
    let mut picks: Vec<StringPick> = webs
        .iter()
        .map(|(c, d)| StringPick {
            class: StringClass::Cobweb,
            expected: web_all,
            dist: *d,
            cell: *c,
            id: None,
            kind: None,
        })
        .collect();
    for (id, kind, p, d) in spiders {
        let spawner = (*kind == EntityKind::CaveSpider)
            .then(|| by_spawner(*p))
            .flatten();
        let (class, expected) = match spawner {
            Some(s) => {
                let mates = spiders
                    .iter()
                    .filter(|x| x.1 == EntityKind::CaveSpider && by_spawner(x.2) == Some(s))
                    .count();
                (
                    StringClass::SpawnerCaveSpider,
                    cap(r.spider_yield * mates as f64),
                )
            }
            None => (StringClass::Spider, cap(r.spider_yield)),
        };
        picks.push(StringPick {
            class,
            expected,
            dist: *d,
            cell: path::feet_cell(*p),
            id: Some(*id),
            kind: Some(*kind),
        });
    }
    picks.sort_by(|a, b| {
        a.class
            .cmp(&b.class)
            .then(b.expected.total_cmp(&a.expected))
            .then(a.dist.total_cmp(&b.dist))
            .then(a.cell.cmp(&b.cell))
    });
    picks
}

/// The feathers the arrows are planned from (wall 4b): no more than the flint and gravel held,
/// so a row with one gravel asks for one flint (redug from it) rather than more gravel mined
/// ("dig-gravel would be a trip", race 46199999350 lane 0).
pub fn fed_feathers(feathers: i32, flint: i32, gravel: i32) -> i32 {
    feathers.min(flint + gravel).max(0)
}

/// The night hunt's guards (wall 4): the iron helmet, chestplate and leggings worn (armour slots
/// 5 to 7), the health over `danger_health`, and no never-fought kind within `flee_radius`. The
/// first guard that fails, or `None`.
pub fn night_guard(w: &World, rules: &crate::make::SurvivalRules) -> Option<String> {
    if !iron_worn(w) {
        return Some("the iron armour not worn".to_owned());
    }
    flee_guard(w, rules)
}

/// The iron helmet, chestplate and leggings worn (armour slots 5 to 7).
pub fn iron_worn(w: &World) -> bool {
    [
        (5, ItemKind::IronHelmet),
        (6, ItemKind::IronChestplate),
        (7, ItemKind::IronLeggings),
    ]
    .iter()
    .all(|(s, k)| w.inventory.slots.get(s).is_some_and(|x| x.0 == *k))
}

// >>> spiders (76, wall 9)
/// The damage a spider fight costs with the hardest-hitting item held (`hunt::weapon`): the swings
/// to take the spider's health, their ticks at the item's attack speed (20 / (4 + speed)), and the
/// spider's hits in that time. `None` with no weapon held. From the 26.1.2 jar's item
/// components (a hit is 1 + the attack damage modifier), the spider's max health from its mob row,
/// and `spider_hit`, `spider_hit_ticks`.
pub fn spider_fight_cost(w: &World, r: &BowKitRules) -> Option<(ItemKind, f64)> {
    let k = crate::hunt::weapon(w)?;
    let wp = data::generated::item_props::weapon_of(k)?;
    let health = data::generated::mobs::MOBS
        .iter()
        .find(|m| m.entity == EntityKind::Spider)
        .map_or(16.0, |m| m.max_health);
    let hits = (health / (1.0 + wp.damage)).ceil();
    let ticks = hits * 20.0 / (4.0 + wp.speed).max(0.1);
    Some((k, (ticks / r.spider_hit_ticks).ceil() * r.spider_hit))
}

/// The guard for a spider taken without the iron armour (wall 9): `string_health` set, the health
/// at or over it, a weapon held whose fight (`spider_fight_cost`) leaves the health over
/// `danger_health`, and no never-fought kind within `flee_radius`. The first that fails, or
/// `None`. The lone-spider check is the caller's.
pub fn unarmoured_guard(
    w: &World,
    rules: &crate::make::SurvivalRules,
    r: &BowKitRules,
) -> Option<String> {
    if r.string_health <= 0.0 {
        return Some("the iron armour not worn".to_owned());
    }
    let health = f64::from(w.player.health.unwrap_or(0.0));
    if health < r.string_health {
        return Some(format!(
            "health {health} under {} without the iron armour",
            r.string_health
        ));
    }
    let Some((k, cost)) = spider_fight_cost(w, r) else {
        return Some("no weapon held".to_owned());
    };
    if health - cost <= f64::from(rules.danger_health) {
        return Some(format!(
            "a {k:?} fight costs {cost} of {health}, to danger {}",
            rules.danger_health
        ));
    }
    flee_guard(w, rules)
}
// <<< spiders

// >>> spiders (76, wall 15)
/// The newest spider sound (`entity.spider.*`, a cave spider's too: the jar gives both the same
/// sounds) heard within `string_reach` in the last `HEARD_FRESH` server ticks and after `used`:
/// (its tick, its place, how far).
pub fn heard_spider(
    w: &World,
    r: &BowKitRules,
    at: [f64; 3],
    used: Option<u64>,
) -> Option<(u64, [f64; 3], f64)> {
    let now = w.session.server_ticks;
    w.sounds
        .iter()
        .rev()
        .filter(|s| s.name.starts_with("entity.spider.") && used.is_none_or(|u| s.at_tick > u))
        .filter(|s| now.saturating_sub(s.at_tick) <= HEARD_FRESH)
        .filter_map(|s| s.pos.map(|p| (s.at_tick, p, dist(at, p))))
        .find(|x| x.2 <= r.string_reach)
}

/// A sound this many server ticks old is still where the spider is: a spider walks about 0.3
/// blocks a tick at most (the jar's spider movement speed 0.3), so 40 ticks is a cut toward
/// within its own follow range. A judgement.
pub const HEARD_FRESH: u64 = 40;
// <<< spiders

// >>> spiders (76, wall 17)
/// Sounds of the kinds that fight back, by name prefix (the jar's sound events; a cave spider
/// plays the spider's). Steps are left out: one walker's steps would count as a crowd.
const HOSTILE_SOUNDS: [&str; 9] = [
    "entity.zombie.",
    "entity.husk.",
    "entity.drowned.",
    "entity.zombie_villager.",
    "entity.skeleton.",
    "entity.stray.",
    "entity.spider.",
    "entity.creeper.",
    "entity.witch.",
];

/// Hostile sounds this many server ticks old still count toward a crowd: 5 s, about one
/// ambient call per mob (a mob's ambient sound plays every 80 ticks on average). A judgement.
pub const HEARD_CROWD_TICKS: u64 = 100;

/// Two hostile sounds this near are taken for one mob (a mob walks about 0.3 a tick; less in
/// a cave). A judgement.
const HEARD_SAME: f64 = 3.0;

/// The hostiles heard near `at` (within `string_crowd`) in the last `HEARD_CROWD_TICKS`:
/// sounds (no steps) clustered by place, `HEARD_SAME` apart.
pub fn heard_crowd(w: &World, r: &BowKitRules, at: [f64; 3]) -> usize {
    let now = w.session.server_ticks;
    w.sounds
        .iter()
        .rev()
        .filter(|s| now.saturating_sub(s.at_tick) <= HEARD_CROWD_TICKS)
        .filter(|s| !s.name.ends_with(".step"))
        .filter(|s| HOSTILE_SOUNDS.iter().any(|p| s.name.starts_with(p)))
        .filter_map(|s| s.pos)
        .filter(|p| dist(at, *p) <= r.string_crowd)
        .fold(Vec::<[f64; 3]>::new(), |mut seen, p| {
            if !seen.iter().any(|q| dist(*q, p) <= HEARD_SAME) {
                seen.push(p);
            }
            seen
        })
        .len()
}
// <<< spiders

/// The health over `danger_health` and no never-fought kind within `flee_radius`.
fn flee_guard(w: &World, rules: &crate::make::SurvivalRules) -> Option<String> {
    let health = w.player.health.unwrap_or(0.0);
    if health <= rules.danger_health {
        return Some(format!(
            "health {health} at or under danger {}",
            rules.danger_health
        ));
    }
    let Some(body) = w.body else {
        return Some("no body".to_owned());
    };
    w.entities
        .values()
        .filter(|e| !e.dead && rules.never_fight.contains(&e.kind))
        .map(|e| (e.kind, dist(body.pos, e.pos)))
        .filter(|x| x.1 <= rules.flee_radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, d)| {
            format!(
                "a {k:?} {d:.0} off, within flee radius {}",
                rules.flee_radius
            )
        })
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// The blocks up from the feet to stand on the bot's own column's top, as seen (wall 4c fault
/// 3): the column over the head up to `world::stage::SKY_CHECK` (the span `open_sky` judges),
/// leaves and logs counted as sky as there. 0 with nothing solid over the head; `None` when a
/// solid block up there is one no source sees (`seen::source`: no X-ray), the height unknown.
pub fn column_up(w: &World, feet: Cell) -> Option<i32> {
    let tree = |k: BlockKind| {
        ["leaves", "logs"]
            .iter()
            .filter_map(|t| data::generated::tags::block_tag(t))
            .any(|ks| ks.contains(&k))
    };
    let mut top: Option<i32> = None;
    for dy in 2..(2 + world::stage::SKY_CHECK) {
        let c: Cell = (feet.0, feet.1 + dy, feet.2);
        match w.block_at(world::BlockPos::new(c.0, c.1, c.2)) {
            None | Some(BlockKind::Air | BlockKind::CaveAir) => {}
            Some(k) if tree(k) => {}
            Some(_) => {
                crate::seen::source(w, c)?;
                top = Some(c.1);
            }
        }
    }
    Some(top.map_or(0, |t| t + 1 - feet.1))
}

fn centre(c: Cell) -> [f64; 3] {
    [
        f64::from(c.0) + 0.5,
        f64::from(c.1) + 0.5,
        f64::from(c.2) + 0.5,
    ]
}

/// Walled in: no side of the feet open at the feet and the head (a hut, or a nook in rock).
pub fn closed_in(w: &World) -> bool {
    let Some(body) = w.body else {
        return false;
    };
    let feet = path::feet_cell(body.pos);
    let mut cells = path::Cells::new(w);
    ![(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dz)| {
        let c = (feet.0 + dx, feet.1, feet.2 + dz);
        cells.at(c) == path::Class::Clear && cells.at((c.0, c.1 + 1, c.2)) == path::Class::Clear
    })
}

/// The kit in one line, for the notes: the end kit's line with the arrows wanted.
fn line(w: &World, r: &BowKitRules) -> String {
    format!("{} (arrows wanted {})", end_portal::bow_line(w), r.arrows)
}

/// The end kit's line alone.
fn line_short(w: &World) -> String {
    end_portal::bow_line(w)
}

/// `row_said` once the bow on the way is given up.
/// The row a stone sword by a seen cobweb is made from, where the bot stands (wall 5).
pub const WEB_SWORD_ROW: &str = "web-sword";

/// Whether a cobweb cut now drops its string: a held tool harvests it (the jar's cobweb needs the
/// correct tool, a sword or shears: `data::dig::harvests`) and is not shears, which drop the
/// cobweb itself (loot_table/blocks/cobweb.json). By hand it breaks in about 400 ticks for
/// nothing (bow-mobs.md wall 5).
pub fn web_tool(w: &World) -> bool {
    w.inventory.slots.values().any(|(k, n)| {
        *n > 0 && *k != ItemKind::Shears && data::dig::harvests(BlockKind::Cobweb, Some(*k))
    })
}

const BOW_HERE_OVER: &str = "the bow on the way over";

impl Plan {
    /// `[bow_kit]`, read once.
    fn bow_kit_rules(&mut self, tick: u64) -> BowKitRules {
        if let Some(r) = &self.bow_kit.rules {
            return r.clone();
        }
        let r = match parse(GOALS_TOML) {
            Ok(r) => r,
            Err(e) => {
                self.note(tick, "bow kit: no rules".to_owned(), e);
                BowKitRules::default()
            }
        };
        self.bow_kit.rules = Some(r.clone());
        r
    }

    /// The kit's own hut stands round the bot (built this kit, blocks placed).
    fn bow_kit_hutted(&self) -> bool {
        self.bow_kit.hut_at.is_some() && self.hut_blocks > 0
    }

    /// String from anywhere before the Nether (wall 4): string lying within `pick_radius` (a
    /// spider the defend, a hunt or the kit killed) walked to on a found route, with no hostile
    /// within its defend or flee range and the health over `danger_health`. Called by
    /// `nether_task` when the race chooses its next task; `None` when there is none to take.
    pub fn bow_kit_string_step(&mut self, w: &World, tick: u64) -> Option<Task> {
        if self.aim != Aim::Race {
            return None;
        }
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let before = w
            .stage_reached
            .is_none_or(|s| s < world::stage::Stage::Nether);
        if !overworld || !before {
            self.bow_kit_close(w, tick, "left the overworld before the kit ended");
            return None;
        }
        let string = craft::count(w, ItemKind::String);
        let r = self.bow_kit_rules(tick);
        if !r.on {
            return None;
        }
        if craft::count(w, ItemKind::Bow) >= 1 {
            return self.bow_kit_arrow_step(w, &r, tick);
        }
        self.bow_kit.credit(string);
        // 3 string held on the way: the bow made where the bot stands, from what is held (the
        // win line's room row, no trip for wood: `end_portal::BOW_ROOM_ROW`).
        if string >= 3 {
            return self.bow_kit_bow_here(w, tick);
        }
        let rules = self.table.as_ref()?.survival.clone();
        if w.player.health.is_none_or(|h| h <= rules.danger_health) {
            return None;
        }
        if crate::cast::SightHold::of(&rules).near(w).is_some() {
            return None;
        }
        if let Some(t) = self.bow_kit_pick(w, &r, Wants::STRING, &[], tick, "string from a kill") {
            self.bow_kit.pickups += 1;
            self.note(
                tick,
                "bow kit: string pickup".to_owned(),
                format!(
                    "pickup {} begun before the Nether; {string} string of 3",
                    self.bow_kit.pickups
                ),
            );
            return Some(t);
        }
        // >>> supply (76, wall 26): a skeleton's bow and arrows lying from a kill, picked up with
        // no bow held. Arrows were wanted only with a bow held (wall 7), so a kill's arrows lay:
        // 42 skeletons killed within 6 in seven races, arrows gained after 16, bones after 7
        // (0 to 2 of each drop, so about 28 of each lay; 76f-scripts/skdrop.ts).
        if r.supply {
            let also: Vec<ItemKind> = std::iter::once(ItemKind::Bow)
                .chain((craft::count(w, ItemKind::Arrow) < r.arrows).then_some(ItemKind::Arrow))
                .collect();
            let none = Wants {
                string: false,
                feathers: false,
                flint: false,
            };
            if let Some(t) =
                self.bow_kit_pick(w, &r, none, &also, tick, "a kill's drop, no bow held")
            {
                self.bow_kit.drop_picks += 1;
                self.note(
                    tick,
                    "bow kit: drop pickup".to_owned(),
                    format!(
                        "pickup {} begun before the Nether; {} arrows held",
                        self.bow_kit.drop_picks,
                        craft::count(w, ItemKind::Arrow)
                    ),
                );
                return Some(t);
            }
        }
        // <<< supply
        // A seen cobweb on the way down (wall 4b: a mineshaft the caves cross), the sure source:
        // no fight, so taken here; spiders stay with the kit's own guards.
        let t = self.bow_kit_string_source(w, &r, 3 - string, false, tick)?;
        self.note(
            tick,
            "bow kit: cobweb on the way".to_owned(),
            format!("before the Nether; {string} string of 3"),
        );
        Some(t)
    }

    /// Arrows on the way (wall 7: 7 bows made after the kit, all with 0 arrows): with a bow held
    /// and under `arrows`, and the kit not running, arrows and feathers lying in sight are picked
    /// up under the string pickup's guards, and arrows are made where the bot stands from the
    /// feathers, flint, gravel and sticks held (the kit's own row, flint redug), at most
    /// `arrow_acts` acts. Each is noted.
    fn bow_kit_arrow_step(&mut self, w: &World, r: &BowKitRules, tick: u64) -> Option<Task> {
        let arrows = craft::count(w, ItemKind::Arrow);
        let running = self.bow_kit.begun.is_some() && self.bow_kit.ended.is_none();
        if arrows >= r.arrows || running {
            return None;
        }
        let rules = self.table.as_ref()?.survival.clone();
        if w.player.health.is_none_or(|h| h <= rules.danger_health) {
            return None;
        }
        if crate::cast::SightHold::of(&rules).near(w).is_some() {
            return None;
        }
        let lying = Wants {
            string: false,
            feathers: true,
            flint: false,
        };
        if let Some(t) =
            self.bow_kit_pick(w, r, lying, &[ItemKind::Arrow], tick, "arrows on the way")
        {
            return Some(t);
        }
        let feathers = craft::count(w, ItemKind::Feather);
        let flint = craft::count(w, ItemKind::Flint);
        let gravel = craft::count(w, ItemKind::Gravel);
        // >>> supply (76, wall 25)
        if r.supply && self.bow_kit_arrows_again(w, r, tick) {
            return None;
        }
        // <<< supply
        if feathers == 0 || flint + gravel == 0 || self.bow_kit.arrow_acts >= r.arrow_acts {
            return None;
        }
        // >>> supply (76, wall 25)
        if r.supply
            && flint >= 1
            && craft::count(w, ItemKind::Stick) >= 1
            && let Some(t) = self.bow_kit_arrow_table(w, r, tick)
        {
            return t;
        }
        // <<< supply
        let t = self.bow_kit_make(
            w,
            r,
            true,
            arrows,
            0,
            fed_feathers(feathers, flint, gravel),
            tick,
        )?;
        self.bow_kit.arrow_acts += 1;
        self.note(
            tick,
            "bow kit: arrows on the way".to_owned(),
            format!(
                "act {} of {}; {}",
                self.bow_kit.arrow_acts,
                r.arrow_acts,
                line(w, r)
            ),
        );
        Some(t)
    }

    // >>> supply (76, wall 25)
    /// The arrow acts ran out: noted once, and begun again `bow_retry` ticks on. Far-fortress
    /// 47295301754 b03 spent its 48 acts by 40,300 (27 of them in one tick, the craft waiting
    /// for a table it had no wood for) and held a bow, 6 feathers, 4 flint and 17 sticks to the
    /// cap at 72,000 with no arrow. `true`: the acts are out this tick.
    fn bow_kit_arrows_again(&mut self, w: &World, r: &BowKitRules, tick: u64) -> bool {
        if self.bow_kit.arrow_acts < r.arrow_acts {
            return false;
        }
        let Some(at) = self.bow_kit.arrows_over_at else {
            self.bow_kit.arrows_over_at = Some(tick);
            self.note(
                tick,
                "bow kit: arrows over".to_owned(),
                format!(
                    "{} acts spent; again in {} ticks; {}",
                    self.bow_kit.arrow_acts,
                    r.bow_retry,
                    line(w, r)
                ),
            );
            return true;
        };
        if tick < at.saturating_add(r.bow_retry) {
            return true;
        }
        self.bow_kit.arrow_acts = 0;
        self.bow_kit.arrows_over_at = None;
        self.bow_kit.arrows_again += 1;
        self.note(
            tick,
            "bow kit: arrows begun again".to_owned(),
            format!(
                "time {} of the run; {} ticks after the acts ran out; {}",
                self.bow_kit.arrows_again,
                tick - at,
                line(w, r)
            ),
        );
        false
    }

    /// Arrows are a 3x3 recipe: with flint, a feather and a stick held, the craft needs a table.
    /// None held, none remembered within `TABLE_SEARCH`, and no wood for one: a table remembered
    /// within `bow_table_reach` is walked to (as the bow's, wall 13), else the craft waits,
    /// noted once a wait, and no act is spent (`Some(None)`). `None`: a table is at hand.
    fn bow_kit_arrow_table(
        &mut self,
        w: &World,
        r: &BowKitRules,
        tick: u64,
    ) -> Option<Option<Task>> {
        let at_hand = craft::count(w, ItemKind::CraftingTable) > 0
            || crate::base::planks_held(w) >= 4
            || crate::base::logs_held(w) >= 1
            || self.near_block(w, BlockKind::CraftingTable, tick).is_some();
        if at_hand {
            self.bow_kit.arrow_table_wait = false;
            return None;
        }
        if let Some(c) =
            self.near_block_within(w, BlockKind::CraftingTable, r.bow_table_reach, tick)
        {
            let mut walk = Walk::new(c, Goal::Near { pos: c, range: 3.0 }, Arrive::Goal, tick);
            if walk.route_now(w, tick) && walk.ends_in_reach() {
                self.bow_kit.arrow_table_walks += 1;
                let d = w.body.map_or(0.0, |b| {
                    dist(
                        b.pos,
                        [f64::from(c.0) + 0.5, f64::from(c.1), f64::from(c.2) + 0.5],
                    )
                });
                self.note(
                    tick,
                    format!("bow kit: to the table at {c:?} for arrows"),
                    format!("{d:.0} off, walk {}", self.bow_kit.arrow_table_walks),
                );
                return Some(Some(Task::Explore(walk)));
            }
            self.refuse(c, tick);
        }
        if !self.bow_kit.arrow_table_wait {
            self.bow_kit.arrow_table_wait = true;
            self.note(
                tick,
                "bow kit: arrows wait for a table".to_owned(),
                format!(
                    "no table, planks or log held, none remembered; {}",
                    line(w, r)
                ),
            );
        }
        Some(None)
    }
    // <<< supply

    /// The bow alone from 3 string held, where the bot stands (the win line's room row: a
    /// table placed or crafted from what is held, no trip for wood). Noted once when over.
    fn bow_kit_bow_here(&mut self, w: &World, tick: u64) -> Option<Task> {
        // >>> spiders (76, wall 13): "over" was for good, so a bot that gained wood or came near
        // a table never made its bow (typecraft 47181744888 b08: 4 string from 39,420, 2 arrows
        // from 40,280, no bow to the cap). The verdict holds `bow_retry` ticks.
        let r = self.bow_kit_rules(tick);
        if self.bow_kit.row_said.as_deref() == Some(BOW_HERE_OVER)
            && self
                .bow_kit
                .bow_over_at
                .is_some_and(|t| tick < t + r.bow_retry)
        {
            return None;
        }
        // <<< spiders
        let er = self.table.as_ref()?.end_kit.clone();
        let row = crate::make::Row {
            id: end_portal::BOW_ROOM_ROW.to_owned(),
            needs: Vec::new(),
            provides: crate::make::Need::parse("item:bow")
                .map(|need| vec![(need, 1)])
                .unwrap_or_default(),
            holds: Vec::new(),
            spares: Vec::new(),
            wants: Vec::new(),
            act: None,
        };
        match self.kit_row_step(w, &er, &row, tick) {
            RowStep::Task(t) => {
                self.note(tick, "bow kit: bow on the way".to_owned(), line_short(w));
                Some(t.unwrap_or(Task::Idle))
            }
            RowStep::Over(why) => {
                // >>> spiders (76, wall 13): a table remembered further than the row's own search
                // (TABLE_SEARCH) and within `bow_table_reach` is walked to; the row crafts there.
                let held_table = craft::count(w, ItemKind::CraftingTable) > 0;
                if !held_table
                    && self.near_block(w, BlockKind::CraftingTable, tick).is_none()
                    && let Some(c) =
                        self.near_block_within(w, BlockKind::CraftingTable, r.bow_table_reach, tick)
                {
                    let mut walk =
                        Walk::new(c, Goal::Near { pos: c, range: 3.0 }, Arrive::Goal, tick);
                    if walk.route_now(w, tick) && walk.ends_in_reach() {
                        self.bow_kit.table_walks += 1;
                        let d = w.body.map_or(0.0, |b| {
                            dist(
                                b.pos,
                                [f64::from(c.0) + 0.5, f64::from(c.1), f64::from(c.2) + 0.5],
                            )
                        });
                        self.note(
                            tick,
                            format!("bow kit: to the table at {c:?} for the bow"),
                            format!("{why}; {d:.0} off, walk {}", self.bow_kit.table_walks),
                        );
                        return Some(Task::Explore(walk));
                    }
                    self.refuse(c, tick);
                }
                // <<< spiders
                self.bow_kit.row_said = Some(BOW_HERE_OVER.to_owned());
                self.bow_kit.bow_over_at = Some(tick);
                self.note(
                    tick,
                    format!("bow kit: no bow on the way ({why})"),
                    line_short(w),
                );
                None
            }
        }
    }

    // >>> spiders (76, wall 18)
    /// The readiness stock's bow (director, Dec 3 7:35 PM: no snapshot had a bow-holding bot at
    /// the Nether; a player makes the bow before the portal): before ready, an ended kit with
    /// `ready_string` string held, or a bow and fewer than `arrows`, is begun again once, on
    /// `ready_bow_ticks`, so the string held is made a bow and arrows, and string hunts and
    /// feathers have a deadline. Noted "bow kit: begun again before ready". Whether it began.
    pub fn bow_kit_reopen(&mut self, w: &World, tick: u64) -> bool {
        let r = self.bow_kit_rules(tick);
        if !r.on || r.ready_string <= 0 || self.bow_kit.reopened || self.bow_kit.ended.is_none() {
            return false;
        }
        let n = |k: ItemKind| craft::count(w, k);
        let bow = n(ItemKind::Bow) >= 1;
        let arrows = n(ItemKind::Arrow);
        let string = n(ItemKind::String);
        let short = if bow {
            arrows < r.arrows
        } else {
            string >= r.ready_string
        };
        if !short {
            return false;
        }
        let was = self.bow_kit.why.clone().unwrap_or_default();
        let k = &mut self.bow_kit;
        k.reopened = true;
        k.ended = None;
        k.why = None;
        k.begun = Some(tick);
        k.string_seen_at = Some(tick);
        k.night_since = None;
        k.night_from = None;
        k.night_begun = None;
        k.night_up_refused = false;
        k.refused_dark = false;
        k.climb_noted = false;
        k.paused = false;
        k.day_free = false;
        self.note(
            tick,
            "bow kit: begun again before ready".to_owned(),
            format!(
                "string {string} held (bow {}, arrows {arrows} of {}); it had ended \"{was}\"; up to {} ticks",
                u8::from(bow),
                r.arrows,
                r.ready_bow_ticks
            ),
        );
        true
    }
    // <<< spiders

    // >>> supply (76, wall 27)
    /// The night at the ready gate (the clean flow's last stop under the open sky; every portal
    /// entered in the Dec 4 races was cast at y -53 to -55, so the sky is never seen after it): a
    /// bot ready with no bow and under 3 string, at dusk or by night, takes the kit up again for
    /// that night (its hunt, guards and hut, to dawn or `night_budget`), once a run; by day it
    /// goes on (the run never idles for the kit, main's decision of 2026-12-02). Of 17 kit waits for the night in four spawn races
    /// one night hunt began: 12 were refused under ground ("dark, no hut"), and the 5 that
    /// climbed were handed back to the day on the surface; wall 4d named "taking the kit up
    /// again at dusk" the structural fix. `None`: no night here, or the night is over.
    pub fn ready_night(&mut self, w: &World, tick: u64) -> Option<Task> {
        let r = self.bow_kit_rules(tick);
        if !r.on || !r.supply || !r.night_hunt {
            return None;
        }
        if self.bow_kit.ready_night.is_none() {
            let wants =
                craft::count(w, ItemKind::Bow) == 0 && craft::count(w, ItemKind::String) < 3;
            let night = w.day_time().is_some_and(world::time::is_night);
            if !wants || !world::stage::open_sky(w) || !(night || self.dusk_near(w, tick)) {
                return None;
            }
            self.bow_kit_close(w, tick, "the night at the ready gate");
            let k = &mut self.bow_kit;
            k.ready_night = Some(tick);
            k.ended = None;
            k.why = None;
            k.begun = Some(tick);
            k.string_seen_at = Some(tick);
            k.night_since = None;
            k.night_from = Some(tick);
            k.night_begun = None;
            k.night_up_refused = false;
            k.refused_dark = false;
            k.climb_noted = false;
            k.paused = false;
            k.day_free = false;
            self.note(
                tick,
                "bow kit: the night at the ready gate".to_owned(),
                format!(
                    "day time {:?}; the kit taken up for the night; {}",
                    w.day_time(),
                    line(w, &r)
                ),
            );
        }
        self.bow_kit_task(w, tick)
    }
    // <<< supply

    /// The kit's task this tick, or `None` once it is over (or off, or not under the open sky:
    /// the clean flow climbs first). Called by `clean_flow` before the `ready` test.
    pub fn bow_kit_task(&mut self, w: &World, tick: u64) -> Option<Task> {
        if self.bow_kit.ended.is_some() {
            return None;
        }
        let r = self.bow_kit_rules(tick);
        if !r.on {
            return None;
        }
        // Under the kit's own hut's roof the kit is at the surface (it waits out the night
        // there). Under ground it runs too, on what is in sight only (wall 4b: race 46200001709
        // lane 0 never stood under the sky before "not ready" at 10,960, and the kit never began).
        let sky = world::stage::open_sky(w) || self.bow_kit_hutted();
        // The last feet height seen under the open sky: how far up the surface is when the
        // night wait climbs from under ground (memory, not the column's unseen blocks).
        if world::stage::open_sky(w)
            && let Some(b) = w.body
        {
            self.bow_kit.sky_y = Some(path::feet_cell(b.pos).1);
        }
        let begun = match self.bow_kit.begun {
            Some(b) => b,
            None => {
                self.bow_kit.begun = Some(tick);
                let l = line(w, &r);
                let at = if sky {
                    "under the open sky"
                } else {
                    "under ground"
                };
                self.note(
                    tick,
                    "bow kit: begun".to_owned(),
                    format!("{at} before ready; {l}"),
                );
                tick
            }
        };
        if sky && self.bow_kit.paused {
            self.bow_kit.paused = false;
            self.note(
                tick,
                "bow kit: resumed under the open sky".to_owned(),
                line(w, &r),
            );
        }
        let n = |k: ItemKind| craft::count(w, k);
        let bow = n(ItemKind::Bow) >= 1;
        let arrows = n(ItemKind::Arrow);
        let (string, feathers) = (n(ItemKind::String), n(ItemKind::Feather));
        let (flint, gravel) = (n(ItemKind::Flint), n(ItemKind::Gravel));
        self.bow_kit.credit(string);
        if bow && arrows >= r.arrows {
            return self.bow_kit_end(w, &r, tick, "held");
        }
        let spent = tick.saturating_sub(begun);
        // Waiting for the night, or in it, the kit's own clock does not end it: the wait and the
        // night have their own budgets (wall 4c).
        // >>> spiders (76, wall 18): a kit begun again at the readiness stock has its own clock.
        let clock = if self.bow_kit.reopened {
            r.ready_bow_ticks
        } else {
            r.ticks
        };
        // <<< spiders
        if spent >= clock && self.bow_kit.night_from.is_none() {
            return self.bow_kit_end(w, &r, tick, "clock out");
        }
        let want = wants(&r, bow, arrows, string, feathers, flint, gravel);
        let night = w.day_time().is_some_and(world::time::is_night);
        // The early give-up (wall 4: 12 walks cost 1,526 to 4,130 ticks and found no string):
        // no spider, string lying or cobweb in sight for `string_wait`. With the day's clock
        // known and `night_hunt` on, the kit then waits for the night instead of ending (wall
        // 4c: in race 46206314545 both kits ended by day at about 3,000 ticks, before the
        // spiders spawn, and 0 night hunts fired). Under ground too: the wait starts and the
        // flow climbs to the sky (race 46212315589: both bots were in their gravel digs when the
        // clock ran out, and a sky-only wait ended both kits).
        if want.string && r.string_wait > 0 && self.bow_kit.night_from.is_none() {
            let seen = *self.bow_kit.string_seen_at.get_or_insert(begun);
            if self.bow_kit_string_in_sight(w, &r, tick) {
                self.bow_kit.string_seen_at = Some(tick);
            } else if tick.saturating_sub(seen) >= r.string_wait {
                let why = format!("no string in sight for {} ticks", tick - seen);
                match w.day_time() {
                    Some(t) if r.night_hunt => {
                        self.bow_kit.night_from = Some(tick);
                        self.note(
                            tick,
                            "bow kit: waiting for the night".to_owned(),
                            format!(
                                "{why}; day time {t}, {} ticks to dusk, wait up to {}, then the night hunt up to {}; {}",
                                world::time::ticks_to_dusk(t),
                                r.dusk_wait,
                                r.night_budget,
                                line(w, &r)
                            ),
                        );
                    }
                    _ => return self.bow_kit_end(w, &r, tick, &why),
                }
            }
        }
        if let Some(from) = self.bow_kit.night_from {
            let dark = night || self.dusk_near(w, tick);
            if let Some(t) = self.bow_kit_night_budget(w, &r, want, (night, dark, sky), from, tick)
            {
                return t;
            }
        }
        if sky && (night || self.dusk_near(w, tick)) {
            if r.night_hunt {
                return self.bow_kit_night(w, &r, want, tick);
            }
            // The night sat out up to `night_wait`, never walked.
            let since = *self.bow_kit.night_since.get_or_insert(tick);
            if tick.saturating_sub(since) >= r.night_wait {
                return self.bow_kit_end(w, &r, tick, "night");
            }
            self.retry_at = tick + crate::RETRY_TICKS * 10;
            return Some(Task::Idle);
        }
        self.bow_kit.night_since = None;
        // Day: out of the night's hut first.
        if self.bow_kit_hutted()
            && closed_in(w)
            && let Some(t) = self.bow_kit_hut_exit(w, "dawn", tick)
        {
            return Some(t);
        }
        // What can be made now: the bow from 3 string, arrows from the feathers held.
        let makes_bow = !bow && string >= 3;
        let sets = ((r.arrows - arrows).max(0) + 3) / 4;
        let makes_arrows = sets > 0 && feathers > 0 && flint + gravel > 0;
        if (makes_bow || makes_arrows)
            && let Some(t) = self.bow_kit_make(
                w,
                &r,
                bow,
                arrows,
                string,
                fed_feathers(feathers, flint, gravel),
                tick,
            )
        {
            return Some(t);
        }
        if !want.any() {
            let why = if bow { "as far as it goes" } else { "no bow" };
            return self.bow_kit_end(w, &r, tick, why);
        }
        if let Some(t) = self.bow_kit_pick(w, &r, want, &[], tick, "lying") {
            return Some(t);
        }
        // Waiting for the night by day (wall 4c fault 1): only the make, pickups lying in sight
        // and the climb run; no dig, no hunt, no walk (race 46220686534 lane 1's wait dug toward
        // gravel at 5,080 and went back under ground before dusk). A dig held back is noted.
        if self.bow_kit.night_from.is_some() {
            let held = [
                (want.string, BlockKind::Cobweb),
                (want.flint, BlockKind::Gravel),
            ]
            .into_iter()
            .filter(|x| x.0)
            .find_map(|(_, k)| {
                crate::exposed_near(w, &[k])
                    .into_iter()
                    .find(|c| !self.refused_now(*c, tick))
                    .map(|c| (k, c))
            });
            if let Some((k, c)) = held
                && self.bow_kit.held_dig != Some(c)
            {
                self.bow_kit.held_dig = Some(c);
                self.note(
                    tick,
                    format!("bow kit: dig held back by the night wait ({k:?} at {c:?})"),
                    line(w, &r),
                );
            }
            // >>> string (4d, main's decision 2026-12-02): the run never idles for the kit.
            return self.bow_kit_day_free(w, &r, tick);
            // <<< string
        }
        let danger = self
            .table
            .as_ref()
            .map_or(8.0, |t| t.survival.danger_health);
        let healthy = w.player.health.is_some_and(|h| h > danger);
        // String by rank (wall 4b): cobwebs first, then a spawner's cave spiders, then spiders.
        if want.string
            && let Some(t) = self.bow_kit_string_source(w, &r, 3 - string, healthy, tick)
        {
            return Some(t);
        }
        let feathers_only = Wants {
            string: false,
            ..want
        };
        if healthy
            && feathers_only.feathers
            && let Some(t) = self.bow_kit_hunt(w, &r, feathers_only, false, tick)
        {
            return Some(t);
        }
        if want.flint
            && self.bow_kit.gravel_digs < r.gravel_digs
            && let Some(t) = self.bow_kit_dig(w, &r, BlockKind::Gravel, tick)
        {
            return Some(t);
        }
        if !sky {
            // Nothing in sight under ground: the flow climbs to the sky, the kit goes on there
            // (wall 4b: race 46199999350 lane 0's kit stopped at 4,520 with no note).
            if !self.bow_kit.paused {
                self.bow_kit.paused = true;
                self.note(
                    tick,
                    "bow kit: paused under ground".to_owned(),
                    format!("nothing in sight, no walks below the sky; {}", line(w, &r)),
                );
            }
            return None;
        }
        if self.bow_kit.night_from.is_some() {
            // Waiting for the night by day: no walk out (the string search is over); the day's
            // other steps above still run.
            // >>> string (4d, main's decision 2026-12-02): the run never idles for the kit.
            return self.bow_kit_day_free(w, &r, tick);
            // <<< string
        }
        if self.bow_kit.walks >= r.walks {
            return self.bow_kit_end(w, &r, tick, "no more walks");
        }
        let why = format!(
            "bow kit: nothing in sight, look {} of {}; {}",
            self.bow_kit.walks + 1,
            r.walks,
            line(w, &r)
        );
        if let Some(t) = self.explore_walk(w, tick, &why) {
            self.bow_kit.walks += 1;
            return Some(t);
        }
        // >>> string (4d): a walk not found is no walk made: counted and noted, not spent.
        self.bow_kit.walk_fails += 1;
        self.note(
            tick,
            "bow kit: no explore walk found".to_owned(),
            format!(
                "ask {} (walks made {} of {}); {}",
                self.bow_kit.walk_fails,
                self.bow_kit.walks,
                r.walks,
                line(w, &r)
            ),
        );
        self.retry_at = tick + crate::RETRY_TICKS * 10;
        // <<< string
        Some(Task::Idle)
    }

    /// A string source in sight: a spider or cave spider within `radius` not refused, string
    /// lying within `pick_radius` not refused, or a cobweb seen exposed while cuts are left.
    fn bow_kit_string_in_sight(&self, w: &World, r: &BowKitRules, tick: u64) -> bool {
        let Some(body) = w.body else {
            return false;
        };
        let lying = w.entities.values().any(|e| {
            !e.dead
                && e.item().is_some_and(|(k, _)| k == ItemKind::String)
                && dist(body.pos, e.pos) <= r.pick_radius
                && !self.refused_now(path::feet_cell(e.pos), tick)
                // >>> string (4d): lying string counts only when seen.
                && crate::seen::entity_seen(w, e)
            // <<< string
        });
        self.bow_kit_spider_near(w, r)
            || lying
            || (self.bow_kit.webs < r.webs
                && web_tool(w)
                && crate::exposed_near(w, &[BlockKind::Cobweb])
                    .iter()
                    .any(|c| !self.refused_now(*c, tick)))
    }

    /// A spider or cave spider within `radius`, not refused, seen (4d: the server tracks spiders
    /// through rock; race 46220686534's were in caves 23 to 40 under the bot).
    fn bow_kit_spider_near(&self, w: &World, r: &BowKitRules) -> bool {
        let Some(body) = w.body else {
            return false;
        };
        w.entities.iter().any(|(id, e)| {
            !e.dead
                && matches!(e.kind, EntityKind::Spider | EntityKind::CaveSpider)
                && !self.refused_prey.contains(id)
                && dist(body.pos, e.pos) <= r.radius
                // >>> string (4d)
                && crate::seen::entity_seen(w, e)
            // <<< string
        })
    }

    // >>> string (4d, main's decision 2026-12-02): string is opportunistic.
    /// Waiting for the night by day: the kit is closed, "bow kit: the run goes on by day" (main's
    /// decision, 2026-12-02: race 46855683980's kits held the run, typecraft reached iron_kit 1 of
    /// 4 against main's 3 and 4 of 4); string after it comes off-task only (`string_hunt`).
    fn bow_kit_day_free(&mut self, w: &World, r: &BowKitRules, tick: u64) -> Option<Task> {
        self.bow_kit.day_free = true;
        self.bow_kit_end(w, r, tick, "the run goes on by day")
    }

    /// A spider to take string from off-task: in the race before the Nether, no bow held, under
    /// 3 string, in the dark (night, or not under the open sky: a spider is hostile in any dark
    /// place), the night guards met (`night_guard`), seen, not refused, within `string_reach`:
    /// the nearest. Read by the hunt row (`always`).
    pub fn string_chance(&mut self, w: &World, tick: u64) -> Option<(i32, EntityKind, f64)> {
        // >>> spiders (76, wall 15): set below when no spider is seen but one is heard.
        self.bow_kit.heard = None;
        // <<< spiders
        if self.aim != Aim::Race
            || craft::count(w, ItemKind::Bow) >= 1
            || craft::count(w, ItemKind::String) >= 3
        {
            return None;
        }
        // >>> supply (76, wall 24): a running craft is never cut for string. The bow's craft puts
        // the string in the grid, so the count read under 3 and a tunnel toward a heard spider
        // cut it (typecraft 47292498798 b11: 3 string at 67,840, "string 3 -> 1" in the grid at
        // 67,880, a tunnel, dead to a spider at 69,380 with no bow).
        if let Task::Craft(c) = &self.task {
            let (started, recipe) = (c.started, c.recipe.clone());
            if self.bow_kit_rules(tick).supply {
                if recipe == "bow" && !self.bow_kit.craft_waits.contains(&started) {
                    self.bow_kit.craft_waits.push(started);
                    self.note(
                        tick,
                        "bow kit: string hunt waits for the craft".to_owned(),
                        format!(
                            "{recipe} begun at {started}; {} string held out of the grid",
                            craft::count(w, ItemKind::String)
                        ),
                    );
                }
                return None;
            }
        }
        // <<< supply
        // >>> spiders (76, wall 10): the string tunnel's stretch runs to its end.
        if let (Task::Stairs(st), Some(at)) = (&self.task, self.bow_kit.tunnel_at)
            && st.started == at
        {
            return None;
        }
        // <<< spiders
        let overworld = w
            .dimension
            .as_ref()
            .is_some_and(|d| d.name == "minecraft:overworld");
        let before = w
            .stage_reached
            .is_none_or(|s| s < world::stage::Stage::Nether);
        if !overworld || !before {
            return None;
        }
        let r = self.bow_kit_rules(tick);
        if !r.on || r.string_reach <= 0.0 {
            return None;
        }
        let rules = self.table.as_ref()?.survival.clone();
        let body = w.body?;
        // >>> spiders (76, wall 11): why a spider in reach was not taken, noted once a spider
        // (the fcc65bb9 races met 6 spiders in reach before the armour and took none, unnoted).
        let dark = w.day_time().is_some_and(world::time::is_night) || !world::stage::open_sky(w);
        let worn = iron_worn(w);
        let gate = if !dark {
            Some("daylight under the open sky (a spider is not hostile there)".to_owned())
        } else if worn {
            night_guard(w, &rules)
        } else {
            None
        };
        if let Some(why) = gate {
            self.note_spider_passed(w, &r, body.pos, &why, tick);
            return None;
        }
        // <<< spiders
        let pick = w
            .entities
            .iter()
            .filter(|(id, e)| {
                !e.dead
                    && matches!(e.kind, EntityKind::Spider | EntityKind::CaveSpider)
                    && !self.refused_prey.contains(id)
            })
            .map(|(id, e)| (*id, e.kind, dist(body.pos, e.pos)))
            .filter(|x| x.2 <= r.string_reach)
            .filter(|x| crate::seen::entity_id_seen(w, x.0))
            .min_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
        // >>> spiders (76, wall 11)
        let Some(pick) = pick else {
            // >>> spiders (76, wall 15): none seen; one heard within reach is a place to cut
            // toward (a sound's place is what a player hears, not X-ray), under the same guards.
            if let Some((at, p, d)) = heard_spider(w, &r, body.pos, self.bow_kit.heard_used)
                && (worn || self.unarmoured_ok(w, &rules, &r, body.pos, None))
            {
                self.bow_kit.heard = Some((at, p, d));
                return None;
            }
            // <<< spiders
            self.note_spider_passed(w, &r, body.pos, "not in sight", tick);
            return None;
        };
        // <<< spiders
        if worn {
            return Some(pick);
        }
        // >>> spiders (76, wall 9): every spider met in string reach on the Dec 3 typecraft and
        // far-fortress races (31 of 31) came before the iron armour, so the armour guard alone
        // let none be taken.
        let why = unarmoured_guard(w, &rules, &r).or_else(|| {
            if pick.1 == EntityKind::CaveSpider {
                return Some("a cave spider (poison) without the iron armour".to_owned());
            }
            w.entities
                .iter()
                .filter(|(id, e)| {
                    **id != pick.0
                        && !e.dead
                        && crate::defend::hostile(e.kind)
                        && dist(body.pos, e.pos) <= r.string_crowd
                })
                .find(|(id, _)| crate::seen::entity_id_seen(w, **id))
                .map(|(id, e)| {
                    format!(
                        "{:?} {id} seen {:.0} off, within {} without the iron armour",
                        e.kind,
                        dist(body.pos, e.pos),
                        r.string_crowd
                    )
                })
        });
        let Some(why) = why else {
            return Some(pick);
        };
        if !self.bow_kit.string_refused.contains(&pick.0) {
            self.bow_kit.string_refused.push(pick.0);
            self.note(
                tick,
                format!("bow kit: string chance refused, {:?} {}", pick.1, pick.0),
                format!("{why}; {:.0} off, during {}", pick.2, self.task.name()),
            );
        }
        None
        // <<< spiders
    }

    /// The hunt row's string chance (`string_chance`): `None` when there is none; `Some(None)`
    /// when a spider was there but no way to it (refused, noted); else its sighted hunt, noted
    /// "bow kit: string taken off-task" with the task it cut.
    pub fn string_hunt(&mut self, w: &World, tick: u64) -> Option<Option<Task>> {
        let chance = self.string_chance(w, tick);
        // >>> spiders (76, wall 15)
        if chance.is_none()
            && let Some((at, p, d)) = self.bow_kit.heard
        {
            return self.string_heard_tunnel(w, at, p, d, tick).map(Some);
        }
        // <<< spiders
        let (id, kind, d) = chance?;
        // >>> spiders (76, wall 16): a spider hunted `string_hunt_tries` times is left alone
        // (far-fortress 47227445477 b04 hunted spider 4306 109 times, each hunt cut by a defend
        // that backed off it 3.5 over the eye, 0 string).
        let r = self.bow_kit_rules(tick);
        let tries = self
            .bow_kit
            .hunt_tries
            .iter()
            .find(|x| x.0 == id)
            .map_or(0, |x| x.1);
        // >>> spiders (76, wall 17)
        if let Some(e) = w.entities.get(&id)
            && self.heard_crowded(w, &r, e.pos, &format!("{kind:?} {id}"), tick)
        {
            self.refused_prey.push(id);
            return Some(None);
        }
        // <<< spiders
        if tries >= r.string_hunt_tries {
            self.refused_prey.push(id);
            self.note(
                tick,
                format!("bow kit: string hunts spent on {kind:?} {id}"),
                format!("{tries} hunts, no string; {d:.0} off, left alone"),
            );
            return Some(None);
        }
        // <<< spiders
        let mut h = crate::hunt::Hunt::sighted(w, id, kind, tick);
        h.extra = vec![ItemKind::Feather, ItemKind::String];
        let night = w.day_time().is_some_and(world::time::is_night);
        let place = if night { "by night" } else { "under ground" };
        // >>> spiders (76, wall 10): a route the search ran out of budget on (`Partial`) counts as
        // a way for a hunt, but the wall 9 races' spider hunts on such routes all failed NoPath:
        // for string the route must be found, or end within reach of its stand.
        let way = h.reachable(w, tick)
            && h.walk
                .as_ref()
                .is_some_and(|wk| wk.route == Some(path::Status::Found) || wk.ends_in_reach());
        // <<< spiders
        if !way {
            // >>> spiders (76, wall 10)
            if let Some(t) = self.string_tunnel(w, id, kind, d, tick) {
                return Some(Some(t));
            }
            // <<< spiders
            self.refused_prey.push(id);
            self.note(
                tick,
                format!("bow kit: string off-task, no way to {kind:?} {id}"),
                format!("{d:.0} off, {place}; during {}", self.task.name()),
            );
            return Some(None);
        }
        self.bow_kit.off_task += 1;
        self.bow_kit.last_source = Some(if night {
            Source::NightHunt
        } else {
            Source::DayHunt
        });
        self.bow_kit.hunted = Some((id, kind));
        // >>> spiders (76, wall 16)
        match self.bow_kit.hunt_tries.iter_mut().find(|x| x.0 == id) {
            Some(x) => x.1 += 1,
            None => self.bow_kit.hunt_tries.push((id, 1)),
        }
        // <<< spiders
        // >>> spiders (76, wall 9)
        let worn = iron_worn(w);
        if !worn {
            self.bow_kit.unarmoured += 1;
        }
        self.note(
            tick,
            if worn {
                "bow kit: string taken off-task".to_owned()
            } else {
                format!(
                    "bow kit: string taken off-task, unarmoured (health {})",
                    w.player.health.unwrap_or(0.0)
                )
            },
            // <<< spiders
            format!(
                "hunt {kind:?} {id}, {d:.0} off, {place}, during {}; off-task {}; {}",
                self.task.name(),
                self.bow_kit.off_task,
                line(w, &r)
            ),
        );
        Some(Some(Task::Hunt(Box::new(h))))
    }

    // >>> spiders (76, wall 17)
    /// A string hunt or tunnel toward `at` with `string_heard_crowd` hostiles heard about it
    /// (`heard_crowd`): refused, noted "bow kit: string refused, a crowd heard" (far-fortress
    /// 47227445477 b00 tunnelled toward a spider with spiders heard at 5 to 14 all about it, met
    /// "6 melee foes within 6" and died 660 ticks on).
    fn heard_crowded(
        &mut self,
        w: &World,
        r: &BowKitRules,
        at: [f64; 3],
        what: &str,
        tick: u64,
    ) -> bool {
        if r.string_heard_crowd == 0 {
            return false;
        }
        let n = heard_crowd(w, r, at);
        if n < r.string_heard_crowd {
            return false;
        }
        self.bow_kit.crowd_refused += 1;
        self.note(
            tick,
            format!("bow kit: string refused, a crowd heard about {what}"),
            format!(
                "{n} hostiles heard within {} in {} ticks (bar {}); refusal {}",
                r.string_crowd, HEARD_CROWD_TICKS, r.string_heard_crowd, self.bow_kit.crowd_refused
            ),
        );
        true
    }
    // <<< spiders

    // >>> spiders (76, wall 15)
    /// The unarmoured guard with no other hostile seen within `string_crowd` (but `except`).
    fn unarmoured_ok(
        &self,
        w: &World,
        rules: &crate::make::SurvivalRules,
        r: &BowKitRules,
        at: [f64; 3],
        except: Option<i32>,
    ) -> bool {
        unarmoured_guard(w, rules, r).is_none()
            && !w.entities.iter().any(|(id, e)| {
                Some(*id) != except
                    && !e.dead
                    && crate::defend::hostile(e.kind)
                    && dist(at, e.pos) <= r.string_crowd
                    && crate::seen::entity_id_seen(w, *id)
            })
    }

    /// A stretch of the travel tunnel toward a heard spider's place (wall 15), within the run's
    /// `string_tunnels`; the sound is spent (`heard_used`) whether the tunnel begins or not.
    fn string_heard_tunnel(
        &mut self,
        w: &World,
        at: u64,
        p: [f64; 3],
        d: f64,
        tick: u64,
    ) -> Option<Task> {
        self.bow_kit.heard_used = Some(at);
        let r = self.bow_kit_rules(tick);
        if self.bow_kit.tunnels >= r.string_tunnels {
            return None;
        }
        let target = path::feet_cell(p);
        // >>> spiders (76, wall 17)
        if self.heard_crowded(w, &r, p, "a heard spider", tick) {
            // The nest is still there: no sound in the next `HEARD_CROWD_TICKS` asks again.
            self.bow_kit.heard_used = Some(w.session.server_ticks + HEARD_CROWD_TICKS);
            return None;
        }
        // <<< spiders
        let t = self.tunnel_toward(
            w,
            target,
            ("a heard spider for string", "a spider heard, none seen"),
            tick,
        )?;
        self.bow_kit.tunnels += 1;
        self.bow_kit.heard_tunnels += 1;
        self.bow_kit.tunnel_at = Some(tick);
        self.note(
            tick,
            format!("bow kit: string tunnel toward a heard spider at {target:?}"),
            format!(
                "{d:.0} off, heard at {at}; stretch {} of {} a run; during {}",
                self.bow_kit.tunnels,
                r.string_tunnels,
                self.task.name()
            ),
        );
        Some(t)
    }
    // <<< spiders

    // >>> spiders (76, wall 10)
    /// A seen spider with no walk to it (the Dec 3 570cc73f races: 8 of 8 spider hunts ended
    /// NoPath or NoStand, the spiders on cave walls and across drops): a stretch of the travel
    /// tunnel toward its cell (`tunnel_toward`, cut through what is unseen, no X-ray), within
    /// `string_tunnels` a run and `string_tunnel_tries` a spider. Noted "bow kit: string tunnel".
    fn string_tunnel(
        &mut self,
        w: &World,
        id: i32,
        kind: EntityKind,
        d: f64,
        tick: u64,
    ) -> Option<Task> {
        let r = self.bow_kit_rules(tick);
        let tries = self
            .bow_kit
            .tunnel_tries
            .iter()
            .find(|x| x.0 == id)
            .map_or(0, |x| x.1);
        if self.bow_kit.tunnels >= r.string_tunnels || tries >= r.string_tunnel_tries {
            return None;
        }
        let target = path::feet_cell(w.entities.get(&id)?.pos);
        let t = self.tunnel_toward(
            w,
            target,
            ("a spider for string", "a seen spider, no walk to it"),
            tick,
        )?;
        self.bow_kit.tunnels += 1;
        match self.bow_kit.tunnel_tries.iter_mut().find(|x| x.0 == id) {
            Some(x) => x.1 += 1,
            None => self.bow_kit.tunnel_tries.push((id, 1)),
        }
        self.bow_kit.tunnel_at = Some(tick);
        self.note(
            tick,
            format!("bow kit: string tunnel toward {kind:?} {id}"),
            format!(
                "{d:.0} off, no walk; try {} of {}, stretch {} of {} a run; during {}",
                tries + 1,
                r.string_tunnel_tries,
                self.bow_kit.tunnels,
                r.string_tunnels,
                self.task.name()
            ),
        );
        Some(t)
    }

    /// The nearest spider within `string_reach` not yet passed, noted once with why it was not
    /// taken ("bow kit: spider in reach passed"), wall 11. Reads the server's entity list for the
    /// note only; nothing acts on a spider unseen.
    fn note_spider_passed(
        &mut self,
        w: &World,
        r: &BowKitRules,
        at: [f64; 3],
        why: &str,
        tick: u64,
    ) {
        let near = w
            .entities
            .iter()
            .filter(|(id, e)| {
                !e.dead
                    && matches!(e.kind, EntityKind::Spider | EntityKind::CaveSpider)
                    && !self.bow_kit.string_passed.contains(id)
                    && !self.bow_kit.string_refused.contains(id)
            })
            .map(|(id, e)| (*id, e.kind, dist(at, e.pos)))
            .filter(|x| x.2 <= r.string_reach)
            .min_by(|a, b| a.2.total_cmp(&b.2).then(a.0.cmp(&b.0)));
        let Some((id, kind, d)) = near else {
            return;
        };
        self.bow_kit.string_passed.push(id);
        self.note(
            tick,
            format!("bow kit: spider in reach passed, {kind:?} {id}"),
            format!("{why}; {d:.0} off, during {}", self.task.name()),
        );
    }
    // <<< spiders
    /// Spiders in the kit's radius that the bot does not see, noted once each ("not in sight,
    /// never a target: Spider <id>").
    fn bow_kit_note_unseen_spiders(&mut self, w: &World, r: &BowKitRules, tick: u64) {
        self.note_unseen(w, tick, r.radius, "a spider for string", &|e| {
            matches!(e.kind, EntityKind::Spider | EntityKind::CaveSpider)
        });
    }
    // <<< string

    /// The night (wall 4: four bots ended the kit at dusk): a spider hunted while the guards
    /// hold (`night_guard`), else the night waited out in a hut.
    fn bow_kit_night(
        &mut self,
        w: &World,
        r: &BowKitRules,
        want: Wants,
        tick: u64,
    ) -> Option<Task> {
        let rules = self.table.as_ref()?.survival.clone();
        let guard = night_guard(w, &rules);
        let walled = self.bow_kit_hutted() && closed_in(w);
        if want.string && guard.is_none() {
            if walled {
                // >>> string (4d): a shut hut sees no spider (no ray leaves it; race B's three
                // nights in huts hunted none): with the guards met, out by a wall cell to hold
                // ground, each hut left once.
                let first = self.bow_kit.left_hut != self.bow_kit.hut_at;
                if let Some(t) =
                    self.bow_kit_hut_exit(w, "the guards met: out to hold ground", tick)
                {
                    if first {
                        self.bow_kit.left_hut = self.bow_kit.hut_at;
                        self.bow_kit.hut_exits += 1;
                    }
                    return Some(t);
                }
                // <<< string
            } else {
                if let Some(t) = self.bow_kit_pick(w, r, Wants::STRING, &[], tick, "lying by night")
                {
                    return Some(t);
                }
                if let Some(t) = self.bow_kit_hunt(w, r, Wants::STRING, true, tick) {
                    return Some(t);
                }
                // >>> string (4d): hold ground under the sky, so a spider that sees the bot
                // comes to it (a spider hunts a player it sees within 16), seen as it comes.
                if !self.bow_kit.holding {
                    self.bow_kit.holding = true;
                    self.bow_kit.holds += 1;
                    self.note(
                        tick,
                        "bow kit: holding ground for spiders".to_owned(),
                        format!(
                            "the guards met; stand {}; day time {:?}; {}",
                            self.bow_kit.holds,
                            w.day_time(),
                            line(w, r)
                        ),
                    );
                }
                self.retry_at = tick + crate::RETRY_TICKS;
                return Some(Task::Idle);
                // <<< string
            }
        }
        if walled {
            self.retry_at = tick + crate::RETRY_TICKS * 10;
            return Some(Task::Idle);
        }
        // The hut: a new one unless one is going up.
        let building = self.bow_kit.hut_at.is_some() && !self.hut_done;
        if !building {
            if self.bow_kit.huts >= r.huts {
                return self.bow_kit_end(w, r, tick, "night, no more huts");
            }
            self.hut_done = false;
            self.hut_blocks = 0;
            self.bow_kit.huts += 1;
            // >>> string (4d): a hut ends the stand.
            self.bow_kit.holding = false;
            // <<< string
            self.bow_kit.hut_at = Some(tick);
            let why = guard.unwrap_or_else(|| {
                if want.string {
                    "no spider in reach".to_owned()
                } else {
                    "no string wanted".to_owned()
                }
            });
            self.note(
                tick,
                format!(
                    "bow kit: a hut for the night ({} of {})",
                    self.bow_kit.huts, r.huts
                ),
                format!("{why}; day time {:?}; {}", w.day_time(), line(w, r)),
            );
        }
        if let Some(t) = self.hut_step(w, tick) {
            return Some(t);
        }
        if self.hut_blocks > 0 && closed_in(w) {
            self.retry_at = tick + crate::RETRY_TICKS * 10;
            return Some(Task::Idle);
        }
        self.bow_kit_end(w, r, tick, "night, no hut")
    }

    /// Out of the kit's hut: the head's then the feet's cell of a wall beside the feet dug,
    /// never a furnace, a table or over lava. `None` when no side can be opened.
    fn bow_kit_hut_exit(&mut self, w: &World, why: &str, tick: u64) -> Option<Task> {
        let feet = path::feet_cell(w.body?.pos);
        let mut cells = path::Cells::new(w);
        let at = |c: Cell| w.block_at(world::BlockPos::new(c.0, c.1, c.2));
        let keep = |k: Option<BlockKind>| {
            matches!(
                k,
                Some(BlockKind::Furnace | BlockKind::CraftingTable | BlockKind::Lava)
            )
        };
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let foot: Cell = (feet.0 + dx, feet.1, feet.2 + dz);
            let head: Cell = (foot.0, foot.1 + 1, foot.2);
            if keep(at(head))
                || keep(at(foot))
                || cells.at((foot.0, foot.1 - 1, foot.2)) == path::Class::Lava
            {
                continue;
            }
            for c in [head, foot] {
                if cells.at(c) == path::Class::Solid {
                    self.note(
                        tick,
                        format!("bow kit: out of the hut, dig {c:?}"),
                        format!("{why}; from {feet:?}"),
                    );
                    return Some(Task::Dig(crate::dig::Dig::new(w, c, tick)));
                }
            }
        }
        None
    }

    /// String by rank (wall 4b, `rank_string`): the best source seen, noted with its expected
    /// yield; a cobweb with no walk is dug toward, as the win line's room does
    /// (`end_portal::bow_room_task`). Spiders only when `healthy`. `None` when no source is
    /// taken.
    fn bow_kit_string_source(
        &mut self,
        w: &World,
        r: &BowKitRules,
        need: i32,
        healthy: bool,
        tick: u64,
    ) -> Option<Task> {
        let body = w.body?;
        let webs: Vec<(Cell, f64)> = if self.bow_kit.webs < r.webs {
            crate::exposed_near(w, &[BlockKind::Cobweb])
                .into_iter()
                .filter(|c| !self.refused_now(*c, tick))
                .map(|c| (c, dist(body.pos, centre(c))))
                .collect()
        } else {
            Vec::new()
        };
        // Wall 5: with no sword a cobweb drops nothing. A stone sword from what is held first.
        let webs = if webs.is_empty() || web_tool(w) {
            webs
        } else {
            if let Some(t) = self.bow_kit_web_sword(w, r, &webs, tick) {
                return Some(t);
            }
            Vec::new()
        };
        let spawners = crate::exposed_near(w, &[BlockKind::Spawner]);
        // >>> string (4d): unseen spiders noted, never ranked.
        if healthy {
            self.bow_kit_note_unseen_spiders(w, r, tick);
        }
        // <<< string
        let spiders: Vec<(i32, EntityKind, [f64; 3], f64)> = if healthy {
            w.entities
                .iter()
                .filter(|(id, e)| {
                    !e.dead
                        && matches!(e.kind, EntityKind::Spider | EntityKind::CaveSpider)
                        && !self.refused_prey.contains(id)
                })
                .map(|(id, e)| (*id, e.kind, e.pos, dist(body.pos, e.pos)))
                .filter(|x| x.3 <= r.radius)
                // >>> string (4d): after the radius, so only the near are judged.
                .filter(|x| crate::seen::entity_id_seen(w, x.0))
                // <<< string
                .collect()
        } else {
            Vec::new()
        };
        let picks = rank_string(r, need, &webs, &spawners, &spiders);
        for p in picks.into_iter().take(crate::hunt::CANDIDATES) {
            let what = match p.class {
                StringClass::Cobweb => format!("{} cobwebs seen", webs.len()),
                StringClass::SpawnerCaveSpider => "a cave spider by a seen spawner".to_owned(),
                StringClass::Spider => "a spider (the jar's 0 to 2 string)".to_owned(),
            };
            let why = format!(
                "expected yield {:.1} string for {need} wanted ({what}), {:.0} off",
                p.expected, p.dist
            );
            let t = match (p.class, p.id, p.kind) {
                (StringClass::Cobweb, _, _) => {
                    self.bow_kit_dig_at(w, r, BlockKind::Cobweb, p.cell, &why, tick)
                }
                (_, Some(id), Some(kind)) => self.bow_kit_hunt_one(w, r, id, kind, false, tick),
                _ => None,
            };
            if let Some(t) = t {
                self.bow_kit.picks += 1;
                self.note(
                    tick,
                    format!("bow kit: string source {:?}", p.class),
                    format!("pick {}; {why}", self.bow_kit.picks),
                );
                return Some(t);
            }
        }
        None
    }

    /// A stone sword made by a seen cobweb, from what is held where the bot stands (`WEB_SWORD_ROW`,
    /// no trip for wood or stone), at most `web_sword_acts` acts. `None`: the cobwebs wait, noted.
    fn bow_kit_web_sword(
        &mut self,
        w: &World,
        r: &BowKitRules,
        webs: &[(Cell, f64)],
        tick: u64,
    ) -> Option<Task> {
        for (c, d) in webs {
            if self.bow_kit.web_bare.contains(c) {
                continue;
            }
            self.bow_kit.web_bare.push(*c);
            self.note(
                tick,
                format!("bow kit: cobweb at {c:?} drops nothing with no sword"),
                format!("{d:.0} off; {}", line_short(w)),
            );
        }
        let why = if craft::count(w, ItemKind::Cobblestone) < 2
            && craft::count(w, ItemKind::CobbledDeepslate) < 2
        {
            "under 2 stone held".to_owned()
        } else if self.bow_kit.web_sword_acts >= r.web_sword_acts {
            format!("{} acts spent", self.bow_kit.web_sword_acts)
        } else {
            let er = self.table.as_ref()?.end_kit.clone();
            let row = crate::make::Row {
                id: WEB_SWORD_ROW.to_owned(),
                needs: Vec::new(),
                provides: crate::make::Need::parse("item:stone_sword")
                    .map(|need| vec![(need, 1)])
                    .unwrap_or_default(),
                holds: Vec::new(),
                spares: Vec::new(),
                wants: Vec::new(),
                act: None,
            };
            match self.kit_row_step(w, &er, &row, tick) {
                RowStep::Task(Some(t)) => {
                    self.bow_kit.web_sword_acts += 1;
                    self.note(
                        tick,
                        "bow kit: stone sword for a cobweb".to_owned(),
                        format!(
                            "act {} of {}; {} webs seen",
                            self.bow_kit.web_sword_acts,
                            r.web_sword_acts,
                            webs.len()
                        ),
                    );
                    return Some(t);
                }
                RowStep::Task(None) => "no place for its table".to_owned(),
                RowStep::Over(why) => why,
            }
        };
        if self.bow_kit.web_sword_said.as_deref() != Some(why.as_str()) {
            self.note(
                tick,
                format!("bow kit: no sword for the cobweb ({why})"),
                line_short(w),
            );
            self.bow_kit.web_sword_said = Some(why);
        }
        None
    }

    /// The wait for the night and the night hunt's budgets (wall 4c), once the give-up clock has
    /// run out by day at `from`. `Some(t)`: the kit's answer this tick; `None`: the flow below
    /// goes on (the day's steps while waiting, `bow_kit_night` once dusk is near). `night`: the
    /// day time is night; `dark`: night or dusk near; `sky`: under the open sky or in the kit's
    /// hut.
    fn bow_kit_night_budget(
        &mut self,
        w: &World,
        r: &BowKitRules,
        want: Wants,
        (night, dark, sky): (bool, bool, bool),
        from: u64,
        tick: u64,
    ) -> Option<Option<Task>> {
        if !want.string {
            let why = "3 string held";
            if self.bow_kit.night_begun.is_some() {
                self.note(
                    tick,
                    format!("bow kit: night hunt over ({why})"),
                    line(w, r),
                );
            }
            self.bow_kit.night_from = None;
            self.bow_kit.night_begun = None;
            return None;
        }
        let Some(begun) = self.bow_kit.night_begun else {
            // Under ground by day: the climb starts early enough to stand on the surface before
            // the dusk margin (main's term on wall 4c). Its eta is the blocks up the bot's own
            // column as seen (`column_up`, wall 4c fault 3: race 46220686534 lane 1's eta read 0
            // from a stale sky height while the land rose 9 blocks) times `climb_block_ticks`;
            // with a solid block up there that no source sees, the longest climb is assumed
            // (`SKY_CHECK` blocks), so a refusal is decided early.
            if !dark
                && !sky
                && let Some(t) = w.day_time()
                && let Some(b) = w.body
            {
                let feet = path::feet_cell(b.pos);
                let (up, seen) = match column_up(w, feet) {
                    Some(u) => (u, "seen"),
                    None => (world::stage::SKY_CHECK, "unseen, the longest assumed"),
                };
                let eta = u64::try_from(up).unwrap_or(0) * r.climb_block_ticks;
                let left =
                    u64::try_from((world::time::ticks_to_dusk(t) - crate::DUSK_MARGIN).max(0))
                        .unwrap_or(0);
                if eta <= left {
                    if !self.bow_kit.climb_noted {
                        self.bow_kit.climb_noted = true;
                        self.note(
                            tick,
                            format!(
                                "bow kit: climbing for the night (eta {eta}, dusk at {})",
                                world::time::DUSK
                            ),
                            format!(
                                "{up} blocks up the column ({seen}) at {} ticks a block; day time {t}, {left} ticks before the dusk margin",
                                r.climb_block_ticks
                            ),
                        );
                    }
                    // The flow climbs (`stairs_to_surface`).
                    return Some(None);
                }
            }
            // Too late to be up before dark, or dark already, with no hut: the bot never climbs
            // into a dark surface, and it never sits out the night under ground either (wall 4c
            // fault 2: races 46220686534 and 46220689423 idled 11,800 and 7,400 ticks to dawn
            // for nothing): the kit ends at once and the run goes on (main's decision).
            if !sky && (dark || !self.bow_kit.climb_noted) {
                self.bow_kit.night_up_refused = true;
                self.note(
                    tick,
                    "bow kit: night up refused (dark, no hut)".to_owned(),
                    format!("day time {:?}; {}", w.day_time(), line(w, r)),
                );
                return Some(self.bow_kit_end(
                    w,
                    r,
                    tick,
                    "the night gave no string (dark, under ground)",
                ));
            }
            if night {
                self.bow_kit.night_begun = Some(tick);
                let guard = self
                    .table
                    .as_ref()
                    .map(|t| night_guard(w, &t.survival))
                    .unwrap_or_else(|| Some("no table".to_owned()));
                let how = guard.map_or(
                    "the guards met: a spider in reach is hunted".to_owned(),
                    |g| format!("{g}: no hunt, the hut"),
                );
                self.note(
                    tick,
                    "bow kit: night hunt begun".to_owned(),
                    format!(
                        "{} ticks waited; {how}; budget {}; {}",
                        tick.saturating_sub(from),
                        r.night_budget,
                        line(w, r)
                    ),
                );
                return None;
            }
            if tick.saturating_sub(from) >= r.dusk_wait {
                let why = format!("no dusk within {} ticks", r.dusk_wait);
                self.note(
                    tick,
                    format!("bow kit: night hunt over ({why})"),
                    line(w, r),
                );
                return Some(self.bow_kit_end(w, r, tick, &why));
            }
            return None;
        };
        let over = if !night {
            Some("dawn".to_owned())
        } else if tick.saturating_sub(begun) >= r.night_budget {
            Some(format!("{} ticks spent", r.night_budget))
        } else {
            None
        };
        let why = over?;
        self.note(
            tick,
            format!("bow kit: night hunt over ({why})"),
            format!(
                "{} night hunts, {} huts; {}",
                self.bow_kit.night_hunts,
                self.bow_kit.huts,
                line(w, r)
            ),
        );
        Some(self.bow_kit_end(w, r, tick, "the night gave no string"))
    }

    /// Ended by the flow before the kit ended itself (wall 4b: every end of the kit writes its
    /// reason): the bot counted ready, went on not ready, or left the overworld. A no-op when the
    /// kit never began or is over.
    pub fn bow_kit_close(&mut self, w: &World, tick: u64, why: &str) {
        if self.bow_kit.begun.is_none() || self.bow_kit.ended.is_some() {
            return;
        }
        let r = self.bow_kit_rules(tick);
        self.bow_kit_end(w, &r, tick, why);
    }

    /// The kit over, noted with what is held, the ticks spent and the string by source.
    fn bow_kit_end(&mut self, w: &World, r: &BowKitRules, tick: u64, why: &str) -> Option<Task> {
        self.bow_kit.ended = Some(tick);
        self.bow_kit.why = Some(why.to_owned());
        let n = |k: ItemKind| craft::count(w, k);
        let k = &self.bow_kit;
        let how = format!(
            "{} ticks, {} walks, {} cobwebs, {} gravel, {} huts, {} night hunts, {} pickups; {}; {}",
            k.spent(tick),
            k.walks,
            k.webs,
            k.gravel_digs,
            k.huts,
            k.night_hunts,
            k.pickups,
            k.by_source.text(),
            line(w, r)
        );
        self.note(
            tick,
            format!(
                "bow kit: {why}, bow {}, {} string of 3, {} feathers, arrows {} of {}",
                n(ItemKind::Bow),
                n(ItemKind::String),
                n(ItemKind::Feather),
                n(ItemKind::Arrow),
                r.arrows
            ),
            how,
        );
        None
    }

    /// A step of the end kit's bow row where the bot stands; `None` when the row is over here.
    #[allow(clippy::too_many_arguments)]
    fn bow_kit_make(
        &mut self,
        w: &World,
        r: &BowKitRules,
        bow: bool,
        arrows: i32,
        string: i32,
        feathers: i32,
        tick: u64,
    ) -> Option<Task> {
        // The end kit's rules for its row, with this kit's arrows and no pickaxes or spare sticks
        // (the Nether kit holds the pickaxes).
        let mut er = self.table.as_ref()?.end_kit.clone();
        er.arrows = r.arrows;
        er.bow_pickaxes = 0;
        er.bow_sticks = 0;
        let row = end_portal::bow_row(&er, bow, arrows, string, feathers);
        match self.kit_row_step(w, &er, &row, tick) {
            RowStep::Task(Some(t)) => {
                let l = line(w, r);
                self.note(tick, "bow kit: make".to_owned(), l);
                Some(t)
            }
            RowStep::Task(None) => {
                self.retry_at = tick + crate::RETRY_TICKS;
                Some(Task::Idle)
            }
            RowStep::Over(why) => {
                if self.bow_kit.row_said.as_deref() != Some(why.as_str()) {
                    let l = line(w, r);
                    self.note(tick, format!("bow kit: row over ({why})"), l);
                    self.bow_kit.row_said = Some(why);
                }
                None
            }
        }
    }

    /// String, feathers or flint lying within `pick_radius`: walked to, nearest first.
    fn bow_kit_pick(
        &mut self,
        w: &World,
        r: &BowKitRules,
        want: Wants,
        also: &[ItemKind],
        tick: u64,
        what: &str,
    ) -> Option<Task> {
        let body = w.body?;
        let wanted: Vec<ItemKind> = [
            (want.string, ItemKind::String),
            (want.feathers, ItemKind::Feather),
            (want.flint, ItemKind::Flint),
        ]
        .into_iter()
        .filter(|x| x.0)
        .map(|x| x.1)
        .chain(also.iter().copied())
        .collect();
        let mut lying: Vec<(f64, i32, ItemKind, [f64; 3])> = w
            .entities
            .iter()
            .filter(|(_, e)| !e.dead)
            .filter_map(|(id, e)| {
                e.item()
                    .filter(|(k, _)| wanted.contains(k))
                    .map(|(k, _)| (dist(e.pos, body.pos), *id, k, e.pos))
            })
            .filter(|x| x.0 <= r.pick_radius)
            // >>> string (4d): an item is walked to only when seen.
            .filter(|x| crate::seen::entity_id_seen(w, x.1))
            // <<< string
            .collect();
        lying.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (d, _, kind, p) in lying {
            let c = path::feet_cell(p);
            if self.refused_now(c, tick) {
                continue;
            }
            let mut walk = Walk::new(c, Goal::Near { pos: c, range: 0.8 }, Arrive::Goal, tick);
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.walks += 1;
                if kind == ItemKind::String {
                    self.bow_kit.last_source = Some(Source::Pickup);
                }
                let l = line(w, r);
                self.note(
                    tick,
                    format!("bow kit: pick up {kind:?} at {c:?}"),
                    format!("{what}, {d:.0} off; {l}"),
                );
                return Some(Task::Explore(walk));
            }
            self.expanded += walk.expanded;
            self.refuse(c, tick);
        }
        None
    }

    /// The nearest chicken (feathers) or spider (string) seen within `radius` with a way to it;
    /// by `night`, spiders only (the caller holds the night's guards).
    fn bow_kit_hunt(
        &mut self,
        w: &World,
        r: &BowKitRules,
        want: Wants,
        night: bool,
        tick: u64,
    ) -> Option<Task> {
        let body = w.body?;
        // >>> string (4d): unseen spiders noted, never hunted.
        if want.string {
            self.bow_kit_note_unseen_spiders(w, r, tick);
        }
        // <<< string
        let kinds: Vec<(EntityKind, &str)> = [
            (want.feathers && !night, EntityKind::Chicken, "feathers"),
            (want.string, EntityKind::Spider, "string"),
            (want.string, EntityKind::CaveSpider, "string"),
        ]
        .into_iter()
        .filter(|x| x.0)
        .map(|x| (x.1, x.2))
        .collect();
        let mut prey: Vec<(f64, i32, EntityKind, &str)> = w
            .entities
            .iter()
            .filter(|(id, e)| !e.dead && !self.refused_prey.contains(id))
            .filter_map(|(id, e)| {
                kinds
                    .iter()
                    .find(|k| k.0 == e.kind)
                    .map(|k| (dist(e.pos, body.pos), *id, e.kind, k.1))
            })
            .filter(|x| x.0 <= r.radius)
            // >>> string (4d): a chicken or a spider is prey only when seen.
            .filter(|x| crate::seen::entity_id_seen(w, x.1))
            // <<< string
            .collect();
        prey.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        prey.into_iter()
            .take(crate::hunt::CANDIDATES)
            .find_map(|(_, id, kind, _)| self.bow_kit_hunt_one(w, r, id, kind, night, tick))
    }

    /// One chicken (feathers) or spider (string) hunted when a way to it is found, noted; else
    /// refused as prey.
    fn bow_kit_hunt_one(
        &mut self,
        w: &World,
        r: &BowKitRules,
        id: i32,
        kind: EntityKind,
        night: bool,
        tick: u64,
    ) -> Option<Task> {
        let d = dist(w.body?.pos, w.entities.get(&id)?.pos);
        let item = if kind == EntityKind::Chicken {
            "feathers"
        } else {
            "string"
        };
        // >>> string (4d): a sighted hunt: to a seen stand within reach, the prey followed only
        // while seen.
        let mut h = crate::hunt::Hunt::sighted(w, id, kind, tick);
        // <<< string
        h.extra = vec![ItemKind::Feather, ItemKind::String];
        if !h.reachable(w, tick) {
            self.refused_prey.push(id);
            return None;
        }
        let l = line(w, r);
        let what = if night {
            self.bow_kit.night_hunts += 1;
            self.bow_kit.last_source = Some(Source::NightHunt);
            format!("bow kit: night hunt {kind:?} {id} for {item}")
        } else {
            if item == "string" {
                self.bow_kit.last_source = Some(Source::DayHunt);
            }
            format!("bow kit: hunt {kind:?} {id} for {item}")
        };
        // >>> string (4d): the last hunt's prey gone without a kill: the next seen one, noted.
        if let Some((old, old_kind)) = self.bow_kit.hunted
            && old != id
            && self.refused_prey.contains(&old)
        {
            self.bow_kit.retargets += 1;
            self.note(
                tick,
                format!("bow kit: retarget after {old_kind:?} {old}"),
                format!(
                    "now {kind:?} {id}, {d:.0} off; retarget {}",
                    self.bow_kit.retargets
                ),
            );
        }
        self.bow_kit.hunted = Some((id, kind));
        // <<< string
        self.note(tick, what, format!("{d:.0} off; {l}"));
        Some(Task::Hunt(Box::new(h)))
    }

    /// The nearest block of `kind` seen with a face to the air (`exposed_near`), cut: gravel
    /// for flint (a cobweb goes through `bow_kit_string_source`, which asks for a sword).
    fn bow_kit_dig(
        &mut self,
        w: &World,
        r: &BowKitRules,
        kind: BlockKind,
        tick: u64,
    ) -> Option<Task> {
        let c = crate::exposed_near(w, &[kind])
            .into_iter()
            .find(|c| !self.refused_now(*c, tick))?;
        self.bow_kit_dig_at(w, r, kind, c, "the nearest seen", tick)
    }

    /// A seen block of `kind` at `c` cut: walked to, or, with no walk, dug toward through the
    /// rock as the win line's room does for its cobwebs (wall 4b: "Gravel refused (route
    /// Partial)" in both typecraft bots); refused only when neither is found.
    fn bow_kit_dig_at(
        &mut self,
        w: &World,
        r: &BowKitRules,
        kind: BlockKind,
        c: Cell,
        why: &str,
        tick: u64,
    ) -> Option<Task> {
        let mut walk = Walk::to_dig(c, tick);
        let (tries, of) = if kind == BlockKind::Cobweb {
            self.bow_kit.webs += 1;
            (self.bow_kit.webs, r.webs)
        } else {
            self.bow_kit.gravel_digs += 1;
            (self.bow_kit.gravel_digs, r.gravel_digs)
        };
        if kind == BlockKind::Cobweb {
            self.bow_kit.last_source = Some(Source::Cobweb);
        }
        if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
            self.walks += 1;
            let l = line(w, r);
            self.note(
                tick,
                format!("bow kit: cut {kind:?} at {c:?}"),
                format!("{why}; try {tries} of {of}; {l}"),
            );
            return Some(Task::ToLog(walk));
        }
        self.expanded += walk.expanded;
        let no_walk = format!("no walk (route {:?})", walk.route);
        let what = format!("the {kind:?}");
        if let Some(t) = self.dig_toward(w, c, true, (&what, &no_walk), tick) {
            self.note(
                tick,
                format!("bow kit: dig toward the {kind:?} at {c:?}"),
                format!("{no_walk}; {why}; try {tries} of {of}"),
            );
            return Some(t);
        }
        self.note(
            tick,
            format!("bow kit: {kind:?} at {c:?} refused"),
            format!("{no_walk}, no dig toward it; try {tries} of {of}"),
        );
        self.refuse(c, tick);
        None
    }
}
