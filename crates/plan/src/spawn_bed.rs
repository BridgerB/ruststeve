//! The bed at the work (issue 81, approach 10 in docs/problems/recovery.md): a bed held by day
//! is put down where the bot mines and used at once, so the respawn point is set there, and it
//! is left standing in the morning. A death then respawns the bot beside its work (and its
//! pickaxe cache), not at the world spawn.
//!
//! Races 47241013581 and 47254821319 (approach 8): every respawn was at the world spawn, far from
//! the caves where the bots died; trips refused for far walks and the window, and a new stage
//! after the first death came no more often than with recovery off.
//!
//! The game's rule (`ServerPlayer.startSleepInBed`, brain note `beds`): the respawn point is set
//! (`block.minecraft.set_spawn`) before the time and monster checks, so a bed used by day sets it
//! and then refuses the sleep (`block.minecraft.bed.no_sleep`). The overworld's bed rule:
//! can_set_spawn "always". A respawn point needs its bed standing: dug, it is gone.
//!
//! - **Put down** (`Plan::spawn_bed_step`, from the cache gate): in the overworld before the Nether
//!   leg, by day, out of danger, above the deep line, a bed held, a pickaxe of stone up held (the
//!   bot is at its mining), no bed placed by the night's flow, and no bed at the work yet (or the
//!   last more than `[cache] reach` off). Placed beside the feet (`bed::spot`) and used.
//! - **Kept**: the morning's pick-up leaves it standing (`Plan::spawn_bed_keeps`); at dusk it is
//!   the night's bed when within `NIGHT_REACH` (`Plan::spawn_bed_night`).
//!
//! Every step writes a ledger note ("bed at the work ..."). No X-ray: the bed is the bot's own.

use data::BlockKind;
use world::{Act, BlockPos, World};

use crate::bed::{BedRules, bed_held, is_bed_block, sleep_time, spot};
use crate::path::{self, Cell};
use crate::recover::{Rules, dist};
use crate::{Plan, Task};

/// Tries to put the bed down and have the respawn point said, a place, before the bed at the work
/// is given up for the run: the bed's own `tries` (3) for a night.
pub const TRIES: u32 = 3;
/// At dusk the bed at the work is the night's bed within this many blocks of the feet: a walk of
/// 48 blocks at the measured 22 ticks a block (`[walk] ticks_per_block`) is about 1,060 ticks,
/// inside the night flow's `DUSK_MARGIN` of 1,200.
pub const NIGHT_REACH: f64 = 48.0;

/// Where the bed at the work stands. A closed set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Stage {
    #[default]
    Idle,
    /// The look turning to the bed's facing before it is placed at `foot`.
    Settle { foot: Cell, head: Cell, since: u64 },
    /// Placed: the block update awaited.
    Placing { foot: Cell, head: Cell, since: u64 },
    /// Used: the server's `set_spawn` awaited (since a server tick).
    Used {
        foot: Cell,
        head: Cell,
        since: u64,
        at: u64,
    },
}

/// The bed at the work's state (`RecoverState::spawn_bed`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SpawnBed {
    pub stage: Stage,
    /// The bed standing with the respawn point set at it: foot and head.
    pub at: Option<(Cell, Cell)>,
    pub tries: u32,
    pub over: bool,
    /// Counts for the summary: respawn points set, mornings it was left standing, nights slept
    /// at it.
    pub set: u32,
    pub kept: u32,
    pub nights: u32,
    /// Craft steps begun toward the bed from wool held (`spawn_bed_craft`).
    pub crafts: u32,
    /// The bed at the work found gone (noted once a bed).
    pub gone: bool,
    /// The day a lone bed was kept in hand for the night, not put down (noted once a day).
    pub carried_noted: Option<i64>,
}

fn centre(c: Cell) -> [f64; 3] {
    [
        f64::from(c.0) + 0.5,
        f64::from(c.1) + 0.5,
        f64::from(c.2) + 0.5,
    ]
}

fn overworld(w: &World) -> bool {
    w.dimension
        .as_ref()
        .is_some_and(|d| d.name == crate::stronghold::OVERWORLD)
}

fn bed_at(w: &World, c: Cell) -> bool {
    is_bed_block(w.block_at(BlockPos::new(c.0, c.1, c.2)))
}

/// A pickaxe of stone up held: the bot is at its mining (the cache's own tiers).
fn mining(w: &World) -> bool {
    let held = crate::held(w);
    [
        data::ItemKind::StonePickaxe,
        data::ItemKind::CopperPickaxe,
        data::ItemKind::IronPickaxe,
        data::ItemKind::DiamondPickaxe,
        data::ItemKind::NetheritePickaxe,
    ]
    .iter()
    .any(|k| held.get(k).copied().unwrap_or(0) > 0)
}

impl Plan {
    /// No window, no click and no act in hand: a use may go out.
    fn spawn_bed_hands_free(&self, w: &World) -> bool {
        w.window.is_none() && w.click.is_none() && self.acts.is_empty()
    }

    /// The bed at the work's next step (after the cache's): put down, used, the respawn point
    /// confirmed. `None`: nothing to do now.
    pub(crate) fn spawn_bed_step(&mut self, w: &World, rules: &Rules, tick: u64) -> Option<Task> {
        if !rules.cache.as_ref().is_some_and(|c| c.spawn_bed) {
            return None;
        }
        self.spawn_bed_watch(w, tick);
        let bed_rules = BedRules::compiled().ok()?;
        match self.recover.spawn_bed.stage {
            Stage::Idle => self
                .spawn_bed_craft(w, &bed_rules, tick)
                .or_else(|| self.spawn_bed_begin(w, rules, &bed_rules, tick)),
            Stage::Settle { foot, head, since } => {
                self.spawn_bed_settle(w, &bed_rules, foot, head, since, tick)
            }
            Stage::Placing { foot, head, since } => {
                if bed_at(w, foot) && bed_at(w, head) {
                    if !self.spawn_bed_hands_free(w) {
                        return Some(Task::Idle);
                    }
                    self.acts.push(Act::UseOn {
                        pos: BlockPos::new(head.0, head.1, head.2),
                        face: 1,
                    });
                    self.beds.face = None;
                    self.recover.spawn_bed.stage = Stage::Used {
                        foot,
                        head,
                        since: w.session.server_ticks,
                        at: tick,
                    };
                    self.note(
                        tick,
                        format!("bed at the work: placed at {foot:?}, used"),
                        format!("its head {head:?}: the respawn point is set by day"),
                    );
                    return Some(Task::Idle);
                }
                if tick > since + bed_rules.confirm_ticks {
                    self.beds.face = None;
                    self.spawn_bed_failed(
                        w,
                        tick,
                        format!("no bed at {foot:?} after {} ticks", bed_rules.confirm_ticks),
                    );
                    return None;
                }
                Some(Task::Idle)
            }
            Stage::Used {
                foot,
                head,
                since,
                at,
            } => {
                let set = w
                    .player
                    .respawn_set
                    .filter(|(t, _)| *t >= since)
                    .and_then(|(_, p)| p);
                if let Some(p) = set {
                    let sb = &mut self.recover.spawn_bed;
                    sb.at = Some((foot, head));
                    sb.stage = Stage::Idle;
                    sb.set += 1;
                    sb.tries = 0;
                    sb.gone = false;
                    let n = sb.set;
                    self.note(
                        tick,
                        format!("bed at the work: spawn set at ({}, {}, {})", p.x, p.y, p.z),
                        format!("the bed {foot:?} to {head:?}; respawn point {n} of the run"),
                    );
                    return None;
                }
                if let Some(key) = crate::bed::bed_problem(w, since)
                    && key != "block.minecraft.bed.no_sleep"
                {
                    self.spawn_bed_failed(w, tick, format!("the server said {key}"));
                    return None;
                }
                if tick > at + bed_rules.confirm_ticks {
                    self.spawn_bed_failed(
                        w,
                        tick,
                        format!("no set_spawn in {} ticks", bed_rules.confirm_ticks),
                    );
                    return None;
                }
                Some(Task::Idle)
            }
        }
    }

    fn spawn_bed_begin(
        &mut self,
        w: &World,
        rules: &Rules,
        bed_rules: &BedRules,
        tick: u64,
    ) -> Option<Task> {
        let sb = &self.recover.spawn_bed;
        if sb.over || !overworld(w) || self.stash.legs.contains(&"nether".to_owned()) {
            return None;
        }
        let body = w.body?;
        let reach = rules.cache.as_ref().map_or(200.0, |c| c.reach);
        if let Some((foot, _)) = sb.at
            && dist(body.pos, centre(foot)) <= reach
        {
            return None;
        }
        let day_time = w.day_time()?;
        if sleep_time(day_time, bed_rules)
            || world::time::ticks_to_dusk(day_time) < crate::DUSK_MARGIN
            || bed_held(w).is_none()
            || self.beds.placed.is_some()
            || !matches!(self.beds.stage, crate::bed::Stage::Idle)
            || !mining(w)
            || self.stash_danger_now(w)
        {
            return None;
        }
        let line = rules.danger.sea_level - rules.danger.deep;
        if (body.pos[1].floor() as i32) < line {
            return None;
        }
        // A lone bed is carried, the night's bed wherever the dark finds the bot (it sets the
        // respawn point there, at the work); the work's bed is put down by day only with a second
        // bed or three wool of one colour for one (issue 79, races 47542456816 and 47524667413:
        // 4 of 5 beds made went down by day, and at night 3 had no way back to them).
        let beds: i32 = crate::held(w)
            .iter()
            .filter(|(k, _)| crate::bed::is_bed_item(**k))
            .map(|(_, n)| *n)
            .sum();
        let spare = crate::bed::wool_held(w).is_some_and(|(_, n)| n >= crate::bed::WOOL_PER_BED);
        if beds < 2 && !spare {
            let day = w.day_count();
            if self.recover.spawn_bed.carried_noted != day {
                self.recover.spawn_bed.carried_noted = day;
                self.note(
                    tick,
                    "bed at the work: a lone bed carried for the night".to_owned(),
                    "no second bed and no three wool for one: the night's bed sets the respawn point where the dark finds the bot".to_owned(),
                );
            }
            return None;
        }
        let (foot, head, yaw) = spot(w, bed_rules)?;
        self.beds.face = Some(yaw);
        self.recover.spawn_bed.stage = Stage::Settle {
            foot,
            head,
            since: tick,
        };
        let feet = path::feet_cell(body.pos);
        self.note(
            tick,
            format!("bed at the work: put down at {foot:?}"),
            format!(
                "a bed and a pickaxe held by day at {feet:?}, above the deep line y {line}; try {}",
                self.recover.spawn_bed.tries + 1
            ),
        );
        Some(Task::Idle)
    }

    fn spawn_bed_settle(
        &mut self,
        w: &World,
        bed_rules: &BedRules,
        foot: Cell,
        head: Cell,
        since: u64,
        tick: u64,
    ) -> Option<Task> {
        let Some(bed) = bed_held(w) else {
            self.beds.face = None;
            self.spawn_bed_failed(w, tick, "no bed held".to_owned());
            return None;
        };
        if tick < since + bed_rules.settle_ticks {
            return Some(Task::Idle);
        }
        if !self.spawn_bed_hands_free(w) {
            // A window left open (race 47563644720 shore: a craft failed StaleWindow, and the
            // bed's wait for free hands held the bot idle 24,000 ticks): closed, and the wait capped.
            if crate::bed::close_stale_window(self, w, tick) {
                return Some(Task::Idle);
            }
            if tick > since + crate::bed::settle_cap(bed_rules) {
                self.beds.face = None;
                self.spawn_bed_failed(w, tick, "the hands never came free".to_owned());
                return None;
            }
            return Some(Task::Idle);
        }
        match crate::hold::toward(w, bed) {
            crate::hold::Hold::Held => {
                self.acts.push(Act::UseOn {
                    pos: BlockPos::new(foot.0, foot.1 - 1, foot.2),
                    face: 1,
                });
                self.recover.spawn_bed.stage = Stage::Placing {
                    foot,
                    head,
                    since: tick,
                };
            }
            crate::hold::Hold::Act(a) => self.acts.push(a),
            crate::hold::Hold::Wait => {}
            crate::hold::Hold::Missing => {
                self.beds.face = None;
                self.spawn_bed_failed(w, tick, "the bed is not in the inventory".to_owned());
                return None;
            }
        }
        Some(Task::Idle)
    }

    /// A try that came to nothing: counted, and a bed left standing is handed to the night's
    /// flow (picked up in the morning as any other).
    fn spawn_bed_failed(&mut self, w: &World, tick: u64, why: String) {
        let stage = self.recover.spawn_bed.stage;
        let sb = &mut self.recover.spawn_bed;
        sb.stage = Stage::Idle;
        sb.tries += 1;
        if sb.tries >= TRIES {
            sb.over = true;
        }
        let (tries, over) = (sb.tries, sb.over);
        if let Stage::Placing { foot, head, .. } | Stage::Used { foot, head, .. } = stage
            && bed_at(w, foot)
            && bed_at(w, head)
            && self.beds.placed.is_none()
            && let Some(item) = w
                .block_at(BlockPos::new(foot.0, foot.1, foot.2))
                .and_then(|k| k.name())
                .and_then(data::ItemKind::from_name)
        {
            self.beds.placed = Some((foot, head, item));
        }
        self.note(
            tick,
            "bed at the work: not set".to_owned(),
            format!(
                "{why}; try {tries} of {TRIES}{}",
                if over { ": given up for the run" } else { "" }
            ),
        );
    }

    /// The bed at the work broken or burnt (seen where it stood): forgotten, noted once.
    fn spawn_bed_watch(&mut self, w: &World, tick: u64) {
        let Some((foot, head)) = self.recover.spawn_bed.at else {
            return;
        };
        if self.recover.spawn_bed.gone
            || w.block_at(BlockPos::new(foot.0, foot.1, foot.2)).is_none()
            || bed_at(w, foot)
            || bed_at(w, head)
        {
            return;
        }
        self.recover.spawn_bed.gone = true;
        self.recover.spawn_bed.at = None;
        if self.beds.placed.is_some_and(|(f, _, _)| f == foot) {
            self.beds.placed = None;
        }
        self.note(
            tick,
            format!("bed at the work gone at {foot:?}"),
            format!(
                "{:?} stands there: the respawn point went with it",
                w.block_at(BlockPos::new(foot.0, foot.1, foot.2))
            ),
        );
    }

    /// The morning's pick-up asks: the bed placed is the bed at the work, left standing so the
    /// respawn point stays (noted, counted).
    pub(crate) fn spawn_bed_keeps(&mut self, foot: Cell, tick: u64) -> bool {
        if self.recover.spawn_bed.at.map(|(f, _)| f) != Some(foot) {
            return false;
        }
        self.recover.spawn_bed.kept += 1;
        let n = self.recover.spawn_bed.kept;
        self.note(
            tick,
            format!("bed at the work: left standing at {foot:?}"),
            format!("not picked up: the respawn point stays by the work (morning {n})"),
        );
        true
    }

    /// At dusk with no bed held or placed: the bed at the work, within `NIGHT_REACH`, is the
    /// night's bed (the night's flow walks to it and sleeps there).
    pub(crate) fn spawn_bed_night(&mut self, w: &World, tick: u64) {
        let Some((foot, head)) = self.recover.spawn_bed.at else {
            return;
        };
        if self.beds.placed.is_some() || bed_held(w).is_some() || !overworld(w) {
            return;
        }
        let Some(body) = w.body else {
            return;
        };
        let d = dist(body.pos, centre(foot));
        if d > NIGHT_REACH || !bed_at(w, foot) {
            return;
        }
        let Some(item) = w
            .block_at(BlockPos::new(foot.0, foot.1, foot.2))
            .and_then(|k: BlockKind| k.name())
            .and_then(data::ItemKind::from_name)
        else {
            return;
        };
        self.beds.placed = Some((foot, head, item));
        self.recover.spawn_bed.nights += 1;
        self.note(
            tick,
            format!("bed at the work: the night's bed at {foot:?}"),
            format!("{d:.0} blocks off, within {NIGHT_REACH}"),
        );
    }

    /// Three wool of one colour held and no bed: the bed made now, whatever the goal's phase.
    /// The night flow's craft (`Plan::bed_day`) is asked only in the wood gather; race
    /// 47284158065 had 4 of 24 bots holding 3 to 6 wool of one colour past it, with no craft
    /// begun (rs-l01-b00: 3 white at 5,640, stone pickaxe at 6,700, no bed in 72,000 ticks).
    fn spawn_bed_craft(&mut self, w: &World, bed_rules: &BedRules, tick: u64) -> Option<Task> {
        // The work's bed standing, a second is made to carry (issue 79, race 47524667413 shore: the
        // work's bed had no way to it from the mine on the second night, three wool held).
        if self.recover.spawn_bed.over
            || !overworld(w)
            || self.stash.legs.contains(&"nether".to_owned())
            || bed_held(w).is_some()
            || self.beds.placed.is_some()
            || self.beds.craft_noted
            || !matches!(self.beds.stage, crate::bed::Stage::Idle)
            || !mining(w)
            || crate::bed::wool_held(w).is_none_or(|(_, n)| n < crate::bed::WOOL_PER_BED)
        {
            return None;
        }
        let day_time = w.day_time()?;
        if sleep_time(day_time, bed_rules)
            || world::time::ticks_to_dusk(day_time) < crate::DUSK_MARGIN
            || self.stash_danger_now(w)
        {
            return None;
        }
        let t = self.bed_day(w, tick)?;
        self.recover.spawn_bed.crafts += 1;
        let n = self.recover.spawn_bed.crafts;
        match self.recover.spawn_bed.at {
            Some((foot, _)) => self.note(
                tick,
                "bed: a second bed to carry, from wool held".to_owned(),
                format!(
                    "the work's bed stands at {foot:?}; three wool of one colour held; step {n}"
                ),
            ),
            None => self.note(
                tick,
                "bed at the work: the bed's craft from wool held".to_owned(),
                format!("three wool of one colour held past the wood gather; step {n}"),
            ),
        }
        Some(t)
    }

    /// The run's counts, for the close note.
    pub fn spawn_bed_counts(&self) -> String {
        let s = &self.recover.spawn_bed;
        format!(
            "bed at the work: {} craft steps, {} set, {} mornings kept, {} nights, {} tries{}",
            s.crafts,
            s.set,
            s.kept,
            s.nights,
            s.tries,
            if s.over { ", given up" } else { "" }
        )
    }
}
