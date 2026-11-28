//! The pre-Nether bow kit (issue 76, docs/problems/bow-mobs.md wall 1): no `fortress` snapshot
//! held a bow, arrows, string or feathers (probe 46171938966), and the bow kit was made only in
//! the end kit, after the Nether. So the race's second surface phase (`Plan::clean_flow`, the kit
//! held, under the open sky) makes a bow and arrows before the bot counts as `ready`.
//!
//! What it does, by day and on its own clock (`[bow_kit]` in config/goals.toml):
//! - what can be made from what is held is made first, through the end kit's row
//!   (`end_portal::bow_row`, `Plan::kit_row_step`): the bow from 3 string, then 4 arrows for each
//!   feather, flint and stick held (flint redug from the gravel held);
//! - drops of string, feathers or flint lying within `pick_radius` are picked up;
//! - a chicken (feathers) or a spider (string) SEEN within `radius` is hunted, never under
//!   `danger_health` and never a spider by night;
//! - a cobweb SEEN with a face to the air (`exposed_near`, the shared no X-ray helper) is cut for
//!   string; gravel the same way when flint is wanted and none is held;
//! - with nothing in sight, explore walks look further, up to `walks`.
//!
//! It ends (a note each time, with the string, feathers and arrows held and the ticks spent): the
//! bow and `arrows` held; the bow and fewer arrows once nothing more is in reach (the bot is ready
//! with what it has); dusk (`night_wait` 0: the night is never walked); the clock; or no more
//! walks. A bot resumed from a `ready` snapshot runs it too: the planner's state is not kept, so
//! `clean_flow` comes back here under the open sky.

use data::{BlockKind, EntityKind, ItemKind};
use world::World;

use crate::end_portal::{self, RowStep};
use crate::path::{self, Goal};
use crate::walk::{Arrive, Walk};
use crate::{Plan, Task, craft};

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
    pub radius: f64,
    pub pick_radius: f64,
    pub walks: u32,
    pub webs: u32,
    pub gravel_digs: u32,
}

impl Default for BowKitRules {
    /// Off: a table without `[bow_kit]` makes no bow before the Nether.
    fn default() -> Self {
        Self {
            on: false,
            arrows: 16,
            ticks: 0,
            night_wait: 0,
            radius: 48.0,
            pick_radius: 24.0,
            walks: 0,
            webs: 0,
            gravel_digs: 0,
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

/// The kit's state across ticks (`Plan::bow_kit`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BowKitState {
    /// The tick the kit began, and the tick it ended (with why).
    pub begun: Option<u64>,
    pub ended: Option<u64>,
    pub why: Option<String>,
    /// The night's start while the kit sits one out.
    pub night_since: Option<u64>,
    /// Explore walks, cobwebs and gravel tried.
    pub walks: u32,
    pub webs: u32,
    pub gravel_digs: u32,
    /// The last "row over" said, so it is noted once.
    pub row_said: Option<String>,
    #[serde(skip)]
    pub rules: Option<BowKitRules>,
}

impl BowKitState {
    /// The ticks the kit spent on the overworld: from its start to its end (or `now`).
    pub fn spent(&self, now: u64) -> u64 {
        self.begun
            .map_or(0, |b| self.ended.unwrap_or(now).saturating_sub(b))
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
}

/// The kit in one line, for the notes: the end kit's line with the arrows wanted.
fn line(w: &World, r: &BowKitRules) -> String {
    format!("{} (arrows wanted {})", end_portal::bow_line(w), r.arrows)
}

impl Plan {
    /// The kit's task this tick, or `None` once it is over (or off, or not under the open sky:
    /// the clean flow climbs first). Called by `clean_flow` before the `ready` test.
    pub fn bow_kit_task(&mut self, w: &World, tick: u64) -> Option<Task> {
        if self.bow_kit.ended.is_some() {
            return None;
        }
        let r = match self.bow_kit.rules.clone() {
            Some(r) => r,
            None => {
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
        };
        if !r.on || !world::stage::open_sky(w) {
            return None;
        }
        let begun = match self.bow_kit.begun {
            Some(b) => b,
            None => {
                self.bow_kit.begun = Some(tick);
                let l = line(w, &r);
                self.note(
                    tick,
                    "bow kit: begun".to_owned(),
                    format!("under the open sky before ready; {l}"),
                );
                tick
            }
        };
        let n = |k: ItemKind| craft::count(w, k);
        let bow = n(ItemKind::Bow) >= 1;
        let arrows = n(ItemKind::Arrow);
        let (string, feathers) = (n(ItemKind::String), n(ItemKind::Feather));
        let (flint, gravel) = (n(ItemKind::Flint), n(ItemKind::Gravel));
        if bow && arrows >= r.arrows {
            return self.bow_kit_end(w, &r, tick, "held");
        }
        let spent = tick.saturating_sub(begun);
        if spent >= r.ticks {
            return self.bow_kit_end(w, &r, tick, "clock out");
        }
        // The night: sat out up to `night_wait`, never walked.
        let night = w.day_time().is_some_and(world::time::is_night);
        if night || self.dusk_near(w, tick) {
            let since = *self.bow_kit.night_since.get_or_insert(tick);
            if tick.saturating_sub(since) >= r.night_wait {
                return self.bow_kit_end(w, &r, tick, "night");
            }
            self.retry_at = tick + crate::RETRY_TICKS * 10;
            return Some(Task::Idle);
        }
        self.bow_kit.night_since = None;
        // What can be made now: the bow from 3 string, arrows from the feathers held.
        let makes_bow = !bow && string >= 3;
        let sets = ((r.arrows - arrows).max(0) + 3) / 4;
        let makes_arrows = sets > 0 && feathers > 0 && flint + gravel > 0;
        if (makes_bow || makes_arrows)
            && let Some(t) = self.bow_kit_make(w, &r, bow, arrows, string, feathers, tick)
        {
            return Some(t);
        }
        let want = wants(&r, bow, arrows, string, feathers, flint, gravel);
        if !want.any() {
            let why = if bow { "as far as it goes" } else { "no bow" };
            return self.bow_kit_end(w, &r, tick, why);
        }
        if let Some(t) = self.bow_kit_pick(w, &r, want, tick) {
            return Some(t);
        }
        let danger = self
            .table
            .as_ref()
            .map_or(8.0, |t| t.survival.danger_health);
        if w.player.health.is_some_and(|h| h > danger)
            && let Some(t) = self.bow_kit_hunt(w, &r, want, tick)
        {
            return Some(t);
        }
        if want.string
            && self.bow_kit.webs < r.webs
            && let Some(t) = self.bow_kit_dig(w, &r, BlockKind::Cobweb, tick)
        {
            return Some(t);
        }
        if want.flint
            && self.bow_kit.gravel_digs < r.gravel_digs
            && let Some(t) = self.bow_kit_dig(w, &r, BlockKind::Gravel, tick)
        {
            return Some(t);
        }
        if self.bow_kit.walks >= r.walks {
            return self.bow_kit_end(w, &r, tick, "no more walks");
        }
        self.bow_kit.walks += 1;
        let why = format!(
            "bow kit: nothing in sight, look {} of {}; {}",
            self.bow_kit.walks,
            r.walks,
            line(w, &r)
        );
        if let Some(t) = self.explore_walk(w, tick, &why) {
            return Some(t);
        }
        self.retry_at = tick + crate::RETRY_TICKS;
        Some(Task::Idle)
    }

    /// The kit over, noted with what is held and the ticks spent.
    fn bow_kit_end(&mut self, w: &World, r: &BowKitRules, tick: u64, why: &str) -> Option<Task> {
        self.bow_kit.ended = Some(tick);
        self.bow_kit.why = Some(why.to_owned());
        let n = |k: ItemKind| craft::count(w, k);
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
            format!(
                "{} ticks, {} walks, {} cobwebs, {} gravel; {}",
                self.bow_kit.spent(tick),
                self.bow_kit.walks,
                self.bow_kit.webs,
                self.bow_kit.gravel_digs,
                line(w, r)
            ),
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
    fn bow_kit_pick(&mut self, w: &World, r: &BowKitRules, want: Wants, tick: u64) -> Option<Task> {
        let body = w.body?;
        let wanted: Vec<ItemKind> = [
            (want.string, ItemKind::String),
            (want.feathers, ItemKind::Feather),
            (want.flint, ItemKind::Flint),
        ]
        .into_iter()
        .filter(|x| x.0)
        .map(|x| x.1)
        .collect();
        let d = |p: &[f64; 3]| {
            (0..3)
                .map(|i| (p[i] - body.pos[i]).powi(2))
                .sum::<f64>()
                .sqrt()
        };
        let mut lying: Vec<(f64, i32, [f64; 3])> = w
            .entities
            .iter()
            .filter(|(_, e)| !e.dead && e.item().is_some_and(|(k, _)| wanted.contains(&k)))
            .map(|(id, e)| (d(&e.pos), *id, e.pos))
            .filter(|x| x.0 <= r.pick_radius)
            .collect();
        lying.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (dist, _, p) in lying {
            let c = path::feet_cell(p);
            if self.refused_now(c, tick) {
                continue;
            }
            let mut walk = Walk::new(c, Goal::Near { pos: c, range: 0.8 }, Arrive::Goal, tick);
            if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
                self.walks += 1;
                let l = line(w, r);
                self.note(
                    tick,
                    format!("bow kit: pick up at {c:?}"),
                    format!("{dist:.0} off; {l}"),
                );
                return Some(Task::Explore(walk));
            }
            self.expanded += walk.expanded;
            self.refuse(c, tick);
        }
        None
    }

    /// The nearest chicken (feathers) or spider (string) seen within `radius` with a way to it.
    fn bow_kit_hunt(&mut self, w: &World, r: &BowKitRules, want: Wants, tick: u64) -> Option<Task> {
        let body = w.body?;
        let kinds: Vec<(EntityKind, &str)> = [
            (want.feathers, EntityKind::Chicken, "feathers"),
            (want.string, EntityKind::Spider, "string"),
            (want.string, EntityKind::CaveSpider, "string"),
        ]
        .into_iter()
        .filter(|x| x.0)
        .map(|x| (x.1, x.2))
        .collect();
        let d = |p: [f64; 3]| {
            (0..3)
                .map(|i| (p[i] - body.pos[i]).powi(2))
                .sum::<f64>()
                .sqrt()
        };
        let mut prey: Vec<(f64, i32, EntityKind, &str)> = w
            .entities
            .iter()
            .filter(|(id, e)| !e.dead && !self.refused_prey.contains(id))
            .filter_map(|(id, e)| {
                kinds
                    .iter()
                    .find(|k| k.0 == e.kind)
                    .map(|k| (d(e.pos), *id, e.kind, k.1))
            })
            .filter(|x| x.0 <= r.radius)
            .collect();
        prey.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (dist, id, kind, item) in prey.into_iter().take(crate::hunt::CANDIDATES) {
            let mut h = crate::hunt::Hunt::new(w, id, kind, tick);
            h.extra = vec![ItemKind::Feather, ItemKind::String];
            if h.reachable(w, tick) {
                let l = line(w, r);
                self.note(
                    tick,
                    format!("bow kit: hunt {kind:?} {id} for {item}"),
                    format!("{dist:.0} off; {l}"),
                );
                return Some(Task::Hunt(Box::new(h)));
            }
            self.refused_prey.push(id);
        }
        None
    }

    /// The nearest block of `kind` seen with a face to the air (`exposed_near`), cut: a cobweb
    /// for string, gravel for flint.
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
        let mut walk = Walk::to_dig(c, tick);
        let (tries, of) = if kind == BlockKind::Cobweb {
            self.bow_kit.webs += 1;
            (self.bow_kit.webs, r.webs)
        } else {
            self.bow_kit.gravel_digs += 1;
            (self.bow_kit.gravel_digs, r.gravel_digs)
        };
        if walk.route_now(w, tick) && walk.route == Some(path::Status::Found) {
            self.walks += 1;
            let l = line(w, r);
            self.note(
                tick,
                format!("bow kit: cut {kind:?} at {c:?}"),
                format!("try {tries} of {of}; {l}"),
            );
            return Some(Task::ToLog(walk));
        }
        self.expanded += walk.expanded;
        self.note(
            tick,
            format!("bow kit: {kind:?} at {c:?} refused"),
            format!("no walk (route {:?}); try {tries} of {of}", walk.route),
        );
        self.refuse(c, tick);
        None
    }
}
